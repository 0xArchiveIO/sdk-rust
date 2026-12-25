//! Wallet classification, realized P&L, performance, fills and transfers.

use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::resources::pages::CursorPages;
use crate::resources::positions::check_address;
use crate::types::{
    MetaResponse, Timestamp, WalletClassification, WalletFill, WalletPerformance,
    WalletPnlInterval, WalletPnlPoint, WalletTransfer, WalletTransferSummary,
};
use std::ops::Deref;

type Query = Vec<(&'static str, String)>;

pub(crate) fn wallet_window(start: Option<&Timestamp>, end: Option<&Timestamp>) -> Query {
    let mut query = Vec::new();
    if let Some(start) = start {
        query.push(("start", start.to_millis().to_string()));
    }
    if let Some(end) = end {
        query.push(("end", end.to_millis().to_string()));
    }
    query
}

/// A transfer summary window.
#[derive(Debug, Default, Clone)]
pub struct WalletWindowParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
}

/// A wallet P&L window, bucket width and market filters.
#[derive(Debug, Default, Clone)]
pub struct WalletPnlParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// UTC bucket width. Defaults to `1d`.
    pub interval: Option<WalletPnlInterval>,
    /// Restrict to this perpetual market. HIP-3 symbols use `dex:COIN`.
    pub symbol: Option<String>,
    /// HIP-3 only. Must agree with the dex in `symbol` when both are set.
    pub dex: Option<String>,
}

/// A wallet performance window and market filters.
#[derive(Debug, Default, Clone)]
pub struct WalletPerformanceParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// Restrict to this perpetual market. HIP-3 symbols use `dex:COIN`.
    pub symbol: Option<String>,
    /// HIP-3 only. Must agree with the dex in `symbol` when both are set.
    pub dex: Option<String>,
}

/// A wallet fill window, market filters and page.
#[derive(Debug, Default, Clone)]
pub struct WalletFillsParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// Restrict to this perpetual market. HIP-3 symbols use `dex:COIN`.
    pub symbol: Option<String>,
    /// HIP-3 only. Must agree with the dex in `symbol` when both are set.
    pub dex: Option<String>,
    /// Rows per page: 1 to 1,000, default 500.
    pub limit: Option<i64>,
    /// The previous page cursor, unchanged. Keep every other argument unchanged.
    pub cursor: Option<String>,
}

/// A transfer window, ledger event type and page.
#[derive(Debug, Default, Clone)]
pub struct WalletTransfersParams {
    /// Inclusive start. Defaults to 30 days before `end`.
    pub start: Option<Timestamp>,
    /// Exclusive end. Defaults to now.
    pub end: Option<Timestamp>,
    /// Restrict to a ledger event type, such as `deposit`, `withdraw` or `send`.
    pub r#type: Option<String>,
    /// Rows per page: 1 to 1,000, default 500.
    pub limit: Option<i64>,
    /// The previous page cursor, unchanged. Keep every other argument unchanged.
    pub cursor: Option<String>,
}

/// Filters, sort and page for [`WalletsResource::classify`].
///
/// Every field is optional; the API defaults are noted on each.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WalletClassifyParams {
    /// Minimum order count (default 100).
    pub min_orders: Option<i64>,
    /// Minimum fill volume, in USD (default 0).
    pub min_volume_usd: Option<f64>,
    /// Metric to sort by (default `total_orders`). Also accepted:
    /// `total_fills`, `total_volume`, `total_volume_usd`, `cancel_rate`,
    /// `fill_rate`, `maker_ratio`, `avg_order_size_usd`,
    /// `avg_order_notional`, `max_order_size_usd`, `max_order_notional`,
    /// `active_hours`, `unique_coins`, `total_fees`, `total_fees_usd`,
    /// `realized_pnl`, `realized_pnl_usd`, `median_cancel_speed_ms`,
    /// `twap_fills`, `total_priority_gas`, `total_priority_gas_paid`,
    /// `total_builder_fees` and `total_builder_fees_paid`.
    pub sort: Option<String>,
    /// Sort order: `desc` (the default) or `asc`.
    pub order: Option<String>,
    /// Wallets per page, 1 to 1,000 (default 100).
    pub limit: Option<i64>,
    /// Wallets to skip, for paging (default 0, capped at 100,000). Page
    /// until `offset` reaches the response's `total`.
    pub offset: Option<i64>,
    /// Keep only wallets that did, or did not, use TWAP orders.
    pub uses_twap: Option<bool>,
    /// Keep only wallets that did, or did not, pay priority gas.
    pub uses_priority_gas: Option<bool>,
    /// Minimum cancel rate, from 0.0 to 1.0.
    pub min_cancel_rate: Option<f64>,
    /// Maximum cancel rate, from 0.0 to 1.0.
    pub max_cancel_rate: Option<f64>,
    /// Daily snapshot date (default: yesterday, UTC).
    pub date: Option<chrono::NaiveDate>,
}

impl WalletClassifyParams {
    fn to_query(&self) -> Vec<(&'static str, String)> {
        let mut qp = vec![];
        if let Some(v) = self.min_orders {
            qp.push(("min_orders", v.to_string()));
        }
        if let Some(v) = self.min_volume_usd {
            qp.push(("min_volume_usd", v.to_string()));
        }
        if let Some(v) = &self.sort {
            qp.push(("sort", v.clone()));
        }
        if let Some(v) = &self.order {
            qp.push(("order", v.clone()));
        }
        if let Some(v) = self.limit {
            qp.push(("limit", v.to_string()));
        }
        if let Some(v) = self.offset {
            qp.push(("offset", v.to_string()));
        }
        if let Some(v) = self.uses_twap {
            qp.push(("uses_twap", v.to_string()));
        }
        if let Some(v) = self.uses_priority_gas {
            qp.push(("uses_priority_gas", v.to_string()));
        }
        if let Some(v) = self.min_cancel_rate {
            qp.push(("min_cancel_rate", v.to_string()));
        }
        if let Some(v) = self.max_cancel_rate {
            qp.push(("max_cancel_rate", v.to_string()));
        }
        if let Some(v) = self.date {
            qp.push(("date", v.format("%Y-%m-%d").to_string()));
        }
        qp
    }
}

/// Wallet classification, P&L, performance and fills as `client.hyperliquid.wallets`
/// (`/v1/hyperliquid/wallets`) and `client.hyperliquid.hip3.wallets`
/// (`/v1/hyperliquid/hip3/wallets`).
#[derive(Debug, Clone)]
pub struct WalletsResource {
    http: HttpClient,
    prefix: String,
}

impl WalletsResource {
    pub(crate) fn new(http: HttpClient, prefix: &str) -> Self {
        Self {
            http,
            prefix: prefix.to_string(),
        }
    }

    /// Get precomputed daily behavior metrics for active wallets
    /// (`GET {prefix}/wallets/classify`).
    ///
    /// One page of wallets matching the filters, in the requested sort
    /// order, with `total` counting every match. Page with `offset`.
    pub async fn classify(&self, params: WalletClassifyParams) -> Result<WalletClassification> {
        self.http
            .get(
                &format!("{}/wallets/classify", self.prefix),
                &params.to_query(),
            )
            .await
    }

    fn path(&self, address: &str, suffix: &str) -> Result<String> {
        check_address(address, "address")?;
        Ok(format!("{}/wallets/{address}/{suffix}", self.prefix))
    }

    fn market_query(
        &self,
        start: Option<&Timestamp>,
        end: Option<&Timestamp>,
        symbol: Option<&str>,
        dex: Option<&str>,
    ) -> Result<Query> {
        let mut query = wallet_window(start, end);
        let hip3 = self.prefix.ends_with("/hip3");
        if let Some(dex) = dex {
            if !hip3 {
                return Err(Error::InvalidParam(
                    "dex applies to HIP-3 wallets only".into(),
                ));
            }
            query.push(("dex", dex.into()));
        }
        if let Some(symbol) = symbol {
            query.push((
                "symbol",
                if hip3 {
                    symbol.into()
                } else {
                    symbol.to_ascii_uppercase()
                },
            ));
        }
        Ok(query)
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
        address: &str,
        params: WalletPnlParams,
    ) -> Result<MetaResponse<Vec<WalletPnlPoint>>> {
        let path = self.path(address, "pnl")?;
        let mut query = self.market_query(
            params.start.as_ref(),
            params.end.as_ref(),
            params.symbol.as_deref(),
            params.dex.as_deref(),
        )?;
        if let Some(interval) = params.interval {
            query.push(("interval", interval.as_str().into()));
        }
        self.http.get_with_cursor(&path, &query).await
    }

    /// Realized P&L totals and statistics from UTC days. At most 366 days.
    /// An explicit start rounds up to midnight UTC; the last day can be partial.
    /// No interval or pagination. A long window on an active wallet can return
    /// 400 or 503. Narrow it or add `symbol`.
    /// `fees_usd` already includes `builder_fees_usd`. Do not add the two.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn performance(
        &self,
        address: &str,
        params: WalletPerformanceParams,
    ) -> Result<MetaResponse<WalletPerformance>> {
        let path = self.path(address, "performance")?;
        let query = self.market_query(
            params.start.as_ref(),
            params.end.as_ref(),
            params.symbol.as_deref(),
            params.dex.as_deref(),
        )?;
        self.http.get_with_cursor(&path, &query).await
    }

    fn fills_request(&self, address: &str, params: &WalletFillsParams) -> Result<(String, Query)> {
        let path = self.path(address, "fills")?;
        let mut query = self.market_query(
            params.start.as_ref(),
            params.end.as_ref(),
            params.symbol.as_deref(),
            params.dex.as_deref(),
        )?;
        if let Some(limit) = params.limit {
            query.push(("limit", limit.to_string()));
        }
        Ok((path, query))
    }

    /// Recorded perpetual fills, newest first. At most 31 days, default 30.
    /// Limit: 1 to 1,000, default 500. Pass the cursor and filters unchanged for
    /// the next page, including any `start` and `end` you gave.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn fills(
        &self,
        address: &str,
        params: WalletFillsParams,
    ) -> Result<MetaResponse<Vec<WalletFill>>> {
        let (path, mut query) = self.fills_request(address, &params)?;
        if let Some(cursor) = params.cursor {
            query.push(("cursor", cursor));
        }
        self.http.get_with_cursor(&path, &query).await
    }

    /// Walk fill pages within one request window. See [`Self::fills`] for limits.
    pub fn iterate_fills(
        &self,
        address: &str,
        params: WalletFillsParams,
    ) -> Result<CursorPages<WalletFill>> {
        let (path, query) = self.fills_request(address, &params)?;
        Ok(CursorPages::new(
            self.http.clone(),
            path,
            query,
            params.cursor,
        ))
    }
}

/// Wallet routes on Hyperliquid core, including whole-account transfers.
/// Obtain this from [`HyperliquidClient::wallets`](crate::exchanges::HyperliquidClient::wallets).
/// The HIP-3 wallet resource has no transfers method.
///
/// ```compile_fail
/// fn transfers(client: &oxarchive::OxArchive, address: &str) {
///     let _ = client.hyperliquid.hip3.wallets.transfers(address, Default::default());
/// }
/// ```
#[derive(Debug, Clone)]
pub struct HyperliquidWallets<'a> {
    wallets: &'a WalletsResource,
    http: &'a HttpClient,
}

impl Deref for HyperliquidWallets<'_> {
    type Target = WalletsResource;

    fn deref(&self) -> &Self::Target {
        self.wallets
    }
}

impl<'a> HyperliquidWallets<'a> {
    pub(crate) fn new(wallets: &'a WalletsResource, http: &'a HttpClient) -> Self {
        Self { wallets, http }
    }

    fn transfer_path(address: &str, suffix: &str) -> Result<String> {
        check_address(address, "address")?;
        Ok(format!("/v1/hyperliquid/wallets/{address}/{suffix}"))
    }

    fn transfer_query(params: &WalletTransfersParams) -> Query {
        let mut query = wallet_window(params.start.as_ref(), params.end.as_ref());
        if let Some(event_type) = &params.r#type {
            query.push(("type", event_type.clone()));
        }
        if let Some(limit) = params.limit {
            query.push(("limit", limit.to_string()));
        }
        query
    }

    /// Ledger events for the whole account, including HIP-3, oldest first.
    /// At most 366 days, default 30 or your plan's history window if shorter.
    /// Limit: 1 to 1,000, default 500. Pass the cursor and filters unchanged for the next page.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn transfers(
        &self,
        address: &str,
        params: WalletTransfersParams,
    ) -> Result<MetaResponse<Vec<WalletTransfer>>> {
        let path = Self::transfer_path(address, "transfers")?;
        let mut query = Self::transfer_query(&params);
        if let Some(cursor) = params.cursor {
            query.push(("cursor", cursor));
        }
        self.http.get_with_cursor(&path, &query).await
    }

    /// Walk transfer pages within one request window. See [`Self::transfers`] for limits.
    pub fn iterate_transfers(
        &self,
        address: &str,
        params: WalletTransfersParams,
    ) -> Result<CursorPages<WalletTransfer>> {
        let path = Self::transfer_path(address, "transfers")?;
        let query = Self::transfer_query(&params);
        Ok(CursorPages::new(
            self.http.clone(),
            path,
            query,
            params.cursor,
        ))
    }

    /// USD transfer totals by event type and direction. At most 366 days,
    /// default 30 or your plan's history window if shorter. Not paginated.
    /// Included with Build, Pro, Scale and Enterprise.
    pub async fn transfers_summary(
        &self,
        address: &str,
        params: WalletWindowParams,
    ) -> Result<MetaResponse<WalletTransferSummary>> {
        let path = Self::transfer_path(address, "transfers/summary")?;
        let query = wallet_window(params.start.as_ref(), params.end.as_ref());
        self.http.get_with_cursor(&path, &query).await
    }
}
