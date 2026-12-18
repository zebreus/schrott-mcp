//! Bounded PUR location/mapping correction, coupled to a complete Bonn snapshot.
//!
//! This is not a migration or production-repair command. Opening a database only
//! creates the ledger schema. An explicit, validated batch owns the transaction.
//! Hannover acceptance withdrawal means UNKNOWN (row absence), never rejection.
//! See research/pur-{location-owner,acceptance-provenance}-20261209.md for the
//! owner's bounded disposition and the historical coverage gaps.
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension as _, TransactionBehavior};
use serde_json::{json, Value};

use super::{prices::check_new_price_id, NewPrice, PublicDb};
use crate::error::StoreError;

const BONN: &str = "nw-bonn-pur-umwelt-p-u-richter";
const HANNOVER: &str = "ni-hannover-p-u-richter-umweltdienste-rheinland";
const URL: &str = "https://pur-umwelt.com/metallankauf";
const OLD_URL: &str = "https://www.pur-umwelt.com/schrottpreise/";
const EXTRA: &str = "{\"map_v\":2,\"published_at_basis\":\"page_stated\"}";
const HISTORICAL_AT: &str = "2026-12-08T21:13:30.566058965+00:00";
const RECAPTURED_AT: &str = "2026-12-09T03:16:39.003801808+00:00";
const REVIEWED_V3_AT: &str = "2026-12-09T09:19:55.610677740+00:00";
const REVIEWED_V4_AT: &str = "2026-12-09T15:22:55.445469146+00:00";
const REVIEWED_V5_AT: &str = "2026-12-09T21:25:51.358612688+00:00";
const REVIEWED_V6_AT: &str = "2026-12-17T23:22:39.930298563+00:00";
const REVIEWED_V7_AT: &str = "2026-12-18T05:26:32.853012100+00:00";
const BONN_AT: &str = "2026-12-05T15:36:12.410879310+00:00";

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS pur_bonn_cutovers (
    id INTEGER PRIMARY KEY CHECK(id=1),
    bonn_trader_id INTEGER NOT NULL REFERENCES traders(id),
    hannover_trader_id INTEGER REFERENCES traders(id),
    manifest_id TEXT NOT NULL,
    decided_at TEXT NOT NULL,
    disposition TEXT NOT NULL,
    preimage_json TEXT NOT NULL,
    latest_observed_at TEXT NOT NULL,
    latest_batch_json TEXT NOT NULL,
    current_state_json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS pur_bonn_price_corrections (
    price_id INTEGER PRIMARY KEY REFERENCES prices(id),
    cutover_id INTEGER NOT NULL REFERENCES pur_bonn_cutovers(id),
    correction_kind TEXT NOT NULL,
    reason TEXT NOT NULL,
    preimage_json TEXT NOT NULL
);";

const DISPOSITION: &str = "latest site-specific price-derived claim unsupported; \
    withdrawn to unknown, not false; no statement never previously accepted; \
    independent earlier evidence not found in bounded historical search, exclusivity not proved";

/// Counts describe the accepted complete batch and this transaction's retirements.
/// A repeated identical observation accepts 25 prices but changes no stored rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurBonnSnapshotResult {
    pub recorded_prices: usize,
    pub retired_hannover_prices: usize,
    pub retired_bonn_prices: usize,
    pub withdrawn_hannover_acceptances: usize,
}

fn rejected(message: &'static str) -> StoreError {
    StoreError::Rejected(message)
}

fn utc_key(raw: &str) -> Result<String, StoreError> {
    super::hofmann_tin::utc_key(raw).map_err(|_| rejected("invalid PUR UTC timestamp"))
}

/// Generic writers must not bypass the complete-snapshot contract, mutate old
/// observations through dedupe, or resurrect an obsolete branch/material key.
/// Apply before dedupe, on fresh DBs too, and for both historical source URLs.
/// Foreign evidence is not silently adopted: collisions with existing PUR
/// observations also require explicit review rather than generic deduplication.
pub(super) fn guard_write_on(conn: &Connection, p: &NewPrice<'_>) -> Result<(), StoreError> {
    let scoped: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM traders t WHERE t.id=?1 AND t.slug IN (?2,?3)
         AND (?4 IN (?5,?6) OR EXISTS(
             SELECT 1 FROM current_prices c JOIN prices old ON old.id=c.price_id
             WHERE c.trader_id=t.id AND c.material_id=?7 AND c.variant=?8
               AND old.source_url IN (?5,?6))))",
        params![
            p.trader_id,
            BONN,
            HANNOVER,
            p.source_url,
            URL,
            OLD_URL,
            p.material_id,
            p.variant
        ],
        |r| r.get(0),
    )?;
    if scoped {
        return Err(rejected(
            "PUR source requires the atomic Bonn snapshot contract",
        ));
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredBatchFingerprint {
    at: String,
    published: String,
    prices: Vec<(i64, f64, String)>,
    acceptances: Vec<(i64, String)>,
}

/// Validate the complete control shape BEFORE asking whether a material belongs
/// to it. Missing/broken metadata is not evidence that a PUR key is unprotected.
/// This checks structural integrity/catalog scope and chronology, not privileged
/// consistent forgery or cryptographic authenticity of SQLite contents.
fn validate_acceptance_scope_on(
    conn: &Connection,
    raw: &str,
    decided_at: &str,
    latest_observed_at: &str,
) -> Result<BTreeMap<i64, String>, StoreError> {
    let invalid = || rejected("invalid persisted PUR acceptance control metadata");
    // Serde structs also accept sequence representations; this fingerprint must
    // be an object. Typed deserialization then rejects missing/duplicate fields,
    // nulls, unknown fields, wrong scalar types and malformed tuple lengths.
    if !raw.trim_start().starts_with('{') {
        return Err(invalid());
    }
    let saved: StoredBatchFingerprint = serde_json::from_str(raw).map_err(|_| invalid())?;
    let decided = utc_key(decided_at)?;
    let latest = utc_key(latest_observed_at)?;
    let observed = utc_key(&saved.at)?;
    let published = utc_key(&saved.published)?;
    if decided > latest
        || observed != latest
        || published > observed
        || !published.ends_with("T00:00:00.000000000+00:00")
        || saved.prices.len() != 25
        || saved.acceptances.len() != 24
    {
        return Err(invalid());
    }
    let legacy = legacy_rows();
    let mut mappings: Vec<_> = legacy.hannover.iter().collect();
    mappings.sort_by(|a, b| (&a.2, &a.3).cmp(&(&b.2, &b.3)));
    let mut material_id = conn.prepare("SELECT id FROM materials WHERE slug=?1")?;
    let mut scope = BTreeMap::new();
    for (mapping, (id, price, note)) in mappings.iter().zip(&saved.prices) {
        let expected_id: i64 = material_id
            .query_row([mapping.2.as_str()], |r| r.get(0))
            .optional()?
            .ok_or_else(invalid)?;
        if *id != expected_id || !price.is_finite() || *price <= 0.0 || note.is_empty() {
            return Err(invalid());
        }
        scope.insert(expected_id, conditions(&mapping.2).to_owned());
    }
    for slug in ["stahlschrott-scheren", "edelstahl-gemischt"] {
        let id = material_id
            .query_row([slug], |r| r.get(0))
            .optional()?
            .ok_or_else(invalid)?;
        scope.insert(id, conditions(slug).to_owned());
    }
    let supplied: BTreeMap<_, _> = saved.acceptances.iter().cloned().collect();
    if scope.len() != 24 || supplied.len() != 24 || supplied != scope {
        return Err(invalid());
    }
    Ok(scope)
}

/// Run under the generic acceptance writer's IMMEDIATE transaction, before its
/// mutation. The persisted final map binds the 24 material IDs even on fresh
/// databases with different catalog IDs; no source URL is available on this API.
///
/// This is chronology protection, NOT provenance: a later timestamp cannot prove
/// independent site support. Genuinely newer evidence remains visible for owner
/// review, and the typed snapshot's exact-postimage guard refuses to erase it.
/// Observation time must advance but may predate the previous processing time.
/// The new processing time may equal, but not precede, the old processing time.
pub(super) fn guard_acceptance_write_on(
    conn: &Connection,
    trader: i64,
    material: i64,
    observed_at: &str,
    updated_at: &str,
) -> Result<(), StoreError> {
    let control: Option<(i64, String, String, String)> = conn
        .query_row(
            "SELECT bonn_trader_id,decided_at,latest_observed_at,latest_batch_json
             FROM pur_bonn_cutovers WHERE id=1 AND (?1=bonn_trader_id OR ?1=hannover_trader_id)",
            [trader],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((bonn, decided, latest, raw)) = control else {
        return Ok(());
    };
    let scope = validate_acceptance_scope_on(conn, &raw, &decided, &latest)?;
    if !scope.contains_key(&material) {
        return Ok(());
    }
    let boundary = if trader == bonn { latest } else { decided };
    let observed = utc_key(observed_at)?;
    let updated = utc_key(updated_at)?;
    if observed <= utc_key(&boundary)? || updated < observed {
        return Err(rejected(
            "PUR acceptance replay predates durable boundary or processing time",
        ));
    }
    let previous: Option<(String,String)> = conn.query_row(
        "SELECT observed_at,updated_at FROM trader_materials WHERE trader_id=?1 AND material_id=?2",
        params![trader,material], |r|Ok((r.get(0)?,r.get(1)?)),
    ).optional()?;
    if let Some((previous_observed, previous_updated)) = previous {
        if observed <= utc_key(&previous_observed)? || updated < utc_key(&previous_updated)? {
            return Err(rejected("PUR acceptance replay predates existing evidence"));
        }
    }
    Ok(())
}

// Keep SQL values and nulls, including every currently known column. A schema
// extension changes this full-row image and therefore fails closed until reviewed.
// Compare serialized images on subsequent runs: no lossy JSON f64 parse/reparse
// can change the exact SQLite REAL roundtrip in the persisted guard.
fn rows(conn: &Connection, sql: &str, trader: i64) -> Result<Vec<Value>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<_> = stmt.column_names().into_iter().map(str::to_owned).collect();
    let found = stmt
        .query_map([trader], |r| {
            let mut object = serde_json::Map::new();
            for (i, name) in names.iter().enumerate() {
                let value: rusqlite::types::Value = r.get(i)?;
                // The public query renderer intentionally renders blobs as
                // lossy text; exact correction evidence must never do so.
                if matches!(value, rusqlite::types::Value::Blob(_)) {
                    return Err(rusqlite::Error::InvalidColumnType(
                        i,
                        name.clone(),
                        rusqlite::types::Type::Blob,
                    ));
                }
                object.insert(name.clone(), super::sql_value_to_json(value));
            }
            Ok(Value::Object(object))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(found)
}

fn cutover(conn: &Connection) -> Result<Option<Value>, StoreError> {
    Ok(rows(conn, "SELECT * FROM pur_bonn_cutovers WHERE id=?1", 1)?.pop())
}

fn check_bonn_reverse_links(conn: &Connection, bonn: i64) -> Result<(), StoreError> {
    // population() proves the complete Bonn keys and price rows. Check the
    // other direction globally, including the two retained legacy grades.
    let shared: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM current_prices c JOIN current_prices other
         ON other.price_id=c.price_id AND other.rowid<>c.rowid WHERE c.trader_id=?1)",
        [bonn],
        |r| r.get(0),
    )?;
    if shared {
        return Err(rejected("PUR Current price has another reverse reference"));
    }
    Ok(())
}

fn changed_one(changed: usize) -> Result<(), StoreError> {
    if changed != 1 {
        return Err(rejected(
            "PUR snapshot write did not affect exactly one row",
        ));
    }
    Ok(())
}

fn branch(conn: &Connection, trader: Option<i64>) -> Result<Value, StoreError> {
    let Some(trader) = trader else {
        return Ok(Value::Null);
    };
    let current = rows(
        conn,
        "SELECT c.trader_id AS pointer_trader_id,c.material_id AS pointer_material_id,
         c.variant AS pointer_variant,c.price_id,c.updated_at AS pointer_updated_at,
         m.slug AS material_slug,p.* FROM current_prices c
         LEFT JOIN prices p ON p.id=c.price_id LEFT JOIN materials m ON m.id=c.material_id
         WHERE c.trader_id=?1 ORDER BY c.material_id,c.variant",
        trader,
    )?;
    let acceptances = rows(
        conn,
        "SELECT * FROM trader_materials WHERE trader_id=?1 ORDER BY material_id",
        trader,
    )?;
    let counts: (i64, i64, i64) = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM prices WHERE trader_id=?1),
                (SELECT COUNT(*) FROM article_acceptance_owners WHERE trader_id=?1),
                (SELECT COUNT(*) FROM source_article_snapshots WHERE trader_id=?1)",
        [trader],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    Ok(
        json!({"trader_id":trader,"current":current,"acceptances":acceptances,
        "price_count":counts.0,"article_owners":counts.1,"article_snapshots":counts.2}),
    )
}

fn population(conn: &Connection, bonn: i64, hannover: Option<i64>) -> Result<Value, StoreError> {
    Ok(json!({"bonn":branch(conn,Some(bonn))?,"hannover":branch(conn,hannover)?}))
}

fn empty_branch(b: &Value) -> bool {
    b.is_null()
        || (b["current"] == json!([])
            && b["acceptances"] == json!([])
            && b["price_count"] == 0
            && b["article_owners"] == 0
            && b["article_snapshots"] == 0)
}

#[derive(serde::Deserialize)]
struct Legacy {
    hannover: Vec<LegacyPrice>,
    bonn: Vec<LegacyPrice>,
}

// Exact decimal f64 roundtrip is stored as TEXT, not a JSON float parser input.
#[derive(serde::Deserialize)]
struct LegacyPrice(i64, i64, String, String, String, String, String, String);

fn legacy_rows() -> Legacy {
    serde_json::from_str(LEGACY_ROWS).expect("checked-in PUR manifest is valid")
}

fn expected_price(p: &LegacyPrice, trader: i64, observed: &str, published: &str) -> Value {
    json!({
        "pointer_trader_id":trader,"pointer_material_id":p.1,"pointer_variant":p.3,
        "price_id":p.0,"pointer_updated_at":p.7,"material_slug":p.2,
        "id":p.0,"trader_id":trader,"material_id":p.1,"variant":p.3,
        "price":p.4.parse::<f64>().expect("exact manifest float"),
        "currency":"EUR","unit":p.5,"price_kind":"exact","price_min":null,"price_max":null,
        "confidence":1.0,"source_type":"haendler_angabe","published":1,"source_url":URL,
        "observed_at":observed,"ingested_at":observed,"published_at":published,
        "valid_from":null,"valid_to":null,"notes":p.6,"extra_json":EXTRA
    })
}

fn acceptance(trader: i64, material: i64, conditions: &str, at: &str) -> Value {
    json!({"trader_id":trader,"material_id":material,"accepts":1,"conditions":conditions,
        "valid_from":null,"valid_to":null,"observed_at":at,"updated_at":at})
}

fn conditions(slug: &str) -> &'static str {
    match slug {
        "stahlschrott-scheren" => "Annahme via eisenschrott-gussbruch-Ankauf",
        "edelstahl-gemischt" => "Annahme via edelstahl-v2a-Ankauf",
        "kupfer-gemischt" => "Annahme via kupfer-spaene-Ankauf",
        _ => "",
    }
}

fn expected_legacy(legacy: &Legacy, at: &str) -> Value {
    let h_materials: BTreeMap<_, _> = legacy
        .hannover
        .iter()
        .map(|p| (p.1, p.2.as_str()))
        .chain([(2, "stahlschrott-scheren"), (544, "edelstahl-gemischt")])
        .collect();
    let h_acceptances: Vec<_> = h_materials
        .into_iter()
        .map(|(id, slug)| acceptance(1096, id, conditions(slug), at))
        .collect();
    let b_acceptances: Vec<_> = [
        2, 3, 4, 5, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 532, 544, 1376, 8000,
    ]
    .into_iter()
    .map(|id| {
        acceptance(
            1438,
            id,
            match id {
                2 => conditions("stahlschrott-scheren"),
                544 => conditions("edelstahl-gemischt"),
                _ => "",
            },
            if id == 14 {
                "2026-09-29T11:45:47.086321717+00:00"
            } else {
                BONN_AT
            },
        )
    })
    .collect();
    json!({
        "hannover":{"trader_id":1096,"price_count":25,"article_owners":0,"article_snapshots":0,
            "current":legacy.hannover.iter().map(|p| expected_price(p,1096,at,"2026-12-08T00:00:00+00:00")).collect::<Vec<_>>(),
            "acceptances":h_acceptances},
        "bonn":{"trader_id":1438,"price_count":91,"article_owners":0,"article_snapshots":0,
            "current":legacy.bonn.iter().map(|p| expected_price(p,1438,BONN_AT,"2026-11-23T00:00:00+00:00")).collect::<Vec<_>>(),
            "acceptances":b_acceptances}
    })
}

fn retained(p: &Value) -> bool {
    (p["material_slug"] == "eisenschrott-gussbruch" && p["variant"] == "Bremsscheiben")
        || (p["material_slug"] == "aluminium-blech" && p["variant"] == "Geschirr")
}

struct Batch {
    at: String,
    published: String,
    fingerprint: String,
}

fn validate_batch(
    conn: &Connection,
    prices: &[NewPrice<'_>],
    acceptances: &[(i64, String)],
    bonn: i64,
    legacy: &Legacy,
) -> Result<Batch, StoreError> {
    let first = prices.first().ok_or_else(|| rejected("empty PUR batch"))?;
    if prices.len() != 25 || acceptances.len() != 24 {
        return Err(rejected("incomplete PUR prices or final acceptances"));
    }
    let at = utc_key(first.observed_at)?;
    let published = utc_key(
        first
            .published_at
            .ok_or_else(|| rejected("missing PUR page date"))?,
    )?;
    if !published.ends_with("T00:00:00.000000000+00:00") || published > at {
        return Err(rejected("invalid or future PUR page date"));
    }
    let date = chrono::DateTime::parse_from_rfc3339(&published)
        .map_err(|_| rejected("invalid PUR page date"))?
        .format("%d.%m.%Y")
        .to_string();
    let mut materials = BTreeMap::new();
    let mut keys = BTreeSet::new();
    let mut fingerprints = BTreeMap::new();
    for p in prices {
        let slug: String = conn.query_row(
            "SELECT slug FROM materials WHERE id=?1",
            [p.material_id],
            |r| r.get(0),
        )?;
        let mapping = legacy
            .hannover
            .iter()
            .find(|m| m.2 == slug && m.3 == p.variant)
            .ok_or_else(|| rejected("unexpected PUR material or variant"))?;
        if !keys.insert((slug.clone(), p.variant))
            || p.trader_id != bonn
            || p.source_url != URL
            || p.source_type != "haendler_angabe"
            || !p.published
            || p.currency != "EUR"
            || p.unit != mapping.5
            || p.price_kind != "exact"
            || !p.price.is_finite()
            || p.price <= 0.0
            || p.confidence != Some(1.0)
            || p.price_min.is_some()
            || p.price_max.is_some()
            || p.valid_from.is_some()
            || p.valid_to.is_some()
            || p.extra_json != EXTRA
            || utc_key(p.observed_at)? != at
            || utc_key(p.ingested_at)? != at
            || p.published_at.map(utc_key).transpose()?.as_ref() != Some(&published)
        {
            return Err(rejected("invalid PUR price contract"));
        }
        let label = mapping
            .6
            .rsplit_once(" (")
            .expect("manifest source label")
            .0;
        let prefix = format!("{label} (");
        let raw: f64 = p
            .notes
            .strip_prefix(&prefix)
            .and_then(|s| s.split_once(" EUR/t"))
            .and_then(|(raw, _)| raw.parse().ok())
            .ok_or_else(|| rejected("invalid PUR source note"))?;
        let normalized = if p.unit == "EUR/t" { raw } else { raw / 1000.0 };
        let conversion = if p.unit == "EUR/t" {
            String::new()
        } else {
            format!(" = {:.2} EUR/kg", p.price)
        };
        if !raw.is_finite()
            || raw <= 0.0
            || normalized.to_bits() != p.price.to_bits()
            || p.notes != format!("{label} ({raw:.3} EUR/t{conversion}; Stand {date})")
        {
            return Err(rejected("PUR note, amount, unit or page date mismatch"));
        }
        materials.insert(slug.clone(), p.material_id);
        // All batch fields not fixed by validation, in deterministic key order.
        fingerprints.insert((slug, p.variant), json!([p.material_id, p.price, p.notes]));
    }
    for slug in ["stahlschrott-scheren", "edelstahl-gemischt"] {
        let id = conn.query_row("SELECT id FROM materials WHERE slug=?1", [slug], |r| {
            r.get(0)
        })?;
        materials.insert(slug.into(), id);
    }
    let expected: BTreeMap<_, _> = materials
        .iter()
        .map(|(slug, id)| (*id, conditions(slug).to_owned()))
        .collect();
    let supplied: BTreeMap<_, _> = acceptances.iter().cloned().collect();
    if expected != supplied || supplied.len() != acceptances.len() {
        return Err(rejected("wrong PUR final material-acceptance map"));
    }
    let fingerprint = json!({"at":at,"published":published,
        "prices":fingerprints.into_values().collect::<Vec<_>>(),
        "acceptances":supplied.into_iter().collect::<Vec<_>>()})
    .to_string();
    Ok(Batch {
        at,
        published,
        fingerprint,
    })
}

fn insert_price(conn: &Connection, p: &NewPrice<'_>) -> Result<i64, StoreError> {
    // Deliberately never call generic dedupe: even unchanged first-run values
    // must create new observations, leaving every original field/ID untouched.
    let changed = conn.execute(
        "INSERT INTO prices(trader_id,material_id,variant,price,currency,unit,price_kind,
         price_min,price_max,confidence,source_type,published,source_url,observed_at,
         published_at,valid_from,valid_to,notes,extra_json,ingested_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20)",
        params![
            p.trader_id,
            p.material_id,
            p.variant,
            p.price,
            p.currency,
            p.unit,
            p.price_kind,
            p.price_min,
            p.price_max,
            p.confidence,
            p.source_type,
            i64::from(p.published),
            p.source_url,
            p.observed_at,
            p.published_at,
            p.valid_from,
            p.valid_to,
            p.notes,
            p.extra_json,
            p.ingested_at
        ],
    )?;
    if changed != 1 {
        return Err(rejected("PUR price INSERT did not affect exactly one row"));
    }
    let id = conn.last_insert_rowid();
    check_new_price_id(conn, id)?;
    changed_one(conn.execute(
        "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
         VALUES(?1,?2,?3,?4,?5) ON CONFLICT(trader_id,material_id,variant) DO UPDATE SET
         price_id=excluded.price_id,updated_at=excluded.updated_at",
        params![p.trader_id, p.material_id, p.variant, id, p.ingested_at],
    )?)?;
    Ok(id)
}

// population() covers only Bonn/Hannover. Even an exact saved postimage does
// not prove that no outside trader's Current also uses this observation.
fn check_refresh_current(conn: &Connection, p: &NewPrice<'_>, id: i64) -> Result<(), StoreError> {
    let exclusive: bool = conn.query_row(
        "SELECT COUNT(*)=1 AND COUNT(*) FILTER (
             WHERE trader_id=?2 AND material_id=?3 AND variant=?4)=1
         FROM current_prices WHERE price_id=?1",
        params![id, p.trader_id, p.material_id, p.variant],
        |r| r.get(0),
    )?;
    if !exclusive {
        return Err(rejected("PUR refresh requires a single matching Current"));
    }
    Ok(())
}

fn retire(conn: &Connection, row: &Value) -> Result<(), StoreError> {
    let changed = conn.execute(
        "DELETE FROM current_prices WHERE trader_id=?1 AND material_id=?2 AND variant=?3
         AND price_id=?4 AND updated_at=?5",
        params![
            row["pointer_trader_id"].as_i64(),
            row["pointer_material_id"].as_i64(),
            row["pointer_variant"].as_str(),
            row["price_id"].as_i64(),
            row["pointer_updated_at"].as_str()
        ],
    )?;
    if changed != 1 {
        return Err(rejected("PUR pointer changed during transaction"));
    }
    Ok(())
}

fn annotate_correction(
    conn: &Connection,
    row: &Value,
    kind: &str,
    reason: &str,
) -> Result<(), StoreError> {
    changed_one(conn.execute(
        "INSERT INTO pur_bonn_price_corrections(price_id,cutover_id,correction_kind,reason,preimage_json)
         VALUES(?1,1,?2,?3,?4)",
        params![row["price_id"].as_i64(),kind,reason,row.to_string()])?)
}

impl PublicDb {
    /// Atomically record all 25 Bonn prices and the final 24-key acceptance map.
    /// The first invocation accepts only a complete pinned legacy population or
    /// genuinely empty PUR scope (no history, acceptances or article ownership).
    /// Subsequent invocations require the exact persisted postimage. No partial,
    /// foreign, newer or externally modified evidence is swept away.
    pub fn record_pur_bonn_snapshot(
        &self,
        prices: &[NewPrice<'_>],
        acceptances: &[(i64, String)],
    ) -> Result<PurBonnSnapshotResult, StoreError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let bonn: i64 =
            tx.query_row("SELECT id FROM traders WHERE slug=?1", [BONN], |r| r.get(0))?;
        let hannover: Option<i64> = tx
            .query_row("SELECT id FROM traders WHERE slug=?1", [HANNOVER], |r| {
                r.get(0)
            })
            .optional()?;
        let legacy = legacy_rows();
        let batch = validate_batch(&tx, prices, acceptances, bonn, &legacy)?;
        let before = population(&tx, bonn, hannover)?;
        let before_s = before.to_string();
        let foreign: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM prices p JOIN traders t ON t.id=p.trader_id
             WHERE p.source_url IN (?1,?2) AND t.slug NOT IN (?3,?4))",
            params![URL, OLD_URL, BONN, HANNOVER],
            |r| r.get(0),
        )?;
        if foreign {
            return Err(rejected("foreign owner of known PUR source"));
        }
        let saved = cutover(&tx)?;
        let mut result = PurBonnSnapshotResult {
            recorded_prices: 25,
            retired_hannover_prices: 0,
            retired_bonn_prices: 0,
            withdrawn_hannover_acceptances: 0,
        };
        let first = saved.is_none();
        let manifest_id;
        if let Some(control) = &saved {
            let latest = control["latest_observed_at"]
                .as_str()
                .ok_or_else(|| rejected("invalid PUR cutover time"))?;
            if control["bonn_trader_id"] != bonn
                || control["hannover_trader_id"] != json!(hannover)
                || control["current_state_json"] != before_s
            {
                return Err(rejected("PUR population changed outside snapshot contract"));
            }
            if batch.at.as_str() < latest {
                return Err(rejected("PUR snapshot replay predates latest"));
            }
            if batch.at == latest {
                if control["latest_batch_json"] != batch.fingerprint {
                    return Err(rejected("conflicting PUR same-time replay"));
                }
                check_bonn_reverse_links(&tx, bonn)?;
                return Ok(result);
            }
            manifest_id = "";
        } else if empty_branch(&before["bonn"]) && empty_branch(&before["hannover"]) {
            manifest_id = "pur-bonn-fresh-v1";
        } else if before == expected_legacy(&legacy, REVIEWED_V7_AT) {
            manifest_id = "pur-bonn-20261218-v7";
        } else if before == expected_legacy(&legacy, REVIEWED_V6_AT) {
            manifest_id = "pur-bonn-20261217-v6";
        } else if before == expected_legacy(&legacy, REVIEWED_V5_AT) {
            manifest_id = "pur-bonn-20261209-v5";
        } else if before == expected_legacy(&legacy, REVIEWED_V4_AT) {
            manifest_id = "pur-bonn-20261209-v4";
        } else if before == expected_legacy(&legacy, REVIEWED_V3_AT) {
            manifest_id = "pur-bonn-20261209-v3";
        } else if before == expected_legacy(&legacy, RECAPTURED_AT) {
            manifest_id = "pur-bonn-20261209-v2";
        } else if before == expected_legacy(&legacy, HISTORICAL_AT) {
            manifest_id = "pur-bonn-20261209-v1";
        } else {
            return Err(rejected("unreviewed or partial PUR legacy population"));
        }
        // Full chronological guards apply before ANY changes, to all surviving
        // and retiring pointers and to all existing acceptance rows.
        for b in ["bonn", "hannover"] {
            for p in before[b]["current"].as_array().into_iter().flatten() {
                if utc_key(
                    p["observed_at"]
                        .as_str()
                        .ok_or_else(|| rejected("broken PUR pointer"))?,
                )? >= batch.at
                    || utc_key(
                        p["ingested_at"]
                            .as_str()
                            .ok_or_else(|| rejected("broken PUR price"))?,
                    )? >= batch.at
                    || utc_key(
                        p["pointer_updated_at"]
                            .as_str()
                            .ok_or_else(|| rejected("broken PUR pointer time"))?,
                    )? >= batch.at
                    || utc_key(
                        p["published_at"]
                            .as_str()
                            .ok_or_else(|| rejected("missing existing PUR publication"))?,
                    )? > batch.published
                {
                    return Err(rejected("PUR batch predates existing price evidence"));
                }
            }
            for a in before[b]["acceptances"].as_array().into_iter().flatten() {
                if utc_key(
                    a["observed_at"]
                        .as_str()
                        .ok_or_else(|| rejected("broken PUR acceptance"))?,
                )? >= batch.at
                    || utc_key(
                        a["updated_at"]
                            .as_str()
                            .ok_or_else(|| rejected("broken PUR acceptance time"))?,
                    )? >= batch.at
                {
                    return Err(rejected("PUR batch predates existing acceptance evidence"));
                }
            }
        }
        let mut next_control = saved.unwrap_or_else(|| json!({
            "id":1,"bonn_trader_id":bonn,"hannover_trader_id":hannover,"manifest_id":manifest_id,
            "decided_at":batch.at,"disposition":DISPOSITION,"preimage_json":before_s
        }));
        let changes_before = tx.total_changes();
        if first {
            changed_one(tx.execute(
                "INSERT INTO pur_bonn_cutovers(id,bonn_trader_id,hannover_trader_id,manifest_id,
                 decided_at,disposition,preimage_json,latest_observed_at,latest_batch_json,current_state_json)
                 VALUES(1,?1,?2,?3,?4,?5,?6,?4,?7,?6)",
                params![bonn,hannover,manifest_id,batch.at,DISPOSITION,before_s,batch.fingerprint])?)?;
            for p in before["hannover"]["current"]
                .as_array()
                .into_iter()
                .flatten()
            {
                annotate_correction(&tx,p,"misattributed_branch",
                    "Bonn delivery tariff attributed to Hannover without site-specific support; historical observation, not a validated Hannover quote")?;
                retire(&tx, p)?;
                result.retired_hannover_prices += 1;
            }
            for p in before["bonn"]["current"].as_array().into_iter().flatten() {
                let emitted = prices
                    .iter()
                    .any(|new| p["material_id"] == new.material_id && p["variant"] == new.variant);
                if !emitted && !retained(p) {
                    annotate_correction(&tx,p,"superseded_mapping",
                        "Legacy Bonn material/variant classification superseded by the validated source mapping; not evidence of operator withdrawal")?;
                    retire(&tx, p)?;
                    result.retired_bonn_prices += 1;
                }
            }
            for a in before["hannover"]["acceptances"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let changed = tx.execute(
                    "DELETE FROM trader_materials WHERE trader_id=?1 AND material_id=?2",
                    params![a["trader_id"].as_i64(), a["material_id"].as_i64()],
                )?;
                if changed != 1 {
                    return Err(rejected("PUR acceptance changed during transaction"));
                }
                result.withdrawn_hannover_acceptances += 1;
            }
        }
        let previous_prices = before["bonn"]["current"].as_array().unwrap().clone();
        let mut expected = before;
        if let Some(h) = expected["hannover"].as_object_mut() {
            h.insert("current".into(), json!([]));
            h.insert("acceptances".into(), json!([]));
        }
        let mut expected_prices: Vec<_> = expected["bonn"]["current"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| retained(p))
            .cloned()
            .collect();
        let mut expected_acceptances: BTreeMap<i64, Value> = expected["bonn"]["acceptances"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| (a["material_id"].as_i64().unwrap(), a.clone()))
            .collect();
        // Preflight every refresh before any price is overwritten. The first
        // cutover NEVER dedupes into the captured Bonn history.
        let mut writes = Vec::with_capacity(prices.len());
        for p in prices {
            let unchanged = previous_prices.iter().find(|old| {
                !first
                    && old["material_id"] == p.material_id
                    && old["variant"] == p.variant
                    && old["price"] == json!(p.price)
            });
            let refresh = unchanged.map(|old| {
                (
                    old["id"].as_i64().unwrap(),
                    old["pointer_updated_at"].as_str().unwrap(),
                )
            });
            if let Some((id, _)) = refresh {
                check_refresh_current(&tx, p, id)?;
            }
            writes.push((p, refresh));
        }
        let mut appended = 0;
        for (p, refresh) in writes {
            let (id, pointer_time) = if let Some((id, pointer_time)) = refresh {
                // Earlier writes in this IMMEDIATE transaction may fire triggers.
                check_refresh_current(&tx, p, id)?;
                let changed = tx.execute(
                    "UPDATE prices SET observed_at=?1,ingested_at=?2,notes=?3,published_at=?4
                     WHERE id=?5 AND trader_id=?6 AND material_id=?7 AND variant=?8",
                    params![
                        p.observed_at,
                        p.ingested_at,
                        p.notes,
                        p.published_at,
                        id,
                        p.trader_id,
                        p.material_id,
                        p.variant
                    ],
                )?;
                if changed != 1 {
                    return Err(rejected("PUR refresh did not affect exactly one price"));
                }
                (id, pointer_time)
            } else {
                appended += 1;
                (insert_price(&tx, p)?, p.ingested_at)
            };
            let slug: String = tx.query_row(
                "SELECT slug FROM materials WHERE id=?1",
                [p.material_id],
                |r| r.get(0),
            )?;
            let row = LegacyPrice(
                id,
                p.material_id,
                slug,
                p.variant.into(),
                p.price.to_string(),
                p.unit.into(),
                p.notes.into(),
                pointer_time.into(),
            );
            let mut image = expected_price(&row, bonn, p.observed_at, p.published_at.unwrap());
            image["ingested_at"] = json!(p.ingested_at);
            expected_prices.push(image);
        }
        for (mid, conditions) in acceptances {
            changed_one(tx.execute(
                "INSERT INTO trader_materials(trader_id,material_id,accepts,conditions,valid_from,valid_to,observed_at,updated_at)
                 VALUES(?1,?2,1,?3,NULL,NULL,?4,?4) ON CONFLICT(trader_id,material_id) DO UPDATE SET
                 accepts=1,conditions=excluded.conditions,valid_from=NULL,valid_to=NULL,
                 observed_at=excluded.observed_at,updated_at=excluded.updated_at",
                params![bonn,mid,conditions,prices[0].observed_at])?)?;
            expected_acceptances.insert(
                *mid,
                acceptance(bonn, *mid, conditions, prices[0].observed_at),
            );
        }
        expected_prices.sort_by(|a, b| {
            (a["material_id"].as_i64(), a["variant"].as_str())
                .cmp(&(b["material_id"].as_i64(), b["variant"].as_str()))
        });
        expected["bonn"]["current"] = json!(expected_prices);
        expected["bonn"]["acceptances"] =
            json!(expected_acceptances.into_values().collect::<Vec<_>>());
        expected["bonn"]["price_count"] =
            json!(expected["bonn"]["price_count"].as_i64().unwrap() + appended);
        let current_state = expected.to_string();
        changed_one(tx.execute(
            "UPDATE pur_bonn_cutovers SET latest_observed_at=?1,latest_batch_json=?2,
             current_state_json=?3 WHERE id=1",
            params![batch.at, batch.fingerprint, current_state],
        )?)?;
        next_control["latest_observed_at"] = json!(batch.at);
        next_control["latest_batch_json"] = json!(batch.fingerprint);
        next_control["current_state_json"] = json!(current_state);

        // The last DML was the control update. Check the persisted rows and
        // reverse links now: IMMEDIATE excludes other writers, not triggers.
        if cutover(&tx)?.as_ref() != Some(&next_control)
            || population(&tx, bonn, hannover)? != expected
        {
            return Err(rejected("PUR snapshot postcondition failed"));
        }
        check_bonn_reverse_links(&tx, bonn)?;
        // Every direct DML above must change exactly one row. total_changes
        // also counts trigger/FK writes. Reject extra writes (e.g. to detached
        // history, another owner's Current, corrections or contact) without
        // materializing all unrelated history. This is a commit boundary, not
        // a claim that no intermediate row was ever visible inside a trigger.
        let direct_changes = usize::from(first) + 1 // ledger INSERT (first only) and UPDATE
            + 2 * (result.retired_hannover_prices + result.retired_bonn_prices) // annotate, retire
            + result.withdrawn_hannover_acceptances
            + prices.len() + appended as usize // refresh, or insert + publish
            + acceptances.len();
        if tx.total_changes() - changes_before != direct_changes as u64 {
            return Err(rejected("unexpected row changes during PUR snapshot"));
        }
        tx.commit()?;
        Ok(result)
    }
}

// Reviewable compact full-row manifest. The rows below, plus expected_price()
// and expected_legacy(), specify EVERY prices/current_prices/trader_materials
// column, both trader IDs, material slugs and exact population/history counts.
//
// v1: research/pur-bonn-legacy-20261209.json, captured 01:58:43.254801 UTC.
// Its omitted ingested_at was independently checked PUBLIC-only, mode=ro,
// query_only=1, on target/predeploy-316f7396/source/public.db: ingested_at equals
// observed_at for every current row in both branches.
//
// v2: PUBLIC-only recapture of /var/lib/schrott-mcp/public.db at
// 2026-12-09T07:18:36.909853+00:00; SQLite mode=ro, verified query_only=1,
// explicit read transaction. No application opener/internal/account/key access.
// Canonical full capture SHA256 (sort_keys=True, compact UTF8 JSON):
// 11e2447734a8a9b8ef7fde8a57a759495efdc81888db75af9a80d30bcf72071b.
// Entire full-row capture compared against v1: ONLY Hannover observed_at,
// ingested_at and acceptance observed_at/updated_at advanced to RECAPTURED_AT.
// All other columns, values, IDs, populations and history counts were identical.
// Each listed version requires its entire image; mixed or unlisted refreshes
// are never accepted.
//
// v3: separately owner-reviewed timestamp-only PUBLIC recapture, documented in
// research/pur-preimage-20261209-1119.md. Exact capture.json byte SHA256:
// 36387729b2517ab8eb67b6f5e41cf747dc1e85c8add46e4a0079b1b1604feeea
// Capture snapshot: 2026-12-09T11:22:55.002730+00:00; SQLite mode=ro,
// verified query_only=1, explicit read transaction. All full-row fields, IDs,
// publication dates and 91/25 history totals matched v2 EXCEPT the same four
// Hannover timestamp fields advanced uniformly to REVIEWED_V3_AT (98 changes).
// v3 accepts only that complete image, never mixed or unknown newer timestamps.
//
// v4: separately owner-reviewed PUBLIC capture and comparison:
// target/pur-preimage-20261209-1717/{capture.json,owner-comparison.json}.
// Exact capture.json byte SHA256:
// 0acd669c27e61233f1d8aeb4c338a1eb404feeef5923f671e422bd42a3d74b00
// Capture snapshot: 2026-12-09T17:18:22.786141+00:00; SQLite mode=ro,
// verified query_only=1, explicit read transaction. Only the same 98 Hannover
// observation/ingestion/acceptance timestamp fields advanced to REVIEWED_V4_AT.
// All other branch rows, counts, history summaries and schema matched v3.
// This is another exact whole-row image, never a timestamp interval or cutoff.
//
// v5: separately owner-reviewed PUBLIC capture and comparison:
// target/pur-preimage-20261210-0001/{capture.json,owner-comparison.json}.
// Exact capture.json byte SHA256:
// c68ce8673b7a5370cc7bfe985be096f35a05bed7116626e7684e55278e9dc9b8
// Capture snapshot: 2026-12-10T00:02:27.983952+00:00; SQLite mode=ro,
// verified query_only=1, explicit read transaction. Only the same 98 Hannover
// timestamp fields advanced to REVIEWED_V5_AT (still December 9); every other
// branch row, count, history summary and schema matched v4. The manifest family
// remains pur-bonn-20261209-v5 and accepts only that complete exact image.
//
// v6: PUBLIC-only recapture 2026-12-18T01:32:31Z; exact capture byte SHA256:
// aead4efaa8cfe42b4ef5d5730e82db96b773fe9dd5b90b8946b62ebf01c81c22.
// research/pur-preimage-20261218-0130-independent.md independently compares
// the complete captured branch rows: only the same 98 Hannover timestamp
// fields advanced to REVIEWED_V6_AT. Other captured rows, counts and history
// summaries matched v5; 65 older Bonn history rows were not captured in full.
// This accepts only the entire exact image, not unknown or mixed timestamps.
// A frozen full-history backup remains a separate release gate.
//
// v7: PUBLIC-only diagnostic JSON, 2026-12-18T06:20:45Z; byte SHA256:
// a1a8b55d720a5f8460832978ef54b3b05cd8074e0ab3dda28adc12799a9319e3.
// Only the same 98 Hannover fields changed from v6 in the guarded scope.
// The extract includes all 116 prices, but v6 did not capture the 65 older
// Bonn rows individually. It does not replace the frozen rollout backup.
//
// Row columns: price_id, material_id, material_slug, variant, exact_f64_decimal,
// unit, notes, current_prices.updated_at. All shared columns are explicit in
// expected_price(); ingested_at=observed_at, including v2. The two retained
// skipped grades remain represented and guarded, not counted as withdrawals.
const LEGACY_ROWS: &str = r#"{
 "hannover":[
 [188083,3,"eisenschrott-gussbruch","","170.0","EUR/t","FE-Guss (170.000 EUR/t; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188081,4,"mischschrott","Händler","160.0","EUR/t","FE-Schrott gemischt Händler (160.000 EUR/t; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188082,4,"mischschrott","Privat, ab 100 kg","120.0","EUR/t","FE-Schrott gemischt Privat, ab 100 kg (120.000 EUR/t; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188084,5,"kupfer-millberry","","8.8","EUR/kg","Kupfer blank (Millberry) (8800.000 EUR/t = 8.80 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188087,7,"messing","","4.8","EUR/kg","Messing (4800.000 EUR/t = 4.80 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188088,7,"messing","Späne","4.5","EUR/kg","Messingspäne (4500.000 EUR/t = 4.50 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188092,10,"aluminium-guss","ohne Eisen","1.3","EUR/kg","Alu-Guss ohne Eisen (1300.000 EUR/t = 1.30 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188089,11,"aluminium-blech","rein/alt","1.4","EUR/kg","Aluminium Bleche rein/alt (1400.000 EUR/t = 1.40 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188102,12,"zink","","1.7","EUR/kg","Zink (1700.000 EUR/t = 1.70 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188100,13,"blei","","1.0","EUR/kg","Blei (1000.000 EUR/t = 1.00 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188097,15,"edelstahl-v2a","","0.7","EUR/kg","V2A (700.000 EUR/t = 0.70 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188099,15,"edelstahl-v2a","Späne","0.5","EUR/kg","V2A-Späne (500.000 EUR/t = 0.50 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188098,16,"edelstahl-v4a","","1.3","EUR/kg","V4A (1300.000 EUR/t = 1.30 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188094,18,"kabel-alu","","0.8","EUR/kg","Alu-Kabel (800.000 EUR/t = 0.80 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188103,19,"elektromotoren","klein","0.65","EUR/kg","E-Motoren klein (650.000 EUR/t = 0.65 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188085,532,"kupfer-gemischt","Raff 95%","7.0","EUR/kg","Kupfer raffiniert 95 % (7000.000 EUR/t = 7.00 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188105,1376,"hartmetall","","25.0","EUR/kg","Hartmetall / Widia (25000.000 EUR/t = 25.00 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188086,4939,"kupfer-spaene","","6.5","EUR/kg","Kupferspäne (6500.000 EUR/t = 6.50 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188090,4942,"aluminium-felgen","unsauber","1.7","EUR/kg","Alu-Felgen unsauber (1700.000 EUR/t = 1.70 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188096,4945,"kabel-mit-stecker","","1.2","EUR/kg","Kabel mit Stecker (1200.000 EUR/t = 1.20 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188104,8000,"zinn-geschirr","","13.0","EUR/kg","Zinngeschirr (13000.000 EUR/t = 13.00 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188101,67204,"batterien-blei","","0.29","EUR/kg","Blei-Akku (290.000 EUR/t = 0.29 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188093,107762,"aluminium-spaene","","0.7","EUR/kg","Alu-Späne (700.000 EUR/t = 0.70 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188091,107764,"aluminium-isoprofile","","1.5","EUR/kg","Alu-Isoprofile (1500.000 EUR/t = 1.50 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"],
 [188095,107811,"kabel-ohne-stecker","","3.0","EUR/kg","Kabel ohne Stecker (3000.000 EUR/t = 3.00 EUR/kg; Stand 23.11.2026)","2026-12-05T20:37:19.279892432+00:00"]
 ],
 "bonn":[
 [123553,3,"eisenschrott-gussbruch","","170.0","EUR/t","FE-Guss","2026-11-23T18:18:18.764675207+00:00"],
 [123554,3,"eisenschrott-gussbruch","Bremsscheiben","200.0","EUR/t","Bremsscheiben","2026-11-23T18:18:18.764675207+00:00"],
 [123551,4,"mischschrott","Händler","160.0","EUR/t","FE-Schrott gemischt Händler","2026-11-23T18:18:18.764675207+00:00"],
 [123552,4,"mischschrott","Privat ab 100 kg","120.0","EUR/t","FE-Schrott gemischt Privat, ab 100 kg","2026-11-23T18:18:18.764675207+00:00"],
 [123555,5,"kupfer-millberry","","8.8","EUR/kg","Kupfer blank (Millberry)","2026-11-23T18:18:18.764675207+00:00"],
 [123558,7,"messing","","4.8","EUR/kg","Messing","2026-11-23T18:18:18.764675207+00:00"],
 [123559,7,"messing","Späne","4.5","EUR/kg","Messingspäne","2026-11-23T18:18:18.764675207+00:00"],
 [123562,9,"aluminium-profile","Iso","1.5","EUR/kg","Alu-Isoprofile","2026-11-23T18:18:18.764675207+00:00"],
 [123561,10,"aluminium-guss","Felgen unsauber","1.7","EUR/kg","Alu-Felgen unsauber","2026-11-23T18:18:18.764675207+00:00"],
 [123564,10,"aluminium-guss","ohne Fe","1.3","EUR/kg","Alu-Guss ohne Eisen","2026-11-23T18:18:18.764675207+00:00"],
 [123563,11,"aluminium-blech","Geschirr","1.2","EUR/kg","Alu-Geschirr","2026-11-23T18:18:18.764675207+00:00"],
 [123560,11,"aluminium-blech","rein alt","1.4000000000000001","EUR/kg","Aluminium Bleche rein/alt","2026-11-23T18:18:18.764675207+00:00"],
 [91853,12,"zink","","1.7","EUR/kg","Zink","2026-11-17T10:09:12.345463653+00:00"],
 [91851,13,"blei","","1.0","EUR/kg","Blei","2026-11-17T10:09:12.345463653+00:00"],
 [91852,13,"blei","Akku","0.29","EUR/kg","Blei-Akku","2026-11-17T10:09:12.345463653+00:00"],
 [123568,15,"edelstahl-v2a","","0.7000000000000001","EUR/kg","V2A","2026-11-23T18:18:18.764675207+00:00"],
 [91850,15,"edelstahl-v2a","Späne","0.5","EUR/kg","V2A-Späne","2026-11-17T10:09:12.345463653+00:00"],
 [123569,16,"edelstahl-v4a","","1.3","EUR/kg","V4A","2026-11-23T18:18:18.764675207+00:00"],
 [123567,17,"kabel-kupfer","mit Stecker","1.2","EUR/kg","Kabel mit Stecker","2026-11-23T18:18:18.764675207+00:00"],
 [123566,17,"kabel-kupfer","ohne Stecker","3.0","EUR/kg","Kabel ohne Stecker","2026-11-23T18:18:18.764675207+00:00"],
 [123565,18,"kabel-alu","","0.8","EUR/kg","Alu-Kabel","2026-11-23T18:18:18.764675207+00:00"],
 [91854,19,"elektromotoren","klein","0.65","EUR/kg","E-Motoren klein","2026-11-17T10:09:12.345463653+00:00"],
 [123556,532,"kupfer-gemischt","Raff 95%","7.0","EUR/kg","Kupfer raffiniert 95 %","2026-11-23T18:18:18.764675207+00:00"],
 [123557,532,"kupfer-gemischt","Späne","6.5","EUR/kg","Kupferspäne","2026-11-23T18:18:18.764675207+00:00"],
 [91856,1376,"hartmetall","","25.0","EUR/kg","Hartmetall / Widia","2026-11-17T10:09:12.345463653+00:00"],
 [91855,8000,"zinn-geschirr","Geschirr","13.0","EUR/kg","Zinngeschirr","2026-11-17T10:09:12.345463653+00:00"]
 ]
}"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDbDir;

    const NOW: &str = "2026-12-09T07:30:00+00:00";
    const PAGE: &str = "2026-12-08T00:00:00+00:00";

    fn insert_object(conn: &Connection, table: &str, value: &Value) {
        let object = value.as_object().unwrap();
        let names = object
            .keys()
            .map(|k| format!("\"{k}\""))
            .collect::<Vec<_>>()
            .join(",");
        let placeholders = vec!["?"; object.len()].join(",");
        let values = object
            .values()
            .map(|v| match v {
                Value::Null => rusqlite::types::Value::Null,
                Value::String(s) => rusqlite::types::Value::Text(s.clone()),
                Value::Number(n) => n
                    .as_i64()
                    .map(rusqlite::types::Value::Integer)
                    .unwrap_or_else(|| rusqlite::types::Value::Real(n.as_f64().unwrap())),
                _ => panic!("fixture SQL scalar required"),
            })
            .collect::<Vec<_>>();
        conn.execute(
            &format!("INSERT INTO {table}({names}) VALUES({placeholders})"),
            rusqlite::params_from_iter(values),
        )
        .unwrap();
    }

    fn setup(label: &str, legacy_at: Option<&str>, shifted: bool) -> (TempDbDir, PublicDb, i64) {
        let dir = TempDbDir::new(label);
        let db = PublicDb::open(dir.path()).unwrap();
        let bonn = if shifted { 30 } else { 1438 };
        let hannover = if shifted { 31 } else { 1096 };
        {
            let conn = db.lock().unwrap();
            for (id, slug) in [(bonn, BONN), (hannover, HANNOVER)] {
                conn.execute(
                    "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
                    VALUES(?1,?2,?2,'2026-09-29T00:00:00Z','2026-09-29T00:00:00Z')",
                    params![id, slug],
                )
                .unwrap();
            }
            let legacy = legacy_rows();
            let materials: BTreeMap<_, _> = legacy
                .hannover
                .iter()
                .chain(&legacy.bonn)
                .map(|p| (p.1, p.2.as_str()))
                .chain([
                    (2, "stahlschrott-scheren"),
                    (544, "edelstahl-gemischt"),
                    (14, "zinn"),
                ])
                .collect();
            for (id, slug) in materials {
                let id = id + if shifted { 200000 } else { 0 };
                conn.execute(
                    "INSERT INTO materials(id,slug,name_de,category,unit,updated_at)
                    VALUES(?1,?2,?2,'test','EUR/kg','2026-09-29T00:00:00Z')",
                    params![id, slug],
                )
                .unwrap();
            }
            if let Some(at) = legacy_at {
                assert!(!shifted);
                let expected = expected_legacy(&legacy, at);
                for branch in ["bonn", "hannover"] {
                    for row in expected[branch]["current"].as_array().unwrap() {
                        let mut price = row.clone();
                        for k in [
                            "pointer_trader_id",
                            "pointer_material_id",
                            "pointer_variant",
                            "price_id",
                            "pointer_updated_at",
                            "material_slug",
                        ] {
                            price.as_object_mut().unwrap().remove(k);
                        }
                        insert_object(&conn, "prices", &price);
                        insert_object(
                            &conn,
                            "current_prices",
                            &json!({
                                "trader_id":row["pointer_trader_id"],"material_id":row["pointer_material_id"],
                                "variant":row["pointer_variant"],"price_id":row["price_id"],
                                "updated_at":row["pointer_updated_at"]
                            }),
                        );
                    }
                    for row in expected[branch]["acceptances"].as_array().unwrap() {
                        insert_object(&conn, "trader_materials", row);
                    }
                }
                // Synthetic noncurrent observations exercise preservation of
                // pre-existing history as well as the exact captured counts.
                // These are NOT represented as historical production evidence.
                for id in 1..=65 {
                    let mut row = expected_price(
                        &legacy.bonn[0],
                        1438,
                        "2026-09-29T00:00:00+00:00",
                        "2026-09-29T00:00:00+00:00",
                    );
                    for k in [
                        "pointer_trader_id",
                        "pointer_material_id",
                        "pointer_variant",
                        "price_id",
                        "pointer_updated_at",
                        "material_slug",
                    ] {
                        row.as_object_mut().unwrap().remove(k);
                    }
                    row["id"] = json!(id);
                    row["source_url"] = json!(OLD_URL);
                    row["notes"] = json!(format!("synthetic older history {id}"));
                    insert_object(&conn, "prices", &row);
                }
                assert_eq!(population(&conn, bonn, Some(hannover)).unwrap(), expected);
            }
        }
        (dir, db, bonn)
    }

    struct Prepared {
        mappings: Legacy,
        ids: Vec<i64>,
        notes: Vec<String>,
    }

    impl Prepared {
        fn new(db: &PublicDb) -> Self {
            let mappings = legacy_rows();
            let ids = mappings
                .hannover
                .iter()
                .map(|p| db.find_material_id(&p.2).unwrap().unwrap())
                .collect();
            let notes = mappings
                .hannover
                .iter()
                .map(|p| p.6.replace("23.11.2026", "08.12.2026"))
                .collect();
            Self {
                mappings,
                ids,
                notes,
            }
        }

        fn prices<'a>(&'a self, bonn: i64, at: &'a str) -> Vec<NewPrice<'a>> {
            self.mappings
                .hannover
                .iter()
                .zip(&self.ids)
                .zip(&self.notes)
                .map(|((m, id), notes)| NewPrice {
                    trader_id: bonn,
                    material_id: *id,
                    variant: &m.3,
                    price: m.4.parse().unwrap(),
                    currency: "EUR",
                    unit: &m.5,
                    price_kind: "exact",
                    price_min: None,
                    price_max: None,
                    confidence: Some(1.0),
                    source_type: "haendler_angabe",
                    published: true,
                    source_url: URL,
                    observed_at: at,
                    published_at: Some(PAGE),
                    valid_from: None,
                    valid_to: None,
                    notes,
                    extra_json: EXTRA,
                    ingested_at: at,
                })
                .collect()
        }

        fn acceptances(&self, db: &PublicDb) -> Vec<(i64, String)> {
            let slugs: BTreeSet<_> = self
                .mappings
                .hannover
                .iter()
                .map(|p| p.2.as_str())
                .chain(["stahlschrott-scheren", "edelstahl-gemischt"])
                .collect();
            let mut rows: Vec<_> = slugs
                .into_iter()
                .map(|slug| {
                    (
                        db.find_material_id(slug).unwrap().unwrap(),
                        conditions(slug).into(),
                    )
                })
                .collect();
            rows.sort();
            rows
        }
    }

    fn state(db: &PublicDb) -> Vec<Vec<Vec<Value>>> {
        [
            "SELECT * FROM prices ORDER BY id",
            "SELECT * FROM current_prices ORDER BY trader_id,material_id,variant",
            "SELECT * FROM trader_materials ORDER BY trader_id,material_id",
            "SELECT * FROM pur_bonn_cutovers",
            "SELECT * FROM article_acceptance_owners ORDER BY trader_id,material_id",
            "SELECT * FROM source_article_snapshots ORDER BY id",
            "SELECT * FROM sqlite_sequence ORDER BY name",
            "SELECT * FROM traders ORDER BY id",
            "SELECT * FROM pur_bonn_price_corrections ORDER BY price_id",
        ]
        .map(|sql| db.test_query(sql))
        .into()
    }

    #[test]
    fn pur_bonn_exact_cutover_preserves_every_old_price_and_full_preimage() {
        for (at, observed) in [
            (HISTORICAL_AT, "2026-12-10T00:30:00Z"),
            (RECAPTURED_AT, "2026-12-10T00:30:00Z"),
            (REVIEWED_V3_AT, "2026-12-10T00:30:00Z"),
            (REVIEWED_V4_AT, "2026-12-10T00:30:00Z"),
            (REVIEWED_V5_AT, "2026-12-10T00:30:00Z"),
            (REVIEWED_V6_AT, "2026-12-18T02:00:00Z"),
            (REVIEWED_V7_AT, "2026-12-18T07:00:00Z"),
        ] {
            let (_dir, db, bonn) = setup("pur-exact-cutover", Some(at), false);
            let prepared = Prepared::new(&db);
            let prices = prepared.prices(bonn, observed);
            let acceptances = prepared.acceptances(&db);
            let before = state(&db);
            let preimage = population(&db.lock().unwrap(), bonn, Some(1096))
                .unwrap()
                .to_string();
            let result = db.record_pur_bonn_snapshot(&prices, &acceptances).unwrap();
            assert_eq!(
                result,
                PurBonnSnapshotResult {
                    recorded_prices: 25,
                    retired_hannover_prices: 25,
                    retired_bonn_prices: 10,
                    withdrawn_hannover_acceptances: 24
                }
            );
            assert_eq!(
                db.test_query("SELECT COUNT(*) FROM current_prices WHERE trader_id=1438"),
                vec![vec![json!(27)]]
            );
            assert_eq!(
                db.test_query("SELECT COUNT(*) FROM trader_materials WHERE trader_id=1438"),
                vec![vec![json!(27)]]
            );
            assert!(db
                .test_query("SELECT * FROM current_prices WHERE trader_id=1096")
                .is_empty());
            assert!(db
                .test_query("SELECT * FROM trader_materials WHERE trader_id=1096")
                .is_empty());
            assert_eq!(
                db.test_query("SELECT * FROM prices WHERE id<=188105 ORDER BY id"),
                before[0]
            );
            assert_eq!(
                db.test_query("SELECT * FROM traders ORDER BY id"),
                before[7]
            );
            for (material, variant, id) in [(3, "Bremsscheiben", 123554), (11, "Geschirr", 123563)]
            {
                assert_eq!(
                    db.current_price_for(bonn, material, variant)
                        .unwrap()
                        .unwrap()
                        .id,
                    id
                );
            }
            for id in [9, 14, 17] {
                assert_eq!(
                    db.test_query(&format!(
                        "SELECT * FROM trader_materials WHERE trader_id=1438 AND material_id={id}"
                    )),
                    before[2]
                        .iter()
                        .filter(|r| r[0] == 1438 && r[1] == id)
                        .cloned()
                        .collect::<Vec<_>>()
                );
            }
            let ledger = db.test_query("SELECT preimage_json,disposition FROM pur_bonn_cutovers");
            assert_eq!(ledger[0][0], preimage);
            assert_eq!(ledger[0][1], DISPOSITION);
            assert_eq!(db.test_query("SELECT correction_kind,COUNT(*) FROM pur_bonn_price_corrections GROUP BY correction_kind ORDER BY correction_kind"),
                vec![vec![json!("misattributed_branch"),json!(25)],vec![json!("superseded_mapping"),json!(10)]]);
            assert_eq!(db.test_query("SELECT COUNT(*) FROM prices p JOIN pur_bonn_price_corrections c ON c.price_id=p.id WHERE p.trader_id=1096 AND p.published=1"),
                vec![vec![json!(25)]]);
            let actual_corrections = db.test_query(
                "SELECT preimage_json FROM pur_bonn_price_corrections ORDER BY price_id",
            );
            let original_population = population(&db.lock().unwrap(), bonn, Some(1096)).unwrap();
            assert_eq!(original_population["hannover"]["current"], json!([]));
            let mut expected_corrections: Vec<_> = expected_legacy(&legacy_rows(), at)["hannover"]
                ["current"]
                .as_array()
                .unwrap()
                .iter()
                .cloned()
                .chain(
                    expected_legacy(&legacy_rows(), at)["bonn"]["current"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|p| {
                            !retained(p)
                                && !prices.iter().any(|new| {
                                    p["material_id"] == new.material_id
                                        && p["variant"] == new.variant
                                })
                        })
                        .cloned(),
                )
                .collect();
            expected_corrections.sort_by_key(|r| r["price_id"].as_i64());
            assert_eq!(
                actual_corrections,
                expected_corrections
                    .iter()
                    .map(|r| vec![json!(r.to_string())])
                    .collect::<Vec<_>>()
            );
            let after = state(&db);
            let repeated = db.record_pur_bonn_snapshot(&prices, &acceptances).unwrap();
            assert_eq!(
                repeated,
                PurBonnSnapshotResult {
                    recorded_prices: 25,
                    retired_hannover_prices: 0,
                    retired_bonn_prices: 0,
                    withdrawn_hannover_acceptances: 0
                }
            );
            assert_eq!(
                state(&db),
                after,
                "same-time retries must be byte-for-byte inert"
            );
        }
    }

    #[test]
    fn pur_bonn_rolls_back_every_surface_after_failures_at_each_write_stage() {
        for trigger in [
            "CREATE TRIGGER fail BEFORE INSERT ON pur_bonn_cutovers BEGIN SELECT RAISE(ABORT,'ledger'); END",
            "CREATE TRIGGER fail BEFORE INSERT ON pur_bonn_price_corrections BEGIN SELECT RAISE(ABORT,'per-price ledger'); END",
            "CREATE TRIGGER fail BEFORE DELETE ON current_prices BEGIN SELECT RAISE(ABORT,'pointer'); END",
            "CREATE TRIGGER fail BEFORE DELETE ON trader_materials BEGIN SELECT RAISE(ABORT,'withdrawal'); END",
            "CREATE TRIGGER fail BEFORE INSERT ON prices WHEN NEW.trader_id=1438 AND NEW.material_id=15 BEGIN SELECT RAISE(ABORT,'price'); END",
            "CREATE TRIGGER fail BEFORE INSERT ON trader_materials WHEN NEW.trader_id=1438 AND NEW.material_id=1376 BEGIN SELECT RAISE(ABORT,'acceptance'); END",
            "CREATE TRIGGER fail BEFORE UPDATE ON pur_bonn_cutovers BEGIN SELECT RAISE(ABORT,'final ledger'); END",
            "CREATE TRIGGER fail BEFORE INSERT ON prices WHEN NEW.trader_id=1438 AND NEW.material_id=15 BEGIN SELECT RAISE(IGNORE); END",
        ] {
            let (_dir,db,bonn) = setup("pur-rollback",Some(RECAPTURED_AT),false);
            let prepared = Prepared::new(&db);
            let prices = prepared.prices(bonn,NOW);
            let acceptances = prepared.acceptances(&db);
            let before = state(&db);
            db.lock().unwrap().execute_batch(trigger).unwrap();
            assert!(db.record_pur_bonn_snapshot(&prices,&acceptances).is_err(),"{trigger}");
            assert_eq!(state(&db),before,"{trigger}");
            db.lock().unwrap().execute_batch("DROP TRIGGER fail").unwrap();
            db.record_pur_bonn_snapshot(&prices,&acceptances).unwrap();
        }
    }

    #[test]
    fn pur_bonn_rejects_allocation_of_a_price_referenced_by_an_outside_orphan() {
        let (_dir, db, bonn) = setup("pur-orphan-allocation", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        let prices = prepared.prices(bonn, NOW);
        let acceptances = prepared.acceptances(&db);
        db.lock()
            .unwrap()
            .execute_batch(
                "PRAGMA foreign_keys=OFF;
                 INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
                 SELECT 10408,1376,'Schlamm',seq + 1,'' FROM sqlite_sequence WHERE name='prices';
                 PRAGMA foreign_keys=ON;",
            )
            .unwrap();
        let before = state(&db);
        assert_eq!(
            db.test_query(
                "SELECT COUNT(*) FROM current_prices c LEFT JOIN prices p ON p.id=c.price_id
                           WHERE c.trader_id=10408 AND p.id IS NULL"
            ),
            vec![vec![json!(1)]]
        );
        assert!(matches!(
            db.record_pur_bonn_snapshot(&prices, &acceptances),
            Err(StoreError::Rejected(
                "new price ID already referenced by Current"
            ))
        ));
        assert_eq!(state(&db), before);
    }

    #[test]
    fn pur_bonn_same_price_refresh_rejects_an_outside_vhm_pointer_before_writing() {
        let (_dir, db, bonn) = setup("pur-refresh-shared", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
            .unwrap();
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
                 VALUES(10408,'nw-remscheid-vhm-hartmetall-ankauf','Synthetic VHM',?1,?1)",
                [NOW],
            )
            .unwrap();
            assert_eq!(
                conn.execute(
                    "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
                 SELECT 10408,material_id,'Schlamm',price_id,updated_at FROM current_prices
                 WHERE trader_id=?1 AND material_id=1376 AND variant=''",
                    [bonn],
                )
                .unwrap(),
                1
            );
        }
        let before = state(&db);
        let changes = db.lock().unwrap().total_changes();
        let result = db
            .record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-09T08:00:00Z"), &acceptances);
        assert!(
            result.is_err(),
            "refreshed a price shared with VHM: {result:?}"
        );
        assert_eq!(state(&db), before);
        assert_eq!(
            db.lock().unwrap().total_changes(),
            changes,
            "a pre-existing outside alias must be rejected during preflight"
        );
    }

    #[test]
    fn pur_bonn_same_price_refresh_rechecks_the_exact_key_after_earlier_writes() {
        let (_dir, db, bonn) = setup("pur-refresh-wrong-key", None, false);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
            .unwrap();
        // After preflight there is still just one pointer to the hartmetall
        // price, but a preceding price refresh moves it to the wrong variant.
        db.lock().unwrap().execute_batch(
            "CREATE TRIGGER change_key AFTER UPDATE ON prices WHEN NEW.material_id=3 BEGIN
                 UPDATE current_prices SET variant='wrong' WHERE trader_id=1438 AND material_id=1376 AND variant='';
             END;",
        ).unwrap();
        let before = state(&db);
        assert!(matches!(
            db.record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-09T08:00:00Z"),
                &acceptances
            ),
            Err(StoreError::Rejected(
                "PUR refresh requires a single matching Current"
            ))
        ));
        assert_eq!(state(&db), before);
    }

    // Exercise trigger timing at the actual transaction boundary, not in isolated SQL.
    fn assert_final_fault_rolls_back(trigger: &str, adopted: bool) {
        let (_dir, db, bonn) = setup("pur-final-fault", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
             VALUES(10408,'nw-remscheid-vhm-hartmetall-ankauf','Synthetic VHM',?1,?1)",
                [NOW],
            )
            .unwrap();
        if adopted {
            db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
                .unwrap();
        }
        db.lock().unwrap().execute_batch(trigger).unwrap();
        let before = state(&db);
        let result = db
            .record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-09T08:00:00Z"), &acceptances);
        assert!(result.is_err(), "committed despite {trigger}: {result:?}");
        assert_eq!(
            state(&db),
            before,
            "failed snapshot must roll back: {trigger}"
        );
    }

    #[test]
    fn pur_bonn_final_rejects_alias_during_refresh() {
        assert_final_fault_rolls_back(
            "CREATE TRIGGER fault BEFORE UPDATE OF observed_at ON prices
            WHEN OLD.trader_id=1438 AND OLD.material_id=1376 AND OLD.variant='' BEGIN
            INSERT INTO current_prices VALUES(10408,1376,'Schlamm',OLD.id,'outside'); END",
            true,
        );
    }

    #[test]
    fn pur_bonn_final_rejects_alias_during_new_current_publication() {
        assert_final_fault_rolls_back(
            "CREATE TRIGGER fault AFTER UPDATE OF price_id ON current_prices
            WHEN NEW.trader_id=1438 AND NEW.material_id=1376 AND NEW.variant='' BEGIN
            INSERT INTO current_prices VALUES(10408,1376,'Schlamm',NEW.price_id,'outside'); END",
            false,
        );
    }

    #[test]
    fn pur_bonn_final_rejects_alias_during_ledger_update() {
        assert_final_fault_rolls_back(
            "CREATE TRIGGER fault AFTER UPDATE ON pur_bonn_cutovers BEGIN
            INSERT INTO current_prices SELECT 10408,1376,'Schlamm',price_id,'outside'
            FROM current_prices WHERE trader_id=1438 AND material_id=1376 AND variant=''; END",
            true,
        );
    }

    #[test]
    fn pur_bonn_final_rejects_ignored_ledger_update() {
        assert_final_fault_rolls_back("CREATE TRIGGER fault BEFORE UPDATE ON pur_bonn_cutovers BEGIN SELECT RAISE(IGNORE); END", true);
    }

    #[test]
    fn pur_bonn_final_rejects_silent_ledger_tampering() {
        for column in [
            "manifest_id",
            "decided_at",
            "disposition",
            "preimage_json",
            "latest_observed_at",
            "latest_batch_json",
            "current_state_json",
        ] {
            assert_final_fault_rolls_back(&format!("CREATE TRIGGER fault AFTER UPDATE OF latest_observed_at ON pur_bonn_cutovers BEGIN UPDATE pur_bonn_cutovers SET {column}='tampered' WHERE id=NEW.id; END"), true);
        }
    }

    #[test]
    fn pur_bonn_final_rejects_silent_poststate_tampering() {
        for action in [
            "UPDATE trader_materials SET valid_to='tampered' WHERE trader_id=1438 AND material_id=1376",
            "UPDATE prices SET notes='tampered' WHERE id=1",
            "UPDATE pur_bonn_price_corrections SET reason='tampered' WHERE price_id=188083",
            "UPDATE traders SET email='tampered' WHERE id=10408",
        ] {
            assert_final_fault_rolls_back(&format!("CREATE TRIGGER fault AFTER UPDATE ON pur_bonn_cutovers BEGIN {action}; END"), false);
        }
    }

    #[test]
    fn pur_bonn_full_row_and_population_guards_refuse_partial_foreign_or_newer_evidence() {
        let changes = [
            "UPDATE prices SET trader_id=1438 WHERE id=188083",
            "UPDATE prices SET material_id=4 WHERE id=188083",
            "UPDATE prices SET variant='other' WHERE id=188083",
            "UPDATE prices SET price=171 WHERE id=188083",
            "UPDATE prices SET price=1.4 WHERE id=123560",
            "UPDATE prices SET currency='USD' WHERE id=188083",
            "UPDATE prices SET unit='EUR/kg' WHERE id=188083",
            "UPDATE prices SET price_kind='upto' WHERE id=188083",
            "UPDATE prices SET price_min=1 WHERE id=188083",
            "UPDATE prices SET price_max=200 WHERE id=188083",
            "UPDATE prices SET confidence=0.5 WHERE id=188083",
            "UPDATE prices SET source_type='portal' WHERE id=188083",
            "UPDATE prices SET published=0 WHERE id=188083",
            "UPDATE prices SET source_url='https://independent.example/' WHERE id=188083",
            "UPDATE prices SET observed_at='2026-12-10T00:00:00Z' WHERE id=188083",
            "UPDATE prices SET ingested_at='2026-12-10T00:00:00Z' WHERE id=188083",
            "UPDATE prices SET published_at=NULL WHERE id=188083",
            "UPDATE prices SET valid_from='2026-12-01' WHERE id=188083",
            "UPDATE prices SET valid_to='2026-12-31' WHERE id=188083",
            "UPDATE prices SET notes='independently reviewed' WHERE id=188083",
            "UPDATE prices SET notes=CAST(notes AS BLOB) WHERE id=188083",
            "UPDATE prices SET extra_json='{\"snapshot_owner\":\"foreign\"}' WHERE id=188083",
            "UPDATE current_prices SET price_id=1 WHERE trader_id=1096 AND material_id=3",
            "UPDATE current_prices SET trader_id=1438 WHERE trader_id=1096 AND material_id=4942",
            "UPDATE current_prices SET material_id=2 WHERE trader_id=1096 AND material_id=3",
            "UPDATE current_prices SET variant='new' WHERE trader_id=1096 AND material_id=3",
            "UPDATE current_prices SET updated_at='2026-12-09T09:00:00Z' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET accepts=0 WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET valid_from='2026-12-01' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET valid_to='2026-12-31' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET observed_at='2026-12-10T00:00:00Z' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET updated_at='2026-12-10T00:00:00Z' WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET material_id=9 WHERE trader_id=1096 AND material_id=3",
            "UPDATE trader_materials SET trader_id=1438 WHERE trader_id=1096 AND material_id=4942",
            "DELETE FROM current_prices WHERE trader_id=1096 AND material_id=3",
            "DELETE FROM current_prices WHERE trader_id=1438 AND material_id=3 AND variant='Bremsscheiben'",
            "DELETE FROM trader_materials WHERE trader_id=1096 AND material_id=3",
            "DELETE FROM trader_materials WHERE trader_id=1438 AND material_id=14",
            "DELETE FROM current_prices; DELETE FROM trader_materials",
            "DELETE FROM prices WHERE id=1",
            "UPDATE prices SET observed_at='2026-12-08T21:13:30.566058965+00:00' WHERE id=188083",
            "INSERT INTO article_acceptance_owners VALUES(1096,3,'https://independent.example/','other','independent','2026-12-08T00:00:00Z')",
            "INSERT INTO source_article_snapshots(trader_id,source_url,owner,observed_at,manifest_json) VALUES(1438,'https://independent.example/','other','2026-12-08T00:00:00Z','{}')",
            "ALTER TABLE prices ADD COLUMN future_metadata TEXT",
            "ALTER TABLE trader_materials ADD COLUMN future_metadata TEXT",
        ];
        for change in changes {
            let (_dir, db, bonn) = setup("pur-exact-guards", Some(RECAPTURED_AT), false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(change).unwrap();
            let before = state(&db);
            assert!(
                db.record_pur_bonn_snapshot(
                    &prepared.prices(bonn, NOW),
                    &prepared.acceptances(&db)
                )
                .is_err(),
                "{change}"
            );
            assert_eq!(state(&db), before, "guard failure must not write: {change}");
        }
    }

    #[test]
    fn pur_bonn_fresh_database_and_restart_preserve_idempotence_and_reject_all_replays() {
        let (dir, db, bonn) = setup("pur-fresh-restart", None, true);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        let prices = prepared.prices(bonn, NOW);
        let result = db.record_pur_bonn_snapshot(&prices, &acceptances).unwrap();
        assert_eq!(
            result,
            PurBonnSnapshotResult {
                recorded_prices: 25,
                retired_hannover_prices: 0,
                retired_bonn_prices: 0,
                withdrawn_hannover_acceptances: 0
            }
        );
        assert_eq!(db.counts().unwrap().prices, 25);
        let before = state(&db);
        drop(db);
        let db = PublicDb::open(dir.path()).unwrap();
        db.record_pur_bonn_snapshot(
            &prepared.prices(bonn, "2026-12-09T07:30:00.000000000Z"),
            &acceptances,
        )
        .unwrap();
        assert_eq!(state(&db), before);
        assert!(db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-09T07:29:59.999999999Z"),
                &acceptances
            )
            .is_err());
        let mut conflicting = prepared.prices(bonn, NOW);
        conflicting[0].price = 171.0;
        conflicting[0].notes = "FE-Guss (171.000 EUR/t; Stand 08.12.2026)";
        assert!(db
            .record_pur_bonn_snapshot(&conflicting, &acceptances)
            .is_err());
        for (trader, mappings) in [
            (31, &prepared.mappings.hannover),
            (bonn, &prepared.mappings.bonn),
        ] {
            for mapping in mappings {
                for source in [URL, OLD_URL] {
                    let mut quotes = prepared.prices(bonn, "2026-12-10T00:00:00Z");
                    let p = &mut quotes[0];
                    p.trader_id = trader;
                    p.material_id = db.find_material_id(&mapping.2).unwrap().unwrap();
                    p.variant = &mapping.3;
                    p.source_url = source;
                    assert!(
                        db.record_price(p).is_err(),
                        "replay {trader}/{} /{}",
                        mapping.2,
                        mapping.3
                    );
                }
            }
        }
        assert_eq!(state(&db), before);
        // After the first fresh observations, ordinary unchanged-value refresh
        // only touches those contract-owned IDs; it never appends duplicates.
        let later = prepared.prices(bonn, "2026-12-09T07:30:00.000000001Z");
        db.record_pur_bonn_snapshot(&later, &acceptances).unwrap();
        assert_eq!(db.counts().unwrap().prices, 25);
        let after = state(&db);
        db.record_pur_bonn_snapshot(&later, &acceptances).unwrap();
        assert_eq!(state(&db), after);
        let mut changed = prepared.prices(bonn, "2026-12-09T07:30:00.000000002Z");
        changed[0].price = 171.0;
        changed[0].notes = "FE-Guss (171.000 EUR/t; Stand 08.12.2026)";
        db.record_pur_bonn_snapshot(&changed, &acceptances).unwrap();
        assert_eq!(
            db.counts().unwrap().prices,
            26,
            "only a changed value appends an observation"
        );
        assert_eq!(
            db.test_query("SELECT preimage_json,decided_at,manifest_id FROM pur_bonn_cutovers")[0]
                [2],
            "pur-bonn-fresh-v1"
        );
    }

    #[test]
    fn pur_bonn_batch_validation_is_complete_and_atomic() {
        let (_dir, db, bonn) = setup("pur-batch-contract", None, false);
        let prepared = Prepared::new(&db);
        let before = state(&db);
        for case in [
            "incomplete",
            "duplicate",
            "trader",
            "material",
            "variant",
            "negative",
            "nan",
            "source",
            "currency",
            "unit",
            "kind",
            "min",
            "max",
            "confidence",
            "unpublished",
            "source_type",
            "extra",
            "note-date",
            "note-value",
            "observed",
            "ingested",
            "publication",
            "missing-date",
            "future-date",
            "acceptance-missing",
            "acceptance-duplicate",
            "acceptance-condition",
        ] {
            let mut prices = prepared.prices(bonn, NOW);
            let mut acceptances = prepared.acceptances(&db);
            match case {
                "incomplete" => { prices.pop(); },
                "duplicate" => { prices[1].material_id=prices[0].material_id; prices[1].variant=prices[0].variant; },
                "trader" => prices[0].trader_id=1096,
                "material" => prices[0].material_id=14,
                "variant" => prices[0].variant="obsolete",
                "negative" => prices[0].price=-1.0,
                "nan" => prices[0].price=f64::NAN,
                "source" => prices[0].source_url=OLD_URL,
                "currency" => prices[0].currency="USD",
                "unit" => prices[0].unit="EUR/kg",
                "kind" => prices[0].price_kind="upto",
                "min" => prices[0].price_min=Some(0.0),
                "max" => prices[0].price_max=Some(200.0),
                "confidence" => prices[0].confidence=None,
                "unpublished" => prices[0].published=false,
                "source_type" => prices[0].source_type="portal",
                "extra" => prices[0].extra_json="{\"map_v\":2,\"published_at_basis\":\"page_stated\",\"snapshot_owner\":\"foreign\"}",
                "note-date" => prices[0].notes="FE-Guss (170.000 EUR/t; Stand 23.11.2026)",
                "note-value" => prices[0].price=170000.0,
                "observed" => prices[0].observed_at="2026-12-09T07:30:01Z",
                "ingested" => prices[0].ingested_at="2026-12-09T07:30:01Z",
                "publication" => prices[0].published_at=Some("2026-12-09T00:00:00Z"),
                "missing-date" => prices[0].published_at=None,
                "future-date" => { for p in &mut prices { p.published_at=Some("2026-12-10T00:00:00Z"); } },
                "acceptance-missing" => { acceptances.pop(); },
                "acceptance-duplicate" => { acceptances[1]=acceptances[0].clone(); },
                "acceptance-condition" => { acceptances[0].1.clear(); },
                _ => unreachable!(),
            }
            assert!(
                db.record_pur_bonn_snapshot(&prices, &acceptances).is_err(),
                "{case}"
            );
            assert_eq!(state(&db), before, "{case}");
        }
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
    }

    #[test]
    fn pur_bonn_rejects_external_changes_after_restart_without_sweeping_or_repairing_them() {
        for change in [
            "UPDATE prices SET source_url='https://independent.example/' WHERE id=188106",
            "UPDATE prices SET observed_at='2026-12-20T00:00:00Z' WHERE id=188106",
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1438 AND material_id=3",
            "DELETE FROM current_prices WHERE trader_id=1438 AND material_id=3 AND variant=''",
            "INSERT INTO trader_materials VALUES(1096,3,1,'independent evidence',NULL,NULL,'2026-12-09T08:00:00Z','2026-12-09T08:00:00Z')",
        ] {
            let (dir,db,bonn) = setup("pur-postimage-guards",Some(RECAPTURED_AT),false);
            let prepared = Prepared::new(&db);
            db.record_pur_bonn_snapshot(&prepared.prices(bonn,NOW),&prepared.acceptances(&db)).unwrap();
            db.lock().unwrap().execute_batch(change).unwrap();
            let before = state(&db);
            drop(db);
            let db = PublicDb::open(dir.path()).unwrap();
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn,"2026-12-21T00:00:00Z"),&prepared.acceptances(&db)).is_err(),"{change}");
            assert_eq!(state(&db),before,"{change}");
        }
    }

    #[test]
    fn pur_bonn_generic_guard_also_protects_fresh_databases_but_is_branch_scoped() {
        let (_dir, db, bonn) = setup("pur-generic-source-guard", None, false);
        let prepared = Prepared::new(&db);
        let before = state(&db);
        for trader in [bonn, 1096] {
            for url in [URL, OLD_URL] {
                let mut prices = prepared.prices(trader, NOW);
                prices[0].source_url = url;
                assert!(db.record_price(&prices[0]).is_err());
                assert_eq!(state(&db), before);
            }
        }
        // The narrow generic guard does not change unrelated traders' APIs.
        // But an unexpected owner of this source blocks the typed correction.
        db.lock().unwrap().execute(
            "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
             VALUES(2000,'other-public-trader','Other','2026-09-29T00:00:00Z','2026-09-29T00:00:00Z')",
            [],
        ).unwrap();
        let unrelated = prepared.prices(2000, NOW);
        db.record_price(&unrelated[0]).unwrap();
        let before = state(&db);
        assert!(db
            .record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db),)
            .is_err());
        assert_eq!(state(&db), before);
    }

    #[test]
    fn pur_bonn_fresh_scope_can_omit_hannover_and_later_refresh_never_rewrites_legacy_ids() {
        let (_dir, db, bonn) = setup("pur-fresh-no-hannover", None, true);
        db.lock()
            .unwrap()
            .execute("DELETE FROM traders WHERE id=31", [])
            .unwrap();
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        assert_eq!(
            db.test_query("SELECT hannover_trader_id FROM pur_bonn_cutovers")[0][0],
            Value::Null
        );

        let (_dir, db, bonn) = setup("pur-later-original-history", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        let original = db.test_query("SELECT * FROM prices ORDER BY id");
        let acceptances = prepared.acceptances(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
            .unwrap();
        let corrections =
            db.test_query("SELECT * FROM pur_bonn_price_corrections ORDER BY price_id");
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-09T08:00:00Z"), &acceptances)
            .unwrap();
        assert_eq!(db.counts().unwrap().prices, 141);
        let mut changed = prepared.prices(bonn, "2026-12-09T09:00:00Z");
        changed[3].price = 88.0;
        changed[3].notes =
            "Kupfer blank (Millberry) (88000.000 EUR/t = 88.00 EUR/kg; Stand 08.12.2026)";
        db.record_pur_bonn_snapshot(&changed, &acceptances).unwrap();
        assert_eq!(db.counts().unwrap().prices, 142);
        assert_eq!(
            db.test_query("SELECT * FROM prices WHERE id<=188105 ORDER BY id"),
            original
        );
        assert_eq!(
            db.test_query("SELECT * FROM pur_bonn_price_corrections ORDER BY price_id"),
            corrections
        );
    }

    #[test]
    fn pur_bonn_r1_stale_acceptance_replay_must_not_resurrect_withdrawn_hannover_claim() {
        let (_dir, db, bonn) = setup("pur-r1-stale-acceptance", Some(HISTORICAL_AT), false);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(
            &prepared.prices(bonn, "2026-12-09T08:00:00+00:00"),
            &prepared.acceptances(&db),
        )
        .unwrap();
        assert_eq!(db.existing_acceptance(1096, 3).unwrap(), None);
        let before = state(&db);
        let result = db.set_acceptance(1096, 3, true, "", None, None, HISTORICAL_AT, HISTORICAL_AT);
        assert!(
            result.is_err(),
            "STALE REPLAY ACCEPTED; current acceptance after replay: {:?}",
            db.existing_acceptance(1096, 3).unwrap()
        );
        assert_eq!(state(&db), before);
    }

    #[test]
    fn pur_bonn_r1_acceptance_boundaries_cover_all_final_keys_and_survive_restart() {
        let (dir, db, bonn) = setup("pur-r1-acceptance-boundaries", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
            .unwrap();
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-09T08:00:00Z"), &acceptances)
            .unwrap();
        let before = state(&db);
        drop(db);
        let db = PublicDb::open(dir.path()).unwrap();
        for (trader, stale_times) in [
            (
                bonn,
                [
                    BONN_AT,
                    NOW,
                    "2026-12-09T08:00:00Z",
                    "2026-12-09T08:00:00.000000000+00:00",
                ],
            ),
            (
                1096,
                [
                    HISTORICAL_AT,
                    "2026-12-09T07:29:59.999999999Z",
                    "2026-12-09T07:30:00Z",
                    "2026-12-09T07:30:00.000000000+00:00",
                ],
            ),
        ] {
            for (material, _) in &acceptances {
                for observed in stale_times {
                    for accepts in [true, false] {
                        assert!(db.set_acceptance(trader,*material,accepts,"stale external rewrite",
                            Some("old validity"),Some("old validity"),observed,"2026-12-10T00:00:00Z").is_err(),
                            "accepted stale {trader}/{material}, observed={observed}, accepts={accepts}");
                        assert_eq!(
                            state(&db),
                            before,
                            "stale acceptance must not modify any surface"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn pur_bonn_r1_preserves_newer_independent_evidence_and_checks_existing_update_time() {
        let (_dir, db, bonn) = setup("pur-r1-newer-acceptance", None, true);
        let prepared = Prepared::new(&db);
        let acceptances = prepared.acceptances(&db);
        let material = db
            .find_material_id("eisenschrott-gussbruch")
            .unwrap()
            .unwrap();
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &acceptances)
            .unwrap();
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-09T08:00:00Z"), &acceptances)
            .unwrap();
        // Hannover uses the original withdrawal boundary, NOT the moving Bonn
        // refresh boundary. A later independent observation remains writable.
        db.set_acceptance(
            31,
            material,
            true,
            "independent Hannover evidence; owner review required",
            Some("2026-12-01"),
            Some("2027-01-01"),
            "2026-12-09T07:45:00Z",
            "2026-12-09T08:01:00Z",
        )
        .unwrap();
        db.set_acceptance(
            bonn,
            material,
            false,
            "independent Bonn evidence; owner review required",
            Some("2026-12-01"),
            Some("2027-01-01"),
            "2026-12-09T08:05:00Z",
            "2026-12-09T08:12:00Z",
        )
        .unwrap();
        for (trader, stale_pairs) in [
            (
                31,
                [
                    ("2026-12-09T07:44:59.999999999Z", "2026-12-09T09:00:00Z"),
                    (
                        "2026-12-09T07:45:00.000000000+00:00",
                        "2026-12-09T09:00:00Z",
                    ),
                    ("2026-12-09T07:46:00Z", "2026-12-09T08:00:59.999999999Z"),
                ],
            ),
            (
                bonn,
                [
                    ("2026-12-09T08:04:59.999999999Z", "2026-12-09T09:00:00Z"),
                    (
                        "2026-12-09T08:05:00.000000000+00:00",
                        "2026-12-09T09:00:00Z",
                    ),
                    ("2026-12-09T08:06:00Z", "2026-12-09T08:11:59.999999999Z"),
                ],
            ),
        ] {
            let before = state(&db);
            for (observed, updated) in stale_pairs {
                assert!(
                    db.set_acceptance(
                        trader,
                        material,
                        true,
                        "older replay",
                        None,
                        None,
                        observed,
                        updated
                    )
                    .is_err(),
                    "{trader}/{observed}/{updated}"
                );
                assert_eq!(state(&db), before);
            }
        }
        for (trader, observed, updated) in [
            (31, "2026-12-09T07:50:00Z", "2026-12-09T08:02:00Z"),
            (bonn, "2026-12-09T08:10:00Z", "2026-12-09T08:15:00Z"),
            // Equal processing times remain valid when observation advances.
            (31, "2026-12-09T07:55:00Z", "2026-12-09T08:02:00Z"),
            (bonn, "2026-12-09T08:11:00Z", "2026-12-09T08:15:00Z"),
        ] {
            db.set_acceptance(
                trader,
                material,
                true,
                "genuinely later independent evidence",
                None,
                None,
                observed,
                updated,
            )
            .unwrap();
            assert_eq!(
                db.existing_acceptance(trader, material).unwrap(),
                Some((true, "genuinely later independent evidence".into()))
            );
        }
        let before = state(&db);
        assert!(db
            .record_pur_bonn_snapshot(&prepared.prices(bonn, "2026-12-10T00:00:00Z"), &acceptances)
            .is_err());
        assert_eq!(
            state(&db),
            before,
            "typed snapshot must preserve external evidence for owner review"
        );
    }

    #[test]
    fn pur_bonn_r1_acceptance_timestamp_validation_is_scoped_and_errors_are_inert() {
        let (_dir, db, bonn) = setup("pur-r1-acceptance-utc", None, true);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        let material = db
            .find_material_id("eisenschrott-gussbruch")
            .unwrap()
            .unwrap();
        let before = state(&db);
        for trader in [bonn, 31] {
            for (observed, updated) in [
                ("not a timestamp", "2026-12-09T10:00:00Z"),
                ("2026-12-09T09:00:00+01:00", "2026-12-09T10:00:00Z"),
                ("2026-12-09T09:00:00.0000000001Z", "2026-12-09T10:00:00Z"),
                ("2026-02-30T09:00:00Z", "2026-12-09T10:00:00Z"),
                ("2026-12-09T09:00:60Z", "2026-12-09T10:00:00Z"),
                ("2026-12-09T09:00:00Z", "not a timestamp"),
                ("2026-12-09T09:00:00Z", "2026-12-09T10:00:00+01:00"),
                ("2026-12-09T09:00:00Z", "2026-12-09T10:00:00.0000000001Z"),
                ("2026-12-09T09:00:00Z", "2026-12-09T08:59:59.999999999Z"),
            ] {
                assert!(
                    db.set_acceptance(
                        trader,
                        material,
                        true,
                        "invalid time",
                        None,
                        None,
                        observed,
                        updated
                    )
                    .is_err(),
                    "{trader}/{observed}/{updated}"
                );
                assert_eq!(state(&db), before);
            }
        }
        // Do not change the generic API's historical timestamp/overwrite
        // semantics for the three separate Bonn legacy keys or other traders.
        db.lock()
            .unwrap()
            .execute(
                "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
             VALUES(1000,'unrelated','Unrelated','now','now')",
                [],
            )
            .unwrap();
        let legacy = ["aluminium-profile", "zinn", "kabel-kupfer"];
        for trader in [bonn, 31] {
            for slug in legacy {
                let mid = db.find_material_id(slug).unwrap().unwrap();
                db.set_acceptance(
                    trader,
                    mid,
                    true,
                    "unrelated",
                    Some("from"),
                    Some("to"),
                    "not UTC",
                    "not UTC",
                )
                .unwrap();
                db.set_acceptance(
                    trader,
                    mid,
                    false,
                    "unrelated replacement",
                    None,
                    None,
                    "earlier",
                    "earlier",
                )
                .unwrap();
                assert_eq!(
                    db.existing_acceptance(trader, mid).unwrap(),
                    Some((false, "unrelated replacement".into()))
                );
            }
        }
        db.set_acceptance(
            1000,
            material,
            true,
            "unrelated trader",
            None,
            None,
            "old",
            "older",
        )
        .unwrap();
        assert_eq!(
            db.existing_acceptance(1000, material).unwrap(),
            Some((true, "unrelated trader".into()))
        );
        let (_dir, db, _) = setup("pur-r1-before-cutover-semantics", None, false);
        db.set_acceptance(
            1096,
            3,
            true,
            "pre-cutover API unchanged",
            None,
            None,
            "old",
            "older",
        )
        .unwrap();
        assert!(db.test_query("SELECT * FROM pur_bonn_cutovers").is_empty());
    }

    #[test]
    fn pur_bonn_r1_acceptance_write_errors_roll_back_trigger_side_effects_and_sequence() {
        let (_dir, db, bonn) = setup("pur-r1-acceptance-rollback", None, true);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        let material = db
            .find_material_id("eisenschrott-gussbruch")
            .unwrap()
            .unwrap();
        // RAISE(FAIL), unlike ABORT, preserves preceding trigger mutations in
        // its statement. The API's transaction must roll all of them back.
        db.lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER acceptance_fail BEFORE INSERT ON trader_materials BEGIN
                UPDATE pur_bonn_cutovers SET disposition='unexpected trigger mutation';
                INSERT INTO prices(trader_id,material_id,variant,price,observed_at,ingested_at)
                  VALUES(NEW.trader_id,NEW.material_id,'trigger side effect',999,'now','now');
                SELECT RAISE(FAIL,'injected acceptance write failure');
             END;",
            )
            .unwrap();
        for trader in [bonn, 31] {
            let before = state(&db);
            assert!(db
                .set_acceptance(
                    trader,
                    material,
                    true,
                    "later independent evidence",
                    None,
                    None,
                    "2026-12-09T09:00:00Z",
                    "2026-12-09T10:00:00Z"
                )
                .is_err());
            assert_eq!(
                state(&db),
                before,
                "price/acceptance/ledger/sequence side effects must roll back"
            );
        }
        db.lock()
            .unwrap()
            .execute_batch("DROP TRIGGER acceptance_fail")
            .unwrap();
        db.set_acceptance(
            31,
            material,
            true,
            "later independent evidence",
            None,
            None,
            "2026-12-09T09:00:00Z",
            "2026-12-09T10:00:00Z",
        )
        .unwrap();
    }

    #[test]
    fn pur_bonn_r1_acceptance_guard_reads_after_external_writer_commits() {
        use std::sync::{mpsc, Arc, Mutex};
        use std::time::Duration;

        static HANDSHAKE: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>> = Mutex::new(None);
        fn wait_for_external_commit(_: i32) -> bool {
            let Some((entered, resume)) = HANDSHAKE.lock().unwrap().take() else {
                return false;
            };
            entered.send(()).is_ok() && resume.recv_timeout(Duration::from_secs(5)).is_ok()
        }
        let (dir, db, bonn) = setup("pur-r1-acceptance-external-writer", None, true);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        let material = db
            .find_material_id("eisenschrott-gussbruch")
            .unwrap()
            .unwrap();
        let mut expected = state(&db);
        let mut external = Connection::open(dir.path().join("public.db")).unwrap();
        let external_tx = external
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        external_tx
            .execute(
                "UPDATE trader_materials SET conditions='newer external evidence',
             observed_at='2026-12-09T12:00:00Z',updated_at='2026-12-09T12:01:00Z'
             WHERE trader_id=?1 AND material_id=?2",
                params![bonn, material],
            )
            .unwrap();
        let row = expected[2]
            .iter_mut()
            .find(|r| r[0] == bonn && r[1] == material)
            .unwrap();
        row[3] = json!("newer external evidence");
        row[6] = json!("2026-12-09T12:00:00Z");
        row[7] = json!("2026-12-09T12:01:00Z");

        let (entered_tx, entered_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        *HANDSHAKE.lock().unwrap() = Some((entered_tx, resume_rx));
        db.lock()
            .unwrap()
            .busy_handler(Some(wait_for_external_commit))
            .unwrap();
        let db = Arc::new(db);
        let caller = Arc::clone(&db);
        let writer = std::thread::spawn(move || {
            caller.set_acceptance(
                bonn,
                material,
                true,
                "older concurrent acceptance",
                None,
                None,
                "2026-12-09T10:00:00Z",
                "2026-12-09T10:05:00Z",
            )
        });
        // No sleeps/polling: the connection's first write-lock contention gives
        // a deterministic rendezvous with the uncommitted external writer.
        entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        external_tx.commit().unwrap();
        resume_tx.send(()).unwrap();
        assert!(
            writer.join().unwrap().is_err(),
            "must prove chronology after acquiring the write lock"
        );
        db.lock().unwrap().busy_handler(None).unwrap();
        assert_eq!(
            state(&db),
            expected,
            "only the newer external commit may remain"
        );
    }

    #[test]
    fn pur_bonn_r2_empty_scope_cannot_disable_acceptance_replay_guard() {
        let (_dir, db, bonn) = setup("pur-r2-empty-control", Some(RECAPTURED_AT), false);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        db.lock()
            .unwrap()
            .execute("UPDATE pur_bonn_cutovers SET latest_batch_json='{}'", [])
            .unwrap();
        let before = state(&db);
        for trader in [1096, bonn] {
            assert!(
                db.set_acceptance(
                    trader,
                    3,
                    true,
                    "stale after damaged legacy scope",
                    None,
                    None,
                    HISTORICAL_AT,
                    "2026-12-10T00:00:00Z"
                )
                .is_err(),
                "damaged persisted scope allowed replay for {trader}: {:?}",
                db.existing_acceptance(trader, 3).unwrap()
            );
            assert_eq!(state(&db), before);
        }
    }

    #[test]
    fn pur_bonn_v3_owner_reviewed_timestamp_matches_complete_legacy_population() {
        let (_dir, db, bonn) = setup("pur-v3-reviewed-preimage", Some(REVIEWED_V3_AT), false);
        let prepared = Prepared::new(&db);
        let result = db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-09T12:00:00Z"),
                &prepared.acceptances(&db),
            )
            .unwrap();
        assert_eq!(
            result,
            PurBonnSnapshotResult {
                recorded_prices: 25,
                retired_hannover_prices: 25,
                retired_bonn_prices: 10,
                withdrawn_hannover_acceptances: 24
            }
        );
        assert_eq!(
            db.test_query("SELECT manifest_id FROM pur_bonn_cutovers")[0][0],
            "pur-bonn-20261209-v3"
        );
    }

    #[test]
    fn pur_bonn_v4_owner_reviewed_timestamp_matches_complete_legacy_population() {
        let (_dir, db, bonn) = setup("pur-v4-reviewed-preimage", Some(REVIEWED_V4_AT), false);
        let prepared = Prepared::new(&db);
        let result = db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-09T18:00:00Z"),
                &prepared.acceptances(&db),
            )
            .unwrap();
        assert_eq!(
            result,
            PurBonnSnapshotResult {
                recorded_prices: 25,
                retired_hannover_prices: 25,
                retired_bonn_prices: 10,
                withdrawn_hannover_acceptances: 24
            }
        );
        assert_eq!(
            db.test_query("SELECT manifest_id FROM pur_bonn_cutovers")[0][0],
            "pur-bonn-20261209-v4"
        );
    }

    #[test]
    fn pur_bonn_v5_owner_reviewed_december9_timestamp_matches_complete_legacy_population() {
        let (_dir, db, bonn) = setup("pur-v5-reviewed-preimage", Some(REVIEWED_V5_AT), false);
        let prepared = Prepared::new(&db);
        let result = db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-10T00:30:00Z"),
                &prepared.acceptances(&db),
            )
            .unwrap();
        assert_eq!(
            result,
            PurBonnSnapshotResult {
                recorded_prices: 25,
                retired_hannover_prices: 25,
                retired_bonn_prices: 10,
                withdrawn_hannover_acceptances: 24
            }
        );
        assert_eq!(
            db.test_query("SELECT manifest_id FROM pur_bonn_cutovers")[0][0],
            "pur-bonn-20261209-v5"
        );
    }

    #[test]
    fn pur_bonn_v6_reviewed_refresh_preserves_history_and_records_exact_manifest() {
        let at = "2026-12-17T23:22:39.930298563+00:00";
        let (_dir, db, bonn) = setup("pur-v6-reviewed-preimage", Some(at), false);
        let prepared = Prepared::new(&db);
        let before = state(&db);
        let preimage = population(&db.lock().unwrap(), bonn, Some(1096))
            .unwrap()
            .to_string();
        let result = db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-18T02:00:00Z"),
                &prepared.acceptances(&db),
            )
            .unwrap();
        assert_eq!(
            result,
            PurBonnSnapshotResult {
                recorded_prices: 25,
                retired_hannover_prices: 25,
                retired_bonn_prices: 10,
                withdrawn_hannover_acceptances: 24
            }
        );
        assert_eq!(
            db.test_query("SELECT * FROM prices WHERE id<=188105 ORDER BY id"),
            before[0]
        );
        assert_eq!(
            db.test_query("SELECT manifest_id,preimage_json FROM pur_bonn_cutovers"),
            vec![vec![json!("pur-bonn-20261217-v6"), json!(preimage)]]
        );
    }

    #[test]
    fn pur_bonn_r2_malformed_control_shape_cannot_hide_scope_from_old_or_new_writes() {
        for legacy_at in [None, Some(RECAPTURED_AT)] {
            let shifted = legacy_at.is_none();
            let (_dir, db, bonn) = setup("pur-r2-control-shape", legacy_at, shifted);
            let hannover = if shifted { 31 } else { 1096 };
            let prepared = Prepared::new(&db);
            db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
                .unwrap();
            let raw = db.test_query("SELECT latest_batch_json FROM pur_bonn_cutovers")[0][0]
                .as_str()
                .unwrap()
                .to_owned();
            let valid: Value = serde_json::from_str(&raw).unwrap();
            let mut faults: Vec<(String, String)> =
                ["{}", "null", "[]", "true", "\"scope\"", "not-json"]
                    .into_iter()
                    .map(|s| (s.into(), s.into()))
                    .collect();
            faults.push((
                "root sequence".into(),
                json!([
                    valid["at"],
                    valid["published"],
                    valid["prices"],
                    valid["acceptances"]
                ])
                .to_string(),
            ));
            for field in ["at", "published", "prices", "acceptances"] {
                let mut fault = valid.clone();
                fault.as_object_mut().unwrap().remove(field);
                faults.push((format!("missing {field}"), fault.to_string()));
            }
            for case in [
                "null acceptances",
                "object acceptances",
                "empty acceptances",
                "incomplete acceptances",
                "extra acceptance",
                "duplicate acceptance",
                "unknown catalog ID",
                "wrong catalog scope",
                "string acceptance ID",
                "fractional acceptance ID",
                "null conditions",
                "wrong conditions",
                "numeric conditions",
                "short acceptance tuple",
                "long acceptance tuple",
                "object acceptance",
                "null prices",
                "empty prices",
                "incomplete prices",
                "extra price",
                "wrong price catalog",
                "duplicate price",
                "string price ID",
                "null price",
                "string price",
                "zero price",
                "negative price",
                "null note",
                "empty note",
                "short price tuple",
                "null at",
                "numeric at",
                "invalid at",
                "non UTC at",
                "mismatched at",
                "null published",
                "array published",
                "invalid published",
                "nonmidnight published",
                "future published",
                "unknown field",
            ] {
                let mut fault = valid.clone();
                match case {
                    "null acceptances" => fault["acceptances"] = Value::Null,
                    "object acceptances" => fault["acceptances"] = json!({}),
                    "empty acceptances" => fault["acceptances"] = json!([]),
                    "incomplete acceptances" => {
                        fault["acceptances"].as_array_mut().unwrap().pop();
                    }
                    "extra acceptance" => {
                        let first = fault["acceptances"][0].clone();
                        fault["acceptances"].as_array_mut().unwrap().push(first);
                    }
                    "duplicate acceptance" => {
                        fault["acceptances"][1] = fault["acceptances"][0].clone()
                    }
                    "unknown catalog ID" => fault["acceptances"][0][0] = json!(999999999),
                    "wrong catalog scope" => {
                        fault["acceptances"][0][0] =
                            json!(db.find_material_id("zinn").unwrap().unwrap())
                    }
                    "string acceptance ID" => fault["acceptances"][0][0] = json!("2"),
                    "fractional acceptance ID" => fault["acceptances"][0][0] = json!(2.5),
                    "null conditions" => fault["acceptances"][0][1] = Value::Null,
                    "wrong conditions" => fault["acceptances"][0][1] = json!(""),
                    "numeric conditions" => fault["acceptances"][0][1] = json!(1),
                    "short acceptance tuple" => {
                        fault["acceptances"][0].as_array_mut().unwrap().pop();
                    }
                    "long acceptance tuple" => fault["acceptances"][0]
                        .as_array_mut()
                        .unwrap()
                        .push(json!("extra")),
                    "object acceptance" => {
                        fault["acceptances"][0] = json!({"material_id":2,"conditions":""})
                    }
                    "null prices" => fault["prices"] = Value::Null,
                    "empty prices" => fault["prices"] = json!([]),
                    "incomplete prices" => {
                        fault["prices"].as_array_mut().unwrap().pop();
                    }
                    "extra price" => {
                        let first = fault["prices"][0].clone();
                        fault["prices"].as_array_mut().unwrap().push(first);
                    }
                    "wrong price catalog" => {
                        fault["prices"][0][0] = json!(db.find_material_id("zinn").unwrap().unwrap())
                    }
                    "duplicate price" => fault["prices"][1] = fault["prices"][0].clone(),
                    "string price ID" => fault["prices"][0][0] = json!("11"),
                    "null price" => fault["prices"][0][1] = Value::Null,
                    "string price" => fault["prices"][0][1] = json!("1.4"),
                    "zero price" => fault["prices"][0][1] = json!(0),
                    "negative price" => fault["prices"][0][1] = json!(-1),
                    "null note" => fault["prices"][0][2] = Value::Null,
                    "empty note" => fault["prices"][0][2] = json!(""),
                    "short price tuple" => {
                        fault["prices"][0].as_array_mut().unwrap().pop();
                    }
                    "null at" => fault["at"] = Value::Null,
                    "numeric at" => fault["at"] = json!(123),
                    "invalid at" => fault["at"] = json!("not UTC"),
                    "non UTC at" => fault["at"] = json!("2026-12-09T08:30:00+01:00"),
                    "mismatched at" => fault["at"] = json!("2026-12-09T07:30:00.000000001Z"),
                    "null published" => fault["published"] = Value::Null,
                    "array published" => fault["published"] = json!([]),
                    "invalid published" => fault["published"] = json!("2026-02-30T00:00:00Z"),
                    "nonmidnight published" => fault["published"] = json!("2026-12-08T12:00:00Z"),
                    "future published" => fault["published"] = json!("2026-12-10T00:00:00Z"),
                    "unknown field" => fault["unknown"] = json!(true),
                    _ => unreachable!(),
                }
                faults.push((case.into(), fault.to_string()));
            }
            // Typed deserialization must reject duplicate root fields too.
            faults.push((
                "duplicate root field".into(),
                raw.replacen("\"at\":", "\"at\":\"2026-12-09T07:30:00Z\",\"at\":", 1),
            ));
            let material = db
                .find_material_id("eisenschrott-gussbruch")
                .unwrap()
                .unwrap();
            let otherwise_unprotected = db.find_material_id("zinn").unwrap().unwrap();
            db.lock()
                .unwrap()
                .execute(
                    "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
                 VALUES(1000,'unrelated-r2','Unrelated','old','old')",
                    [],
                )
                .unwrap();
            for (label, fault) in faults {
                db.lock()
                    .unwrap()
                    .execute(
                        "UPDATE pur_bonn_cutovers SET latest_batch_json=?1",
                        [&fault],
                    )
                    .unwrap();
                let before = state(&db);
                for trader in [bonn, hannover] {
                    // Fail before membership even for an otherwise unrelated
                    // material of an applicable branch: its scope is untrusted.
                    for mid in [material, otherwise_unprotected] {
                        for observed in [HISTORICAL_AT, "2026-12-12T08:10:00Z"] {
                            assert!(
                                db.set_acceptance(
                                    trader,
                                    mid,
                                    true,
                                    "untrusted control must block",
                                    None,
                                    None,
                                    observed,
                                    "2026-12-12T09:00:00Z"
                                )
                                .is_err(),
                                "{label}/{trader}/{mid}/{observed}"
                            );
                            assert_eq!(state(&db), before, "{label}: complete rollback state");
                        }
                    }
                }
                db.set_acceptance(
                    1000,
                    material,
                    true,
                    "unrelated semantics",
                    None,
                    None,
                    "old",
                    "older",
                )
                .unwrap();
                assert_eq!(
                    db.existing_acceptance(1000, material).unwrap(),
                    Some((true, "unrelated semantics".into()))
                );
                assert_eq!(
                    db.test_query("SELECT latest_batch_json FROM pur_bonn_cutovers")[0][0],
                    fault
                );
            }
        }
    }

    #[test]
    fn pur_bonn_r2_control_time_columns_are_consistent_and_valid_scope_allows_newer_evidence() {
        let (_dir, db, bonn) = setup("pur-r2-durable-control-time", None, true);
        let prepared = Prepared::new(&db);
        db.record_pur_bonn_snapshot(&prepared.prices(bonn, NOW), &prepared.acceptances(&db))
            .unwrap();
        let raw = db.test_query("SELECT latest_batch_json FROM pur_bonn_cutovers")[0][0]
            .as_str()
            .unwrap()
            .to_owned();
        let material = db
            .find_material_id("eisenschrott-gussbruch")
            .unwrap()
            .unwrap();
        for (column, value) in [
            ("decided_at", "not UTC"),
            ("latest_observed_at", "not UTC"),
            ("decided_at", "2026-12-10T00:00:00Z"),
            ("latest_observed_at", "2026-12-09T07:30:00.000000001Z"),
        ] {
            db.lock()
                .unwrap()
                .execute(
                    "UPDATE pur_bonn_cutovers SET decided_at=?1,latest_observed_at=?1",
                    [utc_key(NOW).unwrap()],
                )
                .unwrap();
            db.lock()
                .unwrap()
                .execute(
                    &format!("UPDATE pur_bonn_cutovers SET {column}=?1"),
                    [value],
                )
                .unwrap();
            let before = state(&db);
            for trader in [bonn, 31] {
                assert!(db
                    .set_acceptance(
                        trader,
                        material,
                        true,
                        "later",
                        None,
                        None,
                        "2026-12-12T08:10:00Z",
                        "2026-12-12T09:00:00Z"
                    )
                    .is_err());
                assert_eq!(state(&db), before);
            }
        }
        // Equivalent UTC spellings and JSON whitespace are not corruption.
        let mut valid: Value = serde_json::from_str(&raw).unwrap();
        valid["at"] = json!("2026-12-09T07:30:00Z");
        valid["published"] = json!("2026-12-08T00:00:00Z");
        db.lock().unwrap().execute(
            "UPDATE pur_bonn_cutovers SET decided_at=?1,latest_observed_at=?1,latest_batch_json=?2",
            params![utc_key(NOW).unwrap(),serde_json::to_string_pretty(&valid).unwrap()],
        ).unwrap();
        for trader in [bonn, 31] {
            db.set_acceptance(
                trader,
                material,
                true,
                "newer matched evidence",
                None,
                None,
                "2026-12-09T08:05:00Z",
                "2026-12-09T08:12:00Z",
            )
            .unwrap();
            db.set_acceptance(
                trader,
                material,
                true,
                "newer matched observation",
                None,
                None,
                "2026-12-09T08:10:00Z",
                "2026-12-09T08:15:00Z",
            )
            .unwrap();
        }
        let before = state(&db);
        assert!(db
            .record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-10T00:00:00Z"),
                &prepared.acceptances(&db),
            )
            .is_err());
        assert_eq!(
            state(&db),
            before,
            "external evidence must remain for owner review"
        );
    }

    #[test]
    fn pur_bonn_v3_refuses_mixed_unknown_or_otherwise_changed_preimages() {
        for change in [
            format!("UPDATE prices SET observed_at='{RECAPTURED_AT}' WHERE id=188083"),
            format!("UPDATE prices SET ingested_at='{RECAPTURED_AT}' WHERE id=188083"),
            format!("UPDATE trader_materials SET observed_at='{RECAPTURED_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE trader_materials SET updated_at='{RECAPTURED_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE prices SET observed_at='{RECAPTURED_AT}',ingested_at='{RECAPTURED_AT}' WHERE trader_id=1096"),
            format!("UPDATE trader_materials SET observed_at='{RECAPTURED_AT}',updated_at='{RECAPTURED_AT}' WHERE trader_id=1096"),
            "UPDATE prices SET observed_at='2026-12-09T09:19:55.610677741+00:00',ingested_at='2026-12-09T09:19:55.610677741+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T09:19:55.610677741+00:00',updated_at='2026-12-09T09:19:55.610677741+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-09T09:19:55.610677739+00:00',ingested_at='2026-12-09T09:19:55.610677739+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T09:19:55.610677739+00:00',updated_at='2026-12-09T09:19:55.610677739+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET price=171 WHERE id=188083".into(),
            "UPDATE prices SET published_at='2026-12-09T00:00:00Z' WHERE id=188083".into(),
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3".into(),
            "UPDATE current_prices SET price_id=1 WHERE trader_id=1096 AND material_id=3".into(),
            "DELETE FROM prices WHERE id=1".into(),
            format!("UPDATE prices SET observed_at='{REVIEWED_V3_AT}' WHERE id=123553"),
        ] {
            let (_dir,db,bonn) = setup("pur-v3-exact-only",Some(REVIEWED_V3_AT),false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(&change).unwrap();
            let before = state(&db);
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn,"2026-12-09T12:00:00Z"),&prepared.acceptances(&db),
            ).is_err(),"{change}");
            assert_eq!(state(&db),before,"{change}");
        }
    }

    #[test]
    fn pur_bonn_v4_refuses_mixed_unknown_or_otherwise_changed_preimages() {
        for change in [
            format!("UPDATE prices SET observed_at='{REVIEWED_V3_AT}' WHERE id=188083"),
            format!("UPDATE prices SET ingested_at='{REVIEWED_V3_AT}' WHERE id=188083"),
            format!("UPDATE trader_materials SET observed_at='{REVIEWED_V3_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE trader_materials SET updated_at='{REVIEWED_V3_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE prices SET observed_at='{REVIEWED_V3_AT}',ingested_at='{REVIEWED_V3_AT}' WHERE trader_id=1096"),
            format!("UPDATE trader_materials SET observed_at='{REVIEWED_V3_AT}',updated_at='{REVIEWED_V3_AT}' WHERE trader_id=1096"),
            "UPDATE prices SET observed_at='2026-12-09T15:22:55.445469147+00:00',ingested_at='2026-12-09T15:22:55.445469147+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T15:22:55.445469147+00:00',updated_at='2026-12-09T15:22:55.445469147+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-09T15:22:55.445469145+00:00',ingested_at='2026-12-09T15:22:55.445469145+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T15:22:55.445469145+00:00',updated_at='2026-12-09T15:22:55.445469145+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-09T15:22:56+00:00',ingested_at='2026-12-09T15:22:56+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T15:22:56+00:00',updated_at='2026-12-09T15:22:56+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET price=171 WHERE id=188083".into(),
            "UPDATE prices SET published_at='2026-12-09T00:00:00Z' WHERE id=188083".into(),
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3".into(),
            "UPDATE current_prices SET price_id=1 WHERE trader_id=1096 AND material_id=3".into(),
            "DELETE FROM prices WHERE id=1".into(),
            format!("UPDATE prices SET observed_at='{REVIEWED_V4_AT}' WHERE id=123553"),
        ] {
            let (_dir,db,bonn) = setup("pur-v4-exact-only",Some(REVIEWED_V4_AT),false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(&change).unwrap();
            let before = state(&db);
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn,"2026-12-09T18:00:00Z"),&prepared.acceptances(&db),
            ).is_err(),"{change}");
            assert_eq!(state(&db),before,"{change}");
        }
    }

    #[test]
    fn pur_bonn_v6_refuses_mixed_unknown_adjacent_or_changed_preimages() {
        let at = "2026-12-17T23:22:39.930298563+00:00";
        let previous = "2026-12-09T21:25:51.358612688+00:00";
        for change in [
            format!("UPDATE prices SET observed_at='{previous}' WHERE id=188083"),
            format!("UPDATE prices SET ingested_at='{previous}' WHERE id=188083"),
            format!("UPDATE trader_materials SET observed_at='{previous}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE trader_materials SET updated_at='{previous}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE prices SET observed_at='{previous}',ingested_at='{previous}' WHERE trader_id=1096"),
            format!("UPDATE trader_materials SET observed_at='{previous}',updated_at='{previous}' WHERE trader_id=1096"),
            "UPDATE prices SET observed_at='2026-12-17T23:22:39.930298562+00:00',ingested_at='2026-12-17T23:22:39.930298562+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-17T23:22:39.930298562+00:00',updated_at='2026-12-17T23:22:39.930298562+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-17T23:22:39.930298564+00:00',ingested_at='2026-12-17T23:22:39.930298564+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-17T23:22:39.930298564+00:00',updated_at='2026-12-17T23:22:39.930298564+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-17T23:22:40+00:00',ingested_at='2026-12-17T23:22:40+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-17T23:22:40+00:00',updated_at='2026-12-17T23:22:40+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET price=171 WHERE id=188083".into(),
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3".into(),
            "UPDATE current_prices SET price_id=1 WHERE trader_id=1096 AND material_id=3".into(),
            "DELETE FROM prices WHERE id=1".into(),
            format!("UPDATE prices SET observed_at='{at}' WHERE id=123553"),
        ] {
            let (_dir, db, bonn) = setup("pur-v6-exact-only", Some(at), false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(&change).unwrap();
            let before = state(&db);
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-18T02:00:00Z"), &prepared.acceptances(&db),
            ).is_err(), "{change}");
            assert_eq!(state(&db), before, "{change}");
        }
    }

    #[test]
    fn pur_bonn_v7_refuses_partial_refreshes_and_changed_evidence_without_writes() {
        let unknown = "2026-12-18T05:26:33+00:00";
        for change in [
            format!("UPDATE prices SET observed_at='{REVIEWED_V6_AT}',ingested_at='{REVIEWED_V6_AT}' WHERE trader_id=1096"),
            format!("UPDATE trader_materials SET updated_at='{REVIEWED_V6_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE prices SET observed_at='{unknown}',ingested_at='{unknown}' WHERE trader_id=1096;
                     UPDATE trader_materials SET observed_at='{unknown}',updated_at='{unknown}' WHERE trader_id=1096"),
            "UPDATE prices SET price=price+1 WHERE id=188083".into(),
            "UPDATE current_prices SET updated_at='2026-12-18T05:00:00Z' WHERE price_id=188083".into(),
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3".into(),
            "DELETE FROM prices WHERE id=1".into(),
        ] {
            let (_dir, db, bonn) = setup("pur-v7-exact-only", Some(REVIEWED_V7_AT), false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(&change).unwrap();
            let before = state(&db);
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn, "2026-12-18T07:00:00Z"), &prepared.acceptances(&db),
            ).is_err(), "{change}");
            assert_eq!(state(&db), before, "{change}");
        }
    }

    #[test]
    fn pur_bonn_v5_refuses_mixed_unknown_or_otherwise_changed_preimages() {
        for change in [
            format!("UPDATE prices SET observed_at='{REVIEWED_V4_AT}' WHERE id=188083"),
            format!("UPDATE prices SET ingested_at='{REVIEWED_V4_AT}' WHERE id=188083"),
            format!("UPDATE trader_materials SET observed_at='{REVIEWED_V4_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE trader_materials SET updated_at='{REVIEWED_V4_AT}' WHERE trader_id=1096 AND material_id=3"),
            format!("UPDATE prices SET observed_at='{REVIEWED_V4_AT}',ingested_at='{REVIEWED_V4_AT}' WHERE trader_id=1096"),
            format!("UPDATE trader_materials SET observed_at='{REVIEWED_V4_AT}',updated_at='{REVIEWED_V4_AT}' WHERE trader_id=1096"),
            "UPDATE prices SET observed_at='2026-12-09T21:25:51.358612689+00:00',ingested_at='2026-12-09T21:25:51.358612689+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T21:25:51.358612689+00:00',updated_at='2026-12-09T21:25:51.358612689+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-09T21:25:51.358612687+00:00',ingested_at='2026-12-09T21:25:51.358612687+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T21:25:51.358612687+00:00',updated_at='2026-12-09T21:25:51.358612687+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET observed_at='2026-12-09T21:25:52+00:00',ingested_at='2026-12-09T21:25:52+00:00' WHERE trader_id=1096;
             UPDATE trader_materials SET observed_at='2026-12-09T21:25:52+00:00',updated_at='2026-12-09T21:25:52+00:00' WHERE trader_id=1096".into(),
            "UPDATE prices SET price=171 WHERE id=188083".into(),
            "UPDATE prices SET published_at='2026-12-09T00:00:00Z' WHERE id=188083".into(),
            "UPDATE trader_materials SET conditions='independent evidence' WHERE trader_id=1096 AND material_id=3".into(),
            "UPDATE current_prices SET price_id=1 WHERE trader_id=1096 AND material_id=3".into(),
            "DELETE FROM prices WHERE id=1".into(),
            format!("UPDATE prices SET observed_at='{REVIEWED_V5_AT}' WHERE id=123553"),
        ] {
            let (_dir,db,bonn) = setup("pur-v5-exact-only",Some(REVIEWED_V5_AT),false);
            let prepared = Prepared::new(&db);
            db.lock().unwrap().execute_batch(&change).unwrap();
            let before = state(&db);
            assert!(db.record_pur_bonn_snapshot(
                &prepared.prices(bonn,"2026-12-10T00:30:00Z"),&prepared.acceptances(&db),
            ).is_err(),"{change}");
            assert_eq!(state(&db),before,"{change}");
        }
    }
}
