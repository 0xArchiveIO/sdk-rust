//! SEC EDGAR filings and financial facts: filings from 1980, each with its
//! acceptance time to the second, the text of each filing's documents, each
//! company's reported XBRL values as known at any past time, and the
//! companies with their Hyperliquid markets. Source: SEC EDGAR.
//!
//! The filings of companies with a HIP-3 market, each with what the perp did
//! after it, are on `client.hyperliquid.hip3.filings` ([`Hip3FilingsResource`]).

use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::resources::pages::CursorPages;
use crate::types::{
    CursorResponse, Hip3Filing, MetaResponse, SecCompany, SecDocument, SecDocumentFormat,
    SecDocumentText, SecFact, SecFiling, Timestamp,
};

/// The largest `limit` [`SecFilingsResource::list`] and
/// [`Hip3FilingsResource::list`] accept.
pub const SEC_FILINGS_MAX_LIMIT: i64 = 200;

/// The largest `limit` [`SecCompaniesResource::list`] accepts.
pub const SEC_COMPANIES_MAX_LIMIT: i64 = 100;

/// The smallest `limit` (characters per call) [`SecFilingsResource::document`]
/// accepts.
pub const SEC_DOCUMENT_MIN_LIMIT: i64 = 1_000;

/// The largest `limit` (characters per call) [`SecFilingsResource::document`]
/// accepts, and the API's default.
pub const SEC_DOCUMENT_MAX_LIMIT: i64 = 1_000_000;

const PREFIX: &str = "/v1/sec";
const HIP3_FILINGS_PATH: &str = "/v1/hyperliquid/hip3/filings";

fn check_limit(limit: Option<i64>, largest: i64, what: &str) -> Result<()> {
    match limit {
        Some(l) if !(1..=largest).contains(&l) => Err(Error::InvalidParam(format!(
            "{what} limit must be between 1 and {largest}"
        ))),
        _ => Ok(()),
    }
}

/// A trimmed value, or `None` when it is blank.
fn given(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// A comma-separated list as the API takes it, blanks skipped.
fn push_list(qp: &mut Vec<(&'static str, String)>, key: &'static str, values: &[String]) {
    let list: Vec<&str> = values
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .collect();
    if !list.is_empty() {
        qp.push((key, list.join(",")));
    }
}

/// The company filter: at most one of `cik`, `ticker` and `market`.
fn push_company(
    qp: &mut Vec<(&'static str, String)>,
    cik: &Option<String>,
    ticker: &Option<String>,
    market: &Option<String>,
) -> Result<()> {
    let given_keys: Vec<(&'static str, &str)> =
        [("cik", cik), ("ticker", ticker), ("market", market)]
            .into_iter()
            .filter_map(|(k, v)| given(v).map(|v| (k, v)))
            .collect();
    if given_keys.len() > 1 {
        let names: Vec<&str> = given_keys.iter().map(|(k, _)| *k).collect();
        return Err(Error::InvalidParam(format!(
            "pass one of cik, ticker and market, not {}",
            names.join(" and ")
        )));
    }
    if let Some((k, v)) = given_keys.first() {
        qp.push((*k, v.to_string()));
    }
    Ok(())
}

fn push_window(
    qp: &mut Vec<(&'static str, String)>,
    start: &Option<Timestamp>,
    end: &Option<Timestamp>,
) {
    if let Some(s) = start {
        qp.push(("start", s.to_millis().to_string()));
    }
    if let Some(e) = end {
        qp.push(("end", e.to_millis().to_string()));
    }
}

/// Whether `a` has the form of an accession number: 10 digits, 2 digits and
/// 6 digits, separated by hyphens (`0001045810-26-000088`).
fn is_accession(a: &str) -> bool {
    let parts: Vec<&str> = a.split('-').collect();
    parts.len() == 3
        && parts
            .iter()
            .zip([10, 2, 6])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The `{accession}` path segment. Anything that is not an accession number
/// is refused with [`Error::InvalidParam`] before sending.
fn accession_segment(accession: &str) -> Result<String> {
    let a = accession.trim();
    if !is_accession(a) {
        return Err(Error::InvalidParam(
            "accession must be an SEC accession number, for example 0001045810-26-000088"
                .to_string(),
        ));
    }
    Ok(urlencoding::encode(a).into_owned())
}

/// Filters, window and page for [`SecFilingsResource::list`] and
/// [`SecFilingsResource::iterate`].
///
/// Pass at most one of `cik`, `ticker` and `market`. With a company and no
/// `start`, the company's filings come newest first and page back through
/// its whole history: each page reads at most the plan's per-request range
/// (1,460 days on paid plans) back from the cursor or `end`, never before
/// 1980-01-02, and `next_cursor` continues to the archive's start. A page can
/// hold fewer filings than `limit`, or none, while `has_more` is true: page
/// until `has_more` is false, never stop on a short or empty page
/// ([`SecFilingsResource::iterate`] does this). `end` alone with a company
/// pages back from `end`. Without a company the window defaults to the 30
/// days before `end`. An explicit `start` more than 1,460 days before `end`
/// is refused with HTTP 400 `historical_range_exceeded`
/// ([`crate::ErrorCode::HistoricalRangeExceeded`]), and its message says how
/// to page. To page, pass `next_cursor` back as `cursor` with the same
/// filters.
#[derive(Debug, Default, Clone)]
pub struct SecFilingsParams {
    /// The company's CIK, up to 10 digits, leading zeros allowed
    /// (`"1045810"` or `"0001045810"`).
    pub cik: Option<String>,
    /// A stock ticker as SEC lists it (`NVDA`), resolved to the company's
    /// CIK.
    pub ticker: Option<String>,
    /// A Hyperliquid market (`xyz:NVDA`, case-sensitive), resolved to its
    /// company through the curated company map. A market that is not a
    /// company (`xyz:CL` is crude oil) is refused with HTTP 404.
    pub market: Option<String>,
    /// Form types as SEC writes them (`8-K`, `10-Q`, `SC 13D/A`), up to 20,
    /// sent comma-separated. Empty, the default, means every form.
    pub form: Vec<String>,
    /// Form 8-K item codes (`2.02` for results), up to 20: filings carrying
    /// any of them. Empty, the default, means no item filter.
    pub items: Vec<String>,
    /// Earliest acceptance time. Default: 30 days before `end`; with a
    /// company and no `start`, newest first, paged back to 1980-01-02 through
    /// `next_cursor` (one window of up to 1,460 days per page).
    pub start: Option<Timestamp>,
    /// Latest acceptance time (default: now).
    pub end: Option<Timestamp>,
    /// The previous page's `next_cursor`, passed back unchanged with the same
    /// filters.
    pub cursor: Option<String>,
    /// Filings per page, 1 to 200 (default 50).
    pub limit: Option<i64>,
}

impl SecFilingsParams {
    /// The query without the cursor.
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        check_limit(self.limit, SEC_FILINGS_MAX_LIMIT, "SEC filings")?;
        let mut qp = vec![];
        push_company(&mut qp, &self.cik, &self.ticker, &self.market)?;
        push_list(&mut qp, "form", &self.form);
        push_list(&mut qp, "items", &self.items);
        push_window(&mut qp, &self.start, &self.end);
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// Filters, window and page for [`Hip3FilingsResource::list`] and
/// [`Hip3FilingsResource::iterate`].
///
/// Without `symbol` the window defaults to the 30 days before `end`. With
/// `symbol` and no `start`, the filings run from the first HIP-3 order book
/// (2026-02-16 16:57 UTC), newest first, paged the same way as a company's
/// filings: page until `has_more` is false, never stop on a short or empty
/// page. To page, pass `next_cursor` back as `cursor` with the same filters.
#[derive(Debug, Default, Clone)]
pub struct Hip3FilingsParams {
    /// A HIP-3 market (`xyz:NVDA`, case-sensitive): only its company's
    /// filings, and only this market's reaction.
    pub symbol: Option<String>,
    /// Form types as SEC writes them (`8-K`, `10-Q`), up to 20, sent
    /// comma-separated.
    pub form: Vec<String>,
    /// Form 8-K item codes (`2.02` for results), up to 20: filings carrying
    /// any of them.
    pub items: Vec<String>,
    /// Earliest acceptance time. Default: 30 days before `end`; with
    /// `symbol` and no `start`, newest first, paged back to the first HIP-3
    /// order book through `next_cursor`.
    pub start: Option<Timestamp>,
    /// Latest acceptance time (default: now).
    pub end: Option<Timestamp>,
    /// The previous page's `next_cursor`, passed back unchanged with the same
    /// filters.
    pub cursor: Option<String>,
    /// Filings per page, 1 to 200 (default 50).
    pub limit: Option<i64>,
}

impl Hip3FilingsParams {
    /// The query without the cursor.
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        check_limit(self.limit, SEC_FILINGS_MAX_LIMIT, "HIP-3 filings")?;
        let mut qp = vec![];
        if let Some(s) = given(&self.symbol) {
            qp.push(("symbol", s.to_string()));
        }
        push_list(&mut qp, "form", &self.form);
        push_list(&mut qp, "items", &self.items);
        push_window(&mut qp, &self.start, &self.end);
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// The company, concept and window for [`SecFactsResource::history`].
///
/// `concept` and one of `cik` and `ticker` are required.
#[derive(Debug, Default, Clone)]
pub struct SecFactsParams {
    /// The company's CIK, up to 10 digits, leading zeros allowed.
    pub cik: Option<String>,
    /// A stock ticker as SEC lists it (`NVDA`), resolved to the company's
    /// CIK.
    pub ticker: Option<String>,
    /// The XBRL concept (`Revenues`, `NetIncomeLoss`), optionally with its
    /// taxonomy (`us-gaap:NetIncomeLoss`). Required.
    pub concept: String,
    /// Only this unit (`USD`, `USD/shares`, `shares`).
    pub unit: Option<String>,
    /// Earliest period end; the UTC date counts.
    pub start: Option<Timestamp>,
    /// Latest period end; the UTC date counts.
    pub end: Option<Timestamp>,
    /// What was known at this time: only values from filings accepted by
    /// then, the latest per period: until a later filing restates or revises
    /// a value, the first-reported one; after it, the new one. Default: now.
    pub as_of: Option<Timestamp>,
}

impl SecFactsParams {
    /// Facts of `concept` (for example `us-gaap:NetIncomeLoss`); set `cik`
    /// or `ticker` too.
    pub fn new(concept: impl Into<String>) -> Self {
        Self {
            concept: concept.into(),
            ..Default::default()
        }
    }

    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        let concept = self.concept.trim();
        if concept.is_empty() {
            return Err(Error::InvalidParam(
                "concept is required (an XBRL concept such as NetIncomeLoss or us-gaap:Revenues)"
                    .to_string(),
            ));
        }
        if given(&self.cik).is_none() && given(&self.ticker).is_none() {
            return Err(Error::InvalidParam("cik or ticker is required".to_string()));
        }
        let mut qp = vec![];
        push_company(&mut qp, &self.cik, &self.ticker, &None)?;
        qp.push(("concept", concept.to_string()));
        if let Some(u) = given(&self.unit) {
            qp.push(("unit", u.to_string()));
        }
        push_window(&mut qp, &self.start, &self.end);
        if let Some(t) = &self.as_of {
            qp.push(("as_of", t.to_millis().to_string()));
        }
        Ok(qp)
    }
}

/// Format and page for [`SecFilingsResource::document`] and
/// [`SecFilingsResource::document_text`].
///
/// To page, pass `next_cursor` back as `cursor`, with the same `format`.
#[derive(Debug, Default, Clone)]
pub struct SecDocumentParams {
    /// [`SecDocumentFormat::Text`] (the API's default) or
    /// [`SecDocumentFormat::Original`].
    pub format: Option<SecDocumentFormat>,
    /// Characters of text per call, 1,000 to 1,000,000 (default 1,000,000).
    pub limit: Option<i64>,
    /// The previous page's `next_cursor`, passed back unchanged.
    pub cursor: Option<String>,
}

impl SecDocumentParams {
    /// The query without the cursor.
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        match self.limit {
            Some(l) if !(SEC_DOCUMENT_MIN_LIMIT..=SEC_DOCUMENT_MAX_LIMIT).contains(&l) => {
                return Err(Error::InvalidParam(format!(
                    "SEC document limit must be between {SEC_DOCUMENT_MIN_LIMIT} and {SEC_DOCUMENT_MAX_LIMIT} characters"
                )))
            }
            _ => {}
        }
        let mut qp = vec![];
        if let Some(f) = self.format {
            qp.push(("format", f.as_str().to_string()));
        }
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// The `{seq}` path segment.
fn seq_segment(seq: u32) -> Result<u32> {
    if seq == 0 {
        return Err(Error::InvalidParam(
            "seq must be a document sequence number from client.sec.filings.documents() (1 is the filing itself)"
                .to_string(),
        ));
    }
    Ok(seq)
}

/// Search and page for [`SecCompaniesResource::list`].
#[derive(Debug, Default, Clone)]
pub struct SecCompaniesParams {
    /// A CIK, a ticker or part of a company name (at most 100 characters).
    /// `None`, the default, lists the companies that have a Hyperliquid
    /// market.
    pub q: Option<String>,
    /// Companies, 1 to 100 (default 20).
    pub limit: Option<i64>,
}

impl SecCompaniesParams {
    fn query(&self) -> Result<Vec<(&'static str, String)>> {
        check_limit(self.limit, SEC_COMPANIES_MAX_LIMIT, "SEC companies")?;
        let mut qp = vec![];
        if let Some(q) = given(&self.q) {
            qp.push(("q", q.to_string()));
        }
        if let Some(l) = self.limit {
            qp.push(("limit", l.to_string()));
        }
        Ok(qp)
    }
}

/// `params` with `end` fixed to now when neither `end` nor a cursor is set,
/// so every page of a walk sends the same window.
fn pin_end(end: &mut Option<Timestamp>, cursor: &Option<String>) {
    if end.is_none() && cursor.is_none() {
        *end = Some(Timestamp::Millis(chrono::Utc::now().timestamp_millis()));
    }
}

/// SEC EDGAR filings and the text of their documents, as
/// `client.sec.filings`.
///
/// One item per filing with every filer, newest first by acceptance time
/// (to the second, UTC). For filings loaded from SEC's archive (everything
/// accepted before 2026-12-18 22:30 UTC), `observed_at` equals
/// `accepted_at` and does not mark when 0xArchive held it; filings the
/// nightly refresh adds carry the refresh time. For filings the live poll
/// catches, it is when 0xArchive first held them.
#[derive(Debug, Clone)]
pub struct SecFilingsResource {
    http: HttpClient,
}

impl SecFilingsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get one page of filings, newest first (`GET /v1/sec/filings`).
    ///
    /// A page can hold fewer filings than `limit`, or none, while `has_more`
    /// is true; keep paging until it is false. An unknown ticker, or a market
    /// that is not a company, is refused with HTTP 404
    /// ([`crate::ErrorCode::NotFound`]).
    pub async fn list(&self, params: SecFilingsParams) -> Result<CursorResponse<Vec<SecFiling>>> {
        let mut qp = params.query()?;
        if let Some(c) = &params.cursor {
            qp.push(("cursor", c.clone()));
        }
        self.http
            .get_with_cursor(&format!("{PREFIX}/filings"), &qp)
            .await
    }

    /// Walk the window's filings page by page, newest first, following
    /// `next_cursor`.
    ///
    /// When `end` is `None` it is fixed to the current time once, before the
    /// first request, and every page sends that same `end`. A `cursor` in
    /// `params` resumes from that page. The pager stops only when a page
    /// carries no `next_cursor` (`has_more` false), never on a short or empty
    /// page, so with a company and no `start` it walks the company's whole
    /// history.
    pub fn iterate(&self, mut params: SecFilingsParams) -> Result<CursorPages<SecFiling>> {
        pin_end(&mut params.end, &params.cursor);
        let qp = params.query()?;
        Ok(CursorPages::new(
            self.http.clone(),
            format!("{PREFIX}/filings"),
            qp,
            params.cursor,
        ))
    }

    /// Get one filing by accession number, with every filer
    /// (`GET /v1/sec/filings/{accession}`).
    ///
    /// A filing that is not held is refused with HTTP 404
    /// ([`crate::ErrorCode::NotFound`]).
    pub async fn get(&self, accession: &str) -> Result<SecFiling> {
        let a = accession_segment(accession)?;
        self.http.get(&format!("{PREFIX}/filings/{a}"), &[]).await
    }

    /// List every document of a filing by sequence
    /// (`GET /v1/sec/filings/{accession}/documents`): the filing itself
    /// (`seq` 1), its exhibits and attachments, each with whether its text is
    /// held, its length in characters and SEC's own copy (`url`).
    ///
    /// Text is held for HTML, XML and plain-text documents; attachments,
    /// raw XBRL and asset-level data are listed with `text_omitted` saying
    /// why. A filing whose text is not held yet is an empty list with
    /// `meta.notice` (and `meta.coverage_from` for a filing accepted before
    /// the text's current first date, `available_from` on the
    /// `sec_documents` row of `client.capabilities()`). New filings are
    /// usually readable within a minute of acceptance. An unknown accession number is refused with HTTP 404
    /// ([`crate::ErrorCode::NotFound`]). Not paged.
    pub async fn documents(&self, accession: &str) -> Result<MetaResponse<Vec<SecDocument>>> {
        let a = accession_segment(accession)?;
        self.http
            .get_with_cursor(&format!("{PREFIX}/filings/{a}/documents"), &[])
            .await
    }

    /// Get one page of a document's text
    /// (`GET /v1/sec/filings/{accession}/documents/{seq}`): up to `limit`
    /// characters, with `next_cursor` and `has_more` for the rest.
    ///
    /// [`SecDocumentFormat::Text`] (the default) takes the markup out;
    /// [`SecDocumentFormat::Original`] returns the document as filed. A
    /// document whose text is not held (an attachment, raw XBRL, asset-level
    /// data, an empty document) is refused with HTTP 404
    /// ([`crate::ErrorCode::NotFound`]), and the message names SEC's copy.
    pub async fn document(
        &self,
        accession: &str,
        seq: u32,
        params: SecDocumentParams,
    ) -> Result<CursorResponse<SecDocumentText>> {
        let a = accession_segment(accession)?;
        let seq = seq_segment(seq)?;
        let mut qp = params.query()?;
        if let Some(c) = &params.cursor {
            qp.push(("cursor", c.clone()));
        }
        self.http
            .get_with_cursor(&format!("{PREFIX}/filings/{a}/documents/{seq}"), &qp)
            .await
    }

    /// Read a document's whole text, following `next_cursor` from
    /// `params.cursor` (the start when `None`) until a page carries none.
    ///
    /// Returns the first page with `text` holding every page joined and
    /// `length` its length in characters. Each page is one call, so a long
    /// document read with a small `limit` costs one credit per page; the
    /// default `limit` (1,000,000 characters) reads most documents in one
    /// call.
    pub async fn document_text(
        &self,
        accession: &str,
        seq: u32,
        params: SecDocumentParams,
    ) -> Result<SecDocumentText> {
        let page = self.document(accession, seq, params.clone()).await?;
        let mut sent = params.cursor.clone();
        let mut next = page.next_cursor;
        let mut whole = page.data;
        while let Some(cursor) = next {
            if sent.as_deref() == Some(cursor.as_str()) {
                return Err(Error::Deserialize(format!(
                    "the API returned the cursor {cursor} for the request that sent it; \
                     stopping rather than requesting the same page again"
                )));
            }
            let more = self
                .document(
                    accession,
                    seq,
                    SecDocumentParams {
                        cursor: Some(cursor.clone()),
                        ..params.clone()
                    },
                )
                .await?;
            whole.text.push_str(&more.data.text);
            whole.length += more.data.length;
            sent = Some(cursor);
            next = more.next_cursor;
        }
        Ok(whole)
    }
}

/// Each company's reported XBRL values, as `client.sec.facts`.
#[derive(Debug, Clone)]
pub struct SecFactsResource {
    http: HttpClient,
}

impl SecFactsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get a company's reported values of one XBRL concept, one per period
    /// (taxonomy, unit, period start and end), as known at `as_of`
    /// (`GET /v1/sec/facts`).
    ///
    /// `first_value`, `first_accession` and `reports` on each row show
    /// whether a later filing restated or revised the period's value. Not
    /// paged: more than 20,000 reports in one call is refused with HTTP 400;
    /// pass `unit`, or narrow `start` and `end`. `meta.as_of` echoes `as_of`.
    pub async fn history(&self, params: SecFactsParams) -> Result<MetaResponse<Vec<SecFact>>> {
        let qp = params.query()?;
        self.http
            .get_with_cursor(&format!("{PREFIX}/facts"), &qp)
            .await
    }
}

/// SEC companies, as `client.sec.companies`.
#[derive(Debug, Clone)]
pub struct SecCompaniesResource {
    http: HttpClient,
}

impl SecCompaniesResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Find companies by CIK, ticker or part of the name, each with its
    /// tickers, exchanges and Hyperliquid markets (`GET /v1/sec/companies`).
    /// Without `q`, the companies that have a market.
    pub async fn list(&self, params: SecCompaniesParams) -> Result<MetaResponse<Vec<SecCompany>>> {
        let qp = params.query()?;
        self.http
            .get_with_cursor(&format!("{PREFIX}/companies"), &qp)
            .await
    }
}

/// SEC EDGAR filings and financial facts, as `client.sec`. Source: SEC
/// EDGAR. For information only; not investment advice.
///
/// Included with the Build, Pro, Scale and Enterprise plans; each call costs
/// 1 credit. On other plans the API answers HTTP 403 `forbidden`, and
/// [`Error::plan_required`] returns the plans that include the dataset.
///
/// ```no_run
/// # use oxarchive::{OxArchive, SecFactsParams, SecFilingsParams};
/// # async fn example() -> oxarchive::Result<()> {
/// # let client = OxArchive::new("key")?;
/// let page = client
///     .sec
///     .filings
///     .list(SecFilingsParams {
///         ticker: Some("NVDA".into()),
///         form: vec!["8-K".into()],
///         items: vec!["2.02".into()],
///         ..Default::default()
///     })
///     .await?;
/// for f in &page.data {
///     println!("{} {} {:?}", f.accession, f.form, f.accepted_at);
/// }
///
/// let facts = client
///     .sec
///     .facts
///     .history(SecFactsParams {
///         ticker: Some("NVDA".into()),
///         unit: Some("USD".into()),
///         as_of: Some("2016-11-22T21:00:00Z".into()),
///         ..SecFactsParams::new("us-gaap:NetIncomeLoss")
///     })
///     .await?;
/// for f in &facts.data {
///     println!("{} {} (first reported {})", f.period_end, f.value, f.first_value);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SecResource {
    /// Filings, one filing by accession number, and the text of a filing's
    /// documents.
    pub filings: SecFilingsResource,
    /// Each company's reported XBRL values, as known at any past time.
    pub facts: SecFactsResource,
    /// Companies by CIK, ticker or name, with their Hyperliquid markets.
    pub companies: SecCompaniesResource,
}

impl SecResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self {
            filings: SecFilingsResource::new(http.clone()),
            facts: SecFactsResource::new(http.clone()),
            companies: SecCompaniesResource::new(http),
        }
    }
}

/// SEC filings of companies with a HIP-3 market, each with every market of
/// the company and what each perp did after the filing, as
/// `client.hyperliquid.hip3.filings`.
///
/// A market's `reaction` is the HIP-3 order book's mid at acceptance and at
/// +5 minutes, +1 hour, +24 hours and the next 09:30 ET open, with the move
/// from acceptance. A price is `None` where the book had no mid within 15
/// minutes before the point, or the point has not passed yet; `reaction` is
/// `None` until the filing has been measured. Filings from the first HIP-3
/// order book (2026-02-16 16:57 UTC); earlier filings of these companies are
/// on `client.sec.filings`. Build and above; 1 credit per call. Reactions
/// are recorded order book data, for information only and not investment
/// advice.
#[derive(Debug, Clone)]
pub struct Hip3FilingsResource {
    http: HttpClient,
}

impl Hip3FilingsResource {
    pub(crate) fn new(http: HttpClient) -> Self {
        Self { http }
    }

    /// Get one page of filings, newest first
    /// (`GET /v1/hyperliquid/hip3/filings`).
    ///
    /// A page can hold fewer filings than `limit`, or none, while `has_more`
    /// is true; keep paging until it is false. A `start` before the first
    /// HIP-3 order book sets `meta.coverage_from` and `meta.notice`. A
    /// `symbol` that is not the market of a company is refused with HTTP 404
    /// ([`crate::ErrorCode::NotFound`]).
    pub async fn list(&self, params: Hip3FilingsParams) -> Result<CursorResponse<Vec<Hip3Filing>>> {
        let mut qp = params.query()?;
        if let Some(c) = &params.cursor {
            qp.push(("cursor", c.clone()));
        }
        self.http.get_with_cursor(HIP3_FILINGS_PATH, &qp).await
    }

    /// Walk the window's filings page by page, newest first, following
    /// `next_cursor`.
    ///
    /// When `end` is `None` it is fixed to the current time once, before the
    /// first request, and every page sends that same `end`. The pager stops
    /// only when a page carries no `next_cursor` (`has_more` false), never on
    /// a short or empty page.
    pub fn iterate(&self, mut params: Hip3FilingsParams) -> Result<CursorPages<Hip3Filing>> {
        pin_end(&mut params.end, &params.cursor);
        let qp = params.query()?;
        Ok(CursorPages::new(
            self.http.clone(),
            HIP3_FILINGS_PATH.to_string(),
            qp,
            params.cursor,
        ))
    }
}
