//! Write Hyperliquid BTC hourly candles for the last 7 full UTC days to a CSV file.
//!
//! ```bash
//! export OXARCHIVE_API_KEY=0xa_your_api_key   # free key: https://www.0xarchive.io/signup
//! cargo run --example candles_to_csv
//! ```
//!
//! Fuller project with a chart and a comparison against Hyperliquid's own API:
//! <https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-candles-to-csv>

use std::fmt::Write as _;

use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::types::CandleInterval;
use oxarchive::OxArchive;

const SYMBOL: &str = "BTC";
const DAYS: i64 = 7;

const DAY_MS: i64 = 86_400_000;

/// Whole UTC days that end before today, so the window also works on a Free key.
/// Range ends are inclusive, so the window stops one millisecond before today.
fn window(days: i64) -> (i64, i64) {
    let today = chrono::Utc::now().timestamp_millis() / DAY_MS * DAY_MS;
    (today - days * DAY_MS, today - 1)
}

fn day(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap()
        .format("%Y-%m-%d")
        .to_string()
}

#[tokio::main]
async fn main() -> oxarchive::Result<()> {
    let client =
        OxArchive::new(std::env::var("OXARCHIVE_API_KEY").expect("Set OXARCHIVE_API_KEY"))?;
    let (start, end) = window(DAYS);

    let mut candles = Vec::new();
    let mut cursor = None;
    loop {
        let page = client
            .hyperliquid
            .candles
            .history(
                SYMBOL,
                CandleHistoryParams {
                    start: start.into(),
                    end: end.into(),
                    cursor,
                    limit: Some(10_000),
                    interval: Some(CandleInterval::OneHour),
                },
            )
            .await?;
        candles.extend(page.data);
        if !page.has_more {
            break;
        }
        cursor = page.next_cursor;
    }

    let mut csv = String::from("timestamp,open,high,low,close,volume,quote_volume,trade_count\n");
    for c in &candles {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{}",
            c.timestamp,
            c.open,
            c.high,
            c.low,
            c.close,
            c.volume,
            c.quote_volume.as_deref().unwrap_or(""),
            c.trade_count.map(|n| n.to_string()).unwrap_or_default()
        );
    }
    let path = format!("hyperliquid_{SYMBOL}_1h.csv");
    std::fs::write(&path, csv).expect("write the CSV file");

    println!(
        "Wrote {} of {} hourly {SYMBOL} candles to {path}",
        candles.len(),
        DAYS * 24
    );
    println!("Window: {} 00:00 to {} 23:59:59 UTC", day(start), day(end));
    Ok(())
}
