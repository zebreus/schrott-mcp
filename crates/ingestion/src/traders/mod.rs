//! Trader price ingestion: one small handler per Händler.
//!
//! Scaling concept (deliberately boring, so it survives 500 handlers):
//! - Every handler is ONE file in `handlers/` with bespoke parsing for
//!   exactly what its page shows — only `fetch_text` (HTTP),
//!   `parse_eur` (German numbers) and `parse_de_date` (calendar
//!   validation) are shared. Units especially are per-handler: each page
//!   names kg/t differently, and a shared unit catalog would guess for
//!   pages it was never verified against. A handler is a slug, a
//!   [`Schedule`] and a `scrape` fn returning [`ScrapedPrice`]s
//!   with explicit per-label material mapping. Unknown labels are skipped
//!   loudly (counted in the step detail), never guessed.
//! - The [`scheduler`] runs what's due in ONE sequential loop: staggered
//!   6 h cadence per handler (hash offset, no thundering herd), optional
//!   [`Schedule::DailyAt`] times (Europe/Berlin) per trader, per-handler
//!   timeouts, failure isolation. Sequential = overlap-safe by
//!   construction; at ~seconds per handler the loop serves hundreds of
//!   traders inside one 6 h window. If it ever doesn't, shard the due
//!   list across tasks — the handler interface stays untouched.
//! - Writes go through [`record`] into `prices` with provenance
//!   (`source_type=haendler_angabe`, `published=true`, `source_url`,
//!   `published_at` when the page shows a date, or the German calendar day
//!   when a comparable price changes and the page states no date). The basis
//!   is recorded in `extra_json.published_at_basis`. `current_prices` follows
//!   automatically; history is append-only.

pub mod handlers;
mod pur_bonn;
#[cfg(test)]
mod pur_bonn_tests;
pub mod scheduler;
mod vhm_hartmetall;

use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;

use chrono::{DateTime, Utc};
use schrott_mcp_store::{InternalDb, PublicDb};

/// Mapping version stamped into every price row (`extra_json.map_v`).
/// Bump when handler mappings change so a future central re-map can tell
/// stale rows from current logic without SQL archaeology.
/// Exception: Suitner's dental correction retains its material/variant key;
/// old `exact` and new `approx` rows remain distinguishable by price kind.
/// Unverified dental labels are rejected, not remapped. The source-bound
/// date guard handles this transition without resetting other traders' versions.
// Audit 5 corrects material/grade mappings. Do not infer a publication date
// from a price difference against observations made with the old mappings.
pub const MAP_VERSION: u32 = 2;

/// Cross-category acceptance, asserted as domain fact (one entry per case,
/// documented where): sorts of the left material are additionally accepted
/// as the right material (e.g. RAM modules also go as mixed boards).
/// Applied at record time as *acceptance* (trader_materials) — never as
/// invented prices. Query-time expansion uses the same table.
pub const MATERIAL_FALLBACKS: &[(&str, &[&str])] = &[
    ("ram", &["platinen"]),
    ("kupfer-schwer", &["kupfer-gemischt"]),
    ("kupfer-leicht", &["kupfer-gemischt"]),
    ("kupfer-spaene", &["kupfer-gemischt"]),
    ("kupfer-verzinnt", &["kupfer-gemischt"]),
    ("kupfer-candy", &["kupfer-gemischt"]),
    ("kupfer-wicu", &["kupfer-gemischt"]),
    ("messing-leicht", &["messing"]),
    ("alu-felgen", &["aluminium-guss"]),
    ("alu-offset", &["aluminium-blech"]),
    ("stahlschrott-scheren", &["mischschrott"]),
    ("stahlschrott-shredder", &["mischschrott"]),
    ("eisenschrott-gussbruch", &["stahlschrott-scheren"]),
    ("edelstahl-v2a", &["edelstahl-gemischt"]),
    ("edelstahl-v4a", &["edelstahl-gemischt"]),
];

/// When a handler runs. `Every` staggers by slug hash; `DailyAt` fires at
/// fixed local times (e.g. a trader publishing morning prices).
#[derive(Debug, Clone)]
pub enum Schedule {
    Every { secs: u64 },
    DailyAt { times: Vec<(u8, u8)> },
}

impl Schedule {
    /// Default cadence: every 6 hours, staggered.
    pub fn every_6h() -> Self {
        Self::Every { secs: 6 * 3600 }
    }
}

/// One trader's pipeline: identity + schedule + scrape fn. The fn pointer
/// keeps handlers dyn-safe without an async-trait dependency; each handler
/// file owns its URL, selectors and material mapping.
pub struct Handler {
    /// `traders.slug` this handler writes prices for.
    pub slug: &'static str,
    /// Price page URL (also used for failure journaling).
    pub url: &'static str,
    pub schedule: Schedule,
    pub scrape: ScrapeFn,
}

pub type ScrapeFn = for<'a> fn(
    &'a reqwest::Client,
) -> Pin<
    Box<dyn Future<Output = Result<HandlerOutcome, super::IngestError>> + Send + 'a>,
>;

/// One parsed price point, ready to record.
#[derive(Debug, Clone)]
pub struct ScrapedPrice {
    /// `materials.slug` from the handler's explicit mapping table.
    pub material: &'static str,
    /// The trader's own sub-grade (`''` = standard grade). Two grades at
    /// different prices must never collapse into one material row.
    /// Static mappings borrow; identities parsed from page data own their text.
    pub variant: Cow<'static, str>,
    pub price: f64,
    pub currency: &'static str,
    pub unit: &'static str,
    /// One of `exact`, `upto`, `range`, `approx` (see [`PRICE_KINDS`]).
    pub price_kind: &'static str,
    pub price_min: Option<f64>,
    pub price_max: Option<f64>,
    /// 1.0 = exact list price, lower = vaguer ("bis zu", ranges).
    pub confidence: Option<f64>,
    /// Raw label from the page, always kept for traceability.
    pub label: String,
}

/// One explicit material acceptance (product lists or qualified price scope).
#[derive(Debug, Clone)]
pub struct ScrapedAcceptance {
    /// `materials.slug` from the handler's explicit mapping table.
    pub material: &'static str,
    /// Conditions as written ("nur blank", "ab 50 kg", "Späne").
    pub conditions: String,
    /// Raw label from the page, always kept for traceability.
    pub label: String,
}

/// Contact/address enrichment from website + Impressum. Empty = not found;
/// the importer only ever fills or upgrades, never blanks.
#[derive(Debug, Clone, Default)]
pub struct TraderInfo {
    pub street: String,
    pub postcode: String,
    pub city: String,
    pub phone: String,
    pub email: String,
}

impl TraderInfo {
    pub fn is_empty(&self) -> bool {
        self.street.is_empty()
            && self.postcode.is_empty()
            && self.city.is_empty()
            && self.phone.is_empty()
            && self.email.is_empty()
    }
}

/// Everything one scrape produced.

#[derive(Debug, Clone, Default)]
pub struct HandlerOutcome {
    pub prices: Vec<ScrapedPrice>,
    /// Opt out of automatic direct AND fallback acceptances derived from prices.
    /// Default false preserves legacy behavior. Explicit `acceptances` are always
    /// recorded normally; conditioned feeds must supply their own proven scope.
    pub skip_price_acceptances: bool,
    /// Explicit material acceptances, recorded regardless of price-derived
    /// acceptance policy. May qualify the same materials as `prices`.
    pub acceptances: Vec<ScrapedAcceptance>,
    /// Contact/address enrichment (Impressum + page).
    pub trader_info: TraderInfo,
    /// True when at least one HTTP fetch succeeded (marks website aktiv).
    pub website_alive: bool,
    /// Labels the handler saw but could not map (logged, counted, skipped).
    pub skipped_labels: Vec<String>,
    /// The price page URL (provenance for every observation).
    pub fetch_url: String,
    pub status_code: u16,
    pub byte_len: usize,
    /// Explicit page-stated date for the whole page (fallback for prices
    /// without their own date). If absent, `record()` may infer the German
    /// calendar date for a comparable price change; that basis is marked in
    /// `extra_json` and never replaces an explicit date.
    pub published_at: Option<String>,
}

/// GET a page; non-2xx is a `Parse` error carrying the status.
pub async fn fetch_text(
    client: &reqwest::Client,
    url: &str,
) -> Result<(u16, String), super::IngestError> {
    use super::IngestError;
    let res = client
        .get(url)
        .send()
        .await
        .map_err(|source| IngestError::Fetch {
            url: url.to_owned(),
            source,
        })?;
    let status = res.status().as_u16();
    if !res.status().is_success() {
        return Err(IngestError::Parse {
            url: url.to_owned(),
            detail: format!("HTTP {status}"),
        });
    }
    let body = res.text().await.map_err(|source| IngestError::Body {
        url: url.to_owned(),
        source,
    })?;
    Ok((status, body))
}

/// Parse the first German-formatted number ("9,80" → 9.8, "1.234,56" →
/// 1234.56, "0,170" → 0.17, "1.100" → 1100). Dots are thousands
/// separators when a comma is present — or when they group exactly three
/// digits ("1.100 €" is eleven hundred, not 1.1).
pub fn parse_eur(raw: &str) -> Option<f64> {
    let tok: String = raw
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    let tok = tok.trim_matches(['.', ',']);
    if tok.is_empty() || !tok.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let norm = if tok.contains(',') {
        tok.replace('.', "").replace(',', ".")
    } else if is_thousands_grouped(tok) {
        tok.replace('.', "")
    } else {
        tok.to_owned()
    };
    norm.parse().ok()
}

/// Normalize a printed phone number to the dialable domestic form the repo
/// stores ("+49 (0) 33452 49 37 30" → "033452 493730").
///
/// The printed international form carries the country code plus the
/// "Auslands-Null" in parentheses ("(0)"). That notation is **not dialable**:
/// the trunk zero is already part of the area code, so "+49 (0) …" cannot be
/// dialled from abroad. The stored value therefore drops the country code and
/// the "(0)", keeps the national trunk zero and separates area code and
/// subscriber with one space.
///
/// Invariants (each one covered by a test):
/// * **no digit is ever lost**: the result holds exactly the digits of the
///   input minus a country code, plus the trunk zero the domestic form needs;
/// * the function is **idempotent**: normalizing a normalized value changes
///   nothing;
/// * a **list** of numbers ("01788028550, 015775230613") is normalized number
///   by number and never merged into one.
///
/// A German area code has two to five digits after the trunk zero (040
/// Hamburg, 0441 Oldenburg, 033452 Neulewin). A printed number may split it
/// across groups ("4 41" = 441) and may separate area code and subscriber
/// with a slash ("39 292 / 20 90").
pub fn normalize_phone(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // The "Auslands-Null" is never a separator - it is removed before the
    // text is split into its parts.
    let trimmed = trimmed.replace("(0)", " ");
    // An extension ("-0", "– 12") is kept separate from the number.
    let (body, ext) = match split_extension(&trimmed) {
        Some((body, ext)) => (body, ext),
        None => (trimmed.clone(), String::new()),
    };
    // A list of numbers stays a list. Only the **first** number is
    // normalized; the rest of the text (a second number, a "(mobil …)"
    // note) is kept verbatim, so no digit of it can be lost or merged.
    for sep in [", ", " ("] {
        let Some(pos) = body.find(sep) else {
            continue;
        };
        // A parenthesized **area code** ("+49 (351) 2596973") is part of the
        // number, not an annotation.
        if sep == " (" && is_parenthesized_area_code(&body[pos..]) {
            continue;
        }
        let head = body[..pos].trim_end();
        let tail = &body[pos..];
        if head.is_empty() {
            return format!("{trimmed}{ext}");
        }
        return format!("{}{}{ext}", normalize_phone_one(head), tail);
    }
    // A spaced slash either separates two complete numbers ("0331 5858558 /
    // 0179 4855580") or belongs to one number ("39 292 / 20 90").
    if let Some(pos) = body.find(" / ") {
        let head = body[..pos].trim_end();
        let tail = body[pos + 3..].trim_start();
        let two_numbers = head.contains(' ') && tail.starts_with('0');
        if two_numbers {
            return format!("{}{}{ext}", normalize_phone_one(head), &body[pos..]);
        }
        // "39 292 / 20 90": everything before the slash is the area code.
        let mut area = digits_of(&cleaned(head));
        if !area.is_empty() && !area.starts_with('0') {
            area.insert(0, '0');
        }
        let rest = digits_of(tail);
        let number = if rest.is_empty() {
            area
        } else {
            format!("{area} {rest}")
        };
        return format!("{number}{ext}");
    }
    format!("{}{ext}", normalize_phone_one(&body))
}

/// Normalize a single printed number (no list, no annotation).
fn normalize_phone_one(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let (body, ext) = match split_extension(trimmed) {
        Some((body, ext)) => (body, ext),
        None => (trimmed.to_owned(), String::new()),
    };
    let area = normalize_area_code(&body);
    let rest = digits_after_area_code(&body);
    let number = if rest.is_empty() {
        area
    } else {
        format!("{area} {rest}")
    };
    format!("{number}{ext}")
}

/// The cleaned number text: the country code and the parenthesized forms are
/// removed, the digits stay.
fn cleaned(body: &str) -> String {
    let mut s = body.replace("(0049)", " ");
    s = s.replace("(+49)", " ");
    s = s.replace("(49)", " ");
    strip_country_code(&s)
}

/// The digit groups of a number text.
fn groups_of(body: &str) -> Vec<String> {
    cleaned(body)
        .split(|c: char| !c.is_ascii_digit())
        .filter(|g| !g.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The area code of a printed number: the country code is removed and the
/// trunk zero is added when the printed form omits it.
fn normalize_area_code(body: &str) -> String {
    let groups = groups_of(body);
    if groups.is_empty() {
        return body.trim().to_owned();
    }
    let count = area_group_count(&groups);
    let mut area = groups[..count].concat();
    if !area.starts_with('0') {
        area.insert(0, '0');
    }
    area
}

/// The subscriber digits of a printed number: everything after the area code.
fn digits_after_area_code(body: &str) -> String {
    let groups = groups_of(body);
    if groups.is_empty() {
        return String::new();
    }
    let count = area_group_count(&groups);
    groups[count..].concat()
}

/// How many leading groups form the area code.
///
/// A group that already carries the trunk zero is the area code on its own.
/// A single leading digit can be a split area code ("4 41" = 441) and is
/// therefore joined with the following group.
fn area_group_count(groups: &[String]) -> usize {
    if groups[0].starts_with('0') {
        return 1;
    }
    if groups[0].len() != 1 {
        return 1;
    }
    let mut count = 1;
    let mut len = groups[0].len();
    while len < 3 && count < groups.len() {
        len += groups[count].len();
        count += 1;
    }
    count
}

/// True for a parenthesized area code ("(351)", "(040)") - the German print
/// form of the area code with the trunk zero omitted. Such a parenthesis
/// belongs to the number, not to an annotation.
fn is_parenthesized_area_code(tail: &str) -> bool {
    let Some(rest) = tail.strip_prefix(" (") else {
        return false;
    };
    let Some(end) = rest.find(')') else {
        return false;
    };
    let content = &rest[..end];
    !content.is_empty() && content.len() <= 6 && content.chars().all(|c| c.is_ascii_digit())
}

/// All digits of a string, in order.
fn digits_of(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Split a trailing extension ("-0", "– 12") from a printed number.
fn split_extension(s: &str) -> Option<(String, String)> {
    let chars: Vec<char> = s.chars().collect();
    let mut i = chars.len();
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    let mut digits = 0;
    while i > 0 && chars[i - 1].is_ascii_digit() {
        i -= 1;
        digits += 1;
    }
    if digits == 0 || digits > 4 {
        return None;
    }
    // The separator before the extension must be a dash.
    let mut j = i;
    while j > 0 && chars[j - 1].is_whitespace() {
        j -= 1;
    }
    if j == 0 || !matches!(chars[j - 1], '-' | '\u{2013}' | '\u{2014}') {
        return None;
    }
    let body: String = chars[..j - 1].iter().collect();
    let ext_digits: String = chars[i..].iter().collect();
    Some((body.trim().to_owned(), format!("-{ext_digits}")))
}

/// Remove the country code from a printed number.
///
/// The code is removed when it is followed by a non-digit ("+49 (0) …") and
/// also in the compact form ("+4915251605977"), where the remaining digit
/// count still fits a German national number. A subscriber number that merely
/// starts with "49" keeps its digits.
fn strip_country_code(s: &str) -> String {
    let t = s.trim_start();
    for prefix in ["+49", "0049", "49"] {
        let Some(rest) = t.strip_prefix(prefix) else {
            continue;
        };
        let digits = rest.chars().filter(|c| c.is_ascii_digit()).count();
        if !rest.starts_with(|c: char| c.is_ascii_digit()) {
            return rest.to_owned();
        }
        // "4912345" is a subscriber number, "+49 15…" a country code.
        if (9..=12).contains(&digits) {
            return rest.to_owned();
        }
    }
    s.to_owned()
}

/// True for "1.100" / "12.345.678" (dot groups of exactly three digits).
/// "11.20" is a decimal point, not a thousands separator.
fn is_thousands_grouped(tok: &str) -> bool {
    let mut parts = tok.split('.');
    match parts.next() {
        Some(first)
            if (1..=3).contains(&first.len()) && first.chars().all(|c| c.is_ascii_digit()) =>
        {
            parts.all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
                && tok.contains('.')
        }
        _ => false,
    }
}

/// Parse a German calendar date (dd.mm.yyyy) to RFC 3339 UTC midnight.
pub fn parse_de_date(day: &str, month: &str, year: &str) -> Option<String> {
    let (d, m, y): (u32, u32, i32) = (day.parse().ok()?, month.parse().ok()?, year.parse().ok()?);
    chrono::NaiveDate::from_ymd_opt(y, m, d).map(|d| {
        chrono::NaiveDateTime::new(d, chrono::NaiveTime::MIN)
            .and_utc()
            .to_rfc3339()
    })
}

/// What one `record()` call produced. `accepted` counts resolved
/// material acceptances (info present), whether or not they changed rows.
#[derive(Debug, Clone, Default)]
pub struct RecordSummary {
    pub recorded: i64,
    pub accepted: usize,
    pub skipped: Vec<String>,
    pub canaries: Vec<String>,
}

/// Count thresholds use the last finished non-failed step. Zero results,
/// price write failures and individual price jumps need no step baseline.
pub const CANARY_MIN_BASELINE: i64 = 5;
/// Recorded count below this fraction of baseline → page lost rows.
pub const CANARY_DROP_RATIO: f64 = 0.5;
/// Recorded count above this multiple of baseline → duplication smell.
pub const CANARY_GROWTH_FACTOR: f64 = 3.0;
/// Single price moving by this factor (or its inverse) → decimal/unit smell.
pub const CANARY_JUMP_RATIO: f64 = 3.0;

/// Record one handler outcome: resolve ids, append observations.
/// Typed boundaries for MKM articles and Hofmann row dates without adding
/// optional fields to 130 unrelated legacy outcome constructors. Other
/// handlers, including MSG, retain their existing contracts unchanged.
#[derive(Debug)]
pub enum RecordOutcome {
    Observation(HandlerOutcome),
    MkmArticles(handlers::mkm_metals::overview::Snapshot),
    HofmannDated(handlers::hofmann_rastatt::DatedSnapshot),
}

impl RecordOutcome {
    pub fn observation(&self) -> &HandlerOutcome {
        match self {
            Self::Observation(outcome) => outcome,
            Self::MkmArticles(snapshot) => &snapshot.outcome,
            Self::HofmannDated(snapshot) => snapshot.observation(),
        }
    }

    /// Explicit row date where available; otherwise the legacy page date.
    pub fn price_published_at(&self, index: usize) -> Option<&str> {
        match self {
            Self::HofmannDated(snapshot) => snapshot.row_dates().get(index).map(String::as_str),
            _ => self.observation().published_at.as_deref(),
        }
    }
}

/// Preserve MKM article evidence and Hofmann row dates through scheduling;
/// other handlers, including MSG, keep their existing transport contracts.
pub async fn scrape_record_outcome(
    handler: &Handler,
    client: &reqwest::Client,
) -> Result<RecordOutcome, super::IngestError> {
    if handler.slug == handlers::mkm_metals::SLUG {
        return handlers::mkm_metals::scrape_articles(client)
            .await
            .map(RecordOutcome::MkmArticles);
    }
    if handler.slug == handlers::hofmann_rastatt::SLUG {
        return handlers::hofmann_rastatt::scrape_dated(client)
            .await
            .map(RecordOutcome::HofmannDated);
    }
    (handler.scrape)(client)
        .await
        .map(RecordOutcome::Observation)
}

pub async fn record_outcome(
    public: &PublicDb,
    internal: &InternalDb,
    handler_slug: &str,
    outcome: &RecordOutcome,
    now: &DateTime<Utc>,
) -> Result<RecordSummary, super::IngestError> {
    if let RecordOutcome::MkmArticles(snapshot) = outcome {
        if handler_slug != handlers::mkm_metals::SLUG {
            return Err(super::IngestError::Parse {
                url: snapshot.outcome.fetch_url.clone(),
                detail: "MKM typed snapshot under another trader".to_owned(),
            });
        }
        return handlers::mkm_metals::record_articles(public, snapshot, now);
    }
    if let RecordOutcome::HofmannDated(snapshot) = outcome {
        if handler_slug != handlers::hofmann_rastatt::SLUG {
            return Err(super::IngestError::Parse {
                url: snapshot.observation().fetch_url.clone(),
                detail: "Hofmann dated snapshot under another trader".to_owned(),
            });
        }
        return record_dated_observation(
            public,
            internal,
            handler_slug,
            snapshot.observation(),
            now,
            Some(snapshot),
        )
        .await;
    }
    record(public, internal, handler_slug, outcome.observation(), now).await
}

/// Record one legacy handler outcome: resolve ids, append observations.
/// Unknown materials are skipped loudly; an unknown trader slug fails the
/// whole step (misconfiguration, must be heard). Fetch journaling lives
/// in the scheduler so failed attempts are journaled too.
/// Returns (recorded, skipped, canary_notes).
#[allow(clippy::too_many_arguments)]
pub async fn record(
    public: &PublicDb,
    internal: &InternalDb,
    handler_slug: &str,
    outcome: &HandlerOutcome,
    now: &DateTime<Utc>,
) -> Result<RecordSummary, super::IngestError> {
    if outcome.fetch_url == handlers::pur_umwelt_bonn::URL
        && handler_slug != handlers::pur_umwelt_bonn::SLUG
    {
        return Err(super::IngestError::Parse {
            url: outcome.fetch_url.clone(),
            detail: "Bonn PUR tariff cannot be recorded under another trader".to_owned(),
        });
    }
    if handler_slug == handlers::pur_umwelt_bonn::SLUG {
        return pur_bonn::record_snapshot(public, outcome, now);
    }
    if handler_slug == handlers::vhm_hartmetall::SLUG {
        return vhm_hartmetall::record_snapshot(public, outcome, now);
    }
    if outcome.fetch_url == handlers::vhm_hartmetall::API_URL {
        return Err(super::IngestError::Parse {
            url: outcome.fetch_url.clone(),
            detail: "VHM API snapshot cannot be recorded under another trader".to_owned(),
        });
    }
    if handler_slug == handlers::mkm_metals::SLUG {
        return Err(super::IngestError::Parse {
            url: outcome.fetch_url.clone(),
            detail: "MKM recording requires complete typed article evidence".to_owned(),
        });
    }
    if handler_slug == handlers::hofmann_rastatt::SLUG {
        return Err(super::IngestError::Parse {
            url: outcome.fetch_url.clone(),
            detail: "Hofmann recording requires typed row publication dates".to_owned(),
        });
    }
    record_observation(public, internal, handler_slug, outcome, now).await
}

async fn record_observation(
    public: &PublicDb,
    internal: &InternalDb,
    handler_slug: &str,
    outcome: &HandlerOutcome,
    now: &DateTime<Utc>,
) -> Result<RecordSummary, super::IngestError> {
    record_dated_observation(public, internal, handler_slug, outcome, now, None).await
}

async fn record_dated_observation(
    public: &PublicDb,
    internal: &InternalDb,
    handler_slug: &str,
    outcome: &HandlerOutcome,
    now: &DateTime<Utc>,
    dated: Option<&handlers::hofmann_rastatt::DatedSnapshot>,
) -> Result<RecordSummary, super::IngestError> {
    let row_dates = dated.map(|snapshot| snapshot.row_dates());
    let ungraded_tin_present = dated.is_some_and(|snapshot| snapshot.ungraded_tin_present());
    // Validate the entire date transport before enrichment or price writes.
    if let Some(dates) = row_dates {
        if dates.len() != outcome.prices.len()
            || dates
                .iter()
                .any(|date| DateTime::parse_from_rfc3339(date).is_err())
        {
            return Err(super::IngestError::Parse {
                url: outcome.fetch_url.clone(),
                detail: "invalid or incomplete row publication dates".to_owned(),
            });
        }
    }
    let wahl_snapshot = handler_slug == handlers::wahl_co_zella_mehlis::SLUG;
    if wahl_snapshot {
        handlers::wahl_co_zella_mehlis::validate_snapshot(outcome)?;
    }
    // MSG and Wahl declare complete, fail-closed source snapshots. Other
    // handlers retain their observation-only semantics and write isolation.
    if handler_slug == handlers::msg_metallrecycling_gotha::SLUG {
        return handlers::msg_metallrecycling_gotha::record_snapshot(
            public, internal, outcome, now,
        );
    }
    use super::IngestError;
    let Some(trader_id) =
        public
            .find_trader_id(handler_slug)
            .map_err(|source| IngestError::Catalog {
                what: "trader",
                name: handler_slug.to_owned(),
                source,
            })?
    else {
        return Err(IngestError::Parse {
            url: outcome.fetch_url.clone(),
            detail: format!("unknown trader slug '{handler_slug}' — handler misconfigured"),
        });
    };
    let now_s = now.to_rfc3339();
    let wahl_legacy_rows = if wahl_snapshot {
        for p in &outcome.prices {
            if public
                .find_material_id(p.material)
                .map_err(|source| IngestError::Catalog {
                    what: "material",
                    name: p.material.to_owned(),
                    source,
                })?
                .is_none()
            {
                return Err(IngestError::Parse {
                    url: outcome.fetch_url.clone(),
                    detail: format!("Wahl-Katalogmaterial fehlt: {}", p.material),
                });
            }
        }
        wahl_legacy_cable_price_rows(public, trader_id)?
    } else {
        Vec::new()
    };
    // Validated source-row coexistence is a durable non-retirement decision,
    // even if neither tin row is numeric. Do not infer absence from prices.
    if handler_slug == handlers::hofmann_rastatt::SLUG
        && outcome.fetch_url == handlers::hofmann_rastatt::URL
        && dated.is_some_and(|snapshot| snapshot.both_tin_grades_present())
    {
        public
            .preserve_hofmann_tin_grades(trader_id, &now_s)
            .map_err(|source| IngestError::Catalog {
                what: "Hofmann tin coexistence",
                name: handler_slug.to_owned(),
                source,
            })?;
    }
    let baseline = internal.last_ok_step_items(handler_slug).unwrap_or(None);
    // Snapshot current prices BEFORE writing, for change inference and jump
    // detection.
    let mut before: std::collections::HashMap<(i64, String), schrott_mcp_store::PriceRow> =
        std::collections::HashMap::new();
    for p in &outcome.prices {
        if let Ok(Some(mid)) = public.find_material_id(p.material) {
            let key = (mid, p.variant.as_ref().to_owned());
            if !before.contains_key(&key) {
                if let Ok(Some(cur)) = public.current_price_for(trader_id, mid, p.variant.as_ref())
                {
                    before.insert(key, cur);
                }
            }
        }
    }
    let wahl_retired = if wahl_snapshot {
        Some(record_wahl_price_snapshot(
            public,
            trader_id,
            outcome,
            &now_s,
            &wahl_legacy_rows,
        )?)
    } else {
        None
    };
    let mut recorded = 0i64;
    let mut price_write_failures = 0;
    let mut skipped = outcome.skipped_labels.clone();
    let mut canaries: Vec<String> = Vec::new();
    for (index, p) in outcome.prices.iter().enumerate() {
        let Some(material_id) =
            public
                .find_material_id(p.material)
                .map_err(|source| IngestError::Catalog {
                    what: "material",
                    name: p.material.to_owned(),
                    source,
                })?
        else {
            skipped.push(format!("{} (unbekanntes Material)", p.label));
            continue;
        };
        // Normalize into the catalog unit (kg<->t); anything else stays
        // as quoted — conversions we cannot prove stay untouched.
        let (price, price_min, price_max, unit) = normalize_unit(
            public,
            material_id,
            p.price,
            p.price_min,
            p.price_max,
            p.unit,
        )?;
        let row_published_at = row_dates.map(|dates| dates[index].as_str());
        let explicit_published_at = row_published_at.or(outcome.published_at.as_deref());
        let inferred_published_at = if explicit_published_at.is_none()
            && before
                .get(&(material_id, p.variant.as_ref().to_owned()))
                .is_some_and(|previous| {
                    same_mapping_version(previous)
                        && !suitner_dental_reclassification(
                            handler_slug,
                            &outcome.fetch_url,
                            previous,
                            p,
                        )
                        && comparable_price_changed(
                            previous,
                            price,
                            p.currency,
                            &unit,
                            p.price_kind,
                            price_min,
                            price_max,
                        )
                }) {
            Some(german_calendar_date(now))
        } else {
            None
        };
        let published_at = explicit_published_at.or(inferred_published_at.as_deref());
        let mut extra = serde_json::json!({ "map_v": MAP_VERSION });
        if let Some(basis) = if row_published_at.is_some() {
            Some("row_stated")
        } else if explicit_published_at.is_some() {
            Some("page_stated")
        } else if inferred_published_at.is_some() {
            Some("observed_price_change")
        } else {
            None
        } {
            extra["published_at_basis"] = serde_json::json!(basis);
        }
        let extra_json = extra.to_string();
        let new_price = schrott_mcp_store::NewPrice {
            trader_id,
            material_id,
            variant: p.variant.as_ref(),
            price,
            currency: p.currency,
            unit: &unit,
            price_kind: p.price_kind,
            price_min,
            price_max,
            confidence: p.confidence,
            source_type: "haendler_angabe",
            published: true,
            source_url: &outcome.fetch_url,
            observed_at: &now_s,
            published_at,
            valid_from: None,
            valid_to: None,
            notes: &p.label,
            extra_json: &extra_json,
            ingested_at: &now_s,
        };
        // All typed Hofmann tin writes use the persistent cutover contract,
        // including old-key replays and explicit request-only coexistence.
        let result = if wahl_snapshot {
            // Wahl's complete snapshot was committed atomically above. Do not
            // pass its rows through the generic writer, which could mutate a
            // foreign current key before the snapshot collision guard runs.
            Ok(())
        } else if handler_slug == handlers::hofmann_rastatt::SLUG
            && row_dates.is_some()
            && outcome.fetch_url == handlers::hofmann_rastatt::URL
            && p.material == "zinn"
        {
            public
                .record_hofmann_tin_price(&new_price, ungraded_tin_present)
                .map(|_| ())
        } else {
            public.record_price(&new_price).map(|_| ())
        };
        match result {
            Ok(_) => {
                recorded += 1;
                // Jump canary against the pre-write snapshot (same
                // currency+unit only — anything else is not comparable).
                if let Some(previous) = before.get(&(material_id, p.variant.as_ref().to_owned())) {
                    if previous.currency == p.currency
                        && previous.unit == unit
                        && previous.price > 0.0
                    {
                        let ratio = price / previous.price;
                        if ratio >= CANARY_JUMP_RATIO || ratio <= 1.0 / CANARY_JUMP_RATIO {
                            canaries.push(format!(
                                "Preissprung {} ({}): {:.3} -> {:.3} {} (x{:.1})",
                                p.material, p.variant, previous.price, price, unit, ratio
                            ));
                        }
                    }
                }
                if !outcome.skip_price_acceptances {
                    // A published price proves acceptance of the material.
                    if let Err(e) = public.set_acceptance(
                        trader_id,
                        material_id,
                        true,
                        "",
                        None,
                        None,
                        &now_s,
                        &now_s,
                    ) {
                        tracing::warn!(
                            "ingestion: acceptance write failed for {handler_slug}: {e}"
                        );
                    }
                    // Cross-category acceptance (MATERIAL_FALLBACKS): asserted
                    // domain facts, recorded as acceptance with provenance —
                    // never as invented prices.
                    for (_, targets) in MATERIAL_FALLBACKS.iter().filter(|(m, _)| *m == p.material)
                    {
                        for target in targets.iter() {
                            let Ok(Some(fallback_id)) = public.find_material_id(target) else {
                                continue;
                            };
                            if let Err(e) = public.set_acceptance(
                                trader_id,
                                fallback_id,
                                true,
                                &format!("Annahme via {}-Ankauf", p.material),
                                None,
                                None,
                                &now_s,
                                &now_s,
                            ) {
                                tracing::warn!(
                                    "ingestion: fallback acceptance failed for {handler_slug}: {e}"
                                );
                            }
                        }
                    }
                }
            }
            Err(e) => {
                tracing::warn!("ingestion: price write failed for {handler_slug}: {e}");
                price_write_failures += 1;
                skipped.push(format!("{} (Schreibfehler)", p.label));
            }
        }
    }
    // A failed write can leave a stale Current even when the recorded count
    // matches the baseline. Unlike intentional label skips this warrants a warning.
    if price_write_failures > 0 {
        canaries.push(format!(
            "Schreibfehler bei {price_write_failures} von {} geparsten Preisen",
            outcome.prices.len()
        ));
    }
    if wahl_snapshot {
        if recorded as usize != outcome.prices.len() {
            return Err(IngestError::Parse {
                url: outcome.fetch_url.clone(),
                detail: format!(
                    "Wahl-Snapshot nicht vollständig geschrieben: {recorded}/{} Preise",
                    outcome.prices.len()
                ),
            });
        }
        tracing::info!(
            slug = handler_slug,
            retired = wahl_retired.unwrap_or_default(),
            "Wahl source snapshot reconciled"
        );
    }
    // Explicit material acceptances: resolve, write
    // only on change, count everything resolved.
    let mut accepted = 0usize;
    for a in &outcome.acceptances {
        let Some(material_id) =
            public
                .find_material_id(a.material)
                .map_err(|source| IngestError::Catalog {
                    what: "material",
                    name: a.material.to_owned(),
                    source,
                })?
        else {
            skipped.push(format!("{} (unbekanntes Material)", a.label));
            continue;
        };
        accepted += 1;
        let same = public
            .existing_acceptance(trader_id, material_id)
            .map_err(|source| IngestError::Catalog {
                what: "trader_materials",
                name: format!("{handler_slug}/{}", a.material),
                source,
            })?;
        if same != Some((true, a.conditions.clone())) {
            if let Err(e) = public.set_acceptance(
                trader_id,
                material_id,
                true,
                &a.conditions,
                None,
                None,
                &now_s,
                &now_s,
            ) {
                tracing::warn!("ingestion: acceptance write failed for {handler_slug}: {e}");
                skipped.push(format!("{} (Schreibfehler)", a.label));
            }
        }
    }
    // Contact/address enrichment (Impressum): applied on change, logged.
    if !outcome.trader_info.is_empty() {
        let info = &outcome.trader_info;
        match public.set_trader_info(
            handler_slug,
            &info.street,
            &info.postcode,
            &info.city,
            &info.phone,
            &info.email,
            outcome.website_alive,
            &now_s,
        ) {
            Ok(changed) if !changed.is_empty() => {
                tracing::info!(
                    slug = handler_slug,
                    "Kontaktdaten aktualisiert: {}",
                    changed.join(", ")
                );
            }
            Err(e) => {
                tracing::warn!("ingestion: contact update failed for {handler_slug}: {e}");
            }
            Ok(_) => {}
        }
    }
    // Count canaries against the last good run. Acceptance-only runs
    // (no prices attempted, but acceptances resolved) are normal operation,
    // not a signal: only a run yielding nothing at all trips the zero rule.
    if recorded == 0 && accepted == 0 {
        canaries.push(format!(
            "0 Preise und 0 Annahmen übernommen ({} Parses, {} Skips) — Seite prüfen",
            outcome.prices.len(),
            skipped.len()
        ));
    } else if !outcome.prices.is_empty() {
        if let Some(base) = baseline {
            if base >= CANARY_MIN_BASELINE {
                let base_f = base as f64;
                if (recorded as f64) < base_f * CANARY_DROP_RATIO {
                    canaries.push(format!(
                        "Einbruch: {recorded} statt {base} Preisen — Seite prüfen"
                    ));
                } else if (recorded as f64) > base_f * CANARY_GROWTH_FACTOR {
                    canaries.push(format!(
                        "Explosion: {recorded} statt {base} Preisen — Duplikate prüfen"
                    ));
                }
            }
        }
    }
    Ok(RecordSummary {
        recorded,
        accepted,
        skipped,
        canaries,
    })
}

fn wahl_legacy_cable_price_rows(
    public: &PublicDb,
    trader_id: i64,
) -> Result<Vec<schrott_mcp_store::PriceRow>, super::IngestError> {
    use super::IngestError;
    let source = handlers::wahl_co_zella_mehlis::URL;
    let catalog_error = |source| IngestError::Catalog {
        what: "Wahl legacy price",
        name: handlers::wahl_co_zella_mehlis::SLUG.to_owned(),
        source,
    };
    let cable_id = public
        .find_material_id("kabel-kupfer")
        .map_err(&catalog_error)?
        .ok_or_else(|| IngestError::Parse {
            url: source.to_owned(),
            detail: "Katalogmaterial kabel-kupfer fehlt".to_owned(),
        })?;
    let rows = public
        .current_prices_from(trader_id, source)
        .map_err(catalog_error)?;
    Ok(rows
        .into_iter()
        .filter(|row| {
            let Ok(extra) = serde_json::from_str::<serde_json::Value>(&row.extra_json) else {
                return false;
            };
            let compatible_owner = match extra.get("snapshot_owner") {
                None | Some(serde_json::Value::Null) => true,
                Some(serde_json::Value::String(owner)) => {
                    owner.is_empty() || owner == handlers::wahl_co_zella_mehlis::SNAPSHOT_OWNER
                }
                Some(_) => false,
            };
            compatible_owner
                && row.material_id == cable_id
                && row.variant.is_empty()
                && row.price_kind == "upto"
                && row.currency == "EUR"
                && row.unit == "EUR/kg"
                && row.price.is_finite()
                && row.price > 0.0
                && row.price_min.is_none()
                && row.price_max == Some(row.price)
                && row.source_type == "haendler_angabe"
                && row.published
                && row.notes.starts_with("Kabelpreis: bis zu ")
        })
        .collect())
}

fn record_wahl_price_snapshot(
    public: &PublicDb,
    trader_id: i64,
    outcome: &HandlerOutcome,
    now: &str,
    legacy_rows: &[schrott_mcp_store::PriceRow],
) -> Result<usize, super::IngestError> {
    use super::IngestError;

    struct Prepared {
        material_id: i64,
        variant: String,
        price: f64,
        unit: String,
        price_kind: &'static str,
        price_min: Option<f64>,
        price_max: Option<f64>,
        confidence: Option<f64>,
        label: String,
        extra_json: String,
    }

    let mut prepared = Vec::with_capacity(outcome.prices.len());
    for p in &outcome.prices {
        let material_id = public
            .find_material_id(p.material)
            .map_err(|source| IngestError::Catalog {
                what: "material",
                name: p.material.to_owned(),
                source,
            })?
            .ok_or_else(|| IngestError::Parse {
                url: outcome.fetch_url.clone(),
                detail: format!("Wahl-Katalogmaterial fehlt: {}", p.material),
            })?;
        let (price, price_min, price_max, unit) = normalize_unit(
            public,
            material_id,
            p.price,
            p.price_min,
            p.price_max,
            p.unit,
        )?;
        let mut extra = serde_json::json!({"map_v": MAP_VERSION, "snapshot_owner": handlers::wahl_co_zella_mehlis::SNAPSHOT_OWNER});
        extra["published_at_basis"] = serde_json::json!("page_stated");
        prepared.push(Prepared {
            material_id,
            variant: p.variant.to_string(),
            price,
            unit,
            price_kind: p.price_kind,
            price_min,
            price_max,
            confidence: p.confidence,
            label: p.label.clone(),
            extra_json: extra.to_string(),
        });
    }
    let published_at = outcome.published_at.as_deref();
    let prices: Vec<_> = prepared
        .iter()
        .map(|p| schrott_mcp_store::NewPrice {
            trader_id,
            material_id: p.material_id,
            variant: &p.variant,
            price: p.price,
            currency: "EUR",
            unit: &p.unit,
            price_kind: p.price_kind,
            price_min: p.price_min,
            price_max: p.price_max,
            confidence: p.confidence,
            source_type: "haendler_angabe",
            published: true,
            source_url: handlers::wahl_co_zella_mehlis::URL,
            observed_at: now,
            published_at,
            valid_from: None,
            valid_to: None,
            notes: &p.label,
            extra_json: &p.extra_json,
            ingested_at: now,
        })
        .collect();
    public
        .record_price_snapshot(
            &prices,
            legacy_rows,
            handlers::wahl_co_zella_mehlis::SNAPSHOT_OWNER,
        )
        .map_err(|source| IngestError::Catalog {
            what: "Wahl price snapshot",
            name: handlers::wahl_co_zella_mehlis::SLUG.to_owned(),
            source,
        })
}

fn same_mapping_version(previous: &schrott_mcp_store::PriceRow) -> bool {
    serde_json::from_str::<serde_json::Value>(&previous.extra_json)
        .ok()
        .and_then(|extra| extra.get("map_v").and_then(serde_json::Value::as_u64))
        == Some(u64::from(MAP_VERSION))
}

// Both observations share the Current key. Correcting our own grading of
// Suitner's average is not evidence that the trader published a new price.
fn suitner_dental_reclassification(
    handler_slug: &str,
    fetch_url: &str,
    previous: &schrott_mcp_store::PriceRow,
    quote: &ScrapedPrice,
) -> bool {
    use handlers::suitner;
    handler_slug == suitner::SLUG
        && fetch_url == suitner::URL
        && previous.source_url == suitner::URL
        && previous.source_type == "haendler_angabe"
        && previous.published
        && previous.price_kind == "exact"
        && quote.material == "zahngold"
        && quote.variant.is_empty()
        && quote.label == suitner::DENTAL_LABEL
        && quote.price_kind == "approx"
}

fn comparable_price_changed(
    previous: &schrott_mcp_store::PriceRow,
    price: f64,
    currency: &str,
    unit: &str,
    price_kind: &str,
    price_min: Option<f64>,
    price_max: Option<f64>,
) -> bool {
    previous.currency == currency
        && previous.unit == unit
        && (previous.price != price
            || previous.price_kind != price_kind
            || previous.price_min != price_min
            || previous.price_max != price_max)
}

/// Store a German calendar date as UTC midnight, matching `parse_de_date`'s
/// date-only representation rather than implying a time of publication.
fn german_calendar_date(now: &DateTime<Utc>) -> String {
    let date = now.with_timezone(&chrono_tz::Europe::Berlin).date_naive();
    date.and_time(chrono::NaiveTime::MIN).and_utc().to_rfc3339()
}

/// Convert a quoted price into the catalog unit when the conversion is
/// exact (kg<->t). Returns (price, min, max, unit-as-stored).
fn normalize_unit(
    public: &PublicDb,
    material_id: i64,
    price: f64,
    min: Option<f64>,
    max: Option<f64>,
    unit: &str,
) -> Result<(f64, Option<f64>, Option<f64>, String), super::IngestError> {
    let target = public
        .material_unit(material_id)
        .map_err(|source| super::IngestError::Catalog {
            what: "material",
            name: format!("unit of #{material_id}"),
            source,
        })?
        .unwrap_or_else(|| unit.to_owned());
    if target == unit {
        return Ok((price, min, max, target));
    }
    let factor = match (unit, target.as_str()) {
        ("EUR/kg", "EUR/t") => 1000.0,
        ("EUR/t", "EUR/kg") => 1.0 / 1000.0,
        _ => return Ok((price, min, max, unit.to_owned())),
    };
    Ok((
        price * factor,
        min.map(|v| v * factor),
        max.map(|v| v * factor),
        target,
    ))
}

#[cfg(test)]
mod tests {
    use super::{is_parenthesized_area_code, normalize_phone, parse_de_date, parse_eur};

    #[test]
    fn german_numbers() {
        assert_eq!(parse_eur("9,80"), Some(9.8));
        assert_eq!(parse_eur("0,170 €"), Some(0.17));
        assert_eq!(parse_eur("€ 100 x pro to"), Some(100.0));
        assert_eq!(parse_eur("bis zu € 10,80 erhalten"), Some(10.8));
        assert_eq!(parse_eur("1.234,56"), Some(1234.56));
        assert_eq!(parse_eur("11.20 €"), Some(11.2));
        assert_eq!(parse_eur("1.100 €"), Some(1100.0), "Tausenderpunkt");
        assert_eq!(parse_eur("12.345.678 €"), Some(12345678.0));
        assert_eq!(parse_eur("Preis auf Anfrage"), None);
        assert_eq!(parse_eur(""), None);
    }

    #[test]
    fn german_dates() {
        assert_eq!(
            parse_de_date("27", "09", "2026").as_deref(),
            Some("2026-09-27T00:00:00+00:00")
        );
        assert_eq!(parse_de_date("31", "02", "2026"), None);
    }

    /// Canary matrix: drop / growth / jump / zero, all through record().
    #[tokio::test]
    async fn canary_rules() {
        use super::{HandlerOutcome, ScrapedPrice};
        use schrott_mcp_store::{InternalDb, NewMaterial, NewTrader, PublicDb};
        async fn pronto() -> HandlerOutcome {
            HandlerOutcome {
                skip_price_acceptances: false,
                prices: (0..10)
                    .map(|i| ScrapedPrice {
                        material: "kupfer-millberry",
                        variant: (if i % 2 == 0 { "a" } else { "b" }).into(),
                        price: 9.8,
                        currency: "EUR",
                        unit: "EUR/kg",
                        price_kind: "exact",
                        price_min: None,
                        price_max: None,
                        confidence: Some(1.0),
                        label: format!("L{i}"),
                    })
                    .collect(),
                acceptances: vec![],
                trader_info: super::TraderInfo::default(),
                website_alive: false,
                skipped_labels: vec![],
                fetch_url: "https://example.test/".to_owned(),
                status_code: 200,
                byte_len: 10,
                published_at: None,
            }
        }
        let dir = crate::test_support::TempDbDir::new("canary");
        let public = PublicDb::open(dir.path()).expect("db");
        let internal = InternalDb::open(dir.path()).expect("internal");
        let now = chrono::Utc::now();
        let now_s = now.to_rfc3339();
        public
            .upsert_trader(&NewTrader {
                slug: "canary-test",
                name: "Canary",
                trader_type: "schrotthaendler",
                description: "",
                street: "",
                postcode: "",
                city: "T",
                state: "BE",
                country: "DE",
                lat: None,
                lon: None,
                phone: "",
                email: "",
                website: "",
                website_status: "unbekannt",
                website_checked_at: "",
                opening_hours: "",
                dropoff_json: "{}",
                pickup_json: "{}",
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: None,
                status: "aktiv",
                notes: "",
                extra_json: "{}",
                now: &now_s,
            })
            .expect("trader");
        public
            .upsert_material(&NewMaterial {
                slug: "kupfer-millberry",
                name_de: "Kupfer",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: &now_s,
            })
            .expect("material");
        // Baseline run: 10 recorded, then a good step with 10 items.
        let r = super::record(&public, &internal, "canary-test", &pronto().await, &now)
            .await
            .expect("run1");
        assert_eq!(
            (r.recorded, r.canaries.len()),
            (10, 0),
            "first run: no baseline yet"
        );
        let run = internal.create_run(&now_s).expect("run");
        let step = internal
            .create_step(run, "canary-test", &now_s)
            .expect("step");
        internal
            .finish_step(step, "ok", 10, "10 Preise übernommen", &now_s)
            .expect("close");
        // Same volume again: quiet.
        let r = super::record(&public, &internal, "canary-test", &pronto().await, &now)
            .await
            .expect("run2");
        assert_eq!((r.recorded, r.canaries.len()), (10, 0));
        // Two rejected writes produce one warning. A catalog miss is a skip,
        // not another write failure; the seven good writes still count.
        let mut partial = pronto().await;
        partial.prices[0].price_kind = "invalid";
        partial.prices[1].price_kind = "invalid";
        partial.prices[2].material = "unknown";
        let r = super::record(&public, &internal, "canary-test", &partial, &now)
            .await
            .expect("partial");
        assert_eq!((r.recorded, r.skipped.len()), (7, 3));
        assert_eq!(r.canaries, ["Schreibfehler bei 2 von 10 geparsten Preisen"]);
        // Collapse to 2: drop canary.
        let mut few = pronto().await;
        few.prices.truncate(2);
        let r = super::record(&public, &internal, "canary-test", &few, &now)
            .await
            .expect("run3");
        assert_eq!(r.canaries.len(), 1);
        assert!(r.canaries[0].contains("Einbruch"), "{:?}", r.canaries);
        // One price explodes 10x: jump canary, data still recorded.
        let mut jump = pronto().await;
        jump.prices[0].price = 98.0;
        let r = super::record(&public, &internal, "canary-test", &jump, &now)
            .await
            .expect("run4");
        assert_eq!(r.recorded, 10);
        assert!(
            r.canaries.iter().any(|c| c.contains("Preissprung")),
            "{:?}",
            r.canaries
        );
    }

    #[tokio::test]
    async fn wahl_complete_snapshots_retire_only_proven_legacy_and_owned_current() {
        use super::{HandlerOutcome, ScrapedPrice};
        use schrott_mcp_store::{InternalDb, NewMaterial, NewPrice, NewTrader, PublicDb};

        let n = super::handlers::wahl_co_zella_mehlis::SNAPSHOT_PRICE_COUNT as i32;

        fn outcome(variants: std::ops::Range<i32>) -> HandlerOutcome {
            HandlerOutcome {
                prices: variants
                    .map(|i| ScrapedPrice {
                        material: "kupfer-millberry",
                        variant: format!("grade-{i}").into(),
                        price: 9.0 + f64::from(i) / 100.0,
                        currency: "EUR",
                        unit: "EUR/kg",
                        price_kind: "approx",
                        price_min: None,
                        price_max: None,
                        confidence: Some(0.5),
                        label: format!("Millberry grade {i}"),
                    })
                    .collect(),
                fetch_url: super::handlers::wahl_co_zella_mehlis::URL.to_owned(),
                status_code: 200,
                published_at: Some("2026-10-21T14:44:01+00:00".to_owned()),
                ..HandlerOutcome::default()
            }
        }

        let dir = crate::test_support::TempDbDir::new("wahl-snapshot-retirement");
        let public = PublicDb::open(dir.path()).expect("public db");
        let internal = InternalDb::open(dir.path()).expect("internal db");
        let initial = "2026-10-21T03:30:55+00:00";
        let trader_id = public
            .upsert_trader(&NewTrader {
                slug: super::handlers::wahl_co_zella_mehlis::SLUG,
                name: "Wahl & Co.",
                trader_type: "schrotthaendler",
                description: "",
                street: "",
                postcode: "98544",
                city: "Zella-Mehlis",
                state: "TH",
                country: "DE",
                lat: None,
                lon: None,
                phone: "",
                email: "",
                website: "",
                website_status: "unbekannt",
                website_checked_at: "",
                opening_hours: "",
                dropoff_json: "{}",
                pickup_json: "{}",
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: None,
                status: "aktiv",
                notes: "",
                extra_json: "{}",
                now: initial,
            })
            .expect("trader");
        let copper_id = public
            .upsert_material(&NewMaterial {
                slug: "kupfer-millberry",
                name_de: "Kupfer Millberry",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial,
            })
            .expect("copper material");
        let cable_id = public
            .upsert_material(&NewMaterial {
                slug: "kabel-kupfer",
                name_de: "Kupferkabel",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial,
            })
            .expect("cable material");
        public
            .record_price(&NewPrice {
                trader_id,
                material_id: cable_id,
                variant: "",
                price: 5.0,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind: "upto",
                price_min: None,
                price_max: Some(5.0),
                confidence: Some(0.5),
                source_type: "haendler_angabe",
                published: true,
                source_url: super::handlers::wahl_co_zella_mehlis::URL,
                observed_at: initial,
                published_at: None,
                valid_from: None,
                valid_to: None,
                notes: "Kabelpreis: bis zu 5 €/kg – je nach Kupferanteil",
                extra_json: "{}",
                ingested_at: initial,
            })
            .expect("legacy cable quote");

        let now1 = chrono::DateTime::parse_from_rfc3339("2026-10-22T10:00:00+00:00")
            .unwrap()
            .with_timezone(&chrono::Utc);
        assert!(
            super::record(
                &public,
                &internal,
                super::handlers::wahl_co_zella_mehlis::SLUG,
                &outcome(0..n - 1),
                &now1,
            )
            .await
            .is_err(),
            "an incomplete snapshot cannot retire legacy Current"
        );
        assert!(public
            .current_price_for(trader_id, cable_id, "")
            .unwrap()
            .is_some());

        let first = outcome(0..n);
        let result = super::record(
            &public,
            &internal,
            super::handlers::wahl_co_zella_mehlis::SLUG,
            &first,
            &now1,
        )
        .await
        .expect("complete snapshot reconciles");
        assert_eq!(result.recorded, i64::from(n));
        assert!(public
            .current_price_for(trader_id, cable_id, "")
            .unwrap()
            .is_none());
        assert_eq!(
            public
                .price_history(trader_id, cable_id, "", 10)
                .unwrap()
                .len(),
            1,
            "retirement preserves the historical quote"
        );
        let managed = public
            .current_price_for(trader_id, copper_id, "grade-0")
            .unwrap()
            .expect("current snapshot row");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&managed.extra_json).unwrap()
                ["snapshot_owner"],
            super::handlers::wahl_co_zella_mehlis::SNAPSHOT_OWNER
        );

        let now2 = now1 + chrono::Duration::hours(1);
        super::record(
            &public,
            &internal,
            super::handlers::wahl_co_zella_mehlis::SLUG,
            &outcome(1..n + 1),
            &now2,
        )
        .await
        .expect("next snapshot reconciles owned Current");
        assert!(public
            .current_price_for(trader_id, copper_id, "grade-0")
            .unwrap()
            .is_none());
        assert_eq!(
            public
                .price_history(trader_id, copper_id, "grade-0", 10)
                .unwrap()
                .len(),
            1,
            "managed-key retirement preserves history too"
        );
    }

    #[tokio::test]
    async fn wahl_foreign_current_collision_blocks_all_snapshot_writes() {
        use super::{HandlerOutcome, ScrapedPrice};
        use schrott_mcp_store::{InternalDb, NewMaterial, NewPrice, NewTrader, PublicDb};

        let dir = crate::test_support::TempDbDir::new("wahl-foreign-current-collision");
        let public = PublicDb::open(dir.path()).expect("public db");
        let internal = InternalDb::open(dir.path()).expect("internal db");
        let initial = "2026-10-21T03:30:55+00:00";
        let trader_id = public
            .upsert_trader(&NewTrader {
                slug: super::handlers::wahl_co_zella_mehlis::SLUG,
                name: "Wahl & Co.",
                trader_type: "schrotthaendler",
                description: "",
                street: "",
                postcode: "98544",
                city: "Zella-Mehlis",
                state: "TH",
                country: "DE",
                lat: None,
                lon: None,
                phone: "",
                email: "",
                website: "",
                website_status: "unbekannt",
                website_checked_at: "",
                opening_hours: "",
                dropoff_json: "{}",
                pickup_json: "{}",
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: None,
                status: "aktiv",
                notes: "",
                extra_json: "{}",
                now: initial,
            })
            .expect("trader");
        let copper_id = public
            .upsert_material(&NewMaterial {
                slug: "kupfer-millberry",
                name_de: "Kupfer Millberry",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial,
            })
            .expect("copper material");
        let cable_id = public
            .upsert_material(&NewMaterial {
                slug: "kabel-kupfer",
                name_de: "Kupferkabel",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial,
            })
            .expect("cable material");
        public
            .record_price(&NewPrice {
                trader_id,
                material_id: copper_id,
                variant: "grade-0",
                price: 99.0,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind: "exact",
                price_min: None,
                price_max: None,
                confidence: Some(1.0),
                source_type: "haendler_angabe",
                published: true,
                source_url: "https://foreign.example/prices",
                observed_at: initial,
                published_at: None,
                valid_from: None,
                valid_to: None,
                notes: "foreign current price",
                extra_json: "{}",
                ingested_at: initial,
            })
            .expect("foreign current price");
        public
            .record_price(&NewPrice {
                trader_id,
                material_id: cable_id,
                variant: "",
                price: 5.0,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind: "upto",
                price_min: None,
                price_max: Some(5.0),
                confidence: Some(0.5),
                source_type: "haendler_angabe",
                published: true,
                source_url: super::handlers::wahl_co_zella_mehlis::URL,
                observed_at: initial,
                published_at: None,
                valid_from: None,
                valid_to: None,
                notes: "Kabelpreis: bis zu 5 €/kg – je nach Kupferanteil",
                extra_json: "{}",
                ingested_at: initial,
            })
            .expect("legacy cable price");

        let n = super::handlers::wahl_co_zella_mehlis::SNAPSHOT_PRICE_COUNT as i32;
        let prices = (0..n)
            .map(|i| ScrapedPrice {
                material: "kupfer-millberry",
                variant: format!("grade-{i}").into(),
                price: 9.0 + f64::from(i) / 100.0,
                currency: "EUR",
                unit: "EUR/kg",
                price_kind: "approx",
                price_min: None,
                price_max: None,
                confidence: Some(0.5),
                label: format!("Millberry grade {i}"),
            })
            .collect();
        let outcome = HandlerOutcome {
            prices,
            fetch_url: super::handlers::wahl_co_zella_mehlis::URL.to_owned(),
            status_code: 200,
            published_at: Some("2026-10-21T14:44:01+00:00".to_owned()),
            ..HandlerOutcome::default()
        };
        let now = chrono::DateTime::parse_from_rfc3339("2026-10-22T10:00:00+00:00")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let foreign_before = public
            .current_price_for(trader_id, copper_id, "grade-0")
            .unwrap()
            .expect("foreign baseline");

        assert!(super::record(
            &public,
            &internal,
            super::handlers::wahl_co_zella_mehlis::SLUG,
            &outcome,
            &now,
        )
        .await
        .is_err());

        let foreign_after = public
            .current_price_for(trader_id, copper_id, "grade-0")
            .unwrap()
            .expect("foreign current survives");
        assert_eq!(foreign_after.id, foreign_before.id);
        assert_eq!(foreign_after.source_url, foreign_before.source_url);
        assert_eq!(foreign_after.price, 99.0);
        assert!(public
            .current_price_for(trader_id, cable_id, "")
            .unwrap()
            .is_some());
        assert!(public
            .price_history(trader_id, copper_id, "grade-1", 10)
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn owned_and_borrowed_variants_keep_current_identity() {
        use std::borrow::Cow;

        use super::{HandlerOutcome, ScrapedPrice};
        use schrott_mcp_store::{InternalDb, NewMaterial, NewTrader, PublicDb};

        let dir = crate::test_support::TempDbDir::new("owned-variant");
        let public = PublicDb::open(dir.path()).expect("public db");
        let internal = InternalDb::open(dir.path()).expect("internal db");
        let initial_at = "2026-10-10T10:00:00+00:00";
        public
            .upsert_trader(&NewTrader {
                slug: "owned-variant-test",
                name: "Owned variant test",
                trader_type: "schrotthaendler",
                description: "",
                street: "",
                postcode: "",
                city: "Gotha",
                state: "TH",
                country: "DE",
                lat: None,
                lon: None,
                phone: "",
                email: "",
                website: "",
                website_status: "unbekannt",
                website_checked_at: "",
                opening_hours: "",
                dropoff_json: "{}",
                pickup_json: "{}",
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: None,
                status: "aktiv",
                notes: "",
                extra_json: "{}",
                now: initial_at,
            })
            .expect("trader");
        public
            .upsert_material(&NewMaterial {
                slug: "kupfer-gemischt",
                name_de: "Kupfer gemischt",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial_at,
            })
            .expect("material");
        let tid = public
            .find_trader_id("owned-variant-test")
            .unwrap()
            .unwrap();
        let mid = public.find_material_id("kupfer-gemischt").unwrap().unwrap();
        let row = |variant: Cow<'static, str>, price| ScrapedPrice {
            material: "kupfer-gemischt",
            label: variant.to_string(),
            variant,
            price,
            currency: "EUR",
            unit: "EUR/kg",
            price_kind: "exact",
            price_min: None,
            price_max: None,
            confidence: Some(1.0),
        };
        // Runtime input, not an interned/static grade or a hardcoded tier table.
        let dynamic = |quantity| Cow::Owned(format!("Späne / ab {quantity} kg"));
        let mut outcome = HandlerOutcome {
            prices: vec![
                row("".into(), 9.0),
                row("Schwer".into(), 9.0),
                row(dynamic(137), 9.0),
                row(dynamic(250), 9.0),
            ],
            fetch_url: "https://example.test/preise".to_owned(),
            ..HandlerOutcome::default()
        };
        assert!(matches!(outcome.prices[0].variant, Cow::Borrowed("")));
        assert!(matches!(outcome.prices[2].variant, Cow::Owned(_)));
        let first = chrono::DateTime::parse_from_rfc3339(initial_at)
            .unwrap()
            .with_timezone(&chrono::Utc);
        assert_eq!(
            super::record(&public, &internal, "owned-variant-test", &outcome, &first)
                .await
                .unwrap()
                .recorded,
            4
        );
        let current = |variant| {
            public
                .current_price_for(tid, mid, variant)
                .unwrap()
                .unwrap()
        };
        let ids: std::collections::HashSet<_> =
            ["", "Schwer", "Späne / ab 137 kg", "Späne / ab 250 kg"]
                .into_iter()
                .map(|variant| {
                    let price = current(variant);
                    assert_eq!(price.variant, variant);
                    assert_eq!(price.published_at, None);
                    price.id
                })
                .collect();
        assert_eq!(
            ids.len(),
            4,
            "equal prices with distinct variants must not collapse"
        );
        let original = current("Späne / ab 137 kg").id;
        // Borrowed and owned representations of the SAME text dedupe identically.
        outcome.prices = vec![row("Späne / ab 137 kg".into(), 9.0)];
        let second = first + chrono::Duration::hours(1);
        super::record(&public, &internal, "owned-variant-test", &outcome, &second)
            .await
            .unwrap();
        assert_eq!(current("Späne / ab 137 kg").id, original);
        assert_eq!(
            public
                .price_history(tid, mid, "Späne / ab 137 kg", 10)
                .unwrap()
                .len(),
            1
        );
        outcome.prices = vec![row(dynamic(137), 9.5)];
        let third = second + chrono::Duration::hours(1);
        super::record(&public, &internal, "owned-variant-test", &outcome, &third)
            .await
            .unwrap();
        let changed = current("Späne / ab 137 kg");
        assert_ne!(changed.id, original);
        assert_eq!(
            changed.published_at.as_deref(),
            Some("2026-10-10T00:00:00+00:00")
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&changed.extra_json).unwrap()
                ["published_at_basis"],
            "observed_price_change"
        );
        assert_eq!(current("Späne / ab 250 kg").price, 9.0);
        outcome.prices = vec![row(dynamic(137), 9.0)];
        let fourth = third + chrono::Duration::hours(1);
        super::record(&public, &internal, "owned-variant-test", &outcome, &fourth)
            .await
            .unwrap();
        drop(outcome);
        assert_eq!(
            public
                .price_history(tid, mid, "Späne / ab 137 kg", 10)
                .unwrap()
                .len(),
            3
        );
        assert_eq!(current("Späne / ab 137 kg").price, 9.0);
        assert_ne!(
            current("Späne / ab 137 kg").id,
            original,
            "A -> B -> A is a new history event"
        );
        let count = public
            .query_sql("SELECT COUNT(*) FROM current_prices")
            .unwrap();
        assert_eq!(count.rows[0][0], 4);
    }

    #[tokio::test]
    async fn published_date_is_inferred_only_for_comparable_price_changes() {
        use super::{HandlerOutcome, ScrapedPrice};
        use schrott_mcp_store::{InternalDb, NewMaterial, NewTrader, PublicDb};

        async fn record_price(
            public: &PublicDb,
            internal: &InternalDb,
            price: f64,
            published_at: Option<&str>,
            observed_at: &str,
        ) {
            let now = chrono::DateTime::parse_from_rfc3339(observed_at)
                .expect("valid timestamp")
                .with_timezone(&chrono::Utc);
            let outcome = HandlerOutcome {
                prices: vec![ScrapedPrice {
                    material: "kupfer-millberry",
                    variant: "".into(),
                    price,
                    currency: "EUR",
                    unit: "EUR/kg",
                    price_kind: "exact",
                    price_min: None,
                    price_max: None,
                    confidence: Some(1.0),
                    label: "Kupfer Millberry".to_owned(),
                }],
                fetch_url: "https://example.test/preise".to_owned(),
                published_at: published_at.map(str::to_owned),
                ..HandlerOutcome::default()
            };
            super::record(public, internal, "published-date-test", &outcome, &now)
                .await
                .expect("record prices");
        }

        let dir = crate::test_support::TempDbDir::new("published-date");
        let public = PublicDb::open(dir.path()).expect("public db");
        let internal = InternalDb::open(dir.path()).expect("internal db");
        let initial_at = "2026-10-03T10:00:00Z";
        public
            .upsert_trader(&NewTrader {
                slug: "published-date-test",
                name: "Published date test",
                trader_type: "schrotthaendler",
                description: "",
                street: "",
                postcode: "",
                city: "Berlin",
                state: "BE",
                country: "DE",
                lat: None,
                lon: None,
                phone: "",
                email: "",
                website: "",
                website_status: "unbekannt",
                website_checked_at: "",
                opening_hours: "",
                dropoff_json: "{}",
                pickup_json: "{}",
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: None,
                status: "aktiv",
                notes: "",
                extra_json: "{}",
                now: initial_at,
            })
            .expect("trader");
        public
            .upsert_material(&NewMaterial {
                slug: "kupfer-millberry",
                name_de: "Kupfer Millberry",
                category: "nichteisen",
                unit: "EUR/kg",
                description: "",
                updated_at: initial_at,
            })
            .expect("material");
        let trader_id = public
            .find_trader_id("published-date-test")
            .expect("lookup")
            .expect("trader id");
        let material_id = public
            .find_material_id("kupfer-millberry")
            .expect("lookup")
            .expect("material id");

        record_price(&public, &internal, 7.10, None, initial_at).await;
        assert_eq!(
            public
                .current_price_for(trader_id, material_id, "")
                .expect("current")
                .expect("price")
                .published_at,
            None,
            "a first observation has no inferred publication date"
        );

        record_price(&public, &internal, 7.10, None, "2026-10-03T12:00:00Z").await;
        assert_eq!(
            public
                .current_price_for(trader_id, material_id, "")
                .expect("current")
                .expect("price")
                .published_at,
            None,
            "an unchanged scrape does not get an inferred date"
        );

        let explicit_same_price_date = "2026-10-02T00:00:00+00:00";
        record_price(
            &public,
            &internal,
            7.10,
            Some(explicit_same_price_date),
            "2026-10-03T14:00:00Z",
        )
        .await;
        let explicitly_dated = public
            .current_price_for(trader_id, material_id, "")
            .expect("current")
            .expect("price");
        assert_eq!(
            explicitly_dated.published_at.as_deref(),
            Some(explicit_same_price_date),
            "a later explicit date enriches the unchanged current row"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&explicitly_dated.extra_json)
                .expect("provenance JSON")["published_at_basis"],
            "page_stated"
        );

        // 22:30 UTC is already the next calendar day in Germany.
        record_price(&public, &internal, 7.25, None, "2026-10-03T22:30:00Z").await;
        let changed = public
            .current_price_for(trader_id, material_id, "")
            .expect("current")
            .expect("price");
        assert_eq!(
            changed.published_at.as_deref(),
            Some("2026-10-04T00:00:00+00:00")
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&changed.extra_json)
                .expect("provenance JSON")["published_at_basis"],
            "observed_price_change"
        );

        record_price(&public, &internal, 7.25, None, "2026-10-04T12:00:00Z").await;
        let unchanged_after_change = public
            .current_price_for(trader_id, material_id, "")
            .expect("current")
            .expect("price");
        assert_eq!(
            unchanged_after_change.published_at.as_deref(),
            Some("2026-10-04T00:00:00+00:00"),
            "an unchanged follow-up keeps the prior inferred date"
        );
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&unchanged_after_change.extra_json)
                .expect("provenance JSON")["published_at_basis"],
            "observed_price_change"
        );

        let explicit_date = "2026-10-02T00:00:00+00:00";
        record_price(
            &public,
            &internal,
            7.50,
            Some(explicit_date),
            "2026-10-04T13:00:00Z",
        )
        .await;
        let explicit = public
            .current_price_for(trader_id, material_id, "")
            .expect("current")
            .expect("price");
        assert_eq!(explicit.published_at.as_deref(), Some(explicit_date));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&explicit.extra_json)
                .expect("provenance JSON")["published_at_basis"],
            "page_stated"
        );

        // Returning to a previously seen value is a new price-change event,
        // not a rewrite of the earlier observation row.
        record_price(&public, &internal, 7.25, None, "2026-10-05T08:00:00Z").await;
        let reverted = public
            .current_price_for(trader_id, material_id, "")
            .expect("current")
            .expect("price");
        assert_eq!(
            reverted.published_at.as_deref(),
            Some("2026-10-05T00:00:00+00:00")
        );
        let history = public
            .price_history(trader_id, material_id, "", 10)
            .expect("history");
        assert_eq!(
            history.len(),
            4,
            "reverted prices retain their own event row"
        );
        assert_ne!(history[0].id, history[2].id);
    }

    /// Corpus guard: the "Auslands-Null" is not dialable and must not appear
    /// in a stored number. A single domestic number must additionally keep
    /// every digit when it is normalized, so a scraper writing the same
    /// number does not fight the seed.
    #[test]
    fn dossier_phones_are_dialable_and_keep_their_digits() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dossiers");
        let mut checked = 0usize;
        for state in std::fs::read_dir(&root).expect("dossiers") {
            let state = state.expect("state dir").path();
            if !state.is_dir() {
                continue;
            }
            for entry in std::fs::read_dir(&state).expect("dossier dir") {
                let path = entry.expect("dossier").path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("dossier");
                let Some(front) = text.strip_prefix("---") else {
                    continue;
                };
                let Some((front, _)) = front.split_once("\n---") else {
                    continue;
                };
                let phone = front
                    .lines()
                    .find_map(|l| l.strip_prefix("phone: "))
                    .map(|v| v.trim().trim_matches('\'').to_owned())
                    .unwrap_or_default();
                if phone.is_empty() {
                    continue;
                }
                checked += 1;
                let slug = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
                assert!(
                    !phone.contains("(0)"),
                    "{slug}: ungueltige Auslands-Null in der Telefonnummer: {phone}"
                );
                let paren_is_area_code = phone
                    .find(" (")
                    .map(|p| is_parenthesized_area_code(&phone[p..]))
                    .unwrap_or(false);
                let is_multi_part = phone.contains(", ")
                    || phone.contains(" / ")
                    || phone.contains(',')
                    || (phone.contains(" (") && !paren_is_area_code);
                if !is_multi_part {
                    // Die Ziffernfolge muss erhalten bleiben: die Auslandsform
                    // verliert den Laendercode, die Inlandform gewinnt die
                    // Trunknull, wenn die gedruckte Form sie nicht mitbringt.
                    let printed = phone
                        .replace("(0049)", " ")
                        .replace("(+49)", " ")
                        .replace("(49)", " ")
                        .replace("(0)", " ");
                    let trimmed = printed.trim_start();
                    let without_country =
                        if trimmed.starts_with("+49") || trimmed.starts_with("0049") {
                            &trimmed[3..]
                        } else {
                            trimmed
                        };
                    let mut expected: String = without_country
                        .chars()
                        .filter(char::is_ascii_digit)
                        .collect();
                    if expected.is_empty() {
                        // Kein Ziffernwert (leer, "n. a.") - nichts zu pruefen.
                        continue;
                    }
                    // Die Inlandform traegt die Trunknull immer, wenn die
                    // gedruckte Form sie nicht mitbringt.
                    if !expected.starts_with('0') {
                        expected.insert(0, '0');
                    }
                    let actual: String = normalize_phone(&phone)
                        .chars()
                        .filter(char::is_ascii_digit)
                        .collect();
                    assert_eq!(
                        actual, expected,
                        "{slug}: Telefonnummer veraendert die Ziffernfolge: {phone}"
                    );
                }
            }
        }
        assert!(checked > 100, "keine Telefonnummern im Korpus gefunden");
    }

    #[test]
    fn normalize_phone_handles_a_parenthesized_area_code() {
        // Die deutsche Druckform "+49 (351) 2596973" - die Klammer gehoert
        // zur Vorwahl, nicht zu einer Anmerkung.
        assert_eq!(normalize_phone("+49 (351) 2596973"), "0351 2596973");
        assert_eq!(normalize_phone("+49 (40) 24 44 03"), "040 244403");
        assert_eq!(normalize_phone("+49 (341) 23 06 49 95"), "0341 23064995");
        assert_eq!(normalize_phone("+49 (4255) 9797859"), "04255 9797859");
        // Eine Anmerkung bleibt eine Anmerkung.
        assert_eq!(
            normalize_phone("03378 510500 (mobil 0160 99321166)"),
            "03378 510500 (mobil 0160 99321166)"
        );
    }

    #[test]
    fn normalize_phone_never_loses_a_digit() {
        // Kompakte internationale Form: der Laendercode muss auch ohne
        // Leerzeichen erkannt werden ("+4915251605977").
        assert_eq!(normalize_phone("+4915251605977"), "015251605977");
        assert_eq!(normalize_phone("+491635927189"), "01635927189");
        // Laendercode in Klammern.
        assert_eq!(normalize_phone("(0049) 371 262 36 04"), "0371 2623604");
        // Mehrfachnummern bleiben getrennt und behalten ihre Ziffern.
        assert_eq!(
            normalize_phone("01788028550, 015775230613"),
            "01788028550, 015775230613"
        );
        // Eine ungetrennte Nummer wird nicht auf die Vorwahl gekuerzt.
        assert_eq!(normalize_phone("+49 (0) 15259084206"), "015259084206");
    }

    #[test]
    fn normalize_phone_is_idempotent() {
        for raw in [
            "+49 (0) 33452 49 37 30",
            "+49 (0)6021/412323",
            "+49 (0) 4 41 / 92074 \u{2013} 0",
            "(0)30 784 76 46",
            "01788028550, 015775230613",
            "+4915251605977",
            "(0049) 371 262 36 04",
            "+49 - (0) 4164/ 87 99 368",
        ] {
            let once = normalize_phone(raw);
            assert_eq!(normalize_phone(&once), once, "nicht idempotent: {raw}");
        }
    }
}
