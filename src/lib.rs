//! # oxarchive
//!
//! Rust client library for the [0xArchive](https://0xarchive.io) API.
//!
//! Query historical and real-time crypto market data: orderbooks, trades,
//! candles, funding rates, open interest, liquidations, and account
//! positions, and manage signed webhook delivery. Two venues are covered:
//! Hyperliquid (core perps, Hyperliquid Spot, HIP-3 builder perps, and HIP-4
//! outcome markets) and Lighter.
//! Lighter has two deployments, mainnet (`client.lighter`) and Robinhood
//! Chain (`client.rh_lighter`). Sports odds, matched across venues into one
//! event per game, are on `client.sports`, and SEC EDGAR filings and
//! financial facts on `client.sec`.
//!
//! ## Quick start
//!
//! ```no_run
//! use oxarchive::OxArchive;
//!
//! #[tokio::main]
//! async fn main() -> oxarchive::Result<()> {
//!     let client = OxArchive::new("your-api-key")?;
//!
//!     // Get BTC orderbook from Hyperliquid
//!     let ob = client.hyperliquid.orderbook.get("BTC", None).await?;
//!     println!("BTC mid price: {:?}", ob.mid_price);
//!
//!     // List Lighter instruments (mainnet)
//!     let instruments = client.lighter.instruments.list().await?;
//!     println!("Lighter has {} instruments", instruments.len());
//!
//!     // Lighter on Robinhood Chain, quoted in USDG
//!     let rh = client.rh_lighter.instruments.list().await?;
//!     println!("Lighter on Robinhood Chain has {} instruments", rh.len());
//!
//!     // Get current funding rate
//!     let funding = client.hyperliquid.funding.current("ETH").await?;
//!     println!("ETH funding: {}", funding.funding_rate);
//!
//!     Ok(())
//! }
//! ```
//!
//! ## API version
//!
//! Every request sends the `0xArchive-Version: 2026-10-01` header
//! ([`API_VERSION`]), and the WebSocket connects with `version=2026-10-01`.
//! The version selects the response shapes this crate's types describe: the
//! standard `{success, data, meta}` envelope, RFC 3339 times with `*_ms`
//! integer twins, and the stable error codes.
//!
//! ## Pagination
//!
//! Historical endpoints return [`CursorResponse`]: the page's `data`,
//! `next_cursor`, `has_more` and the full `meta` block (including the
//! canonical `meta.symbol` and `meta.venue` on per-symbol routes). Pass
//! `next_cursor` back as the `cursor` parameter, with the other parameters
//! unchanged, while `has_more` is `true`:
//!
//! ```no_run
//! # use oxarchive::{OxArchive, types::CursorResponse};
//! # use oxarchive::resources::trades::GetTradesParams;
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! // The last ten minutes
//! let end = chrono::Utc::now();
//! let start = end - chrono::Duration::minutes(10);
//! let mut all_trades = vec![];
//! let mut cursor = None;
//!
//! loop {
//!     let page = client.hyperliquid.trades.history("BTC", GetTradesParams {
//!         start: start.into(),
//!         end: end.into(),
//!         cursor,
//!         limit: Some(1000),
//!         side: None,
//!     }).await?;
//!
//!     all_trades.extend(page.data);
//!     if !page.has_more {
//!         break;
//!     }
//!     cursor = page.next_cursor;
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Errors
//!
//! An API error is [`Error::Api`], which carries the HTTP status, the stable
//! [`ErrorCode`] (`invalid_symbol`, `rate_limited`, ...), the request id and,
//! for a bad parameter, its name and accepted values:
//!
//! ```no_run
//! # use oxarchive::{Error, ErrorCode, OxArchive};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! match client.hyperliquid.orderbook.get("NOT-A-MARKET", None).await {
//!     Err(Error::Api { error_code: Some(ErrorCode::InvalidSymbol), message, .. }) => {
//!         eprintln!("{message}");
//!     }
//!     Err(e) => eprintln!("{e} ({:?})", e.error_code()),
//!     Ok(book) => println!("{:?}", book.mid_price),
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Build-and-above datasets
//!
//! Five datasets are included with the Build, Pro, Scale and Enterprise
//! plans: trade intent (`trade_intent`), USDC flows (`usdc_flows`,
//! Hyperliquid only), breadth above the n-day moving average (`breadth_ma`)
//! and the positioning cross-section (`positioning`), on
//! `client.hyperliquid` and `client.hyperliquid.hip3`, and the momentum
//! factor on core perps (`client.hyperliquid.factors.momentum`). On Free the API
//! answers 403 `forbidden`, and [`Error::plan_required`] returns the plans
//! that include the dataset. Their `iterate*` methods return a
//! [`CursorPages`] that follows `next_cursor` until the API stops returning
//! one, through short and empty pages.
//!
//! ```no_run
//! # use oxarchive::{BreadthMaLength, OxArchive, PositioningWindow, TradeIntentParams};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! let reading = client.hyperliquid.breadth_ma.current(BreadthMaLength::Fifty).await?;
//! println!("{:?}% of perps above their 50-day average", reading.value_pct);
//!
//! let cross_section = client.hyperliquid.positioning.current(PositioningWindow::FourHours).await?;
//! println!("{} perps as of {:?}", cross_section.data.len(), cross_section.meta.as_of);
//!
//! let buckets = client
//!     .hyperliquid
//!     .trade_intent
//!     .iterate("BTC", TradeIntentParams {
//!         start: Some("2026-11-02T00:00:00Z".into()),
//!         end: Some("2026-11-03T00:00:00Z".into()),
//!         ..Default::default()
//!     })?
//!     .collect_all()
//!     .await?;
//! println!("{} hourly buckets", buckets.len());
//! # Ok(())
//! # }
//! ```
//!
//! The momentum factor takes a required lookback, 7 or 14 days:
//!
//! ```no_run
//! # use oxarchive::{MomentumLookback, MomentumReturnsParams, MomentumUniverse, OxArchive};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! let scores = client.hyperliquid.factors.momentum.current(MomentumLookback::SevenDays).await?;
//! if let Some(top) = scores.data.first() {
//!     println!("strongest: {} (score {}, pct_rank {})", top.symbol, top.score, top.pct_rank);
//! }
//!
//! let page = client
//!     .hyperliquid
//!     .factors
//!     .momentum
//!     .returns(MomentumLookback::FourteenDays, MomentumReturnsParams {
//!         universe: Some(MomentumUniverse::Top50),
//!         start: Some("2026-10-01T00:00:00Z".into()),
//!         end: Some("2026-11-01T00:00:00Z".into()),
//!         ..Default::default()
//!     })
//!     .await?;
//! for bucket in &page.data {
//!     println!("{} ret={} long={} short={}", bucket.timestamp, bucket.ret, bucket.long_ret, bucket.short_ret);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Sports odds
//!
//! `client.sports` reads the main game lines (moneyline, spread and total)
//! matched across venues: `leagues.list()`, `venues.list()` (each venue's
//! first served instant is `available_from`), `coverage.get()`,
//! `events.list()` / `events.iterate()` / `events.get()`, and
//! `odds.current()`, `odds.get()` (at a timestamp), `odds.history()` and
//! `odds.iterate_history()`. Every plan can call them, Free included.
//!
//! ```no_run
//! # use oxarchive::{OxArchive, SportsOddsHistoryParams, SportsOddsParams};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! let page = client.sports.events.list(Default::default()).await?;
//! if let Some(event) = page.data.first() {
//!     let now = client.sports.odds.current(&event.event_id, SportsOddsParams::default()).await?;
//!     println!("as of {:?}: {} venues", now.meta.as_of, now.data.venues.len());
//!     let mut changes = client
//!         .sports
//!         .odds
//!         .iterate_history(&event.event_id, SportsOddsHistoryParams::default())?;
//!     while let Some(page) = changes.next_page().await? {
//!         for row in &page.data {
//!             println!("{} {} {} {:?}", row.venue, row.market_type, row.side, row.prob);
//!         }
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## SEC EDGAR filings and financial facts
//!
//! `client.sec` reads SEC EDGAR filings from 1980, each with its acceptance
//! time to the second (`filings.list()`, `filings.iterate()`,
//! `filings.get()`), the text of each filing's documents
//! (`filings.documents()`, `filings.document()`, `filings.document_text()`),
//! each company's reported XBRL values as known at any past time
//! (`facts.history()`, with `as_of`), and companies by CIK, ticker or name
//! (`companies.list()`). `client.hyperliquid.hip3.filings` lists the
//! filings of companies with a HIP-3 market, each with what the perp did
//! after it. Build, Pro, Scale and Enterprise plans; 1 credit per call.
//! Source: SEC EDGAR.
//!
//! ```no_run
//! # use oxarchive::{Hip3FilingsParams, OxArchive, SecFactsParams};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! let page = client
//!     .hyperliquid
//!     .hip3
//!     .filings
//!     .list(Hip3FilingsParams {
//!         symbol: Some("xyz:NVDA".into()),
//!         items: vec!["2.02".into()],
//!         ..Default::default()
//!     })
//!     .await?;
//! for f in &page.data {
//!     for m in &f.markets {
//!         if let Some(r) = &m.reaction {
//!             println!("{} {} {}: 1h {:?}%", f.filing.accession, f.filing.form, m.symbol, r.after_1h.move_pct);
//!         }
//!     }
//! }
//! let known_then = client
//!     .sec
//!     .facts
//!     .history(SecFactsParams {
//!         ticker: Some("NVDA".into()),
//!         as_of: Some("2016-11-22T21:00:00Z".into()),
//!         ..SecFactsParams::new("us-gaap:NetIncomeLoss")
//!     })
//!     .await?;
//! println!("{} periods", known_then.data.len());
//! # Ok(())
//! # }
//! ```
//!
//! ## Webhooks
//!
//! `client.webhooks` manages webhook delivery: the event catalog, plan
//! limits, endpoints, deliveries, subscriptions, the estimate and dry-run
//! previews, and watched wallets. [`webhook_signature`] verifies the
//! deliveries that arrive.
//!
//! ```no_run
//! # use oxarchive::{CreateEndpointParams, EstimateParams, OxArchive};
//! # use oxarchive::types::{WebhookSubscriptionCondition, WebhookSubscriptionConfig};
//! # async fn example() -> oxarchive::Result<()> {
//! # let client = OxArchive::new("key")?;
//! // How often would this rule have fired over the last week?
//! let config = WebhookSubscriptionConfig::default()
//!     .venue("hyperliquid")
//!     .condition(WebhookSubscriptionCondition::new(
//!         "notional_usd",
//!         "greater_than_or_equal",
//!         250_000,
//!     ));
//! let estimate = client
//!     .webhooks
//!     .estimate(EstimateParams::new("market.liquidation").config(config).lookback_days(7))
//!     .await?;
//! println!("{} in {} days", estimate.total, estimate.days);
//!
//! // Register a destination. The secret is returned once.
//! let endpoint = client
//!     .webhooks
//!     .create_endpoint(CreateEndpointParams::new("https://example.com/hooks/0xarchive"))
//!     .await?;
//! let secret = endpoint.secret;
//! # Ok(())
//! # }
//! ```
//!
//! Webhook delivery starts on the Build plan. The estimate and the dry-run
//! answer on every plan, Free included.
//!
//! ## WebSocket (optional)
//!
//! Enable the `websocket` feature for real-time streaming and historical
//! replay:
//!
//! ```toml
//! oxarchive = { version = "2.0", features = ["websocket"] }
//! ```
//!
//! Live subscriptions cover the supported Hyperliquid channels and four
//! channels on each Lighter deployment: `lighter_orderbook`,
//! `lighter_trades`, `lighter_open_interest` and `lighter_funding` on
//! mainnet, and the same four with the `rh_lighter_` prefix on Robinhood
//! Chain. Their payloads, live and replayed, decode into [`LighterLiveData`].
//! `lighter_candles`, `lighter_l3_orderbook` and `rh_lighter_candles` remain
//! replay-only.
//!
//! Every L4 channel (Hyperliquid core, HIP-3, Spot and HIP-4) and both
//! full-depth order book channels (`orderbook_full`, `hip3_orderbook_full`)
//! replay as bulk, single-channel streams. `client.capabilities()` lists
//! which channels stream live and which replay.
//!
//! The live-only `mempool` channel carries pending Hyperliquid transactions,
//! before they are in a block; its items decode into [`MempoolItem`]. It is
//! served only at `wss://stream.0xarchive.io/ws` (`ws::STREAM_WS_URL`) and
//! included with the Pro, Scale and Enterprise plans.
//!
//! Bulk streaming over WebSocket has been discontinued, so
//! `OxArchiveWs::stream` is deprecated. For large historical downloads, use
//! the S3 Parquet bulk export at <https://www.0xarchive.io/data>.

pub mod client;
pub mod error;
pub mod exchanges;
pub mod http;
pub mod l4_reconstructor;
pub mod orderbook_reconstructor;
pub mod resources;
pub mod types;
mod user_agent;
pub mod webhook_signature;
pub mod ws;

// Re-export the main entry points at the crate root.
pub use client::{ClientBuilder, OxArchive, SymbolsParams, API_VERSION, API_VERSION_HEADER};
pub use error::{Error, ErrorCode, ErrorDetails, PlanRequired, Result, RetryQuery};
pub use exchanges::{Hip4, Hip4ListQuestionsParams, RhLighterClient};
pub use l4_reconstructor::{L4OrderBookReconstructor, L4Order, L4Diff, L2Level};
pub use orderbook_reconstructor::{
    reconstruct_final, reconstruct_orderbook, OrderBookReconstructor,
};
pub use types::{
    CursorResponse, Hip4AggregatedOi, Hip4OpenInterestRecord, Hip4Outcome, Hip4OutcomeAggregate,
    Hip4SideSpec, L4OrderBookSnapshot, L4OrderEntry, L4DiffEntry,
    L2OrderBookSnapshot, L2PriceLevel, L2DiffEntry, OrderHistoryEntry,
    LiquidationLevelBucket, LiquidationLevels, LiquidationLevelsHistoryItem,
    TriggerLevelBucket, TriggerLevels, TriggerLevelsHistoryItem,
    LighterLiveAssetCtx, LighterLiveData, LighterLiveLevel, LighterLiveMarketStats,
    LighterLiveOrderBook, LighterLiveTrade, MempoolItem, MempoolSignature,
    AccountSummary, CumulativeFunding, LighterL1Account, LighterL1Accounts, LighterLiquidation,
    LighterLiquidationVolume, MarketPosition, MarketPositionsSummary, MetaResponse, Position,
    PositionChange, PositionLeverage, PositionsFreshness, ResponseMeta, WalletPositions,
    FundingPayment, WalletFill, WalletFillSide, WalletPerformance, WalletPnlDay, WalletPnlInterval,
    WalletPnlPoint, WalletTransfer, WalletTransferDirection, WalletTransferSummary, WalletTransferTypeTotal,
};
pub use resources::liquidations::{LevelsHistoryParams, LiquidationLevelsParams};
pub use resources::positions::{
    AccountHistoryParams, AccountPerformanceParams, AccountPnlParams, BulkPositionsParams,
    GetPositionsParams, MarketPositionsParams,
    MarketSummaryParams, PositionRangeParams,
};
pub use resources::orders::TriggerLevelsParams;
pub use resources::cvd::CvdParams;
pub use resources::wallets::{
    WalletClassifyParams, WalletFillsParams, WalletPerformanceParams, WalletPnlParams,
    WalletTransfersParams, WalletWindowParams,
};
pub use resources::webhooks::{
    CreateEndpointParams, CreateSubscriptionParams, DryRunParams, EstimateParams,
    UpdateSubscriptionParams, WebhooksResource,
};
pub use resources::trades::RecentTradesParams;
pub use resources::pages::CursorPages;
pub use resources::trade_intent::TradeIntentParams;
pub use resources::usdc_flows::{UsdcFlowVolumeParams, UsdcFlowsParams};
pub use resources::breadth_ma::BreadthMaHistoryParams;
pub use resources::momentum::MomentumReturnsParams;
pub use resources::sec::{
    Hip3FilingsParams, SecCompaniesParams, SecDocumentParams, SecFactsParams, SecFilingsParams,
    SecResource,
};
pub use types::{
    Hip3Filing, Hip3FilingMarket, SecCompany, SecCompanyMarket, SecDocument, SecDocumentFormat,
    SecDocumentMarkup, SecDocumentText, SecFact, SecFiling, SecFilingCompany, SecItem,
    SecReaction, SecReactionPoint, SecTextOmitted,
};
pub use resources::sports::{
    SportsCoverageParams, SportsEventsParams, SportsOddsHistoryParams, SportsOddsParams,
    SportsResource,
};
pub use types::{
    SportsEvent, SportsEventDetail, SportsEventOdds, SportsEventStatus, SportsFeeAdjusted,
    SportsFeeSchedule, SportsGap, SportsLeague, SportsLines, SportsMarket, SportsMarketFilter,
    SportsOdds, SportsOddsChange, SportsOutcome, SportsOutcomes, SportsTeam, SportsVenue,
    SportsVenueCoverage, SportsVenueEvent, SportsVenueOdds, SportsVenueRef,
};
pub use types::{
    BreadthMaCounts, BreadthMaDistance, BreadthMaLength, BreadthMaReading, PositioningReading,
    PositioningWindow, TradeIntentBucket, TradeIntentInterval, UsdcFlowEvent, UsdcFlowKind,
    UsdcFlowVolumeBucket,
};
pub use types::{
    MomentumHolding, MomentumInterval, MomentumLookback, MomentumReturn, MomentumScore,
    MomentumUniverse,
};
pub use types::{Capability, TradeSide};
pub use types::{
    BreadthSnapshot, ClassifiedWallet, CvdBucket, Hip3OracleDiscoveryBounds,
    Hip3OracleExternalPrice, Hip4Question, SymbolEntry, WalletClassification, WalletMetrics,
    WebhookCostFloor, WebhookDelivery, WebhookDeliveryBudget, WebhookDeliveryQueued, WebhookDryRun, WebhookEndpoint,
    WebhookEndpointCreated, WebhookEndpointSecret, WebhookEstimate, WebhookEstimateBasis,
    WebhookEstimateDayCount, WebhookEstimateDistribution, WebhookEstimateRung, WebhookEventType,
    WebhookEventTypeMetric, WebhookEventTypeParam, WebhookLimitUsage, WebhookLimits,
    WebhookPausedSubscriptions, WebhookPreviewOccurrence, WebhookPreviewWindow, WebhookRedelivery,
    WebhookReplayWindow, WebhookResume, WebhookResumeAll, WebhookResumeGap, WebhookSubscription,
    WebhookSubscriptionCondition, WebhookSubscriptionConfig, WebhookVenueFilter,
    WebhookWatchedAddress, WebhookWatchedAddressAdded, WebhookWatchedAddressList,
};
pub use webhook_signature::{
    parse_signature_header, ParsedSignature, SignatureError, WebhookVerifier,
    DEFAULT_TOLERANCE_SECS, EVENT_ID_HEADER, EVENT_TYPE_HEADER, SIGNATURE_HEADER,
};

#[cfg(feature = "websocket")]
pub use ws::{ClientMsg, OxArchiveWs, ServerMsg, WsOptions};
