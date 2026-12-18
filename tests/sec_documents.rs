//! The text of SEC EDGAR filings: `client.sec.filings.documents()`,
//! `document()` and `document_text()`.
//!
//! Every call goes to a mock server, so the tests check the exact path and
//! query the SDK sends as well as how it parses the answer. The document
//! list is NVIDIA's results 8-K (0001045810-26-000088) as the API lists it
//! (`tests/fixtures/sec/nvda_8k_documents.json`). The text pages use only
//! the real first 160 characters of the press release (seq 2); where a page
//! stands for more text than that, it is marked as shortened.

use std::collections::BTreeMap;

use oxarchive::resources::sec::{SEC_DOCUMENT_MAX_LIMIT, SEC_DOCUMENT_MIN_LIMIT};
use oxarchive::{
    Error, ErrorCode, OxArchive, SecDocument, SecDocumentFormat, SecDocumentMarkup,
    SecDocumentParams, SecTextOmitted,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const NVDA_8K: &str = "0001045810-26-000088";
const RELEASE_URL: &str =
    "https://www.sec.gov/Archives/edgar/data/1045810/000104581026000088/q3fy27pr.htm";
/// The press release's full text length, in characters.
const RELEASE_TEXT_LENGTH: u64 = 25_330;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/sec/nvda_8k_documents.json")).unwrap()
}

/// The real first 160 characters of the press release's text.
fn release_start() -> String {
    fixture()["press_release_text_start"]
        .as_str()
        .unwrap()
        .to_string()
}

fn chars(s: &str, from: usize, to: usize) -> String {
    s.chars().skip(from).take(to - from).collect()
}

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

fn page_meta(next_cursor: Option<&str>) -> Value {
    let mut meta = json!({"count": 1, "request_id": "req-1", "has_more": next_cursor.is_some()});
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

/// A page of the press release's text in the API's shape.
fn release_page(text: &str, format: &str, offset: u64, length: u64, text_length: u64) -> Value {
    json!({
        "accession": NVDA_8K,
        "seq": 2,
        "type": "EX-99.1",
        "filename": "q3fy27pr.htm",
        "description": "EX-99.1",
        "markup": "html",
        "format": format,
        "text": text,
        "offset": offset,
        "length": length,
        "text_length": text_length,
        "text_truncated": false,
        "url": RELEASE_URL
    })
}

// ---------------------------------------------------------------------------
// documents()
// ---------------------------------------------------------------------------

#[tokio::test]
async fn documents_list_every_document_with_whether_its_text_is_held() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents")))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture()["body"].clone()))
        .mount(&server)
        .await;
    let docs = client(&server)
        .sec
        .filings
        .documents(&format!(" {NVDA_8K} "))
        .await
        .unwrap();
    assert_eq!(requests(&server).await[0].1, BTreeMap::new());
    assert_eq!(docs.data.len(), 15);
    assert!(!docs.has_more);

    let filing = &docs.data[0];
    assert_eq!(filing.seq, 1);
    assert_eq!(filing.doc_type, "8-K");
    assert_eq!(filing.text_length, 4_347);

    let release = &docs.data[1];
    assert_eq!(release.accession, NVDA_8K);
    assert_eq!(release.seq, 2);
    assert_eq!(release.doc_type, "EX-99.1");
    assert_eq!(release.filename.as_deref(), Some("q3fy27pr.htm"));
    assert_eq!(release.markup.as_deref(), Some("html"));
    assert_eq!(release.markup_kind(), Some(SecDocumentMarkup::Html));
    assert_eq!(release.size, 347_955);
    assert!(release.text_available);
    assert_eq!(release.text_length, RELEASE_TEXT_LENGTH);
    assert!(!release.text_truncated);
    assert_eq!(release.text_omitted, None);
    assert_eq!(release.omitted_reason(), None);
    assert_eq!(release.url, RELEASE_URL);

    let schema = docs
        .data
        .iter()
        .find(|d| d.doc_type == "EX-101.SCH")
        .unwrap();
    assert!(!schema.text_available);
    assert_eq!(schema.markup, None);
    assert_eq!(schema.markup_kind(), None);
    assert_eq!(schema.text_length, 0);
    assert_eq!(schema.omitted_reason(), Some(SecTextOmitted::Xbrl));

    let logo = docs.data.iter().find(|d| d.seq == 8).unwrap();
    assert_eq!(logo.doc_type, "GRAPHIC");
    assert_eq!(logo.description.as_deref(), Some("NVDA LOGO"));
    assert_eq!(logo.omitted_reason(), Some(SecTextOmitted::Attachment));

    // A document SEC's index gives no description has none.
    let summary = docs.data.iter().find(|d| d.seq == 14).unwrap();
    assert_eq!(summary.filename.as_deref(), Some("FilingSummary.xml"));
    assert_eq!(summary.description, None);

    // Sequence numbers are SEC's own, with gaps.
    let seqs: Vec<u32> = docs.data.iter().map(|d| d.seq).collect();
    assert_eq!(
        seqs,
        vec![1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 14, 16, 17, 18]
    );
    let held: Vec<u32> = docs
        .data
        .iter()
        .filter(|d| d.text_available)
        .map(|d| d.seq)
        .collect();
    assert_eq!(held, vec![1, 2, 3, 4]);
}

#[test]
fn unknown_values_are_kept_and_read_as_none() {
    let mut row = fixture()["body"]["data"][7].clone();
    row["text_omitted"] = json!("a_future_reason");
    row["markup"] = json!("a_future_markup");
    let doc: SecDocument = serde_json::from_value(row).unwrap();
    assert_eq!(doc.text_omitted.as_deref(), Some("a_future_reason"));
    assert_eq!(doc.omitted_reason(), None);
    assert_eq!(doc.markup_kind(), None);
    for o in SecTextOmitted::ALL {
        assert_eq!(SecTextOmitted::from_wire(o.as_str()), Some(o));
    }
    for m in SecDocumentMarkup::ALL {
        assert_eq!(SecDocumentMarkup::from_wire(m.as_str()), Some(m));
    }
    for f in SecDocumentFormat::ALL {
        assert_eq!(SecDocumentFormat::from_wire(f.as_str()), Some(f));
    }
    // The wire key is `type`.
    let back = serde_json::to_value(&doc).unwrap();
    assert_eq!(back["type"], "GRAPHIC");
    assert!(back.get("doc_type").is_none());
}

#[tokio::test]
async fn a_filing_whose_text_is_not_held_is_an_empty_list_that_says_why() {
    let server = MockServer::start().await;
    // An illustrative accession number of a filing older than the text archive.
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings/0000000001-90-000001/documents"))
        .respond_with(ok(
            json!([]),
            json!({
                "count": 0,
                "request_id": "req-1",
                "notice": "The text of this filing is not held. New filings are read within about a minute of acceptance, and every filing in SEC's daily feed archive, which starts on 1995-09-15 (with some filings back to 1992) and has no files for 1996-04-01 to 1996-09-30. SEC's own copy is at the filing's index page.",
                "coverage_from": "1992-07-28T04:00:00.000Z"
            }),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/sec/filings/0001045810-26-999999/documents"))
        .respond_with(error(
            404,
            "not_found",
            "No filing 0001045810-26-999999 is held.",
            json!({}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);
    let docs = c
        .sec
        .filings
        .documents("0000000001-90-000001")
        .await
        .unwrap();
    assert!(docs.data.is_empty());
    assert!(docs
        .meta
        .notice
        .as_deref()
        .unwrap()
        .starts_with("The text of this filing is not held."));
    assert_eq!(
        docs.meta.coverage_from.as_deref(),
        Some("1992-07-28T04:00:00.000Z")
    );

    let err = c
        .sec
        .filings
        .documents("0001045810-26-999999")
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(404));
    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
}

// ---------------------------------------------------------------------------
// document() and document_text()
// ---------------------------------------------------------------------------

#[tokio::test]
async fn one_page_of_a_document_is_read_with_its_format_and_cursor() {
    let server = MockServer::start().await;
    let first = release_start();
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents/2")))
        .respond_with(move |r: &Request| {
            let q = sent(r);
            let format = q
                .get("format")
                .cloned()
                .unwrap_or_else(|| "text".to_string());
            // Shortened: this page holds 1,000 characters of the text; only the
            // real first 160 are reproduced here.
            ok(
                release_page(&first, &format, 0, 1_000, RELEASE_TEXT_LENGTH),
                page_meta(Some("c1000")),
            )
        })
        .mount(&server)
        .await;
    let c = client(&server);

    let page = c
        .sec
        .filings
        .document(
            NVDA_8K,
            2,
            SecDocumentParams {
                limit: Some(SEC_DOCUMENT_MIN_LIMIT),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(requests(&server).await[0].1, query(&[("limit", "1000")]));
    assert!(page.has_more);
    assert_eq!(page.next_cursor.as_deref(), Some("c1000"));
    let t = &page.data;
    assert_eq!(t.accession, NVDA_8K);
    assert_eq!(t.seq, 2);
    assert_eq!(t.doc_type, "EX-99.1");
    assert_eq!(t.markup_kind(), Some(SecDocumentMarkup::Html));
    assert_eq!(t.format_kind(), Some(SecDocumentFormat::Text));
    assert!(t
        .text
        .starts_with("NVIDIA Announces Financial Results for Third Quarter Fiscal 2027\n"));
    assert_eq!(t.offset, 0);
    assert_eq!(t.length, 1_000);
    assert_eq!(t.text_length, RELEASE_TEXT_LENGTH);
    assert_eq!(t.url, RELEASE_URL);

    // The next page: the cursor passed back with the same format.
    c.sec
        .filings
        .document(
            NVDA_8K,
            2,
            SecDocumentParams {
                format: Some(SecDocumentFormat::Original),
                cursor: Some("c1000".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        requests(&server).await[1],
        (
            format!("/v1/sec/filings/{NVDA_8K}/documents/2"),
            query(&[("format", "original"), ("cursor", "c1000")])
        )
    );
}

#[tokio::test]
async fn document_text_follows_the_cursor_and_joins_the_pages() {
    let server = MockServer::start().await;
    let start = release_start();
    let pages = start.clone();
    // The mock serves the real first 160 characters as if they were the whole
    // text, in two pages of 80, to check how the pages are joined.
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents/2")))
        .respond_with(move |r: &Request| {
            if sent(r).get("cursor").map(String::as_str) == Some("c80") {
                ok(
                    release_page(&chars(&pages, 80, 160), "text", 80, 80, 160),
                    page_meta(None),
                )
            } else {
                ok(
                    release_page(&chars(&pages, 0, 80), "text", 0, 80, 160),
                    page_meta(Some("c80")),
                )
            }
        })
        .mount(&server)
        .await;
    let c = client(&server);

    let params = SecDocumentParams {
        format: Some(SecDocumentFormat::Text),
        limit: Some(SEC_DOCUMENT_MAX_LIMIT),
        cursor: None,
    };
    let whole = c
        .sec
        .filings
        .document_text(NVDA_8K, 2, params)
        .await
        .unwrap();
    assert_eq!(whole.text, start);
    assert_eq!(whole.text.chars().count(), 160);
    assert_eq!(whole.offset, 0);
    assert_eq!(whole.length, 160);
    assert_eq!(whole.text_length, 160);

    let sent = requests(&server).await;
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].1,
        query(&[("format", "text"), ("limit", "1000000")])
    );
    assert_eq!(
        sent[1].1,
        query(&[("format", "text"), ("limit", "1000000"), ("cursor", "c80")])
    );

    // From a cursor: only the rest.
    let rest = c
        .sec
        .filings
        .document_text(
            NVDA_8K,
            2,
            SecDocumentParams {
                cursor: Some("c80".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(rest.text, chars(&start, 80, 160));
    assert_eq!(rest.offset, 80);
    assert_eq!(requests(&server).await.len(), 3);
}

#[tokio::test]
async fn a_repeated_cursor_fails_instead_of_looping() {
    let server = MockServer::start().await;
    let start = release_start();
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents/2")))
        .respond_with(move |_: &Request| {
            ok(
                release_page(&chars(&start, 0, 80), "text", 0, 80, 160),
                page_meta(Some("c80")),
            )
        })
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .filings
        .document_text(NVDA_8K, 2, SecDocumentParams::default())
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Deserialize(_)), "{err:?}");
    assert_eq!(requests(&server).await.len(), 2);
}

#[tokio::test]
async fn a_document_without_text_is_not_found_and_names_secs_copy() {
    let server = MockServer::start().await;
    let message = "Document 8 of filing 0001045810-26-000088 has no text held (attachment: an image, PDF, spreadsheet or archive). SEC's copy: https://www.sec.gov/Archives/edgar/data/1045810/000104581026000088/nvdalogoa19.jpg";
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents/8")))
        .respond_with(error(404, "not_found", message, json!({})))
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .filings
        .document(NVDA_8K, 8, SecDocumentParams::default())
        .await
        .unwrap_err();
    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
    match err {
        Error::Api { message: m, .. } => assert!(m.ends_with("nvdalogoa19.jpg"), "{m}"),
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
            .document(NVDA_8K, 0, SecDocumentParams::default())
            .await
            .map(|_| ()),
    );
    assert!(m.contains("seq"), "{m}");
    for limit in [SEC_DOCUMENT_MIN_LIMIT - 1, SEC_DOCUMENT_MAX_LIMIT + 1] {
        let m = refused(
            c.sec
                .filings
                .document(
                    NVDA_8K,
                    2,
                    SecDocumentParams {
                        limit: Some(limit),
                        ..Default::default()
                    },
                )
                .await
                .map(|_| ()),
        );
        assert!(m.contains("1000 and 1000000"), "{m}");
    }
    refused(c.sec.filings.documents(" ").await.map(|_| ()));
    refused(
        c.sec
            .filings
            .document_text("", 2, SecDocumentParams::default())
            .await
            .map(|_| ()),
    );
}

#[tokio::test]
async fn a_free_plan_refusal_names_the_plans() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sec/filings/{NVDA_8K}/documents")))
        .respond_with(error(
            403,
            "forbidden",
            "SEC filing text is included with the Build, Pro, Scale and Enterprise plans. Upgrade at https://0xarchive.io/pricing.",
            json!({
                "datatype": "sec_documents",
                "required_plans": ["build", "pro", "scale", "enterprise"],
                "upgrade_url": "https://0xarchive.io/pricing"
            }),
        ))
        .mount(&server)
        .await;
    let err = client(&server)
        .sec
        .filings
        .documents(NVDA_8K)
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(403));
    let plan = err.plan_required().unwrap();
    assert_eq!(plan.datatype.as_deref(), Some("sec_documents"));
    assert_eq!(
        plan.required_plans,
        vec!["build", "pro", "scale", "enterprise"]
    );
}
