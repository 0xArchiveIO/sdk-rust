# Rust examples

Runnable examples for the [0xArchive Rust SDK](https://crates.io/crates/oxarchive). Run them from the root of a clone of this repository.

## Hyperliquid jobs

Run each with `cargo run --example <name>`. Each links to a fuller project in [0xArchiveIO/examples](https://github.com/0xArchiveIO/examples) with charts and committed output.

- [`candles_to_csv.rs`](candles_to_csv.rs): Hourly BTC candles for the last 7 full UTC days, written to a CSV file. Fuller project: [Hyperliquid OHLCV candles to CSV](https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-candles-to-csv).
- [`funding_history.rs`](funding_history.rs): Hourly BTC funding for the last 7 full UTC days: the average, the annualized rate, the highest and lowest hour, and how many hours were positive. Fuller project: [Hyperliquid funding rate history and open interest](https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-funding-rate-history).
- [`l4_order_book.rs`](l4_order_book.rs): The BTC L4 order book at noon UTC yesterday, where every resting order carries its wallet address: the five wallets resting the most size within 10 bps of mid. Fuller project: [Hyperliquid L4 order book data with wallet addresses](https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-l4-order-book).
- [`liquidations.rs`](liquidations.rs): Every BTC liquidation fill from yesterday (UTC): the count, the notional of longs and of shorts liquidated, and the largest fill. Fuller project: [Historical Hyperliquid liquidation data and cascade detection](https://github.com/0xArchiveIO/examples/tree/main/hyperliquid-liquidation-data).

```bash
export OXARCHIVE_API_KEY=0xa_your_api_key   # free key: https://www.0xarchive.io/signup
cargo run --example candles_to_csv
```

Each script reads whole UTC days that end before today, or a past instant, so it runs on a Free key. Free keys read the most recent 30 days, measured to the second, and after an account's first 30 days they cannot read today (UTC). On Free, set `DAYS` in the candles and funding scripts to 29 at most; Build and above read the full retained archive.

## SDK tours

- [`basic.rs`](basic.rs): instruments, the current order book, funding and open interest.
- [`pagination.rs`](pagination.rs): follow `next_cursor` through ten minutes of BTC trades.
- [`spot.rs`](spot.rs): Hyperliquid Spot pairs.
- [`levels_smoke.rs`](levels_smoke.rs): liquidation levels, trigger levels, candles and liquidations by user.
- [`websocket.rs`](websocket.rs): the WebSocket client. Run it with `cargo run --example websocket --features websocket`.
