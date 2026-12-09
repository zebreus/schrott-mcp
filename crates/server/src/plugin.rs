//! One self-contained downloadable package. Schema comes from the running
//! public database, not a second hand-maintained column list.

use std::io::{Cursor, Write as _};

use schrott_mcp_store::PublicDb;
use serde_json::Value;
use zip::{write::SimpleFileOptions, ZipWriter};

const ROOT: &str = "https://schrottindex.de";
const MANIFEST: &str = include_str!("../../../plugins/schrottindex/plugin.json");
const MCP: &str = include_str!("../../../plugins/schrottindex/mcp.json");
const OPENAI_AUTH: &str = include_str!("../../../plugins/schrottindex/openai-auth.json");
const README: &str = include_str!("../../../plugins/schrottindex/README.md");
const SKILL: &str = include_str!("../../../plugins/schrottindex/skills/schrottindex/SKILL.md");
const QUERIES: &str =
    include_str!("../../../plugins/schrottindex/skills/schrottindex/references/queries.sql");

fn manifest_for(source: &str, origin: &str) -> Result<String, serde_json::Error> {
    fn rewrite(value: &mut Value, origin: &str) {
        match value {
            Value::String(s) if s.starts_with(ROOT) => {
                *s = format!("{origin}{}", &s[ROOT.len()..]);
            }
            Value::Object(object) => object.values_mut().for_each(|v| rewrite(v, origin)),
            Value::Array(array) => array.iter_mut().for_each(|v| rewrite(v, origin)),
            _ => {}
        }
    }
    let mut value: Value = serde_json::from_str(source)?;
    rewrite(&mut value, origin);
    serde_json::to_string_pretty(&value)
}

pub fn bundle(db: &PublicDb, origin: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let schema = format!(
        "# Public database schema\n\n\
         Generated from the running public database after migrations. DDL only; \
         no account data or trader records. Re-download after schema changes.\n\n\
         ## Relationships and semantics\n\n\
         - `prices.trader_id` and `trader_materials.trader_id` join `traders.id`.\n\
         - `prices.material_id` and `trader_materials.material_id` join `materials.id`.\n\
         - `current_prices.price_id` joins `prices.id`; its identity is trader + material + variant.\n\
         - `v_current_prices` is the current-price interface, with freshness exclusions in its WHERE clause.\n\
         - `traders_fts.rowid` joins `traders.id`; it indexes name, city and postcode.\n\
         - JSON condition/provenance fields and interpretation rules are explained in `../SKILL.md`.\n\
          - Additional source-snapshot tables are ingestion provenance, not additional price quotes.\n\
          - `pur_bonn_price_corrections.price_id` joins `prices.id`: annotate historical rows with \
          `correction_kind`/`reason` instead of treating retained misattributed/superseded observations as validated quotes.\n\
         - Empty text/NULL means unknown unless a field's semantics explicitly say otherwise.\n\n\
         ## Field conventions\n\n\
         - `traders.trader_type`: {trader_types}.\n\
         - `traders.status`: {statuses}; `traders.state`: {states}.\n\
         - `website_status`: aktiv, tot, blockiert, unbekannt. A dead website is not proof of a closed trader.\n\
         - `lat`/`lon`: WGS84 coordinates; both may be absent. `certifications` is a JSON array.\n\
         - `dropoff_json`/`pickup_json`: condition objects with optional `allowed`, \
         `customer_types` (privat/gewerbe), `days` (Mo through So), `time_windows`, \
         `min_quantity_kg`, `max_quantity_kg` and `conditions`. Missing `allowed` is unknown.\n\
         - `trader_materials.accepts`: 1/0 with conditions and a validity window; no row is unknown.\n\
         - `prices.price_kind`: {price_kinds}. See the skill for comparison semantics.\n\
         - `price_min`/`price_max` and `confidence` express uncertainty; absent confidence is unknown.\n\
         - `published`: 1 means trader-published, not independently guaranteed. Common `source_type` values: \
         haendler_angabe, portal, dritte, telefonisch, vor_ort, schaetzung, unbekannt.\n\
         - `observed_at`: collection time. `published_at`: page-stated or inferred date; \
         `extra_json.published_at_basis` distinguishes page_stated from observed_price_change.\n\
         - `valid_from`/`valid_to`: NULL bounds are open-ended, not evidence that an old quote is fresh.\n\
         - Read the observation's actual `currency` and `unit`; retain `variant`, `notes` and provenance \
         in `extra_json` when checking grade, quantity tiers or other conditions.\n\n\
         ## SQLite DDL\n\n```sql\n{}```\n",
        db.schema_ddl()?,
        trader_types = schrott_mcp_ingestion::seed_traders::TRADER_TYPES.join(", "),
        statuses = schrott_mcp_ingestion::seed_traders::STATUSES.join(", "),
        states = schrott_mcp_ingestion::seed_traders::STATES.join(", "),
        price_kinds = schrott_mcp_store::public::prices::PRICE_KINDS.join(", "),
    );
    let files = [
        ("plugin.json", manifest_for(MANIFEST, origin)?),
        ("mcp.json", manifest_for(MCP, origin)?),
        ("openai-auth.json", manifest_for(OPENAI_AUTH, origin)?),
        ("README.md", README.to_owned()),
        ("skills/schrottindex/SKILL.md", SKILL.to_owned()),
        ("skills/schrottindex/references/schema.md", schema),
        (
            "skills/schrottindex/references/queries.sql",
            QUERIES.to_owned(),
        ),
    ];
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .unix_permissions(0o644);
    for (name, contents) in files {
        archive.start_file(name, options)?;
        archive.write_all(contents.as_bytes())?;
    }
    Ok(archive.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    #[test]
    fn manifests_are_valid_and_use_the_configured_origin() {
        let mcp: Value =
            serde_json::from_str(&manifest_for(MCP, "https://test.example").unwrap()).unwrap();
        assert_eq!(
            mcp["mcpServers"]["schrottindex"]["url"],
            "https://test.example/mcp"
        );
        assert!(mcp["mcpServers"]["schrottindex"]
            .get("extensions")
            .is_none());
        let auth: Value =
            serde_json::from_str(&manifest_for(OPENAI_AUTH, "https://test.example").unwrap())
                .unwrap();
        assert_eq!(auth["client"]["mode"], "cimd");
        assert_eq!(
            auth["authorizationUrl"],
            "https://test.example/oauth/authorize"
        );
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(manifest["name"], "schrottindex");
        assert!(SKILL.contains("references/schema.md"));
    }

    #[test]
    fn archive_contains_live_schema_and_executable_query_patterns() {
        let dir = std::env::temp_dir().join(format!("schrott-plugin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = PublicDb::open(&dir).unwrap();
        let bytes = bundle(&db, ROOT).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 7);
        let mut schema = String::new();
        archive
            .by_name("skills/schrottindex/references/schema.md")
            .unwrap()
            .read_to_string(&mut schema)
            .unwrap();
        assert!(schema.contains("CREATE TABLE traders"));
        assert!(schema.contains("v_current_prices"));
        assert!(schema.contains("traders_fts"));
        assert!(schema.contains("CREATE TABLE pur_bonn_price_corrections"));
        assert!(SKILL.contains("pur_bonn_price_corrections.price_id"));
        assert!(QUERIES.contains("c.reason AS correction_reason"));
        assert!(!schema.contains("username_hash"));
        assert!(!schema.contains("traders_fts_data"));
        for query in QUERIES.split(";\n").filter(|q| !q.trim().is_empty()) {
            db.query_sql(query)
                .expect("every packaged example executes");
        }
        drop(db);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
