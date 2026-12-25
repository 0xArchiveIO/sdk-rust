<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/0xArchiveIO/sdk-rust/HEAD/assets/readme/hero-dark.png">
  <img alt="oxarchive, the 0xArchive Rust SDK: Hyperliquid and Lighter, typed and async. The BTC order book near the mid, drawn one resting order at a time." src="https://raw.githubusercontent.com/0xArchiveIO/sdk-rust/HEAD/assets/readme/hero-light.png" width="800">
</picture>

<a href="https://crates.io/crates/oxarchive"><img alt="crates.io: oxarchive" src="https://img.shields.io/crates/v/oxarchive?style=flat-square&label=crates.io&labelColor=3a3a37&color=21C55E"></a> <a href="https://docs.rs/oxarchive"><img alt="docs.rs" src="https://img.shields.io/docsrs/oxarchive?style=flat-square&label=docs.rs&labelColor=3a3a37&color=21C55E"></a> <img alt="rust: 1.85+" src="https://img.shields.io/badge/rust-1.85+-21C55E?style=flat-square&labelColor=3a3a37"> <img alt="license: MIT" src="https://img.shields.io/badge/license-MIT-21C55E?style=flat-square&labelColor=3a3a37"> <img alt="data: Hyperliquid · Lighter" src="https://img.shields.io/badge/data-Hyperliquid_·_Lighter-21C55E?style=flat-square&labelColor=3a3a37">

[Install](#installation) · [Quick start](#quick-start) · [Reference](#rest-api-reference) · [WebSocket](#websocket-client) · [Webhooks](#webhooks) · [Docs](https://docs.rs/oxarchive)

</div>

Build async Rust services on Hyperliquid and Lighter market data: typed responses, cursor pagination, order book reconstruction, live streams and replay.

0xArchive is granular market data infrastructure for two venues: Hyperliquid and Lighter. Hyperliquid includes core perps (`/v1/hyperliquid`), HIP-3 builder perps (`/v1/hyperliquid/hip3`), HIP-4 outcome markets (`/v1/hyperliquid/hip4`), and Hyperliquid Spot (`/v1/hyperliquid/spot`). Lighter has two deployments: mainnet (`/v1/lighter`, `client.lighter`) and Robinhood Chain (`/v1/rh-lighter`, `client.rh_lighter`). Sports odds, matched across venues into one event per game, are on `client.sports` (`/v1/sports`), and SEC EDGAR filings and financial facts on `client.sec` (`/v1/sec`).

## Highlights

- **Every order, with its owner.** L4 books and diffs on Hyperliquid, L3 order-level books on Lighter, and reconstruction from checkpoints and deltas.
- **Every wallet's positions.** Current, as of any instant, hourly history and a fill-by-fill change log.
- **Live, replay and mempool.** Behind the `websocket` feature: live channels, historical replay, and pending Hyperliquid transactions on Pro and above.
- **Webhooks.** Size a rule before you create it, manage endpoints and subscriptions, and verify every delivery.
- **Sports odds across venues.** Moneyline, spread and total prices for each game, matched across venues into one event, now, at any instant or every recorded change over a window. See [Sports Odds](#sports-odds).
- **SEC EDGAR filings, point in time.** SEC EDGAR filings from 1980, each with its acceptance time to the second, the text of their documents, each company's reported financial values as known at any past time, and what the HIP-3 perp did after each filing. Build and above. See [SEC EDGAR Filings and Financial Facts](#sec-edgar-filings-and-financial-facts).
- **Trade intent, USDC flows, moving-average breadth, positioning and momentum.** On Build and above: why each market traded, every USDC flow into and out of HyperCore, the share of perps above their n-day average, a cross-section of every perp's open interest, flow and liquidations, and the momentum factor's scores and returns.

## Installation

```bash
cargo add oxarchive
```

Or add directly to your `Cargo.toml`:

```toml
[dependencies]
oxarchive = "2.0"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
chrono = "0.4" # the examples below use it for time windows
```

For WebSocket support (real-time streaming and replay):

```toml
oxarchive = { version = "2.0", features = ["websocket"] }
```

## Quick Start

```rust
use oxarchive::OxArchive;

#[tokio::main]
async fn main() -> oxarchive::Result<()> {
    let client = OxArchive::new("0xa_your_api_key")?;

    // First successful call: Hyperliquid BTC order book
    let ob = client.hyperliquid.orderbook.get("BTC", None).await?;
    println!("Hyperliquid BTC mid price: {:?}", ob.mid_price);

    // Lighter uses its own venue client
    let lighter_ob = client.lighter.orderbook.get("BTC", None).await?;
    println!("Lighter BTC mid price: {:?}", lighter_ob.mid_price);

    // Lighter on Robinhood Chain, the second Lighter deployment (USDG-quoted)
    let rh_ob = client.rh_lighter.orderbook.get("BTC", None).await?;
    println!("Lighter (Robinhood Chain) BTC mid price: {:?}", rh_ob.mid_price);

    // Open positions of a wallet, from the latest live snapshot
    let wallet = client.hyperliquid.positions
        .get("0x0000000000000000000000000000000000000001", None).await?;
    println!("{} open positions as of {:?}", wallet.data.positions.len(), wallet.meta.as_of);

    // Hyperliquid HIP-3 builder perps stay under client.hyperliquid.hip3
    let hip3 = client.hyperliquid.hip3.instruments.list().await?;
    let hip3_ob = client.hyperliquid.hip3.orderbook.get("xyz:XYZ100", None).await?;
    let hip3_funding = client.hyperliquid.hip3.funding.current("xyz:XYZ100").await?;
    println!(
        "{} HIP-3 markets; xyz:XYZ100 mid price {:?}, funding {}",
        hip3.len(), hip3_ob.mid_price, hip3_funding.funding_rate,
    );

    // Hyperliquid Spot stays under client.hyperliquid.spot (dashed canonical pairs)
    let pairs = client.hyperliquid.spot.pairs.list().await?;
    let hype_ob = client.hyperliquid.spot.orderbook.get("HYPE-USDC", None).await?;
    println!("{} spot pairs; HYPE-USDC mid price: {:?}", pairs.len(), hype_ob.mid_price);

    // Order book snapshots from the last hour
    use oxarchive::resources::orderbook::OrderBookHistoryParams;
    let end = chrono::Utc::now();
    let start = end - chrono::Duration::hours(1);
    let history = client.hyperliquid.orderbook.history("ETH", OrderBookHistoryParams {
        start: start.into(),
        end: end.into(),
        cursor: None,
        limit: Some(100),
        depth: None,
        granularity: None,
    }).await?;
    println!("{} ETH snapshots in the last hour", history.data.len());

    Ok(())
}
```

The examples in this README read the most recent minutes, hours or days, inside
Free's rolling 30-day window. From November 23, 2026, after an account's first 30 days,
Free data runs through yesterday (UTC): on such an account, the examples that read today,
including every `current`, `recent` and summary call, need Build (see
[Free Plan](#free-plan)). Each dataset's first
available instant is listed in [Data Coverage](#data-coverage) and returned by
[`client.capabilities()`](#capabilities).

## Choose Your Next Path

| Need | Link |
| --- | --- |
| First authenticated route | [Quick Start](https://docs.0xarchive.io/quickstart) |
| SDK install and route docs | [SDK docs](https://docs.0xarchive.io/sdks) |
| Claude Code, ChatGPT Codex, and coding-agent workflows | [AI Clients](https://docs.0xarchive.io/ai-clients) |
| File-based historical pulls | [Data Catalog](https://www.0xarchive.io/data) |
| Route contract and machine context | [OpenAPI](https://www.0xarchive.io/openapi.json), [llms.txt](https://www.0xarchive.io/llms.txt) |

## Use From Coding Agents

When prototyping Rust services from Claude Code, ChatGPT Codex, or another coding agent, also install the [0xArchive skill](https://github.com/0xArchiveIO/0xarchive-quant) so the agent has typed API context and example patterns for every endpoint. The skill installs into `.claude/skills/0xarchive` (Claude Code) or `.agents/skills/0xarchive` (ChatGPT Codex). For shell-driven exploration alongside the SDK, the [CLI](https://npmjs.com/package/@0xarchive/cli) and the [hosted MCP](https://docs.0xarchive.io/mcp-server) share the same API key.

## Data Coverage

Dates are UTC and give each dataset's first available instant, as returned
by `client.capabilities()`. Exact starts can be later for markets listed after
them.

| Venue | Coverage | Notes |
| --- | --- | --- |
| Hyperliquid | Order book from 2023-04-15; every core trade from 2025-03-22 10:48, plus some earlier trades back to 2023-04-15 03:31 (capped per wallet); funding, OI, and price history from 2023-05-20 02:50; trade-built candles from 2025-03-22 12:00 (earlier `1d` and `4h` via REST); liquidations from 2025-12-22; order events and L4 diffs via REST from 2026-03-10 22:00; L4 order book from 2026-03-11 01:03; full-depth L2 via REST from 2026-04-01 and WebSocket replay from 2026-03-11 | Core perpetuals. |
| Hyperliquid HIP-3 | Price history from 2025-10-13 12:12; trades from 2025-10-13 12:24; candles and liquidations from 2025-12-22; order book from 2026-02-16 16:57; funding and OI from 2026-02-16 17:03; order events and L4 diffs via REST from 2026-03-10 22:00; L4 order book from 2026-03-11 01:03; full-depth L2 via REST from 2026-04-01 and WebSocket replay from 2026-03-11 | Builder perps; funding and OI update at roughly 10 seconds. |
| Hyperliquid HIP-4 | L4 and order history from 2026-05-02 07:47; trades and candles from 2026-05-02 08:00; order book, outcome-side OI, and price history from 2026-05-02 16:51 | Outcome markets; OI updates at ~10s. No funding or liquidations. |
| Hyperliquid Spot | Candles from 2025-03-22 10:50; trades from 2025-03-22 10:50:22; TWAP from 2026-05-05 13:05; order book from 2026-05-05 19:56; L4 order book from 2026-05-05 22:57 (PURR-USDC from 2026-03-11 01:03); order events and L4 diffs via REST from 2026-03-10 22:00 | Dashed symbols (`HYPE-USDC`, `PURR-USDC`, ...); list them with `client.hyperliquid.spot.pairs.list()`. No funding, OI, or liquidations. |
| Lighter (mainnet) | Trades from 2025-01-17 08:43 (exact starts vary by market); candles from 2025-08-01; funding, OI, and price history from 2025-08-25 15:28; order book from 2026-01-29 02:13; L3 from 2026-03-05 03:33; liquidations from 2026-06-10 | Maker/taker trade context; L3 caps at 250 orders per side; funding/OI update at ~10s. |
| Lighter (Robinhood Chain) | Candles from 2026-06-26 20:10; trades and liquidations from 2026-06-26 20:10:26 (venue launch); order book, OI, funding, and price history from 2026-08-22 18:43 | Second Lighter deployment, quoted in USDG, with perps (`BTC`) and spot pairs (`AAPL-USDG`); list them with `client.rh_lighter.instruments.list()`. No L3. |
| Build-and-above datasets | Trade intent hourly from 2025-05-25 15:00 (HIP-3 from 2025-10-13 12:00), minute intervals from 2026-07-14, second intervals for the last 3 days; USDC flows from 2025-09-27 09:33; moving-average breadth per length (see [below](#trade-intent-usdc-flows-moving-average-breadth-and-positioning)); positioning for the current window only; the momentum factor from 2025-05-24 01:00 | Build, Pro, Scale and Enterprise plans. Hyperliquid core and HIP-3; USDC flows and the momentum factor on Hyperliquid core only. |
| Sports odds | Each venue's first served instant is `available_from` on `client.sports.venues.list()`, and `client.sports.coverage.get()` lists its coverage gaps | Main game lines (moneyline, spread and total), matched across venues into canonical events. Every plan includes them. See [Sports Odds](#sports-odds). |
| SEC EDGAR | Filings from 1980-01-02 05:00 (most filings accepted before 2002-04-29 carry SEC's placeholder acceptance time, midnight Eastern); document text being loaded from SEC's daily feed archive (1995-09-15 onward, none for 1996-04-01 to 1996-09-30; coverage grows daily until complete, and the current first date is `available_from` on the `sec_documents` row of `client.capabilities()`); financial facts from filings dated 2009-04-15; HIP-3 filings with the perp's reaction from 2026-02-16 16:57 | Build, Pro, Scale and Enterprise plans. Source: SEC EDGAR. See [SEC EDGAR Filings and Financial Facts](#sec-edgar-filings-and-financial-facts). |
| Account positions | Hyperliquid core change log from 2025-05-25, HIP-3 from 2025-10-13, hourly snapshots from 2026-06-07, live every 5 minutes; wallet funding payments from 2025-09-27 10:00 (HIP-3 from 2025-10-13 13:00). Lighter mainnet from 2025-01-17, Robinhood Chain from 2026-06-26, hourly, live every 2 minutes | Perp positions per wallet or account, as of any time in coverage. See [Account Positions](#account-positions). |

## Free Plan

Free includes 50,000 credits a month and the most recent rolling 30 days of history,
with at most 30 days per request or replay, on every route and WebSocket channel except
the [Build-and-above datasets](#trade-intent-usdc-flows-moving-average-breadth-and-positioning),
[SEC EDGAR filings and facts](#sec-edgar-filings-and-financial-facts) and the live `mempool` channel.

From November 23, 2026, after an account's first 30 days (counted from sign-up), Free
data runs through yesterday (UTC): today's data and live streams need Build, and replays
of past days stay on Free. In its first 30 days an account keeps today's data. Build and
above are unaffected.

- **REST.** A request whose window reaches into today is refused before it is metered,
  so it is not charged. That is an `end` (or `timestamp` on a point-in-time route such
  as `orderbook.get()`) at or after today's 00:00 UTC, a range sent without `end`, which
  ends now, and every `current`, `recent` and summary call, which always read now. The
  refusal is HTTP 403 `forbidden`, and `Error::plan_required()` returns a `PlanRequired`
  whose `datatype` is `None` and whose `required_plans` are Build, Pro, Scale and
  Enterprise. The error message names the last day Free serves; the latest instant is
  23:59:59.999 UTC on that day. Instrument and pair lists, HIP-4 outcomes and questions,
  freshness and the sports routes (`client.sports`) are never refused. See [Error Handling](#error-handling).
- **WebSocket.** A live subscribe is answered with a `ServerMsg::Error` whose
  `error_code` is `ErrorCode::Forbidden`, and so is a replay whose `end` is at or after
  today's 00:00 UTC. Replays of past days are served as before.

## Configuration

```rust
use oxarchive::OxArchive;
use std::time::Duration;

let client = OxArchive::builder("0xa_your_api_key")
    .base_url("https://api.0xarchive.io")  // Optional
    .timeout(Duration::from_secs(60))       // Optional (default: 30s)
    .build()?;
```

Every request sends the `0xArchive-Version: 2026-10-01` header
(`oxarchive::API_VERSION`), and the WebSocket client connects with
`version=2026-10-01`. The version selects the response shapes the SDK types
describe: the standard `{success, data, meta}` envelope on every route,
RFC 3339 UTC times with an integer `*_ms` field alongside, and the stable
error codes in [Error Handling](#error-handling).

## Request identification

REST requests send a `User-Agent` with the SDK version, runtime, OS and architecture.
When a coding agent is detected, the header includes its name, not the marker value.
Set `DO_NOT_TRACK=1` or `OXARCHIVE_NO_AGENT_DETECT=1` to omit the agent.

Use `OxArchive::builder(key).integration("langchain")` or `OXARCHIVE_INTEGRATION` to label an integration.
The option takes precedence. Tags keep up to 40 lowercase ASCII letters, digits, dots,
hyphens or underscores. Use a public name, not a secret. Set `.user_agent("my-client/1")` to replace the entire header.

## Pagination

Paged methods return a `CursorResponse` (the same type as `MetaResponse`):
the page's `data`, `next_cursor`, `has_more`, and the full `meta` block. Pass
`next_cursor` back as `cursor`, with every other parameter unchanged, while
`has_more` is `true`. A last page can be empty when the page before it was
exactly full. Per-symbol routes also report the canonical symbol and the
venue they answered for in `meta.symbol` and `meta.venue` (a HIP-4 `"0"` is
answered as `#0`).

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::trades::GetTradesParams;

let end = Utc::now();
let start = end - Duration::minutes(10);
let mut cursor = None;
loop {
    let page = client.hyperliquid.trades.history("BTC", GetTradesParams {
        start: start.into(),
        end: end.into(),
        cursor,
        limit: Some(1000),
        side: None,
    }).await?;
    println!("{} rows for {:?} on {:?}", page.data.len(), page.meta.symbol, page.meta.venue);
    if !page.has_more {
        break;
    }
    cursor = page.next_cursor;
}
```

## Symbols

`client.symbols()` lists the public symbol universe across every venue family
in one response: each market's symbol, venue family (`hyperliquid`, `hip3`,
`hip4`, `spot`, `lighter`, `rh-lighter`), coverage start by data type, and
estimated size per day. HIP-4 entries also carry the slug, side pair, title,
and settlement state.

The full list is large, because every HIP-4 outcome side is an entry. To fetch
only some venue families, pass `SymbolsParams` to `client.symbols_with()`:

```rust
use oxarchive::SymbolsParams;

// Only Hyperliquid core perps
let perps = client
    .symbols_with(SymbolsParams::default().exchange("hyperliquid"))
    .await?;

// Several venues in one request
let some = client
    .symbols_with(SymbolsParams::default().exchanges(["hip3", "spot"]))
    .await?;

// Every venue
let symbols = client.symbols().await?;
println!("{} symbols, {} perps", symbols.len(), perps.len());
```

Venue names are matched case-insensitively and sent as one comma-separated
`exchange` query parameter. An unknown name returns `Error::Api` with
`ErrorCode::InvalidParameter`, `param` `exchange` and the accepted names in
`valid_values`. `client.list_symbols()` and `client.list_symbols_with()` are
the same calls.

## Capabilities

`client.capabilities()` returns what each venue serves (`GET /v1/capabilities`),
one `Capability` row per venue and datatype: its REST routes, its WebSocket
channels, whether those stream live (`live`) and replay history (`replay`),
the first instant served (`available_from`), the cadence, the largest page
(`page_limit`), and the accepted `interval` values. The `mempool` row is the one
that sets `ws_endpoint` (the endpoint that serves it). `plans` names the plans that
include a row when that is not every plan: Pro and above for `mempool`, Build and
above for `trade_intent`, `usdc_flows`, `breadth_ma`, `positioning` and `momentum`. Rows without
them use the default endpoint, `wss://api.0xarchive.io/ws`, and are on every plan. The route is public and uses no credits. Read replay availability from it rather than from a fixed
list:

```rust
use oxarchive::Capability;

let rows = client.capabilities().await?;
if let Some(row) = Capability::for_channel(&rows, "spot_l4_diffs") {
    println!("spot_l4_diffs: live={} replay={} from {:?}", row.live, row.replay, row.available_from);
}
```

## REST API Reference

The sections below show which resources are available on each exchange client:

| Resource | `client.hyperliquid` | `client.hyperliquid.hip3` | `client.hyperliquid.spot` | `client.lighter` | `client.rh_lighter` |
|----------|---------------------|--------------------------|-------------------------|-------------------|---------------------|
| `orderbook` | Yes | Yes | Yes | Yes | Yes |
| `trades` | Yes | Yes | Yes | Yes | Yes |
| `instruments` | Yes | Yes | -- (use `pairs`) | Yes | Yes |
| `pairs` | -- | -- | Yes | -- | -- |
| `funding` | Yes | Yes | -- | Yes | Yes |
| `open_interest` | Yes | Yes | -- | Yes | Yes |
| `candles` | Yes | Yes | Yes | Yes | Yes |
| `breadth` (above session VWAP) | Yes | Yes | -- | -- | -- |
| `liquidations` | Yes | Yes | -- | Yes | Yes |
| `positions` | Yes | Yes | -- | Yes | Yes |
| `wallets` (wallet classification) | Yes | Yes | -- | -- | -- |
| `oracle` (external price, discovery bounds) | -- | Yes | -- | -- | -- |
| `accounts` (L1 address lookup) | -- | -- | -- | Yes | -- |
| `orders` | Yes | Yes | History only | -- | -- |
| `l4_orderbook` | Yes | Yes | Yes | -- | -- |
| `l2_orderbook` | Yes | Yes | -- | -- | -- |
| `l3_orderbook` | -- | -- | -- | Yes | -- |
| `twap` | -- | -- | Yes | -- | -- |
| `freshness()` | Yes | Yes | Yes | Yes | Yes |
| `summary()` | Yes | Yes | -- | Yes | Yes |
| `price_history()` | Yes | Yes | -- | Yes | Yes |
| `cvd()` (cumulative volume delta) | Yes | Yes | -- | -- | -- |
| `trade_intent` (Build and above) | Yes | Yes | -- | -- | -- |
| `usdc_flows` (Build and above) | Yes | -- | -- | -- | -- |
| `breadth_ma` (above the n-day moving average, Build and above) | Yes | Yes | -- | -- | -- |
| `positioning` (Build and above) | Yes | Yes | -- | -- | -- |
| `factors.momentum` (Build and above) | Yes | -- | -- | -- | -- |

HIP-4 outcome markets (`client.hyperliquid.hip4`) have their own methods, listed in [HIP-4 Outcome Markets](#hip-4-outcome-markets-hyperliquid). Webhook management is on `client.webhooks`; see [Webhooks](#webhooks).

### Order Book

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::orderbook::{GetOrderBookParams, OrderBookHistoryParams};

// Get current order book
let ob = client.hyperliquid.orderbook.get("BTC", None).await?;
println!("Mid price: {:?}", ob.mid_price);
println!("Best bid: {:?}", ob.bids.first());
println!("Best ask: {:?}", ob.asks.first());

// Get the book as of a timestamp (one hour ago), 20 levels per side
let end = Utc::now();
let start = end - Duration::hours(1);
let ob = client.hyperliquid.orderbook.get("BTC", Some(GetOrderBookParams {
    timestamp: Some(start.into()),
    depth: Some(20),
})).await?;

// Get historical snapshots
let history = client.hyperliquid.orderbook.history("BTC", OrderBookHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
    depth: None,
    granularity: None,
}).await?;
```

#### Orderbook Depth

Depth is route-specific. Hyperliquid-family native L2 is capped at 20 levels per side. Lighter native L2 includes all served levels, and Lighter L3 is capped at 250 orders per side.

**Note:** Dedicated L2 routes derived from L4 return all served levels where supported. `depth` limits the levels per side on order book history for every venue (`OrderBookHistoryParams::depth`, `Hip4OrderBookHistoryParams::depth`) and on full-depth L2 history (`L2HistoryParams::depth`). Lighter L3 exposes individual resting orders rather than price levels and begins at 2026-03-05 03:33 UTC.

#### Lighter Orderbook Granularity

Lighter orderbook history supports a `granularity` parameter for different data resolutions, on both deployments (`client.lighter` and `client.rh_lighter`):

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::orderbook::OrderBookHistoryParams;
use oxarchive::types::LighterGranularity;

let end = Utc::now();
let history = client.lighter.orderbook.history("BTC", OrderBookHistoryParams {
    start: (end - Duration::hours(1)).into(),
    end: end.into(),
    cursor: None,
    limit: None,
    depth: None,
    granularity: Some(LighterGranularity::TenSeconds),
}).await?;
```

| Granularity | Interval | Credit Multiplier |
|-------------|----------|-------------------|
| `Checkpoint` | ~60s | 1x |
| `ThirtySeconds` | 30s | 2x |
| `TenSeconds` | 10s | 3x |
| `OneSecond` | 1s | 10x |
| `Tick` | tick-level | 20x |

### Orderbook Reconstruction

Tick-level orderbook history returns a full **checkpoint** plus **incremental deltas**, allowing you to reconstruct the exact state of the order book at every tick. This is the most granular data available and is ideal for backtesting, market microstructure research, and latency analysis.

```rust
use chrono::{Duration, Utc};
use oxarchive::OxArchive;
use oxarchive::orderbook_reconstructor::OrderBookReconstructor;

let client = OxArchive::new("your-api-key")?;

// The last ten minutes, in Unix milliseconds
let end = Utc::now().timestamp_millis();
let start = end - Duration::minutes(10).num_milliseconds();

// Option 1: One-shot: fetch and reconstruct in one call
let snapshots = client.lighter.orderbook.history_reconstructed(
    "BTC",
    start,
    end,
    Some(20),           // depth (top 20 levels per side)
    true,               // emit_all: snapshot after every tick
).await?;

for snapshot in &snapshots {
    println!("{}: mid={:?}, spread={:?}bps, seq={:?}",
        snapshot.timestamp, snapshot.mid_price, snapshot.spread_bps, snapshot.sequence);
}

// Option 2: Auto-paginated: fetches all pages automatically
let all_snapshots = client.lighter.orderbook.collect_tick_history(
    "BTC",
    start,
    end,
    Some(20),
).await?;
println!("{} tick-level snapshots", all_snapshots.len());

// Option 3: Manual control: fetch raw tick data and reconstruct yourself
let tick_data = client.lighter.orderbook.history_tick(
    "BTC", start, end, None,
).await?;

// Reconstruct with full control
let mut reconstructor = OrderBookReconstructor::new();
reconstructor.initialize(&tick_data.checkpoint);

for delta in &tick_data.deltas {
    reconstructor.apply_delta(delta);
    let snapshot = reconstructor.get_snapshot(Some(10));
    // Process each snapshot...
}

// Or get just the final state (most efficient)
let final_state = reconstructor.reconstruct_final(
    &tick_data.checkpoint, &tick_data.deltas, Some(20),
);
println!("Final mid price: {:?}", final_state.mid_price);
```

#### Manual Pagination

For large time ranges where memory is a concern, paginate manually instead of using `collect_tick_history`. The first page carries the checkpoint at or before `start`; each later page carries only deltas to apply on top of the running book. A page holds a bounded number of deltas (100 by default), so continue while `has_more` is `true`, passing the page's cursor back with the same `start` and `end`. Limit levels in `get_snapshot`, not in the request, which would trim the book you build from:

```rust
use chrono::{Duration, Utc};
use oxarchive::orderbook_reconstructor::OrderBookReconstructor;
use oxarchive::resources::orderbook::TickPageParams;

let end = Utc::now().timestamp_millis();
let start = end - Duration::minutes(10).num_milliseconds();
let mut params = TickPageParams::new(start, end);
let mut reconstructor = OrderBookReconstructor::new();

loop {
    let page = client.lighter.orderbook.history_tick_page("BTC", params.clone()).await?;
    if let Some(checkpoint) = &page.checkpoint {
        reconstructor.initialize(checkpoint);
    }
    for delta in &page.deltas {
        reconstructor.apply_delta(delta);
    }
    let book = reconstructor.get_snapshot(Some(20));
    println!("{}: {} bids, {} asks", book.timestamp, book.bids.len(), book.asks.len());

    if !page.has_more {
        break;
    }
    params = params.after(&page);
}
```

### Trades

Cursor-based pagination for efficient retrieval of large datasets.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::trades::{GetTradesParams, RecentTradesParams};
use oxarchive::types::TradeSide;

let end = Utc::now();
let start = end - Duration::minutes(10);

// Get trades with pagination (`history()` and `list()` are the same call)
let result = client.hyperliquid.trades.history("BTC", GetTradesParams {
    start: start.into(),
    end: end.into(),
    limit: Some(1000),
    cursor: None,
    side: None,
}).await?;

// Paginate through all results
let mut all_trades = result.data;
let mut has_more = result.has_more;
let mut cursor = result.next_cursor;
while has_more {
    let page = client.hyperliquid.trades.history("BTC", GetTradesParams {
        start: start.into(),
        end: end.into(),
        limit: Some(1000),
        cursor: cursor.take(),
        side: None,
    }).await?;
    all_trades.extend(page.data);
    has_more = page.has_more;
    cursor = page.next_cursor;
}

// Only the buy side (`side` "B"); `TradeSide::Sell` keeps "A"
let buys = client.hyperliquid.hip3.trades.history("xyz:XYZ100", GetTradesParams {
    start: start.into(),
    end: end.into(),
    limit: Some(1000),
    cursor: None,
    side: Some(TradeSide::Buy),
}).await?;

// Get recent trades (HIP-3, HIP-4, Spot, Lighter and Robinhood Chain)
let recent = client.lighter.trades.recent("BTC", Some(100)).await?;
let rh_recent = client.rh_lighter.trades.recent("BTC", Some(100)).await?;
let hip3_recent = client.hyperliquid.hip3.trades.recent("xyz:XYZ100", Some(50)).await?;
let spot_sells = client.hyperliquid.spot.trades.recent_with("HYPE-USDC", RecentTradesParams {
    limit: Some(50),
    side: Some(TradeSide::Sell),
}).await?;
```

**Note:** Recent trades are available for HIP-3, Spot, Lighter, and Lighter on Robinhood Chain through `recent()`, and for HIP-4 through `hip4.get_trades_recent()`. Hyperliquid core perps do not have a recent trades endpoint; use `history()` with a time range instead.

`side` filters on each row's own side, before paging: where a trade is returned as one fill per side (maker and taker), `TradeSide::Buy` keeps the buying fill of each trade. Keep it unchanged while paging. HIP-4 takes the same filter on `Hip4TradesParams::side` and `get_trades_recent_with()`.

On both Lighter deployments, `list()` returns final trades only: `end` is clamped to the finalization boundary, which runs about a day behind, so a range that reaches past it ends early with `has_more` `false`. `recent()` serves the newer, preliminary tier. The page's `meta` block says where the boundary is; `list_with_meta()` and `recent_with_meta()` return the same rows as a `MetaResponse`:

- `meta.finalized_through`: every trade before it is final.
- `meta.requested_end` and `meta.clamped_to`: set when your `end` was past the boundary; `clamped_to` is where the range stopped.
- `meta.preliminary_row_count` (on `recent_with_meta()`): how many rows in the response are not final yet.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::trades::GetTradesParams;

// The last two days: the newest part is past the finalization boundary.
let end = Utc::now();
let page = client.rh_lighter.trades.list_with_meta("BTC", GetTradesParams {
    start: (end - Duration::days(2)).into(),
    end: end.into(),
    limit: Some(1000),
    cursor: None,
    side: None,
}).await?;
if let Some(boundary) = &page.meta.clamped_to {
    println!("range stopped at {boundary}; the rest is not final yet");
}

let recent = client.lighter.trades.recent_with_meta("BTC", Some(100)).await?;
println!(
    "{} rows, {:?} preliminary, final through {:?}",
    recent.data.len(),
    recent.meta.preliminary_row_count,
    recent.meta.finalized_through,
);
```

### Instruments

```rust
// List all Hyperliquid instruments
let instruments = client.hyperliquid.instruments.list().await?;
for inst in &instruments {
    println!("{}: {}x leverage", inst.name, inst.max_leverage.unwrap_or(0));
}

// Get specific instrument
let btc = client.hyperliquid.instruments.get("BTC").await?;

// Lighter instruments (different schema with fees, market IDs)
let lighter_instruments = client.lighter.instruments.list().await?;
for inst in &lighter_instruments {
    println!("{}: taker_fee={:?}, maker_fee={:?}", inst.symbol, inst.taker_fee, inst.maker_fee);
}

// HIP-3 instruments (derived from live data, includes mark price + OI)
let hip3_instruments = client.hyperliquid.hip3.instruments.list().await?;
for inst in &hip3_instruments {
    println!(
        "{} (namespace {:?}, ticker {:?}): mark={:?}",
        inst.coin, inst.namespace, inst.ticker, inst.mark_price,
    );
}
```

### Breadth Above Session VWAP (Hyperliquid and HIP-3)

Breadth is the percentage of eligible instruments trading above their
current UTC-session VWAP. The session resets at 00:00 UTC, uses the close of
the most recently completed one-minute candle, and excludes instruments with
no session volume or a price older than five minutes. History begins on
**2026-08-28** for HIP-3 and on **2026-08-24** for Hyperliquid core. Core snapshots
are aggregate only, so their `namespaces` maps are always empty. `value_pct`
is unavailable (`None`) when no instrument is eligible; do not render it as
0%, and do not average percentages across snapshots because the eligible
denominator varies.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::breadth::BreadthHistoryParams;
use oxarchive::types::OiFundingInterval;

let current = client.hyperliquid.hip3.breadth.current().await?;
println!("HIP-3 above session VWAP: {:?}%", current.value_pct);

let core = client.hyperliquid.breadth.current().await?;
println!("Core perps above session VWAP: {:?}%", core.value_pct);

// The last 24 hours at five-minute steps
let end = Utc::now();
let history = client.hyperliquid.hip3.breadth.history(BreadthHistoryParams {
    start: Some((end - Duration::days(1)).into()),
    end: Some(end.into()),
    interval: Some(OiFundingInterval::FiveMinutes),
    cursor: None,
    limit: Some(1000),
}).await?;
```

### HIP-3 Oracle

The latest deployer-pushed external reference price of a HIP-3 market, and its
instantaneous discovery bounds. The bounds apply `bound_fraction`, derived from
the market's maximum leverage, on each side of the reference price, which is
the external price when there is one and the mark price otherwise. The full
ratcheted range can be wider when deployer-specific reset configuration
applies. Keep the builder prefix and case in the symbol. `timestamp` is an
RFC 3339 UTC string and `timestamp_ms` the same instant in Unix milliseconds.

```rust
let price = client.hyperliquid.hip3.oracle.external_price("xyz:XYZ100").await?;
println!("external {:?}, mark {:?} at block {} ({})", price.external_price, price.mark_price, price.block_number, price.timestamp);

let bounds = client.hyperliquid.hip3.oracle.discovery_bounds("xyz:XYZ100").await?;
println!(
    "{} to {} around {} ({}), max leverage {}",
    bounds.lower_bound, bounds.upper_bound, bounds.reference_price,
    bounds.reference_source, bounds.max_leverage,
);
```

### Funding Rates

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::funding::FundingHistoryParams;
use oxarchive::types::OiFundingInterval;

// Get current funding rate
let current = client.hyperliquid.funding.current("BTC").await?;
println!("Funding rate: {}", current.funding_rate);

// Get the last 24 hours at an aggregation interval
let end = Utc::now();
let history = client.hyperliquid.funding.history("ETH", FundingHistoryParams {
    start: (end - Duration::days(1)).into(),
    end: end.into(),
    cursor: None,
    limit: None,
    interval: Some(OiFundingInterval::OneHour),
}).await?;
```

Lighter `funding_rate` values are decimal fractions, not percentages and not
annualized. For example, `0.0001` means `0.01%`. This is a breaking unit
normalization from the former raw percent representation; consumers that
applied a compensating conversion must update it.

#### Aggregation Intervals

| Interval | Description |
|----------|-------------|
| `5m` | 5 minutes |
| `15m` | 15 minutes |
| `30m` | 30 minutes |
| `1h` | 1 hour |
| `4h` | 4 hours |
| `1d` | 1 day |

Raw cadence is route-specific: Hyperliquid core funding is ~1 minute; HIP-3 and Lighter funding are ~10 seconds. HIP-4 has no funding. HIP-3, HIP-4 outcome-side OI, and Lighter OI are also ~10 seconds.

### Open Interest

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::open_interest::OpenInterestHistoryParams;
use oxarchive::types::OiFundingInterval;

// Get current open interest
let current = client.hyperliquid.open_interest.current("BTC").await?;
println!("Open interest: {}", current.open_interest);

// Get the last 24 hours with aggregation
let end = Utc::now();
let history = client.hyperliquid.open_interest.history("BTC", OpenInterestHistoryParams {
    start: (end - Duration::days(1)).into(),
    end: end.into(),
    cursor: None,
    limit: None,
    interval: Some(OiFundingInterval::OneHour),
}).await?;
```

### Liquidations (Hyperliquid and HIP-3)

Historical liquidation events from 2025-12-22. Available on `client.hyperliquid.liquidations` and `client.hyperliquid.hip3.liquidations`. Liquidations by user (`by_user()`) are Hyperliquid core only.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::liquidations::*;

// The last seven days
let end = Utc::now();
let start = end - Duration::days(7);

// Get liquidation history
let liquidations = client.hyperliquid.liquidations.history("BTC", LiquidationHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: None,
}).await?;

// Get liquidations for a specific user
let user_liq = client.hyperliquid.liquidations.by_user("0x1234...", LiquidationsByUserParams {
    start: start.into(),
    end: end.into(),
    coin: Some("BTC".to_string()),
    cursor: None,
    limit: None,
}).await?;

// Get pre-aggregated liquidation volume (100-1000x less data)
let volume = client.hyperliquid.liquidations.volume("BTC", LiquidationVolumeParams {
    start: start.into(),
    end: end.into(),
    interval: Some("1h".to_string()),
    cursor: None,
    limit: None,
}).await?;
for bucket in &volume.data {
    println!("total=${}, long=${}, short=${}", bucket.total_usd, bucket.long_usd, bucket.short_usd);
}

// HIP-3 liquidations (same API, different exchange prefix)
let hip3_liqs = client.hyperliquid.hip3.liquidations.history("xyz:XYZ100", LiquidationHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: None,
}).await?;

let hip3_vol = client.hyperliquid.hip3.liquidations.volume("xyz:XYZ100", LiquidationVolumeParams {
    start: start.into(),
    end: end.into(),
    interval: Some("1h".to_string()),
    cursor: None,
    limit: None,
}).await?;
```

Projected forced-liquidation price levels refresh approximately every five
minutes. This is an observed cadence, not an exact five-minute guarantee.

### Lighter Liquidations

Liquidation trades and liquidation volume on both Lighter deployments, through
`client.lighter.liquidations` and `client.rh_lighter.liquidations`. Mainnet
history starts on 2026-06-10 and Robinhood Chain history at the venue launch,
2026-06-26 20:10:26 UTC; a `start` before that returns an error.

Lighter rows have their own shape, `LighterLiquidation`: both accounts of the
trade (`ask_account`, `bid_account`, as account indices), each side's
position before the trade, `usd_amount`, `tx_hash`, and `source`, which says
where the row came from. On Robinhood Chain, rows from before live capture
were backfilled from the venue's finalized export and have `source`
`"bucket"` and an empty `raw_json`; rows captured live have `source` `"ws"`
and the venue's raw JSON in `raw_json`. Volume buckets
(`LighterLiquidationVolume`) carry `total_usd` and `count`, with no
long/short split. `timestamp` is an RFC 3339 UTC string on both, with
`timestamp_ms` the same instant in Unix milliseconds.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::liquidations::{LiquidationHistoryParams, LiquidationVolumeParams};

// The last seven days
let end = Utc::now();
let start = end - Duration::days(7);

let liquidations = client.rh_lighter.liquidations.history("BTC", LiquidationHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
}).await?;
for liq in &liquidations.data {
    println!("{} {} @ {} ({:?})", liq.symbol, liq.size, liq.price, liq.source);
}

let volume = client.lighter.liquidations.volume("BTC", LiquidationVolumeParams {
    start: start.into(),
    end: end.into(),
    interval: Some("1h".to_string()),
    cursor: None,
    limit: None,
}).await?;
for bucket in &volume.data {
    println!("{}: {} liquidations, ${}", bucket.timestamp, bucket.count, bucket.total_usd);
}
```

### Candles (OHLCV)

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::types::CandleInterval;

// Hourly candles for the last 24 hours
let end = Utc::now();
let start = end - Duration::days(1);
let candles = client.hyperliquid.candles.history("BTC", CandleHistoryParams {
    start: start.into(),
    end: end.into(),
    interval: Some(CandleInterval::OneHour),
    cursor: None,
    limit: None,
}).await?;

for candle in &candles.data {
    println!("O={} H={} L={} C={} V={}", candle.open, candle.high, candle.low, candle.close, candle.volume);
}
```

#### Available Intervals

`1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w`

Hyperliquid, HIP-3, and Lighter candle routes accept at most 10,000 rows per
page. HIP-4 and Spot accept at most 1,000. On Hyperliquid core, trade-built
candles at every interval and WebSocket replay start at **2025-03-22 12:00 UTC**.
REST also serves Hyperliquid's earlier `1d` bars from each coin's first traded
day (BTC: 2023-02-26) and earlier `4h` bars (BTC: 2024-08-29).

Candle history starts on **2025-12-22** on HIP-3,
**2026-05-02 08:00 UTC** on HIP-4, **2025-03-22 10:50 UTC** on Spot,
**2025-08-01** on Lighter, and **2026-06-26 20:10 UTC** on Lighter on
Robinhood Chain.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::types::CandleInterval;

let end = Utc::now();
let lighter_candles = client.lighter.candles.history("BTC", CandleHistoryParams {
    start: (end - Duration::days(1)).into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
    interval: Some(CandleInterval::OneHour),
}).await?;
```

### Orders (Hyperliquid and HIP-3)

Order history, order flow aggregation, and TP/SL order queries. Available on `client.hyperliquid.orders` and `client.hyperliquid.hip3.orders`. `triggered: Some(true)` on order history keeps only orders whose trigger fired (status `triggered`) and `Some(false)` leaves them out; HIP-4 takes the same filter on `Hip4OrderHistoryParams`.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::orders::*;

// Order history is served from 2026-03-10 22:00 UTC; read the last ten minutes
let end = Utc::now();
let start = end - Duration::minutes(10);
let orders = client.hyperliquid.orders.history("BTC", OrderHistoryParams {
    start: Some(start.into()),
    end: Some(end.into()),
    limit: Some(1000),
    ..Default::default()
}).await?;

// Filter by user address
let user_orders = client.hyperliquid.orders.history("BTC", OrderHistoryParams {
    start: Some(start.into()),
    end: Some(end.into()),
    user: Some("0x1234...".to_string()),
    status: Some("filled".to_string()),
    ..Default::default()
}).await?;

// Only orders whose trigger fired
let triggered = client.hyperliquid.orders.history("BTC", OrderHistoryParams {
    start: Some(start.into()),
    end: Some(end.into()),
    triggered: Some(true),
    ..Default::default()
}).await?;

// Get aggregated order flow over the last 24 hours at 1m.
// A page holds up to `limit` buckets (default 1000, max 10000); follow
// next_cursor with the same start, end and interval while has_more is true.
let day_ago = end - Duration::days(1);
let flow = client.hyperliquid.orders.flow("BTC", OrderFlowParams {
    start: Some(day_ago.into()),
    end: Some(end.into()),
    interval: Some("1m".to_string()), // 1m (default), 5m, 15m, 1h
    cursor: None,
    limit: None,
}).await?;
let mut flow_buckets = flow.data;
let mut has_more = flow.has_more;
let mut cursor = flow.next_cursor;
while has_more {
    let page = client.hyperliquid.orders.flow("BTC", OrderFlowParams {
        start: Some(day_ago.into()),
        end: Some(end.into()),
        interval: Some("1m".to_string()),
        cursor: cursor.take(),
        limit: None,
    }).await?;
    flow_buckets.extend(page.data);
    has_more = page.has_more;
    cursor = page.next_cursor;
}

// Get TP/SL (take-profit / stop-loss) orders
let tpsl = client.hyperliquid.orders.tpsl("BTC", TpslParams {
    start: Some(day_ago.into()),
    end: Some(end.into()),
    user: None,
    triggered: Some(true),
    cursor: None,
    limit: None,
}).await?;

// HIP-3 orders
let hip3_orders = client.hyperliquid.hip3.orders.history("xyz:XYZ100", OrderHistoryParams {
    start: Some(start.into()),
    end: Some(end.into()),
    ..Default::default()
}).await?;
```

### L4 Orderbook (Hyperliquid and HIP-3)

Node-level L4 orderbook data with user attribution. Available on `client.hyperliquid.l4_orderbook` and `client.hyperliquid.hip3.l4_orderbook`. On a current or point-in-time snapshot each resting order carries its queue time: `timestamp` (RFC 3339 UTC) and `timestamp_ms`, both `None` when the queue time is unknown.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::l4_orderbook::*;

// L4 is served from 2026-03-11 01:03 UTC; read the last ten minutes
let end = Utc::now();
let start = end - Duration::minutes(10);

// Get current L4 orderbook snapshot
let l4 = client.hyperliquid.l4_orderbook.get("BTC", None).await?;

// Get the book as of a timestamp, 20 orders per side
let l4 = client.hyperliquid.l4_orderbook.get("BTC", Some(L4OrderBookParams {
    timestamp: Some(start.into()),
    depth: Some(20),
})).await?;

// Get paginated L4 orderbook diffs
let diffs = client.hyperliquid.l4_orderbook.diffs("BTC", L4DiffsParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
}).await?;

// Get paginated L4 checkpoint history (whole snapshots; keep `limit` small)
let history = client.hyperliquid.l4_orderbook.history("BTC", L4HistoryParams {
    start: (end - Duration::hours(1)).into(),
    end: end.into(),
    cursor: None,
    limit: Some(2),
}).await?;

// HIP-3 L4 orderbook
let hip3_l4 = client.hyperliquid.hip3.l4_orderbook.get("xyz:XYZ100", None).await?;
let hip3_diffs = client.hyperliquid.hip3.l4_orderbook.diffs("xyz:XYZ100", L4DiffsParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: None,
}).await?;
```

### L2 Orderbook (Hyperliquid and HIP-3)

Full-depth L2 orderbook derived from L4 data. Available on `client.hyperliquid.l2_orderbook` and `client.hyperliquid.hip3.l2_orderbook`. REST history starts on 2026-04-01; WebSocket replay starts on 2026-03-11.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::l2_orderbook::*;

// Read the last hour
let end = Utc::now();
let start = end - Duration::hours(1);

// Get current L2 full-depth orderbook
let l2 = client.hyperliquid.l2_orderbook.get("BTC", None).await?;

// Get L2 orderbook at a specific timestamp
let l2 = client.hyperliquid.l2_orderbook.get("BTC", Some(L2OrderBookParams {
    timestamp: Some(start.into()),
    depth: Some(50),
})).await?;

// Get L2 orderbook history, 50 levels per side
let l2_history = client.hyperliquid.l2_orderbook.history("BTC", L2HistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(100),
    depth: Some(50),
}).await?;

// Get L2 tick-level diffs from the last ten minutes
let l2_diffs = client.hyperliquid.l2_orderbook.diffs("BTC", L2DiffsParams {
    start: (end - Duration::minutes(10)).into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
}).await?;

// HIP-3 L2 orderbook
let hip3_l2 = client.hyperliquid.hip3.l2_orderbook.get("xyz:XYZ100", None).await?;
```

### L3 Orderbook (Lighter only)

Order-level L3 orderbook data showing individual orders. Available on `client.lighter.l3_orderbook`.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::l3_orderbook::{L3HistoryParams, L3OrderBookParams};

// L3 is served from 2026-03-05 03:33 UTC; read the last hour
let end = Utc::now();
let start = end - Duration::hours(1);

// Get current L3 orderbook
let l3 = client.lighter.l3_orderbook.get("BTC", None).await?;

// Get with depth limit
let l3 = client.lighter.l3_orderbook.get("BTC", Some(20)).await?;

// A point-in-time snapshot, filtered to one account's resting orders
let mine = client.lighter.l3_orderbook.get_with_params("BTC", L3OrderBookParams {
    timestamp: Some(start.into()),
    account: Some(726714),
    depth: None,
}).await?;

// Get paginated L3 orderbook history (optionally one account's orders)
let history = client.lighter.l3_orderbook.history("BTC", L3HistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
    account: None,
}).await?;
```

### HIP-4 Outcome Markets (Hyperliquid)

Binary outcome perps deployed under the Hyperliquid namespace. Responses use
`#<10*outcome_id + side>` symbols (`#0`, `#1`, `#55850`, ...). For path
inputs, use the bare numeric form (`"0"`, `"1"`, `"55850"`). Legacy `"#0"`
inputs remain supported and are percent-encoded for transport; do not
pre-encode them yourself.

HIP-4 trades and candles are served from **2026-05-02 08:00 UTC**, and the
order book and outcome-side OI from **2026-05-02 16:51 UTC**, with raw OI
updates at ~10s. HIP-4 has **no funding rates and no liquidations**.
`mark_price` on HIP-4 is an implied probability in `[0, 1]`, not a USD price.

Each side stops trading when its outcome settles, and new outcomes are listed
every day, so pick a side that is trading now. The example below takes the
Yes side of the open daily BTC outcome from the instrument list.

```rust
use chrono::{Duration, Utc};
use oxarchive::exchanges::{Hip4HistoryRange, Hip4ListOutcomesParams,
    Hip4ListQuestionsParams, Hip4OrderBookHistoryParams, Hip4OrderBookParams, Hip4TradesParams};
use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::types::CandleInterval;

// Per-side instruments (`#0`, `#1`, ...); list_instruments() is the same call.
let insts = client.hyperliquid.hip4.get_instruments().await?;
let open = insts
    .iter()
    .find(|i| {
        i.is_settled == Some(false)
            && i.recurring_underlying.as_deref() == Some("BTC")
            && i.side == 0
    })
    .expect("an open BTC outcome");
// Path inputs use the bare numeric form: "#77440" becomes "77440".
let symbol = open.coin.trim_start_matches('#').to_string();
let inst = client.hyperliquid.hip4.get_instrument(&symbol).await?;
println!("{}: {:?}", inst.coin, inst.display_title);

// Outcomes (per-outcome view, both sides combined)
let outcomes = client.hyperliquid.hip4.list_outcomes(None).await?;
for o in &outcomes.data {
    println!("{} . {:?}", o.outcome_id, o.display_title);
}

// Filter by settlement state OR by slug
let unsettled = client.hyperliquid.hip4.list_outcomes(Some(Hip4ListOutcomesParams {
    is_settled: Some(false),
    slug: None,
    cursor: None,
    limit: Some(50),
})).await?;

if let Some(slug) = &open.slug {
    let one = client.hyperliquid.hip4.get_outcome_by_slug(slug).await?;
    println!("aggregated_oi: {:?}", one.aggregated_oi);
}

// Outcome detail (with aggregated_oi)
let detail = client.hyperliquid.hip4.get_outcome(open.outcome_id).await?;

// Questions: a question groups binary outcomes, one named outcome per choice
// plus a fallback outcome that resolves Yes when no named choice does.
let questions = client.hyperliquid.hip4.list_questions(Some(Hip4ListQuestionsParams {
    cursor: None,
    limit: Some(100),
})).await?;
for q in &questions.data {
    println!("{}: {} named outcomes, fallback {}", q.question_id, q.named_outcome_ids.len(), q.fallback_outcome_id);
}
// Page with questions.next_cursor until it is None.
let question = client.hyperliquid.hip4.get_question(1).await?;

// The last six hours
let end = Utc::now();
let start = end - Duration::hours(6);

// L2 orderbook: now, and as of a timestamp
let ob = client.hyperliquid.hip4.get_orderbook(&symbol, None).await?;
let ob_at = client.hyperliquid.hip4.get_orderbook(&symbol, Some(Hip4OrderBookParams {
    timestamp: Some(start.into()),
    depth: Some(20),
})).await?;
// History takes a Hip4HistoryRange, or Hip4OrderBookHistoryParams to set depth
let ob_history = client.hyperliquid.hip4.get_orderbook_history(&symbol, Hip4OrderBookHistoryParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(100),
    depth: Some(5),
}).await?;

// Trades (history + recent); get_trades_history() is the same call
let trades = client.hyperliquid.hip4.get_trades(&symbol, Hip4TradesParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
    side: None,
}).await?;
let recent = client.hyperliquid.hip4.get_trades_recent(&symbol, Some(50)).await?;

// Implied-probability OHLCV candles
let candles = client.hyperliquid.hip4.candles.history(&symbol, CandleHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
    interval: Some(CandleInterval::OneHour),
}).await?;

// Open interest (per-side history + latest); get_open_interest_history() is the same call
let oi_hist = client.hyperliquid.hip4.get_open_interest(&symbol, Hip4HistoryRange {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: None,
}).await?;
let oi_now = client.hyperliquid.hip4.get_open_interest_current(&symbol).await?;
// mark_price on HIP-4 is an implied probability in [0, 1].

// Summary, freshness, prices (get_price_history() is the same call as get_prices())
let summary    = client.hyperliquid.hip4.get_summary(&symbol).await?;
let freshness  = client.hyperliquid.hip4.get_freshness(&symbol).await?;
let prices     = client.hyperliquid.hip4.get_prices(&symbol,
    start, end, Some("1h"), Some(100), None).await?;

// L4 (current snapshot, diffs, checkpoint history)
let l4_now     = client.hyperliquid.hip4.get_l4_orderbook(&symbol, None).await?;
let l4_diffs   = client.hyperliquid.hip4.get_l4_diffs(&symbol, Hip4HistoryRange {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
}).await?;
```

### Hyperliquid Spot

Spot trading pairs deployed under the Hyperliquid namespace. Symbols use the
dashed canonical form (`HYPE-USDC`, `PURR-USDC`, ...). The server resolves
the dashed form to the wire format (`PURR/USDC`, `@107`) internally.

Spot has **no funding, no open interest, and no liquidations**. Trade history
is served from **2025-03-22T10:50:22Z**. Spot candle history starts exactly at
**2025-03-22T10:50:00Z**, supports `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`,
and `1w`, and accepts at most 1,000 rows per page. Order events and L4 diffs are
served over REST from 2026-03-10 22:00 UTC, TWAP from 2026-05-05 13:05 UTC, the
order book from 2026-05-05 19:56 UTC, and the L4 order book from
2026-05-05 22:57 UTC (PURR-USDC from 2026-03-11 01:03 UTC).

`SpotPair` carries the pair's `symbol`, `base` and `quote` tokens, the
Hyperliquid wire-format pair (`wire_symbol`, such as `PURR/USDC` or `@107`),
and its index in the spot universe (`spot_index`). The remaining registry
fields, such as `is_canonical` and the token decimals, are in `extra`.

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::orderbook::{GetOrderBookParams, OrderBookHistoryParams};
use oxarchive::resources::l4_orderbook::{L4DiffsParams, L4HistoryParams, L4OrderBookParams};
use oxarchive::resources::orders::SpotOrderHistoryParams;
use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::resources::spot::SpotTwapParams;
use oxarchive::resources::trades::GetTradesParams;
use oxarchive::types::CandleInterval;

// Pair discovery (dashed canonical: HYPE-USDC, PURR-USDC, ...).
let pairs = client.hyperliquid.spot.pairs.list().await?;
let hype = client.hyperliquid.spot.pairs.get("HYPE-USDC").await?;
println!("{:?}/{:?} trades as {:?}", hype.base, hype.quote, hype.wire_symbol);

// Current L2 orderbook.
let ob = client.hyperliquid.spot.orderbook.get("HYPE-USDC", None).await?;
println!("HYPE-USDC mid: {:?}", ob.mid_price);

// The last hour
let end = Utc::now();
let start = end - Duration::hours(1);

// Historical L2 orderbook.
let ob_history = client.hyperliquid.spot.orderbook.history("HYPE-USDC", OrderBookHistoryParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
    depth: None,
    granularity: None,
}).await?;

// One-minute candles (max 1,000 rows per page).
let candles = client.hyperliquid.spot.candles.history("HYPE-USDC", CandleHistoryParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
    interval: Some(CandleInterval::OneMinute),
}).await?;

// Trades.
let trades = client.hyperliquid.spot.trades.history("PURR-USDC", GetTradesParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
    side: None,
}).await?;

// L4 reconstruction.
let l4_now = client.hyperliquid.spot.l4_orderbook.get("HYPE-USDC", None).await?;
let l4_diffs = client.hyperliquid.spot.l4_orderbook.diffs("HYPE-USDC", L4DiffsParams {
    start: (end - Duration::minutes(10)).into(),
    end:   end.into(),
    cursor: None,
    limit: Some(1000),
}).await?;
let l4_history = client.hyperliquid.spot.l4_orderbook.history("HYPE-USDC", L4HistoryParams {
    start: start.into(),
    end:   end.into(),
    cursor: None,
    limit: Some(10),
}).await?;

// Order lifecycle history (Spot serves history only: no flow, TP/SL, or trigger levels).
let orders = client.hyperliquid.spot.orders.history("HYPE-USDC", SpotOrderHistoryParams {
    start: Some((end - Duration::minutes(10)).into()),
    end: Some(end.into()),
    ..Default::default()
}).await?;

// TWAP statuses by symbol or by user.
let twap_sym = client.hyperliquid.spot.twap
    .by_symbol("HYPE-USDC", SpotTwapParams::default()).await?;
let twap_user = client.hyperliquid.spot.twap
    .by_user("0x1234...", SpotTwapParams::default()).await?;

// Per-table freshness.
let freshness = client.hyperliquid.spot.freshness("HYPE-USDC").await?;
```

### Lighter on Robinhood Chain

Robinhood Chain is the second Lighter deployment, served under
`/v1/rh-lighter` through `client.rh_lighter`. It has the same resources as the
mainnet `client.lighter` except the L3 order book, which is not captured on
this deployment.

- **Markets:** quoted in USDG: perps with uppercase symbols (`BTC`, `ETH`) and
  spot pairs with dashed symbols (`AAPL-USDG`). List them with
  `client.rh_lighter.instruments.list()`. Market ids and symbols are separate
  from mainnet, so query each deployment through its own client.
- **Coverage:** candles from 2026-06-26 20:10 UTC; trades and liquidations
  from 2026-06-26 20:10:26 UTC (the venue launch); order book, open interest,
  funding, and price history from 2026-08-22 18:43 UTC.
- **Trades:** as on mainnet, `trades.list()` returns final trades up to the
  finalization boundary (about a day behind), and `trades.recent()` serves
  the preliminary tier. `trades.list_with_meta()` and
  `trades.recent_with_meta()` also return the boundary and the clamp; see
  [Trades](#trades).

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::candles::CandleHistoryParams;
use oxarchive::resources::trades::GetTradesParams;
use oxarchive::types::CandleInterval;

let instruments = client.rh_lighter.instruments.list().await?;
let book = client.rh_lighter.orderbook.get("BTC", None).await?;
let funding = client.rh_lighter.funding.current("BTC").await?;
let oi = client.rh_lighter.open_interest.current("BTC").await?;

// Final trades from the last seven days (the newest day is not final yet)
let end = Utc::now();
let start = end - Duration::days(7);
let trades = client.rh_lighter.trades.list("AAPL-USDG", GetTradesParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: Some(1000),
    side: None,
}).await?;
let candles = client.rh_lighter.candles.history("BTC", CandleHistoryParams {
    start: start.into(),
    end: end.into(),
    cursor: None,
    limit: None,
    interval: Some(CandleInterval::OneHour),
}).await?;
let summary = client.rh_lighter.summary("BTC").await?;
let freshness = client.rh_lighter.freshness("BTC").await?;
```

### Account Positions

Perp positions per wallet or account on Hyperliquid core
(`client.hyperliquid.positions`), HIP-3 (`client.hyperliquid.hip3.positions`),
Lighter mainnet (`client.lighter.positions`), and Lighter on Robinhood Chain
(`client.rh_lighter.positions`). Hyperliquid and HIP-3 are keyed by `0x`
wallet address; both Lighter deployments are keyed by integer account index.
Spot and HIP-4 positions are not included.

| Venue | Change log and as-of reads | Hourly snapshots | Live snapshot |
|-------|---------------------------|------------------|---------------|
| Hyperliquid core | From 2025-05-25 | From 2026-06-07 | Every 5 minutes |
| HIP-3 | From 2025-10-13 | From 2026-06-07 (some dexes start later) | Every 5 minutes |
| Lighter mainnet | From 2025-01-17 | From 2025-01-17 | Every 2 minutes |
| Lighter on Robinhood Chain | From 2026-06-26 | From 2026-06-26 | Every 2 minutes |

| Method | Returns |
|--------|---------|
| `get(key, params)` | Open positions now, or as of `params.timestamp`, plus the account summary when there is one (see `WalletPositions::account`) and `account_seen` |
| `history(key, params)` | Hourly position rows in `[start, end)` |
| `changes(key, params)` | Change-log rows (one per fill leg, with the position before and after) in `[start, end)` |
| `market(symbol, params)` | Every open position in one market, largest value first, now or at `hour`; totals in `meta.totals` |
| `market_summary(symbol, params)` | Long/short counts, sizes, values, average entries and top-10 share, now or as an hourly series |
| `all(params)` | Every open position across markets at one committed hour |
| `account(key, ...)` | Current account summary: the clearinghouse summary on Hyperliquid and HIP-3 (`account(address, dex)`), position aggregates on Lighter (`account(account_index)`) |
| `account_history(key, params)` | Hourly account summaries (on Lighter, one row per hour, at most 744 per page) |
| `funding_payments(address, params)` | `FundingPayment` rows: the funding a wallet paid or received in `[start, end)`, one per position per hourly settlement, at most 31 days per request (Hyperliquid core and HIP-3 only) |
| `client.lighter.accounts.by_l1(l1_address, cursor, limit)` | Lighter account indices owned by an L1 address (mainnet only) |

```rust
use chrono::{Duration, Utc};
use oxarchive::resources::positions::{
    AccountHistoryParams, GetPositionsParams, MarketPositionsParams, MarketSummaryParams,
    PositionRangeParams,
};

let wallet = "0x0000000000000000000000000000000000000001";
let end = Utc::now();
let day_ago = end - Duration::days(1);

// Current positions, from the latest live snapshot
let now = client.hyperliquid.positions.get(wallet, None).await?;
for p in &now.data.positions {
    println!("{} {} {} entry={:?} uPnL={:?}", p.symbol, p.side, p.size, p.entry_price, p.unrealized_pnl);
}
if now.meta.stale == Some(true) {
    eprintln!("{}", now.meta.notice.unwrap_or_default());
}

// As of an instant: the state after every event before it
let then = client.hyperliquid.positions.get(wallet, Some(GetPositionsParams {
    timestamp: Some(day_ago.into()),
    ..Default::default()
})).await?;
println!("source={:?} quality={:?}", then.meta.source, then.meta.quality);

// Change log for one market over the last day, paged with next_cursor
let mut params = PositionRangeParams {
    symbol: Some("BTC".to_string()),
    ..PositionRangeParams::new(day_ago, end)
};
loop {
    let page = client.hyperliquid.positions.changes(wallet, params.clone()).await?;
    for c in &page.data {
        println!("{} {} {:?} -> {:?}", c.timestamp, c.event_type, c.start_position, c.end_position);
    }
    match page.next_cursor {
        Some(cursor) => params.cursor = Some(cursor),
        None => break,
    }
}

// HIP-3: filter by dex
let hip3 = client.hyperliquid.hip3.positions.get(wallet, Some(GetPositionsParams {
    dex: Some("xyz".to_string()),
    ..Default::default()
})).await?;

// Funding the wallet paid or received on HIP-3 xyz markets over the last day
// (at most 31 days per request; page with next_cursor and the same window)
let funding = client.hyperliquid.hip3.positions.funding_payments(wallet, PositionRangeParams {
    dex: Some("xyz".to_string()),
    ..PositionRangeParams::new(day_ago, end)
}).await?;
for f in &funding.data {
    println!("{} {} {:?} {:?} {}", f.timestamp, f.symbol, f.funding_rate, f.funding_amount, f.direction);
}

// Every long position in a market worth at least $100k, with totals
let market = client.hyperliquid.positions.market("BTC", Some(MarketPositionsParams {
    side: Some("long".to_string()),
    min_value: Some(100_000.0),
    ..Default::default()
})).await?;
if let Some(totals) = market.meta.position_totals() {
    println!("{} longs, top-10 share {:?}", totals.long_count, totals.top10_value_share);
}

// Lighter accounts are keyed by account index
let accounts = client.lighter.accounts.by_l1(wallet, None, None).await?;
for a in &accounts.data.accounts {
    let index: u64 = a.account_index.parse().unwrap();
    let positions = client.lighter.positions.get(index, None).await?;
    println!("account {index}: {} positions", positions.data.positions.len());
}
let rh_summary = client.rh_lighter.positions
    .market_summary("BTC", Some(MarketSummaryParams::default())).await?;

// Lighter account summary (position aggregates): now, and one row per hour
let lighter_now = client.lighter.positions.account(4521).await?;
let rh_hourly = client.rh_lighter.positions
    .account_history(4521, AccountHistoryParams::new(day_ago, end)).await?;
```

Semantics:

- **As of `T`:** the state after every event before `T`. When `T` is an exact
  UTC hour with a committed hourly snapshot, you get that snapshot with every
  field. Any other instant is reconstructed (`meta.source` is
  `reconstructed`): size, entry price and `opened_at` are exact, mark fields
  are at `T`, and the snapshot-only fields are not stated. On Hyperliquid
  and HIP-3 that means `leverage.kind` (`type` on the wire) is `unknown`, and
  `leverage.value`, the `cum_funding` members, `margin_used`,
  `return_on_equity`, and `liquidation_price` are `None`, with
  `liquidation_price_status` `unavailable`. Lighter rows keep the margin mode
  in `leverage.kind`. `data.account` is `None` on a reconstructed response.
- **Boundaries:** `meta.built_through` is how far the change log is built;
  as-of reads and change-log ranges are clamped to it, with the original value
  in `meta.requested_end` and the clamp in `meta.clamped_to`.
  `meta.finalized_through` is how far the data is final, the same meaning it
  has on Lighter trades. A time before coverage returns an empty list with
  `meta.notice` and `meta.coverage_from`.
- **Quality:** every row carries its own `quality` (`complete`, `partial`,
  `degraded`; Lighter adds `preliminary`, `unreconciled`, and `incomplete`),
  and `meta.quality` describes the snapshot. `meta.stale` is `true` when the
  latest live snapshot is more than 12 minutes old.
- **Empty wallets:** when there are no open positions, `data.account_seen` is
  `flat`, `never_seen` (no recorded activity in the covered history), or
  `outside_coverage`.
- **Market routes** serve committed snapshots only (`hour` must be an exact
  UTC hour and is echoed as `meta.snapshot_ts`). Their cursors pin the
  snapshot; if it has been replaced or has expired, the server answers HTTP
  409 and you restart without a cursor. On Lighter, the insurance, settlement,
  and system accounts are excluded unless `include_system` is set, and every
  row carries `account_kind`.
- **Funding payments** (`funding_payments`, Hyperliquid core and HIP-3):
  one row per position per hourly settlement, ordered by timestamp then
  symbol, with `position_size`, `funding_rate`, `funding_amount` and
  `direction` (`received`, `paid` or `none`). `funding_amount` is the
  wallet's cash flow in the market's collateral, which is not USDC on every
  HIP-3 market: positive when received, negative when paid. One request
  covers at most 31 days; a longer range is refused with HTTP 400
  (`invalid_parameter`), so read a longer history one window at a time. A
  cursor is bound to its window: send it with the same `start`, `end` and
  filters. Funding payments start 2025-09-27 10:00 UTC on Hyperliquid core
  and 2025-10-13 13:00 UTC on HIP-3.
- **Numbers** are decimal strings; a flat position is `"0"`.
- **Instants** are RFC 3339 UTC strings. Instants in `meta` always carry
  milliseconds (`2026-09-25T00:00:00.000Z`); instants in rows carry a
  fraction only when it is not zero (`2026-09-25T00:00:00Z`). Parse them, for
  example with `chrono::DateTime::parse_from_rfc3339`, before comparing a row
  to `meta`.

Limits and billing: wallet and account routes return up to 5,000 rows per
page (default 500), market routes up to 2,000 (default 100), summary series
up to 168 hours per page, and `all()` up to 2,000 rows per page. Position
and funding payment routes cost one credit per 1,000 rows returned, with a
minimum of one credit per request, the same rate as trades. `account()`, `account_history()`, and
`accounts.by_l1()` cost one credit per request.

### Wallet performance

Use `client.hyperliquid.wallets` or `client.hyperliquid.hip3.wallets` for `pnl`, `performance` and `fills`. On Hyperliquid core, `client.hyperliquid.wallets()` also has `transfers` and `transfers_summary`. Use `iterate_fills` or `iterate_transfers` to follow cursors within one window.

For Lighter, use `client.lighter.accounts` or `client.rh_lighter.accounts` with an account index. Both have `pnl` and `performance`. L1 address lookup remains mainnet only.

Set `OXARCHIVE_API_KEY` before running this example.

```rust
#[tokio::main]
async fn main() -> oxarchive::Result<()> {
    let client = oxarchive::OxArchive::from_env()?;
    let address = "0x010461c14e146ac35fe42271bdc1134ee31c703a";
    let page = client.hyperliquid.wallets.pnl(address, Default::default()).await?;
    for bucket in page.data {
        println!("{} {}", bucket.timestamp, bucket.net_pnl_usd);
    }
    Ok(())
}
```

Included with Build, Pro, Scale and Enterprise. `fees_usd` already includes `builder_fees_usd`. Do not add the two.

### Wallet Classification (Hyperliquid and HIP-3)

Precomputed daily behavior metrics for active wallets: order counts, cancel
and fill rates, maker share, order sizes, volume, fees, realized PnL, and TWAP,
priority gas, and builder usage. Filter, sort, and page with `offset` until it
reaches `total`. The snapshot date defaults to yesterday (UTC). Available on
`client.hyperliquid.wallets` and `client.hyperliquid.hip3.wallets`.

```rust
use chrono::{Duration, Utc};
use oxarchive::WalletClassifyParams;

// Two days ago (the default, yesterday, is the latest snapshot)
let date = Utc::now().date_naive() - Duration::days(2);
let page = client.hyperliquid.wallets.classify(WalletClassifyParams {
    min_orders: Some(1000),
    sort: Some("total_volume_usd".to_string()),
    order: Some("desc".to_string()),
    limit: Some(100),
    uses_twap: Some(true),
    date: Some(date),
    ..Default::default()
}).await?;
println!("{} wallets match on {}", page.total, page.date);
for wallet in &page.wallets {
    println!("{}: cancel rate {:?}, maker ratio {:?}", wallet.address, wallet.metrics.cancel_rate, wallet.metrics.maker_ratio);
}

let hip3 = client.hyperliquid.hip3.wallets.classify(WalletClassifyParams::default()).await?;
```

Every metric is an `Option`, and metrics added to the API later are kept in
`metrics.extra`.

### Freshness

Check when each data type was last updated for a specific coin.

```rust
let freshness = client.hyperliquid.freshness("BTC").await?;
let lighter_freshness = client.lighter.freshness("BTC").await?;
let rh_freshness = client.rh_lighter.freshness("BTC").await?;
let hip3_freshness = client.hyperliquid.hip3.freshness("xyz:XYZ100").await?;
let spot_freshness = client.hyperliquid.spot.freshness("HYPE-USDC").await?;
```

### Summary

Combined market snapshot: mark/oracle price, funding rate, open interest, 24h volume, and liquidation volumes.

```rust
let summary = client.hyperliquid.summary("BTC").await?;
let lighter_summary = client.lighter.summary("BTC").await?;
let rh_summary = client.rh_lighter.summary("BTC").await?;
let hip3_summary = client.hyperliquid.hip3.summary("xyz:XYZ100").await?;
```

### Price History

Mark, oracle, and mid price history. Supports aggregation intervals.

```rust
// The last 24 hours, in Unix milliseconds
let end = chrono::Utc::now().timestamp_millis();
let start = end - 24 * 60 * 60 * 1000;
let prices = client.hyperliquid.price_history(
    "BTC",
    start,
    end,
    Some("1h"),         // interval
    Some(100),          // limit
    None,               // cursor
).await?;
```

### Cumulative Volume Delta

Taker buy and sell notional per bucket, their difference (`delta`), and a
running total (`cumulative_delta`), for Hyperliquid core and HIP-3 symbols.
Each bucket's `timestamp` is its open time as an RFC 3339 UTC string, with
`timestamp_ms` in Unix milliseconds.
Intervals are `1m`, `5m`, `15m`, `30m`, `1h` (the default), `4h`, `1d`, and
`1w`. Buckets are labelled by their open time in UTC and omitted when they
hold no trades; `4h`, `1d`, and `1w` buckets open on UTC epoch boundaries, so
`1w` buckets open on Thursdays.

A page holds up to `limit` buckets (default 500, max 10,000). Follow
`next_cursor` with the same `start`, `end`, and `interval` while `has_more`
is `true`; below `1h` a page can be short and still have more. `cumulative_delta`
restarts on every page, so rebuild it from `delta` when joining pages, and
`meta.notice` says when a response is one page of several. Without `start` or
`cursor`, the response is the newest `limit` buckets of the 24 hours before
`end`.

```rust
use chrono::{Duration, Utc};
use oxarchive::CvdParams;
use oxarchive::types::CandleInterval;

// The last 24 hours at five-minute buckets
let end = Utc::now();
let start = end - Duration::days(1);
let mut buckets = Vec::new();
let mut cursor = None;
loop {
    let page = client.hyperliquid.cvd("BTC", CvdParams {
        start: Some(start.into()),
        end: Some(end.into()),
        interval: Some(CandleInterval::FiveMinutes),
        cursor,
        limit: None,
    }).await?;
    buckets.extend(page.data);
    if !page.has_more {
        break;
    }
    cursor = page.next_cursor;
}
// Rebuild the running total across pages from `delta`.
let mut running = 0.0;
for bucket in &buckets {
    running += bucket.delta;
    println!("{} delta {:.2} running {:.2}", bucket.timestamp, bucket.delta, running);
}

// HIP-3 keeps the builder prefix and case; the last 24 hours at 1h.
let hip3 = client.hyperliquid.hip3.cvd("xyz:XYZ100", CvdParams::default()).await?;
```

### Trade Intent, USDC Flows, Moving-Average Breadth and Positioning

These four datasets and the momentum factor are included with the Build,
Pro, Scale and Enterprise plans. On Free the API answers HTTP 403 `forbidden`, and
`Error::plan_required()` returns the plans that include the dataset:

```rust
use oxarchive::PositioningWindow;

match client.hyperliquid.positioning.current(PositioningWindow::OneHour).await {
    Ok(page) => println!("{} perps", page.data.len()),
    Err(e) => match e.plan_required() {
        Some(plan) => eprintln!("Included with {:?}: {:?}", plan.required_plans, plan.upgrade_url),
        None => eprintln!("{e}"),
    },
}
```

The `iterate*` methods return a `CursorPages` pager. It sends the same
parameters on every page and follows `next_cursor` until a page comes back
without one; a page can be short, or empty, and still be followed by more, so
it never stops on the size of a page. `start` is required, and when `end` is
not set the pager fixes it to the current time once, before the first
request. `next_page()` returns each page with its `meta`; `collect_all()`
returns every row.

#### Trade intent (Hyperliquid and HIP-3)

`client.hyperliquid.trade_intent` and `client.hyperliquid.hip3.trade_intent`
answer why a market traded, per bucket: the USD volume of new longs and
shorts (`open_long`, `open_short`), profit taken (`tp_long`, `tp_short`),
positions stopped out (`stop_long`, `stop_short`: closes at a loss,
liquidations and auto-deleveraging) and flips through zero (`flip_ls`,
`flip_sl`). Both sides of every trade count; market makers' legs are in
`mm_usd` only. The `winners_*` and `losers_*` fields describe the market's
trailing-72h winners and losers as aggregates: no wallet is named.

- Intervals: `1s`, `5s`, `15s`, `1m`, `5m`, `15m`, `1h` (default), `4h`,
  `1d`. Up to 2,000 buckets per page (default 500).
- Coverage (UTC): hourly intervals from 2025-05-25 15:00 on Hyperliquid and
  from 2025-10-13 12:00 on HIP-3, minute intervals from 2026-07-14 00:00,
  second intervals for the last 3 days.
- Second buckets carry no `close`, `price_source` or cohort position. A
  second without a record had no trades, up to `meta.built_through`. A market
  idle for more than 7 days has no buckets: a gap, not zero.
- `quality` is `ok`, `partial` or `quarantined` (cohort figures `None`).
  `preliminary` buckets hold data from the hour in progress
  (`preliminary_from` says where it begins) and are replaced as the final
  data lands; `is_final` buckets do not change. `method` names the method
  version.
- Set `start` and `end` when paging. A 503 `upstream_unavailable` for a read
  that took too long is retryable: lower `limit` or narrow the window.

```rust
use oxarchive::{TradeIntentInterval, TradeIntentParams};

let buckets = client
    .hyperliquid
    .trade_intent
    .iterate("BTC", TradeIntentParams {
        start: Some("2026-11-02T00:00:00Z".into()),
        end: Some("2026-11-03T00:00:00Z".into()),
        interval: Some(TradeIntentInterval::OneHour),
        ..Default::default()
    })?
    .collect_all()
    .await?;
for b in &buckets {
    println!("{} new longs {:.0} stopped longs {:.0}", b.timestamp, b.open_long, b.stop_long);
}

// HIP-3 keeps the builder prefix and case.
let hip3 = client.hyperliquid.hip3.trade_intent
    .history("xyz:XYZ100", TradeIntentParams::default())
    .await?;
```

#### USDC flows (Hyperliquid)

`client.hyperliquid.usdc_flows` lists USDC entering and leaving HyperCore:
Arbitrum bridge deposits and withdrawals (`deposit`, `withdraw`) and
transfers to and from HyperEVM (`evm_in`, `evm_out`), which also carry CCTP
transfers. Each event names the HyperCore account (`user`). Coverage starts
at 2025-09-27 09:33 UTC, the first flow.

- `history()` and `iterate()` return events oldest first in execution
  order, up to 1,000 per page (default 100), filtered by `min_usd` and
  `kind`. `id` (`block:index`) is each event's identity: join pages and
  deduplicate on it, since one bridge batch can carry up to 10 withdrawals
  under one hash and time. With a high `min_usd` a page reads at most 31 days
  of history, so pages can be empty while more follow.
- Events in the last 3 hours can still be added after you read them: re-read
  that span and deduplicate on `id`.
- `volume()` and `iterate_volume()` return totals per bucket (`1m`, `5m`,
  `15m`, `30m`, `1h` default, `4h`, `1d`), zeros included, never past the
  bucket still filling. Totals count every flow, so they take no `min_usd` or
  `kind`; `net_usd` is deposits and HyperEVM inflows less withdrawals and
  HyperEVM outflows.

```rust
use oxarchive::{UsdcFlowKind, UsdcFlowVolumeParams, UsdcFlowsParams};
use oxarchive::types::OiFundingInterval;

let mut pages = client.hyperliquid.usdc_flows.iterate(UsdcFlowsParams {
    start: Some("2026-11-01T00:00:00Z".into()),
    end: Some("2026-11-02T00:00:00Z".into()),
    min_usd: Some(1_000_000.0),
    kind: Some(UsdcFlowKind::Withdraw),
    ..Default::default()
})?;
while let Some(page) = pages.next_page().await? {
    for e in &page.data {
        println!("{} {} {:.2} {:?}", e.id, e.kind, e.amount_usd, e.user);
    }
}

let daily = client.hyperliquid.usdc_flows.volume(UsdcFlowVolumeParams {
    start: Some("2026-10-01T00:00:00Z".into()),
    end: Some("2026-11-01T00:00:00Z".into()),
    interval: Some(OiFundingInterval::OneDay),
    ..Default::default()
}).await?;
```

#### Breadth above the n-day moving average (Hyperliquid and HIP-3)

`client.hyperliquid.breadth_ma` and `client.hyperliquid.hip3.breadth_ma`
give the share of perps above their 5, 20, 50 or 200-day moving average, and
the quartiles of how far above or below (`distance`, `price / average - 1`).
The length `n` is required: each answers a different question and starts on
its own date (UTC).

| Venue | n = 5 | n = 20 | n = 50 | n = 200 |
| --- | --- | --- | --- | --- |
| Hyperliquid | 2025-03-27 | 2025-04-11 | 2025-05-11 | 2025-10-08 |
| HIP-3 | 2025-12-27 | 2026-01-11 | 2026-02-10 | 2026-07-10 |

- `current(n)` is the newest 1-minute reading, about 4 minutes behind now.
  `history()` and `iterate()` take `1m` (default), `5m`, `15m`, `30m`, `1h`,
  `4h` or `1d`, up to 1,000 buckets per page (default 100). A bucket carries
  its last reading, as of its end (`calculated_at`). Never average
  `value_pct` across buckets.
- Candidates are every perp the venue ever listed, from its first 1-minute
  bar. A delisted perp stays a candidate, counted in `excluded_stale_price`
  from 24 hours after its last trade, and a perp younger than n days counts in
  `excluded_short_history`. So `coverage_ratio` depends on n, is not a
  data-quality ratio, and is not comparable with above-VWAP breadth.
  `value_pct` and `distance` are `None` when nothing is eligible.
- The cursor is opaque; it is not the above-VWAP breadth cursor. A 503
  `upstream_unavailable` right after the service restarts is retryable.

```rust
use oxarchive::{BreadthMaHistoryParams, BreadthMaLength};
use oxarchive::types::OiFundingInterval;

let now = client.hyperliquid.breadth_ma.current(BreadthMaLength::TwoHundred).await?;
println!("{:?}% above the 200-day average, {} eligible", now.value_pct, now.counts.eligible);

let daily = client.hyperliquid.hip3.breadth_ma.history(BreadthMaLength::Fifty, BreadthMaHistoryParams {
    start: Some("2026-10-01T00:00:00Z".into()),
    end: Some("2026-11-01T00:00:00Z".into()),
    interval: Some(OiFundingInterval::OneDay),
    ..Default::default()
}).await?;
```

#### Positioning (Hyperliquid and HIP-3)

`client.hyperliquid.positioning.current(window)` and
`client.hyperliquid.hip3.positioning.current(window)` return every listed
perp over a trailing `1h`, `4h` or `24h` window in one call, sorted by
symbol: open interest at the start and end, mark price at the start and end,
taker buy and sell notional, liquidations, and each market's typical move
over windows of that length (`typical_price`, `typical_oi`, `typical_flow`:
the median absolute move over windows sliding by 5 minutes across about the
last 6.9 days, `None` under 288 counted windows).

- The current window only: no history, no paging and no symbol filter. The
  window ends at the newest 5-minute close, about 4 minutes behind now, which
  `meta.as_of` names. Delisted perps are not included.
- Open interest and marks are `None` when that 5-minute bucket has no
  reading, never 0.
- A 503 `upstream_unavailable` ("still being prepared") is retryable.

```rust
use oxarchive::PositioningWindow;

let section = client.hyperliquid.positioning.current(PositioningWindow::FourHours).await?;
println!("As of {:?}", section.meta.as_of);
for r in section.data.iter().filter(|r| r.liq_long_usd > 0.0) {
    println!("{}: long liquidations {:.0} USD, taker buy {:.0}, sell {:.0}", r.symbol, r.liq_long_usd, r.buy_usd, r.sell_usd);
}
```

#### Momentum factor (Hyperliquid)

`client.hyperliquid.factors.momentum` serves every Hyperliquid core perp's
momentum score at an hour, and the returns of the long-short momentum factor
built from those scores (method `momentum/1`). The lookback is required on
every call: `MomentumLookback::SevenDays` (`7d`) or
`MomentumLookback::FourteenDays` (`14d`). A perp's `score` is its
close-to-close return over the lookback (`ret`) divided by the standard
deviation of its last 30 days of hourly returns (`vol`).

- `get(lookback, at)` and `current(lookback)` return one reading as of the
  close of an hour (the hour at or before `at`, default now; a later time
  gets the newest reading): every perp eligible then, strongest first, with
  60 days of history and dollar volume in the 30 days before the universe
  pick in force. `pct_rank` is the score's percentile rank among them (ties
  averaged), `quintile` the fifth it falls in (5 at or above 0.8, 1 at or
  below 0.2), and `in_top25` and `in_top50` say whether the perp is in each
  universe at that hour. A reading is never paged.
- `returns(lookback, params)` returns the factor's return per bucket, oldest
  first, and `iterate_returns(lookback, params)` walks every page. The
  universe is the top 25 (`MomentumUniverse::Top25`, the default) or top 50
  (`MomentumUniverse::Top50`) perps by 30-day dollar volume, re-picked every
  30 days, with delisted perps included while they traded. Every 168 hours
  (Saturdays 00:00 UTC, earning from 01:00) the factor goes long the top
  fifth of the universe on the score and short the bottom fifth, each leg
  weighted by inverse volatility and summing to 1.
- A bucket's `ret` is `long_ret` minus `short_ret`, the sum of the factor's
  hourly returns over the `hours` it holds (simple, not compounded), gross of
  fees and funding. `longs` and `shorts` are the legs' sizes in force at the
  bucket's last hour; with `holdings: Some(true)`, `holdings` lists that
  rebalance's weights (positive long, negative short).
- Intervals: `1d` (default) and `1h`, on UTC boundaries. Up to 1,000 buckets
  per page (default 100). `start` defaults to 30 days before `end`, and `end`
  to now.
- Coverage: scores and returns from 2025-05-24 01:00 UTC. A request that
  ends before then is empty, with `meta.coverage_from` and `meta.notice`.
  `is_final` is `true` once every candle a record is made from is final (and,
  for a bucket, once the bucket has closed).
- A 503 `upstream_unavailable` ("still being prepared") on the first request
  after the service restarts is retryable.

```rust
use oxarchive::{MomentumInterval, MomentumLookback, MomentumReturnsParams, MomentumUniverse};

let scores = client.hyperliquid.factors.momentum.current(MomentumLookback::SevenDays).await?;
for s in scores.data.iter().take(5) {
    println!("{} ret={:?} vol={:?} score={} pct_rank={} quintile={}", s.symbol, s.ret, s.vol, s.score, s.pct_rank, s.quintile);
}

let past = client
    .hyperliquid
    .factors
    .momentum
    .get(MomentumLookback::FourteenDays, Some("2026-11-01T12:00:00Z".into()))
    .await?;

let page = client.hyperliquid.factors.momentum.returns(MomentumLookback::SevenDays, MomentumReturnsParams {
    universe: Some(MomentumUniverse::Top25),
    start: Some("2026-10-01T00:00:00Z".into()),
    end: Some("2026-11-01T00:00:00Z".into()),
    interval: Some(MomentumInterval::OneDay),
    holdings: Some(true),
    ..Default::default()
}).await?;
for b in &page.data {
    println!("{} ret={} long={} short={} longs={} shorts={}", b.timestamp, b.ret, b.long_ret, b.short_ret, b.longs, b.shorts);
}

let all = client
    .hyperliquid
    .factors
    .momentum
    .iterate_returns(MomentumLookback::FourteenDays, MomentumReturnsParams {
        universe: Some(MomentumUniverse::Top50),
        start: Some("2025-06-01T00:00:00Z".into()),
        end: Some("2026-11-01T00:00:00Z".into()),
        ..Default::default()
    })?
    .collect_all()
    .await?;
println!("{} daily buckets, {} readings at {}", all.len(), past.data.len(), past.data.first().map_or("", |s| s.timestamp.as_str()));
```

### Sports Odds

Main game lines (moneyline, spread and total) for the games of each league the
venues list, matched across venues into one canonical event per game, with every
venue's own price. The venues are Hyperliquid HIP-4 (`hip4`), Kalshi (`kalshi`),
Polymarket (`polymarket`) and Polymarket US (`polymarket_us`).
`client.sports.venues.list()` returns the venues served, how each quotes and clocks
its prices, its fee schedule and the first instant it is served (`available_from`);
`client.sports.coverage.get()` returns each venue's coverage gaps.

HIP-4 and Polymarket prices are recorded on every venue update; Kalshi and
Polymarket US are polled, about every minute near game time and otherwise every
10 minutes, so their history holds the prices seen at each poll.

Prices come from each venue's public market data. 0xArchive is not affiliated with or endorsed by Kalshi, Polymarket, Polymarket US or Hyperliquid; their names and marks belong to their owners. Odds are recorded market data, not betting or investment advice.

```rust
use chrono::{Duration, Utc};
use oxarchive::{
    SportsCoverageParams, SportsEventStatus, SportsEventsParams, SportsMarketFilter,
    SportsOddsHistoryParams, SportsOddsParams,
};

let now = Utc::now();
let day_ago = now - Duration::days(1);

// What is served
let leagues = client.sports.leagues.list().await?; // league id, sport, 2-way or 3-way, venues
let venues = client.sports.venues.list().await?;   // price format, clock, fee schedule, available_from
let coverage = client.sports.coverage.get(SportsCoverageParams {
    venues: vec!["kalshi".into()],
    start: Some((now - Duration::days(7)).into()),
    ..Default::default()
}).await?;
for venue in &coverage {
    for gap in &venue.gaps {
        println!("{} {} to {:?}: {}", venue.venue, gap.from, gap.to, gap.reason);
    }
}

// Games by scheduled start (default: from 24 hours ago to 8 days later)
let page = client.sports.events.list(SportsEventsParams {
    league: Some("nfl".into()),
    status: Some(SportsEventStatus::Scheduled),
    ..Default::default()
}).await?;
let event = &page.data[0];
println!("{} {:?} at {:?} {}", event.event_id, event.away.name, event.home.name, event.scheduled_start);

// One game: what each venue says about it, and the current main lines
let detail = client.sports.events.get(&event.event_id).await?;

// Each venue's prices now
let odds = client.sports.odds.current(&event.event_id, SportsOddsParams {
    market: Some(SportsMarketFilter::Moneyline),
    ..Default::default()
}).await?;
for venue in &odds.data.venues {
    if !venue.collected {
        continue; // odds.meta.notice says why
    }
    for market in &venue.markets {
        for outcome in &market.outcomes {
            println!("{} {} {} {:?} {:?}", venue.venue, market.market_type, outcome.side, outcome.prob, outcome.american);
        }
    }
}

// The prices at another instant
let earlier = client.sports.odds.get(&event.event_id, Some(day_ago.into()), SportsOddsParams::default()).await?;

// Every recorded change over a window, across venues, in time order
let mut pages = client.sports.odds.iterate_history(&event.event_id, SportsOddsHistoryParams {
    market: Some(SportsMarketFilter::Spread),
    start: Some(day_ago.into()),
    ..Default::default()
})?;
while let Some(page) = pages.next_page().await? {
    for row in &page.data {
        println!("{:?} {} {} {:?} {:?} {}", row.time.as_ref().or(row.observed_at.as_ref()), row.venue, row.side, row.line, row.prob, row.kind);
    }
}
```

- **Prices.** `prob` is the takeable price as an implied probability, the cost of
  1 unit of payout. `decimal` and `american` are derived from it, `price_native` is
  the venue's own number in `price_format`, and `bid_prob` is the bid where the
  venue quotes one. `fee_adjusted` applies the venue's fees from the schedule in
  force at the price's time, with `basis` `published` (the venue's own figure) or
  `assumed`; it is `None` where no schedule covers the venue.
- **Lines.** Spread lines are keyed by the home team's handicap. By default each
  market's main line is returned; `SportsLines::All` returns every line with `main`
  set. `SportsOutcomes::All` adds the outcomes that are not on a canonical line (the
  NO side of a moneyline, of a 3-way market, or at a line that can push), in
  `other_outcomes` and as history rows.
- **Clocks.** `time` is the venue's or the chain's time of a price, `None` when the
  venue sends none, and `observed_at` is when it was received. HIP-4 prices also
  carry their block (`bn`, `block_time`).
- **Coverage.** A venue that was not collecting at the instant has `collected`
  `false` and no prices, and `meta.notice` says why. A history window that overlaps
  a coverage gap names it in `meta.notice`.
- **Paging.** `events.list()` pages up to 1,000 events (default 100) and
  `odds.history()` up to 5,000 rows (default 1,000). To page, pass `next_cursor` as
  `cursor` with the same filters; `start` and `end` can be left out, because the
  cursor carries the window, and a different window sent with a cursor is refused
  with `invalid_cursor`. `events.iterate()` and `odds.iterate_history()` follow every
  page for you.
- **Errors.** An unknown event id returns `Error::Api` with `ErrorCode::NotFound`.
  An event that was merged into another also returns `ErrorCode::NotFound`, and
  `Error::merged_into()` returns the id to use instead. A venue that is not served
  returns `ErrorCode::InvalidParameter` with the served venues in `valid_values`.
- **Plans and credits.** Every plan, Free included, can call every sports route;
  Free reads the most recent 30 days. The catalogs, one event and the odds at an
  instant cost 1 credit per call, every venue included. History costs 1 credit per
  1,000 rows, at least 1 per call.

### SEC EDGAR Filings and Financial Facts

SEC EDGAR filings from 1980, each with its acceptance time to the second, the text of
each filing's documents, each company's reported XBRL values as known at any past
time, and, for companies with a HIP-3 market, what the perp did after each filing.
Source: SEC EDGAR. 0xArchive is not affiliated with or endorsed by the SEC. For
information only; not investment advice.

| Method | Route | Returns |
| --- | --- | --- |
| `client.sec.filings.list()` / `.iterate()` | `GET /v1/sec/filings` | Filings newest first by acceptance time, cursor paged (up to 200 per page, default 50) |
| `client.sec.filings.get(accession)` | `GET /v1/sec/filings/{accession}` | One filing with every filer |
| `client.sec.filings.documents(accession)` | `GET /v1/sec/filings/{accession}/documents` | Every document of the filing by sequence, with whether its text is held and SEC's copy |
| `client.sec.filings.document(accession, seq, params)` / `.document_text()` | `GET /v1/sec/filings/{accession}/documents/{seq}` | A document's text (markup taken out) or the document as filed, up to 1,000,000 characters per call, cursor paged |
| `client.sec.facts.history()` | `GET /v1/sec/facts` | One value per period of one XBRL concept, as known at `as_of` |
| `client.sec.companies.list()` | `GET /v1/sec/companies` | Companies by CIK, ticker or name, with their Hyperliquid markets (up to 100, default 20) |
| `client.hyperliquid.hip3.filings.list()` / `.iterate()` | `GET /v1/hyperliquid/hip3/filings` | Filings of companies with a HIP-3 market, each market with the perp's reaction |

```rust
use oxarchive::{
    Hip3FilingsParams, SecCompaniesParams, SecDocumentFormat, SecDocumentParams, SecFactsParams,
    SecFilingsParams,
};

// Find a company and its markets
let companies = client.sec.companies.list(SecCompaniesParams {
    q: Some("nvidia".into()),
    ..Default::default()
}).await?;
for c in &companies.data {
    println!("{} {} {:?} {:?}", c.cik, c.name, c.tickers, c.markets.iter().map(|m| &m.symbol).collect::<Vec<_>>());
}

// A company's earnings 8-Ks (item 2.02), newest first, paged back through the whole history
let mut pages = client.sec.filings.iterate(SecFilingsParams {
    ticker: Some("NVDA".into()),
    form: vec!["8-K".into()],
    items: vec!["2.02".into()],
    ..Default::default()
})?;
while let Some(page) = pages.next_page().await? {
    for f in &page.data {
        println!("{} {} accepted {:?} {}", f.accession, f.form, f.accepted_at, f.index_url);
    }
}

// One filing
let filing = client.sec.filings.get("0001045810-26-000088").await?;
println!("{:?} {:?}", filing.items.iter().map(|i| &i.code).collect::<Vec<_>>(), filing.url);

// The documents of the filing, and the press release's text
let docs = client.sec.filings.documents("0001045810-26-000088").await?;
for d in &docs.data {
    println!("{} {} {:?} held={} chars={} {:?}", d.seq, d.doc_type, d.filename, d.text_available, d.text_length, d.text_omitted);
}
let release = client.sec.filings.document_text("0001045810-26-000088", 2, SecDocumentParams::default()).await?;
println!("{} of {} characters, starting {:?}", release.length, release.text_length, release.text.lines().next());
let page = client.sec.filings.document("0001045810-26-000088", 2, SecDocumentParams {
    format: Some(SecDocumentFormat::Original),
    limit: Some(10_000),
    ..Default::default()
}).await?;
println!("{} characters of the HTML as filed, more: {}", page.data.length, page.has_more);

// Net income as it was known before a later filing revised it
let known_then = client.sec.facts.history(SecFactsParams {
    ticker: Some("NVDA".into()),
    unit: Some("USD".into()),
    start: Some("2016-04-01".into()),
    end: Some("2016-05-31".into()),
    as_of: Some("2016-11-22T21:00:00Z".into()),
    ..SecFactsParams::new("us-gaap:NetIncomeLoss")
}).await?;
for f in &known_then.data {
    // 196000000 for the quarter ended 2016-05-01 (10-Q accepted 2016-05-25). The Q3 10-Q, accepted
    // 2016-11-22 21:29:33 UTC, reported the same quarter as 208000000 (a retrospective accounting change).
    println!("{:?}..{} {} first={} reports={}", f.period_start, f.period_end, f.value, f.first_value, f.reports);
}

// What the HIP-3 perp did after each earnings filing
let page = client.hyperliquid.hip3.filings.list(Hip3FilingsParams {
    symbol: Some("xyz:NVDA".into()),
    items: vec!["2.02".into()],
    ..Default::default()
}).await?;
for f in &page.data {
    for m in &f.markets {
        match &m.reaction {
            Some(r) => println!(
                "{} {} at {:?} 5m {:?}% 1h {:?}% next open {:?}% 24h {:?}% ({})",
                f.filing.accession, m.symbol, r.at.mid, r.after_5m.move_pct, r.after_1h.move_pct,
                r.next_open.move_pct, r.after_24h.move_pct, r.status
            ),
            None => println!("{} {} not measured yet", f.filing.accession, m.symbol),
        }
    }
}
```

- **Coverage.** Filings from 1980-01-02 05:00 UTC, the first acceptance time in SEC's
  archive. Most filings accepted before 2002-04-29 carry SEC's placeholder acceptance
  time, midnight Eastern. Financial facts from filings dated 2009-04-15 on; the periods
  they report reach further back. HIP-3 filings from 2026-02-16 16:57 UTC, the first
  HIP-3 order book; a `start` before it sets `meta.coverage_from` and `meta.notice`, and
  earlier filings of those companies are on `client.sec.filings`.
- **Companies.** Filter filings by `cik`, `ticker` (resolved to the company's CIK) or
  `market` (a Hyperliquid market, resolved through a curated company map), at most one.
  A market that is not a company, such as `xyz:CL` (crude oil), is refused with
  `ErrorCode::NotFound`, never matched to a company by ticker. `form` and `items` take up
  to 20 values each.
- **Default window.** With `cik`, `ticker` or `market` and no `start`, the company's
  filings come newest first and page back through its whole history: each page reads at
  most the plan's per-request range (1,460 days on paid plans) back from the cursor or
  `end`, never before 1980-01-02, and `next_cursor` continues to the archive's start. A
  page can hold fewer filings than `limit`, or none, while `has_more` is true: page until
  `has_more` is false, never stop on a short or empty page. `end` alone with a company
  pages back from `end`. Without a company the window defaults to the 30 days before
  `end`. An explicit `start` more than 1,460 days before `end` answers 400
  `historical_range_exceeded` (`ErrorCode::HistoricalRangeExceeded`), and its message
  says how to page. On `client.hyperliquid.hip3.filings`, `symbol` without `start` runs
  from the first HIP-3 order book (2026-02-16 16:57 UTC), paged the same way.
- **Clocks.** `accepted_at` is when EDGAR accepted the filing, to the second (UTC).
  `observed_at` is when 0xArchive first held the filing; `None` for filings loaded from
  SEC's archive, where that time was not recorded. Filings the live poll catches, and
  filings the nightly refresh adds, carry the time they were first held. Each time has a
  Unix-millisecond twin (`*_ms`), and an unknown time is `None`. `primary_document`, `size_bytes`, `url` and the XBRL flags of a filing
  received in the last day can be `None` until SEC's next nightly archive.
- **Documents.** `documents()` lists every document of a filing by sequence (1 is the
  filing itself), each with `type`, `filename`, `markup` (`html`, `xml` or `text`),
  `size` in bytes, `text_length` and `original_length` in characters, and `url`, SEC's
  own copy. Text is held for HTML, XML and plain-text documents; attachments (images,
  PDFs, spreadsheets, archives), raw XBRL (the values are on `client.sec.facts`) and
  asset-level data are listed with `text_available` `false` and `text_omitted` saying
  why (`SecDocument::omitted_reason()`). A filing whose text is not held yet is an empty
  list with `meta.notice`. Not paged.
- **Document text.** `document()` returns up to `limit` characters (1,000 to 1,000,000,
  default 1,000,000) of the text with its markup taken out (`SecDocumentFormat::Text`,
  the default: HTML as lines with table cells separated by tabs, XML as `path: value`
  lines, plain text as filed) or of the document as filed (`SecDocumentFormat::Original`).
  `offset`, `length` and `text_length` place the page; pass `next_cursor` back as
  `cursor` with the same `format` for the rest, or call `document_text()`, which follows
  every page and joins them. A document whose text is not held is `ErrorCode::NotFound`,
  and the message names SEC's copy. `text_truncated` is `true` for a document longer
  than 64 MB as filed, whose text stops there.
- **Text coverage.** Filing text is being loaded from SEC's daily feed archive
  (1995-09-15 onward); coverage grows daily until complete. The current first date is
  `available_from` on the `sec_documents` row of `client.capabilities()`: the oldest day
  loaded without a gap, which moves back as loading continues. The archive has no files
  for 1996-04-01 to 1996-09-30. New filings are usually readable within a minute of
  acceptance. A filing whose text is not held is an empty list with `meta.notice`, and
  one accepted before the current first date also carries `meta.coverage_from`.
- **Point in time.** `facts.history()` returns one value per period (taxonomy, unit,
  period start and end). With `as_of`, only values from filings accepted by then count,
  the latest per period: until a later filing restates or revises a value, the
  first-reported one; after it, the new one. `first_value`, `first_accession` and
  `reports` show whether a period's value changed. `start` and `end` bound the period end (the UTC date counts). Not paged: more
  than 20,000 reports in one call is refused with `ErrorCode::InvalidParameter`; pass
  `unit` or narrow `start` and `end`.
- **Reactions.** Reactions are recorded order book data, for information only and not
  investment advice. Each HIP-3 market of a filing's company carries `reaction`: the order
  book's mid at acceptance (`at`) and at +5 minutes (`after_5m`), +1 hour (`after_1h`),
  +24 hours (`after_24h`) and the next regular US equity open, 09:30 ET (`next_open`),
  each with `move_pct` from acceptance in percent and the `book_time` of the snapshot
  read. A mid is `None`, never 0, where the book had no mid within 15 minutes before the
  point or the point has not passed yet. `status` is `measuring` until every point has
  passed, then `final`; `reaction` is `None` until the filing has been measured. With
  `symbol`, only that market is listed.
- **Paging.** Pass `next_cursor` back as `cursor` with the same filters. `iterate()`
  follows every page for you, fixes `end` once when it is not set, and stops only when a
  page carries no `next_cursor` (`has_more` false), never on a short or empty page.
- **Errors.** An unknown ticker, a market that is not a company, or an accession number
  that is not held is `ErrorCode::NotFound`. A malformed parameter is
  `ErrorCode::InvalidParameter` with `param` naming it, an inverted window
  `ErrorCode::InvalidTimeRange`, an explicit window longer than the plan's per-request
  range `ErrorCode::HistoricalRangeExceeded`, and a cursor that cannot be read
  `ErrorCode::InvalidCursor`. A malformed accession number (`0001045810-26-000088` is
  the form), more than one of `cik`, `ticker` and `market`, or a `limit` outside its
  range is refused before sending with `Error::InvalidParam`.
- **Plans and credits.** Build, Pro, Scale and Enterprise plans; each call costs 1
  credit, so `document_text()` costs 1 per page it reads. On other plans the API answers
  HTTP 403 `forbidden`, and `Error::plan_required()` returns the plans that include
  `sec_filings`, `sec_documents` or `sec_facts`.
- **Webhooks.** Where `client.webhooks.event_types()` lists `sec.filing`, a new filing is
  delivered when 0xArchive holds it, usually within a minute of acceptance; a filing the
  live poll misses is added by the nightly refresh, and the webhook delivers it then.
  Filter by `form`, `items`, `cik`, `ticker` or `market`; `data.filing` has the shape of
  `client.sec.filings.get()`.

## Data Quality Monitoring

Monitor data coverage, incidents, latency, and SLA compliance.

```rust
// System health status
let status = client.data_quality.status().await?;
println!("System: {}", status.status);

// Data coverage (status_coverage() is the public summary the status page shows)
let coverage = client.data_quality.coverage().await?;
let public_coverage = client.data_quality.status_coverage().await?;

// Symbol-specific coverage with gap detection
let btc = client.data_quality.symbol_coverage("hyperliquid", "BTC").await?;
// Symbols keep their case and are percent-encoded (`xyz:XYZ100`, `HYPE-USDC`, `#0`);
// choose the gap-detection window with symbol_coverage_with().
use oxarchive::resources::data_quality::{ListIncidentsParams, SymbolCoverageParams};
let now = chrono::Utc::now();
let xyz100 = client.data_quality.symbol_coverage_with("hip3", "xyz:XYZ100", SymbolCoverageParams {
    from: Some((now - chrono::Duration::days(7)).into()),
    to: Some(now.into()),
}).await?;

// Incidents
let incidents = client.data_quality.list_incidents(None).await?;
let lighter_incidents = client.data_quality.list_incidents_with(ListIncidentsParams {
    exchange: Some("lighter".to_string()),
    limit: Some(20),
    offset: Some(0),
    ..Default::default()
}).await?;
println!("{:?} lighter incidents", lighter_incidents.pagination.map(|p| p.total));
let incident = client.data_quality.get_incident("inc-123").await?;

// Latency and SLA
let latency = client.data_quality.latency().await?;
let sla = client.data_quality.sla(None, None).await?;

// Account positions freshness, one row per venue
for venue in client.data_quality.positions_freshness().await? {
    println!("{} {}: {:?}s old, stale={}", venue.venue, venue.product, venue.live_age_seconds, venue.stale);
}
```

## Webhooks

Signed HTTP notifications for market, account, archive, export, and billing
events. `client.webhooks` covers the management routes under `/v1/webhooks`,
and `oxarchive::webhook_signature` verifies the deliveries your receiver gets.
Management calls cost no credits; the estimate and the dry-run are metered like
the market data they return.

Webhook delivery starts on the Build plan. Free keeps the estimate and the
dry-run, so a rule can be designed and sized before there is anywhere to
deliver it.

| Plan | Endpoints | Subscriptions | Watched wallets | Deliveries per day |
|------|-----------|---------------|-----------------|--------------------|
| Free | Not available | Not available | Not available | Not available |
| Build | 1 | 8 | 2 | 5,000 |
| Pro | 4 | 40 | 15 | 50,000 |
| Scale | 12 | 200 | 50 | 500,000 |
| Enterprise | Custom | Custom | Custom | Custom |

`client.webhooks.limits()` returns your own plan's caps with what is in use
against each.

### Design and Size a Rule

The event catalog declares each event type's scope, venues, filters,
parameters, and the metrics a condition can be written against. The estimate
replays a config over up to 30 days and returns the daily rate, a ladder of
rates at other thresholds, and a sample of matches. The dry-run returns the
individual occurrences a config would have delivered over up to 24 hours
(`account.fill`, `account.transfer`, and `market.liquidation`). Estimates and
dry-runs share a budget of six a minute per account.

```rust
use oxarchive::{DryRunParams, EstimateParams};
use oxarchive::types::{WebhookSubscriptionCondition, WebhookSubscriptionConfig};

let catalog = client.webhooks.event_types().await?;
for event_type in catalog.iter().filter(|t| t.live) {
    println!("{} ({}): {}", event_type.event_type, event_type.scope, event_type.description);
}

let config = WebhookSubscriptionConfig::default()
    .venue("hyperliquid")
    .symbols(["BTC", "ETH"])
    .condition(WebhookSubscriptionCondition::new(
        "notional_usd",
        "greater_than_or_equal",
        250_000,
    ));

// How often would this have fired over the last week?
let estimate = client.webhooks.estimate(
    EstimateParams::new("market.liquidation").config(config.clone()).lookback_days(7),
).await?;
println!("median {} a day, busiest day {}", estimate.per_day_p50, estimate.per_day_max);
for rung in &estimate.ladder {
    println!("at {}: {:.1} a day", rung.value, rung.per_day);
}

// Which occurrences would it have delivered in the last six hours?
let dry_run = client.webhooks.dry_run(
    DryRunParams::new("market.liquidation").config(config.clone()).lookback_s(21_600).limit(5),
).await?;
println!("{} matched", dry_run.matched);
```

### Endpoints and Subscriptions

```rust
use oxarchive::{CreateEndpointParams, CreateSubscriptionParams, UpdateSubscriptionParams};

// The signing secret is returned here and on rotation, and nowhere else.
let endpoint = client.webhooks.create_endpoint(
    CreateEndpointParams::new("https://example.com/hooks/0xarchive").description("liquidation alerts"),
).await?;
let secret = endpoint.secret.clone(); // store it now

// The response carries the stored, normalized config.
let subscription = client.webhooks.create_subscription(
    CreateSubscriptionParams::new(&endpoint.id, "market.liquidation").filters(config),
).await?;

// Queue a signed webhook.test through the delivery path, then read the log.
let queued = client.webhooks.test_endpoint(&endpoint.id).await?;
let log = client.webhooks.list_deliveries(&endpoint.id, Some(10)).await?;
for delivery in &log {
    println!("{} {} after {} attempts ({:?})", delivery.event_type, delivery.state, delivery.attempts, delivery.last_status_code);
}

// Switch a rule off without deleting it, or replace its config.
client.webhooks.update_subscription(
    &subscription.id,
    UpdateSubscriptionParams::default().enabled(false),
).await?;

// Watched wallets: address scoped event types (`account.*`) report only on these,
// and a subscription's `addresses` must already be on the list.
let added = client.webhooks.add_address("0x0000000000000000000000000000000000000001", Some("treasury")).await?;
let watched = client.webhooks.list_addresses().await?;
println!("{} watched, plan allows {:?}", watched.addresses.len(), watched.limit);
```

| Method | Route |
|--------|-------|
| `event_types()` | `GET /v1/webhooks/event-types` |
| `limits()` | `GET /v1/webhooks/limits` |
| `list_endpoints()` | `GET /v1/webhooks/endpoints` |
| `create_endpoint(params)` | `POST /v1/webhooks/endpoints` |
| `delete_endpoint(id)` | `DELETE /v1/webhooks/endpoints/{id}` |
| `enable_endpoint(id)` | `POST /v1/webhooks/endpoints/{id}/enable` |
| `rotate_secret(id)` | `POST /v1/webhooks/endpoints/{id}/rotate` |
| `test_endpoint(id)` | `POST /v1/webhooks/endpoints/{id}/test` |
| `list_deliveries(id, limit)` | `GET /v1/webhooks/endpoints/{id}/deliveries` |
| `redeliver(delivery_id)` | `POST /v1/webhooks/deliveries/{id}/redeliver` |
| `list_subscriptions()` | `GET /v1/webhooks/subscriptions` |
| `create_subscription(params)` | `POST /v1/webhooks/subscriptions` |
| `update_subscription(id, params)` | `PATCH /v1/webhooks/subscriptions/{id}` |
| `delete_subscription(id)` | `DELETE /v1/webhooks/subscriptions/{id}` |
| `resume_subscription(id)` | `POST /v1/webhooks/subscriptions/{id}/resume` |
| `resume_all_subscriptions()` | `POST /v1/webhooks/subscriptions/resume` |
| `dry_run(params)` | `POST /v1/webhooks/subscriptions/dry-run` |
| `estimate(params)` | `POST /v1/webhooks/subscriptions/estimate` |
| `list_addresses()` | `GET /v1/webhooks/addresses` |
| `add_address(address, label)` | `POST /v1/webhooks/addresses` |
| `delete_address(id)` | `DELETE /v1/webhooks/addresses/{id}` |

A refusal, such as a plan without webhook delivery or a cap already reached,
is an `Error::Api` whose message gives the reason. `test_endpoint()`,
`redeliver()`, and the resume calls answer HTTP 409 when today's delivery
budget is already spent.

### Pauses and Resuming

When an account reaches its deliveries per day, the rule that crossed the
limit pauses and says so, rather than dropping events without a signal:
`status` is `auto_paused`, `pause_message` explains it in plain words, and
`pause_reason` is `deliveries_per_day_cap` or `plan_no_webhooks`. A paused rule
delivers and buffers nothing. A pause at the daily limit lasts until the rule
is resumed; the resume response describes the missed window, which can be
re-read from the REST routes.

```rust
let limits = client.webhooks.limits().await?;
if limits.paused_subscriptions.count > 0 {
    let resumed = client.webhooks.resume_all_subscriptions().await?;
    if let Some(gap) = resumed.gap {
        println!(
            "resumed {}; re-read {:?} to {:?}",
            resumed.resumed_count, gap.replay_window.start, gap.replay_window.end,
        );
    }
}
```

### Verifying Deliveries

Every delivery carries `0xa-signature: t=<unix seconds>,v1=<hex>`, where the
digest is HMAC-SHA256 over `<t>.<raw body>` keyed with the endpoint's whole
secret string, plus `0xa-event-id` and `0xa-event-type`. `WebhookVerifier`
checks it:

- **Raw bytes.** Pass the request body exactly as it arrived, before any JSON
  parsing. A re-serialized body has different bytes and fails.
- **Replay window.** `t` must be within 5 minutes of your clock by default;
  change it with `tolerance_secs()`.
- **Rotation.** For 24 hours after `rotate_secret()`, each delivery carries a
  `v1` for the new secret and one for the previous secret. The verifier
  accepts a delivery when any `v1` matches any secret it holds.
- **Constant time.** Signatures are compared in constant time.

```rust
use oxarchive::webhook_signature::{WebhookVerifier, EVENT_ID_HEADER, SIGNATURE_HEADER};

// Hold both secrets while rolling over after a rotation.
let verifier = WebhookVerifier::with_secrets([new_secret, previous_secret]);

// In your HTTP handler, with the raw body and the `0xa-signature` header value:
match verifier.verify(raw_body, signature_header) {
    Ok(_) => {
        let event: serde_json::Value = serde_json::from_slice(raw_body)?;
        // Deduplicate on the `0xa-event-id` header (the payload `id`), then
        // answer 2xx and do the work off the request.
    }
    Err(err) => {
        // Answer 4xx and log `err`.
    }
}
```

Answer with any 2xx within 10 seconds. Delivery is at least once: a non-2xx
response, a timeout, or a connection error is retried (5 seconds, 30 seconds,
2 minutes, 10 minutes, 1 hour, then hourly) for up to 24 hours, and retries and
`redeliver()` keep the event id. An endpoint with 10 or more consecutive
failures sustained for 6 hours or more is disabled automatically; bring it
back with `enable_endpoint()`.

## Web3 Authentication

Wallet-based authentication using SIWE (Sign-In with Ethereum) and x402 USDC payments.

```rust
// Step 1: Get a SIWE challenge
let challenge = client.web3.challenge("0xYourWalletAddress").await?;

// Step 2: Sign the challenge and register
let result = client.web3.signup(
    &challenge.message,
    "0xYourSignature",
).await?;
println!("API Key: {}", result.api_key);

// Manage API keys (requires fresh SIWE signature)
let keys = client.web3.list_keys(&challenge.message, "0xSignature").await?;
client.web3.revoke_key(&challenge.message, "0xSignature", "key-id").await?;

// Subscribe with x402 USDC payment
let sub = client.web3.subscribe("build", "base64_payment_payload").await?;
```

## WebSocket Client

Requires the `websocket` feature. Supports two modes on a single connection:
- **Live subscriptions**: supported Hyperliquid and Lighter live market channels, on both Lighter deployments
- **Replay**: bounded historical data with timing preserved

For large historical downloads, use the S3 Parquet bulk export in the [Data Catalog](https://www.0xarchive.io/data). Bulk streaming over WebSocket has been discontinued, and the deprecated `stream()` and `stream_stop()` methods now receive an error from the server.

> Lighter live subscriptions are available for `lighter_orderbook`, `lighter_trades`, `lighter_open_interest`, and `lighter_funding` on mainnet, and for `rh_lighter_orderbook`, `rh_lighter_trades`, `rh_lighter_open_interest`, and `rh_lighter_funding` on Robinhood Chain. `lighter_candles`, `lighter_l3_orderbook`, and `rh_lighter_candles` remain replay-only. Every Lighter channel on both deployments supports historical replay.

> The `mempool` channel (pending Hyperliquid transactions) is served only at `wss://stream.0xarchive.io/ws` and is included with the Pro, Scale and Enterprise plans. See [Pending Transactions (Mempool)](#pending-transactions-mempool).

> From November 23, 2026, after an account's first 30 days, Free data runs through yesterday (UTC). On such an account a live subscribe, and a replay whose `end` is at or after today's 00:00 UTC, is answered with `ErrorCode::Forbidden`. Replays of past days stay on Free. See [Free Plan](#free-plan).

The client connects with `version=2026-10-01`. Under that version, error messages carry an `error_code` (see [Error Handling](#error-handling)), and Lighter replay rows have the same shapes as the live payloads. `client.capabilities()` lists which channels stream live and which replay.

### Real-time Streaming

```rust
use oxarchive::ws::{OxArchiveWs, ServerMsg, WsOptions};

let mut ws = OxArchiveWs::new(WsOptions::new("your-api-key"));
ws.connect().await?;

ws.subscribe("orderbook", Some("BTC")).await?;
ws.subscribe("trades", Some("ETH")).await?;

let mut rx = ws.rx.take().expect("receiver");
while let Some(msg) = rx.recv().await {
    match msg {
        ServerMsg::Data { channel, coin, data, .. } => {
            println!("{channel} {} update: {}", coin.unwrap_or_default(), data);
        }
        ServerMsg::Error { message, error_code } => eprintln!("Error ({error_code:?}): {message}"),
        _ => {}
    }
}
```

### Lighter Live Streaming

Live Lighter data uses the same envelope as Hyperliquid live data and is served on
`wss://api.0xarchive.io/ws`, the default `ws_url` (not `wss://stream.0xarchive.io/ws`).
Symbols are the same as `client.lighter.instruments.list()`; they are case-insensitive
on subscribe and echoed uppercase.

The Robinhood Chain deployment has the same four live channels with the `rh_lighter_`
prefix (`rh_lighter_orderbook`, `rh_lighter_trades`, `rh_lighter_open_interest`,
`rh_lighter_funding`), using the symbols of `client.rh_lighter.instruments.list()`.
Their payloads have exactly the mainnet shapes below and decode with the same
`msg.lighter_live_data()`; `rh_lighter_orderbook` also accepts `interval_ms` from 100
to 5000 (default 1000). They are also served only on `wss://api.0xarchive.io/ws`. Live Lighter channels are available on every tier (from
November 23, 2026, after an account's first 30 days, live streams need Build; see
[Free Plan](#free-plan)) and are metered per message like Hyperliquid live data; the tier subscription and connection
limits below apply, and each connection accepts at most 10 subscribe operations per second.

```rust
use oxarchive::ws::{OxArchiveWs, ServerMsg, WsOptions};
use oxarchive::LighterLiveData;

let mut ws = OxArchiveWs::new(WsOptions::new("your-api-key"));
ws.connect().await?;
let mut rx = ws.rx.take().expect("receiver");

// One full book per second by default...
ws.subscribe("lighter_orderbook", Some("BTC")).await?;
// ...or set interval_ms (100 to 5000) on lighter_orderbook only.
ws.subscribe_with_interval("lighter_orderbook", "ETH", 250).await?;
ws.subscribe("lighter_trades", Some("BTC")).await?;
ws.subscribe("lighter_funding", Some("BTC")).await?;
// Robinhood Chain: same payloads, rh_lighter_ channels.
ws.subscribe("rh_lighter_trades", Some("AAPL-USDG")).await?;
ws.subscribe_with_interval("rh_lighter_orderbook", "BTC", 500).await?;

while let Some(msg) = rx.recv().await {
    match msg.lighter_live_data() {
        Some(Ok(LighterLiveData::OrderBook(book))) => {
            let best_bid = book.bids().first().map(|l| l.px.as_str());
            let best_ask = book.asks().first().map(|l| l.px.as_str());
            println!("{} {best_bid:?} / {best_ask:?} at {}", book.coin, book.time);
        }
        Some(Ok(LighterLiveData::Trades(fills))) => {
            // Two fills per trade (one per side) share a tid.
            for fill in fills.iter().filter(|f| f.crossed) {
                println!("{} trade {}: {} @ {}", fill.coin, fill.tid, fill.sz, fill.px);
            }
        }
        Some(Ok(LighterLiveData::OpenInterest(stats) | LighterLiveData::Funding(stats))) => {
            println!("{} funding {:?} OI {:?}", stats.coin, stats.ctx.funding, stats.ctx.open_interest);
        }
        Some(Err(e)) => eprintln!("Unexpected Lighter payload: {e}"),
        None => {
            if let ServerMsg::Error { message, error_code } = msg {
                // Lag notices carry `slow_consumer` and do not always end the
                // subscription (see below).
                eprintln!("{error_code:?}: {message}");
            }
        }
    }
}
```

| Channel | `data` payload | Rate |
|---------|----------------|------|
| `lighter_orderbook` | `LighterLiveOrderBook`: `coin`, `time` (ms), `levels` = `[bids, asks]`, best first, up to 20 levels per side. Each level has `px` and `sz` as decimal strings exactly as Lighter publishes them, and `n`, which is always `1` (Lighter does not publish per-level order counts). Every message is a full book, not a diff. | The newest book at most once per interval (default 1000 ms, `interval_ms` 100 to 5000). The current book is sent right after subscribing when one is available. |
| `lighter_trades` | `Vec<LighterLiveTrade>`: two fills per trade, one per side, with the same `tid`. `side` is `"A"` (ask side) or `"B"` (bid side), `crossed: true` is the taker fill, `users` holds the Lighter account index as a string, `oid` is that side's order id, `start_position` is that account's signed position before the trade, and `hash` is the Lighter transaction hash. `fee`, `fee_token`, `closed_pnl`, and `dir` are always `None`. | As trades happen, typically batched within about 100 ms. |
| `lighter_open_interest`, `lighter_funding` | `LighterLiveMarketStats`: both channels carry the same message, `coin` plus `ctx` with `openInterest`, `funding`, `premium`, `markPx`, `oraclePx` (Lighter's index price), `midPx`, `dayNtlVlm` (24h quote volume), `dayBaseVlm` (24h base volume), `prevDayPx`, and `impactPxs` (always `null`). `funding` and `premium` are decimal fractions, the same unit as REST `funding_rate`. | As Lighter publishes them, about once per second per market. The latest values are sent right after subscribing when available. |

Count trades by distinct `tid`, not by array length, and compute volume by summing
`sz` over one fill per `tid`. Live trades are preliminary. The finalized record,
including fields the live stream does not carry such as fees, is served by
`client.lighter.trades.list(...)` (`GET /v1/lighter/trades/{symbol}`), which returns
reconciled trades only; `client.lighter.trades.recent(...)` serves the preliminary tier.

If your connection falls behind `lighter_trades`, `lighter_open_interest`, or
`lighter_funding`, the server sends an `error` notice with `error_code`
`slow_consumer`, such as
`Dropped ~N live lighter_trades messages for BTC: ...`, and the subscription continues.
If the lag persists, a notice such as `Stopped the lighter_trades stream for BTC: ...`
ends that subscription; subscribe again to resume. `lighter_orderbook` never sends an
older book in place of a newer one.

### Pending Transactions (Mempool)

The `mempool` channel streams signed Hyperliquid transactions (orders, cancels,
modifies, TWAPs, leverage changes, transfers and every other action type) as our
Hyperliquid node receives them from its peers, before they are included in a block.
It covers every Hyperliquid product: perps, HIP-3, HIP-4 and spot.

- **Live only.** Pending transactions are never stored. There is no replay, history,
  REST route or export.
- **One endpoint.** It is served only at `wss://stream.0xarchive.io/ws`
  (`oxarchive::ws::STREAM_WS_URL`), with the same API key and protocol. At
  `wss://api.0xarchive.io/ws`, the default `ws_url`, a subscribe is answered with
  `ErrorCode::EndpointUnsupported`. Use a separate connection for the channels served
  at the default endpoint.
- **Plans.** It is included with the Pro, Scale and Enterprise plans; on other plans a
  subscribe is answered with `ErrorCode::Forbidden`. Every other channel stays on every
  plan, Free included; from November 23, 2026, after an account's first 30 days, Free
  keeps replays of past days and live streams need Build (see [Free Plan](#free-plan)).
  Each data message is metered like any other WebSocket message.

```rust
use oxarchive::ws::{OxArchiveWs, ServerMsg, WsOptions, MEMPOOL_CHANNEL, STREAM_WS_URL};

let mut ws = OxArchiveWs::new(WsOptions::new("your-api-key").ws_url(STREAM_WS_URL));
ws.connect().await?;
let mut rx = ws.rx.take().expect("receiver");

ws.subscribe(MEMPOOL_CHANNEL, Some("BTC")).await?;      // actions that reference BTC
ws.subscribe(MEMPOOL_CHANNEL, Some("xyz:TSLA")).await?; // HIP-3; spot "HYPE-USDC", HIP-4 "#49720"
// ws.subscribe(MEMPOOL_CHANNEL, None).await?;          // pending transactions our node receives (unfiltered)

while let Some(msg) = rx.recv().await {
    match msg {
        ServerMsg::Mempool { symbol, items, .. } => {
            for item in items {
                // item.action.get() is the action's exact bytes, for signature recovery.
                let action = item.action_value()?; // parsed, for inspection only
                println!("{symbol:?} {:?} {} {:?}", item.received_at, action["type"], item.symbols);
            }
        }
        ServerMsg::Error { message, error_code } => eprintln!("{error_code:?}: {message}"),
        _ => {}
    }
}
```

The symbol is optional on this channel only. Without it you receive every pending
transaction our Hyperliquid node receives; with it, every action whose asset ids include that market, whole (an
order batch that touches `BTC` and `ETH` reaches both subscriptions). Symbols are
spelled as everywhere else: perps `BTC`, HIP-3 `xyz:TSLA`, spot `HYPE-USDC`
(`HYPE/USDC` is also accepted) and HIP-4 `#49720`. An unknown symbol is answered with
`ErrorCode::InvalidSymbol`. The `subscribed` acknowledgement carries the canonical
symbol, or `None` for the unfiltered stream.

The server sends one message per batch of transactions as it arrives. The client
delivers it as `ServerMsg::Mempool`, with `coin` and `symbol` set to the
subscription's symbol (`None` when unfiltered) and one `MempoolItem` per signed
action in `items`:

| Field | Description |
|-------|-------------|
| `received_at` | When our node received the transaction: an RFC 3339 UTC string with nanosecond precision. Not a block time. |
| `received_at_ms` | The same time in Unix milliseconds. |
| `symbols` | Markets the action's asset ids reference, in first-seen order without repeats. Empty for actions with no market, such as transfers, `noop`, `scheduleCancel` and validator actions. |
| `action` | The action exactly as signed, in Hyperliquid's exchange-action format: asset ids (`a` or `asset`) rather than symbols, prices and sizes as strings. It is a `Box<RawValue>` that keeps the exact bytes the server sent, key order included, for signature recovery (`item.action.get()`). `item.action_value()` parses it into a `serde_json::Value` for inspection, which may not keep the original key order. |
| `nonce` | The action's nonce. |
| `vault_address` | The vault or subaccount the action acts for, or `None`. |
| `expires_after_ms` | The action's `expiresAfter` in Unix milliseconds, or `None`. |
| `signature` | `MempoolSignature` with `r`, `s` and `v`. The signer's address is not included. |

The action's `type` names it, for example `order`, `cancel`, `cancelByCloid`,
`modify`, `batchModify`, `scheduleCancel`, `twapOrder`, `twapCancel`,
`updateLeverage`, `updateIsolatedMargin`, `noop`, `evmRawTx`, or a transfer such as
`usdSend`, `spotSend`, `usdClassTransfer` or `sendAsset`. Hyperliquid adds action
types, so handle types you do not recognise.

A pending transaction is not an executed one: it can still be rejected, expire or
never land in a block. The same signed action can occasionally arrive twice;
deduplicate on `signature` if that matters to you.

**Volume and limits.** The unfiltered stream is several megabytes per second before
compression, and this client does not negotiate permessage-deflate compression, so
subscribe with a symbol where you can. Unfiltered subscriptions are limited
server-wide, and when they are at capacity a subscribe without a symbol is answered
with `ErrorCode::RateLimited`; symbol subscriptions are not capped this way. A
connection that reads too slowly is disconnected, as on any channel, and the usual
per-connection limits apply (subscriptions per plan, 10 subscribe operations per
second). If the feed is temporarily unavailable, a subscribe is answered with
`ErrorCode::UpstreamUnavailable`.

### Historical Replay

Replay a bounded historical window with original timing preserved. Every replay
ends with a `replay_completed` server message.

Lighter order book, trades, open interest, and funding replay rows have the
live shapes and decode with `msg.lighter_live_data()`, like live data. A
replayed trades row is a single fill leg.

Every L4 channel (`l4_diffs`, `l4_orders` and their `hip3_`, `spot_` and
`hip4_` counterparts) and both full-depth order book channels
(`orderbook_full`, `hip3_orderbook_full`) replay in bulk: the book at the
nearest L4 checkpoint at or before `start` arrives as an `l4_snapshot` frame
(`ServerMsg::L4Snapshot`), then the events follow as ordered `l4_batch` frames
(`ServerMsg::L4Batch`) as fast as the server sends them. `speed` is ignored
(pass `None`), `replay.seek` is refused, and these channels replay one at a time:
`replay_multi()` rejects them before sending. L4 replay starts at
2026-03-11 01:03 UTC for Hyperliquid and HIP-3, at 2026-05-02 07:47 UTC for
HIP-4, and at 2026-05-05 22:57 UTC or later for Spot (PURR-USDC from
2026-03-11 01:03 UTC).

A replay request on a channel without replay (`ticker`, `all_tickers`, and the
Spot `spot_orderbook` and `spot_trades` channels) is answered with an error
whose `error_code` is `unsupported_for_venue`.

```rust
use oxarchive::ws::{OxArchiveWs, ServerMsg, WsOptions};
use oxarchive::LighterLiveData;

let mut ws = OxArchiveWs::new(WsOptions::new("your-api-key"));
ws.connect().await?;
let mut rx = ws.rx.take().expect("receiver");

// The hour that ended ten minutes ago, in Unix milliseconds
let end = chrono::Utc::now().timestamp_millis() - 10 * 60 * 1000;
let start = end - 60 * 60 * 1000;

// All six Lighter channels support replay. Book, trades, open interest and
// funding rows have the live shapes shown above.
ws.replay(
    "lighter_orderbook",
    "BTC",
    start,
    Some(end),
    Some(10.0), // 10x; the fastest speed depends on the plan (see Tier Limits)
).await?;

while let Some(msg) = rx.recv().await {
    match msg {
        ServerMsg::ReplayCompleted { channel, snapshots_sent, .. } => {
            println!("Replay complete: {channel}, {snapshots_sent:?} records");
            break;
        }
        ServerMsg::HistoricalData { ref channel, .. } => {
            if let Some(Ok(LighterLiveData::OrderBook(book))) = msg.lighter_live_data() {
                println!("{channel}: {} bids, {} asks", book.bids().len(), book.asks().len());
            }
        }
        _ => {}
    }
}

// Control playback for the active bounded replay
ws.replay_pause().await?;
ws.replay_resume().await?;
ws.replay_seek(start + 30 * 60 * 1000).await?;
ws.replay_stop().await?;
```

### Available Channels

| Channel | Description | Live Subscription | Historical Replay |
|---------|-------------|-------------------|-------------------|
| `orderbook` | L2 order book (~1.2s resolution) | Yes | Yes |
| `trades` | Trade/fill updates | Yes | Yes |
| `candles` | OHLCV candle data | No | Yes |
| `liquidations` | Liquidation events. Each item is a fill row with `is_liquidation: true`. | Yes | Yes |
| `open_interest` | Open interest snapshots | Yes | Yes |
| `funding` | Funding rate snapshots | Yes | Yes |
| `ticker` | Price and 24h volume | Yes | No |
| `all_tickers` | All market tickers | Yes | No |
| `mempool` | Pending transactions on every Hyperliquid product, before they are in a block. Symbol optional. Pro, Scale and Enterprise plans; served only at `wss://stream.0xarchive.io/ws`. | Yes | No |
| `orderbook_full` | Hyperliquid core full-depth L2 order book, aggregated from order-level data (every price level, no user attribution): an `l4_snapshot` frame (`ServerMsg::L4Snapshot`) with the whole book, then `l4_batch` frames (`ServerMsg::L4Batch`) of price-level changes (`side`, `px`, `sz`, `n`, `bn`; `sz` and `n` are `0` when a level is removed). | Yes | Yes, bulk and single-channel, from 2026-03-11 01:03 UTC |
| `lighter_orderbook` | Lighter L2 order book | Yes | Yes |
| `lighter_trades` | Lighter trades | Yes | Yes |
| `lighter_candles` | Lighter candles | No | Yes |
| `lighter_open_interest` | Lighter open interest | Yes | Yes |
| `lighter_funding` | Lighter funding rates | Yes | Yes |
| `lighter_l3_orderbook` | Lighter L3 order-level orderbook | No | Yes |
| `rh_lighter_orderbook` | Lighter on Robinhood Chain L2 order book | Yes | Yes, from 2026-08-22 18:43 UTC |
| `rh_lighter_trades` | Lighter on Robinhood Chain trades | Yes | Yes, from 2026-06-26 20:10:26 UTC |
| `rh_lighter_candles` | Lighter on Robinhood Chain candles | No | Yes, from 2026-06-26 20:10 UTC |
| `rh_lighter_open_interest` | Lighter on Robinhood Chain open interest | Yes | Yes, from 2026-08-22 18:43 UTC |
| `rh_lighter_funding` | Lighter on Robinhood Chain funding rates | Yes | Yes, from 2026-08-22 18:43 UTC |
| `hip3_orderbook` | HIP-3 L2 order book | Yes | Yes |
| `hip3_trades` | HIP-3 trades | Yes | Yes |
| `hip3_candles` | HIP-3 candles | No | Yes |
| `hip3_open_interest` | HIP-3 open interest | Yes | Yes |
| `hip3_funding` | HIP-3 funding rates | Yes | Yes |
| `hip3_liquidations` | HIP-3 liquidation events. Same wire shape as `liquidations`. | Yes | Yes |
| `hip3_orderbook_full` | HIP-3 full-depth L2 order book. Same frames as `orderbook_full`. | Yes | Yes, bulk and single-channel |
| `hip4_orderbook` | HIP-4 outcome-market L2 order book | No | Yes |
| `hip4_trades` | HIP-4 trade/fill updates | Yes | Yes |
| `hip4_open_interest` | HIP-4 open interest snapshots | No | Yes |
| `l4_diffs` | Hyperliquid core L4 orderbook diffs with user attribution | Yes | Yes, `l4_snapshot` then ordered `l4_batch`; bulk and single-channel |
| `l4_orders` | Hyperliquid core L4 order lifecycle events | Yes | Yes, `l4_snapshot` then ordered `l4_batch`; bulk and single-channel |
| `hip3_l4_diffs` | HIP-3 L4 orderbook diffs with user attribution | Yes | Yes, as `l4_diffs` |
| `hip3_l4_orders` | HIP-3 order lifecycle events | Yes | Yes, as `l4_orders` |
| `hip4_l4_diffs` | HIP-4 L4 orderbook diffs with user attribution | Yes | Yes, as `l4_diffs`, from 2026-05-02 07:47 UTC |
| `hip4_l4_orders` | HIP-4 order lifecycle events | Yes | Yes, as `l4_orders`, from 2026-05-02 07:47 UTC |
| `spot_orderbook` | Hyperliquid Spot L2 order book | Yes | No |
| `spot_trades` | Hyperliquid Spot trades | Yes | No |
| `spot_l4_diffs` | Hyperliquid Spot L4 orderbook diffs with user attribution | Yes | Yes, as `l4_diffs` |
| `spot_l4_orders` | Hyperliquid Spot order lifecycle events | Yes | Yes, as `l4_orders` |

Current Lighter order books, trades, open interest, and funding are available as live subscriptions and through the Lighter REST resources; current Lighter candles and L3 order books are available through REST. Historical Lighter data is available through REST, WebSocket replay, or exports. The same holds for the Robinhood Chain deployment (`rh_lighter_*` channels, `client.rh_lighter`), which has no L3. A multi-channel replay cannot mix `lighter_*` and `rh_lighter_*` channels.

HIP-4 has no funding or liquidation channels and no candle channel. `hip4_orderbook` and `hip4_open_interest` replay stored history from 2026-05-02 16:51 UTC but have no live subscription; read the current HIP-4 order book and outcome-side OI over REST. HIP-4 candles are served over REST from 2026-05-02 08:00 UTC.

Hyperliquid Spot has no funding, open-interest, or liquidation resources. Spot candles (from 2025-03-22 10:50 UTC) and Spot TWAP statuses (from 2026-05-05 13:05 UTC) are served over REST only, with no WebSocket channel. Spot symbols use the dashed canonical form (`HYPE-USDC`, `PURR-USDC`).

### Settlement Frame

When a HIP-4 outcome settles, the server emits an `outcome_settled` frame
exactly once per `(outcome_id, side)` and proactively unsubscribes the
client from every `hip4_*` subscription on that coin. Other subscriptions
remain active.

```rust
use oxarchive::ws::ServerMsg;

while let Some(msg) = rx.recv().await {
    if let ServerMsg::OutcomeSettled { coin, settlement_value, .. } = msg {
        println!("{coin} settled to {:?}", settlement_value);
    }
}
```

### Tier Limits

All self-serve tiers reach the published route families; Free covers the most recent rolling 30 days of history (30-day span per request or replay), and Build and above keep the retained archive. From November 23, 2026, after an account's first 30 days, Free data runs through yesterday (UTC); today's data and live streams need Build (see [Free Plan](#free-plan)). Schema availability remains family-specific; plans gate capacity and Free's history window, not route families, schemas, or served depth. The exceptions are the live `mempool` channel, included with the Pro, Scale and Enterprise plans, and the [Build-and-above datasets](#trade-intent-usdc-flows-moving-average-breadth-and-positioning).

| Tier | Max Subscriptions | Max Connections | Max Replay Speed |
|------|------------------|-----------------|------------------|
| Free | 10 | 2 | 10x |
| Build | 500 | 3 | 50x |
| Pro | 3,000 | 5 | 100x |
| Scale | 20,000 | 16 | 300x |
| Enterprise | Custom | Custom | 1000x |

On every tier, each WebSocket connection accepts at most 10 subscribe operations per second;
faster bursts are rejected with a "Subscription rate limit exceeded" error.

## Timestamp Formats

All time parameters accept the `Timestamp` enum, sent as Unix milliseconds. A
time without a time zone is UTC: `"2026-10-01"` is midnight UTC,
`"2026-10-01T12:00:00"` is noon UTC, and `chrono::NaiveDateTime` and
`chrono::NaiveDate` convert as UTC. A string with an offset (`Z`, `+02:00`)
keeps it.

Response times are RFC 3339 UTC strings. Where a response also gives the
instant as an integer, that field ends in `_ms` (`timestamp_ms`,
`snapshot_ts_ms`) and holds Unix milliseconds.

```rust
use oxarchive::types::Timestamp;

// Unix milliseconds (i64): 2026-10-01 00:00 UTC
let ts: Timestamp = 1790812800000_i64.into();

// ISO 8601 string: with an offset, or without one (UTC)
let ts: Timestamp = "2026-10-01T00:00:00Z".into();
let ts: Timestamp = "2026-10-01T12:00:00".into();
let ts: Timestamp = "2026-10-01".into();

// chrono::DateTime<Utc>, or a naive date or date-time (UTC)
let ts: Timestamp = chrono::Utc::now().into();
let ts: Timestamp = chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap().into();
```

## Error Handling

An API error is `Error::Api`, with the HTTP status (`code`), a stable
`error_code`, the `request_id` to quote to support and, when the error is
about one parameter, `param` and the `valid_values` it accepts. Branch on
`error_code`; `message` is for people and its wording can change.
`ErrorCode` names every documented code and keeps any other as
`ErrorCode::Other`:

| `error_code` | Meaning |
|--------------|---------|
| `invalid_parameter`, `invalid_symbol`, `invalid_interval`, `invalid_cursor`, `invalid_time_range` | The request is malformed. |
| `range_before_coverage` | The whole range is before the dataset's coverage begins. |
| `historical_range_exceeded`, `historical_depth_exceeded` | The span or the history window is beyond the plan's limit. |
| `unsupported_for_venue` | The venue does not offer this datatype, channel or mode; the message names where it is offered. |
| `route_not_found`, `not_found` | Unknown path, or unknown resource id. |
| `unauthorized`, `forbidden`, `insufficient_credits` | Credentials, access (a `forbidden` from a dataset your plan does not include, or on Free from today's data, sets `plan_required()`) or credits. |
| `rate_limited`, `upstream_unavailable`, `internal_error` | Retry later. |
| `conflict` | The request conflicts with current state. |
| `slow_consumer`, `endpoint_unsupported` | WebSocket only: the connection fell behind and messages were dropped (subscribe again or restart the replay), or this endpoint does not serve the channel. |

```rust
use oxarchive::{Error, ErrorCode};

match client.hyperliquid.orderbook.get("BTC", None).await {
    Ok(ob) => println!("Mid price: {:?}", ob.mid_price),
    Err(Error::Api { error_code: Some(ErrorCode::RateLimited), .. }) => {
        // back off and retry
    }
    Err(e) if e.plan_required().is_some() => {
        // HTTP 403: the plan does not include this dataset or, on Free after
        // an account's first 30 days, today's data (`datatype` is `None`).
        let plan = e.plan_required().unwrap();
        eprintln!("Included with {:?}: {:?}", plan.required_plans, plan.upgrade_url);
    }
    Err(Error::Api { message, code, error_code, param, valid_values, request_id, .. }) => {
        eprintln!("API error {code} {error_code:?}: {message} (param {param:?}, valid {valid_values:?}, request {request_id:?})");
    }
    Err(Error::Timeout) => eprintln!("Request timed out"),
    Err(Error::Http(e)) => eprintln!("HTTP error: {e}"),
    Err(e) => eprintln!("Other error: {e}"),
}
```

`Error` also has `error_code()`, `status()`, `request_id()`, `param()`,
`valid_values()`, `plan_required()`, `merged_into()` and `details()` accessors.
`merged_into()` is set on the 404 for a sports event that was merged into
another, with the id to use instead. `plan_required()` is set
when the plan does not include the dataset (HTTP 403, `forbidden`): it
returns a `PlanRequired` with the `datatype`, the `required_plans` that
include it, and the `upgrade_url`. From November 23, 2026, it is also set when
a Free account past its first 30 days asks for today's data (see
[Free Plan](#free-plan)): `datatype` is then `None`, `required_plans` are
Build, Pro, Scale and Enterprise, and the message names the last day Free
serves. The request is not charged; end the window before today's 00:00 UTC to
stay on Free. WebSocket `ServerMsg::Error` messages carry the
same `error_code`.

`details()` returns `Some(&ErrorDetails)` when the API sent at least one of these
fields, and `None` otherwise. Each field is `None` when the API did not send it:

- `minimum_plan`: the lowest plan that removes a Free limit.
- `earliest_start_ms`: the earliest start your history window allowed when
  the request was refused (Unix ms); retry with it
  within a few minutes and do not store it.
- `latest_end_ms`: the latest time Free serves (Unix ms).
- `max_range_ms`: the longest time range your plan allows in one request (ms); a
  route can have a lower limit.
- `retry_query`: time parameters to use in place of yours; drop any cursor.
- `hint`: a suggestion sent with some `rate_limited` errors.
- `data_catalog_url`: where to get a bulk export, sent with `hint`.
- `reason`: why the request was refused. `missing_credentials` means it was
  sent without an API key; `signup_url` and `docs_url` then say where to get a
  free one and how to send it.
- `merged_into`: the same id as `merged_into()`.

## Examples

Run the included examples:

```bash
export OXARCHIVE_API_KEY="your-api-key"

# Basic usage
cargo run --example basic

# Cursor-based pagination
cargo run --example pagination

# Hyperliquid Spot
cargo run --example spot

# Liquidation levels, trigger levels, candles, and liquidations by user
cargo run --example levels_smoke

# Hourly BTC candles for the last 7 full UTC days, written to a CSV file
cargo run --example candles_to_csv

# Hourly BTC funding for the last 7 full UTC days: average, range and sign
cargo run --example funding_history

# BTC L4 order book at noon UTC yesterday: the wallets resting the most size near mid
cargo run --example l4_order_book

# Every BTC liquidation fill from yesterday (UTC), split into longs and shorts
cargo run --example liquidations

# WebSocket (requires websocket feature)
cargo run --example websocket --features websocket
```

## Data Catalog

For large-scale data exports (route-specific order books, fill-level trade history, and other retained datasets), use the [Data Catalog](https://www.0xarchive.io/data). It lets you choose markets, datasets, and date ranges, see a live quote, and export zstd-compressed Parquet.

## Links

- [API Docs](https://docs.0xarchive.io)
- [Python SDK](https://pypi.org/project/oxarchive/)
- [TypeScript SDK](https://npmjs.com/package/@0xarchive/sdk)
- [CLI](https://npmjs.com/package/@0xarchive/cli)
- [MCP Server](https://docs.0xarchive.io/mcp-server)
- [0xArchive skills](https://github.com/0xArchiveIO/0xarchive-quant)
- [Examples](https://github.com/0xArchiveIO/examples)

## Requirements

- Rust 1.85+
- tokio runtime

## License

MIT
