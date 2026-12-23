//! Error types for the 0xArchive SDK.

use std::fmt;

/// The stable, machine-readable reason for an API or WebSocket error, from the
/// `error_code` field of the error body.
///
/// Match on the named variants for the codes the API documents. A code this
/// SDK version does not know arrives as [`ErrorCode::Other`] with the code
/// string unchanged, so an older SDK keeps working when the API adds one. The
/// enum is `#[non_exhaustive]`: a `match` needs a wildcard arm, and a later
/// minor release may give a code that arrives as `Other` today its own
/// variant.
///
/// ```
/// use oxarchive::ErrorCode;
///
/// assert_eq!(ErrorCode::from("invalid_symbol"), ErrorCode::InvalidSymbol);
/// assert_eq!(ErrorCode::InvalidSymbol.as_str(), "invalid_symbol");
/// assert_eq!(
///     ErrorCode::from("a_future_code"),
///     ErrorCode::Other("a_future_code".to_string()),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCode {
    /// A parameter is malformed or has a value the route does not accept.
    /// `param` and `valid_values` on [`Error::Api`] say which, when sent.
    InvalidParameter,
    /// The symbol does not exist on this venue.
    InvalidSymbol,
    /// The `interval` value is not one the route accepts.
    InvalidInterval,
    /// The `cursor` could not be read. Restart paging without a cursor.
    InvalidCursor,
    /// The time range is invalid: `start` after `end`, or a time that cannot
    /// be parsed.
    InvalidTimeRange,
    /// The whole requested range is before the dataset's coverage begins.
    RangeBeforeCoverage,
    /// The requested span is longer than the plan allows per request.
    HistoricalRangeExceeded,
    /// The requested time is older than the plan's history window.
    HistoricalDepthExceeded,
    /// The venue does not offer this datatype, channel or mode. The message
    /// names the venues that do.
    UnsupportedForVenue,
    /// No route matches the request path.
    RouteNotFound,
    /// The resource id is unknown.
    NotFound,
    /// Missing or invalid credentials.
    Unauthorized,
    /// The credentials do not grant access to this resource, or the plan does
    /// not include it: the `mempool` WebSocket channel on plans other than
    /// Pro, Scale and Enterprise, and the trade intent, USDC flow,
    /// moving-average breadth, positioning, momentum and SEC EDGAR routes on
    /// plans other than Build, Pro, Scale and Enterprise. A plan refusal from a REST route
    /// carries [`PlanRequired`] ([`Error::plan_required`]).
    Forbidden,
    /// The monthly credits are spent.
    InsufficientCredits,
    /// Too many requests or subscribe operations; retry later.
    RateLimited,
    /// The request conflicts with current state, for example a replay is
    /// already running on the connection.
    Conflict,
    /// A backing store failed or timed out; retry later.
    UpstreamUnavailable,
    /// An unexpected server error.
    InternalError,
    /// WebSocket only: this endpoint does not serve the channel or operation.
    /// The message names the endpoint that does.
    EndpointUnsupported,
    /// WebSocket only: the connection fell behind a stream and messages were
    /// dropped. Subscribe again, or restart the replay, to resync.
    SlowConsumer,
    /// Account positions are temporarily unavailable.
    PositionsUnavailable,
    /// The account already holds the maximum number of API keys.
    ApiKeyLimitReached,
    /// The operation is not permitted for an OAuth-authorized client.
    OauthNotPermitted,
    /// A code this SDK version does not name, kept as sent.
    Other(String),
}

impl ErrorCode {
    /// The wire value, for example `"invalid_symbol"`.
    pub fn as_str(&self) -> &str {
        match self {
            ErrorCode::InvalidParameter => "invalid_parameter",
            ErrorCode::InvalidSymbol => "invalid_symbol",
            ErrorCode::InvalidInterval => "invalid_interval",
            ErrorCode::InvalidCursor => "invalid_cursor",
            ErrorCode::InvalidTimeRange => "invalid_time_range",
            ErrorCode::RangeBeforeCoverage => "range_before_coverage",
            ErrorCode::HistoricalRangeExceeded => "historical_range_exceeded",
            ErrorCode::HistoricalDepthExceeded => "historical_depth_exceeded",
            ErrorCode::UnsupportedForVenue => "unsupported_for_venue",
            ErrorCode::RouteNotFound => "route_not_found",
            ErrorCode::NotFound => "not_found",
            ErrorCode::Unauthorized => "unauthorized",
            ErrorCode::Forbidden => "forbidden",
            ErrorCode::InsufficientCredits => "insufficient_credits",
            ErrorCode::RateLimited => "rate_limited",
            ErrorCode::Conflict => "conflict",
            ErrorCode::UpstreamUnavailable => "upstream_unavailable",
            ErrorCode::InternalError => "internal_error",
            ErrorCode::EndpointUnsupported => "endpoint_unsupported",
            ErrorCode::SlowConsumer => "slow_consumer",
            ErrorCode::PositionsUnavailable => "positions_unavailable",
            ErrorCode::ApiKeyLimitReached => "api_key_limit_reached",
            ErrorCode::OauthNotPermitted => "oauth_not_permitted",
            ErrorCode::Other(code) => code,
        }
    }
}

impl From<&str> for ErrorCode {
    fn from(code: &str) -> Self {
        match code {
            "invalid_parameter" => ErrorCode::InvalidParameter,
            "invalid_symbol" => ErrorCode::InvalidSymbol,
            "invalid_interval" => ErrorCode::InvalidInterval,
            "invalid_cursor" => ErrorCode::InvalidCursor,
            "invalid_time_range" => ErrorCode::InvalidTimeRange,
            "range_before_coverage" => ErrorCode::RangeBeforeCoverage,
            "historical_range_exceeded" => ErrorCode::HistoricalRangeExceeded,
            "historical_depth_exceeded" => ErrorCode::HistoricalDepthExceeded,
            "unsupported_for_venue" => ErrorCode::UnsupportedForVenue,
            "route_not_found" => ErrorCode::RouteNotFound,
            "not_found" => ErrorCode::NotFound,
            "unauthorized" => ErrorCode::Unauthorized,
            "forbidden" => ErrorCode::Forbidden,
            "insufficient_credits" => ErrorCode::InsufficientCredits,
            "rate_limited" => ErrorCode::RateLimited,
            "conflict" => ErrorCode::Conflict,
            "upstream_unavailable" => ErrorCode::UpstreamUnavailable,
            "internal_error" => ErrorCode::InternalError,
            "endpoint_unsupported" => ErrorCode::EndpointUnsupported,
            "slow_consumer" => ErrorCode::SlowConsumer,
            "positions_unavailable" => ErrorCode::PositionsUnavailable,
            "api_key_limit_reached" => ErrorCode::ApiKeyLimitReached,
            "oauth_not_permitted" => ErrorCode::OauthNotPermitted,
            other => ErrorCode::Other(other.to_string()),
        }
    }
}

impl From<String> for ErrorCode {
    fn from(code: String) -> Self {
        ErrorCode::from(code.as_str())
    }
}

impl std::str::FromStr for ErrorCode {
    type Err = std::convert::Infallible;

    fn from_str(code: &str) -> std::result::Result<Self, Self::Err> {
        Ok(ErrorCode::from(code))
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl serde::Serialize for ErrorCode {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for ErrorCode {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        Ok(ErrorCode::from(code))
    }
}

/// A refusal because the caller's plan does not include the dataset (HTTP
/// 403, [`ErrorCode::Forbidden`]), read from the error body's `datatype`,
/// `required_plans` and `upgrade_url`. Returned by [`Error::plan_required`].
///
/// ```
/// # async fn example(client: oxarchive::OxArchive) {
/// use oxarchive::types::PositioningWindow;
///
/// match client.hyperliquid.positioning.current(PositioningWindow::FourHours).await {
///     Ok(page) => println!("{} perps as of {:?}", page.data.len(), page.meta.as_of),
///     Err(e) => match e.plan_required() {
///         Some(plan) => eprintln!(
///             "{:?} needs one of {:?}: {:?}",
///             plan.datatype, plan.required_plans, plan.upgrade_url
///         ),
///         None => eprintln!("{e}"),
///     },
/// }
/// # }
/// ```
///
/// More fields may be added in minor releases, so the struct cannot be built
/// with a literal outside this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PlanRequired {
    /// The datatype refused, for example `usdc_flows`, `trade_intent`,
    /// `breadth_ma`, `positioning`, `sec_filings`, `sec_documents` or
    /// `sec_facts`.
    pub datatype: Option<String>,
    /// The plans that include it, for example `["build", "pro", "scale",
    /// "enterprise"]`.
    pub required_plans: Vec<String>,
    /// Where to change plans.
    pub upgrade_url: Option<String>,
}

/// Replacement time parameters suggested by a refused Free request, all Unix
/// milliseconds. Use them in place of the request's time parameters and drop
/// any pagination cursor; keep the other parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetryQuery {
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub timestamp: Option<i64>,
    pub hour: Option<i64>,
    pub at: Option<i64>,
}

/// Fields the API adds to some errors, read with [`Error::details`]. Each is
/// `None` when the API did not send it, or sent a value of another type.
///
/// ```
/// # async fn example(client: oxarchive::OxArchive) {
/// if let Err(e) = client.hyperliquid.orderbook.get("BTC", None).await {
///     if let Some(retry) = e.details().and_then(|d| d.retry_query.as_ref()) {
///         eprintln!("{e}: retry with timestamp {:?}", retry.timestamp);
///     }
/// }
/// # }
/// ```
///
/// More fields may be added in minor releases, so the struct cannot be built
/// with a literal outside this crate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ErrorDetails {
    /// On a 404 for a sports event that was merged into another event: the
    /// id to use instead. Also [`Error::merged_into`].
    pub merged_into: Option<String>,
    /// On a refused Free request, the lowest plan that removes the limit,
    /// for example `build`.
    pub minimum_plan: Option<String>,
    /// On a `historical_depth_exceeded` refusal, the earliest `start`
    /// allowed when the request was refused (Unix ms). The window keeps
    /// moving, so retry with it within a few minutes and do not store it.
    pub earliest_start_ms: Option<i64>,
    /// On a Free refusal for today's data, the latest time Free serves
    /// (Unix ms).
    pub latest_end_ms: Option<i64>,
    /// On a `historical_range_exceeded` plan refusal, the longest
    /// `end - start` the plan allows (ms). A route can have a lower limit.
    pub max_range_ms: Option<i64>,
    /// Suggested replacement time parameters.
    pub retry_query: Option<RetryQuery>,
    /// On some `rate_limited` refusals, a suggestion from the API.
    pub hint: Option<String>,
    /// Sent with `hint`: the Data Catalog, for bulk exports.
    pub data_catalog_url: Option<String>,
    /// Why the request was refused, on some refusals. `missing_credentials`
    /// means it carried no API key.
    pub reason: Option<String>,
    /// With `missing_credentials`, where to get a free key.
    pub signup_url: Option<String>,
    /// With `missing_credentials`, how to send the key.
    pub docs_url: Option<String>,
}

/// What to do about a missing key: the links the API sent, or the usual ones.
/// `how`: where to put the key, when the SDK itself found none.
pub(crate) fn missing_key_message(signup_url: Option<&str>, docs_url: Option<&str>, how: &str) -> String {
    let signup = signup_url.unwrap_or("https://0xarchive.io/signup");
    let docs = docs_url.unwrap_or("https://docs.0xarchive.io/authentication");
    format!("No API key provided. {how}Use your existing key or get a free key without a card at {signup}. Docs: {docs}")
}

/// An error returned by the 0xArchive API or the SDK itself.
///
/// The enum and its `Api` variant are `#[non_exhaustive]`: outside this
/// crate, a `match` needs a catch-all arm and a pattern on `Error::Api` needs
/// `..`, so later releases can add errors and fields without breaking it.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The API returned an error response.
    ///
    /// `error_code` is the stable reason to branch on; `message` is for
    /// people and may change wording. Every field but `message` and `code`
    /// is `None` when the response body did not carry it (for example a
    /// plain-text error from a proxy).
    #[error(
        "{message} (HTTP {code}{})",
        .error_code.as_ref().map(|c| format!(", {c}")).unwrap_or_default()
    )]
    #[non_exhaustive]
    Api {
        /// Human-readable description of the error.
        message: String,
        /// HTTP status code.
        code: u16,
        /// Request identifier, useful when contacting support.
        request_id: Option<String>,
        /// Stable machine-readable reason (`invalid_symbol`, `rate_limited`, ...).
        error_code: Option<ErrorCode>,
        /// The request parameter the error is about, when there is one.
        param: Option<String>,
        /// The values `param` accepts, when the API lists them. Boxed to keep
        /// `Error` small; [`Error::valid_values`] reads it as a slice.
        valid_values: Option<Box<Vec<String>>>,
        /// Set when the plan does not include the dataset (HTTP 403,
        /// `forbidden`, with the plans that do).
        plan: Option<Box<PlanRequired>>,
        /// Set when the body carried any of the fields in [`ErrorDetails`].
        /// Boxed to keep `Error` small; read it with [`Error::details`].
        details: Option<Box<ErrorDetails>>,
    },

    /// The request timed out.
    #[error("request timed out")]
    Timeout,

    /// An HTTP transport error occurred.
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// Failed to deserialize the response body.
    #[error("deserialization error: {0}")]
    Deserialize(String),

    /// Invalid parameter supplied by the caller.
    #[error("invalid parameter: {0}")]
    InvalidParam(String),

    /// WebSocket error (only available with the `websocket` feature).
    #[cfg(feature = "websocket")]
    #[error("WebSocket error: {0}")]
    WebSocket(String),
}

impl Error {
    /// The API's `error_code` for an [`Error::Api`], or `None` for other
    /// errors and for API errors whose body carried no code.
    pub fn error_code(&self) -> Option<&ErrorCode> {
        match self {
            Error::Api { error_code, .. } => error_code.as_ref(),
            _ => None,
        }
    }

    /// The HTTP status of an [`Error::Api`].
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Api { code, .. } => Some(*code),
            _ => None,
        }
    }

    /// The request identifier of an [`Error::Api`], when the API sent one.
    pub fn request_id(&self) -> Option<&str> {
        match self {
            Error::Api { request_id, .. } => request_id.as_deref(),
            _ => None,
        }
    }

    /// The request parameter an [`Error::Api`] is about, when the API named
    /// one.
    pub fn param(&self) -> Option<&str> {
        match self {
            Error::Api { param, .. } => param.as_deref(),
            _ => None,
        }
    }

    /// The values the parameter accepts, when the API listed them.
    pub fn valid_values(&self) -> Option<&[String]> {
        match self {
            Error::Api { valid_values, .. } => valid_values.as_deref().map(Vec::as_slice),
            _ => None,
        }
    }

    /// The event a sports event was merged into, on the HTTP 404
    /// (`not_found`) for an event id that is no longer served under its own
    /// id. Read that event instead. `None` for every other error.
    ///
    /// ```no_run
    /// # async fn example(client: oxarchive::OxArchive, event_id: &str) -> oxarchive::Result<()> {
    /// let detail = match client.sports.events.get(event_id).await {
    ///     Ok(detail) => detail,
    ///     Err(e) => match e.merged_into() {
    ///         Some(id) => client.sports.events.get(id).await?,
    ///         None => return Err(e),
    ///     },
    /// };
    /// # let _ = detail;
    /// # Ok(())
    /// # }
    /// ```
    pub fn merged_into(&self) -> Option<&str> {
        match self {
            Error::Api { details, .. } => details.as_ref()?.merged_into.as_deref(),
            _ => None,
        }
    }

    /// The extra fields of an [`Error::Api`]: retry dates and the plan that
    /// lifts the limit on a refused Free request, the bulk export hint on
    /// some rate limits, `reason` on some refusals, the links for a request
    /// sent without a key, and `merged_into`. `None` when the API sent none.
    pub fn details(&self) -> Option<&ErrorDetails> {
        match self {
            Error::Api { details, .. } => details.as_deref(),
            _ => None,
        }
    }

    /// The plan refusal of an [`Error::Api`]: set on a 403 `forbidden` whose
    /// body names the plans that include the dataset, `None` otherwise.
    pub fn plan_required(&self) -> Option<&PlanRequired> {
        match self {
            Error::Api { plan, .. } => plan.as_deref(),
            _ => None,
        }
    }
}

/// Convenience alias used throughout the SDK.
pub type Result<T> = std::result::Result<T, Error>;
