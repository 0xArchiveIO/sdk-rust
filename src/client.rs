//! The main entry point for the 0xArchive SDK.

use std::time::Duration;

use crate::error::{self, Error};
use crate::exchanges::{HyperliquidClient, LighterClient, RhLighterClient};
use crate::http::{HttpClient, HttpConfig};
use crate::resources::{
    DataQualityResource, SecResource, SportsResource, Web3Resource, WebhooksResource,
};
use crate::types::{Capability, SymbolEntry, SymbolsResponse};

pub use crate::http::{API_VERSION, API_VERSION_HEADER};

/// Default base URL for the 0xArchive API.
pub const DEFAULT_BASE_URL: &str = "https://api.0xarchive.io";

/// Default request timeout in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Environment variable read by [`OxArchive::from_env`].
pub const API_KEY_ENV: &str = "OXARCHIVE_API_KEY";

/// Venue filter for [`OxArchive::symbols_with`].
///
/// The default lists every venue, the same request as
/// [`OxArchive::symbols`].
///
/// ```
/// use oxarchive::SymbolsParams;
///
/// // Only Hyperliquid core perps
/// let perps = SymbolsParams::default().exchange("hyperliquid");
/// assert_eq!(perps.exchange, ["hyperliquid"]);
///
/// // Several venues, sent as `exchange=hip3,spot`
/// let some = SymbolsParams::default().exchanges(["hip3", "spot"]);
/// assert_eq!(some.exchange, ["hip3", "spot"]);
/// ```
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SymbolsParams {
    /// Venue families to list: `hyperliquid` (Hyperliquid core perps),
    /// `hip3`, `hip4`, `spot`, `lighter` or `rh-lighter` (Lighter on
    /// Robinhood Chain), matched case-insensitively. They are sent as one
    /// comma-separated `exchange` query parameter; blank names are skipped.
    /// Empty, the default, lists every venue.
    ///
    /// An unknown name is refused with HTTP 400: [`Error::Api`] with
    /// [`crate::ErrorCode::InvalidParameter`], `param` `exchange` and the
    /// accepted names in `valid_values`.
    pub exchange: Vec<String>,
}

impl SymbolsParams {
    /// List one venue family. Replaces any venues set before.
    pub fn exchange(mut self, venue: impl Into<String>) -> Self {
        self.exchange = vec![venue.into()];
        self
    }

    /// List several venue families. Replaces any venues set before.
    pub fn exchanges<I, S>(mut self, venues: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.exchange = venues.into_iter().map(Into::into).collect();
        self
    }

    /// The query: `exchange` with the venues joined by commas, or nothing.
    fn query(&self) -> Vec<(&'static str, String)> {
        let venues: Vec<&str> = self
            .exchange
            .iter()
            .map(|venue| venue.trim())
            .filter(|venue| !venue.is_empty())
            .collect();
        if venues.is_empty() {
            vec![]
        } else {
            vec![("exchange", venues.join(","))]
        }
    }
}

/// Configuration for building an [`OxArchive`] client.
pub struct ClientBuilder {
    api_key: String,
    base_url: String,
    timeout: Duration,
    integration: Option<String>,
    user_agent: Option<String>,
}

impl ClientBuilder {
    /// Create a new builder with the given API key.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
            integration: None,
            user_agent: None,
        }
    }

    /// Override the base URL (e.g. for local development).
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Set the request timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Set a REST integration tag instead of reading `OXARCHIVE_INTEGRATION`.
    pub fn integration(mut self, tag: impl Into<String>) -> Self {
        self.integration = Some(tag.into());
        self
    }

    /// Replace the entire generated REST User-Agent.
    pub fn user_agent(mut self, value: impl Into<String>) -> Self {
        self.user_agent = Some(value.into());
        self
    }

    /// Build the client.
    pub fn build(self) -> error::Result<OxArchive> {
        let http = HttpClient::new(HttpConfig {
            base_url: self.base_url,
            api_key: self.api_key,
            timeout: self.timeout,
            user_agent: self.user_agent.unwrap_or_else(|| {
                crate::user_agent::build(self.integration, |key| std::env::var(key).ok())
            }),
        })?;

        Ok(OxArchive {
            http: http.clone(),
            hyperliquid: HyperliquidClient::new(http.clone()),
            lighter: LighterClient::new(http.clone()),
            rh_lighter: RhLighterClient::new(http.clone()),
            data_quality: DataQualityResource::new(http.clone()),
            sports: SportsResource::new(http.clone()),
            sec: SecResource::new(http.clone()),
            webhooks: WebhooksResource::new(http.clone()),
            web3: Web3Resource::new(http),
        })
    }
}

/// The 0xArchive API client.
///
/// # Quick start
///
/// ```no_run
/// use oxarchive::OxArchive;
///
/// # async fn example() -> oxarchive::Result<()> {
/// let client = OxArchive::new("your-api-key")?;
///
/// // List Hyperliquid instruments
/// let instruments = client.hyperliquid.instruments.list().await?;
///
/// // Get BTC orderbook
/// let ob = client.hyperliquid.orderbook.get("BTC", None).await?;
/// println!("BTC mid price: {:?}", ob.mid_price);
///
/// // Access Lighter (mainnet)
/// let lighter_instruments = client.lighter.instruments.list().await?;
///
/// // Access Lighter on Robinhood Chain, the second Lighter deployment
/// let rh_instruments = client.rh_lighter.instruments.list().await?;
///
/// // Access HIP-3 builder perps
/// let hip3_instruments = client.hyperliquid.hip3.instruments.list().await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct OxArchive {
    http: HttpClient,
    /// Hyperliquid exchange client (includes nested `.hip3` client).
    pub hyperliquid: HyperliquidClient,
    /// Lighter client for the mainnet deployment (`/v1/lighter`).
    pub lighter: LighterClient,
    /// Lighter client for the Robinhood Chain deployment
    /// (`/v1/rh-lighter`). Same resources as `lighter` except the L3 order
    /// book.
    pub rh_lighter: RhLighterClient,
    /// Data quality monitoring.
    pub data_quality: DataQualityResource,
    /// Sports odds matched across venues: leagues, venues, coverage, events
    /// and each venue's prices for an event, now, at an instant or every
    /// recorded change over a window. `client.sports.venues.list()` gives each
    /// venue's first served instant.
    pub sports: SportsResource,
    /// SEC EDGAR filings and financial facts: filings from 1980, each with
    /// its acceptance time to the second, and the text of their documents,
    /// each company's reported XBRL values as known at any past time, and
    /// the companies with their Hyperliquid markets. The filings of
    /// companies with a HIP-3 market, with what each perp did after them,
    /// are on `client.hyperliquid.hip3.filings`. Build, Pro, Scale and
    /// Enterprise plans. Source: SEC EDGAR.
    pub sec: SecResource,
    /// Webhook management: the event catalog, plan limits, endpoints,
    /// deliveries, subscriptions, previews and watched wallets. Verify the
    /// deliveries that arrive with [`crate::webhook_signature`].
    pub webhooks: WebhooksResource,
    /// Web3 wallet-based authentication.
    pub web3: Web3Resource,
}

impl OxArchive {
    /// Create a new client with default settings.
    ///
    /// For advanced configuration, use [`OxArchive::builder`].
    pub fn new(api_key: impl Into<String>) -> error::Result<Self> {
        ClientBuilder::new(api_key).build()
    }

    /// Create a new client by reading the API key from the
    /// `OXARCHIVE_API_KEY` environment variable.
    ///
    /// Returns [`Error::InvalidParam`] if the variable is not set or empty.
    ///
    /// ```no_run
    /// use oxarchive::OxArchive;
    /// # fn main() -> oxarchive::Result<()> {
    /// // export OXARCHIVE_API_KEY=0xa_your_api_key
    /// let client = OxArchive::from_env()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_env() -> error::Result<Self> {
        let key = std::env::var(API_KEY_ENV).map_err(|e| {
            Error::InvalidParam(match e {
                std::env::VarError::NotPresent => {
                    let how = format!("Set the {API_KEY_ENV} environment variable. ");
                    error::missing_key_message(None, None, &how)
                }
                std::env::VarError::NotUnicode(_) => format!("{API_KEY_ENV} is not valid Unicode"),
            })
        })?;
        ClientBuilder::new(key).build()
    }

    /// Create a builder for advanced configuration.
    ///
    /// ```no_run
    /// use oxarchive::OxArchive;
    /// use std::time::Duration;
    ///
    /// let client = OxArchive::builder("your-api-key")
    ///     .base_url("https://api.0xarchive.io")
    ///     .timeout(Duration::from_secs(60))
    ///     .build()
    ///     .unwrap();
    /// ```
    pub fn builder(api_key: impl Into<String>) -> ClientBuilder {
        ClientBuilder::new(api_key)
    }

    /// List the public symbol universe across every venue family
    /// (`GET /v1/symbols`): each market's symbol, venue family, coverage
    /// dates by data type and estimated size per day.
    ///
    /// The list covers every venue family in one response, HIP-4 outcome
    /// sides included, so it runs to thousands of entries. To fetch only
    /// some venue families, use [`OxArchive::symbols_with`].
    pub async fn symbols(&self) -> error::Result<Vec<SymbolEntry>> {
        self.symbols_with(SymbolsParams::default()).await
    }

    /// List the public symbols of the venue families in `params`
    /// (`GET /v1/symbols?exchange=...`). With the default params it is the
    /// same request as [`OxArchive::symbols`] and lists every venue.
    ///
    /// ```no_run
    /// # use oxarchive::{OxArchive, SymbolsParams};
    /// # async fn example() -> oxarchive::Result<()> {
    /// # let client = OxArchive::new("key")?;
    /// // Only Hyperliquid core perps
    /// let perps = client
    ///     .symbols_with(SymbolsParams::default().exchange("hyperliquid"))
    ///     .await?;
    ///
    /// // HIP-3 and spot in one request
    /// let some = client
    ///     .symbols_with(SymbolsParams::default().exchanges(["hip3", "spot"]))
    ///     .await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn symbols_with(&self, params: SymbolsParams) -> error::Result<Vec<SymbolEntry>> {
        let body: SymbolsResponse = self.http.get("/v1/symbols", &params.query()).await?;
        Ok(body.into_symbols())
    }

    /// Alias of [`OxArchive::symbols`], named for the `list` verb that
    /// catalog reads use.
    pub async fn list_symbols(&self) -> error::Result<Vec<SymbolEntry>> {
        self.symbols().await
    }

    /// Alias of [`OxArchive::symbols_with`], named for the `list` verb that
    /// catalog reads use.
    pub async fn list_symbols_with(
        &self,
        params: SymbolsParams,
    ) -> error::Result<Vec<SymbolEntry>> {
        self.symbols_with(params).await
    }

    /// What each venue serves (`GET /v1/capabilities`): one [`Capability`]
    /// row per venue and datatype, with its REST routes, its WebSocket
    /// channels and whether they stream live and replay history, the first
    /// instant served, the cadence, the largest page and the accepted
    /// intervals.
    ///
    /// The route is public and cached for five minutes, and it uses no
    /// credits. Use it to decide which channels to replay, as the server
    /// does: [`Capability::for_channel`] finds a channel's row.
    ///
    /// ```no_run
    /// # use oxarchive::OxArchive;
    /// # async fn example() -> oxarchive::Result<()> {
    /// # let client = OxArchive::new("key")?;
    /// for row in client.capabilities().await? {
    ///     if row.replay {
    ///         println!("{} {}: replay {:?} from {:?}", row.venue, row.datatype, row.ws_channels, row.available_from);
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn capabilities(&self) -> error::Result<Vec<Capability>> {
        self.http.get("/v1/capabilities", &[]).await
    }
}
