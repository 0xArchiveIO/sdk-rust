use oxarchive::{
    OxArchive, WalletFillsParams, WalletPnlInterval, WalletPnlParams, WalletTransfersParams,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const WALLET: &str = "0x0123456789abcdef0123456789ABCDEF01234567";

fn fixtures() -> Value {
    serde_json::from_str(include_str!("fixtures/wallet_performance.json")).unwrap()
}

fn client(server: &MockServer) -> OxArchive {
    OxArchive::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap()
}

#[tokio::test]
async fn all_twelve_wallet_routes_keep_the_recorded_fields_and_meta() {
    let server = MockServer::start().await;
    let c = client(&server);
    let tape = fixtures();
    macro_rules! verify {
        ($resource:expr, $method:ident, $root:literal, $key:expr, $suffix:literal, $fixture:literal) => {{
            let wire = &tape[$fixture];
            Mock::given(method("GET"))
                .and(path(format!("/v1/{}/{}/{}", $root, $key, $suffix)))
                .and(query_param_is_missing("start"))
                .and(query_param_is_missing("end"))
                .respond_with(ResponseTemplate::new(200).set_body_json(wire))
                .expect(1)
                .mount(&server)
                .await;
            let page = $resource.$method($key, Default::default()).await.unwrap();
            assert_eq!(serde_json::to_value(page.data).unwrap(), wire["data"]);
            assert_eq!(page.meta.source.as_deref(), wire["meta"]["source"].as_str());
            assert_eq!(
                page.next_cursor.as_deref(),
                wire["meta"]["next_cursor"].as_str()
            );
            assert_eq!(
                page.meta.built_through.as_deref(),
                wire["meta"]["built_through"].as_str()
            );
        }};
    }
    let core = c.hyperliquid.wallets();
    let _: &oxarchive::resources::WalletsResource = &c.hyperliquid.wallets;
    let hip3: &oxarchive::resources::WalletsResource = &c.hyperliquid.hip3.wallets;
    let lighter = &c.lighter.accounts;
    let rh = &c.rh_lighter.accounts;
    verify!(core, pnl, "hyperliquid/wallets", WALLET, "pnl", "pnl");
    verify!(
        core,
        performance,
        "hyperliquid/wallets",
        WALLET,
        "performance",
        "perf"
    );
    verify!(core, fills, "hyperliquid/wallets", WALLET, "fills", "fills");
    verify!(
        core,
        transfers,
        "hyperliquid/wallets",
        WALLET,
        "transfers",
        "tr_H"
    );
    verify!(
        core,
        transfers_summary,
        "hyperliquid/wallets",
        WALLET,
        "transfers/summary",
        "trsum_W"
    );
    verify!(
        hip3,
        pnl,
        "hyperliquid/hip3/wallets",
        WALLET,
        "pnl",
        "h3_pnl"
    );
    verify!(
        hip3,
        performance,
        "hyperliquid/hip3/wallets",
        WALLET,
        "performance",
        "h3_perf"
    );
    verify!(
        hip3,
        fills,
        "hyperliquid/hip3/wallets",
        WALLET,
        "fills",
        "h3_fills_dex"
    );
    verify!(
        lighter,
        pnl,
        "lighter/accounts",
        9007199254740993_u64,
        "pnl",
        "li_ex_pnl"
    );
    verify!(
        lighter,
        performance,
        "lighter/accounts",
        7_u64,
        "performance",
        "lighter_perf"
    );
    verify!(
        rh,
        pnl,
        "rh-lighter/accounts",
        7_u64,
        "pnl",
        "rh-lighter_pnl"
    );
    verify!(
        rh,
        performance,
        "rh-lighter/accounts",
        7_u64,
        "performance",
        "rh-lighter_perf"
    );
}

#[tokio::test]
async fn iterators_pass_the_recorded_cursor_through_verbatim() {
    let server = MockServer::start().await;
    let c = client(&server);
    let tape = fixtures();
    let core = c.hyperliquid.wallets();
    let _: &oxarchive::resources::WalletsResource = &c.hyperliquid.wallets;
    let hip3: &oxarchive::resources::WalletsResource = &c.hyperliquid.hip3.wallets;
    macro_rules! check {
        ($pager:expr, $route:expr, $fixture:literal, $filter:literal, $value:literal) => {{
            let first = &tape[$fixture];
            let cursor = first["meta"]["next_cursor"].as_str().unwrap();
            Mock::given(method("GET"))
                .and(path($route))
                .and(query_param("start", "1797724800000"))
                .and(query_param("limit", "2"))
                .and(query_param($filter, $value))
                .and(query_param_is_missing("end"))
                .and(query_param_is_missing("cursor"))
                .respond_with(ResponseTemplate::new(200).set_body_json(first))
                .expect(1)
                .mount(&server)
                .await;
            Mock::given(method("GET"))
                .and(path($route))
                .and(query_param("start", "1797724800000"))
                .and(query_param("limit", "2"))
                .and(query_param($filter, $value))
                .and(query_param_is_missing("end"))
                .and(query_param("cursor", cursor))
                .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                    "success": true,
                    "data": [],
                    "meta": { "count": 0, "has_more": false }
                })))
                .expect(1)
                .mount(&server)
                .await;
            let mut pages = $pager.unwrap();
            let page = pages.next_page().await.unwrap().unwrap();
            assert_eq!(page.next_cursor.as_deref(), Some(cursor));
            assert_eq!(serde_json::to_value(page.data).unwrap(), first["data"]);
            assert!(pages.next_page().await.unwrap().unwrap().data.is_empty());
            assert!(pages.next_page().await.unwrap().is_none());
        }};
    }
    let start = Some("2026-12-20T00:00:00Z".into());
    check!(
        core.iterate_fills(
            WALLET,
            WalletFillsParams {
                start: start.clone(),
                limit: Some(2),
                symbol: Some("btc".into()),
                ..Default::default()
            }
        ),
        format!("/v1/hyperliquid/wallets/{WALLET}/fills"),
        "fills",
        "symbol",
        "BTC"
    );
    check!(
        hip3.iterate_fills(
            WALLET,
            WalletFillsParams {
                start: start.clone(),
                limit: Some(2),
                dex: Some("xyz".into()),
                ..Default::default()
            }
        ),
        format!("/v1/hyperliquid/hip3/wallets/{WALLET}/fills"),
        "h3_fills_dex",
        "dex",
        "xyz"
    );
    check!(
        core.iterate_transfers(
            WALLET,
            WalletTransfersParams {
                start,
                limit: Some(2),
                r#type: Some("send".into()),
                ..Default::default()
            }
        ),
        format!("/v1/hyperliquid/wallets/{WALLET}/transfers"),
        "tr_H",
        "type",
        "send"
    );
}

#[tokio::test]
async fn wide_pnl_window_uses_the_existing_api_error() {
    let server = MockServer::start().await;
    let fixture = fixtures();
    Mock::given(method("GET"))
        .and(path(format!("/v1/hyperliquid/wallets/{WALLET}/pnl")))
        .and(query_param("start", "0"))
        .and(query_param("end", "7257600000"))
        .and(query_param("interval", "1h"))
        .respond_with(ResponseTemplate::new(400).set_body_json(&fixture["1h_84"]))
        .expect(1)
        .mount(&server)
        .await;
    let failure = client(&server)
        .hyperliquid
        .wallets
        .pnl(
            WALLET,
            WalletPnlParams {
                start: Some(0_i64.into()),
                end: Some(7_257_600_000_i64.into()),
                interval: Some(WalletPnlInterval::Hour1),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(failure.status(), Some(400));
    assert!(failure.to_string().contains("more than 2000 buckets"));
}
