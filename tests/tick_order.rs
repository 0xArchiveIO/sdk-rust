//! Lighter tick deltas are applied in the API's (timestamp, sequence) order.

use oxarchive::types::{OrderBook, OrderbookDelta, ReconstructOptions, ReconstructedOrderBook};
use oxarchive::{reconstruct_final, reconstruct_orderbook};
use serde_json::json;
use wiremock::matchers::query_param_is_missing;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn delta(timestamp: i64, side: &str, price: f64, size: f64, sequence: i64) -> OrderbookDelta {
    OrderbookDelta {
        timestamp,
        side: side.into(),
        price,
        size,
        sequence,
    }
}

fn assert_final(book: &ReconstructedOrderBook) {
    let levels = |side: &[oxarchive::types::PriceLevel]| -> Vec<(String, String)> {
        side.iter().map(|l| (l.px.clone(), l.sz.clone())).collect()
    };
    let level = |px: &str, sz: &str| (px.to_string(), sz.to_string());
    assert_eq!(
        levels(&book.bids),
        [level("76.872", "5"), level("76.797", "1")]
    );
    assert_eq!(levels(&book.asks), [level("76.88", "4")]);
    assert_eq!(book.sequence, Some(43980));
}

#[test]
fn a_sequence_restart_keeps_time_order() {
    let checkpoint: OrderBook = serde_json::from_value(json!({
        "coin": "WTI",
        "timestamp": "2026-12-15T01:26:00Z",
        "bids": [{"px": "76.797", "sz": "1", "n": 1}],
        "asks": [{"px": "76.805", "sz": "1", "n": 1}]
    }))
    .unwrap();
    // `sequence` restarts between the second and the third delta.
    let mut deltas = vec![
        delta(1000, "bid", 76.798, 2.0, 1_279_889_068),
        delta(1000, "bid", 76.798, 3.0, 1_279_889_069),
        delta(2000, "ask", 76.805, 0.0, 43977),
        delta(2000, "ask", 76.88, 4.0, 43978),
        delta(2000, "bid", 76.798, 0.0, 43979),
        delta(2000, "bid", 76.872, 5.0, 43980),
    ];
    deltas.reverse();

    assert_final(&reconstruct_final(&checkpoint, &deltas, None));
    assert_final(
        reconstruct_orderbook(&checkpoint, &deltas, None)
            .last()
            .unwrap(),
    );
    let last_only = ReconstructOptions {
        emit_all: false,
        ..Default::default()
    };
    assert_final(
        reconstruct_orderbook(&checkpoint, &deltas, Some(last_only))
            .last()
            .unwrap(),
    );
}

#[tokio::test]
async fn depth_trims_the_output_not_the_book() {
    let server = MockServer::start().await;
    Mock::given(query_param_is_missing("depth"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "success": true,
            "data": {
                "checkpoint": {
                    "coin": "WTI", "timestamp": "2026-12-15T01:26:00Z",
                    "bids": [{"px": "76.797", "sz": "1", "n": 1}],
                    "asks": [{"px": "76.805", "sz": "1", "n": 1}]
                },
                "deltas": [
                    {"timestamp": 1000, "side": "bid", "price": 76.798, "size": 2.0, "sequence": 1},
                    {"timestamp": 2000, "side": "bid", "price": 76.798, "size": 0.0, "sequence": 2}
                ],
                "granularity": "tick", "next_cursor": null, "next_cursor_seq": null
            },
            "meta": {"count": 3, "request_id": "r", "has_more": false}
        })))
        .expect(2)
        .mount(&server)
        .await;
    let client = oxarchive::OxArchive::builder("test-key")
        .base_url(server.uri())
        .build()
        .unwrap();
    let book = &client.lighter.orderbook;
    for books in [
        book.collect_tick_history("WTI", 500_i64, 3000_i64, Some(1))
            .await
            .unwrap(),
        book.history_reconstructed("WTI", 500_i64, 3000_i64, Some(1), true)
            .await
            .unwrap(),
    ] {
        let bids: Vec<Vec<&str>> = books
            .iter()
            .map(|b| b.bids.iter().map(|l| l.px.as_str()).collect())
            .collect();
        assert_eq!(bids, [["76.797"], ["76.798"], ["76.797"]]);
    }
}
