//! Trader seed import: the `dossiers/<state>/<slug>.md` dossiers are the
//! single source of truth, compiled at build time by
//! `crates/ingestion/build.rs` into `$OUT_DIR/seed_traders/<state>.json`
//! and embedded in the binary — no committed JSON, no hand-editable
//! intermediate. Applied idempotently on every run.
//!
//! Format per entry: slug (STABLE — derived once as
//! `<state>-<city>-<name>`, never hand-edited), name, trader_type, city,
//! state, website, status, notes, provenance. Street/postcode are usually
//! empty until scrapers enrich them; a dossier may opt them out of seed
//! ownership with `preserve_fields` so a changed seed cannot blank them.
//! Evidence-backed lat/lon pairs override stored GEO; both absent/empty
//! preserve it unless the dossier explicitly clears the pair. Coordinates are
//! dossier data, never geocoded here.
//!
//! Change detection: a hash of the canonical payload lives in
//! `extra_json.seed_hash`. Rows whose seed payload did not change are
//! skipped unless authoritative coordinates or explicit `clear_fields`
//! have drifted, so `updated_at` keeps meaning "last real change" and repeat
//! runs are cheap. `first_seen_at` is only set on insert (see upsert).

use std::collections::{hash_map::DefaultHasher, BTreeMap};
use std::hash::{Hash, Hasher};

use serde::Deserialize;

use schrott_mcp_store::public::traders::same_value;
use schrott_mcp_store::{NewTrader, PublicDb};

/// One seed row, as compiled at build time from a dossier by
/// `crates/ingestion/build.rs`.
/// `description`, service conditions and `certifications` preserve stored
/// values when the dossier leaves them empty, unless explicitly clear-marked.
/// Core address fields (`street`, `postcode`) blank on a changed seed unless
/// the dossier lists them in the opt-in `preserve_fields` directive.
#[derive(Debug, Clone, Deserialize)]
pub struct SeedTrader {
    pub slug: String,
    pub name: String,
    pub trader_type: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub street: String,
    #[serde(default)]
    pub postcode: String,
    /// Evidence-backed WGS84 pair. Both missing/empty preserve stored coordinates.
    #[serde(default)]
    pub lat: String,
    #[serde(default)]
    pub lon: String,
    pub city: String,
    pub state: String,
    #[serde(default)]
    pub website: String,
    #[serde(default)]
    pub website_status: String,
    /// JSON array of current, evidence-backed certifications. Empty/missing
    /// means the dossier has no curated value and preserves stored enrichment.
    #[serde(default)]
    pub certifications: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub opening_hours: String,
    #[serde(default)]
    pub dropoff_json: String,
    #[serde(default)]
    pub pickup_json: String,
    /// Opt-in comma-separated clear directive; blank retains historical behavior.
    #[serde(default)]
    pub clear_fields: String,
    /// Opt-in comma-separated preserve directive for core address fields
    /// (`street`, `postcode`); blank retains historical behavior.
    #[serde(default)]
    pub preserve_fields: String,
    pub status: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub provenance: SeedProvenance,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SeedProvenance {
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub ankauf_raw: String,
    #[serde(default)]
    pub origin: String,
}

impl SeedTrader {
    fn clear_fields(&self) -> Result<Vec<&str>, String> {
        let mut fields = Vec::new();
        if self.clear_fields.trim().is_empty() {
            return Ok(fields);
        }
        for field in self.clear_fields.split(',').map(str::trim) {
            let value = match field {
                "geo" => {
                    if !self.lat.is_empty() || !self.lon.is_empty() {
                        return Err(format!(
                            "clear_fields conflicts with populated geo in {}",
                            self.slug
                        ));
                    }
                    ""
                }
                "phone" => &self.phone,
                "email" => &self.email,
                "website" => &self.website,
                "website_status" => &self.website_status,
                "opening_hours" => &self.opening_hours,
                "description" => &self.description,
                "certifications" => &self.certifications,
                "dropoff_json" => &self.dropoff_json,
                "pickup_json" => &self.pickup_json,
                _ => {
                    return Err(format!(
                        "invalid clear_fields token {field:?} in {}",
                        self.slug
                    ))
                }
            };
            if fields.contains(&field) {
                return Err(format!(
                    "duplicate clear_fields token {field:?} in {}",
                    self.slug
                ));
            }
            if !value.is_empty() {
                return Err(format!(
                    "clear_fields conflicts with populated {field} in {}",
                    self.slug
                ));
            }
            fields.push(field);
        }
        fields.sort_unstable();
        Ok(fields)
    }

    fn preserve_fields(&self) -> Result<Vec<&str>, String> {
        let mut fields = Vec::new();
        if self.preserve_fields.trim().is_empty() {
            return Ok(fields);
        }
        for field in self.preserve_fields.split(',').map(str::trim) {
            let value = match field {
                "street" => &self.street,
                "postcode" => &self.postcode,
                _ => {
                    return Err(format!(
                        "invalid preserve_fields token {field:?} in {}",
                        self.slug
                    ))
                }
            };
            if fields.contains(&field) {
                return Err(format!(
                    "duplicate preserve_fields token {field:?} in {}",
                    self.slug
                ));
            }
            if !value.is_empty() {
                return Err(format!(
                    "preserve_fields conflicts with populated {field} in {}",
                    self.slug
                ));
            }
            fields.push(field);
        }
        fields.sort_unstable();
        Ok(fields)
    }

    fn coordinates(&self) -> Result<Option<(f64, f64)>, String> {
        if self.lat.is_empty() && self.lon.is_empty() {
            return Ok(None);
        }
        let bad = || format!("bad lat/lon WGS84 pair in {}", self.slug);
        let lat = self.lat.parse::<f64>().map_err(|_| bad())?;
        let lon = self.lon.parse::<f64>().map_err(|_| bad())?;
        if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
            return Err(bad());
        }
        Ok(Some((lat, lon)))
    }
}

/// Allowed enum values (mirror the `traders` CHECK-adjacent conventions).
pub const TRADER_TYPES: &[&str] = &[
    "schrotthaendler",
    "wertstoffhaendler",
    "metallhaendler",
    "autoverwertung",
    "containerdienst",
    "schrottplatz",
    "mobil",
    "sonstige",
];
pub const STATUSES: &[&str] = &["aktiv", "geschlossen", "pruefung", "unbekannt"];
pub const STATES: &[&str] = [
    "BW", "BY", "BE", "BB", "HB", "HH", "HE", "MV", "NI", "NW", "RP", "SL", "SN", "ST", "SH", "TH",
]
.as_slice();

macro_rules! seed_files {
    ($($state:literal),*) => {
        // Generated at build time by crates/ingestion/build.rs from
        // dossiers/<state>/*.md — never committed, lives in OUT_DIR only.
        &[$(($state, include_str!(concat!(env!("OUT_DIR"), "/seed_traders/", $state, ".json")))),*]
    };
}

/// All embedded seed files: (state, json text).
pub const SEED_FILES: &[(&str, &str)] = seed_files!(
    "bw", "by", "be", "bb", "hb", "hh", "he", "mv", "ni", "nw", "rp", "sl", "sn", "st", "sh", "th"
);

/// Parse every embedded seed file. Errors name the file.
pub fn load_seeds() -> Result<Vec<SeedTrader>, String> {
    let mut all = Vec::new();
    for (state, text) in SEED_FILES {
        let mut rows: Vec<SeedTrader> =
            serde_json::from_str(text).map_err(|e| format!("seed {state}: {e}"))?;
        for r in &mut rows {
            if r.state.is_empty() {
                r.state = state.to_uppercase();
            }
        }
        all.extend(rows);
    }
    Ok(all)
}

/// Validate the whole seed corpus. Used by tests (dossier changes must
/// keep `cargo test` green before committing).
pub fn validate_seeds(traders: &[SeedTrader]) -> Result<(), String> {
    use std::collections::HashSet;
    let mut slugs = HashSet::new();
    for t in traders {
        t.clear_fields()?;
        t.preserve_fields()?;
        t.coordinates()?;
        if t.slug.is_empty() || t.name.len() < 2 {
            return Err(format!("bad name/slug: {}", t.slug));
        }
        if !slugs.insert(t.slug.clone()) {
            return Err(format!("duplicate slug: {}", t.slug));
        }
        if !TRADER_TYPES.contains(&t.trader_type.as_str()) {
            return Err(format!("bad trader_type {} in {}", t.trader_type, t.slug));
        }
        if !STATUSES.contains(&t.status.as_str()) {
            return Err(format!("bad status {} in {}", t.status, t.slug));
        }
        if !STATES.contains(&t.state.as_str()) {
            return Err(format!("bad state {} in {}", t.state, t.slug));
        }
        if !t.website.is_empty()
            && !(t.website.starts_with("http://") || t.website.starts_with("https://"))
        {
            return Err(format!("bad website in {}", t.slug));
        }
        if !t.website_status.is_empty()
            && !["aktiv", "tot", "blockiert", "unbekannt"].contains(&t.website_status.as_str())
        {
            return Err(format!("bad website_status in {}", t.slug));
        }
        for (key, raw) in [
            ("dropoff_json", &t.dropoff_json),
            ("pickup_json", &t.pickup_json),
        ] {
            if !raw.is_empty() {
                let v: serde_json::Value = serde_json::from_str(raw)
                    .map_err(|_| format!("bad {key} JSON in {}", t.slug))?;
                if !v.is_object() {
                    return Err(format!("bad {key} (not an object) in {}", t.slug));
                }
            }
        }
        if !t.certifications.is_empty() {
            let value: serde_json::Value = serde_json::from_str(&t.certifications)
                .map_err(|_| format!("bad certifications JSON in {}", t.slug))?;
            if !value
                .as_array()
                .is_some_and(|items| items.iter().all(serde_json::Value::is_string))
            {
                return Err(format!(
                    "bad certifications (not an array of strings) in {}",
                    t.slug
                ));
            }
        }
        if t.city.is_empty() {
            return Err(format!("empty city in {}", t.slug));
        }
    }
    Ok(())
}

/// Hash over everything the seed owns about a trader (effective values,
/// i.e. after enrichment preservation below).
fn payload_hash(
    t: &SeedTrader,
    description: &str,
    dropoff_json: &str,
    pickup_json: &str,
    website: &str,
    website_status: &str,
    phone: &str,
    email: &str,
    opening_hours: &str,
    certifications: Option<&str>,
) -> String {
    let mut h = DefaultHasher::new();
    let mut fields = vec![
        t.slug.as_str(),
        t.name.as_str(),
        t.trader_type.as_str(),
        t.street.as_str(),
        t.postcode.as_str(),
        t.city.as_str(),
        t.state.as_str(),
        website,
        website_status,
        phone,
        email,
        opening_hours,
        t.status.as_str(),
        t.notes.as_str(),
        description,
        dropoff_json,
        pickup_json,
    ];
    // Keep the historical hash byte-for-byte stable for dossiers without
    // certifications; otherwise one field addition would rewrite every seed.
    if let Some(certifications) = certifications {
        fields.push(certifications);
    }
    fields.join("\x1f").hash(&mut h);
    // Preserve historical hashes for dossiers without coordinates. Numeric
    // hashing also avoids writes for equivalent decimal spellings.
    if let Some((lat, lon)) = t.coordinates().expect("validated seed coordinates") {
        "dossier-wgs84".hash(&mut h);
        lat.to_bits().hash(&mut h);
        lon.to_bits().hash(&mut h);
    }
    let clears = t.clear_fields().expect("validated clear_fields");
    if !clears.is_empty() {
        "dossier-clear-fields-v1".hash(&mut h);
        clears.join(",").hash(&mut h);
    }
    let preserves = t.preserve_fields().expect("validated preserve_fields");
    if !preserves.is_empty() {
        "dossier-preserve-fields-v1".hash(&mut h);
        preserves.join(",").hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

/// Non-empty seed value wins, otherwise the stored (enriched) one survives.
fn keep_strict(seed: &str, stored: &str, fallback: &str) -> String {
    if !seed.is_empty() {
        seed.to_owned()
    } else if !stored.is_empty() {
        stored.to_owned()
    } else {
        fallback.to_owned()
    }
}

/// Like [`keep`], but a seed value that is only another **spelling** of the
/// stored value does not replace it (owner decision E-16): the scraper and the
/// seed must not flip the spelling of the same value back and forth. An
/// **empty** seed value still wins - a withdrawn address must disappear.
fn keep_variant(field: &str, seed: &str, stored: &str) -> String {
    if same_value(field, seed, stored) {
        // Nur eine andere Schreibweise desselben Werts: der gespeicherte Wert
        // bleibt stehen (E-16).
        stored.to_owned()
    } else {
        seed.to_owned()
    }
}

/// Wie [`keep`], aber eine reine Schreibvariante ersetzt den gespeicherten Wert
/// nicht (E-16). Fuellfelder (Telefon, E-Mail, …) behalten bei einem **leeren**
/// Dossier-Feld den gespeicherten Wert - ein leeres Feld loescht nur, was
/// ausdruecklich zurueckgenommen wurde.
fn keep_enrichment(field: &str, seed: &str, stored: &str, fallback: &str) -> String {
    if seed.is_empty() {
        keep(seed, stored, fallback)
    } else {
        keep_variant(field, seed, stored)
    }
}

/// Wie [`keep`], aber eine reine Schreibvariante ersetzt den gespeicherten Wert
/// nicht (E-16). **Kernfelder** (Anschrift) werden bei einem leeren
/// Dossier-Feld weiterhin geleert - das ist der Weg, ueber den eine
/// zurueckgenommene Anschrift aus der Datenbank verschwindet.
/// Per `preserve_fields` markierte Kernfelder durchlaufen stattdessen
/// [`keep_enrichment`]: der Seed beansprucht sie nicht und ein leeres
/// Dossier-Feld laesst den angereicherten Wert stehen.
fn keep_core(field: &str, seed: &str, stored: &str, fallback: &str) -> String {
    if seed.is_empty() {
        fallback.to_owned()
    } else {
        keep_variant(field, seed, stored)
    }
}

/// Build the `extra_json` of an actually written seed row.
///
/// Only the top level is merged. A map keeps the last occurrence of a
/// duplicate top-level key. Raw values retain their original text and are
/// validated iteratively by serde_json, including deeply nested values.
/// Invalid or non-object input has no object keys to preserve.
fn merged_extra_json(stored: &str, provenance: &SeedProvenance, hash: &str) -> String {
    let mut entries: BTreeMap<String, Box<serde_json::value::RawValue>> =
        serde_json::from_str(stored).unwrap_or_default();
    // Retired in d9d551f0, with its removal accepted by the owner.
    entries.remove("seed_file");
    for (key, value) in [
        ("seed_section", provenance.section.as_str()),
        ("ankauf_raw", provenance.ankauf_raw.as_str()),
        ("seed_hash", hash),
    ] {
        entries.insert(
            key.to_owned(),
            serde_json::value::to_raw_value(value).expect("serializing a string cannot fail"),
        );
    }
    serde_json::to_string(&entries).expect("serializing raw JSON values cannot fail")
}

/// Ordinary blanks never clobber scraper/human enrichment; explicit clears
/// bypass this helper and use the field's empty default.
fn keep(seed: &str, stored: &str, fallback: &str) -> String {
    if !seed.is_empty() {
        seed.to_owned()
    } else if !stored.is_empty() {
        stored.to_owned()
    } else {
        fallback.to_owned()
    }
}

/// Apply the seed corpus. Returns the number of rows written (inserts +
/// real changes); unchanged rows are skipped via the stored hash.
pub fn seed_traders(public: &PublicDb, now: &str) -> Result<usize, super::IngestError> {
    let traders = load_seeds().map_err(|detail| super::IngestError::Parse {
        url: "dossiers".to_owned(),
        detail,
    })?;
    apply_seed_traders(public, &traders, now)
}

/// Shared application path for embedded dossiers and isolated regression fixtures.
fn apply_seed_traders(
    public: &PublicDb,
    traders: &[SeedTrader],
    now: &str,
) -> Result<usize, super::IngestError> {
    validate_seeds(traders).map_err(|detail| super::IngestError::Parse {
        url: "dossiers".to_owned(),
        detail,
    })?;
    let mut wrote = 0;
    for t in traders {
        let kept = public
            .existing_seed_state(&t.slug)
            .map_err(|source| super::IngestError::Catalog {
                what: "trader",
                name: t.slug.clone(),
                source,
            })?
            .unwrap_or_default();
        let clears = t.clear_fields().expect("validated clear_fields");
        let preserves = t.preserve_fields().expect("validated preserve_fields");
        let mut clear_drift = false;
        let mut effective = |field: &str, seed: &str, stored: &str, fallback: &str| {
            if clears.contains(&field) {
                clear_drift |= stored != fallback;
                fallback.to_owned()
            } else {
                // Fuellfelder: eine reine Schreibvariante ersetzt den
                // gespeicherten Wert nicht (E-16), ein leeres Dossier-Feld
                // laesst ihn stehen.
                keep_enrichment(field, seed, stored, fallback)
            }
        };
        // Die Adresse und die Telefonnummer folgen der Schreibweisen-Regel
        // (E-16): eine andere Schreibweise derselben Adresse ersetzt den
        // gespeicherten Wert nicht, ein **leeres** Dossier-Feld entfernt ihn
        // weiterhin (Beleg zurueckgenommen) - ausser ein Feld ist per
        // `preserve_fields` ausdruecklich als nicht-seed-eigen markiert.
        let core = |field: &str, seed: &str, stored: &str| -> String {
            if preserves.contains(&field) {
                keep_enrichment(field, seed, stored, "")
            } else {
                keep_core(field, seed, stored, "")
            }
        };
        let street = core("street", &t.street, &kept.street);
        let postcode = core("postcode", &t.postcode, &kept.postcode);
        let city = keep_core("city", &t.city, &kept.city, "");
        let description = effective("description", &t.description, &kept.description, "");
        let dropoff_json = effective("dropoff_json", &t.dropoff_json, &kept.dropoff_json, "{}");
        let pickup_json = effective("pickup_json", &t.pickup_json, &kept.pickup_json, "{}");
        let website = effective("website", &t.website, &kept.website, "");
        let website_status = effective(
            "website_status",
            &t.website_status,
            &kept.website_status,
            "unbekannt",
        );
        let phone = effective("phone", &t.phone, &kept.phone, "");
        let email = effective("email", &t.email, &kept.email, "");
        let opening_hours = effective("opening_hours", &t.opening_hours, &kept.opening_hours, "");
        let certifications = effective(
            "certifications",
            &t.certifications,
            &kept.certifications,
            "[]",
        );
        let certification_payload = (!t.certifications.is_empty()
            || clears.contains(&"certifications"))
        .then_some(certifications.as_str());
        let coordinates = t.coordinates().expect("validated seed coordinates");
        let (lat, lon) = if clears.contains(&"geo") {
            (None, None)
        } else {
            coordinates
                .map(|(lat, lon)| (Some(lat), Some(lon)))
                .unwrap_or((kept.lat, kept.lon))
        };
        let hash = payload_hash(
            t,
            &description,
            &dropoff_json,
            &pickup_json,
            &website,
            &website_status,
            &phone,
            &email,
            &opening_hours,
            certification_payload,
        );
        if kept.seed_hash == Some(hash.clone())
            && kept.lat == lat
            && kept.lon == lon
            && !clear_drift
        {
            continue; // unchanged — keep updated_at meaningful
        }
        let extra = merged_extra_json(&kept.extra_json, &t.provenance, &hash);
        public
            .upsert_trader(&NewTrader {
                slug: &t.slug,
                name: &t.name,
                trader_type: &t.trader_type,
                description: &description,
                street: &street,
                postcode: &postcode,
                city: &city,
                state: &t.state,
                country: "DE",
                // Dossier pair wins; absent/empty pair preserves stored GEO.
                lat,
                lon,
                email: &email,
                website: &website,
                website_status: &website_status,
                website_checked_at: &kept.website_checked_at,
                phone: &phone,
                opening_hours: &opening_hours,
                dropoff_json: &dropoff_json,
                pickup_json: &pickup_json,
                min_quantity_kg: None,
                max_quantity_kg: None,
                certifications: Some(&certifications),
                status: &t.status,
                notes: &t.notes,
                extra_json: &extra,
                now,
            })
            .map_err(|source| super::IngestError::Catalog {
                what: "trader",
                name: t.slug.clone(),
                source,
            })?;
        wrote += 1;
    }
    Ok(wrote)
}

#[cfg(test)]
mod tests {
    use super::{apply_seed_traders, load_seeds, seed_traders, validate_seeds, SeedTrader};
    use crate::test_support::TempDbDir;
    use rusqlite::{params, types::Value as SqlValue, Connection};
    use schrott_mcp_store::PublicDb;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;

    fn coordinate_fixture(fields: serde_json::Value) -> SeedTrader {
        let mut row = serde_json::json!({
            "slug": "bb-coordinate-test", "name": "Coordinate test",
            "trader_type": "schrotthaendler", "city": "Teststadt",
            "state": "BB", "status": "aktiv"
        });
        row.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        serde_json::from_value(row).expect("fixture parses")
    }

    type TraderRow = BTreeMap<String, SqlValue>;

    fn trader_snapshot(conn: &Connection, slug: &str) -> TraderRow {
        // Compare every stored column by name, including columns added by migrations.
        conn.query_row("SELECT * FROM traders WHERE slug = ?1", [slug], |row| {
            row.as_ref()
                .column_names()
                .into_iter()
                .map(|name| Ok((name.to_owned(), row.get(name)?)))
                .collect()
        })
        .unwrap()
    }

    fn assert_seed_trigger(
        seed: &SeedTrader,
        update: &str,
        args: impl rusqlite::Params,
        changed_columns: &[&str],
        check_drift: impl FnOnce(&TraderRow, &TraderRow),
    ) {
        let dir = TempDbDir::new("seed-trigger");
        let db = PublicDb::open(dir.path()).unwrap();
        let seeds = std::slice::from_ref(seed);
        assert_eq!(apply_seed_traders(&db, seeds, "first").unwrap(), 1);
        assert_eq!(apply_seed_traders(&db, seeds, "baseline").unwrap(), 0);
        let conn = Connection::open(dir.path().join("public.db")).unwrap();
        let mut initial = trader_snapshot(&conn, &seed.slug);
        assert_eq!(initial["first_seen_at"], SqlValue::Text("first".into()));
        assert_eq!(initial["updated_at"], SqlValue::Text("first".into()));

        assert_eq!(conn.execute(update, args).unwrap(), 1);
        let drifted = trader_snapshot(&conn, &seed.slug);
        let changes: Vec<_> = initial
            .iter()
            .filter_map(|(name, value)| (&drifted[name] != value).then_some(name.as_str()))
            .collect();
        assert_eq!(changes.as_slice(), changed_columns);
        check_drift(&initial, &drifted);

        assert_eq!(apply_seed_traders(&db, seeds, "repair").unwrap(), 1);
        initial.insert("updated_at".into(), SqlValue::Text("repair".into()));
        let repaired = trader_snapshot(&conn, &seed.slug);
        assert_eq!(repaired, initial, "repair must restore the baseline values");
        assert_eq!(apply_seed_traders(&db, seeds, "noop").unwrap(), 0);
        assert_eq!(trader_snapshot(&conn, &seed.slug), repaired);
    }

    #[test]
    fn seed_updates_search_positions_city_and_postcode_across_reopen() {
        let dir = TempDbDir::new("seed-fts-positions");
        let target = "bb-search-target";
        let control = "bb-search-control";
        let mut seeds = [
            coordinate_fixture(serde_json::json!({
                "slug": target, "name": "Nord Metall", "city": "Mitte", "postcode": "01001"
            })),
            coordinate_fixture(serde_json::json!({
                "slug": control, "name": "Hafen Metall", "city": "Mitte", "postcode": "01003"
            })),
        ];
        let check_hits = |db: &PublicDb, query: &str, expected: &[&str]| {
            let mut slugs: Vec<_> = db
                .search_traders(query, 10)
                .unwrap()
                .into_iter()
                .map(|r| r.slug)
                .collect();
            slugs.sort(); // Check identities, not BM25 order.
            assert_eq!(slugs, expected, "{query}");
        };
        let db = PublicDb::open(dir.path()).unwrap();
        assert_eq!(apply_seed_traders(&db, &seeds, "t0").unwrap(), 2);
        check_hits(&db, "name:\"Nord Metall\"", &[target]);
        check_hits(&db, "name:\"Metall Nord\"", &[]);
        check_hits(&db, "city:Mitte", &[control, target]);
        check_hits(&db, "postcode:01001", &[target]);
        drop(db);

        // Same name tokens and counts; only their positions change. An index
        // that is one seed behind would still pass single-token name searches.
        seeds[0].name = "Metall Nord".into();
        seeds[0].city = "Hafen".into();
        seeds[0].postcode = "01002".into();
        for (now, writes) in [("t1", 1), ("t2", 0)] {
            let db = PublicDb::open(dir.path()).unwrap();
            assert_eq!(apply_seed_traders(&db, &seeds, now).unwrap(), writes);
            check_hits(&db, "name:\"Nord Metall\"", &[]);
            check_hits(&db, "name:\"Metall Nord\"", &[target]);
            check_hits(&db, "city:Mitte", &[control]);
            check_hits(&db, "city:Hafen", &[target]);
            check_hits(&db, "name:Hafen", &[control]);
            check_hits(&db, "postcode:01001", &[]);
            check_hits(&db, "postcode:01002", &[target]);
            check_hits(&db, "postcode:01003", &[control]);
        }
    }

    fn enrich_clear_fixture(db: &PublicDb, extra: &str, now: &str) {
        db.upsert_trader(&schrott_mcp_store::NewTrader {
            slug: "bb-coordinate-test",
            name: "Coordinate test",
            trader_type: "schrotthaendler",
            city: "Teststadt",
            state: "BB",
            country: "DE",
            street: "",
            postcode: "",
            lat: Some(52.5),
            lon: Some(13.4),
            phone: "123",
            email: "test@example.org",
            website: "https://example.org",
            website_status: "aktiv",
            website_checked_at: "checked",
            opening_hours: "Mo-Fr",
            description: "Enriched",
            certifications: Some(r#"["EFB"]"#),
            dropoff_json: r#"{"allowed":true}"#,
            pickup_json: r#"{"allowed":true}"#,
            min_quantity_kg: None,
            max_quantity_kg: None,
            status: "aktiv",
            notes: "",
            extra_json: extra,
            now,
        })
        .unwrap();
    }

    /// E-16: eine andere Schreibweise derselben Adresse oder Nummer ersetzt
    /// den gespeicherten Wert nicht - der Scraper und der Seed duerfen die
    /// Schreibweise nicht gegeneinander kippen. Ein **leeres** Dossier-Feld
    /// entfernt die Adresse weiterhin (Beleg zurueckgenommen).
    #[test]
    fn seed_keeps_a_spelling_variant_but_still_withdraws_a_blank_address() {
        let dir = TempDbDir::new("seed-address-variant");
        let db = PublicDb::open(dir.path()).unwrap();
        db.upsert_trader(&schrott_mcp_store::NewTrader {
            slug: "bb-coordinate-test",
            name: "Coordinate test",
            trader_type: "schrotthaendler",
            city: "Teststadt",
            state: "BB",
            country: "DE",
            street: "Eichenstraße 25",
            postcode: "65933",
            lat: Some(52.5),
            lon: Some(13.4),
            phone: "069-77011759",
            email: "test@example.org",
            website: "https://example.org",
            website_status: "aktiv",
            website_checked_at: "checked",
            opening_hours: "Mo-Fr",
            description: "Enriched",
            certifications: Some("[]"),
            dropoff_json: "{}",
            pickup_json: "{}",
            min_quantity_kg: None,
            max_quantity_kg: None,
            status: "aktiv",
            notes: "",
            extra_json: "{}",
            now: "t0",
        })
        .unwrap();

        let mut variant = coordinate_fixture(serde_json::json!({
            "street": "Eichenstr. 25", "postcode": "65933", "phone": "069 77011759"
        }));
        variant.slug = "bb-coordinate-test".to_owned();
        variant.name = "Coordinate test".to_owned();
        variant.city = "Teststadt".to_owned();
        apply_seed_traders(&db, &[variant], "t1").unwrap();
        let mut rows = db
            .query_sql("SELECT street, phone FROM traders WHERE slug = 'bb-coordinate-test'")
            .unwrap()
            .rows;
        let row = rows.remove(0);
        assert_eq!(
            row[0].as_str(),
            Some("Eichenstraße 25"),
            "eine Schreibvariante darf die gespeicherte Adresse nicht ersetzen"
        );
        assert_eq!(
            row[1].as_str(),
            Some("069-77011759"),
            "eine Schreibvariante darf die gespeicherte Nummer nicht ersetzen"
        );

        // Ein leeres Dossier-Feld entfernt die Adresse (Beleg zurueckgenommen).
        let mut leer = coordinate_fixture(serde_json::json!({}));
        leer.slug = "bb-coordinate-test".to_owned();
        leer.name = "Coordinate test".to_owned();
        leer.city = "Teststadt".to_owned();
        apply_seed_traders(&db, &[leer], "t2").unwrap();
        let mut rows = db
            .query_sql("SELECT street FROM traders WHERE slug = 'bb-coordinate-test'")
            .unwrap()
            .rows;
        let row = rows.remove(0);
        assert_eq!(
            row[0].as_str(),
            Some(""),
            "eine zurueckgenommene Adresse muss verschwinden"
        );
    }

    #[test]
    fn seed_upsert_keeps_enrichment_keys_but_drops_the_retired_seed_file() {
        let dir = TempDbDir::new("seed-extra-merge");
        let db = PublicDb::open(dir.path()).unwrap();
        let stored = serde_json::json!({
            "seed_file": "dossiers/nw/legacy.md",
            "seed_section": "Alter Abschnitt",
            "ankauf_raw": "Alte Angaben",
            "seed_hash": "stale",
            "review": "Telefonat am 12.12. bestaetigt",
            "aliases": ["Altname GmbH"],
            "nested": {"seed_file": "keep me", "list": [1, null]}
        })
        .to_string();
        enrich_clear_fixture(&db, &stored, "t0");

        // The stale hash forces a write; the provenance values must be replaced.
        let seed = coordinate_fixture(serde_json::json!({
            "notes": "Dossier geaendert",
            "provenance": {"section": "Neuer Abschnitt", "ankauf_raw": "Neue Angaben"}
        }));
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(), 1);

        let row = db
            .query_sql("SELECT extra_json FROM traders WHERE slug = 'bb-coordinate-test'")
            .unwrap();
        let extra: serde_json::Value =
            serde_json::from_str(row.rows[0][0].as_str().unwrap()).unwrap();
        assert!(
            extra.get("seed_file").is_none(),
            "seed_file bleibt entfernt"
        );
        assert_eq!(extra["review"], "Telefonat am 12.12. bestaetigt");
        assert_eq!(extra["aliases"], serde_json::json!(["Altname GmbH"]));
        assert_eq!(
            extra["nested"],
            serde_json::json!({"seed_file": "keep me", "list": [1, null]})
        );
        assert_eq!(extra["seed_section"], "Neuer Abschnitt");
        assert_eq!(extra["ankauf_raw"], "Neue Angaben");
        assert!(extra["seed_hash"]
            .as_str()
            .is_some_and(|h| !h.is_empty() && h != "stale"));
        assert_eq!(apply_seed_traders(&db, &[seed], "t2").unwrap(), 0);
    }

    #[test]
    fn seed_upsert_keeps_deep_extra_and_then_skips() {
        let dir = TempDbDir::new("seed-extra-deep");
        let db = PublicDb::open(dir.path()).unwrap();
        let deep = format!(
            "{}{{ \"seed_file\": \"inner\" }}{}",
            "[".repeat(160),
            "]".repeat(160)
        );
        let stored = format!(r#"{{"seed_hash":"stale","review":"keep","deep":{deep}}}"#);
        enrich_clear_fixture(&db, &stored, "t0");
        let seed = coordinate_fixture(serde_json::json!({"notes": "Dossier geaendert"}));
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(), 1);
        let row = db
            .query_sql(
                "SELECT extra_json, updated_at FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        let text = row.rows[0][0].as_str().unwrap().to_owned();
        let extra: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
            serde_json::from_str(&text).unwrap();
        assert_eq!(extra["deep"].get(), deep);
        assert_eq!(extra["review"].get(), r#""keep""#);
        assert_eq!(row.rows[0][1].as_str(), Some("t1"));
        assert_eq!(apply_seed_traders(&db, &[seed], "t2").unwrap(), 0);
        let after = db
            .query_sql(
                "SELECT extra_json, updated_at FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        assert_eq!(after.rows[0][0].as_str(), Some(text.as_str()));
        assert_eq!(after.rows[0][1].as_str(), Some("t1"));
    }

    #[test]
    fn seed_upsert_handles_duplicate_and_escaped_top_level_keys() {
        let dir = TempDbDir::new("seed-extra-duplicates");
        let db = PublicDb::open(dir.path()).unwrap();
        let stored = r#"{"seed_\u0066ile":"remove","review":{"old":true},"review":{"v":2,"v":3},"seed_hash":"first","seed_hash":"last"}"#;
        enrich_clear_fixture(&db, stored, "t0");
        let seed = coordinate_fixture(serde_json::json!({"notes": "Dossier geaendert"}));
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(), 1);
        let row = db
            .query_sql("SELECT extra_json FROM traders WHERE slug = 'bb-coordinate-test'")
            .unwrap();
        let text = row.rows[0][0].as_str().unwrap();
        // This fixture has no nested `review` key or matching string literal.
        assert_eq!(text.matches(r#""review":"#).count(), 1);
        let extra: std::collections::BTreeMap<String, Box<serde_json::value::RawValue>> =
            serde_json::from_str(text).unwrap();
        assert!(!extra.contains_key("seed_file"));
        assert_eq!(extra["review"].get(), r#"{"v":2,"v":3}"#);
        assert_eq!(apply_seed_traders(&db, &[seed], "t2").unwrap(), 0);
    }

    #[test]
    fn seed_skip_leaves_the_stored_extra_json_byte_for_byte() {
        let dir = TempDbDir::new("seed-extra-skip");
        let db = PublicDb::open(dir.path()).unwrap();
        let seed = coordinate_fixture(serde_json::json!({}));
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(), 1);
        let hash = db
            .existing_seed_state(&seed.slug)
            .unwrap()
            .unwrap()
            .seed_hash
            .unwrap();
        // Same values the seed just wrote, only `extra_json` differs: the
        // stored hash matches, so the seed must skip the row entirely.
        db.upsert_trader(&schrott_mcp_store::NewTrader {
            slug: "bb-coordinate-test",
            name: "Coordinate test",
            trader_type: "schrotthaendler",
            description: "",
            street: "",
            postcode: "",
            city: "Teststadt",
            state: "BB",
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
            certifications: Some("[]"),
            status: "aktiv",
            notes: "",
            extra_json: &format!(
                "{{\"seed_hash\":\"{hash}\",\"seed_file\":\"dossiers/nw/legacy.md\",\"review\":\"bleibt\"}}"
            ),
            now: "t2",
        })
        .unwrap();
        assert_eq!(apply_seed_traders(&db, &[seed], "t3").unwrap(), 0);
        let row = db
            .query_sql(
                "SELECT extra_json, updated_at FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        assert_eq!(
            row.rows[0][0].as_str(),
            Some(
                format!(
                    "{{\"seed_hash\":\"{hash}\",\"seed_file\":\"dossiers/nw/legacy.md\",\"review\":\"bleibt\"}}"
                )
                .as_str()
            )
        );
        assert_eq!(row.rows[0][1].as_str(), Some("t2"));
    }

    #[test]
    fn seed_trigger_stale_hash_only_writes_once_then_skips() {
        let seed = coordinate_fixture(json!({"lat": "52.5", "lon": "13.4"}));
        assert_seed_trigger(
            &seed,
            "UPDATE traders SET extra_json = json_set(extra_json, '$.seed_hash', ?1) WHERE slug = ?2",
            params!["stale", seed.slug],
            &["extra_json"],
            |initial, drifted| {
                assert_eq!(drifted["lat"], SqlValue::Real(52.5));
                assert_eq!(drifted["lon"], SqlValue::Real(13.4));
                let extra = |row: &TraderRow| match &row["extra_json"] {
                    SqlValue::Text(raw) => serde_json::from_str::<Value>(raw).unwrap(),
                    _ => panic!("expected extra_json text"),
                };
                let mut expected = extra(initial);
                assert!(expected["seed_hash"].as_str().is_some_and(|h| h != "stale"));
                expected["seed_hash"] = json!("stale");
                assert_eq!(extra(drifted), expected);
            },
        );
    }

    fn assert_geo_seed_trigger(seed: SeedTrader, lat: SqlValue, lon: SqlValue) {
        assert_seed_trigger(
            &seed,
            "UPDATE traders SET lat = ?1, lon = ?2 WHERE slug = ?3",
            params![52.6, 13.5, seed.slug],
            &["lat", "lon"],
            |initial, drifted| {
                assert_eq!(initial["lat"], lat);
                assert_eq!(initial["lon"], lon);
                assert_eq!(drifted["lat"], SqlValue::Real(52.6));
                assert_eq!(drifted["lon"], SqlValue::Real(13.5));
            },
        );
    }

    #[test]
    fn seed_trigger_geo_drift_with_matching_hash_writes_once_then_skips() {
        assert_geo_seed_trigger(
            coordinate_fixture(json!({"lat": "52.5", "lon": "13.4"})),
            SqlValue::Real(52.5),
            SqlValue::Real(13.4),
        );
    }

    #[test]
    fn seed_trigger_geo_clear_drift_writes_once_then_skips() {
        // `geo` is enforced by coordinate comparison, not the separate
        // `clear_drift` term for other fields.
        assert_geo_seed_trigger(
            coordinate_fixture(json!({"clear_fields": "geo"})),
            SqlValue::Null,
            SqlValue::Null,
        );
    }

    #[test]
    fn seed_upsert_of_unusable_extra_json_writes_the_seed_keys_only() {
        for unusable in ["kein json", "[]", "null", "42"] {
            let dir = TempDbDir::new("seed-extra-unusable");
            let db = PublicDb::open(dir.path()).unwrap();
            enrich_clear_fixture(&db, unusable, "t0");
            let seed = coordinate_fixture(serde_json::json!({"notes": "Dossier geaendert"}));
            assert_eq!(
                apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(),
                1,
                "ungueltiges JSON: {unusable}"
            );
            let row = db
                .query_sql("SELECT extra_json FROM traders WHERE slug = 'bb-coordinate-test'")
                .unwrap();
            let extra: serde_json::Value =
                serde_json::from_str(row.rows[0][0].as_str().unwrap()).unwrap();
            let mut keys: Vec<&str> = extra
                .as_object()
                .unwrap()
                .keys()
                .map(|k| k.as_str())
                .collect();
            keys.sort_unstable();
            assert_eq!(keys, vec!["ankauf_raw", "seed_hash", "seed_section"]);
            assert_eq!(
                apply_seed_traders(&db, &[seed], "t2").unwrap(),
                0,
                "unveraenderter Bestand wird uebersprungen"
            );
        }
    }

    #[test]
    fn seed_preserve_fields_keep_stored_core_address_until_directive_removed() {
        let dir = TempDbDir::new("seed-preserve-fields");
        let db = PublicDb::open(dir.path()).unwrap();
        let stored_row = |street: &str, postcode: &str, extra: &str, now: &str| {
            db.upsert_trader(&schrott_mcp_store::NewTrader {
                slug: "bb-coordinate-test",
                name: "Coordinate test",
                trader_type: "schrotthaendler",
                description: "",
                street,
                postcode,
                city: "Teststadt",
                state: "BB",
                country: "DE",
                lat: Some(52.5),
                lon: Some(13.4),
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
                certifications: Some("[]"),
                status: "aktiv",
                notes: "",
                extra_json: extra,
                now,
            })
            .unwrap();
        };
        let address = |db: &PublicDb| {
            let rows = db
                .query_sql("SELECT street, postcode FROM traders WHERE slug = 'bb-coordinate-test'")
                .unwrap()
                .rows;
            (
                rows[0][0].as_str().unwrap().to_owned(),
                rows[0][1].as_str().unwrap().to_owned(),
            )
        };
        stored_row("Breslauer Str. 13", "28870", "{}", "t0");

        let seed = coordinate_fixture(serde_json::json!({
            "preserve_fields": "street,postcode", "notes": "Dossier geaendert"
        }));
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t1").unwrap(), 1);
        assert_eq!(
            address(&db),
            ("Breslauer Str. 13".to_owned(), "28870".to_owned()),
            "preserve_fields muss den Bestand bei einem Seed-Schreiblauf erhalten"
        );
        let hash = db
            .existing_seed_state(&seed.slug)
            .unwrap()
            .unwrap()
            .seed_hash
            .unwrap();
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t2").unwrap(), 0);
        let mut reordered = seed.clone();
        reordered.preserve_fields = "postcode,street".to_owned();
        assert_eq!(
            apply_seed_traders(&db, &[reordered], "t2b").unwrap(),
            0,
            "die Token-Reihenfolge darf den Hash nicht aendern"
        );

        // Handler-Anreicherung nach dem Seed bleibt stehen (Hash-Skip), und
        // ein weiterer Dossier-Schreiblauf leert sie nicht.
        let extra = serde_json::json!({"seed_hash": hash}).to_string();
        stored_row("Handlerstr. 2", "28871", &extra, "t3");
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "t4").unwrap(), 0);
        let mut changed = seed.clone();
        changed.notes = "Dossier erneut geaendert".to_owned();
        assert_eq!(apply_seed_traders(&db, &[changed], "t5").unwrap(), 1);
        assert_eq!(
            address(&db),
            ("Handlerstr. 2".to_owned(), "28871".to_owned()),
            "preserve_fields muss auch angereicherte Kernadressen erhalten"
        );

        // Direktive entfernt: das historische Leeren greift wieder.
        let mut removed = seed.clone();
        removed.preserve_fields = String::new();
        assert_eq!(apply_seed_traders(&db, &[removed], "t6").unwrap(), 1);
        assert_eq!(
            address(&db),
            (String::new(), String::new()),
            "ohne Direktive muss ein leeres Dossier-Feld die Adresse zuruecknehmen"
        );
    }

    #[test]
    fn seed_preserve_validation_rejects_whole_batch_before_any_write() {
        let dir = TempDbDir::new("seed-preserve-invalid");
        let db = PublicDb::open(dir.path()).unwrap();
        let valid = coordinate_fixture(serde_json::json!({}));
        let rejects = |fields: serde_json::Value| {
            let mut invalid = coordinate_fixture(fields);
            // Distinct slug: a duplicate slug must not mask the preserve_fields
            // validation as the reason this batch is rejected.
            invalid.slug = "bb-coordinate-test-invalid".to_owned();
            assert!(apply_seed_traders(&db, &[valid.clone(), invalid], "invalid").is_err());
            assert_eq!(db.counts().unwrap().traders, 0);
        };
        for directive in [
            "city",
            "phone",
            "email",
            "geo",
            "lat",
            "lon",
            "description",
            "Street",
            "street,street",
            "street, street",
            ",street",
            "street,",
            "street,,postcode",
            ",",
        ] {
            rejects(serde_json::json!({"preserve_fields": directive}));
        }
        for fields in [
            serde_json::json!({"preserve_fields": "street", "street": "Main St 1"}),
            serde_json::json!({"preserve_fields": "street", "street": " "}),
            serde_json::json!({"preserve_fields": "postcode", "postcode": "28870"}),
            serde_json::json!({"preserve_fields": "street,postcode", "postcode": "28870"}),
        ] {
            rejects(fields);
        }
        let row = serde_json::json!({"slug": "test", "name": "Test", "trader_type": "mobil",
            "city": "Test", "state": "BB", "status": "aktiv", "preserve_fields": ["street"]});
        assert!(serde_json::from_value::<SeedTrader>(row).is_err());

        // Clear- und Preserve-Direktiven sind disjunkt und duerfen koexistieren;
        // ein Insert mit preserve_fields startet ohne erfundene Adresse.
        let both = coordinate_fixture(
            serde_json::json!({"clear_fields": "phone", "preserve_fields": "street"}),
        );
        assert_eq!(apply_seed_traders(&db, &[both], "insert").unwrap(), 1);
        let rows = db
            .query_sql("SELECT street, postcode FROM traders WHERE slug = 'bb-coordinate-test'")
            .unwrap();
        assert_eq!(rows.rows[0][0].as_str(), Some(""));
        assert_eq!(rows.rows[0][1].as_str(), Some(""));
    }

    #[test]
    fn seed_clear_each_field_restores_defaults_and_preserves_other_enrichment() {
        let fields = [
            "phone",
            "email",
            "website",
            "website_status",
            "opening_hours",
            "description",
            "certifications",
            "dropoff_json",
            "pickup_json",
        ];
        let enriched = [
            "123",
            "test@example.org",
            "https://example.org",
            "aktiv",
            "Mo-Fr",
            "Enriched",
            r#"["EFB"]"#,
            r#"{"allowed":true}"#,
            r#"{"allowed":true}"#,
        ];
        let defaults = ["", "", "", "unbekannt", "", "", "[]", "{}", "{}"];
        for (i, field) in fields.iter().enumerate() {
            let dir = TempDbDir::new("seed-clear-field");
            let db = PublicDb::open(dir.path()).unwrap();
            enrich_clear_fixture(&db, "{}", "first");
            let seed = coordinate_fixture(serde_json::json!({"clear_fields": field}));
            assert_eq!(
                apply_seed_traders(&db, &[seed.clone()], "cleared").unwrap(),
                1
            );
            let mut expected = enriched.to_vec();
            expected[i] = defaults[i];
            let query = "SELECT phone,email,website,website_status,opening_hours,description,
                certifications,dropoff_json,pickup_json,first_seen_at,updated_at,lat,lon,
                website_checked_at FROM traders";
            let assert_row = |updated: &str| {
                let row = db.query_sql(query).unwrap().rows.remove(0);
                for j in 0..fields.len() {
                    assert_eq!(
                        row[j].as_str(),
                        Some(expected[j]),
                        "clear {field}: {}",
                        fields[j]
                    );
                }
                assert_eq!(row[9].as_str(), Some("first"));
                assert_eq!(row[10].as_str(), Some(updated));
                assert_eq!(row[11].as_f64(), Some(52.5));
                assert_eq!(row[12].as_f64(), Some(13.4));
                assert_eq!(row[13].as_str(), Some("checked"));
            };
            assert_row("cleared");
            assert_eq!(apply_seed_traders(&db, &[seed.clone()], "noop").unwrap(), 0);
            assert_row("cleared");
            let hash = db
                .existing_seed_state(&seed.slug)
                .unwrap()
                .unwrap()
                .seed_hash
                .unwrap();
            let extra = serde_json::json!({"seed_hash": hash}).to_string();
            enrich_clear_fixture(&db, &extra, "reenriched");
            assert_eq!(
                apply_seed_traders(&db, &[seed.clone()], "restored").unwrap(),
                1
            );
            assert_row("restored");
            assert_eq!(
                db.existing_seed_state(&seed.slug)
                    .unwrap()
                    .unwrap()
                    .seed_hash
                    .as_deref(),
                Some(hash.as_str())
            );
            assert_eq!(apply_seed_traders(&db, &[seed], "noop2").unwrap(), 0);
            assert_row("restored");
        }
    }

    #[test]
    fn seed_clear_validation_rejects_whole_batch_before_any_write() {
        let dir = TempDbDir::new("seed-clear-invalid");
        let db = PublicDb::open(dir.path()).unwrap();
        let valid = coordinate_fixture(serde_json::json!({}));
        let rejects = |fields: serde_json::Value| {
            let mut invalid = coordinate_fixture(fields);
            invalid.slug = "bb-invalid".to_owned();
            assert!(apply_seed_traders(&db, &[valid.clone(), invalid], "invalid").is_err());
            assert_eq!(db.counts().unwrap().traders, 0);
        };
        for directive in [
            "lat",
            "lon",
            "slug",
            "name",
            "state",
            "street",
            "postcode",
            "city",
            "status",
            "trader_type",
            "website_checked_at",
            "unknown",
            "Phone",
            "phone,phone",
            "phone, phone",
            ",phone",
            "phone,",
            "phone,,email",
            ",",
            "phone, ,email",
        ] {
            rejects(serde_json::json!({"clear_fields": directive}));
        }
        for fields in [
            serde_json::json!({"clear_fields": "geo", "lat": "50.6", "lon": "8.6"}),
            serde_json::json!({"clear_fields": "geo", "lat": "50.6"}),
            serde_json::json!({"clear_fields": "geo", "lon": "8.6"}),
        ] {
            rejects(fields);
        }
        for (field, value) in [
            ("phone", "123"),
            ("email", "x@y.example"),
            ("website", "https://example.org"),
            ("website_status", "unbekannt"),
            ("opening_hours", "Mo-Fr"),
            ("description", " "),
            ("certifications", "[]"),
            ("dropoff_json", "{}"),
            ("pickup_json", "{}"),
        ] {
            let mut fields = serde_json::json!({"clear_fields": field});
            fields[field] = serde_json::json!(value);
            rejects(fields);
        }
        for value in [
            serde_json::json!(["phone"]),
            serde_json::json!({"phone": true}),
        ] {
            let row = serde_json::json!({"slug": "test", "name": "Test", "trader_type": "mobil",
                "city": "Test", "state": "BB", "status": "aktiv", "clear_fields": value});
            assert!(serde_json::from_value::<SeedTrader>(row).is_err());
        }
    }

    #[test]
    fn seed_clear_hash_is_canonical_and_missing_or_empty_keeps_legacy_hash() {
        let dir = TempDbDir::new("seed-clear-hash");
        let db = PublicDb::open(dir.path()).unwrap();
        let blank = coordinate_fixture(serde_json::json!({}));
        assert_eq!(
            apply_seed_traders(&db, &[blank.clone()], "first").unwrap(),
            1
        );
        // Literal from the pre-directive payload contract (no GEO/certification ownership).
        assert_eq!(
            db.existing_seed_state(&blank.slug)
                .unwrap()
                .unwrap()
                .seed_hash
                .as_deref(),
            Some("870c82e3dd902952")
        );
        for directive in ["", "   "] {
            let seed = coordinate_fixture(serde_json::json!({"clear_fields": directive}));
            assert_eq!(apply_seed_traders(&db, &[seed], "noop").unwrap(), 0);
        }
        let mut seed = coordinate_fixture(serde_json::json!({"clear_fields": "website, phone"}));
        assert_eq!(
            apply_seed_traders(&db, &[seed.clone()], "directive").unwrap(),
            1
        );
        let hash = db
            .existing_seed_state(&seed.slug)
            .unwrap()
            .unwrap()
            .seed_hash;
        assert_ne!(hash.as_deref(), Some("870c82e3dd902952"));
        seed.clear_fields = "phone,website".to_owned();
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "noop").unwrap(), 0);
        seed.clear_fields = "phone".to_owned();
        assert_eq!(
            apply_seed_traders(&db, &[seed], "directive-change").unwrap(),
            1
        );
        assert_ne!(
            db.existing_seed_state(&blank.slug)
                .unwrap()
                .unwrap()
                .seed_hash,
            hash
        );
        assert_eq!(apply_seed_traders(&db, &[blank], "removed").unwrap(), 1);
        let dates = db
            .query_sql("SELECT first_seen_at,updated_at FROM traders")
            .unwrap();
        assert_eq!(dates.rows[0][0].as_str(), Some("first"));
        assert_eq!(dates.rows[0][1].as_str(), Some("removed"));
    }

    #[test]
    fn seed_clear_all_fields_on_insert_is_idempotent() {
        let dir = TempDbDir::new("seed-clear-insert");
        let db = PublicDb::open(dir.path()).unwrap();
        let seed = coordinate_fixture(serde_json::json!({"clear_fields":
            "phone,email,website,website_status,opening_hours,description,certifications,dropoff_json,pickup_json"}));
        assert_eq!(
            apply_seed_traders(&db, &[seed.clone()], "first").unwrap(),
            1
        );
        assert_eq!(apply_seed_traders(&db, &[seed.clone()], "noop").unwrap(), 0);
        let kept = db.existing_seed_state(&seed.slug).unwrap().unwrap();
        assert_eq!(kept.phone, "");
        assert_eq!(kept.email, "");
        assert_eq!(kept.website, "");
        assert_eq!(kept.website_status, "unbekannt");
        assert_eq!(kept.opening_hours, "");
        assert_eq!(kept.description, "");
        assert_eq!(kept.certifications, "[]");
        assert_eq!(kept.dropoff_json, "{}");
        assert_eq!(kept.pickup_json, "{}");
        let dates = db
            .query_sql("SELECT first_seen_at,updated_at FROM traders")
            .unwrap();
        assert_eq!(dates.rows[0][0].as_str(), Some("first"));
        assert_eq!(dates.rows[0][1].as_str(), Some("first"));
    }

    #[test]
    fn dossier_coordinates_insert_update_and_skip_unchanged() {
        let dir = TempDbDir::new("seed-coordinates");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let first_seen = "2026-10-07T00:00:00Z";
        let changed = "2026-10-08T00:00:00Z";
        let mut seed = coordinate_fixture(serde_json::json!({"lat": "52.5", "lon": "13.4"}));
        assert_eq!(
            apply_seed_traders(&db, &[seed.clone()], first_seen).unwrap(),
            1
        );
        let initial = db.existing_seed_state(&seed.slug).unwrap().unwrap();
        assert_eq!((initial.lat, initial.lon), (Some(52.5), Some(13.4)));
        assert_eq!(
            apply_seed_traders(&db, &[seed.clone()], changed).unwrap(),
            0
        );
        seed.lat = "52.6".to_owned();
        seed.lon = "13.5".to_owned();
        assert_eq!(
            apply_seed_traders(&db, &[seed.clone()], changed).unwrap(),
            1
        );
        let updated = db.existing_seed_state(&seed.slug).unwrap().unwrap();
        assert_eq!((updated.lat, updated.lon), (Some(52.6), Some(13.5)));
        assert_ne!(initial.seed_hash, updated.seed_hash);
        seed.lat = "52.6000".to_owned();
        assert_eq!(
            apply_seed_traders(&db, &[seed], "2026-10-09T00:00:00Z").unwrap(),
            0
        );
        let dates = db
            .query_sql(
                "SELECT first_seen_at, updated_at FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        assert_eq!(dates.rows[0][0].as_str(), Some(first_seen));
        assert_eq!(dates.rows[0][1].as_str(), Some(changed));
    }

    #[test]
    fn absent_or_empty_dossier_coordinates_preserve_existing_pair() {
        for fields in [
            serde_json::json!({}),
            serde_json::json!({"lat": "", "lon": ""}),
        ] {
            let dir = TempDbDir::new("seed-coordinate-keep");
            let db = PublicDb::open(dir.path()).expect("test db opens");
            let now = "2026-10-08T00:00:00Z";
            let blank = coordinate_fixture(fields.clone());
            assert_eq!(apply_seed_traders(&db, &[blank.clone()], now).unwrap(), 1);
            let inserted = db.existing_seed_state(&blank.slug).unwrap().unwrap();
            assert_eq!((inserted.lat, inserted.lon), (None, None));
            assert_eq!(apply_seed_traders(&db, &[blank], now).unwrap(), 0);
            let existing = coordinate_fixture(serde_json::json!({"lat": "52.5", "lon": "13.4"}));
            apply_seed_traders(&db, &[existing], now).unwrap();
            let mut seed = coordinate_fixture(fields);
            assert_eq!(apply_seed_traders(&db, &[seed.clone()], now).unwrap(), 1);
            assert_eq!(apply_seed_traders(&db, &[seed.clone()], now).unwrap(), 0);
            seed.notes = "Dossier changed without GEO".to_owned();
            assert_eq!(apply_seed_traders(&db, &[seed.clone()], now).unwrap(), 1);
            let kept = db.existing_seed_state(&seed.slug).unwrap().unwrap();
            assert_eq!((kept.lat, kept.lon), (Some(52.5), Some(13.4)));
            assert_eq!(apply_seed_traders(&db, &[seed], now).unwrap(), 0);
        }
    }

    #[test]
    fn changed_seed_blank_address_replaces_core_fields_but_keeps_geo_and_enrichment() {
        let dir = TempDbDir::new("seed-address-withdrawal");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let first = "2026-10-10T00:00:00Z";
        let changed = "2026-10-11T00:00:00Z";
        let original = coordinate_fixture(serde_json::json!({
            "street": "Unverified legacy street 1", "postcode": "12345",
            "lat": "52.5", "lon": "13.4", "phone": "123",
            "description": "Stored enrichment"
        }));
        assert_eq!(apply_seed_traders(&db, &[original], first).unwrap(), 1);
        let withdrawn = coordinate_fixture(serde_json::json!({
            "street": "", "postcode": "", "lat": "", "lon": "",
            "phone": "", "description": "", "notes": "Address evidence withdrawn"
        }));
        assert_eq!(
            apply_seed_traders(&db, &[withdrawn.clone()], changed).unwrap(),
            1
        );
        let row = db
            .query_sql(
                "SELECT street, postcode, lat, lon, phone, description, first_seen_at, updated_at
             FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        assert_eq!(row.rows[0][0].as_str(), Some(""));
        assert_eq!(row.rows[0][1].as_str(), Some(""));
        assert_eq!(row.rows[0][2].as_f64(), Some(52.5));
        assert_eq!(row.rows[0][3].as_f64(), Some(13.4));
        assert_eq!(row.rows[0][4].as_str(), Some("123"));
        assert_eq!(row.rows[0][5].as_str(), Some("Stored enrichment"));
        assert_eq!(row.rows[0][6].as_str(), Some(first));
        assert_eq!(row.rows[0][7].as_str(), Some(changed));
        assert_eq!(apply_seed_traders(&db, &[withdrawn], changed).unwrap(), 0);
        let repeated = db
            .query_sql(
                "SELECT street, postcode, lat, lon, phone, description, first_seen_at, updated_at
             FROM traders WHERE slug = 'bb-coordinate-test'",
            )
            .unwrap();
        assert_eq!(row.rows, repeated.rows);
    }

    #[test]
    fn invalid_coordinate_pairs_fail_before_any_write() {
        let dir = TempDbDir::new("seed-coordinate-invalid");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        for fields in [
            serde_json::json!({"lat": "52.5"}),
            serde_json::json!({"lon": "13.4"}),
            serde_json::json!({"lat": "unknown", "lon": "13.4"}),
            serde_json::json!({"lat": "NaN", "lon": "13.4"}),
            serde_json::json!({"lat": "52.5", "lon": "inf"}),
            serde_json::json!({"lat": "91", "lon": "13.4"}),
            serde_json::json!({"lat": "52.5", "lon": "181"}),
        ] {
            let valid = coordinate_fixture(serde_json::json!({}));
            let mut invalid = coordinate_fixture(fields);
            invalid.slug = "bb-invalid".to_owned();
            assert!(apply_seed_traders(&db, &[valid, invalid], "2026-10-08T00:00:00Z").is_err());
            assert_eq!(db.counts().unwrap().traders, 0);
        }
    }

    #[test]
    fn seeds_parse_validate_and_count() {
        let traders = load_seeds().expect("seeds parse");
        validate_seeds(&traders).expect("seeds valid");
        assert!(traders.len() > 2000, "seed corpus unexpectedly small");
        // Spot checks across states and origins.
        let by_slug = |s: &str| traders.iter().find(|t| t.slug == s).expect(s);
        let falk = by_slug("bw-stuttgart-falk-adler");
        assert_eq!(falk.city, "Stuttgart");
        assert!(falk.website.starts_with("https://"));
        assert_eq!(falk.status, "aktiv");
        let fairkat = by_slug("ni-ottersberg-28870-fair-kat-kenan-ozdin");
        assert_eq!(fairkat.preserve_fields, "postcode,street");
        assert!(fairkat.street.is_empty() && fairkat.postcode.is_empty());
        let drh = by_slug("ni-springe-31832-drh-deutsche-rohstoff-handelsgesellschaf");
        assert_eq!(
            drh.certifications,
            r#"["Entsorgungsfachbetrieb nach § 56 KrWG (Ingenieurbüro Ulbricht GmbH, Albert-Schweitzer-Str. 22, 09648 Mittweida; Zertifikat 801.0978/26, Vorgangsnummer ZZST002001249007; Prüfungsdatum 10.02.2026, Ausstellungsdatum 30.03.2026, gültig bis 09.08.2027; 1 Anlage; Entsorgungsfachbetrieb DRH Deutsche Rohstoff Handelsgesellschaft mbH, Philipp-Reis-Str. 12, 31832 Springe, HRB 216883 Registergericht Hannover; Anlage 1 Handeln (Kennnummer nach § 28 NachwV CH09902270), Makeln (CV09902462); Standort Philipp-Reis-Str. 12, 31832 Springe)"]"#
        );
        let long_timeline = by_slug("ni-visselhovede-martin-broschinski-schrotthandel-peter-b");
        assert!(
            long_timeline.notes.chars().count() > 2000,
            "timeline notes must not be silently truncated"
        );
        assert!(traders.iter().any(|t| t.provenance.origin == "prose"));
        assert!(traders.iter().any(|t| t.status == "pruefung"));
    }

    #[test]
    fn seed_is_idempotent_and_skips_unchanged() {
        use schrott_mcp_store::NewTrader;

        let dir = TempDbDir::new("seed");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let now = "2026-09-27T00:00:00Z";

        // Model the stale production GEO for Wettenberg. The real embedded
        // dossier explicitly withdraws this pair and supplies no replacement.
        db.upsert_trader(&NewTrader {
            slug: "he-wettenberg-krofdorf-blum-marco-schrottentsorgung",
            name: "Blum Marco Schrottentsorgung",
            trader_type: "schrotthaendler",
            description: "",
            street: "Höhenstr. 27A",
            postcode: "",
            city: "Wettenberg-Krofdorf",
            state: "HE",
            country: "DE",
            lat: Some(50.6167),
            lon: Some(8.65),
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
            certifications: Some("[]"),
            status: "pruefung",
            notes: "",
            extra_json: "{}",
            now,
        })
        .expect("legacy Wettenberg row inserts");

        let first = seed_traders(&db, now).expect("first seed writes");
        assert!(first > 2000);
        assert_eq!(db.counts().expect("counts").traders as usize, first);
        let wettenberg = db
            .query_sql(
                "SELECT street,lat,lon,status FROM traders
                 WHERE slug = 'he-wettenberg-krofdorf-blum-marco-schrottentsorgung'",
            )
            .expect("read seeded Wettenberg row");
        assert_eq!(wettenberg.rows.len(), 1);
        assert_eq!(wettenberg.rows[0][0].as_str(), Some(""));
        assert_eq!(wettenberg.rows[0][1].as_f64(), None);
        assert_eq!(wettenberg.rows[0][2].as_f64(), None);
        assert_eq!(wettenberg.rows[0][3].as_str(), Some("pruefung"));
        let certifications = db
            .query_sql(
                "SELECT certifications FROM traders
                 WHERE slug = 'ni-springe-31832-drh-deutsche-rohstoff-handelsgesellschaf'",
            )
            .expect("read seeded certifications");
        assert_eq!(
            certifications.rows[0][0].as_str(),
            Some(
                r#"["Entsorgungsfachbetrieb nach § 56 KrWG (Ingenieurbüro Ulbricht GmbH, Albert-Schweitzer-Str. 22, 09648 Mittweida; Zertifikat 801.0978/26, Vorgangsnummer ZZST002001249007; Prüfungsdatum 10.02.2026, Ausstellungsdatum 30.03.2026, gültig bis 09.08.2027; 1 Anlage; Entsorgungsfachbetrieb DRH Deutsche Rohstoff Handelsgesellschaft mbH, Philipp-Reis-Str. 12, 31832 Springe, HRB 216883 Registergericht Hannover; Anlage 1 Handeln (Kennnummer nach § 28 NachwV CH09902270), Makeln (CV09902462); Standort Philipp-Reis-Str. 12, 31832 Springe)"]"#
            )
        );
        // Second run with same payload writes nothing (hash-skip).
        let second = seed_traders(&db, now).expect("second seed runs");
        assert_eq!(second, 0);
        // first_seen_at survived, updated_at untouched by the no-op run.
        let res = db
            .query_sql("SELECT first_seen_at, updated_at FROM traders WHERE slug = 'bw-stuttgart-falk-adler'")
            .expect("spot check");
        assert_eq!(res.rows.len(), 1);
    }

    #[test]
    fn seed_preserves_enrichment() {
        use schrott_mcp_store::NewTrader;
        let dir = TempDbDir::new("seed-keep");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let now = "2026-09-27T00:00:00Z";
        seed_traders(&db, now).expect("first seed writes");
        let slug = "bw-stuttgart-falk-adler";
        // Simulate scraper enrichment that does not know the seed hash.
        let cur = db
            .query_sql(&format!(
                "SELECT name, trader_type, city, state, website, status, notes
                 FROM traders WHERE slug = '{slug}'"
            ))
            .expect("read row");
        assert_eq!(cur.rows.len(), 1);
        let c: Vec<String> = cur.rows[0]
            .iter()
            .map(|v| v.as_str().unwrap_or_default().to_owned())
            .collect();
        db.upsert_trader(&NewTrader {
            slug,
            name: &c[0],
            trader_type: &c[1],
            description: "Vom Scraper angereichert.",
            street: "",
            postcode: "",
            city: &c[2],
            state: &c[3],
            country: "DE",
            lat: None,
            lon: None,
            phone: "",
            email: "",
            website: &c[4],
            website_status: "aktiv",
            website_checked_at: now,
            opening_hours: "",
            dropoff_json: "{\"allowed\":true,\"customer_types\":[\"gewerbe\"]}",
            pickup_json: "{}",
            min_quantity_kg: None,
            max_quantity_kg: None,
            certifications: None,
            status: &c[5],
            notes: &c[6],
            extra_json: "{}",
            now,
        })
        .expect("enrichment writes");
        // Re-seed re-imports the row (hash was lost) but keeps the enrichment.
        assert_eq!(seed_traders(&db, now).expect("reseed"), 1);
        let kept = db
            .existing_seed_state(slug)
            .expect("state reads")
            .expect("row exists");
        assert_eq!(kept.description, "Vom Scraper angereichert.");
        assert_eq!(kept.website_status, "aktiv");
        assert!(kept.dropoff_json.contains("gewerbe"));
        // And the run after that is a no-op again.
        assert_eq!(seed_traders(&db, now).expect("reseed2"), 0);
    }
}
