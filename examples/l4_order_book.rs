//! Read the Hyperliquid BTC L4 order book at noon UTC yesterday and rank wallets near mid.
//! Every resting order in an L4 snapshot carries the wallet address that placed it.
//!
//!
//! ```bash
//! export OXARCHIVE_API_KEY=0xa_your_api_key   # free key: https://www.0xarchive.io/signup
//! cargo run --example l4_order_book
//! ```
//!
//! Fuller project that tracks wallet concentration every 6 hours for 29 days:
//! <https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-l4-order-book>

use std::collections::HashMap;

use oxarchive::resources::l4_orderbook::L4OrderBookParams;
use oxarchive::OxArchive;

const SYMBOL: &str = "BTC";
const BAND_BPS: f64 = 10.0;
const DAY_MS: i64 = 86_400_000;

#[tokio::main]
async fn main() -> oxarchive::Result<()> {
    let client =
        OxArchive::new(std::env::var("OXARCHIVE_API_KEY").expect("Set OXARCHIVE_API_KEY"))?;

    // Noon UTC yesterday: a past instant, so it also works on a Free key.
    let at = chrono::Utc::now().timestamp_millis() / DAY_MS * DAY_MS - DAY_MS / 2;
    let book = client
        .hyperliquid
        .l4_orderbook
        .get(
            SYMBOL,
            Some(L4OrderBookParams {
                timestamp: Some(at.into()),
                depth: None,
            }),
        )
        .await?;

    println!(
        "{SYMBOL} L4 book at {}: {} bids, {} asks",
        book.timestamp,
        book.bids.len(),
        book.asks.len()
    );
    if book.bids.is_empty() || book.asks.is_empty() {
        println!("No two-sided midpoint at this instant");
        return Ok(());
    }

    let best_bid = book.bids.iter().map(|o| o.price).fold(f64::MIN, f64::max);
    let best_ask = book.asks.iter().map(|o| o.price).fold(f64::MAX, f64::min);
    let mid = (best_bid + best_ask) / 2.0;
    let (lo, hi) = (
        mid * (1.0 - BAND_BPS / 10_000.0),
        mid * (1.0 + BAND_BPS / 10_000.0),
    );

    let mut size_by_wallet: HashMap<&str, f64> = HashMap::new();
    for order in book.bids.iter().chain(&book.asks) {
        if order.price >= lo && order.price <= hi {
            *size_by_wallet
                .entry(order.user_address.as_str())
                .or_default() += order.size;
        }
    }
    let total: f64 = size_by_wallet.values().sum();
    let mut wallets: Vec<_> = size_by_wallet.into_iter().collect();
    wallets.sort_by(|a, b| b.1.total_cmp(&a.1));

    println!(
        "Mid {mid:.2}; {total:.4} {SYMBOL} resting within {BAND_BPS} bps from {} wallets",
        wallets.len()
    );
    for (rank, (wallet, size)) in wallets.iter().take(5).enumerate() {
        let short = format!("{}...{}", &wallet[..6], &wallet[wallet.len() - 4..]);
        println!(
            "  {}. {short}  {size:.4} {SYMBOL}  {:.1}%",
            rank + 1,
            size / total * 100.0
        );
    }
    Ok(())
}
