//! Sports odds (`client.sports`): leagues, venues, coverage, events and odds.
//!
//! Every call goes to a mock server, so the tests check the exact path and
//! query the SDK sends as well as how it parses the answer. The response
//! bodies are shaped like the API's JSON for these routes (version
//! 2026-10-01), field for field.

use std::collections::BTreeMap;

use oxarchive::resources::sports::{SPORTS_EVENTS_MAX_LIMIT, SPORTS_HISTORY_MAX_LIMIT};
use oxarchive::types::Timestamp;
use oxarchive::{
    Error, ErrorCode, OxArchive, SportsCoverageParams, SportsEventStatus, SportsEventsParams,
    SportsLines, SportsMarketFilter, SportsOddsHistoryParams, SportsOddsParams, SportsOutcomes,
};
use serde_json::{json, Value};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const EVENT_ID: &str = "0b9f6c1e-4d7a-4c55-9a43-2f1d8e6b7a10";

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

fn ms(t: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(t)
        .unwrap()
        .timestamp_millis()
}

fn ok(data: Value, meta: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"success": true, "data": data, "meta": meta}))
}

fn list_meta(count: usize) -> Value {
    json!({"count": count, "request_id": "req-1"})
}

fn page_meta(count: usize, next_cursor: Option<&str>) -> Value {
    let mut meta = json!({"count": count, "request_id": "req-1", "has_more": next_cursor.is_some()});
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

/// The query a request carried.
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

fn event(event_id: &str) -> Value {
    json!({
        "event_id": event_id,
        "slug": "nfl-2026-12-08-buf-at-kc",
        "league": "nfl",
        "league_name": "NFL",
        "sport": "american_football",
        "home": {"team_id": "nfl:kc", "name": "Kansas City Chiefs", "short": null, "abbr": "KC"},
        "away": {"team_id": "nfl:buf", "name": "Buffalo Bills", "short": null, "abbr": "BUF"},
        "home_known": true,
        "neutral_site": null,
        "scheduled_start": "2026-12-08T01:15:00.000Z",
        "scheduled_start_ms": ms("2026-12-08T01:15:00Z"),
        "status": "scheduled",
        "venues": [
            {"venue": "kalshi", "venue_event_id": "KXNFLGAME-26DEC07BUFKC", "method": "structured", "confidence": 0.98},
            {"venue": "polymarket", "venue_event_id": "nfl-buf-kc-2026-12-07", "method": "external_id", "confidence": 1.0}
        ]
    })
}

fn outcome(side: &str, line: Option<f64>, market_id: &str, outcome_id: &str) -> Value {
    json!({
        "side": side,
        "line": line,
        "negated": false,
        "market_id": market_id,
        "outcome_id": outcome_id,
        "status": "open",
        "phase": "pre",
        "prob": 0.62,
        "decimal": 1.6129,
        "american": -163,
        "bid_prob": 0.61,
        "price_native": 0.62,
        "price_format": "probability",
        "fee_adjusted": {"prob": 0.6371, "decimal": 1.5696, "basis": "published", "schedule": "kalshi-2026-10-24"},
        "time": null,
        "time_ms": null,
        "observed_at": "2026-12-07T15:00:01.250Z",
        "observed_at_ms": ms("2026-12-07T15:00:01.250Z")
    })
}

fn odds() -> Value {
    let mut hip4 = outcome("home", None, "4120", "0");
    hip4["fee_adjusted"] = Value::Null;
    hip4["time"] = json!("2026-12-07T15:00:00.412Z");
    hip4["time_ms"] = json!(ms("2026-12-07T15:00:00.412Z"));
    hip4["observed_at"] = Value::Null;
    hip4["observed_at_ms"] = Value::Null;
    hip4["bn"] = json!(812_345_678_u64);
    hip4["block_time"] = json!("2026-12-07T15:00:00.412Z");
    hip4["block_time_ms"] = json!(ms("2026-12-07T15:00:00.412Z"));
    let mut away = outcome("away", Some(2.5), "KXNFLSPREAD-KC2", "no");
    away["prob"] = json!(0.39);
    json!({
        "event_id": EVENT_ID,
        "venues": [
            {
                "venue": "hip4", "venue_name": "HIP-4", "venue_event_ids": ["#4120"], "collected": true,
                "markets": [{"market_type": "moneyline", "line": null, "main": true, "outcomes": [hip4]}]
            },
            {
                "venue": "kalshi", "venue_name": "Kalshi", "venue_event_ids": ["KXNFLGAME-26DEC07BUFKC"],
                "collected": true,
                "markets": [{
                    "market_type": "spread", "line": -2.5, "main": true,
                    "outcomes": [outcome("home", Some(-2.5), "KXNFLSPREAD-KC2", "yes"), away]
                }]
            },
            {
                "venue": "polymarket", "venue_name": "Polymarket",
                "venue_event_ids": ["nfl-buf-kc-2026-12-07"], "collected": false, "markets": []
            }
        ]
    })
}

const NOTICE: &str =
    "Polymarket was not collecting at 2026-12-07T15:00:00.000Z; no prices are shown for it.";

fn change(kind: &str, at: &str, prob: Option<f64>) -> Value {
    let mut row = outcome("home", None, "KXNFLGAME-26DEC07BUFKC-KC", "yes");
    row["venue"] = json!("kalshi");
    row["market_type"] = json!("moneyline");
    row["kind"] = json!(kind);
    row["prob"] = json!(prob);
    row["status"] = json!(if kind == "removed" { "removed" } else { "open" });
    row["observed_at"] = json!(at);
    row["observed_at_ms"] = json!(ms(at));
    row
}

// ---------------------------------------------------------------------------
// Leagues, venues, coverage
// ---------------------------------------------------------------------------

#[tokio::test]
async fn leagues_and_venues_list_parse_every_field() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/leagues"))
        .respond_with(ok(
            json!([
                {"league": "nfl", "name": "NFL", "sport": "american_football", "way": 2,
                 "venues": ["hip4", "kalshi", "polymarket", "polymarket_us"]},
                {"league": "epl", "name": "Premier League", "sport": "soccer", "way": 3, "venues": ["kalshi"]}
            ]),
            list_meta(2),
        ))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/venues"))
        .respond_with(ok(
            json!([
                {"venue": "hip4", "name": "HIP-4", "kind": "prediction_market", "price_format": "probability",
                 "clock": "block", "has_bid": true, "fee_schedule": null,
                 "available_from": "2026-09-04T13:47:00.000Z", "available_from_ms": ms("2026-09-04T13:47:00Z")},
                {"venue": "kalshi", "name": "Kalshi", "kind": "prediction_market", "price_format": "probability",
                 "clock": "observed", "has_bid": true,
                 "fee_schedule": {"schedule": "kalshi-2026-10-24", "effective_from": "2026-10-24", "source": "Kalshi fee schedule"},
                 "available_from": null, "available_from_ms": null}
            ]),
            list_meta(2),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let c = client(&server);

    let leagues = c.sports.leagues.list().await.unwrap();
    let venues = c.sports.venues.list().await.unwrap();

    assert_eq!(leagues.len(), 2);
    assert_eq!((leagues[0].league.as_str(), leagues[0].way), ("nfl", 2));
    assert_eq!(leagues[0].venues, ["hip4", "kalshi", "polymarket", "polymarket_us"]);
    assert_eq!((leagues[1].sport.as_str(), leagues[1].way), ("soccer", 3));

    assert_eq!(venues[0].clock, "block");
    assert!(venues[0].fee_schedule.is_none());
    assert_eq!(venues[0].available_from.as_deref(), Some("2026-09-04T13:47:00.000Z"));
    assert_eq!(venues[0].available_from_ms, Some(ms("2026-09-04T13:47:00Z")));
    let fee = venues[1].fee_schedule.as_ref().unwrap();
    assert_eq!((fee.schedule.as_str(), fee.effective_from.as_str()), ("kalshi-2026-10-24", "2026-10-24"));
    assert_eq!((venues[1].available_from.as_deref(), venues[1].available_from_ms), (None, None));

    for (p, q) in requests(&server).await {
        assert!(q.is_empty(), "{p} sent a query: {q:?}");
    }
}

#[tokio::test]
async fn coverage_joins_venues_sends_the_window_and_parses_gaps() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/coverage"))
        .respond_with(ok(
            json!([{
                "venue": "kalshi", "name": "Kalshi",
                "available_from": "2026-12-04T17:12:00.000Z", "available_from_ms": ms("2026-12-04T17:12:00Z"),
                "gaps": [
                    {"from": "2026-12-05T03:10:00.000Z", "from_ms": ms("2026-12-05T03:10:00Z"),
                     "to": "2026-12-05T03:40:00.000Z", "to_ms": ms("2026-12-05T03:40:00Z"), "reason": "not_collected"},
                    {"from": "2026-12-06T09:00:00.000Z", "from_ms": ms("2026-12-06T09:00:00Z"),
                     "to": null, "to_ms": null, "reason": "incomplete"}
                ]
            }]),
            list_meta(1),
        ))
        .mount(&server)
        .await;
    let c = client(&server);

    let rows = c
        .sports
        .coverage
        .get(SportsCoverageParams {
            venues: vec!["kalshi".into(), " polymarket ".into(), " ".into()],
            start: Some("2026-12-01".into()),
            end: Some(Timestamp::Millis(ms("2026-12-07T00:00:00Z"))),
        })
        .await
        .unwrap();
    c.sports.coverage.get(SportsCoverageParams::default()).await.unwrap();

    let start = ms("2026-12-01T00:00:00Z").to_string();
    let end = ms("2026-12-07T00:00:00Z").to_string();
    assert_eq!(
        requests(&server).await,
        vec![
            (
                "/v1/sports/coverage".to_string(),
                query(&[("venues", "kalshi,polymarket"), ("start", &start), ("end", &end)])
            ),
            ("/v1/sports/coverage".to_string(), query(&[])),
        ]
    );
    let gaps = &rows[0].gaps;
    assert_eq!((gaps[0].from_ms, gaps[0].reason.as_str()), (ms("2026-12-05T03:10:00Z"), "not_collected"));
    assert_eq!(gaps[0].to.as_deref(), Some("2026-12-05T03:40:00.000Z"));
    assert_eq!((gaps[1].to.as_deref(), gaps[1].to_ms, gaps[1].reason.as_str()), (None, None, "incomplete"));
}

// ---------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------

#[tokio::test]
async fn events_list_sends_every_filter_and_parses_the_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/events"))
        .respond_with(ok(json!([event(EVENT_ID)]), page_meta(1, Some("se1.abc"))))
        .mount(&server)
        .await;

    let page = client(&server)
        .sports
        .events
        .list(SportsEventsParams {
            league: Some("nfl".into()),
            status: Some(SportsEventStatus::Scheduled),
            venue: Some("kalshi".into()),
            start: Some("2026-12-07T00:00:00Z".into()),
            end: Some(Timestamp::Millis(ms("2026-12-14T00:00:00Z"))),
            cursor: None,
            limit: Some(50),
        })
        .await
        .unwrap();

    let start = ms("2026-12-07T00:00:00Z").to_string();
    let end = ms("2026-12-14T00:00:00Z").to_string();
    assert_eq!(
        requests(&server).await,
        vec![(
            "/v1/sports/events".to_string(),
            query(&[
                ("league", "nfl"),
                ("status", "scheduled"),
                ("venue", "kalshi"),
                ("start", &start),
                ("end", &end),
                ("limit", "50"),
            ])
        )]
    );
    assert!(page.has_more);
    assert_eq!(page.next_cursor.as_deref(), Some("se1.abc"));
    let e = &page.data[0];
    assert_eq!(e.event_id, EVENT_ID);
    assert_eq!((e.home.team_id.as_str(), e.home.name.as_deref()), ("nfl:kc", Some("Kansas City Chiefs")));
    assert_eq!((e.away.abbr.as_deref(), e.home.short.as_deref()), (Some("BUF"), None));
    assert!(e.home_known && e.neutral_site.is_none());
    assert_eq!(e.scheduled_start_ms, ms("2026-12-08T01:15:00Z"));
    assert_eq!(e.venues.len(), 2);
    assert_eq!((e.venues[0].method.as_str(), e.venues[0].confidence), ("structured", 0.98));
}

#[tokio::test]
async fn events_cursor_alone_is_sent_unchanged_without_a_window() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/events"))
        .respond_with(ok(json!([]), page_meta(0, None)))
        .mount(&server)
        .await;

    let page = client(&server)
        .sports
        .events
        .list(SportsEventsParams {
            league: Some("nfl".into()),
            cursor: Some("se1.abc".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    assert!(page.data.is_empty() && page.next_cursor.is_none());
    let sent = requests(&server).await;
    assert_eq!(sent, [("/v1/sports/events".to_string(), query(&[("league", "nfl"), ("cursor", "se1.abc")]))]);
}

#[tokio::test]
async fn events_iterate_resuming_from_a_cursor_adds_no_window() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/events"))
        .respond_with(ok(json!([event("e0000000-0000-4000-8000-000000000002")]), page_meta(1, None)))
        .mount(&server)
        .await;

    let events = client(&server)
        .sports
        .events
        .iterate(SportsEventsParams {
            cursor: Some("se1.p2".into()),
            ..Default::default()
        })
        .unwrap()
        .collect_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 1);
    let sent = requests(&server).await;
    assert_eq!(sent, [("/v1/sports/events".to_string(), query(&[("cursor", "se1.p2")]))]);
}

#[tokio::test]
async fn events_iterate_fixes_the_window_and_follows_every_cursor() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/sports/events"))
        .respond_with(|req: &Request| {
            let q = sent(req);
            match q.get("cursor").map(String::as_str) {
                None => ok(json!([event("e0000000-0000-4000-8000-000000000001")]), page_meta(1, Some("se1.p2"))),
                Some("se1.p2") => ok(json!([]), page_meta(0, Some("se1.p3"))),
                Some("se1.p3") => ok(json!([event("e0000000-0000-4000-8000-000000000003")]), page_meta(1, None)),
                Some(other) => panic!("unexpected cursor {other}"),
            }
        })
        .mount(&server)
        .await;

    let events = client(&server)
        .sports
        .events
        .iterate(SportsEventsParams {
            league: Some("nba".into()),
            limit: Some(1),
            ..Default::default()
        })
        .unwrap()
        .collect_all()
        .await
        .unwrap();

    assert_eq!(events.len(), 2);
    assert!(events[1].event_id.ends_with('3'));
    let sent = requests(&server).await;
    let starts: std::collections::BTreeSet<_> = sent.iter().map(|(_, q)| q["start"].clone()).collect();
    assert_eq!(starts.len(), 1, "every page must send the same start");
    let cursors: Vec<_> = sent.iter().map(|(_, q)| q.get("cursor").cloned()).collect();
    assert_eq!(cursors, [None, Some("se1.p2".to_string()), Some("se1.p3".to_string())]);
    assert!(sent.iter().all(|(_, q)| q["league"] == "nba" && q["limit"] == "1"));
}

#[tokio::test]
async fn event_get_parses_listings_odds_and_meta() {
    let server = MockServer::start().await;
    let mut detail = event(EVENT_ID);
    detail["venues"] = json!([{
        "venue": "kalshi", "venue_event_id": "KXNFLGAME-26DEC07BUFKC", "method": "structured", "confidence": 0.98,
        "venue_name": "Kalshi", "title": "Buffalo at Kansas City",
        "participant_a": "Kansas City", "participant_b": "Buffalo", "participant_a_is_home": true,
        "scheduled_start": "2026-12-08T01:15:00.000Z", "scheduled_start_ms": ms("2026-12-08T01:15:00Z"),
        "start_precision": "exact", "status": "scheduled"
    }]);
    detail["odds"] = json!({"venues": odds()["venues"]});
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/events/{EVENT_ID}")))
        .respond_with(ok(
            detail,
            json!({"count": 1, "request_id": "req-1", "event_id": EVENT_ID,
                   "as_of": "2026-12-07T15:00:00.000Z", "notice": NOTICE}),
        ))
        .expect(1)
        .mount(&server)
        .await;

    let resp = client(&server).sports.events.get(EVENT_ID).await.unwrap();

    let e = &resp.data;
    assert_eq!(e.venues[0].title.as_deref(), Some("Buffalo at Kansas City"));
    assert!(e.venues[0].participant_a_is_home);
    assert_eq!(e.venues[0].start_precision.as_deref(), Some("exact"));
    let venues: Vec<_> = e.odds.venues.iter().map(|v| v.venue.as_str()).collect();
    assert_eq!(venues, ["hip4", "kalshi", "polymarket"]);
    assert_eq!(resp.meta.event_id.as_deref(), Some(EVENT_ID));
    assert_eq!(resp.meta.as_of.as_deref(), Some("2026-12-07T15:00:00.000Z"));
    assert_eq!(resp.meta.notice.as_deref(), Some(NOTICE));
    assert!(!resp.has_more);
}

#[tokio::test]
async fn an_unknown_event_is_not_found_and_the_id_is_encoded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(error(
            404,
            "not_found",
            "No sports event 'a/b'. Event ids come from /v1/sports/events.",
            json!({}),
        ))
        .mount(&server)
        .await;

    let err = client(&server).sports.events.get(" a/b ").await.unwrap_err();

    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
    assert_eq!((err.status(), err.request_id()), (Some(404), Some("req-err")));
    let raw: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    assert_eq!(raw, ["/v1/sports/events/a%2Fb"]);
}

#[tokio::test]
async fn event_methods_refuse_an_empty_id_before_sending() {
    let c = offline_client();
    for id in ["", "   "] {
        let errs = [
            c.sports.events.get(id).await.unwrap_err(),
            c.sports.odds.current(id, SportsOddsParams::default()).await.unwrap_err(),
            c.sports.odds.get(id, None, SportsOddsParams::default()).await.unwrap_err(),
            c.sports
                .odds
                .history(id, SportsOddsHistoryParams::default())
                .await
                .unwrap_err(),
            c.sports
                .odds
                .iterate_history(id, SportsOddsHistoryParams::default())
                .unwrap_err(),
        ];
        for err in errs {
            assert!(matches!(err, Error::InvalidParam(ref m) if m.contains("event_id")), "{err}");
        }
    }
}

// ---------------------------------------------------------------------------
// Odds
// ---------------------------------------------------------------------------

#[tokio::test]
async fn odds_get_and_current_send_every_filter() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}")))
        .respond_with(ok(odds(), json!({"count": 3, "request_id": "req-1", "event_id": EVENT_ID})))
        .mount(&server)
        .await;
    let c = client(&server);

    c.sports
        .odds
        .get(
            EVENT_ID,
            Some("2026-12-07T15:00:00Z".into()),
            SportsOddsParams {
                market: Some(SportsMarketFilter::Spread),
                venues: vec!["kalshi".into(), "hip4".into()],
                lines: Some(SportsLines::All),
                outcomes: Some(SportsOutcomes::All),
            },
        )
        .await
        .unwrap();
    c.sports.odds.current(EVENT_ID, SportsOddsParams::default()).await.unwrap();
    c.sports
        .odds
        .current(
            EVENT_ID,
            SportsOddsParams {
                market: Some(SportsMarketFilter::Total),
                venues: vec!["kalshi".into()],
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let at = ms("2026-12-07T15:00:00Z").to_string();
    let route = format!("/v1/sports/odds/{EVENT_ID}");
    assert_eq!(
        requests(&server).await,
        vec![
            (
                route.clone(),
                query(&[
                    ("market", "spread"),
                    ("venues", "kalshi,hip4"),
                    ("lines", "all"),
                    ("outcomes", "all"),
                    ("timestamp", &at),
                ])
            ),
            (route.clone(), query(&[])),
            (route, query(&[("market", "total"), ("venues", "kalshi")])),
        ]
    );
}

#[tokio::test]
async fn odds_current_parses_markets_prices_clocks_and_meta() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}")))
        .respond_with(ok(
            odds(),
            json!({"count": 3, "request_id": "req-1", "event_id": EVENT_ID,
                   "as_of": "2026-12-07T15:00:00.000Z", "notice": NOTICE}),
        ))
        .mount(&server)
        .await;

    let resp = client(&server)
        .sports
        .odds
        .current(EVENT_ID, SportsOddsParams::default())
        .await
        .unwrap();

    let o = &resp.data;
    assert_eq!(o.event_id, EVENT_ID);
    let (hip4, kalshi, polymarket) = (&o.venues[0], &o.venues[1], &o.venues[2]);

    let ml = &hip4.markets[0];
    assert_eq!((ml.market_type.as_str(), ml.line, ml.main), ("moneyline", None, true));
    let yes = &ml.outcomes[0];
    assert_eq!(yes.bn, Some(812_345_678));
    assert_eq!(yes.block_time.as_deref(), Some("2026-12-07T15:00:00.412Z"));
    assert_eq!(yes.time, yes.block_time);
    assert_eq!((yes.observed_at.as_deref(), yes.observed_at_ms), (None, None));
    assert!(yes.fee_adjusted.is_none());
    assert!(hip4.other_outcomes.is_none());

    let spread = &kalshi.markets[0];
    assert_eq!(spread.line, Some(-2.5));
    let (home, away) = (&spread.outcomes[0], &spread.outcomes[1]);
    assert_eq!((home.side.as_str(), home.line, away.side.as_str(), away.line), ("home", Some(-2.5), "away", Some(2.5)));
    assert_eq!((home.prob, home.decimal, home.american, home.bid_prob), (Some(0.62), Some(1.6129), Some(-163), Some(0.61)));
    assert_eq!((home.price_native, home.price_format.as_str()), (Some(0.62), "probability"));
    let fee = home.fee_adjusted.as_ref().unwrap();
    assert_eq!((fee.basis.as_str(), fee.schedule.as_str()), ("published", "kalshi-2026-10-24"));
    assert_eq!((home.time.as_deref(), home.bn), (None, None));
    assert_eq!(away.prob, Some(0.39));

    assert!(!polymarket.collected && polymarket.markets.is_empty());

    assert_eq!(resp.meta.event_id.as_deref(), Some(EVENT_ID));
    assert_eq!(resp.meta.as_of.as_deref(), Some("2026-12-07T15:00:00.000Z"));
    assert_eq!(resp.meta.notice.as_deref(), Some(NOTICE));
}

#[tokio::test]
async fn odds_with_all_outcomes_parse_other_outcomes_and_coverage_from() {
    let server = MockServer::start().await;
    let mut no_side = outcome("home", None, "KXNFLGAME-26DEC07BUFKC-KC", "no");
    no_side["negated"] = json!(true);
    no_side["market_type"] = json!("moneyline");
    no_side["prob"] = json!(0.4);
    let mut venue = odds()["venues"][1].clone();
    venue["other_outcomes"] = json!([no_side]);
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}")))
        .respond_with(ok(
            json!({"event_id": EVENT_ID, "venues": [venue]}),
            json!({"count": 1, "request_id": "req-1", "event_id": EVENT_ID,
                   "as_of": "2026-08-01T00:00:00.000Z", "coverage_from": "2026-09-04T13:47:00.000Z",
                   "notice": "No data in the requested range."}),
        ))
        .mount(&server)
        .await;

    let resp = client(&server)
        .sports
        .odds
        .get(
            EVENT_ID,
            Some("2026-08-01".into()),
            SportsOddsParams {
                outcomes: Some(SportsOutcomes::All),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    let other = &resp.data.venues[0].other_outcomes.as_ref().unwrap()[0];
    assert_eq!((other.negated, other.market_type.as_deref(), other.prob), (true, Some("moneyline"), Some(0.4)));
    assert_eq!(resp.meta.coverage_from.as_deref(), Some("2026-09-04T13:47:00.000Z"));
}

#[tokio::test]
async fn odds_history_sends_the_window_and_parses_rows() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}/history")))
        .respond_with(ok(
            json!([
                change("new", "2026-12-07T12:00:00.000Z", Some(0.6)),
                change("change", "2026-12-07T12:00:05.000Z", Some(0.61)),
                change("removed", "2026-12-07T12:30:00.000Z", None)
            ]),
            json!({"count": 3, "request_id": "req-1", "event_id": EVENT_ID,
                   "has_more": true, "next_cursor": "sh1.xyz"}),
        ))
        .mount(&server)
        .await;

    let page = client(&server)
        .sports
        .odds
        .history(
            EVENT_ID,
            SportsOddsHistoryParams {
                market: Some(SportsMarketFilter::Moneyline),
                venues: vec!["kalshi".into()],
                outcomes: Some(SportsOutcomes::Canonical),
                start: Some("2026-12-07T12:00:00Z".into()),
                end: Some("2026-12-07T13:00:00Z".into()),
                cursor: None,
                limit: Some(3),
            },
        )
        .await
        .unwrap();

    let start = ms("2026-12-07T12:00:00Z").to_string();
    let end = ms("2026-12-07T13:00:00Z").to_string();
    assert_eq!(
        requests(&server).await,
        vec![(
            format!("/v1/sports/odds/{EVENT_ID}/history"),
            query(&[
                ("market", "moneyline"),
                ("venues", "kalshi"),
                ("outcomes", "canonical"),
                ("start", &start),
                ("end", &end),
                ("limit", "3"),
            ])
        )]
    );
    assert!(page.has_more);
    assert_eq!(page.next_cursor.as_deref(), Some("sh1.xyz"));
    assert_eq!(page.meta.event_id.as_deref(), Some(EVENT_ID));
    let kinds: Vec<_> = page
        .data
        .iter()
        .map(|r| (r.kind.as_str(), r.prob, r.status.as_str()))
        .collect();
    assert_eq!(kinds, [("new", Some(0.6), "open"), ("change", Some(0.61), "open"), ("removed", None, "removed")]);
    let first = &page.data[0];
    assert_eq!((first.venue.as_str(), first.market_type.as_str(), first.side.as_str()), ("kalshi", "moneyline", "home"));
    assert_eq!(first.observed_at_ms, Some(ms("2026-12-07T12:00:00Z")));
}

#[tokio::test]
async fn odds_history_cursor_alone_is_sent_unchanged_without_a_window() {
    let server = MockServer::start().await;
    let history = format!("/v1/sports/odds/{EVENT_ID}/history");
    Mock::given(method("GET"))
        .and(path(history.clone()))
        .respond_with(ok(json!([]), page_meta(0, None)))
        .mount(&server)
        .await;

    let sports = client(&server).sports;
    sports
        .odds
        .history(
            EVENT_ID,
            SportsOddsHistoryParams {
                cursor: Some("sh1.xyz".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    sports
        .odds
        .iterate_history(
            EVENT_ID,
            SportsOddsHistoryParams {
                market: Some(SportsMarketFilter::Spread),
                venues: vec!["kalshi".into()],
                cursor: Some("sh1.xyz".into()),
                ..Default::default()
            },
        )
        .unwrap()
        .collect_all()
        .await
        .unwrap();

    let sent = requests(&server).await;
    assert_eq!(
        sent,
        [
            (history.clone(), query(&[("cursor", "sh1.xyz")])),
            (history, query(&[("market", "spread"), ("venues", "kalshi"), ("cursor", "sh1.xyz")])),
        ]
    );
}

#[tokio::test]
async fn odds_iterate_history_fixes_end_and_follows_every_cursor() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}/history")))
        .respond_with(|req: &Request| {
            let q = sent(req);
            match q.get("cursor").map(String::as_str) {
                None => ok(json!([change("new", "2026-12-07T12:00:00.000Z", Some(0.6))]), page_meta(1, Some("sh1.p2"))),
                Some("sh1.p2") => ok(json!([]), page_meta(0, Some("sh1.p3"))),
                Some("sh1.p3") => ok(json!([change("change", "2026-12-07T12:00:05.000Z", Some(0.61))]), page_meta(1, None)),
                Some(other) => panic!("unexpected cursor {other}"),
            }
        })
        .mount(&server)
        .await;

    let rows = client(&server)
        .sports
        .odds
        .iterate_history(
            EVENT_ID,
            SportsOddsHistoryParams {
                venues: vec!["kalshi".into()],
                ..Default::default()
            },
        )
        .unwrap()
        .collect_all()
        .await
        .unwrap();

    let kinds: Vec<_> = rows.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, ["new", "change"]);
    let sent = requests(&server).await;
    let ends: std::collections::BTreeSet<_> = sent.iter().map(|(_, q)| q["end"].clone()).collect();
    assert_eq!(ends.len(), 1, "every page must send the same end");
    assert!(sent.iter().all(|(_, q)| !q.contains_key("start") && q["venues"] == "kalshi"));
    let cursors: Vec<_> = sent.iter().map(|(_, q)| q.get("cursor").cloned()).collect();
    assert_eq!(cursors, [None, Some("sh1.p2".to_string()), Some("sh1.p3".to_string())]);
}

// ---------------------------------------------------------------------------
// Validation and API errors
// ---------------------------------------------------------------------------

#[tokio::test]
async fn limits_out_of_range_are_refused_before_sending() {
    let c = offline_client();
    for limit in [0, SPORTS_EVENTS_MAX_LIMIT + 1] {
        let err = c
            .sports
            .events
            .list(SportsEventsParams {
                limit: Some(limit),
                ..Default::default()
            })
            .await
            .unwrap_err();
        assert!(matches!(err, Error::InvalidParam(ref m) if m.contains("between 1 and 1000")), "{err}");
    }
    let err = c
        .sports
        .odds
        .history(
            EVENT_ID,
            SportsOddsHistoryParams {
                limit: Some(SPORTS_HISTORY_MAX_LIMIT + 1),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidParam(ref m) if m.contains("between 1 and 5000")), "{err}");
    let err = c
        .sports
        .events
        .list(SportsEventsParams {
            venue: Some(" ".into()),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(err, Error::InvalidParam(ref m) if m.contains("venue")), "{err}");
}

#[tokio::test]
async fn an_unknown_venue_and_a_refused_cursor_keep_the_contract_fields() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}")))
        .respond_with(error(
            400,
            "invalid_parameter",
            "'nowhere' is not a sports venue here. Use one of: hip4, kalshi, polymarket, polymarket_us.",
            json!({"param": "venues", "valid_values": ["hip4", "kalshi", "polymarket", "polymarket_us"]}),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/v1/sports/odds/{EVENT_ID}/history")))
        .respond_with(error(
            400,
            "invalid_cursor",
            "Invalid cursor. Pass back meta.next_cursor from the previous page unchanged, with the same filters.",
            json!({"param": "cursor"}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);

    let err = c
        .sports
        .odds
        .current(
            EVENT_ID,
            SportsOddsParams {
                venues: vec!["nowhere".into()],
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.error_code(), Some(&ErrorCode::InvalidParameter));
    assert_eq!(err.param(), Some("venues"));
    assert_eq!(
        err.valid_values().unwrap(),
        ["hip4", "kalshi", "polymarket", "polymarket_us"]
    );

    let err = c
        .sports
        .odds
        .history(
            EVENT_ID,
            SportsOddsHistoryParams {
                end: Some("2026-12-07T13:00:00Z".into()),
                cursor: Some("sh1.stale".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.error_code(), Some(&ErrorCode::InvalidCursor));
    assert_eq!(err.param(), Some("cursor"));
}

const MERGED_INTO: &str = "5c2e8a47-1b3d-4f6e-8a90-7d1c2b3e4f50";

#[tokio::test]
async fn a_merged_event_names_the_event_it_was_merged_into() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(error(
            404,
            "not_found",
            &format!("Sports event {EVENT_ID} was merged into {MERGED_INTO}; use that id."),
            json!({"merged_into": MERGED_INTO}),
        ))
        .mount(&server)
        .await;
    let c = client(&server);

    let errs = [
        c.sports.events.get(EVENT_ID).await.unwrap_err(),
        c.sports
            .odds
            .current(EVENT_ID, SportsOddsParams::default())
            .await
            .unwrap_err(),
        c.sports
            .odds
            .history(EVENT_ID, SportsOddsHistoryParams::default())
            .await
            .unwrap_err(),
    ];
    for err in &errs {
        assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
        assert_eq!(err.status(), Some(404));
        assert_eq!(err.merged_into(), Some(MERGED_INTO));
    }
    match &errs[0] {
        Error::Api { details, .. } => {
            let details = details.as_deref().expect("details");
            assert_eq!(details.merged_into.as_deref(), Some(MERGED_INTO));
        }
        other => panic!("expected an API error, got {other:?}"),
    }
}

#[tokio::test]
async fn an_event_that_was_never_merged_has_no_merged_into() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(error(
            404,
            "not_found",
            "No sports event. Event ids come from /v1/sports/events.",
            json!({}),
        ))
        .mount(&server)
        .await;

    let err = client(&server).sports.events.get(EVENT_ID).await.unwrap_err();

    assert_eq!(err.error_code(), Some(&ErrorCode::NotFound));
    assert_eq!(err.merged_into(), None);
    assert_eq!(Error::InvalidParam("x".into()).merged_into(), None);
}

#[tokio::test]
async fn routes_that_are_not_on_yet_answer_route_not_found() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(error(404, "route_not_found", "No route for GET /v1/sports/leagues", json!({})))
        .mount(&server)
        .await;

    let err = client(&server).sports.leagues.list().await.unwrap_err();

    assert_eq!(err.error_code(), Some(&ErrorCode::RouteNotFound));
}

#[test]
fn wire_values_round_trip() {
    for m in SportsMarketFilter::ALL {
        assert_eq!(SportsMarketFilter::from_wire(m.as_str()), Some(m));
    }
    for l in SportsLines::ALL {
        assert_eq!(SportsLines::from_wire(l.as_str()), Some(l));
    }
    for o in SportsOutcomes::ALL {
        assert_eq!(SportsOutcomes::from_wire(o.as_str()), Some(o));
    }
    for s in SportsEventStatus::ALL {
        assert_eq!(SportsEventStatus::from_wire(s.as_str()), Some(s));
    }
    assert_eq!(SportsMarketFilter::from_wire("props"), None);
    assert_eq!(SportsEventStatus::from_wire("in_play"), None);
    let markets: Vec<_> = SportsMarketFilter::ALL.iter().map(|m| m.as_str()).collect();
    assert_eq!(markets, ["moneyline", "spread", "total"]);
}
