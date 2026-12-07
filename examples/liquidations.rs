//! Every Hyperliquid BTC liquidation fill from yesterday (UTC), split into longs and shorts.
//!
//! ```bash
//! export OXARCHIVE_API_KEY=0xa_your_api_key   # free key: https://www.0xarchive.io/signup
//! cargo run --example liquidations
//! ```
//!
//! Fuller project that finds liquidation cascades across four markets over 29 days:
//! <https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-liquidation-data>

use oxarchive::resources::liquidations::LiquidationHistoryParams;
use oxarchive::types::Liquidation;
use oxarchive::OxArchive;

const SYMBOL: &str = "BTC";

const DAY_MS: i64 = 86_400_000;

/// Whole UTC days that end before today (here, yesterday), so the window also works on a Free key.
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
    let (start, end) = window(1);

    let mut fills: Vec<Liquidation> = Vec::new();
    let mut cursor = None;
    loop {
        let page = client
            .hyperliquid
            .liquidations
            .history(
                SYMBOL,
                LiquidationHistoryParams {
                    start: start.into(),
                    end: end.into(),
                    cursor,
                    limit: Some(1000),
                },
            )
            .await?;
        fills.extend(page.data);
        if !page.has_more {
            break;
        }
        cursor = page.next_cursor;
    }

    // side "A" is a sell-side fill (a long was liquidated); "B" is a buy-side fill (a short).
    let usd = |f: &Liquidation| {
        let price: f64 = f.price.parse().expect("price is a decimal string");
        let size: f64 = f.size.parse().expect("size is a decimal string");
        assert!(
            price.is_finite() && size.is_finite(),
            "fill at {} has a non-finite price or size",
            f.timestamp
        );
        price * size
    };
    let longs: f64 = fills.iter().filter(|f| f.side == "A").map(usd).sum();
    let shorts: f64 = fills.iter().filter(|f| f.side == "B").map(usd).sum();

    println!(
        "{SYMBOL} liquidation fills on {} UTC: {}",
        day(start),
        fills.len()
    );
    println!("Longs liquidated:  ${longs:.0}");
    println!("Shorts liquidated: ${shorts:.0}");
    if let Some(f) = fills.iter().max_by(|a, b| usd(a).total_cmp(&usd(b))) {
        let side = if f.side == "A" { "long" } else { "short" };
        println!(
            "Largest fill: ${:.0} ({side}) at {} UTC",
            usd(f),
            f.timestamp.get(11..19).unwrap_or("")
        );
    }
    Ok(())
}
