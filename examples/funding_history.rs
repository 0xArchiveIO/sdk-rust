//! Hourly Hyperliquid BTC funding for the last 7 full UTC days: average, range and sign.
//!
//! ```bash
//! export OXARCHIVE_API_KEY=0xa_your_api_key   # free key: https://www.0xarchive.io/signup
//! cargo run --example funding_history
//! ```
//!
//! Fuller project that ranks 25 markets and charts funding against open interest:
//! <https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-funding-rate-history>

use oxarchive::resources::funding::FundingHistoryParams;
use oxarchive::types::OiFundingInterval;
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

    let mut rates = Vec::new();
    let mut cursor = None;
    loop {
        let page = client
            .hyperliquid
            .funding
            .history(
                SYMBOL,
                FundingHistoryParams {
                    start: start.into(),
                    end: end.into(),
                    cursor,
                    limit: Some(1000),
                    interval: Some(OiFundingInterval::OneHour),
                },
            )
            .await?;
        rates.extend(page.data);
        if !page.has_more {
            break;
        }
        cursor = page.next_cursor;
    }

    if rates.is_empty() {
        println!(
            "{SYMBOL} funding: 0 hourly rows, {} to {} UTC",
            day(start),
            day(end)
        );
        return Ok(());
    }

    let rate = |r: &oxarchive::types::FundingRate| {
        let v: f64 = r
            .funding_rate
            .parse()
            .expect("funding_rate is a decimal string");
        assert!(
            v.is_finite(),
            "funding_rate at {} is not finite",
            r.timestamp
        );
        v
    };
    let hour =
        |r: &oxarchive::types::FundingRate| r.timestamp.get(..16).unwrap_or("").replace('T', " ");
    let mean = rates.iter().map(rate).sum::<f64>() / rates.len() as f64;
    let high = rates
        .iter()
        .max_by(|a, b| rate(a).total_cmp(&rate(b)))
        .expect("at least one row");
    let low = rates
        .iter()
        .min_by(|a, b| rate(a).total_cmp(&rate(b)))
        .expect("at least one row");
    let positive = rates.iter().filter(|r| rate(r) > 0.0).count();

    println!(
        "{SYMBOL} funding, {} hourly rows, {} to {} UTC",
        rates.len(),
        day(start),
        day(end)
    );
    println!(
        "Average: {:.5}% per hour, {:+.2}% annualized (x 24 x 365)",
        mean * 100.0,
        mean * 24.0 * 365.0 * 100.0
    );
    println!("Positive in {positive} of {} hours", rates.len());
    println!("Highest: {:.5}% at {} UTC", rate(high) * 100.0, hour(high));
    println!("Lowest:  {:.5}% at {} UTC", rate(low) * 100.0, hour(low));
    Ok(())
}
