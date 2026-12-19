//! Synthetic transition through the real outcome builder and recorder; no HTTP
//! request, production database, file-provenance or whole-snapshot atomicity proof.
use super::{parse_outcome, FIXTURE, SLUG, URL};
use crate::{
    test_support::TempDbDir,
    traders::{record_outcome, RecordOutcome},
};
use schrott_mcp_store::{InternalDb, NewPrice, PriceRow, PublicDb};

// Independently stated catalog quotes, not derived from grade_for/quote_kind.
type Quote = (&'static str, &'static str, &'static str, f64, &'static str);
const QUOTES: [Quote; 9] = [
    ("Mischschrott", "mischschrott", "", 160.0, "EUR/t"),
    (
        "Abbruchschrott",
        "mischschrott",
        "Abbruchschrott",
        175.0,
        "EUR/t",
    ),
    ("Aluminium", "aluminium-gemischt", "", 1.3, "EUR/kg"),
    ("Kupfer", "kupfer-gemischt", "", 7.5, "EUR/kg"),
    ("Messing", "messing", "", 4.3, "EUR/kg"),
    ("Kabelschrott", "kabel-kupfer", "", 2.6, "EUR/kg"),
    ("E-Motoren", "elektromotoren", "", 0.5, "EUR/kg"),
    ("Zink", "zink", "", 1.3, "EUR/kg"),
    ("VA", "edelstahl-gemischt", "", 0.7, "EUR/kg"),
];
const LEGACY_AT: &str = "2026-12-19T03:24:41.805884812+00:00";
const PUBLISHED: &str = "2026-12-04T00:00:00+00:00";
const EXTRA: &str = r#"{"map_v":2,"published_at_basis":"page_stated"}"#;

fn seed_legacy_prices(public: &PublicDb, trader: i64) -> Vec<PriceRow> {
    let mut before = Vec::new();
    // Model the old writer's nine exact Current rows, all with the same
    // amounts as the source. A numeric-only dedupe must not hide the upgrade.
    for (name, material, variant, price, unit) in QUOTES {
        let material_id = public.find_material_id(material).unwrap().unwrap();
        let label = format!(
            "{name} (Preis pro Tonne; Mindestmenge 100 kg bei Eisenschrott, 1 kg bei Nichteisenmetallen; \
             Barauszahlung oder Gutschrift, gewogen auf der Fahrzeugwaage bis 60 t und der Kleinmengenswaage in 0,5-kg-Schritten)"
        );
        public
            .record_price(&NewPrice {
                trader_id: trader,
                material_id,
                variant,
                price,
                currency: "EUR",
                unit,
                price_kind: "exact",
                price_min: None,
                price_max: None,
                confidence: Some(1.0),
                source_type: "haendler_angabe",
                published: true,
                source_url: URL,
                observed_at: LEGACY_AT,
                published_at: Some(PUBLISHED),
                valid_from: None,
                valid_to: None,
                notes: &label,
                extra_json: EXTRA,
                ingested_at: LEGACY_AT,
            })
            .unwrap();
        before.push(
            public
                .current_price_for(trader, material_id, variant)
                .unwrap()
                .unwrap(),
        );
    }
    before
}

fn seed_controls(dir: &TempDbDir, sample: &PriceRow) {
    let conn = rusqlite::Connection::open(dir.path().join("public.db")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    conn.execute(
        "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
         VALUES(900000,'bergheim-test-foreign','Foreign',?1,?1)",
        [LEGACY_AT],
    )
    .unwrap();
    // One detached same-key observation and one independent foreign Current.
    for (id, owner, source) in [
        (100, sample.trader_id, URL),
        (101, 900000, "https://other.invalid/"),
    ] {
        conn.execute(
            "INSERT INTO prices(id,trader_id,material_id,variant,price,currency,unit,price_kind,
             price_min,price_max,confidence,source_type,published,source_url,observed_at,published_at,
             valid_from,valid_to,notes,extra_json,ingested_at)
             SELECT ?1,?2,material_id,variant,price,currency,unit,price_kind,
             price_min,price_max,confidence,source_type,published,?3,observed_at,published_at,
             valid_from,valid_to,notes,extra_json,ingested_at FROM prices WHERE id=?4",
            rusqlite::params![id, owner, source, sample.id],
        ).unwrap();
    }
    conn.execute(
        "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
         VALUES(900000,?1,'',101,?2)",
        rusqlite::params![sample.material_id, LEGACY_AT],
    )
    .unwrap();
}

#[tokio::test]
async fn upgrades_ab_prices_preserves_superseded_rows_and_refreshes_on_repeat() {
    let dir = TempDbDir::new("bergheim-ab-recording");
    let public = PublicDb::open(dir.path()).unwrap();
    let internal = InternalDb::open(dir.path()).unwrap();
    crate::seed_metadata(&public).unwrap();
    let trader = public.find_trader_id(SLUG).unwrap().unwrap();
    let before = seed_legacy_prices(&public, trader);
    seed_controls(&dir, &before[0]);
    let rows = |sql: &str| public.query_sql(sql).unwrap().rows;
    let controls = || rows("SELECT * FROM prices WHERE id IN (100,101) ORDER BY id");
    let foreign_current = || rows("SELECT * FROM current_prices WHERE trader_id=900000");
    let independent = controls();
    let foreign = foreign_current();
    assert_eq!(independent.len(), 2);
    assert_eq!(foreign.len(), 1);
    assert_eq!(public.counts().unwrap().prices, 11);
    assert_eq!(public.current_prices_from(trader, URL).unwrap().len(), 9);

    let outcome = parse_outcome(200, FIXTURE).unwrap();
    assert_eq!(outcome.prices.len(), 9);
    assert_eq!(outcome.published_at.as_deref(), Some(PUBLISHED));
    assert_eq!(outcome.fetch_url, URL);
    assert_eq!(outcome.status_code, 200);
    assert_eq!(outcome.byte_len, FIXTURE.len());
    assert!(outcome.website_alive && !outcome.skip_price_acceptances);
    assert!(outcome.acceptances.is_empty());
    assert_eq!(
        outcome.skipped_labels,
        [
            "Blei (keine Annahme des Betriebs)",
            "Batterien (keine Annahme des Betriebs)",
            "Sorte 3 (kein Katalogmaterial)",
            "Eisenspäne (kein Katalogmaterial)",
        ]
    );
    for (i, (p, (_, material, variant, amount, unit))) in
        outcome.prices.iter().zip(QUOTES).enumerate()
    {
        assert_eq!(
            (p.material, p.variant.as_ref(), p.price, p.unit),
            (material, variant, amount, unit)
        );
        assert_eq!(p.currency, "EUR");
        assert_eq!(p.price_max, None);
        assert_eq!(
            (p.price_kind, p.price_min, p.confidence),
            if i < 2 {
                ("approx", Some(amount), Some(0.5))
            } else {
                ("exact", None, Some(1.0))
            }
        );
        if i < 2 {
            assert!(p.label.contains(&format!(
                "Ab-Preis laut Liste: ab {amount:.0},00€ je Tonne;"
            )));
        } else {
            assert_eq!(p.label, before[i].notes);
        }
    }
    let observation = RecordOutcome::Observation(outcome);
    let mut upgraded_ids = [None; 2];
    for stamp in ["2026-12-19T11:20:00Z", "2026-12-19T17:20:00Z"] {
        let at = stamp.parse().unwrap();
        let result = record_outcome(&public, &internal, SLUG, &observation, &at)
            .await
            .unwrap();
        assert_eq!((result.recorded, result.accepted), (9, 0));
        assert_eq!(result.skipped, observation.observation().skipped_labels);
        assert!(result.canaries.is_empty());
        assert_eq!(public.current_prices_from(trader, URL).unwrap().len(), 9);
        assert_eq!(public.counts().unwrap().prices, 13);
        assert_eq!(rows("SELECT * FROM current_prices").len(), 10);
        assert_eq!(controls(), independent);
        assert_eq!(foreign_current(), foreign);
        assert!(rows("SELECT * FROM current_prices WHERE price_id=100").is_empty());
        for (i, old) in before.iter().enumerate() {
            let row = public
                .current_price_for(trader, old.material_id, &old.variant)
                .unwrap()
                .unwrap();
            // Seven exact quotes refresh only their observation/ingestion times.
            let mut expected = old.clone();
            expected.observed_at = at.to_rfc3339();
            expected.ingested_at = at.to_rfc3339();
            if i < 2 {
                assert_ne!(row.id, old.id);
                expected.id = *upgraded_ids[i].get_or_insert(row.id);
                expected.price_kind = "approx".to_owned();
                expected.price_min = Some(old.price);
                expected.confidence = Some(0.5);
                expected.notes = observation.observation().prices[i].label.clone();
                assert!(public
                    .price_history(trader, old.material_id, &old.variant, 10)
                    .unwrap()
                    .contains(old));
            }
            assert_eq!(row, expected);
            assert_eq!(
                public.existing_acceptance(trader, old.material_id).unwrap(),
                Some((true, String::new()))
            );
        }
    }
}
