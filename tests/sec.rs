//! SEC EDGAR filings and financial facts (`client.sec`) and the HIP-3
//! filings with each perp's reaction (`client.hyperliquid.hip3.filings`).
//!
//! Every call goes to a mock server, so the tests check the exact path and
//! query the SDK sends as well as how it parses the answer. The bodies are
//! shaped like the API's JSON for these routes, field for field, with SEC's
//! own values for the filings and facts: NVIDIA's Q3 FY2027 results 8-K
//! (accepted 2026-11-17 16:20:51 ET), an insider's Form 3 under NVIDIA (the
//! insider's name is not reproduced), and NVIDIA's net income for the quarter
//! ended 2016-05-01, first reported in the 10-Q accepted 2016-05-25 and
//! revised in the Q3 10-Q accepted 2016-11-22 (a retrospective accounting
//! change). The reaction's mids are the xyz:NVDA order book's at each point,
//! as the API serves them.

use std::collections::BTreeMap;

use oxarchive::resources::sec::{SEC_COMPANIES_MAX_LIMIT, SEC_FILINGS_MAX_LIMIT};
use oxarchive::types::Timestamp;
use oxarchive::{
    Error, ErrorCode, Hip3FilingsParams, OxArchive, SecCompaniesParams, SecFactsParams,
    SecFilingsParams, SecReaction,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const NVDA_8K: &str = "0001045810-26-000088";
const FORM_3: &str = "0001197649-26-000015";
const ACCEPTED_MS: i64 = 1_794_950_451_000;

fn client(server: &MockServer) -> OxArchive {
    OxArchive::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap()
}

fn offline_client() -> OxArchive {
    OxArchive::builder("test-key")
        .base_url("http://127.0.0.1:9")
        .build()
        .unwrap()
}

fn ok(data: Value, meta: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"success": true, "data": data, "meta": meta}))
}

fn page_meta(count: usize, next_cursor: Option<&str>) -> Value {
    let mut meta =
        json!({"count": count, "request_id": "req-1", "has_more": next_cursor.is_some()});
    if let Some(c) = next_cursor {
        meta["next_cursor"] = json!(c);
    }
    meta
}

fn error(status: u16, code: &str, message: &str, extra: Value) -> ResponseTemplate {
    let mut body = json!({
        "success": false,
        "code": status,
        "error_code": code,
        "error": message,
        "request_id": "req-err",
    });
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            b.insert(k.clone(), v.clone());
        }
    }
    ResponseTemplate::new(status).set_body_json(body)
}

fn sent(request: &Request) -> BTreeMap<String, String> {
    request
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn query(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

async fn requests(server: &MockServer) -> Vec<(String, BTreeMap<String, String>)> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| (r.url.path().to_string(), sent(r)))
        .collect()
}

// ---------------------------------------------------------------------------
// Response bodies
// ---------------------------------------------------------------------------

/// NVIDIA's Q3 FY2027 results 8-K, as loaded from SEC's archive
/// (`observed_at` null: the time 0xArchive first held it was not recorded).
fn nvda_8k() -> Value {
    json!({
        "accession": NVDA_8K,
        "form": "8-K",
        "items": [
            {"code": "2.02", "title": "Results of Operations and Financial Condition"},
            {"code": "9.01", "title": "Financial Statements and Exhibits"}
        ],
        "accepted_at": "2026-11-17T21:20:51.000Z",
        "accepted_at_ms": ACCEPTED_MS,
        "filed_date": "2026-11-17",
        "period_of_report": "2026-11-17",
        "observed_at": null,
        "observed_at_ms": null,
        "companies": [{"cik": 1045810, "name": "NVIDIA CORP"}],
        "primary_document": "nvda-20261117.htm",
        "size_bytes": 1062246,
        "is_xbrl": true,
        "is_inline_xbrl": true,
        "url": "https://www.sec.gov/Archives/edgar/data/1045810/000104581026000088/nvda-20261117.htm",
        "index_url": "https://www.sec.gov/Archives/edgar/data/1045810/000104581026000088/0001045810-26-000088-index.htm"
    })
}

/// An insider's Form 3, under the issuer and the insider (whose name is
/// not reproduced here), with the values the API leaves null where they are
/// unknown.
fn form_3() -> Value {
    json!({
        "accession": FORM_3,
        "form": "3",
        "items": [],
        "accepted_at": "2026-12-03T01:50:05.000Z",
        "accepted_at_ms": 1_796_262_605_000_i64,
        "filed_date": "2026-12-02",
        "period_of_report": "2026-11-22",
        "observed_at": null,
        "observed_at_ms": null,
        "companies": [
            {"cik": 1045810, "name": "NVIDIA CORP"},
            {"cik": 1197649, "name": "REPORTING OWNER"}
        ],
        "primary_document": "xslF345X06/wk-form3_1796262602.xml",
        "size_bytes": 19863,
        "is_xbrl": false,
        "is_inline_xbrl": null,
        "url": "https://www.sec.gov/Archives/edgar/data/1045810/000119764926000015/xslF345X06/wk-form3_1796262602.xml",
        "index_url": "https://www.sec.gov/Archives/edgar/data/1045810/000119764926000015/0001197649-26-000015-index.htm"
    })
}

fn point(time: &str, time_ms: i64, mid: f64, move_pct: Option<f64>) -> Value {
    let mut p = json!({
        "time": time,
        "time_ms": time_ms,
        "mid": mid,
        "book_time": time,
        "book_time_ms": time_ms,
    });
    if let Some(m) = move_pct {
        p["move_pct"] = json!(m);
    }
    p
}

/// xyz:NVDA after the 8-K: the book's mid at acceptance, +5m, +1h, +24h and
/// the next 09:30 ET open (Wednesday 2026-11-18 14:30 UTC).
fn nvda_reaction() -> Value {
    json!({
        "status": "final",
        "at": point("2026-11-17T21:20:51.000Z", ACCEPTED_MS, 160.36, None),
        "5m": point("2026-11-17T21:25:51.000Z", 1_794_950_751_000, 158.785, Some(-0.98)),
        "1h": point("2026-11-17T22:20:51.000Z", 1_794_954_051_000, 157.97, Some(-1.49)),
        "24h": point("2026-11-18T21:20:51.000Z", 1_795_036_851_000, 151.45499999999998, Some(-5.55)),
        "next_open": point("2026-11-18T14:30:00.000Z", 1_795_012_200_000, 159.215, Some(-0.71)),
        "measured_at": "2026-11-18T21:21:52.000Z"
    })
}

fn hip3_filing(filing: Value, markets: Value) -> Value {
    let mut f = filing;
    f["markets"] = markets;
    f
}

fn net_income(
    value: f64,
    accession: &str,
    fp: &str,
    filed: &str,
    accepted: &str,
    accepted_ms: i64,
    reports: u64,
) -> Value {
    json!({
        "taxonomy": "us-gaap",
        "concept": "NetIncomeLoss",
        "unit": "USD",
        "period_start": "2016-02-01",
        "period_end": "2016-05-01",
        "value": value,
        "accession": accession,
        "form": "10-Q",
        "fy": 2017,
        "fp": fp,
        "filed_date": filed,
        "frame": null,
        "accepted_at": accepted,
        "accepted_at_ms": accepted_ms,
        "reports": reports,
        "first_value": 196000000.0,
        "first_accession": "0001045810-16-000275"
    })
}

// ---------------------------------------------------------------------------
// client.sec.filings
// ---------------------------------------------------------------------------

#[tokio::test]
async fn filings_send_the_filters_and_read_every_field() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(ok(
            json!([nvda_8k(), form_3()]),
            page_meta(2, Some("1796262605000_0001197649-26-000015")),
        ))
        .mount(&server)
        .await;
    let c = client(&server);
    let page = c
        .sec
        .filings
        .list(SecFilingsParams {
            ticker: Some(" NVDA ".into()),
            form: vec!["8-K".into(), " ".into(), "3".into()],
            items: vec!["2.02".into()],
            start: Some(Timestamp::from("2026-11-01T00:00:00Z")),
            end: Some(Timestamp::Millis(1_796_300_000_000)),
            limit: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();

    let sent = requests(&server).await;
    assert_eq!(
        sent,
        vec![(
            "/v1/sec/filings".to_string(),
            query(&[
                ("ticker", "NVDA"),
                ("form", "8-K,3"),
                ("items", "2.02"),
                ("start", "1793491200000"),
                ("end", "1796300000000"),
                ("limit", "2"),
            ])
        )]
    );

    assert!(page.has_more);
    assert_eq!(
        page.next_cursor.as_deref(),
        Some("1796262605000_0001197649-26-000015")
    );
    let f = &page.data[0];
    assert_eq!(f.accession, NVDA_8K);
    assert_eq!(f.form, "8-K");
    assert_eq!(f.items.len(), 2);
    assert_eq!(f.items[0].code, "2.02");
    assert_eq!(
        f.items[0].title.as_deref(),
        Some("Results of Operations and Financial Condition")
    );
    assert_eq!(f.accepted_at.as_deref(), Some("2026-11-17T21:20:51.000Z"));
    assert_eq!(f.accepted_at_ms, Some(ACCEPTED_MS));
    assert_eq!(f.observed_at, None);
    assert_eq!(f.observed_at_ms, None);
    assert_eq!(f.filed_date, "2026-11-17");
    assert_eq!(f.period_of_report.as_deref(), Some("2026-11-17"));
    assert_eq!(f.companies[0].cik, 1_045_810);
    assert_eq!(f.companies[0].name, "NVIDIA CORP");
    assert_eq!(f.primary_document.as_deref(), Some("nvda-20261117.htm"));
    assert_eq!(f.size_bytes, Some(1_062_246));
    assert_eq!(f.is_xbrl, Some(true));
    assert_eq!(f.is_inline_xbrl, Some(true));
    assert!(f
        .url
        .as_deref()
        .unwrap()
        .ends_with("/000104581026000088/nvda-20261117.htm"));
    assert!(f.index_url.ends_with("0001045810-26-000088-index.htm"));

    let g = &page.data[1];
    assert_eq!(g.form, "3");
    assert!(g.items.is_empty());
    assert_eq!(g.observed_at, None);
    assert_eq!(g.observed_at_ms, None);
    assert_eq!(g.is_xbrl, Some(false));
    assert_eq!(g.is_inline_xbrl, None);
    assert_eq!(g.companies.len(), 2);
    assert_eq!(g.companies[1].cik, 1_197_649);
    assert_eq!(g.companies[1].name, "REPORTING OWNER");
}

#[tokio::test]
async fn filings_page_with_the_cursor_and_iterate_fixes_the_window() {
    let server = MockServer::start().await;
    let cursor = "1794950451000_0001045810-26-000088";
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(move |r: &Request| {
            if sent(r).contains_key("cursor") {
                ok(json!([form_3()]), page_meta(1, None))
            } else {
                ok(json!([nvda_8k()]), page_meta(1, Some(cursor)))
            }
        })
        .mount(&server)
        .await;
    let c = client(&server);

    let before = chrono::Utc::now().timestamp_millis();
    let all = c
        .sec
        .filings
        .iterate(SecFilingsParams {
            market: Some("xyz:NVDA".into()),
            ..Default::default()
        })
        .unwrap()
        .collect_all()
        .await
        .unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].accession, NVDA_8K);
    assert_eq!(all[1].accession, FORM_3);

    let sent = requests(&server).await;
    assert_eq!(sent.len(), 2);
    let end = sent[0].1["end"].parse::<i64>().unwrap();
    assert!(
        end >= before,
        "end is fixed to now before the first request"
    );
    assert_eq!(sent[0].1["market"], "xyz:NVDA");
    assert!(!sent[0].1.contains_key("cursor"));
    // Every page sends the same window and filters, plus the cursor.
    let mut second = sent[1].1.clone();
    assert_eq!(second.remove("cursor").as_deref(), Some(cursor));
    assert_eq!(second, sent[0].1);

    // list() sends the cursor it is given.
    c.sec
        .filings
        .list(SecFilingsParams {
            cursor: Some(cursor.into()),
            ..Default::default()
        })
        .await
        .unwrap();
    let last = requests(&server).await.pop().unwrap();
    assert_eq!(last.1, query(&[("cursor", cursor)]));
}

/// NVIDIA's Q3 FY2017 10-Q (accepted 2016-11-22 16:29:33 ET), an older
/// filing for the walk below.
fn nvda_10q_2016() -> Value {
    json!({
        "accession": "0001045810-16-000353",
        "form": "10-Q",
        "items": [],
        "accepted_at": "2016-11-22T21:29:33.000Z",
        "accepted_at_ms": 1_479_850_173_000_i64,
        "filed_date": "2016-11-22",
        "period_of_report": "2016-10-30",
        "observed_at": null,
        "observed_at_ms": null,
        "companies": [{"cik": 1045810, "name": "NVIDIA CORP"}],
        "primary_document": "nvda2017q310q.htm",
        "size_bytes": 8076804,
        "is_xbrl": true,
        "is_inline_xbrl": false,
        "url": "https://www.sec.gov/Archives/edgar/data/1045810/000104581016000353/nvda2017q310q.htm",
        "index_url": "https://www.sec.gov/Archives/edgar/data/1045810/000104581016000353/0001045810-16-000353-index.htm"
    })
}

#[tokio::test]
async fn a_company_walk_continues_through_an_empty_page() {
    let server = MockServer::start().await;
    // With a company and no start, each page reads one bounded window; a
    // window with nothing in it is an empty page whose cursor walks on (here
    // the edge of the 1,460-day window before the 8-K).
    let after_8k = "1794950451000_0001045810-26-000088";
    let edge = "1668806450999_9999999999-99-999999";
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(
            move |r: &Request| match sent(r).get("cursor").map(String::as_str) {
                None => ok(json!([nvda_8k()]), page_meta(1, Some(after_8k))),
                Some(c) if c == after_8k => ok(json!([]), page_meta(0, Some(edge))),
                Some(c) if c == edge => ok(json!([nvda_10q_2016()]), page_meta(1, None)),
                Some(_) => ResponseTemplate::new(500),
            },
        )
        .mount(&server)
        .await;
    let c = client(&server);
    let mut pages = c
        .sec
        .filings
        .iterate(SecFilingsParams {
            ticker: Some("NVDA".into()),
            limit: Some(1),
            ..Default::default()
        })
        .unwrap();
    let mut sizes = vec![];
    let mut accessions = vec![];
    while let Some(page) = pages.next_page().await.unwrap() {
        sizes.push((page.data.len(), page.has_more));
        accessions.extend(page.data.into_iter().map(|f| f.accession));
    }
    assert_eq!(sizes, vec![(1, true), (0, true), (1, false)]);
    assert_eq!(accessions, vec![NVDA_8K, "0001045810-16-000353"]);

    let sent = requests(&server).await;
    assert_eq!(sent.len(), 3);
    let end = sent[0].1["end"].clone();
    for (i, cursor) in [None, Some(after_8k), Some(edge)].into_iter().enumerate() {
        let q = &sent[i].1;
        assert!(
            !q.contains_key("start"),
            "no start is sent: the walk needs none"
        );
        assert_eq!(q["ticker"], "NVDA");
        assert_eq!(q["end"], end);
        assert_eq!(q.get("cursor").map(String::as_str), cursor);
    }
}

#[tokio::test]
async fn a_company_walk_reads_a_run_of_empty_pages_to_the_last() {
    // The shape of NVIDIA's 10-K walk (ticker NVDA, form 10-K, limit 200):
    // twelve windows of up to 1,460 days, the last five empty, and only the
    // twelfth with has_more false.
    let server = MockServer::start().await;
    let sizes = [4usize, 4, 4, 4, 4, 4, 1, 0, 0, 0, 0, 0];
    let cursors: Vec<String> = (0..11i64)
        .map(|i| {
            format!(
                "{}_9999999999-99-999999",
                1_671_565_959_963 - i * 126_144_000_001
            )
        })
        .collect();
    let answers = cursors.clone();
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(move |r: &Request| {
            let i = match sent(r).get("cursor") {
                None => 0,
                Some(c) => match answers.iter().position(|x| x == c) {
                    Some(p) => p + 1,
                    None => return ResponseTemplate::new(500),
                },
            };
            let rows = Value::Array(vec![form_3(); sizes[i]]);
            ok(
                rows,
                page_meta(sizes[i], answers.get(i).map(String::as_str)),
            )
        })
        .mount(&server)
        .await;
    let mut pages = client(&server)
        .sec
        .filings
        .iterate(SecFilingsParams {
            ticker: Some("NVDA".into()),
            form: vec!["10-K".into()],
            limit: Some(200),
            ..Default::default()
        })
        .unwrap();
    let mut seen = vec![];
    while let Some(page) = pages.next_page().await.unwrap() {
        seen.push((page.data.len(), page.has_more));
    }
    let expected: Vec<(usize, bool)> = sizes
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, i < 11))
        .collect();
    assert_eq!(seen, expected);
    assert_eq!(seen.iter().map(|(n, _)| n).sum::<usize>(), 25);
    let sent_cursors: Vec<Option<String>> = requests(&server)
        .await
        .into_iter()
        .map(|(_, q)| q.get("cursor").cloned())
        .collect();
    let mut want = vec![None];
    want.extend(cursors.into_iter().map(Some));
    assert_eq!(sent_cursors, want);
}

#[tokio::test]
async fn a_hip3_walk_continues_through_an_empty_page() {
    let server = MockServer::start().await;
    let edge = "1794950999999_9999999999-99-999999";
    Mock::given(method("GET"))
        .and(path("/v1/hyperliquid/hip3/filings"))
        .respond_with(
            move |r: &Request| match sent(r).get("cursor").map(String::as_str) {
                None => ok(json!([]), page_meta(0, Some(edge))),
                Some(c) if c == edge => ok(
                    json!([hip3_filing(
                        nvda_8k(),
                        json!([{"symbol": "xyz:NVDA", "cik": 1045810, "reaction": nvda_reaction()}])
                    )]),
                    page_meta(1, None),
                ),
                Some(_) => ResponseTemplate::new(500),
            },
        )
        .mount(&server)
        .await;
    let all = client(&server)
        .hyperliquid
        .hip3
        .filings
        .iterate(Hip3FilingsParams {
            symbol: Some("xyz:NVDA".into()),
            ..Default::default()
        })
        .unwrap()
        .collect_all()
        .await
        .unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].filing.accession, NVDA_8K);
    let sent = requests(&server).await;
    assert_eq!(sent.len(), 2);
    assert!(sent
        .iter()
        .all(|(_, q)| !q.contains_key("start") && q["symbol"] == "xyz:NVDA"));
}

#[tokio::test]
async fn an_explicit_start_over_the_plan_range_is_historical_range_exceeded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(error(
            400,
            "historical_range_exceeded",
            "Maximum range is 1460 days per request. Requested range is 3974 days. Ask for at most 1460 days at a time and page each window with meta.next_cursor, or pass ticker without start: the filings come newest first and meta.next_cursor pages back through the whole history.",
            json!({}),
        ))
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .filings
        .list(SecFilingsParams {
            ticker: Some("NVDA".into()),
            start: Some("2016-01-01T00:00:00Z".into()),
            end: Some("2026-11-18T00:00:00Z".into()),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(400));
    assert_eq!(err.error_code(), Some(&ErrorCode::HistoricalRangeExceeded));
}

#[tokio::test]
async fn one_filing_is_read_by_accession() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}")))
        .respond_with(ok(nvda_8k(), json!({"count": 1, "request_id": "req-1"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings/0001045810-26-999999"))
        .respond_with(error(
            404,
            "not_found",
            "No filing 0001045810-26-999999 is held.",
            json!({}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);

    let f = c.sec.filings.get(&format!(" {NVDA_8K} ")).await.unwrap();
    assert_eq!(f.accession, NVDA_8K);
    assert_eq!(f.items[1].code, "9.01");
    assert_eq!(f.observed_at, None);
    assert_eq!(f.observed_at_ms, None);

    let err = c.sec.filings.get("0001045810-26-999999").await.unwrap_err();
    assert_eq!(err.status(), Some(404));
    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
}

#[tokio::test]
async fn a_market_that_is_not_a_company_is_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings"))
        .respond_with(error(
            404,
            "not_found",
            "xyz:CL is not a company that files with the SEC (commodities, indexes, currencies, crypto and ETFs are not; GET /v1/sec/companies lists the markets that are).",
            json!({"param": "market"}),
        ))
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .filings
        .list(SecFilingsParams {
            market: Some("xyz:CL".into()),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
    match err {
        Error::Api { param, .. } => assert_eq!(param.as_deref(), Some("market")),
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn bad_arguments_are_refused_before_sending() {
    let c = offline_client();
    let refused = |r: oxarchive::Result<()>| match r {
        Err(Error::InvalidParam(m)) => m,
        other => panic!("expected InvalidParam, got {other:?}"),
    };

    let m = refused(
        c.sec
            .filings
            .list(SecFilingsParams {
                cik: Some("1045810".into()),
                ticker: Some("NVDA".into()),
                ..Default::default()
            })
            .await
            .map(|_| ()),
    );
    assert!(m.contains("cik and ticker"), "{m}");
    for limit in [0, SEC_FILINGS_MAX_LIMIT + 1] {
        refused(
            c.sec
                .filings
                .list(SecFilingsParams {
                    limit: Some(limit),
                    ..Default::default()
                })
                .await
                .map(|_| ()),
        );
        refused(
            c.hyperliquid
                .hip3
                .filings
                .list(Hip3FilingsParams {
                    limit: Some(limit),
                    ..Default::default()
                })
                .await
                .map(|_| ()),
        );
    }
    refused(
        c.sec
            .companies
            .list(SecCompaniesParams {
                limit: Some(SEC_COMPANIES_MAX_LIMIT + 1),
                ..Default::default()
            })
            .await
            .map(|_| ()),
    );
    refused(c.sec.filings.get("  ").await.map(|_| ()));
    for malformed in [
        "abc",
        "0001045810-26-00008",
        "0001045810_26_000088",
        "1045810-26-000088",
    ] {
        let m = refused(c.sec.filings.get(malformed).await.map(|_| ()));
        assert!(m.contains("accession number"), "{m}");
        refused(c.sec.filings.documents(malformed).await.map(|_| ()));
    }
    assert!(c
        .sec
        .filings
        .iterate(SecFilingsParams {
            ticker: Some("NVDA".into()),
            market: Some("xyz:NVDA".into()),
            ..Default::default()
        })
        .is_err());

    let m = refused(
        c.sec
            .facts
            .history(SecFactsParams {
                ticker: Some("NVDA".into()),
                ..Default::default()
            })
            .await
            .map(|_| ()),
    );
    assert!(m.contains("concept is required"), "{m}");
    let m = refused(
        c.sec
            .facts
            .history(SecFactsParams::new("NetIncomeLoss"))
            .await
            .map(|_| ()),
    );
    assert!(m.contains("cik or ticker"), "{m}");
    refused(
        c.sec
            .facts
            .history(SecFactsParams {
                cik: Some("1045810".into()),
                ticker: Some("NVDA".into()),
                ..SecFactsParams::new("NetIncomeLoss")
            })
            .await
            .map(|_| ()),
    );
}

// ---------------------------------------------------------------------------
// client.sec.facts
// ---------------------------------------------------------------------------

#[tokio::test]
async fn facts_are_read_as_known_at_as_of() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/facts"))
        .respond_with(|r: &Request| {
            let q = sent(r);
            // Before the Q3 10-Q that revised the quarter was accepted
            // (2016-11-22 21:29:33 UTC), the first-reported value; after it, the
            // revised one.
            let row = if q.get("as_of").map(String::as_str) == Some("1479848400000") {
                net_income(
                    196000000.0,
                    "0001045810-16-000275",
                    "Q1",
                    "2016-05-25",
                    "2016-05-25T20:55:13.000Z",
                    1_464_209_713_000,
                    1,
                )
            } else {
                net_income(
                    208000000.0,
                    "0001045810-16-000353",
                    "Q3",
                    "2016-11-22",
                    "2016-11-22T21:29:33.000Z",
                    1_479_850_173_000,
                    2,
                )
            };
            let mut meta = json!({"count": 1, "request_id": "req-1"});
            if let Some(t) = q.get("as_of") {
                let ms: i64 = t.parse().unwrap();
                meta["as_of"] = json!(chrono::DateTime::from_timestamp_millis(ms)
                    .unwrap()
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            }
            ok(json!([row]), meta)
        })
        .mount(&server)
        .await;
    let c = client(&server);

    let params = SecFactsParams {
        ticker: Some("NVDA".into()),
        unit: Some("USD".into()),
        start: Some("2016-04-01".into()),
        end: Some("2016-05-31".into()),
        as_of: Some("2016-11-22T21:00:00Z".into()),
        ..SecFactsParams::new("us-gaap:NetIncomeLoss")
    };
    let before = c.sec.facts.history(params.clone()).await.unwrap();
    let sent = requests(&server).await;
    assert_eq!(
        sent[0],
        (
            "/v1/sec/facts".to_string(),
            query(&[
                ("ticker", "NVDA"),
                ("concept", "us-gaap:NetIncomeLoss"),
                ("unit", "USD"),
                ("start", "1459468800000"),
                ("end", "1464652800000"),
                ("as_of", "1479848400000"),
            ])
        )
    );
    assert_eq!(
        before.meta.as_of.as_deref(),
        Some("2016-11-22T21:00:00.000Z")
    );
    let f = &before.data[0];
    assert_eq!(f.taxonomy, "us-gaap");
    assert_eq!(f.period_start.as_deref(), Some("2016-02-01"));
    assert_eq!(f.period_end, "2016-05-01");
    assert_eq!(f.value, 196_000_000.0);
    assert_eq!(f.accession, "0001045810-16-000275");
    assert_eq!(f.fy, Some(2017));
    assert_eq!(f.fp.as_deref(), Some("Q1"));
    assert_eq!(f.frame, None);
    assert_eq!(f.accepted_at_ms, Some(1_464_209_713_000));
    assert_eq!(f.reports, 1);
    assert!(!f.is_restated());

    let after = c
        .sec
        .facts
        .history(SecFactsParams {
            as_of: Some("2016-11-23T00:00:00Z".into()),
            ..params
        })
        .await
        .unwrap();
    let f = &after.data[0];
    assert_eq!(f.value, 208_000_000.0);
    assert_eq!(f.first_value, 196_000_000.0);
    assert_eq!(f.first_accession, "0001045810-16-000275");
    assert_eq!(f.reports, 2);
    assert!(f.is_restated());

    // A CIK keeps its leading zeros, and no as_of is sent unless given.
    c.sec
        .facts
        .history(SecFactsParams {
            cik: Some("0001045810".into()),
            ..SecFactsParams::new("NetIncomeLoss")
        })
        .await
        .unwrap();
    let last = requests(&server).await.pop().unwrap();
    assert_eq!(
        last.1,
        query(&[("cik", "0001045810"), ("concept", "NetIncomeLoss")])
    );
}

#[tokio::test]
async fn too_many_reports_is_an_invalid_parameter() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/facts"))
        .respond_with(error(
            400,
            "invalid_parameter",
            "More reports than one call returns: pass unit, or narrow start and end.",
            json!({"param": "start"}),
        ))
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .facts
        .history(SecFactsParams {
            cik: Some("1045810".into()),
            ..SecFactsParams::new("EntityCommonStockSharesOutstanding")
        })
        .await
        .unwrap_err();
    assert_eq!(err.error_code(), Some(&ErrorCode::InvalidParameter));
}

// ---------------------------------------------------------------------------
// client.sec.companies
// ---------------------------------------------------------------------------

#[tokio::test]
async fn companies_carry_their_markets() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/companies"))
        .respond_with(ok(
            json!([{
                "cik": 1045810,
                "name": "NVIDIA CORP",
                "tickers": ["NVDA"],
                "exchanges": ["Nasdaq"],
                "entity_type": "operating",
                "sic": "3674",
                "sic_description": "Semiconductors & Related Devices",
                "former_names": ["NVIDIA CORP/DE", "NVIDIA CORP/CA"],
                "markets": [
                    {"venue": "hip3", "symbol": "cash:NVDA"},
                    {"venue": "hip3", "symbol": "xyz:NVDA"}
                ]
            }]),
            json!({"count": 1, "request_id": "req-1"}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);
    let page = c
        .sec
        .companies
        .list(SecCompaniesParams {
            q: Some("nvidia".into()),
            limit: Some(5),
        })
        .await
        .unwrap();
    assert_eq!(
        requests(&server).await[0].1,
        query(&[("q", "nvidia"), ("limit", "5")])
    );
    let co = &page.data[0];
    assert_eq!(co.cik, 1_045_810);
    assert_eq!(co.tickers, vec!["NVDA"]);
    assert_eq!(co.sic, "3674");
    assert_eq!(co.former_names.len(), 2);
    assert_eq!(co.markets[1].venue, "hip3");
    assert_eq!(co.markets[1].symbol, "xyz:NVDA");

    // Without q: the companies that have a market; nothing is sent.
    c.sec
        .companies
        .list(SecCompaniesParams::default())
        .await
        .unwrap();
    assert!(requests(&server).await[1].1.is_empty());
}

// ---------------------------------------------------------------------------
// client.hyperliquid.hip3.filings
// ---------------------------------------------------------------------------

#[tokio::test]
async fn hip3_filings_carry_each_markets_reaction() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/hyperliquid/hip3/filings"))
        .respond_with(ok(
            json!([
                hip3_filing(nvda_8k(), json!([{"symbol": "xyz:NVDA", "cik": 1045810, "reaction": nvda_reaction()}])),
                hip3_filing(form_3(), json!([{"symbol": "xyz:NVDA", "cik": 1045810, "reaction": null}]))
            ]),
            json!({"count": 2, "request_id": "req-1", "has_more": false, "symbol": "xyz:NVDA", "venue": "hip3"}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);
    let page = c
        .hyperliquid
        .hip3
        .filings
        .list(Hip3FilingsParams {
            symbol: Some("xyz:NVDA".into()),
            form: vec!["8-K".into()],
            items: vec!["2.02".into(), "9.01".into()],
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(
        requests(&server).await[0],
        (
            "/v1/hyperliquid/hip3/filings".to_string(),
            query(&[
                ("symbol", "xyz:NVDA"),
                ("form", "8-K"),
                ("items", "2.02,9.01")
            ])
        )
    );
    assert!(!page.has_more);
    assert_eq!(page.meta.symbol.as_deref(), Some("xyz:NVDA"));
    assert_eq!(page.meta.venue.as_deref(), Some("hip3"));

    let f = &page.data[0];
    assert_eq!(f.filing.accession, NVDA_8K);
    assert_eq!(f.filing.observed_at, None);
    assert_eq!(f.filing.observed_at_ms, None);
    assert_eq!(f.filing.items[0].code, "2.02");
    let m = &f.markets[0];
    assert_eq!(m.symbol, "xyz:NVDA");
    assert_eq!(m.cik, 1_045_810);
    let r = m.reaction.as_ref().unwrap();
    assert!(r.is_final());
    assert_eq!(r.at.mid, Some(160.36));
    assert_eq!(r.at.move_pct, None);
    assert_eq!(r.at.book_time_ms, Some(ACCEPTED_MS));
    assert_eq!(r.after_5m.mid, Some(158.785));
    assert_eq!(r.after_5m.move_pct, Some(-0.98));
    assert_eq!(r.after_1h.move_pct, Some(-1.49));
    assert_eq!(
        r.after_24h.time.as_deref(),
        Some("2026-11-18T21:20:51.000Z")
    );
    assert_eq!(r.after_24h.mid, Some(151.45499999999998));
    assert_eq!(r.after_24h.move_pct, Some(-5.55));
    assert_eq!(r.next_open.time_ms, Some(1_795_012_200_000));
    assert_eq!(r.next_open.move_pct, Some(-0.71));

    // Not measured yet: no reaction at all.
    assert!(page.data[1].markets[0].reaction.is_none());
}

#[tokio::test]
async fn a_reaction_keeps_its_wire_keys_and_missing_mids_stay_none() {
    let mut v = nvda_reaction();
    v["status"] = json!("measuring");
    v["1h"] = json!({
        "time": "2026-11-17T22:20:51.000Z",
        "time_ms": 1_794_954_051_000_i64,
        "mid": null,
        "book_time": null,
        "book_time_ms": null,
        "move_pct": null
    });
    let r: SecReaction = serde_json::from_value(v).unwrap();
    assert!(!r.is_final());
    assert_eq!(r.after_1h.mid, None);
    assert_eq!(r.after_1h.move_pct, None);
    assert_eq!(r.after_1h.book_time, None);
    let back = serde_json::to_value(&r).unwrap();
    for key in ["at", "5m", "1h", "24h", "next_open"] {
        assert!(back.get(key).is_some(), "{key}");
    }
    assert!(back.get("after_5m").is_none());
}

#[tokio::test]
async fn a_start_before_the_hip3_book_names_the_coverage() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/hyperliquid/hip3/filings"))
        .respond_with(ok(
            json!([]),
            json!({
                "count": 0,
                "request_id": "req-1",
                "has_more": false,
                "coverage_from": "2026-02-16T16:57:00.000Z",
                "notice": "HIP-3 filings start with the HIP-3 order books; earlier filings of these companies are at /v1/sec/filings."
            }),
        ))
        .mount(&server)
        .await;
    let page = client(&server)
        .hyperliquid
        .hip3
        .filings
        .list(Hip3FilingsParams {
            start: Some("2026-01-01T00:00:00Z".into()),
            end: Some("2026-02-01T00:00:00Z".into()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(page.data.is_empty());
    assert_eq!(
        page.meta.coverage_from.as_deref(),
        Some("2026-02-16T16:57:00.000Z")
    );
    assert!(page
        .meta
        .notice
        .as_deref()
        .unwrap()
        .contains("/v1/sec/filings"));
}

// ---------------------------------------------------------------------------
// Plans
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_free_plan_refusal_names_the_plans() {
    let server = MockServer::start().await;
    let plans = json!(["build", "pro", "scale", "enterprise"]);
    for (route, datatype) in [
        ("/v1/sec/filings", "sec_filings"),
        ("/v1/sec/facts", "sec_facts"),
        ("/v1/hyperliquid/hip3/filings", "sec_filings"),
    ] {
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(error(
                403,
                "forbidden",
                "SEC filings are included with the Build, Pro, Scale and Enterprise plans. Upgrade at https://0xarchive.io/pricing.",
                json!({"datatype": datatype, "required_plans": plans, "upgrade_url": "https://0xarchive.io/pricing"}),
            ))
            .mount(&server)
            .await;
    }
    let c = client(&server);
    let errors = vec![
        (
            c.sec
                .filings
                .list(SecFilingsParams::default())
                .await
                .unwrap_err(),
            "sec_filings",
        ),
        (
            c.sec
                .facts
                .history(SecFactsParams {
                    ticker: Some("NVDA".into()),
                    ..SecFactsParams::new("NetIncomeLoss")
                })
                .await
                .unwrap_err(),
            "sec_facts",
        ),
        (
            c.hyperliquid
                .hip3
                .filings
                .list(Hip3FilingsParams::default())
                .await
                .unwrap_err(),
            "sec_filings",
        ),
    ];
    for (err, datatype) in errors {
        assert_eq!(err.status(), Some(403));
        assert_eq!(err.error_code(), Some(&ErrorCode::Forbidden));
        let plan = err.plan_required().expect(datatype);
        assert_eq!(plan.datatype.as_deref(), Some(datatype));
        assert_eq!(
            plan.required_plans,
            vec!["build", "pro", "scale", "enterprise"]
        );
        assert_eq!(
            plan.upgrade_url.as_deref(),
            Some("https://0xarchive.io/pricing")
        );
    }
}
