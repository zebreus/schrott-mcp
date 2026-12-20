//! Traders: every Schrotthändler, Wertstoffhändler, Metallhändler,
//! Autoverwerter, Containerdienst, … in Germany.
//!
//! `trader_type` is one of: `schrotthaendler`, `wertstoffhaendler`,
//! `metallhaendler`, `autoverwertung`, `containerdienst`, `schrottplatz`,
//! `mobil` (itinerant buyer), `sonstige`.
//! `status` is one of: `aktiv`, `geschlossen`, `pruefung`, `unbekannt`.
//! `state` holds the Bundesland code (`BW`, `BY`, `BE`, `BB`, `HB`, `HH`,
//! `HE`, `MV`, `NI`, `NW`, `RP`, `SL`, `SN`, `ST`, `SH`, `TH`).
//!
//! Service conditions (`dropoff_json`, `pickup_json`) are JSON objects —
//! drop-off/pickup is never a plain yes/no but tied to conditions:
//! ```json
//! {"allowed": true, "customer_types": ["privat", "gewerbe"],
//!  "days": ["Mo", "Di", "Mi", "Do", "Fr"],
//!  "time_windows": ["08:00-16:00"],
//!  "min_quantity_kg": 50, "max_quantity_kg": null,
//!  "conditions": "nur mit Termin, keine Altautos"}
//! ```
//! A missing `allowed` (or `'{}'`) means unknown. `customer_types` uses
//! `privat`/`gewerbe`; `days` uses `Mo Di Mi Do Fr Sa So`.
//!
//! `extra_json` key registry (everything else stays in typed columns):
//! `seed_section`, `ankauf_raw`, `seed_hash` (seed importer),
//! `review` (human review notes), `aliases` (array of former names),
//! `other_urls` (array of further web presences: Facebook, Kleinanzeigen…).
//! A seed write replaces only its own three keys and keeps every other
//! stored key; `seed_file` was retired and is still removed.
//! `notes` remains free prose (specialties from research); `description`
//! is the curated German description (filled by scrapers/enrichment).

use rusqlite::{params, OptionalExtension as _};

use super::PublicDb;
use crate::error::StoreError;

pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS traders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    trader_type TEXT NOT NULL DEFAULT 'sonstige',
    description TEXT NOT NULL DEFAULT '',
    street TEXT NOT NULL DEFAULT '',
    postcode TEXT NOT NULL DEFAULT '',
    city TEXT NOT NULL DEFAULT '',
    state TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT 'DE',
    lat REAL,
    lon REAL,
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    website TEXT NOT NULL DEFAULT '',
    website_status TEXT NOT NULL DEFAULT 'unbekannt',
    website_checked_at TEXT NOT NULL DEFAULT '',
    opening_hours TEXT NOT NULL DEFAULT '',
    dropoff_json TEXT NOT NULL DEFAULT '{}',
    pickup_json TEXT NOT NULL DEFAULT '{}',
    min_quantity_kg REAL,
    max_quantity_kg REAL,
    certifications TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'aktiv',
    notes TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}',
    first_seen_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_traders_city ON traders(city);
CREATE INDEX IF NOT EXISTS idx_traders_postcode ON traders(postcode);
CREATE INDEX IF NOT EXISTS idx_traders_state ON traders(state);
CREATE INDEX IF NOT EXISTS idx_traders_type ON traders(trader_type);
CREATE INDEX IF NOT EXISTS idx_traders_status ON traders(status);
CREATE VIRTUAL TABLE IF NOT EXISTS traders_fts USING fts5(
    name, city, postcode, content='traders', content_rowid='id'
);
";

/// Content-sync triggers for `traders_fts`. Kept separate from [`SCHEMA`]
/// because migrations must drop them first: any ALTER/UPDATE on an FTS5
/// content table with these triggers present corrupts the schema.
pub(super) const TRIGGERS: &str = "
CREATE TRIGGER traders_ai AFTER INSERT ON traders BEGIN
    INSERT INTO traders_fts(rowid, name, city, postcode)
    VALUES (new.id, new.name, new.city, new.postcode);
END;
CREATE TRIGGER traders_ad AFTER DELETE ON traders BEGIN
    INSERT INTO traders_fts(traders_fts, rowid, name, city, postcode)
    VALUES ('delete', old.id, old.name, old.city, old.postcode);
END;
CREATE TRIGGER traders_au AFTER UPDATE ON traders BEGIN
    INSERT INTO traders_fts(traders_fts, rowid, name, city, postcode)
    VALUES ('delete', old.id, old.name, old.city, old.postcode);
    INSERT INTO traders_fts(rowid, name, city, postcode)
    VALUES (new.id, new.name, new.city, new.postcode);
END;
";

/// Bring an existing `traders` table up to the current schema.
/// Additive only (new code never depends on column order): missing columns
/// are added, service-condition JSON is backfilled once from legacy boolean
/// flags, and second-precision UTC `Z` timestamps are normalized once.
/// Fresh databases already match.
pub(super) fn migrate(conn: &rusqlite::Connection) -> Result<(), StoreError> {
    // Triggers first: DDL/DML on an FTS5 content table with live
    // content-sync triggers corrupts the schema. The backfill below only
    // touches non-indexed columns, so no FTS rebuild is needed.
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS traders_ai;
         DROP TRIGGER IF EXISTS traders_ad;
         DROP TRIGGER IF EXISTS traders_au;",
    )?;
    let mut cols = std::collections::HashSet::new();
    for col in conn
        .prepare("SELECT name FROM pragma_table_info('traders')")?
        .query_map([], |r| r.get::<_, String>(0))?
    {
        cols.insert(col?);
    }
    let add = |sql: &str| conn.execute_batch(sql);
    if !cols.contains("description") {
        add("ALTER TABLE traders ADD COLUMN description TEXT NOT NULL DEFAULT '';")?;
    }
    if !cols.contains("dropoff_json") {
        add("ALTER TABLE traders ADD COLUMN dropoff_json TEXT NOT NULL DEFAULT '{}';")?;
    }
    if !cols.contains("pickup_json") {
        add("ALTER TABLE traders ADD COLUMN pickup_json TEXT NOT NULL DEFAULT '{}';")?;
    }
    if !cols.contains("max_quantity_kg") {
        add("ALTER TABLE traders ADD COLUMN max_quantity_kg REAL;")?;
    }
    if !cols.contains("website_status") {
        add("ALTER TABLE traders ADD COLUMN website_status TEXT NOT NULL DEFAULT 'unbekannt';")?;
    }
    if !cols.contains("website_checked_at") {
        add("ALTER TABLE traders ADD COLUMN website_checked_at TEXT NOT NULL DEFAULT '';")?;
    }
    // Legacy boolean flags -> condition JSON happened once, long ago
    // (every live database already went through it). The '{}' value now
    // legitimately means "unknown", so no data backfill may ever rerun:
    // PRAGMA user_version merely marks the migration done. The flag
    // columns stay in old files as inert leftovers (DROP COLUMN on an
    // FTS5 content table corrupts the schema).
    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(user_version), 0) FROM pragma_user_version",
        [],
        |r| r.get(0),
    )?;
    if version < 1 {
        conn.execute_batch("PRAGMA user_version = 1;")?;
    }
    if version < 2 {
        conn.execute_batch(
            "UPDATE traders
             SET first_seen_at = substr(first_seen_at, 1, 19) || '.000000000+00:00'
             WHERE length(first_seen_at) = 20
               AND first_seen_at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9]Z';
             PRAGMA user_version = 2;",
        )?;
    }
    conn.execute_batch(TRIGGERS)?;
    Ok(())
}

/// True when two values of a field denote the same thing and differ only in
/// their spelling.
///
/// * **phone:** the digit sequence decides. The country code ("+49"/"0049")
///   and the "Auslands-Null" "(0)" are removed, so
///   "+49 (0) 33452 49 37 30" and "033452 493730" are the same number.
/// * **street:** the German street suffix is normalized ("Straße"/"strasse"/
///   "str." → "str") and the spacing is collapsed, so "Hafenrandstraße 5-6"
///   and "Hafenrandstr. 5-6" are the same address.
/// * **lat/lon:** the number decides, not its spelling. A coordinate written
///   with a trailing zero ("49.884893" vs. "49.8848930") is the same point;
///   overwriting it would be format churn on an unchanged value.
/// * every other field: an exact comparison.
pub fn same_value(field: &str, new: &str, old: &str) -> bool {
    match field {
        "phone" => phone_key(new) == phone_key(old),
        "street" => street_key(new) == street_key(old),
        "lat" | "lon" => coordinate_key(new) == coordinate_key(old),
        _ => false,
    }
}

/// The comparable key of a coordinate: the numeric value. Not a number
/// (empty or unparsable) stays an exact string comparison, so a malformed
/// value is never treated as "the same" as another one.
fn coordinate_key(s: &str) -> String {
    let t = s.trim();
    match t.parse::<f64>() {
        Ok(v) => format!("{v:.9}"),
        Err(_) => t.to_owned(),
    }
}

/// The comparable key of a phone number: the digits without the country code
/// and without the "Auslands-Null".
fn phone_key(s: &str) -> String {
    let mut t = s.replace("(0)", " ");
    let trimmed = t.trim_start();
    for prefix in ["+49", "0049"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            t = rest.to_owned();
            break;
        }
    }
    let mut digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    // Die Inlandform traegt die Trunknull; die gedruckte Auslandsform laesst
    // sie weg ("(0)" oder gar nichts).
    if !digits.starts_with('0') {
        digits.insert(0, '0');
    }
    digits
}

/// The comparable key of a street: the suffix normalized, the spacing
/// collapsed, the case folded.
fn street_key(s: &str) -> String {
    let mut t = s.to_lowercase();
    t = t.replace("strasse", "str").replace("straße", "str");
    // Punkte, Bindestriche und der Leerraum tragen keine Bedeutung
    // ("Robert-Bosch-Str. 24" und "Robert-Boschstr. 24" sind dieselbe
    // Anschrift, ebenso "Blankenburger Str. 18 - 20" und "Blankenburger Str.
    // 18-20"). Sie werden **vollstaendig entfernt** - mit einem Leerzeichen
    // blieben "18 - 20" ("18 20") und "18-20" ("1820") zwei Schluessel.
    t = t.replace('.', "").replace('-', "").replace('\u{2013}', "");
    t.split_whitespace().collect::<Vec<_>>().join("")
}

/// One trader row, as stored.
#[derive(Debug, Clone)]
pub struct TraderRow {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub trader_type: String,
    pub description: String,
    pub street: String,
    pub postcode: String,
    pub city: String,
    pub state: String,
    pub country: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub phone: String,
    pub email: String,
    pub website: String,
    pub website_status: String,
    pub website_checked_at: String,
    pub opening_hours: String,
    pub dropoff_json: String,
    pub pickup_json: String,
    pub min_quantity_kg: Option<f64>,
    pub max_quantity_kg: Option<f64>,
    pub certifications: String,
    pub status: String,
    pub notes: String,
    pub extra_json: String,
    pub first_seen_at: String,
    pub updated_at: String,
}

/// Fields for [`PublicDb::upsert_trader`]. Identity (`slug`) plus payload;
/// `first_seen_at` is only set on insert. Certifications change only when
/// explicitly supplied; scraper updates pass `None` to preserve them.
pub struct NewTrader<'a> {
    pub slug: &'a str,
    pub name: &'a str,
    pub trader_type: &'a str,
    pub description: &'a str,
    pub street: &'a str,
    pub postcode: &'a str,
    pub city: &'a str,
    pub state: &'a str,
    pub country: &'a str,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub phone: &'a str,
    pub email: &'a str,
    pub website: &'a str,
    pub website_status: &'a str,
    pub website_checked_at: &'a str,
    pub opening_hours: &'a str,
    pub dropoff_json: &'a str,
    pub pickup_json: &'a str,
    pub min_quantity_kg: Option<f64>,
    pub max_quantity_kg: Option<f64>,
    /// `Some` replaces the curated certification JSON; `None` preserves it.
    pub certifications: Option<&'a str>,
    pub status: &'a str,
    pub notes: &'a str,
    pub extra_json: &'a str,
    pub now: &'a str,
}

/// Extract the last top-level hash occurrence if it is a string, without
/// recursively parsing unrelated enrichment. A malformed or non-object payload
/// still has no usable hash.
fn stored_seed_hash(extra: &str) -> Option<String> {
    let entries: std::collections::BTreeMap<String, &serde_json::value::RawValue> =
        serde_json::from_str(extra).ok()?;
    serde_json::from_str(entries.get("seed_hash")?.get()).ok()
}

/// Stored values the seed importer preserves when the dossier leaves them
/// empty, including scraper/human enrichment and curated certifications.
#[derive(Debug, Clone, Default)]
pub struct SeedKept {
    pub seed_hash: Option<String>,
    /// Raw stored `extra_json` text. The seed importer merges the
    /// enrichment-owned keys out of it instead of dropping them.
    pub extra_json: String,
    pub description: String,
    pub dropoff_json: String,
    pub pickup_json: String,
    pub website: String,
    pub website_status: String,
    pub website_checked_at: String,
    pub phone: String,
    pub email: String,
    pub opening_hours: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub certifications: String,
    /// Die recherchierte Adresse, wie sie in der Datenbank steht. Ein Dossier,
    /// das eine andere Schreibweise derselben Adresse fuehrt, darf sie nicht
    /// ueberschreiben (Owner-Entscheidung E-16) - und ein **leeres** Dossier-Feld
    /// soll sie weiterhin entfernen (Beleg zurueckgenommen).
    pub street: String,
    pub postcode: String,
    pub city: String,
}

impl PublicDb {
    /// Insert a trader or refresh a known one (matched by `slug`).
    pub fn upsert_trader(&self, t: &NewTrader<'_>) -> Result<i64, StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO traders
             (slug, name, trader_type, description, street, postcode, city, state, country,
              lat, lon, phone, email, website, website_status, website_checked_at,
              opening_hours, dropoff_json, pickup_json,
              min_quantity_kg, max_quantity_kg,
              certifications, status, notes, extra_json, first_seen_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                      ?16, ?17, ?18, ?19, ?20, ?21, COALESCE(?22, '[]'), ?23, ?24, ?25, ?26, ?26)
             ON CONFLICT(slug) DO UPDATE SET
              name = excluded.name, trader_type = excluded.trader_type,
              description = excluded.description,
              street = excluded.street, postcode = excluded.postcode,
              city = excluded.city, state = excluded.state,
              country = excluded.country, lat = excluded.lat, lon = excluded.lon,
              phone = excluded.phone, email = excluded.email,
              website = excluded.website, website_status = excluded.website_status,
              website_checked_at = excluded.website_checked_at,
              opening_hours = excluded.opening_hours,
              dropoff_json = excluded.dropoff_json,
              pickup_json = excluded.pickup_json,
              min_quantity_kg = excluded.min_quantity_kg,
              max_quantity_kg = excluded.max_quantity_kg,
               certifications = CASE WHEN ?22 IS NULL THEN traders.certifications
                                     ELSE excluded.certifications END,
               status = excluded.status,
              notes = excluded.notes, extra_json = excluded.extra_json,
              updated_at = excluded.updated_at",
            params![
                t.slug,
                t.name,
                t.trader_type,
                t.description,
                t.street,
                t.postcode,
                t.city,
                t.state,
                t.country,
                t.lat,
                t.lon,
                t.phone,
                t.email,
                t.website,
                t.website_status,
                t.website_checked_at,
                t.opening_hours,
                t.dropoff_json,
                t.pickup_json,
                t.min_quantity_kg,
                t.max_quantity_kg,
                t.certifications,
                t.status,
                t.notes,
                t.extra_json,
                t.now,
            ],
        )?;
        let id: i64 = conn.query_row(
            "SELECT id FROM traders WHERE slug = ?1",
            params![t.slug],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    /// Internal id for a trader slug, if known.
    pub fn find_trader_id(&self, slug: &str) -> Result<Option<i64>, StoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id FROM traders WHERE slug = ?1",
            params![slug],
            |r| r.get(0),
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Update contact/address fields from website enrichment (Impressum).
    /// Only non-empty extracted values are applied; `city` fills only an
    /// empty cell (seed districts like "Reinickendorf" are more precise
    /// than an Impressum "Berlin"). Returns the changed field names.
    /// `website_alive` marks a successfully fetched site (aktiv + check
    /// timestamp); a missing Impressum never marks anything tot.
    #[allow(clippy::too_many_arguments)]
    pub fn set_trader_info(
        &self,
        slug: &str,
        street: &str,
        postcode: &str,
        city: &str,
        phone: &str,
        email: &str,
        website_alive: bool,
        now: &str,
    ) -> Result<Vec<String>, StoreError> {
        let conn = self.lock()?;
        let cur: Option<(String, String, String, String, String)> = conn
            .query_row(
                "SELECT street, postcode, city, phone, email FROM traders WHERE slug = ?1",
                params![slug],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(StoreError::from)?;
        let Some((c_street, c_postcode, c_city, c_phone, c_email)) = cur else {
            return Ok(Vec::new());
        };
        let mut changed = Vec::new();
        let mut set = Vec::new();
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        // (column, extracted, current, fill_empty_only)
        let fields = [
            ("street", street, c_street.as_str(), false),
            ("postcode", postcode, c_postcode.as_str(), false),
            ("city", city, c_city.as_str(), true),
            ("phone", phone, c_phone.as_str(), false),
            ("email", email, c_email.as_str(), false),
        ];
        for (col, new, old, empty_only) in fields {
            if new.is_empty() || new == old || (empty_only && !old.is_empty()) {
                continue;
            }
            // A scraper often writes the *same* value in another spelling
            // ("Hafenrandstraße 5-6" vs. "Hafenrandstr. 5-6", "06021/8460-0"
            // vs. "06021 84600"). Overwriting the researched seed value with
            // such a variant would make the row flip on every cycle and would
            // fail the release verifier without any factual change. A pure
            // formatting difference is therefore not a change.
            if same_value(col, new, old) {
                continue;
            }
            changed.push(col.to_owned());
            set.push(format!("{col} = ?"));
            args.push(rusqlite::types::Value::Text(new.to_owned()));
        }
        if website_alive {
            changed.push("website_status".to_owned());
            set.push("website_status = 'aktiv'".to_owned());
            changed.push("website_checked_at".to_owned());
            set.push("website_checked_at = ?".to_owned());
            args.push(rusqlite::types::Value::Text(now.to_owned()));
        }
        if set.is_empty() {
            return Ok(changed);
        }
        args.push(rusqlite::types::Value::Text(now.to_owned()));
        args.push(rusqlite::types::Value::Text(slug.to_owned()));
        let sql = format!(
            "UPDATE traders SET {}, updated_at = ? WHERE slug = ?",
            set.join(", ")
        );
        conn.execute(&sql, rusqlite::params_from_iter(args))?;
        Ok(changed)
    }

    /// Enrichment-owned columns for a trader slug: seed hash plus every
    /// column the seed importer preserves when the seed row leaves it
    /// empty (description, service conditions, website state).
    pub fn existing_seed_state(&self, slug: &str) -> Result<Option<SeedKept>, StoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT extra_json, description, dropoff_json, pickup_json,
                    website, website_status, website_checked_at, phone,
                    email, opening_hours, lat, lon, certifications,
                    street, postcode, city
             FROM traders WHERE slug = ?1",
            params![slug],
            |r| {
                let extra: String = r.get(0)?;
                let seed_hash = stored_seed_hash(&extra);
                Ok(SeedKept {
                    seed_hash,
                    extra_json: extra,
                    description: r.get(1)?,
                    dropoff_json: r.get(2)?,
                    pickup_json: r.get(3)?,
                    website: r.get(4)?,
                    website_status: r.get(5)?,
                    website_checked_at: r.get(6)?,
                    phone: r.get(7)?,
                    email: r.get(8)?,
                    opening_hours: r.get(9)?,
                    lat: r.get(10)?,
                    lon: r.get(11)?,
                    certifications: r.get(12)?,
                    street: r.get(13)?,
                    postcode: r.get(14)?,
                    city: r.get(15)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Full-text search over name/city/postcode (FTS5, prefix matching).
    /// Used by tests and future ingestion; agents can use `traders_fts`
    /// directly in SQL (`JOIN traders_fts f ON t.id = f.rowid`).
    pub fn search_traders(&self, query: &str, limit: i64) -> Result<Vec<TraderRow>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT t.id, t.slug, t.name, t.trader_type, t.description, t.street, t.postcode,
                    t.city, t.state, t.country, t.lat, t.lon, t.phone, t.email,
                    t.website, t.website_status, t.website_checked_at, t.opening_hours,
                    t.dropoff_json, t.pickup_json,
                    t.min_quantity_kg, t.max_quantity_kg, t.certifications, t.status, t.notes,
                    t.extra_json, t.first_seen_at, t.updated_at
             FROM traders_fts f JOIN traders t ON t.id = f.rowid
             WHERE traders_fts MATCH ?1 ORDER BY rank LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![query, limit], row_to_trader)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

fn row_to_trader(r: &rusqlite::Row<'_>) -> rusqlite::Result<TraderRow> {
    Ok(TraderRow {
        id: r.get(0)?,
        slug: r.get(1)?,
        name: r.get(2)?,
        trader_type: r.get(3)?,
        description: r.get(4)?,
        street: r.get(5)?,
        postcode: r.get(6)?,
        city: r.get(7)?,
        state: r.get(8)?,
        country: r.get(9)?,
        lat: r.get(10)?,
        lon: r.get(11)?,
        phone: r.get(12)?,
        email: r.get(13)?,
        website: r.get(14)?,
        website_status: r.get(15)?,
        website_checked_at: r.get(16)?,
        opening_hours: r.get(17)?,
        dropoff_json: r.get(18)?,
        pickup_json: r.get(19)?,
        min_quantity_kg: r.get(20)?,
        max_quantity_kg: r.get(21)?,
        certifications: r.get(22)?,
        status: r.get(23)?,
        notes: r.get(24)?,
        extra_json: r.get(25)?,
        first_seen_at: r.get(26)?,
        updated_at: r.get(27)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{migrate, same_value, stored_seed_hash, NewTrader, PublicDb, SCHEMA};
    use crate::test_support::TempDbDir;

    fn trader<'a>(slug: &'a str, name: &'a str, city: &'a str, now: &'a str) -> NewTrader<'a> {
        NewTrader {
            slug,
            name,
            trader_type: "schrotthaendler",
            description: "Ankauf von Schrott und Metallen.",
            street: "",
            postcode: "",
            city,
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
            dropoff_json: "{\"allowed\":true,\"customer_types\":[\"privat\",\"gewerbe\"]}",
            pickup_json: "{\"allowed\":false}",
            min_quantity_kg: None,
            max_quantity_kg: None,
            certifications: Some("[]"),
            status: "aktiv",
            notes: "",
            extra_json: "{}",
            now,
        }
    }

    #[test]
    fn seed_hash_reads_last_string_and_ignores_deep_enrichment() {
        let deep = format!("{}null{}", "[".repeat(160), "]".repeat(160));
        let valid = format!(r#"{{"deep":{deep},"seed_hash":"old","seed_\u0068ash":"new"}}"#);
        assert_eq!(stored_seed_hash(&valid).as_deref(), Some("new"));
        for (text, expected) in [
            (r#"{"seed_hash":"one"}"#, Some("one")),
            (r#"{"seed_hash":""}"#, Some("")),
            (r#"{"seed_hash":false,"seed_hash":"last"}"#, Some("last")),
            (r#"{"seed_hash":"first","seed_hash":null}"#, None),
            (r#"{"seed_hash":123}"#, None),
            (r#"{"other":1}"#, None),
            (r#"{"seed_hash":"one",}"#, None),
            (r#"{"seed_hash":"one"} trailing"#, None),
            ("[]", None),
            ("null", None),
            ("not json", None),
        ] {
            assert_eq!(stored_seed_hash(text).as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn upsert_and_fts_search() {
        let dir = TempDbDir::new("traders");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let now = "2026-09-27T00:00:00Z";
        let id = db
            .upsert_trader(&trader(
                "mueller-berlin",
                "Müller Schrott GmbH",
                "Berlin",
                now,
            ))
            .expect("insert");
        assert_eq!(
            db.find_trader_id("mueller-berlin").expect("lookup"),
            Some(id)
        );
        // Update keeps the id, refreshes the payload.
        let id2 = db
            .upsert_trader(&trader(
                "mueller-berlin",
                "Müller Schrott AG",
                "Berlin",
                now,
            ))
            .expect("update");
        assert_eq!(id, id2);
        let hits = db.search_traders("Müller*", 10).expect("fts");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "Müller Schrott AG");
        assert_eq!(
            hits[0].dropoff_json,
            "{\"allowed\":true,\"customer_types\":[\"privat\",\"gewerbe\"]}"
        );
        let none = db.search_traders("Hamburg*", 10).expect("fts");
        assert!(none.is_empty());
    }

    #[test]
    fn scraper_upsert_preserves_certifications_but_seed_can_clear_them() {
        let dir = TempDbDir::new("certifications");
        let db = PublicDb::open(dir.path()).expect("test db opens");
        let now = "2026-10-04T00:00:00Z";

        let mut initial = trader("certified-dealer", "Certified Dealer", "Berlin", now);
        initial.certifications = Some(r#"["Entsorgungsfachbetrieb"]"#);
        db.upsert_trader(&initial).expect("insert certified trader");

        let mut scrape = trader("certified-dealer", "Certified Dealer", "Berlin", now);
        scrape.certifications = None;
        db.upsert_trader(&scrape).expect("scraper update");

        let stored: String = db
            .query_sql("SELECT certifications FROM traders WHERE slug = 'certified-dealer'")
            .expect("read certifications")
            .rows[0][0]
            .as_str()
            .expect("text")
            .to_owned();
        assert_eq!(stored, r#"["Entsorgungsfachbetrieb"]"#);

        let mut clear = trader("certified-dealer", "Certified Dealer", "Berlin", now);
        clear.certifications = Some("[]");
        db.upsert_trader(&clear)
            .expect("explicitly clear certification");
        let cleared: String = db
            .query_sql("SELECT certifications FROM traders WHERE slug = 'certified-dealer'")
            .expect("read cleared certifications")
            .rows[0][0]
            .as_str()
            .expect("text")
            .to_owned();
        assert_eq!(cleared, "[]");
    }

    #[test]
    fn legacy_boolean_flags_stay_inert() {
        let dir = TempDbDir::new("migrate");
        // Simulate a pre-migration database file with the boolean flags.
        {
            let conn = rusqlite::Connection::open(dir.path().join("public.db")).expect("old db");
            conn.execute_batch(
                "CREATE TABLE traders (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, slug TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL, trader_type TEXT NOT NULL DEFAULT 'sonstige',
                    street TEXT NOT NULL DEFAULT '', postcode TEXT NOT NULL DEFAULT '',
                    city TEXT NOT NULL DEFAULT '', state TEXT NOT NULL DEFAULT '',
                    country TEXT NOT NULL DEFAULT 'DE', lat REAL, lon REAL,
                    phone TEXT NOT NULL DEFAULT '', email TEXT NOT NULL DEFAULT '',
                    website TEXT NOT NULL DEFAULT '', opening_hours TEXT NOT NULL DEFAULT '',
                    accepts_dropoff INTEGER NOT NULL DEFAULT 1,
                    accepts_pickup INTEGER NOT NULL DEFAULT 0,
                    min_quantity_kg REAL, certifications TEXT NOT NULL DEFAULT '[]',
                    status TEXT NOT NULL DEFAULT 'aktiv', notes TEXT NOT NULL DEFAULT '',
                    extra_json TEXT NOT NULL DEFAULT '{}',
                    first_seen_at TEXT NOT NULL, updated_at TEXT NOT NULL);",
            )
            .expect("old schema");
            conn.execute(
                "INSERT INTO traders (slug, name, accepts_dropoff, accepts_pickup,
                                      first_seen_at, updated_at)
                 VALUES ('alt-dealer', 'Alt Dealer', 1, 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                [],
            )
            .expect("old row");
        }
        let db = PublicDb::open(dir.path()).expect("open migrates");
        // New columns exist; legacy flags are NOT reinterpreted (an empty
        // condition object means unknown — never backfilled from stale
        // booleans, which would clobber honest '{}' rows on every open).
        let res = db
            .query_sql(
                "SELECT dropoff_json, pickup_json, description, max_quantity_kg,
                        website_status FROM traders WHERE slug = 'alt-dealer'",
            )
            .expect("migrated columns");
        assert_eq!(res.rows.len(), 1);
        assert_eq!(res.rows[0][0].as_str(), Some("{}"));
        assert_eq!(res.rows[0][1].as_str(), Some("{}"));
        let cols = db
            .query_sql("SELECT name FROM pragma_table_info('traders')")
            .expect("pragma");
        let names: Vec<&str> = cols
            .rows
            .iter()
            .filter_map(|r| r.first()?.as_str())
            .collect();
        assert!(names.contains(&"dropoff_json"));
        assert!(names.contains(&"description"));
        assert!(names.contains(&"website_status"));
    }

    #[test]
    fn migration_normalizes_second_precision_utc_z_timestamp() {
        let conn = rusqlite::Connection::open_in_memory().expect("memory db");
        conn.execute_batch(SCHEMA).expect("schema");
        conn.execute(
            "INSERT INTO traders (slug, name, first_seen_at, updated_at)
             VALUES ('old-timestamp', 'Old Timestamp', '2026-09-30T21:14:19Z', 'unchanged')",
            [],
        )
        .expect("insert old timestamp");
        conn.execute_batch("PRAGMA user_version = 1;")
            .expect("set previous version");

        migrate(&conn).expect("migration");

        let (first_seen_at, updated_at): (String, String) = conn
            .query_row(
                "SELECT first_seen_at, updated_at FROM traders WHERE slug = 'old-timestamp'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read migrated row");
        assert_eq!(first_seen_at, "2026-09-30T21:14:19.000000000+00:00");
        assert_eq!(updated_at, "unchanged");

        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("read schema version");
        assert_eq!(version, 2);
    }

    #[test]
    fn formatting_variants_are_not_a_change() {
        // Der Scraper schreibt dieselbe Nummer in anderer Schreibweise - das
        // ist kein Wertwechsel und darf den Seedwert nicht ueberschreiben.
        assert!(same_value("phone", "06021/8460-0", "06021 84600"));
        assert!(same_value(
            "phone",
            "+49 (0) 33452 49 37 30",
            "033452 493730"
        ));
        assert!(same_value(
            "street",
            "Hafenrandstraße 5-6",
            "Hafenrandstr. 5-6"
        ));
        assert!(same_value(
            "street",
            "Robert-Bosch-Str. 24",
            "Robert-Boschstr. 24"
        ));
        assert!(same_value(
            "street",
            "Robert-Bosch-Straße 24",
            "Robert-Bosch-Str. 24"
        ));
        // Bindestriche mit und ohne Leerzeichen sind dieselbe Anschrift.
        assert!(same_value(
            "street",
            "Blankenburger Str. 18 - 20",
            "Blankenburger Str. 18-20"
        ));
        assert!(same_value(
            "street",
            "Senator-Bömers Straße 10",
            "Senator-Bömers-Straße 10"
        ));
        assert!(same_value(
            "street",
            "Hafenrandstr. 5-6",
            "Hafenrandstraße 5-6"
        ));
        // Koordinaten: dieselbe Zahl in anderer Schreibweise ist derselbe
        // Punkt - ein Ueberschreiben waere reiner Format-Churn.
        assert!(same_value("lat", "49.8848930", "49.884893"));
        assert!(same_value("lon", "8.6224784", "8.62247840"));
        assert!(same_value("lat", "49.884893", "49.884893"));
        // Ein anderer Punkt bleibt ein Wechsel.
        assert!(!same_value("lat", "49.8848931", "49.884893"));
        assert!(!same_value("lon", "8.6224784", "8.6224785"));
        // Verschiedene Nummern oder Adressen bleiben ein Wechsel.
        assert!(!same_value("phone", "06021 84601", "06021 84600"));
        assert!(!same_value(
            "street",
            "Hafenrandstr. 5-7",
            "Hafenrandstr. 5-6"
        ));
        // Andere Felder werden nie als gleich behandelt.
        assert!(!same_value("email", "a@b.de", "A@B.DE"));
    }
}
