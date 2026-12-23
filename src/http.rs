//! Internal HTTP client wrapping `reqwest`.

use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::collections::HashMap;
use std::sync::Arc;
pub(crate) use std::time::Duration;

use crate::error::{missing_key_message, Error, ErrorCode, ErrorDetails, PlanRequired, RetryQuery};
use crate::types::{ApiEnvelope, MetaEnvelope, MetaResponse, ResponseMeta};

/// The API version this SDK is built for, sent on every request as the
/// `0xArchive-Version` header and on the WebSocket connection as `version`.
///
/// It selects the response shapes the SDK types describe: the standard
/// `{success, data, meta}` envelope on every route, RFC 3339 times with
/// `*_ms` integers, the contract error codes and, on the WebSocket, Lighter
/// replay rows in the live shapes.
pub const API_VERSION: &str = "2026-10-01";

/// Name of the request header that carries [`API_VERSION`].
pub const API_VERSION_HEADER: &str = "0xArchive-Version";

/// Configuration for [`HttpClient`].
#[derive(Clone)]
pub(crate) struct HttpConfig {
    pub base_url: String,
    pub api_key: String,
    pub timeout: Duration,
    pub user_agent: String,
}

/// Redacts the API key so `{:?}` of a client never prints it.
impl std::fmt::Debug for HttpConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpConfig")
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// A thin wrapper around `reqwest::Client` that handles authentication,
/// response envelope unwrapping, and error mapping.
#[derive(Debug, Clone)]
pub struct HttpClient {
    inner: reqwest::Client,
    config: Arc<HttpConfig>,
}

impl HttpClient {
    pub(crate) fn new(config: HttpConfig) -> crate::error::Result<Self> {
        if config.api_key.is_empty() {
            return Err(Error::InvalidParam(missing_key_message(None, None, "")));
        }

        let mut headers = HeaderMap::new();
        let mut api_key = HeaderValue::from_str(&config.api_key).map_err(|_| {
            Error::InvalidParam("API key contains invalid characters".into())
        })?;
        api_key.set_sensitive(true);
        headers.insert("X-API-Key", api_key);
        let user_agent = HeaderValue::from_str(&config.user_agent)
            .map_err(|_| Error::InvalidParam("User-Agent contains invalid characters".into()))?;
        headers.insert(reqwest::header::USER_AGENT, user_agent);
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            reqwest::header::HeaderName::from_static("0xarchive-version"),
            HeaderValue::from_static(API_VERSION),
        );

        let inner = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(config.timeout)
            .build()?;

        Ok(Self {
            inner,
            config: Arc::new(config),
        })
    }

    /// Send a GET request and deserialize the response data.
    pub async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> crate::error::Result<T> {
        self.get_with_timeout(path, params, None).await
    }

    /// Like [`get`](Self::get), but with an optional per-request timeout override.
    pub async fn get_with_timeout<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, String)],
        timeout: Option<Duration>,
    ) -> crate::error::Result<T> {
        let url = format!("{}{}", self.config.base_url, path);

        // Filter out empty-value params
        let filtered: Vec<(&str, &str)> = params
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (*k, v.as_str()))
            .collect();

        let mut req = self.inner.get(&url).query(&filtered);
        if let Some(t) = timeout {
            req = req.timeout(t);
        }

        let resp = req.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Http(e)
            }
        })?;

        self.handle_response(resp).await
    }

    /// Send a GET request and return the data with its paging state
    /// (`next_cursor`, `has_more`) and the full `meta` block.
    pub async fn get_with_cursor<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> crate::error::Result<MetaResponse<T>> {
        let (data, meta) = self.get_with_meta(path, params).await?;
        Ok(MetaResponse::new(data, meta))
    }

    /// Send a GET request and return the data with the response's full
    /// `meta` block (cursor, snapshot context, finalization boundaries).
    pub async fn get_with_meta<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> crate::error::Result<(T, ResponseMeta)> {
        let url = format!("{}{}", self.config.base_url, path);

        let filtered: Vec<(&str, &str)> = params
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (*k, v.as_str()))
            .collect();

        let resp = self.inner.get(&url).query(&filtered).send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Http(e)
            }
        })?;

        let status = resp.status();
        let body = resp.text().await.map_err(Error::Http)?;

        if !status.is_success() {
            return Err(self.parse_error(status.as_u16(), &body));
        }

        let envelope: MetaEnvelope<T> = serde_json::from_str(&body)
            .map_err(|e| Error::Deserialize(format!("{e}: {body}")))?;
        Ok((envelope.data, envelope.meta.unwrap_or_default()))
    }

    /// Send a POST request and deserialize the response data.
    pub async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> crate::error::Result<T> {
        let url = format!("{}{}", self.config.base_url, path);
        let resp = self.inner.post(&url).json(body).send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Http(e)
            }
        })?;

        self.handle_response(resp).await
    }

    /// Send a request and return the whole decoded JSON body rather than just
    /// its `data` member.
    ///
    /// The webhook management routes put information in siblings of `data`:
    /// the watched wallet cap arrives as `limit`, the secret and resume routes
    /// add `note`, and the resume routes add `gap` and `resumed_count`. Some
    /// routes answer `{"success": true}` with no `data` at all. Reading the
    /// whole body keeps all of that.
    pub(crate) async fn request_envelope(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&serde_json::Value>,
    ) -> crate::error::Result<serde_json::Value> {
        let url = format!("{}{}", self.config.base_url, path);

        let filtered: Vec<(&str, &str)> = query
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| (*k, v.as_str()))
            .collect();

        let mut req = self.inner.request(method, &url).query(&filtered);
        if let Some(b) = body {
            req = req.json(b);
        }

        let resp = req.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::Timeout
            } else {
                Error::Http(e)
            }
        })?;

        let status = resp.status();
        let text = resp.text().await.map_err(Error::Http)?;

        if !status.is_success() {
            return Err(self.parse_error(status.as_u16(), &text));
        }

        // A 204 or an empty 200 is a success with nothing to read.
        if text.trim().is_empty() {
            return Ok(serde_json::Value::Null);
        }

        serde_json::from_str(&text).map_err(|e| Error::Deserialize(format!("{e}: {text}")))
    }

    // -----------------------------------------------------------------------
    // Internal helpers
    // -----------------------------------------------------------------------

    async fn handle_response<T: DeserializeOwned>(
        &self,
        resp: reqwest::Response,
    ) -> crate::error::Result<T> {
        let status = resp.status();
        let body = resp.text().await.map_err(Error::Http)?;

        if !status.is_success() {
            return Err(self.parse_error(status.as_u16(), &body));
        }

        // Try unwrapping the API envelope first, fall back to direct deserialization.
        let envelope_error = match serde_json::from_str::<ApiEnvelope<T>>(&body) {
            Ok(envelope) => return Ok(envelope.data),
            Err(e) => e,
        };

        serde_json::from_str::<T>(&body).map_err(|direct_error| {
            // Report the error that describes the body: the envelope's when
            // the body is an envelope, the direct one otherwise.
            let is_envelope = serde_json::from_str::<serde_json::Value>(&body)
                .map(|v| v.get("data").is_some())
                .unwrap_or(false);
            let e = if is_envelope { envelope_error } else { direct_error };
            Error::Deserialize(format!("{e}: {body}"))
        })
    }

    fn parse_error(&self, code: u16, body: &str) -> Error {
        parse_error(code, body)
    }

    /// Expose the base URL (used in WebSocket client).
    pub fn base_url(&self) -> &str {
        &self.config.base_url
    }
}

/// Map a non-2xx response to [`Error::Api`], keeping the contract fields
/// (`error_code`, `request_id`, `param`, `valid_values`) when the body is the
/// JSON error envelope, and the plan refusal (`datatype`, `required_plans`,
/// `upgrade_url`) of a 403 `forbidden` that names the plans, and the optional
/// fields of [`ErrorDetails`].
pub(crate) fn parse_error(code: u16, body: &str) -> Error {
    #[derive(Deserialize, Default)]
    struct ErrBody {
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        request_id: Option<String>,
        #[serde(default)]
        error_code: Option<ErrorCode>,
        #[serde(default)]
        param: Option<String>,
        #[serde(default)]
        valid_values: Option<Vec<String>>,
        #[serde(default)]
        datatype: Option<String>,
        #[serde(default)]
        required_plans: Option<Vec<String>>,
        #[serde(default)]
        upgrade_url: Option<String>,
    }

    let parsed: ErrBody = serde_json::from_str(body).unwrap_or_default();
    let details = error_details(body);

    let mut message = parsed
        .error
        .or(parsed.message)
        .unwrap_or_else(|| format!("Request failed with status {code}"));

    if let (401, Some(details)) = (code, &details) {
        if details.reason.as_deref() == Some("missing_credentials") {
            message = missing_key_message(details.signup_url.as_deref(), details.docs_url.as_deref(), "");
        }
    }

    let plan = match (code, &parsed.error_code, parsed.required_plans) {
        (403, Some(ErrorCode::Forbidden), Some(required_plans)) => Some(Box::new(PlanRequired {
            datatype: parsed.datatype,
            required_plans,
            upgrade_url: parsed.upgrade_url,
        })),
        _ => None,
    };

    Error::Api {
        message,
        code,
        request_id: parsed.request_id,
        error_code: parsed.error_code,
        param: parsed.param,
        valid_values: parsed.valid_values.map(Box::new),
        plan,
        details: details.map(Box::new),
    }
}

/// The [`ErrorDetails`] of an error body. Read apart from the contract
/// fields, so a value of an unexpected type is only left out.
fn error_details(body: &str) -> Option<ErrorDetails> {
    let body: HashMap<String, &RawValue> = serde_json::from_str(body).ok()?;
    let text = |key: &str| serde_json::from_str::<String>(body.get(key)?.get()).ok();
    let filled = |key: &str| text(key).filter(|value| !value.is_empty());
    let int = |key: &str| serde_json::from_str::<i64>(body.get(key)?.get()).ok();
    let details = ErrorDetails {
        merged_into: text("merged_into"),
        minimum_plan: text("minimum_plan"),
        earliest_start_ms: int("earliest_start_ms"),
        latest_end_ms: int("latest_end_ms"),
        max_range_ms: int("max_range_ms"),
        retry_query: body.get("retry_query").and_then(|v| retry_query(v.get())),
        hint: text("hint"),
        data_catalog_url: text("data_catalog_url"),
        reason: filled("reason"),
        signup_url: filled("signup_url"),
        docs_url: filled("docs_url"),
    };
    (details != ErrorDetails::default()).then_some(details)
}

/// `None` unless every time value sent is an integer: half a retry is worse
/// than none.
fn retry_query(value: &str) -> Option<RetryQuery> {
    let value: HashMap<String, &RawValue> = serde_json::from_str(value).ok()?;
    let time = |key: &str| match value.get(key) {
        None => Some(None),
        Some(v) => serde_json::from_str(v.get()).ok().map(Some),
    };
    let query = RetryQuery {
        start: time("start")?,
        end: time("end")?,
        timestamp: time("timestamp")?,
        hour: time("hour")?,
        at: time("at")?,
    };
    (query != RetryQuery::default()).then_some(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_contains_the_api_key() {
        let key = "dummy-secret-key-123";
        let config = HttpConfig {
            base_url: "https://api.example.test".into(),
            api_key: key.into(),
            timeout: Duration::from_secs(5),
            user_agent: "test".into(),
        };
        assert!(!format!("{config:?}").contains(key));
        let http = HttpClient::new(config).unwrap();
        assert!(!format!("{http:?}").contains(key));
        let client = crate::OxArchive::new(key).unwrap();
        let shown = format!("{client:?}");
        assert!(!shown.contains(key));
        assert!(shown.contains("<redacted>"));
    }

    #[test]
    fn missing_credentials() {
        let body = r#"{
  "success": false,
  "code": 401,
  "error_code": "unauthorized",
  "error": "Missing authentication credentials. Provide X-API-Key header or Bearer token. Use your existing key, or sign up free without a card. Free includes most datasets and up to 30 days of history. Today and live streams are included for the first 30 account days; after that they require Build or higher.",
  "reason": "missing_credentials",
  "signup_url": "https://0xarchive.io/signup",
  "docs_url": "https://docs.0xarchive.io/authentication",
  "request_id": "c4fcb5bf-329c-4dd0-acd4-8276c2e641b6"
}"#;
        let err = parse_error(401, body);
        assert_eq!(err.error_code(), Some(&ErrorCode::Unauthorized));
        assert_eq!(err.details().unwrap().reason.as_deref(), Some("missing_credentials"));
        assert_eq!(err.details().unwrap().signup_url.as_deref(), Some("https://0xarchive.io/signup"));
        assert_eq!(err.details().unwrap().docs_url.as_deref(), Some("https://docs.0xarchive.io/authentication"));
        assert_eq!(err.request_id(), Some("c4fcb5bf-329c-4dd0-acd4-8276c2e641b6"));
        let message = "No API key provided. Use your existing key or get a free key without a card at https://0xarchive.io/signup. Docs: https://docs.0xarchive.io/authentication";
        assert!(err.to_string().starts_with(message));
        assert!(matches!(
            crate::OxArchive::new(""),
            Err(Error::InvalidParam(text)) if text == message
        ));
        let other = parse_error(401, &body.replace("0xarchive.io", "example.test"));
        assert!(other.to_string().contains("https://example.test/signup"));
        assert_eq!(other.details().unwrap().docs_url.as_deref(), Some("https://docs.example.test/authentication"));
        let bad = parse_error(401, r#"{"error":"Invalid key","error_code":"unauthorized"}"#);
        assert_eq!(bad.details(), None);
        let blank = parse_error(401, r#"{"error":"Invalid key","error_code":"unauthorized","reason":""}"#);
        assert_eq!(blank.details(), None);
        assert_eq!(
            missing_key_message(None, None, "Set X. "),
            message.replace("Use your", "Set X. Use your")
        );
        assert!(bad.to_string().starts_with("Invalid key"));
        let odd = parse_error(401, r#"{"error":"No key","error_code":"unauthorized","reason":"missing_credentials","signup_url":"","docs_url":7}"#);
        assert!(odd.to_string().starts_with(message));
    }

    #[test]
    fn the_error_stays_small() {
        // Keeps `Result<T, Error>` within clippy's large-error threshold
        // (128 bytes). `Error::Api`'s fields take 122 bytes and its layout
        // pads them to 128, which `clippy::result_large_err` accepts
        // (checked with clippy 1.85, `-D warnings`). Another field would
        // push it past the threshold.
        assert!(std::mem::size_of::<Error>() <= 128, "{}", std::mem::size_of::<Error>());
    }

    #[test]
    fn contract_error_body_keeps_every_field() {
        let body = r#"{"code":400,"error":"Invalid side 'B'. Use buy or sell.","error_code":"invalid_parameter","param":"side","request_id":"req-1","success":false,"valid_values":["buy","sell"]}"#;
        let err = parse_error(400, body);
        assert_eq!(err.status(), Some(400));
        assert_eq!(err.error_code(), Some(&ErrorCode::InvalidParameter));
        assert_eq!(err.request_id(), Some("req-1"));
        assert_eq!(err.param(), Some("side"));
        assert_eq!(err.valid_values(), Some(&["buy".to_string(), "sell".to_string()][..]));
        assert_eq!(
            err.to_string(),
            "Invalid side 'B'. Use buy or sell. (HTTP 400, invalid_parameter)"
        );
    }

    #[test]
    fn a_body_that_is_not_json_still_maps_to_an_api_error() {
        let err = parse_error(502, "<html>Bad Gateway</html>");
        match err {
            Error::Api {
                message,
                code,
                request_id,
                error_code,
                param,
                valid_values,
                plan,
                details,
            } => {
                assert_eq!(message, "Request failed with status 502");
                assert_eq!(code, 502);
                assert!(request_id.is_none());
                assert!(error_code.is_none());
                assert!(param.is_none());
                assert!(valid_values.is_none());
                assert!(plan.is_none());
                assert!(details.is_none());
            }
            other => panic!("expected an API error, got {other:?}"),
        }
    }

    #[test]
    fn refusals_and_rate_limits_keep_their_details() {
        let today = r#"{"success":false,"code":403,"error_code":"forbidden","error":"Free data runs through yesterday.","request_id":"r","reason":"today_needs_build","data_ends_on":"2026-12-22","required_plans":["build","pro","scale","enterprise"],"upgrade_url":"https://0xarchive.io/pricing","minimum_plan":"build","latest_end_ms":1797983999999,"retry_query":{"start":1797980399999,"end":1797983999999}}"#;
        let err = parse_error(403, today);
        assert!(err.plan_required().is_some());
        let details = ErrorDetails {
            reason: Some("today_needs_build".into()),
            minimum_plan: Some("build".into()),
            latest_end_ms: Some(1_797_983_999_999),
            retry_query: Some(RetryQuery {
                start: Some(1_797_980_399_999),
                end: Some(1_797_983_999_999),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(err.details(), Some(&details));

        let depth = r#"{"success":false,"code":403,"error_code":"historical_depth_exceeded","error":"Your plan includes the most recent 30 days of history.","request_id":"r","required_plans":["build"],"upgrade_url":"https://0xarchive.io/pricing","minimum_plan":"build","earliest_start_ms":1795392000001}"#;
        let details = ErrorDetails {
            minimum_plan: Some("build".into()),
            earliest_start_ms: Some(1_795_392_000_001),
            ..Default::default()
        };
        assert_eq!(parse_error(403, depth).details(), Some(&details));

        let span = r#"{"success":false,"code":403,"error_code":"historical_range_exceeded","error":"Maximum range is 30 days per request on your plan.","request_id":"r","required_plans":["build","pro","scale","enterprise"],"upgrade_url":"https://0xarchive.io/pricing","minimum_plan":"build","max_range_ms":2592000000,"retry_query":{"start":1797980399999,"end":1797983999999},"build_reach":{"available_from_ms":1681862400000}}"#;
        let details = ErrorDetails {
            minimum_plan: Some("build".into()),
            max_range_ms: Some(2_592_000_000),
            retry_query: Some(RetryQuery {
                start: Some(1_797_980_399_999),
                end: Some(1_797_983_999_999),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(parse_error(403, span).details(), Some(&details));

        let limited = r#"{"success":false,"code":429,"error_code":"rate_limited","error":"Rate limit exceeded. Please slow down.","request_id":"r","retry_after":1,"hint":"For large date ranges, consider a bulk export.","data_catalog_url":"https://0xarchive.io/data"}"#;
        let details = ErrorDetails {
            hint: Some("For large date ranges, consider a bulk export.".into()),
            data_catalog_url: Some("https://0xarchive.io/data".into()),
            ..Default::default()
        };
        assert_eq!(parse_error(429, limited).details(), Some(&details));

        let plain = r#"{"success":false,"code":400,"error_code":"invalid_parameter","error":"Invalid side."}"#;
        assert_eq!(parse_error(400, plain).details(), None);
    }

    #[test]
    fn single_time_retries_are_read_and_unknown_values_ignored() {
        let one = |key: &str| {
            let body = format!(
                r#"{{"error":"No.","error_code":"forbidden","merged_into":"e1","future":1e400,"retry_query":{{"{key}":1797980400000,"new":1e400}}}}"#
            );
            let err = parse_error(403, &body);
            assert_eq!(err.merged_into(), Some("e1"));
            err.details().unwrap().retry_query.clone().unwrap()
        };
        let time = Some(1_797_980_400_000);
        let query = RetryQuery::default;
        assert_eq!(one("timestamp"), RetryQuery { timestamp: time, ..query() });
        assert_eq!(one("hour"), RetryQuery { hour: time, ..query() });
        assert_eq!(one("at"), RetryQuery { at: time, ..query() });

        let latest = r#"{"error":"No.","error_code":"forbidden","minimum_plan":"build","latest_end_ms":1797983999999}"#;
        let err = parse_error(403, latest);
        let details = err.details().unwrap();
        assert_eq!(details.latest_end_ms, Some(1_797_983_999_999));
        assert_eq!(details.retry_query, None);
    }

    #[test]
    fn details_of_the_wrong_type_are_left_out() {
        for retry in [r#""soon""#, "{}", r#"{"later":1}"#, r#"{"start":1,"end":"2"}"#, r#"{"at":true}"#] {
            let body = format!(
                r#"{{"error":"Too old.","error_code":"historical_depth_exceeded","minimum_plan":7,"earliest_start_ms":"1795392000001","latest_end_ms":1.5,"max_range_ms":true,"retry_query":{retry},"hint":["x"],"data_catalog_url":null,"merged_into":3}}"#
            );
            let err = parse_error(403, &body);
            assert_eq!(err.error_code(), Some(&ErrorCode::HistoricalDepthExceeded));
            assert!(err.to_string().starts_with("Too old."));
            assert_eq!(err.details(), None, "{retry}");
        }
    }

    #[test]
    fn a_plan_refusal_keeps_the_plans() {
        let body = r#"{"code":403,"datatype":"positioning","error":"Positioning is included with the Build, Pro, Scale and Enterprise plans. Upgrade at https://0xarchive.io/pricing.","error_code":"forbidden","request_id":"r","required_plans":["build","pro","scale","enterprise"],"success":false,"upgrade_url":"https://0xarchive.io/pricing"}"#;
        let err = parse_error(403, body);
        let plan = err.plan_required().expect("a plan refusal");
        assert_eq!(plan.datatype.as_deref(), Some("positioning"));
        assert_eq!(plan.required_plans, ["build", "pro", "scale", "enterprise"]);
        assert_eq!(plan.upgrade_url.as_deref(), Some("https://0xarchive.io/pricing"));
        assert_eq!(err.error_code(), Some(&ErrorCode::Forbidden));

        // A 403 that names no plans is not a plan refusal.
        let other = parse_error(
            403,
            r#"{"code":403,"error":"Forbidden","error_code":"forbidden","request_id":"r"}"#,
        );
        assert_eq!(other.error_code(), Some(&ErrorCode::Forbidden));
        assert!(other.plan_required().is_none());
    }

    #[test]
    fn an_unknown_code_is_kept_as_sent() {
        let err = parse_error(409, r#"{"code":409,"error":"moved","error_code":"snapshot_advanced"}"#);
        assert_eq!(
            err.error_code(),
            Some(&ErrorCode::Other("snapshot_advanced".to_string()))
        );
        assert_eq!(err.to_string(), "moved (HTTP 409, snapshot_advanced)");
    }
}
