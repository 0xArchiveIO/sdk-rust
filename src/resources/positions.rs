//! Account positions: current and as-of positions per wallet or account,
//! hourly history, the position change log, wallet funding payments
//! (Hyperliquid core and HIP-3), market-wide listings and summaries.
//!
//! Available on `client.hyperliquid.positions`,
//! `client.hyperliquid.hip3.positions` (keyed by `0x` wallet address),
//! `client.lighter.positions` and `client.rh_lighter.positions` (keyed by
//! integer Lighter account index). Every method returns a [`MetaResponse`]
//! whose `meta` carries the snapshot context (`as_of`, `snapshot_ts`,
//! `source`, `quality`, `stale`) and the build and finality boundaries
//! (`built_through`, `finalized_through`, `clamped_to`).
//!
//! Position routes cost one credit per 1,000 rows returned, with a minimum
//! of one credit per request, the same rate as trades. Account summary
//! routes and the Lighter account lookup cost one credit per request.

use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::resources::wallets::wallet_window;
use crate::types::{
    AccountSummary, FundingPayment, LighterL1Accounts, MarketPosition, MarketPositionsSummary,
    MetaResponse, Position, PositionChange, Timestamp, WalletPerformance, WalletPnlInterval,
    WalletPnlPoint, WalletPositions,
};
use std::ops::Deref;

const HOUR_MS: i64 = 3_600_000;

const DEX_ERROR: &str = "dex applies to HIP-3 routes only";
const INCLUDE_SYSTEM_ERROR: &str = "include_system applies to Lighter routes only";
const HOUR_ERROR: &str = "hour must be an exact UTC hour in epoch milliseconds";

// ---------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------

/// Parameters for [`PositionsResource::get`] and [`LighterPositionsResource::get`].
#[derive(Debug, Default, Clone)]
pub struct GetPositionsParams {
    /// As-of instant: the state after every event before it. An exact UTC
    /// hour with a committed hourly snapshot returns that snapshot; any other
    /// instant is reconstructed from the change log (`meta.source` is
    /// `reconstructed`) and clamped to `meta.built_through`. Omit for the
    /// latest live snapshot.
    pub timestamp: Option<Timestamp>,
    /// Only this market.
    pub symbol: Option<String>,
    /// HIP-3 only: only this dex. With a dex, the response also carries that
    /// dex's account summary.
    pub dex: Option<String>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Rows per page (default 500, maximum 5,000).
    pub limit: Option<i64>,
}

/// Time range for [`history`](PositionsResource::history) and
/// [`changes`](PositionsResource::changes) and
/// [`funding_payments`](PositionsResource::funding_payments): `[start, end)`.
/// Funding payments serve at most 31 days per request.
#[derive(Debug, Clone)]
pub struct PositionRangeParams {
    /// Inclusive start.
    pub start: Timestamp,
    /// Exclusive end.
    pub end: Timestamp,
    /// Only this market.
    pub symbol: Option<String>,
    /// HIP-3 only: only this dex.
    pub dex: Option<String>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Rows per page (default 500, maximum 5,000).
    pub limit: Option<i64>,
}

impl PositionRangeParams {
    /// A range with no filters, cursor or limit.
    pub fn new(start: impl Into<Timestamp>, end: impl Into<Timestamp>) -> Self {
        Self {
            start: start.into(),
            end: end.into(),
            symbol: None,
            dex: None,
            cursor: None,
            limit: None,
        }
    }
}

/// Time range for [`PositionsResource::account_history`] and
/// [`LighterPositionsResource::account_history`]: `[start, end)`.
#[derive(Debug, Clone)]
pub struct AccountHistoryParams {
    /// Inclusive start.
    pub start: Timestamp,
    /// Exclusive end.
    pub end: Timestamp,
    /// HIP-3 only: only this dex.
    pub dex: Option<String>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Rows per page (default 500, maximum 5,000; on Lighter, hours per page,
    /// at most 744).
    pub limit: Option<i64>,
}

impl AccountHistoryParams {
    /// A range with no dex filter, cursor or limit.
    pub fn new(start: impl Into<Timestamp>, end: impl Into<Timestamp>) -> Self {
        Self {
            start: start.into(),
            end: end.into(),
            dex: None,
            cursor: None,
            limit: None,
        }
    }
}

/// Parameters for `market`: every open position in one market, largest
/// position value first.
#[derive(Debug, Default, Clone)]
pub struct MarketPositionsParams {
    /// A committed hourly snapshot (exact UTC hour). Omit for the latest live
    /// snapshot. Echoed as `meta.snapshot_ts`.
    pub hour: Option<Timestamp>,
    /// `long` or `short`.
    pub side: Option<String>,
    /// Minimum position value in USD.
    pub min_value: Option<f64>,
    /// Lighter only: include the insurance, settlement and system accounts,
    /// which are excluded by default.
    pub include_system: Option<bool>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Rows per page (default 100, maximum 2,000).
    pub limit: Option<i64>,
}

/// Parameters for `market_summary`. Omit `start`, `end` and `cursor` for the
/// latest live summary (one row); set a range for an hourly series.
#[derive(Debug, Default, Clone)]
pub struct MarketSummaryParams {
    /// Inclusive start of the hourly series. Defaults to 24 hours before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end of the hourly series. Defaults to now.
    pub end: Option<Timestamp>,
    /// Lighter only: include the insurance, settlement and system accounts.
    pub include_system: Option<bool>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Hours per page (default 100, at most 168).
    pub limit: Option<i64>,
}

/// Parameters for `all`: every open position of the venue at one hour.
#[derive(Debug, Default, Clone)]
pub struct BulkPositionsParams {
    /// A committed hourly snapshot (exact UTC hour). Omit for the latest
    /// committed hour.
    pub hour: Option<Timestamp>,
    /// Lighter only: include the insurance, settlement and system accounts.
    pub include_system: Option<bool>,
    /// Cursor from the previous page's `next_cursor`.
    pub cursor: Option<String>,
    /// Rows per page (default 1,000, maximum 2,000).
    pub limit: Option<i64>,
}

// ---------------------------------------------------------------------------
// Query helpers
// ---------------------------------------------------------------------------

type Query = Vec<(&'static str, String)>;

fn push_opt(qp: &mut Query, key: &'static str, value: Option<String>) {
    if let Some(v) = value {
        qp.push((key, v));
    }
}

fn hour_millis(hour: &Timestamp) -> Result<i64> {
    let ms = hour.to_millis();
    if ms < 0 || ms % HOUR_MS != 0 {
        return Err(Error::InvalidParam(HOUR_ERROR.to_string()));
    }
    Ok(ms)
}

pub(crate) fn check_address(address: &str, name: &str) -> Result<()> {
    let valid = address.len() == 42
        && address
            .strip_prefix("0x")
            .is_some_and(|hex| hex.chars().all(|c| c.is_ascii_hexdigit()));
    if !valid {
        return Err(Error::InvalidParam(format!(
            "{name} must be a 42-character hex string starting with 0x"
        )));
    }
    Ok(())
}

/// Lighter market symbols as the positions routes expect them: uppercase
/// (`btc` is sent as `BTC`). Positions cover perp markets only, and every
/// Lighter perp symbol is uppercase.
fn lighter_symbol(symbol: &str) -> String {
    symbol.to_ascii_uppercase()
}

fn lighter_filter(mut p: GetPositionsParams) -> GetPositionsParams {
    p.symbol = p.symbol.map(|s| lighter_symbol(&s));
    p
}

fn lighter_range(mut p: PositionRangeParams) -> PositionRangeParams {
    p.symbol = p.symbol.map(|s| lighter_symbol(&s));
    p
}

fn get_query(p: &GetPositionsParams) -> Query {
    let mut qp = Query::new();
    push_opt(
        &mut qp,
        "timestamp",
        p.timestamp.as_ref().map(|t| t.to_millis().to_string()),
    );
    push_opt(&mut qp, "symbol", p.symbol.clone());
    push_opt(&mut qp, "dex", p.dex.clone());
    push_opt(&mut qp, "cursor", p.cursor.clone());
    push_opt(&mut qp, "limit", p.limit.map(|l| l.to_string()));
    qp
}

fn range_query(p: &PositionRangeParams) -> Query {
    let mut qp = vec![
        ("start", p.start.to_millis().to_string()),
        ("end", p.end.to_millis().to_string()),
    ];
    push_opt(&mut qp, "symbol", p.symbol.clone());
    push_opt(&mut qp, "dex", p.dex.clone());
    push_opt(&mut qp, "cursor", p.cursor.clone());
    push_opt(&mut qp, "limit", p.limit.map(|l| l.to_string()));
    qp
}

fn market_query(p: &MarketPositionsParams) -> Result<Query> {
    let mut qp = Query::new();
    if let Some(h) = &p.hour {
        qp.push(("hour", hour_millis(h)?.to_string()));
    }
    push_opt(&mut qp, "side", p.side.clone());
    push_opt(&mut qp, "min_value", p.min_value.map(|v| v.to_string()));
    push_opt(
        &mut qp,
        "include_system",
        p.include_system.map(|b| b.to_string()),
    );
    push_opt(&mut qp, "cursor", p.cursor.clone());
    push_opt(&mut qp, "limit", p.limit.map(|l| l.to_string()));
    Ok(qp)
}

fn summary_query(p: &MarketSummaryParams) -> Query {
    let mut qp = Query::new();
    push_opt(
        &mut qp,
        "start",
        p.start.as_ref().map(|t| t.to_millis().to_string()),
    );
    push_opt(
        &mut qp,
        "end",
        p.end.as_ref().map(|t| t.to_millis().to_string()),
    );
    push_opt(
        &mut qp,
        "include_system",
        p.include_system.map(|b| b.to_string()),
    );
    push_opt(&mut qp, "cursor", p.cursor.clone());
    push_opt(&mut qp, "limit", p.limit.map(|l| l.to_string()));
    qp
}

fn bulk_query(p: &BulkPositionsParams) -> Result<Query> {
    let mut qp = Query::new();
    if let Some(h) = &p.hour {
        qp.push(("hour", hour_millis(h)?.to_string()));
    }
    push_opt(
        &mut qp,
        "include_system",
        p.include_system.map(|b| b.to_string()),
    );
    push_opt(&mut qp, "cursor", p.cursor.clone());
    push_opt(&mut qp, "limit", p.limit.map(|l| l.to_string()));
    Ok(qp)
}

async fn fetch<T: serde::de::DeserializeOwned>(
    http: &HttpClient,
    path: &str,
    qp: &Query,
) -> Result<MetaResponse<T>> {
    let (data, meta) = http.get_with_meta(path, qp).await?;
    Ok(MetaResponse::new(data, meta))
}

// ---------------------------------------------------------------------------
// Hyperliquid and HIP-3
// ---------------------------------------------------------------------------

/// Account positions on Hyperliquid core (`client.hyperliquid.positions`) and
/// HIP-3 (`client.hyperliquid.hip3.positions`), keyed by `0x` wallet address.
///
/// Coverage: the core change log (and as-of reads) from 2025-05-25, HIP-3
/// from 2025-10-13, hourly snapshots from 2026-06-07, and a live snapshot
/// every 5 minutes. Wallet funding payments from 2025-09-27 10:00 UTC on
/// core and 2025-10-13 13:00 UTC on HIP-3. `dex` filters apply to HIP-3 only and are rejected on
/// core before a request is sent.
///
/// A cursor for a market listing pins its snapshot. When that snapshot has
/// been replaced or has expired, the server answers HTTP 409; restart
/// pagination without a cursor.
#[derive(Debug, Clone)]
pub struct PositionsResource {
    http: HttpClient,
    prefix: String,
    hip3: bool,
}

impl PositionsResource {
    pub(crate) fn new(http: HttpClient, prefix: &str) -> Self {
        Self {
            http,
            prefix: prefix.to_string(),
            hip3: prefix.ends_with("/hip3"),
        }
    }

    fn check_dex(&self, dex: Option<&String>) -> Result<()> {
        if dex.is_some() && !self.hip3 {
            return Err(Error::InvalidParam(DEX_ERROR.to_string()));
        }
        Ok(())
    }

    fn check_include_system(include_system: Option<bool>) -> Result<()> {
        if include_system == Some(true) {
            return Err(Error::InvalidParam(INCLUDE_SYSTEM_ERROR.to_string()));
        }
        Ok(())
    }

    /// Open positions of a wallet now (the latest live snapshot), or as of
    /// `params.timestamp`.
    ///
    /// On the first page, `data.account` carries the account summary (core,
    /// or HIP-3 with a `dex`). When there are no open positions,
    /// `data.account_seen` says whether the wallet is `flat`, `never_seen`,
    /// or `outside_coverage`.
    pub async fn get(
        &self,
        address: &str,
        params: Option<GetPositionsParams>,
    ) -> Result<MetaResponse<WalletPositions>> {
        let p = params.unwrap_or_default();
        check_address(address, "address")?;
        self.check_dex(p.dex.as_ref())?;
        let path = format!("{}/wallets/{}/positions", self.prefix, address);
        fetch(&self.http, &path, &get_query(&p)).await
    }

    /// Hourly position snapshots of a wallet in `[start, end)`, each row
    /// stamped with its `snapshot_ts`. Hourly history begins 2026-06-07.
    pub async fn history(
        &self,
        address: &str,
        params: PositionRangeParams,
    ) -> Result<MetaResponse<Vec<Position>>> {
        check_address(address, "address")?;
        self.check_dex(params.dex.as_ref())?;
        let path = format!("{}/wallets/{}/positions/history", self.prefix, address);
        fetch(&self.http, &path, &range_query(&params)).await
    }

    /// Position change log of a wallet in `[start, end)`: one row per fill
    /// leg with the position before and after, oldest first. `end` is clamped
    /// to `meta.built_through`.
    pub async fn changes(
        &self,
        address: &str,
        params: PositionRangeParams,
    ) -> Result<MetaResponse<Vec<PositionChange>>> {
        check_address(address, "address")?;
        self.check_dex(params.dex.as_ref())?;
        let path = format!("{}/wallets/{}/positions/changes", self.prefix, address);
        fetch(&self.http, &path, &range_query(&params)).await
    }

    /// Funding a wallet paid or received in `[start, end)`: one row per
    /// position per hourly settlement, ordered by timestamp then symbol.
    /// `funding_amount` is in the market's collateral, positive when received
    /// and negative when paid. On HIP-3, `dex` limits the rows to one dex and
    /// symbols are `dex:COIN`.
    ///
    /// `end - start` may not exceed 31 days; a longer range is refused with
    /// HTTP 400 (`invalid_parameter`, `param` `start`), so page a longer
    /// history one window at a time. Within a window, follow `next_cursor`
    /// with the same `start`, `end` and filters: the cursor is bound to the
    /// window. Before the coverage floor (core 2025-09-27T10:00:00Z, HIP-3
    /// 2025-10-13T13:00:00Z) the response is empty and `meta.coverage_from`
    /// and `meta.notice` say so. Billed at one credit per 1,000 rows, with a
    /// minimum of one credit per request.
    pub async fn funding_payments(
        &self,
        address: &str,
        params: PositionRangeParams,
    ) -> Result<MetaResponse<Vec<FundingPayment>>> {
        check_address(address, "address")?;
        self.check_dex(params.dex.as_ref())?;
        let path = format!("{}/wallets/{}/funding", self.prefix, address);
        fetch(&self.http, &path, &range_query(&params)).await
    }

    /// Current account summary of a wallet: one per clearinghouse, so one on
    /// core and one per dex on HIP-3 (or only `dex`).
    pub async fn account(
        &self,
        address: &str,
        dex: Option<&str>,
    ) -> Result<MetaResponse<Vec<AccountSummary>>> {
        check_address(address, "address")?;
        let dex = dex.map(str::to_string);
        self.check_dex(dex.as_ref())?;
        let mut qp = Query::new();
        push_opt(&mut qp, "dex", dex);
        let path = format!("{}/wallets/{}/account", self.prefix, address);
        fetch(&self.http, &path, &qp).await
    }

    /// Hourly account summaries of a wallet in `[start, end)`.
    pub async fn account_history(
        &self,
        address: &str,
        params: AccountHistoryParams,
    ) -> Result<MetaResponse<Vec<AccountSummary>>> {
        check_address(address, "address")?;
        self.check_dex(params.dex.as_ref())?;
        let mut qp = vec![
            ("start", params.start.to_millis().to_string()),
            ("end", params.end.to_millis().to_string()),
        ];
        push_opt(&mut qp, "dex", params.dex);
        push_opt(&mut qp, "cursor", params.cursor);
        push_opt(&mut qp, "limit", params.limit.map(|l| l.to_string()));
        let path = format!("{}/wallets/{}/account/history", self.prefix, address);
        fetch(&self.http, &path, &qp).await
    }

    /// Every open position in one market, largest position value first, at
    /// the latest live snapshot or at `params.hour`.
    ///
    /// The first page carries totals over the whole filtered set in
    /// `meta.totals`; read them with `meta.position_totals()`.
    pub async fn market(
        &self,
        symbol: &str,
        params: Option<MarketPositionsParams>,
    ) -> Result<MetaResponse<Vec<MarketPosition>>> {
        let p = params.unwrap_or_default();
        Self::check_include_system(p.include_system)?;
        let qp = market_query(&p)?;
        let path = format!("{}/positions/{}", self.prefix, symbol);
        fetch(&self.http, &path, &qp).await
    }

    /// Long and short aggregates of one market: the latest live summary, or
    /// an hourly series when `start` or `end` is set.
    pub async fn market_summary(
        &self,
        symbol: &str,
        params: Option<MarketSummaryParams>,
    ) -> Result<MetaResponse<Vec<MarketPositionsSummary>>> {
        let p = params.unwrap_or_default();
        Self::check_include_system(p.include_system)?;
        let path = format!("{}/positions/{}/summary", self.prefix, symbol);
        fetch(&self.http, &path, &summary_query(&p)).await
    }

    /// Every open position across the venue's markets at one committed hour,
    /// each row stamped with its `snapshot_ts`.
    pub async fn all(
        &self,
        params: Option<BulkPositionsParams>,
    ) -> Result<MetaResponse<Vec<MarketPosition>>> {
        let p = params.unwrap_or_default();
        Self::check_include_system(p.include_system)?;
        let qp = bulk_query(&p)?;
        let path = format!("{}/positions", self.prefix);
        fetch(&self.http, &path, &qp).await
    }
}

// ---------------------------------------------------------------------------
// Lighter (mainnet and Robinhood Chain)
// ---------------------------------------------------------------------------

/// Account positions on Lighter (`client.lighter.positions`) and Lighter on
/// Robinhood Chain (`client.rh_lighter.positions`), keyed by integer account
/// index. Perp markets only. `account()` and `account_history()` return the
/// account's position aggregates.
///
/// Coverage: mainnet from 2025-01-17 and Robinhood Chain from 2026-06-26,
/// with hourly snapshots over the same span and a live snapshot every 2
/// minutes. Symbols are case-insensitive: the SDK sends them uppercase. Rows carry `account_kind`; market listings exclude the
/// insurance, settlement and system accounts unless `include_system` is set.
/// To find the account indices of an L1 address on mainnet, use
/// `client.lighter.accounts.by_l1(...)`.
///
/// A cursor for a market listing pins its snapshot. When that snapshot has
/// been replaced or has expired, the server answers HTTP 409; restart
/// pagination without a cursor.
#[derive(Debug, Clone)]
pub struct LighterPositionsResource {
    http: HttpClient,
    prefix: String,
}

impl LighterPositionsResource {
    pub(crate) fn new(http: HttpClient, prefix: &str) -> Self {
        Self {
            http,
            prefix: prefix.to_string(),
        }
    }

    fn check_no_dex(dex: Option<&String>) -> Result<()> {
        if dex.is_some() {
            return Err(Error::InvalidParam(DEX_ERROR.to_string()));
        }
        Ok(())
    }

    /// Open positions of an account now (the latest live snapshot), or as of
    /// `params.timestamp`.
    ///
    /// On the first page without a `symbol`, `data.account` carries the
    /// account's position aggregates. When there are no open positions,
    /// `data.account_seen` says whether the account is `flat`, `never_seen`,
    /// or `outside_coverage`.
    pub async fn get(
        &self,
        account_index: u64,
        params: Option<GetPositionsParams>,
    ) -> Result<MetaResponse<WalletPositions>> {
        let p = lighter_filter(params.unwrap_or_default());
        Self::check_no_dex(p.dex.as_ref())?;
        let path = format!("{}/accounts/{}/positions", self.prefix, account_index);
        fetch(&self.http, &path, &get_query(&p)).await
    }

    /// Hourly position snapshots of an account in `[start, end)`, each row
    /// stamped with its `snapshot_ts`.
    pub async fn history(
        &self,
        account_index: u64,
        params: PositionRangeParams,
    ) -> Result<MetaResponse<Vec<Position>>> {
        let params = lighter_range(params);
        Self::check_no_dex(params.dex.as_ref())?;
        let path = format!(
            "{}/accounts/{}/positions/history",
            self.prefix, account_index
        );
        fetch(&self.http, &path, &range_query(&params)).await
    }

    /// Position change log of an account in `[start, end)`: one row per fill
    /// leg with the position before and after, oldest first. `end` is clamped
    /// to `meta.built_through`; legs after `meta.finalized_through` are
    /// preliminary (`finalized: false`).
    pub async fn changes(
        &self,
        account_index: u64,
        params: PositionRangeParams,
    ) -> Result<MetaResponse<Vec<PositionChange>>> {
        let params = lighter_range(params);
        Self::check_no_dex(params.dex.as_ref())?;
        let path = format!(
            "{}/accounts/{}/positions/changes",
            self.prefix, account_index
        );
        fetch(&self.http, &path, &range_query(&params)).await
    }

    /// Position aggregates of an account at the latest live snapshot (one
    /// row): `account_index`, `total_position_value`, `total_unrealized_pnl`,
    /// `long_value`, `short_value`, `n_positions` and `quality`. Lighter does
    /// not report margin or account value here, so those fields are `None`.
    /// An account with no open position has zero totals.
    pub async fn account(&self, account_index: u64) -> Result<MetaResponse<Vec<AccountSummary>>> {
        let path = format!("{}/accounts/{}/account", self.prefix, account_index);
        fetch(&self.http, &path, &Query::new()).await
    }

    /// Hourly position aggregates of an account in `[start, end)`, one row
    /// per hourly snapshot stamped with `snapshot_ts` (an hour with no open
    /// position has zero totals). `limit` is hours per page (default 500, at
    /// most 744). The Lighter routes take no `dex`.
    pub async fn account_history(
        &self,
        account_index: u64,
        params: AccountHistoryParams,
    ) -> Result<MetaResponse<Vec<AccountSummary>>> {
        Self::check_no_dex(params.dex.as_ref())?;
        let mut qp = vec![
            ("start", params.start.to_millis().to_string()),
            ("end", params.end.to_millis().to_string()),
        ];
        push_opt(&mut qp, "cursor", params.cursor);
        push_opt(&mut qp, "limit", params.limit.map(|l| l.to_string()));
        let path = format!("{}/accounts/{}/account/history", self.prefix, account_index);
        fetch(&self.http, &path, &qp).await
    }

    /// Every open position in one market, largest position value first, at
    /// the latest live snapshot or at `params.hour`.
    ///
    /// The first page carries totals over the whole filtered set in
    /// `meta.totals`; read them with `meta.position_totals()`.
    pub async fn market(
        &self,
        symbol: &str,
        params: Option<MarketPositionsParams>,
    ) -> Result<MetaResponse<Vec<MarketPosition>>> {
        let p = params.unwrap_or_default();
        let qp = market_query(&p)?;
        let path = format!("{}/positions/{}", self.prefix, lighter_symbol(symbol));
        fetch(&self.http, &path, &qp).await
    }

    /// Long and short aggregates of one market: the latest live summary, or
    /// an hourly series when `start` or `end` is set.
    pub async fn market_summary(
        &self,
        symbol: &str,
        params: Option<MarketSummaryParams>,
    ) -> Result<MetaResponse<Vec<MarketPositionsSummary>>> {
        let p = params.unwrap_or_default();
        let path = format!(
            "{}/positions/{}/summary",
            self.prefix,
            lighter_symbol(symbol)
        );
        fetch(&self.http, &path, &summary_query(&p)).await
    }

    /// Every open position across the venue's perp markets at one committed
    /// hour, each row stamped with its `snapshot_ts`.
    pub async fn all(
        &self,
        params: Option<BulkPositionsParams>,
    ) -> Result<MetaResponse<Vec<MarketPosition>>> {
        let p = params.unwrap_or_default();
        let qp = bulk_query(&p)?;
        let path = format!("{}/positions", self.prefix);
        fetch(&self.http, &path, &qp).await
    }
}

/// A Lighter account P&L window, bucket width and market filter.
#[derive(Debug, Default, Clone)]
pub struct AccountPnlParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// UTC bucket width. Defaults to `1d`.
    pub interval: Option<WalletPnlInterval>,
    /// Restrict to this market, as listed by `instruments`.
    pub symbol: Option<String>,
}

/// A Lighter account performance window and market filter.
#[derive(Debug, Default, Clone)]
pub struct AccountPerformanceParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// Restrict to this market, as listed by `instruments`.
    pub symbol: Option<String>,
}

/// Account P&L and performance by integer account index.
/// The Robinhood Chain resource does not resolve L1 addresses.
///
/// ```compile_fail
/// fn lookup(client: &oxarchive::OxArchive) {
///     let _ = client.rh_lighter.accounts.by_l1("0xabc", None, None);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct LighterPerformanceResource {
    http: HttpClient,
    prefix: String,
}

impl LighterPerformanceResource {
    pub(crate) fn new(http: HttpClient, prefix: &str) -> Self {
        Self {
            http,
            prefix: prefix.into(),
        }
    }

    /// Realized P&L in UTC buckets, oldest first. Use `1h`, `4h` or `1d` (default).
    /// Explicit starts round up to the next bucket. The API refuses more than
    /// 366 days or 2,000 full intervals after alignment (83 days and 8 hours
    /// at `1h`; 333 days and 8 hours at `4h`). Not paginated. A long window on
    /// an active wallet can return 400 or 503. Narrow it or add `symbol`.
    /// `fees_usd` already includes `builder_fees_usd`. Do not add the two.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn pnl(
        &self,
        account_index: u64,
        params: AccountPnlParams,
    ) -> Result<MetaResponse<Vec<WalletPnlPoint>>> {
        let path = format!("{}/accounts/{account_index}/pnl", self.prefix);
        let mut query = wallet_window(params.start.as_ref(), params.end.as_ref());
        push_opt(
            &mut query,
            "symbol",
            params.symbol.as_deref().map(lighter_symbol),
        );
        push_opt(
            &mut query,
            "interval",
            params.interval.map(|i| i.as_str().into()),
        );
        fetch(&self.http, &path, &query).await
    }

    /// Realized P&L totals and statistics from UTC days. At most 366 days.
    /// An explicit start rounds up to midnight UTC; the last day can be partial.
    /// No interval or pagination. A long window on an active wallet can return
    /// 400 or 503. Narrow it or add `symbol`.
    /// `fees_usd` already includes `builder_fees_usd`. Do not add the two.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn performance(
        &self,
        account_index: u64,
        params: AccountPerformanceParams,
    ) -> Result<MetaResponse<WalletPerformance>> {
        let path = format!("{}/accounts/{account_index}/performance", self.prefix);
        let mut query = wallet_window(params.start.as_ref(), params.end.as_ref());
        push_opt(
            &mut query,
            "symbol",
            params.symbol.as_deref().map(lighter_symbol),
        );
        fetch(&self.http, &path, &query).await
    }
}

/// Account P&L, performance and L1 address lookup on Lighter mainnet.
#[derive(Debug, Clone)]
pub struct LighterAccountsResource {
    performance: LighterPerformanceResource,
}

impl Deref for LighterAccountsResource {
    type Target = LighterPerformanceResource;

    fn deref(&self) -> &Self::Target {
        &self.performance
    }
}

impl LighterAccountsResource {
    pub(crate) fn new(http: HttpClient, prefix: &str) -> Self {
        Self {
            performance: LighterPerformanceResource::new(http, prefix),
        }
    }

    /// Account indices owned by an L1 (`0x`) address, with the total across
    /// every page in `data.total_accounts`. Rows per page default to 500
    /// (maximum 5,000).
    pub async fn by_l1(
        &self,
        l1_address: &str,
        cursor: Option<&str>,
        limit: Option<i64>,
    ) -> Result<MetaResponse<LighterL1Accounts>> {
        check_address(l1_address, "l1_address")?;
        let mut qp: Query = vec![("l1_address", l1_address.to_string())];
        push_opt(&mut qp, "cursor", cursor.map(str::to_string));
        push_opt(&mut qp, "limit", limit.map(|l| l.to_string()));
        let path = format!("{}/accounts", self.performance.prefix);
        fetch(&self.performance.http, &path, &qp).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hour_must_be_an_exact_utc_hour() {
        assert_eq!(
            hour_millis(&Timestamp::from(1_790_294_400_000_i64)).unwrap(),
            1_790_294_400_000
        );
        assert!(hour_millis(&Timestamp::from(1_790_294_400_001_i64)).is_err());
        assert_eq!(
            hour_millis(&Timestamp::from("2026-09-25T12:00:00Z")).unwrap(),
            1_790_337_600_000
        );
    }

    #[test]
    fn addresses_are_checked_before_sending() {
        assert!(check_address("0x0123456789abcdef0123456789ABCDEF01234567", "address").is_ok());
        for bad in [
            "",
            "0x123",
            "0123456789abcdef0123456789abcdef0123456789",
            "0xZZ23456789abcdef0123456789abcdef01234567",
        ] {
            assert!(check_address(bad, "address").is_err(), "{bad}");
        }
    }
}
