//! VHM's price API is one complete snapshot, including the sludge decision.
//! The ledger binds our material-wide acceptance and exact Current postimage
//! to that snapshot; a source URL or an empty acceptance alone proves nothing.

use rusqlite::{params, Connection, OptionalExtension as _, TransactionBehavior};

use super::{prices, traders, NewPrice, PriceRow, PublicDb};
use crate::StoreError;

const TRADER: &str = "nw-remscheid-vhm-hartmetall-ankauf";
const MATERIAL: &str = "hartmetall";
const API_URL: &str = "https://www.vhm-hartmetall.de/vhm-preise-aktuell.php";
const SLUDGE_REQUEST_CONDITIONS: &str = "Hartmetallschlamm: Preis nach Analyse";
const LEGACY_EXTRA: &str = r#"{"map_v":2,"published_at_basis":"page_stated"}"#;
const OWNER: &str = "vhm-hartmetall-v1";
const OWNED_EXTRA: &str =
    r#"{"map_v":2,"published_at_basis":"page_stated","snapshot_owner":"vhm-hartmetall-v1"}"#;

// Read-only public preimage supplied by the release owner. The 2026-12-05
// source evidence separately matches these five quotes and page date (research/
// vhm-live-proof-20261205-0220.log). Only first adoption binds the IDs from
// the 18 December public DB capture. Fresh catalogs may have different IDs.
const LEGACY_PAIR: (i64, i64) = (10408, 1376);
const LEGACY_OBSERVED: &str = "2026-12-08T11:53:27.393086204+00:00";
const LEGACY_PUBLISHED: &str = "2026-12-04";
const LEGACY_FIRST_POINTER: &str = "2026-12-04T23:04:55.719816551+00:00";
const LEGACY_LATER_POINTER: &str = "2026-12-05T05:10:36.774278939+00:00";
// (variant, exact source label, legacy range min/max, pointer time, price_id)
const GRADES: [(&str, &str, f64, f64, &str, i64); 5] = [
    (
        "Wendeschneidplatten",
        "Wendeschneidplatten",
        54.0,
        62.0,
        LEGACY_LATER_POINTER,
        187744,
    ),
    (
        "gemischt",
        "Hartmetall gemischt",
        52.5,
        60.5,
        LEGACY_LATER_POINTER,
        187745,
    ),
    (
        "VHM-Fräser & Bohrer",
        "VHM-Fräser & VHM-Bohrer",
        54.0,
        62.0,
        LEGACY_LATER_POINTER,
        187746,
    ),
    ("Widia", "Widia", 50.0, 58.0, LEGACY_FIRST_POINTER, 186370),
    (
        "Schlamm",
        "Hartmetallschlamm",
        32.0,
        40.0,
        LEGACY_FIRST_POINTER,
        186371,
    ),
];
const SLUDGE: usize = GRADES.len() - 1;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS vhm_hartmetall_snapshots (
    trader_id INTEGER NOT NULL REFERENCES traders(id),
    material_id INTEGER NOT NULL REFERENCES materials(id),
    observed_at TEXT NOT NULL,
    published_at TEXT NOT NULL,
    sludge_request INTEGER NOT NULL CHECK(sludge_request IN (0,1)),
    current_json TEXT NOT NULL,
    PRIMARY KEY (trader_id,material_id)
);
-- The pair already has an index. Keep the independent source/owner branch
-- small without requiring valid JSON on unrelated historical observations.
CREATE INDEX IF NOT EXISTS idx_prices_vhm_history_semantic_owner ON prices(id)
WHERE source_url='https://www.vhm-hartmetall.de/vhm-preise-aktuell.php'
   OR CASE WHEN json_valid(extra_json) THEN json_extract(json_patch('{}',extra_json),'$.snapshot_owner') END='vhm-hartmetall-v1';";

/// The API either quotes all five grades or explicitly prices sludge after analysis.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VhmSludge {
    Numeric,
    AfterAnalysis,
}

impl VhmSludge {
    fn conditions(self) -> &'static str {
        match self {
            Self::Numeric => "",
            Self::AfterAnalysis => SLUDGE_REQUEST_CONDITIONS,
        }
    }
}

/// One validated source grade. Prices are EUR/kg; `minimum` is present only
/// for a range whose upper bound is `price`.
#[derive(Clone, Copy)]
pub struct VhmQuote<'a> {
    pub variant: &'a str,
    pub label: &'a str,
    pub price: f64,
    pub minimum: Option<f64>,
}

/// Contact evidence from the same observation's Impressum.
#[derive(Clone, Copy)]
pub struct VhmContact<'a> {
    pub street: &'a str,
    pub postcode: &'a str,
    pub city: &'a str,
    pub phone: &'a str,
    pub email: &'a str,
}

pub struct VhmSnapshot<'a> {
    pub quotes: &'a [VhmQuote<'a>],
    pub sludge: VhmSludge,
    pub published_at: &'a str,
    pub observed_at: &'a str,
    pub contact: VhmContact<'a>,
}

fn reject(message: &'static str) -> StoreError {
    StoreError::Rejected(message)
}

fn timestamp(raw: &str) -> Result<String, StoreError> {
    super::hofmann_tin::utc_key(raw).map_err(|_| reject("invalid VHM observation time"))
}

fn valid_day(raw: &str) -> bool {
    chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .is_ok_and(|day| day.format("%Y-%m-%d").to_string() == raw && raw.len() == 10)
}

fn grade_index(variant: &str) -> Option<usize> {
    GRADES.iter().position(|(key, ..)| *key == variant)
}

fn valid_amount(price: f64, minimum: Option<f64>) -> bool {
    price.is_finite()
        && price > 0.0
        && minimum.is_none_or(|min| min.is_finite() && min > 0.0 && min < price)
}

fn valid_contact(info: VhmContact<'_>) -> bool {
    [
        info.street,
        info.postcode,
        info.city,
        info.phone,
        info.email,
    ]
    .iter()
    .all(|field| !field.trim().is_empty() && !field.chars().any(char::is_control))
        && info.postcode.len() == 5
        && info.postcode.bytes().all(|c| c.is_ascii_digit())
        && info.phone.bytes().any(|c| c.is_ascii_digit())
        && info
            .phone
            .bytes()
            .all(|c| c.is_ascii_digit() || b" +/().-".contains(&c))
        && info.email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain
                    .split_once('.')
                    .is_some_and(|(host, tld)| !host.is_empty() && !tld.is_empty())
                && !info.email.chars().any(char::is_whitespace)
        })
}

fn reserved(conn: &Connection, trader: i64, material: i64) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM vhm_hartmetall_snapshots WHERE trader_id=?1 AND material_id=?2)
             OR EXISTS(SELECT 1 FROM traders t, materials m
                       WHERE t.id=?1 AND m.id=?2 AND t.slug=?3 AND m.slug=?4)",
        params![trader, material, TRADER, MATERIAL],
        |r| r.get(0),
    )?)
}

fn marked_owned_on(conn: &Connection, extra_json: &str) -> Result<bool, StoreError> {
    prices::has_snapshot_owner(conn, extra_json, OWNER)
}

/// The API, the entire trader/material pair and the producer marker are
/// independently reserved. A moved price can lose both its old key and URL.
pub(super) fn guard_price_write_on(conn: &Connection, p: &NewPrice<'_>) -> Result<(), StoreError> {
    if p.source_url == API_URL
        || marked_owned_on(conn, p.extra_json)?
        || reserved(conn, p.trader_id, p.material_id)?
    {
        return Err(reject(
            "VHM price requires the atomic source snapshot contract",
        ));
    }
    // Generic dedupe can rewrite the referenced price itself. Check both
    // sides and all reverse references, not just the incoming key/URL.
    let conflict: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM current_prices c LEFT JOIN prices p ON p.id=c.price_id
         WHERE c.trader_id=?1 AND c.material_id=?2 AND c.variant=?3 AND
         (p.id IS NULL OR p.trader_id<>c.trader_id OR p.material_id<>c.material_id
          OR p.variant<>c.variant OR p.source_url=?4
          OR CASE WHEN json_valid(p.extra_json) THEN json_extract(json_patch('{}',p.extra_json),'$.snapshot_owner') END=?5
          OR (SELECT COUNT(*) FROM current_prices a WHERE a.price_id=c.price_id)<>1))",
        params![p.trader_id, p.material_id, p.variant, API_URL, OWNER],
        |r| r.get(0),
    )?;
    if conflict {
        return Err(reject("unsafe or reserved generic Current target"));
    }
    Ok(())
}

// Generic source snapshots may retire candidates independently of their
// incoming price keys. Reserve all retirements for the owned pair too.
pub(super) fn guard_price_retirement_on(
    conn: &Connection,
    candidate: &PriceRow,
) -> Result<(), StoreError> {
    if candidate.source_url == API_URL
        || marked_owned_on(conn, &candidate.extra_json)?
        || reserved(conn, candidate.trader_id, candidate.material_id)?
    {
        return Err(reject(
            "VHM price retirement requires the atomic source snapshot contract",
        ));
    }
    Ok(())
}

pub(super) fn guard_acceptance_write_on(
    conn: &Connection,
    trader: i64,
    material: i64,
) -> Result<(), StoreError> {
    if reserved(conn, trader, material)? {
        return Err(reject(
            "VHM acceptance requires the atomic source snapshot contract",
        ));
    }
    Ok(())
}

struct Current {
    price: PriceRow,
    updated_at: String,
    published: i64,
}

type Currents = [Option<Current>; GRADES.len()];

// A price can be identified by the pair, the API, or the producer marker
// independently. UNION lets SQLite use the pair and partial history indexes.
// json_patch resolves duplicate top-level keys last, matching serde_json's
// marker interpretation; json_extract on the raw JSON instead picks first.
const VHM_PRICE_IDS: &str = "
    SELECT id FROM prices WHERE trader_id=?1 AND material_id=?2
    UNION
    SELECT id FROM prices WHERE source_url=?3
       OR CASE WHEN json_valid(extra_json) THEN json_extract(json_patch('{}',extra_json),'$.snapshot_owner') END=?4";

// Preserve the raw publication flag too: PriceRow collapses all nonzero values.
type History = std::collections::HashMap<i64, (PriceRow, i64)>;

fn history_on(conn: &Connection, trader: i64, material: i64) -> Result<History, StoreError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT id,trader_id,material_id,variant,price,currency,unit,price_kind,
         price_min,price_max,confidence,source_type,published,source_url,
         observed_at,published_at,valid_from,valid_to,notes,extra_json,ingested_at
         FROM prices WHERE id IN ({VHM_PRICE_IDS})"
    ))?;
    let rows = stmt
        .query_map(params![trader, material, API_URL, OWNER], |r| {
            let price = prices::row_to_price(r)?;
            Ok((price.id, (price, r.get(12)?)))
        })?
        .collect::<Result<History, _>>()?;
    Ok(rows)
}

fn currents(conn: &Connection, trader: i64, material: i64) -> Result<Currents, StoreError> {
    // These are exact key collisions, regardless of who supplied the price.
    // A dangling pointer or a pointer to a different key is not absence.
    let mut stmt = conn.prepare(
        "SELECT p.id,p.trader_id,p.material_id,p.variant,p.price,p.currency,p.unit,p.price_kind,
         p.price_min,p.price_max,p.confidence,p.source_type,p.published,p.source_url,
         p.observed_at,p.published_at,p.valid_from,p.valid_to,p.notes,p.extra_json,p.ingested_at,
         c.updated_at
         FROM current_prices c LEFT JOIN prices p ON p.id=c.price_id AND p.trader_id=c.trader_id
           AND p.material_id=c.material_id AND p.variant=c.variant
         WHERE c.trader_id=?1 AND c.material_id=?2 AND c.variant=?3",
    )?;
    let mut rows = std::array::from_fn(|_| None);
    for (i, (variant, ..)) in GRADES.iter().enumerate() {
        rows[i] = stmt
            .query_row(params![trader, material, variant], |r| {
                Ok(Current {
                    price: prices::row_to_price(r)?,
                    updated_at: r.get(21)?,
                    published: r.get(12)?,
                })
            })
            .optional()?;
    }
    // Count reverse references globally: even a foreign-source price on the
    // owned pair must not be made Current elsewhere. Detached history is fine.
    let canonical_count = rows.iter().flatten().count() as i64;
    let target_count: i64 = conn.query_row(
        &format!("SELECT COUNT(*) FROM current_prices WHERE price_id IN ({VHM_PRICE_IDS})"),
        params![trader, material, API_URL, OWNER],
        |r| r.get(0),
    )?;
    if target_count != canonical_count {
        return Err(reject("unexpected VHM Current outside canonical keys"));
    }
    // Any extra key on the owned trader/material pair, including dangling or
    // foreign-source pointers, must fail closed rather than survive unseen.
    let pair_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM current_prices WHERE trader_id=?1 AND material_id=?2",
        params![trader, material],
        |r| r.get(0),
    )?;
    if pair_count != canonical_count {
        return Err(reject("unexpected VHM Current key on the owned material"));
    }
    Ok(rows)
}

impl Current {
    fn matches_source(&self, label: &str, at: &str, published: &str, extra: &str) -> bool {
        let p = &self.price;
        let quote_shape = match p.price_min {
            None => p.price_kind == "exact" && p.price_max.is_none() && p.confidence == Some(1.0),
            Some(_) => {
                p.price_kind == "range" && p.price_max == Some(p.price) && p.confidence == Some(0.5)
            }
        };
        self.published == 1
            && p.source_type == "haendler_angabe"
            && p.source_url == API_URL
            && p.currency == "EUR"
            && p.unit == "EUR/kg"
            && p.notes == label
            && p.valid_from.is_none()
            && p.valid_to.is_none()
            && p.observed_at == at
            && p.ingested_at == at
            && p.published_at.as_deref() == Some(published)
            && p.extra_json == extra
            && quote_shape
            && valid_amount(p.price, p.price_min)
    }

    fn fingerprint(&self) -> QuoteFingerprint {
        (self.price.id, self.price.price, self.price.price_min)
    }
}

type QuoteFingerprint = (i64, f64, Option<f64>);
type Acceptance = (i64, String, Option<String>, Option<String>, String, String);

fn acceptance(
    conn: &Connection,
    trader: i64,
    material: i64,
) -> Result<Option<Acceptance>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT accepts,conditions,valid_from,valid_to,observed_at,updated_at
         FROM trader_materials WHERE trader_id=?1 AND material_id=?2",
            params![trader, material],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?)
}

fn matching_acceptance(row: Option<&Acceptance>, conditions: &str, at: &str) -> bool {
    row.is_some_and(|(accepts, text, from, to, observed, updated)| {
        *accepts == 1
            && text == conditions
            && from.is_none()
            && to.is_none()
            && observed == at
            && updated == at
    })
}

#[derive(PartialEq, Eq)]
struct Control {
    observed: String,
    published: String,
    sludge: VhmSludge,
    current_json: String,
}

fn control_on(
    conn: &Connection,
    trader: i64,
    material: i64,
) -> Result<Option<Control>, StoreError> {
    let foreign_owner: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM article_acceptance_owners WHERE trader_id=?1 AND material_id=?2)",
        params![trader, material], |r| r.get(0),
    )?;
    if foreign_owner {
        return Err(reject("foreign VHM material acceptance owner"));
    }
    Ok(conn.query_row(
        "SELECT observed_at,published_at,sludge_request,current_json FROM vhm_hartmetall_snapshots
         WHERE trader_id=?1 AND material_id=?2",
        params![trader, material], |r| {
            Ok(Control {
                observed: r.get(0)?,
                published: r.get(1)?,
                sludge: match r.get::<_, i64>(2)? {
                    0 => VhmSludge::Numeric,
                    1 => VhmSludge::AfterAnalysis,
                    _ => return Err(rusqlite::Error::InvalidQuery),
                },
                current_json: r.get(3)?,
            })
        },
    ).optional()?)
}

fn fingerprint(quotes: [Option<QuoteFingerprint>; GRADES.len()]) -> String {
    serde_json::json!(quotes).to_string()
}

impl Control {
    fn matches(&self, current: &Currents, accepted: Option<&Acceptance>) -> bool {
        matching_acceptance(accepted, self.sludge.conditions(), &self.observed)
            && current.iter().enumerate().all(|(i, row)| match row {
                None => i == SLUDGE && self.sludge == VhmSludge::AfterAnalysis,
                Some(c) => {
                    (i != SLUDGE || self.sludge == VhmSludge::Numeric)
                        && c.updated_at == self.observed
                        && c.matches_source(
                            GRADES[i].1,
                            &self.observed,
                            &self.published,
                            OWNED_EXTRA,
                        )
                }
            })
            && self.current_json
                == fingerprint(std::array::from_fn(|i| {
                    current[i].as_ref().map(Current::fingerprint)
                }))
    }
}

fn matches_legacy(current: &Currents, accepted: Option<&Acceptance>) -> bool {
    // The old acceptance table has no producer column. Adopt only the paired,
    // captured unconditional acceptance and all five exact legacy Current rows.
    matching_acceptance(accepted, "", LEGACY_OBSERVED)
        && current
            .iter()
            .zip(GRADES)
            .all(|(row, (_, label, lo, hi, pointer_at, price_id))| {
                row.as_ref().is_some_and(|c| {
                    (c.price.trader_id, c.price.material_id) == LEGACY_PAIR
                        && c.price.id == price_id
                        && c.matches_source(label, LEGACY_OBSERVED, LEGACY_PUBLISHED, LEGACY_EXTRA)
                        && c.price.price == hi
                        && c.price.price_min == Some(lo)
                        && c.updated_at == pointer_at
                })
            })
}

fn changed_one(count: usize) -> Result<(), StoreError> {
    if count != 1 {
        return Err(reject("VHM snapshot write did not affect exactly one row"));
    }
    Ok(())
}

fn record_quote(
    conn: &Connection,
    trader: i64,
    material: i64,
    quote: VhmQuote<'_>,
    at: &str,
    published: &str,
    previous_owned: Option<&Current>,
) -> Result<i64, StoreError> {
    let id = if let Some(c) = previous_owned.filter(|c| {
        c.price.published_at.as_deref() == Some(published)
            && c.price.price == quote.price
            && c.price.price_min == quote.minimum
    }) {
        // Refresh only observation timestamps of an unchanged owned quote.
        changed_one(conn.execute(
            "UPDATE prices SET observed_at=?1,ingested_at=?1 WHERE id=?2",
            params![at, c.price.id],
        )?)?;
        c.price.id
    } else {
        let (kind, maximum, confidence) = if quote.minimum.is_some() {
            ("range", Some(quote.price), 0.5)
        } else {
            ("exact", None, 1.0)
        };
        let orphans_before = prices::orphan_current_rows(conn)?;
        changed_one(conn.execute(
            "INSERT INTO prices(trader_id,material_id,variant,price,currency,unit,price_kind,
             price_min,price_max,confidence,source_type,published,source_url,observed_at,
             published_at,notes,extra_json,ingested_at)
             VALUES(?1,?2,?3,?4,'EUR','EUR/kg',?5,?6,?7,?8,'haendler_angabe',1,?9,?10,?11,?12,?13,?10)",
            params![trader, material, quote.variant, quote.price, kind, quote.minimum, maximum,
                confidence, API_URL, at, published, quote.label, OWNED_EXTRA],
        )?)?;
        let id = conn.last_insert_rowid();
        prices::check_new_price_id_preserving_orphans(conn, &orphans_before, id)?;
        id
    };
    changed_one(conn.execute(
        "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
         VALUES(?1,?2,?3,?4,?5) ON CONFLICT(trader_id,material_id,variant) DO UPDATE SET
         price_id=excluded.price_id,updated_at=excluded.updated_at",
        params![trader, material, quote.variant, id, at],
    )?)?;
    Ok(id)
}

#[derive(Debug, PartialEq, Eq)]
struct ContactState {
    street: String,
    postcode: String,
    city: String,
    phone: String,
    email: String,
    website_status: String,
    website_checked_at: String,
    updated_at: String,
}

fn contact_state(conn: &Connection, trader: i64) -> Result<ContactState, StoreError> {
    Ok(conn.query_row(
        "SELECT street,postcode,city,phone,email,website_status,website_checked_at,updated_at
         FROM traders WHERE id=?1",
        [trader],
        |r| {
            Ok(ContactState {
                street: r.get(0)?,
                postcode: r.get(1)?,
                city: r.get(2)?,
                phone: r.get(3)?,
                email: r.get(4)?,
                website_status: r.get(5)?,
                website_checked_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        },
    )?)
}

// Preserve the regular Impressum policy (city fills only; don't rewrite pure
// formatting differences), but perform this VHM update inside the transaction.
// A newer or same-time independent trader update is deliberately preserved by
// skipping this contact write; either way the expected poststate is reread in
// the commit postcondition. Prices and acceptance never depend on contact.
fn record_contact(
    conn: &Connection,
    trader: i64,
    info: VhmContact<'_>,
    at: &str,
    before: ContactState,
) -> Result<ContactState, StoreError> {
    if contact_state(conn, trader)? != before {
        return Err(reject("VHM contact changed during snapshot"));
    }
    // Contact writers may store RFC 3339 offsets. Only a definitely older
    // timestamp (or an empty field) permits replacing independent evidence.
    let instant =
        chrono::DateTime::parse_from_rfc3339(at).map_err(|_| reject("invalid VHM contact time"))?;
    if [&before.website_checked_at, &before.updated_at]
        .into_iter()
        .any(|old| {
            !old.is_empty()
                && !chrono::DateTime::parse_from_rfc3339(old)
                    .is_ok_and(|previous| previous < instant)
        })
    {
        return Ok(before); // Do not rewind or race a newer/same-time trader update.
    }
    let choose = |field, new: &str, old: &str| {
        if traders::same_value(field, new, old) {
            old.to_owned()
        } else {
            new.to_owned()
        }
    };
    let expected = ContactState {
        street: choose("street", info.street, &before.street),
        postcode: choose("postcode", info.postcode, &before.postcode),
        city: if before.city.is_empty() {
            info.city.to_owned()
        } else {
            before.city
        },
        phone: choose("phone", info.phone, &before.phone),
        email: choose("email", info.email, &before.email),
        website_status: "aktiv".to_owned(),
        website_checked_at: at.to_owned(),
        updated_at: at.to_owned(),
    };
    changed_one(conn.execute(
        "UPDATE traders SET street=?1,postcode=?2,city=?3,phone=?4,email=?5,
         website_status='aktiv',website_checked_at=?6,updated_at=?6 WHERE id=?7",
        params![
            expected.street,
            expected.postcode,
            expected.city,
            expected.phone,
            expected.email,
            at,
            trader
        ],
    )?)?;
    Ok(expected)
}

impl PublicDb {
    /// Record the full VHM state or change nothing. Neither a legacy quote nor
    /// any non-current quote is refreshed. Absence of the sludge price only
    /// means retirement in a complete, explicitly qualified request snapshot.
    pub fn record_vhm_snapshot(&self, snapshot: &VhmSnapshot<'_>) -> Result<usize, StoreError> {
        let at = timestamp(snapshot.observed_at)?;
        let published = snapshot.published_at;
        if !valid_day(published) || published > &at[..10] || !valid_contact(snapshot.contact) {
            return Err(reject("invalid VHM source date or Impressum"));
        }
        let mut quotes = [None; GRADES.len()];
        for &quote in snapshot.quotes {
            let i = grade_index(quote.variant).ok_or_else(|| reject("unknown VHM variant"))?;
            if quote.label != GRADES[i].1
                || !valid_amount(quote.price, quote.minimum)
                || quotes[i].replace(quote).is_some()
            {
                return Err(reject("invalid or duplicate VHM quote"));
            }
        }
        if quotes[..SLUDGE].iter().any(Option::is_none)
            || quotes[SLUDGE].is_some() != (snapshot.sludge == VhmSludge::Numeric)
        {
            return Err(reject("incomplete VHM price/request snapshot"));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let trader = tx.query_row("SELECT id FROM traders WHERE slug=?1", [TRADER], |r| {
            r.get(0)
        })?;
        let material = tx.query_row(
            "SELECT id FROM materials WHERE slug=?1 AND unit='EUR/kg'",
            [MATERIAL],
            |r| r.get(0),
        )?;
        let before = currents(&tx, trader, material)?;
        let accepted = acceptance(&tx, trader, material)?;
        let previous = control_on(&tx, trader, material)?;
        if let Some(control) = &previous {
            if timestamp(&control.observed)? != control.observed
                || !valid_day(&control.published)
                || control.published.as_str() > &control.observed[..10]
                || !control.matches(&before, accepted.as_ref())
            {
                return Err(reject(
                    "VHM Current or acceptance changed outside owning snapshot",
                ));
            }
            if at < control.observed || published < control.published.as_str() {
                return Err(reject("out-of-order VHM snapshot"));
            }
            if at == control.observed {
                let same = published == control.published
                    && snapshot.sludge == control.sludge
                    && quotes
                        .iter()
                        .zip(&before)
                        .all(|(new, old)| match (new, old) {
                            (None, None) => true,
                            (Some(q), Some(c)) => {
                                q.price == c.price.price && q.minimum == c.price.price_min
                            }
                            _ => false,
                        });
                return if same {
                    Ok(0)
                } else {
                    Err(reject("conflicting same-time VHM snapshot"))
                };
            }
        } else if matches_legacy(&before, accepted.as_ref()) {
            if at <= timestamp(LEGACY_OBSERVED)? || published < LEGACY_PUBLISHED {
                return Err(reject("VHM snapshot predates captured legacy evidence"));
            }
        } else if accepted.is_some() || before.iter().any(Option::is_some) {
            return Err(reject("unreviewed or foreign VHM Current or acceptance"));
        }
        if previous.is_none() {
            // Legacy history may survive independently of Current. Never
            // adopt it as ownership evidence, but do not overtake newer API
            // evidence just because it has no pointer or ledger entry.
            let mut stmt = tx.prepare(
                "SELECT DISTINCT observed_at,ingested_at,published_at,extra_json FROM prices
                 WHERE trader_id=?1 AND material_id=?2 AND source_url=?3",
            )?;
            let mut rows = stmt.query(params![trader, material, API_URL])?;
            while let Some(row) = rows.next()? {
                let old_date: Option<String> = row.get(2)?;
                if timestamp(&row.get::<_, String>(0)?)? >= at
                    || timestamp(&row.get::<_, String>(1)?)? >= at
                    || old_date
                        .as_deref()
                        .is_some_and(|date| !valid_day(date) || date > published)
                    || row.get::<_, String>(3)? == OWNED_EXTRA
                {
                    return Err(reject("newer or untracked VHM price history"));
                }
            }
        }

        // Capture all relevant prices (including already detached history)
        // and the contact before any snapshot write can fire a trigger.
        let mut history_before = history_on(&tx, trader, material)?;
        let contact_before = contact_state(&tx, trader)?;
        let orphans_before = prices::orphan_current_rows(&tx)?;
        let mut written = [None; GRADES.len()];
        for (i, quote) in quotes.into_iter().enumerate() {
            if let Some(q) = quote {
                let old = if previous.is_some() {
                    before[i].as_ref()
                } else {
                    None
                };
                let id = record_quote(&tx, trader, material, q, &at, published, old)?;
                written[i] = Some((id, q.price, q.minimum));
            }
        }
        let retired = before[SLUDGE]
            .as_ref()
            .filter(|_| snapshot.sludge == VhmSludge::AfterAnalysis);
        if let Some(c) = retired {
            prices::retire_current_on(&tx, &c.price, &c.updated_at)?;
        }
        changed_one(tx.execute(
            "INSERT INTO trader_materials(trader_id,material_id,accepts,conditions,observed_at,updated_at)
             VALUES(?1,?2,1,?3,?4,?4) ON CONFLICT(trader_id,material_id) DO UPDATE SET
             conditions=excluded.conditions,observed_at=excluded.observed_at,updated_at=excluded.updated_at",
            params![trader, material, snapshot.sludge.conditions(), at],
        )?)?;
        let next = Control {
            observed: at,
            published: published.to_owned(),
            sludge: snapshot.sludge,
            current_json: fingerprint(written),
        };
        changed_one(tx.execute(
            "INSERT INTO vhm_hartmetall_snapshots(trader_id,material_id,observed_at,published_at,sludge_request,current_json)
             VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(trader_id,material_id) DO UPDATE SET
             observed_at=excluded.observed_at,published_at=excluded.published_at,
             sludge_request=excluded.sludge_request,current_json=excluded.current_json",
            params![trader, material, next.observed, next.published,
                next.sludge == VhmSludge::AfterAnalysis, next.current_json],
        )?)?;
        let contact = record_contact(
            &tx,
            trader,
            snapshot.contact,
            &next.observed,
            contact_before,
        )?;
        if control_on(&tx, trader, material)?.as_ref() != Some(&next)
            || !next.matches(
                &currents(&tx, trader, material)?,
                acceptance(&tx, trader, material)?.as_ref(),
            )
            || contact_state(&tx, trader)? != contact
        {
            return Err(reject("VHM snapshot postcondition failed"));
        }
        // The full Current postcondition binds the new quotes. Only a
        // same-grade, same-ID owned refresh can remove a preimage from the
        // comparison. Adoption, retirement and replacements leave history.
        let mut history_after = history_on(&tx, trader, material)?;
        for (i, quote) in written.iter().enumerate() {
            if let Some((id, _, _)) = quote {
                history_after.remove(id);
                if previous.is_some() && before[i].as_ref().is_some_and(|c| c.price.id == *id) {
                    history_before.remove(id);
                }
            }
        }
        if history_before != history_after {
            return Err(reject("VHM snapshot price history changed"));
        }
        prices::check_orphan_current_rows_unchanged(&tx, &orphans_before)?;
        tx.commit()?;
        Ok(usize::from(retired.is_some()))
    }
}

#[cfg(test)]
mod tests;
