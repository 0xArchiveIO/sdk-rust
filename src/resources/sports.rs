//! Sports odds matched across venues: the leagues and venues served, each
//! venue's coverage gaps, canonical events, and each venue's prices for an
//! event now, at an instant, or every change over a window.

use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::resources::pages::CursorPages;
use crate::types::{
    CursorResponse, MetaResponse, SportsEvent, SportsEventDetail, SportsEventStatus, SportsLeague,
    SportsLines, SportsMarketFilter, SportsOdds, SportsOddsChange, SportsOutcomes, SportsVenue,
    SportsVenueCoverage, Timestamp,
};

/// The largest `limit` [`SportsEventsResource::list`] accepts.
pub const SPORTS_EVENTS_MAX_LIMIT: i64 = 1_000;

/// The largest `limit` [`SportsOddsResource::history`] accepts.
pub const SPORTS_HISTORY_MAX_LIMIT: i64 = 5_000;

const PREFIX: &str = "/v1/sports";
const DAY_MS: i64 = 86_400_000;

fn check_limit(limit: Option<i64>, largest: i64, what: &str) -> Result<()> {
    match limit {
        Some(l) if !(1..=largest).contains(&l) => Err(Error::InvalidParam(format!(
            "{what} limit must be between 1 and {largest}"
        ))),
        _ => Ok(()),
    }
}

/// `venues` as the API takes it: the slugs joined by commas, blanks skipped.
fn push_venues(qp: &mut Vec<(&'static str, String)>, venues: &[String]) {
    let slugs: Vec<&str> = venues
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .collect();
    if !slugs.is_empty() {
        qp.push(("venues", slugs.join(",")));
    }
}

/// The `{event_id}` path segment, percent-encoded.
fn event_segment(event_id: &str) -> Result<String> {
    let id = event_id.trim();
    if id.is_empty() {
        return Err(Error::InvalidParam(
            "event_id must be a sports event id from client.sports.events.list()".to_string(),
        ));
    }
    Ok(urlencoding::encode(id).into_owned())
}

/// Window for [`SportsCoverageResource::get`].
#[derive(Debug, Default, Clone)]
pub struct SportsCoverageParams {
    /// Venue slugs from `client.sports.venues.list()`, sent comma-separated.
    /// Empty, the default, means every served venue.
    pub venues: Vec<String>,
    /// Window start (default: 30 days before `end`).
    pub start: Option<Timestamp>,
    /// Window end (default: now).
    pub end: Option<Timestamp>,
}

impl SportsCoverageParams {
    fn query(&self) -> Vec<(&'static str, String)> {
        let mut qp = vec![];
        push_venues(&mut qp, &self.venues);
        if let Some(s) = &self.start {
            qp.push(("start", s.to_millis().to_string()));
        }
        if let Some(e) = &self.end {
            qp.push(("end", e.to_millis().to_string()));
        }
        qp
    }
}

/// Filters, window and page for [`SportsEventsResource::list`] and
/// [`SportsEventsResource::iterate`].
///
/// Pass `next_cursor` back as `cursor` with every other field unchanged. A
/// cursor is bound to the window it was issued for, so page with an
/// explicit `start`: without one each request re-derives the default window
/// from the current time. A `cursor` without `start` is refused with
/// [`Error::InvalidParam`] before sending.
#[derive(Debug, Default, Clone)]
pub struct SportsEventsParams {
    /// A league id from `client.sports.leagues.list()`, for example `nfl`.
    pub league: Option<String>,
    /// Only events with this status.
    pub status: Option<SportsEventStatus>,
    /// Only events this venue lists (a slug from
    /// `client.sports.venues.list()`).
    pub venue: Option<String>,
    /// Earliest scheduled start (default: 24 hours ago).
    pub start: Option<Timestamp>,
    /// Latest scheduled start (default: 8 days after `start`).
    pub end: Option<Timestamp>,
    /// The previous page's `next_cursor`, passed back unchanged.
    pub cursor: Option<String>,
    /// Events per page, 1 to 1,000 (default 100).
    pub limit: Option<i64>,
}

impl SportsEventsParams {
    /// The query without the cursor.
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        check_limit(self.limit, SPORTS_EVENTS_MAX_LIMIT, "sports events")?;
        let mut qp = vec![];
        if let Some(l) = self.league.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
            qp.push(("league", l.to_string()));
        }
        if let Some(s) = self.status {
            qp.push(("status", s.as_str().to_string()));
        }
        if let Some(v) = &self.venue {
            let v = v.trim();
            if v.is_empty() {
                return Err(Error::InvalidParam(
                    "venue must be a venue slug from client.sports.venues.list()".to_string(),
                ));
            }
            qp.push(("venue", v.to_string()));
        }
        if let Some(s) = &self.start {
            qp.push(("start", s.to_millis().to_string()));
        }
        if let Some(e) = &self.end {
            qp.push(("end", e.to_millis().to_string()));
        }
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// Market, venues, lines and outcomes for [`SportsOddsResource::current`]
/// and [`SportsOddsResource::get`].
#[derive(Debug, Default, Clone)]
pub struct SportsOddsParams {
    /// Only this market (default: every market).
    pub market: Option<SportsMarketFilter>,
    /// Venue slugs from `client.sports.venues.list()`, sent comma-separated.
    /// Empty, the default, means every served venue.
    pub venues: Vec<String>,
    /// [`SportsLines::Main`] (the API's default) or [`SportsLines::All`].
    pub lines: Option<SportsLines>,
    /// [`SportsOutcomes::Canonical`] (the API's default) or
    /// [`SportsOutcomes::All`], which adds each venue's `other_outcomes`.
    pub outcomes: Option<SportsOutcomes>,
}

impl SportsOddsParams {
    fn query(&self, timestamp: Option<&Timestamp>) -> Vec<(&'static str, String)> {
        let mut qp = vec![];
        if let Some(m) = self.market {
            qp.push(("market", m.as_str().to_string()));
        }
        push_venues(&mut qp, &self.venues);
        if let Some(l) = self.lines {
            qp.push(("lines", l.as_str().to_string()));
        }
        if let Some(o) = self.outcomes {
            qp.push(("outcomes", o.as_str().to_string()));
        }
        if let Some(t) = timestamp {
            qp.push(("timestamp", t.to_millis().to_string()));
        }
        qp
    }
}

/// Filters, window and page for [`SportsOddsResource::history`] and
/// [`SportsOddsResource::iterate_history`].
///
/// Pass `next_cursor` back as `cursor` with every other field unchanged. A
/// cursor is bound to the window it was issued for, so page with an
/// explicit `end`: without one each request ends at its own current time. A
/// `cursor` without `end` is refused with [`Error::InvalidParam`] before
/// sending.
#[derive(Debug, Default, Clone)]
pub struct SportsOddsHistoryParams {
    /// Only this market (default: every market).
    pub market: Option<SportsMarketFilter>,
    /// Venue slugs from `client.sports.venues.list()`, sent comma-separated.
    /// Empty, the default, means every served venue.
    pub venues: Vec<String>,
    /// [`SportsOutcomes::Canonical`] (the API's default) or
    /// [`SportsOutcomes::All`], which adds rows for the outcomes that are not
    /// on a canonical line.
    pub outcomes: Option<SportsOutcomes>,
    /// Window start (default: 24 hours before `end`).
    pub start: Option<Timestamp>,
    /// Window end (default: now).
    pub end: Option<Timestamp>,
    /// The previous page's `next_cursor`, passed back unchanged.
    pub cursor: Option<String>,
    /// Rows per page, 1 to 5,000 (default 1,000).
    pub limit: Option<i64>,
}

impl SportsOddsHistoryParams {
    /// The query without the cursor.
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        check_limit(self.limit, SPORTS_HISTORY_MAX_LIMIT, "sports odds history")?;
        let mut qp = vec![];
        if let Some(m) = self.market {
            qp.push(("market", m.as_str().to_string()));
        }
        push_venues(&mut qp, &self.venues);
        if let Some(o) = self.outcomes {
            qp.push(("outcomes", o.as_str().to_string()));
        }
        if let Some(s) = &self.start {
            qp.push(("start", s.to_millis().to_string()));
        }
        if let Some(e) = &self.end {
            qp.push(("end", e.to_millis().to_string()));
        }
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// The leagues at least one served venue lists, as `client.sports.leagues`.
#[derive(Debug, Clone)]
pub struct SportsLeaguesResource {
    http: HttpClient,
}

impl SportsLeaguesResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// List the leagues, each with the served venues that list it
    /// (`GET /v1/sports/leagues`).
    pub async fn list(&self) -> Result<Vec<SportsLeague>> {
        self.http.get(&format!("{PREFIX}/leagues"), &[]).await
    }
}

/// The served sports venues, as `client.sports.venues`.
#[derive(Debug, Clone)]
pub struct SportsVenuesResource {
    http: HttpClient,
}

impl SportsVenuesResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// List the served venues (`GET /v1/sports/venues`): how each quotes and
    /// clocks prices, whether it quotes a bid, the fee schedule its
    /// `fee_adjusted` prices use, and the first instant it is served
    /// (`available_from`).
    pub async fn list(&self) -> Result<Vec<SportsVenue>> {
        self.http.get(&format!("{PREFIX}/venues"), &[]).await
    }
}

/// Each venue's first served instant and its coverage gaps, as
/// `client.sports.coverage`.
#[derive(Debug, Clone)]
pub struct SportsCoverageResource {
    http: HttpClient,
}

impl SportsCoverageResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get each venue's first served instant and the gaps in a window
    /// (`GET /v1/sports/coverage`): intervals when its prices were not
    /// collected (`not_collected`) or were collected with a known loss
    /// (`incomplete`).
    pub async fn get(&self, params: SportsCoverageParams) -> Result<Vec<SportsVenueCoverage>> {
        self.http
            .get(&format!("{PREFIX}/coverage"), &params.query())
            .await
    }
}

/// Canonical sports events (games) matched across venues, as
/// `client.sports.events`.
///
/// `list()` pages events by scheduled start, then event id; only events
/// that at least one served venue lists are returned. `get()` returns one
/// event with each venue listing and the current main line of every market
/// on every venue.
#[derive(Debug, Clone)]
pub struct SportsEventsResource {
    http: HttpClient,
}

impl SportsEventsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get one page of events by scheduled start (`GET /v1/sports/events`).
    pub async fn list(
        &self,
        params: SportsEventsParams,
    ) -> Result<CursorResponse<Vec<SportsEvent>>> {
        if params.cursor.is_some() && params.start.is_none() {
            return Err(Error::InvalidParam(
                "a sports events cursor is bound to the window it was issued for: send the \
                 same explicit start (and end) on every page, or use iterate()"
                    .to_string(),
            ));
        }
        let mut qp = params.query()?;
        if let Some(c) = &params.cursor {
            qp.push(("cursor", c.clone()));
        }
        self.http
            .get_with_cursor(&format!("{PREFIX}/events"), &qp)
            .await
    }

    /// Walk every event of the window, following `next_cursor`.
    ///
    /// When `start` is `None` it is fixed to 24 hours before now, before the
    /// first request, and every page sends that same window. A `cursor` in
    /// `params` resumes from that page. The pager stops only when a page
    /// carries no `next_cursor`.
    pub fn iterate(&self, mut params: SportsEventsParams) -> Result<CursorPages<SportsEvent>> {
        if params.start.is_none() {
            let now = chrono::Utc::now().timestamp_millis();
            params.start = Some(Timestamp::Millis((now - DAY_MS).max(0)));
        }
        let qp = params.query()?;
        Ok(CursorPages::new(
            self.http.clone(),
            format!("{PREFIX}/events"),
            qp,
            params.cursor,
        ))
    }

    /// Get one event (`GET /v1/sports/events/{event_id}`): its teams,
    /// scheduled start and status, each venue listing matched to it, and the
    /// current main line of every market on every venue (`odds`).
    ///
    /// `meta.as_of` is the instant the prices describe. An unknown id is
    /// refused with HTTP 404 ([`crate::ErrorCode::NotFound`]).
    pub async fn get(&self, event_id: &str) -> Result<MetaResponse<SportsEventDetail>> {
        let id = event_segment(event_id)?;
        self.http
            .get_with_cursor(&format!("{PREFIX}/events/{id}"), &[])
            .await
    }
}

/// Each venue's prices for an event, now ([`current`](Self::current)), at
/// an instant ([`get`](Self::get)), or every change over a window
/// ([`history`](Self::history)), as `client.sports.odds`.
///
/// Each outcome carries the takeable price as the venue quotes it
/// (`price_native` in `price_format`) with its implied probability, decimal
/// and American odds, the bid where the venue quotes one, and
/// `fee_adjusted` with its `basis`. Fees are applied when you read, from the
/// schedule in force at the price's time. Spread lines are keyed by the
/// home team's handicap.
#[derive(Debug, Clone)]
pub struct SportsOddsResource {
    http: HttpClient,
}

impl SportsOddsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get each venue's prices for the event now
    /// (`GET /v1/sports/odds/{event_id}`).
    ///
    /// A venue that is not collecting has `collected` `false` and no prices,
    /// and `meta.notice` says why. `meta.as_of` is the instant the prices
    /// describe.
    pub async fn current(
        &self,
        event_id: &str,
        params: SportsOddsParams,
    ) -> Result<MetaResponse<SportsOdds>> {
        let id = event_segment(event_id)?;
        self.http
            .get_with_cursor(&format!("{PREFIX}/odds/{id}"), &params.query(None))
            .await
    }

    /// Get each venue's prices for the event at `timestamp` (default now),
    /// in the same shape as [`current`](Self::current).
    ///
    /// An instant before every venue's coverage sets `meta.coverage_from`
    /// and `meta.notice`.
    pub async fn get(
        &self,
        event_id: &str,
        timestamp: Option<Timestamp>,
        params: SportsOddsParams,
    ) -> Result<MetaResponse<SportsOdds>> {
        let id = event_segment(event_id)?;
        self.http
            .get_with_cursor(
                &format!("{PREFIX}/odds/{id}"),
                &params.query(timestamp.as_ref()),
            )
            .await
    }

    /// Get one page of every change of every outcome's price, status or line
    /// over a window (`GET /v1/sports/odds/{event_id}/history`), in time
    /// order, then venue, market and outcome.
    ///
    /// Each row is the outcome's full state after the change. Coverage gaps
    /// that overlap the window are named in `meta.notice`.
    pub async fn history(
        &self,
        event_id: &str,
        params: SportsOddsHistoryParams,
    ) -> Result<CursorResponse<Vec<SportsOddsChange>>> {
        let id = event_segment(event_id)?;
        if params.cursor.is_some() && params.end.is_none() {
            return Err(Error::InvalidParam(
                "a sports odds history cursor is bound to the window it was issued for: send \
                 the same explicit end (and start) on every page, or use iterate_history()"
                    .to_string(),
            ));
        }
        let mut qp = params.query()?;
        if let Some(c) = &params.cursor {
            qp.push(("cursor", c.clone()));
        }
        self.http
            .get_with_cursor(&format!("{PREFIX}/odds/{id}/history"), &qp)
            .await
    }

    /// Walk every change of the window, following `next_cursor`.
    ///
    /// When `end` is `None` it is fixed to the current time now, before the
    /// first request, and every page sends that same window. A `cursor` in
    /// `params` resumes from that page. The pager stops only when a page
    /// carries no `next_cursor`.
    pub fn iterate_history(
        &self,
        event_id: &str,
        mut params: SportsOddsHistoryParams,
    ) -> Result<CursorPages<SportsOddsChange>> {
        let id = event_segment(event_id)?;
        if params.end.is_none() {
            params.end = Some(Timestamp::Millis(chrono::Utc::now().timestamp_millis()));
        }
        let qp = params.query()?;
        Ok(CursorPages::new(
            self.http.clone(),
            format!("{PREFIX}/odds/{id}/history"),
            qp,
            params.cursor,
        ))
    }
}

/// Sports odds matched across venues, as `client.sports`.
///
/// Markets are the main game lines: moneyline (the game winner), spread
/// and total. Prices are each venue's own, with the implied probability,
/// decimal and American odds derived from them, and fees applied when you
/// read. Every plan can call these routes, Free included; Free reads the
/// most recent 30 days.
///
/// ```no_run
/// # use oxarchive::OxArchive;
/// # use oxarchive::resources::sports::{SportsEventsParams, SportsOddsParams};
/// # use oxarchive::types::{SportsEventStatus, SportsMarketFilter};
/// # async fn example() -> oxarchive::Result<()> {
/// # let client = OxArchive::new("key")?;
/// let page = client
///     .sports
///     .events
///     .list(SportsEventsParams {
///         league: Some("nfl".into()),
///         status: Some(SportsEventStatus::Scheduled),
///         ..Default::default()
///     })
///     .await?;
/// let event = &page.data[0];
/// let odds = client
///     .sports
///     .odds
///     .current(&event.event_id, SportsOddsParams {
///         market: Some(SportsMarketFilter::Moneyline),
///         ..Default::default()
///     })
///     .await?;
/// for venue in &odds.data.venues {
///     for market in &venue.markets {
///         for outcome in &market.outcomes {
///             println!("{} {} {:?}", venue.venue, outcome.side, outcome.prob);
///         }
///     }
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SportsResource {
    /// The leagues at least one served venue lists.
    pub leagues: SportsLeaguesResource,
    /// The served venues and the first instant each is served.
    pub venues: SportsVenuesResource,
    /// Each venue's coverage gaps in a window.
    pub coverage: SportsCoverageResource,
    /// Canonical sports events matched across venues.
    pub events: SportsEventsResource,
    /// Each venue's prices for an event, now, at an instant or over a
    /// window.
    pub odds: SportsOddsResource,
}

impl SportsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self {
            leagues: SportsLeaguesResource::new(http.clone()),
            venues: SportsVenuesResource::new(http.clone()),
            coverage: SportsCoverageResource::new(http.clone()),
            events: SportsEventsResource::new(http.clone()),
            odds: SportsOddsResource::new(http),
        }
    }
}
