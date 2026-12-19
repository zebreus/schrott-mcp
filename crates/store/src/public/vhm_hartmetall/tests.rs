use super::*;
use crate::test_support::TempDbDir;
use serde_json::{json, Value};

const TRADER_ID: i64 = 10408;
const MATERIAL_ID: i64 = 1376;
const FIRST: &str = "2026-12-18T02:25:00.010000000+00:00";
const LATER: &str = "2026-12-18T08:25:00.000000000+00:00";
const RETURN: &str = "2026-12-19T02:25:00.000000000+00:00";
const CONTACT: VhmContact<'static> = VhmContact {
    street: "Grünenplatzstraße 1a",
    postcode: "42899",
    city: "Remscheid",
    phone: "017670524959",
    email: "info@vhm-hartmetall.de",
};

fn setup(name: &str, legacy: bool) -> (TempDbDir, PublicDb) {
    setup_pair(name, legacy, TRADER_ID, MATERIAL_ID)
}

fn setup_pair(name: &str, legacy: bool, trader: i64, material: i64) -> (TempDbDir, PublicDb) {
    let dir = TempDbDir::new(name);
    let db = PublicDb::open(dir.path()).unwrap();
    seed_pair(&db, legacy, trader, material);
    (dir, db)
}

fn seed_pair(db: &PublicDb, legacy: bool, trader: i64, material: i64) {
    let conn = db.lock().unwrap();
    conn.execute(
        "INSERT INTO traders(id,slug,name,city,first_seen_at,updated_at)
         VALUES(?1,?2,'VHM','Remscheid-Lüttringhausen',?3,?3)",
        params![trader, TRADER, LEGACY_OBSERVED],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO materials(id,slug,name_de,unit,updated_at) VALUES(?1,?2,'Hartmetall','EUR/kg',?3)",
        params![material, MATERIAL, LEGACY_OBSERVED],
    ).unwrap();
    if legacy {
        // Independent expected preimage from the owner's 18 December read-only check.
        for (id, variant, label, lo, hi, pointer_at) in [
            (
                186371,
                "Schlamm",
                "Hartmetallschlamm",
                32.0,
                40.0,
                "2026-12-04T23:04:55.719816551+00:00",
            ),
            (
                186370,
                "Widia",
                "Widia",
                50.0,
                58.0,
                "2026-12-04T23:04:55.719816551+00:00",
            ),
            (
                187744,
                "Wendeschneidplatten",
                "Wendeschneidplatten",
                54.0,
                62.0,
                "2026-12-05T05:10:36.774278939+00:00",
            ),
            (
                187745,
                "gemischt",
                "Hartmetall gemischt",
                52.5,
                60.5,
                "2026-12-05T05:10:36.774278939+00:00",
            ),
            (
                187746,
                "VHM-Fräser & Bohrer",
                "VHM-Fräser & VHM-Bohrer",
                54.0,
                62.0,
                "2026-12-05T05:10:36.774278939+00:00",
            ),
        ] {
            conn.execute(
                "INSERT INTO prices(trader_id,material_id,variant,price,price_kind,price_min,price_max,
                 confidence,source_type,published,source_url,observed_at,published_at,notes,extra_json,ingested_at,id)
                 VALUES(?1,?2,?3,?4,'range',?5,?4,0.5,'haendler_angabe',1,?6,?7,'2026-12-04',?8,
                   '{\"map_v\":2,\"published_at_basis\":\"page_stated\"}',?7,?9)",
                params![trader, material, variant, hi, lo, API_URL,
                    "2026-12-08T11:53:27.393086204+00:00", label, id],
            ).unwrap();
            conn.execute(
                "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
                 VALUES(?1,?2,?3,?4,?5)",
                params![
                    trader,
                    material,
                    variant,
                    conn.last_insert_rowid(),
                    pointer_at
                ],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO trader_materials(trader_id,material_id,conditions,observed_at,updated_at)
             VALUES(?1,?2,'',?3,?3)",
            params![trader, material, "2026-12-08T11:53:27.393086204+00:00"],
        )
        .unwrap();
    }
}

mod native_snapshot;

fn range(
    variant: &'static str,
    label: &'static str,
    minimum: f64,
    price: f64,
) -> VhmQuote<'static> {
    VhmQuote {
        variant,
        label,
        price,
        minimum: Some(minimum),
    }
}

fn quotes() -> [VhmQuote<'static>; 5] {
    [
        range("Wendeschneidplatten", "Wendeschneidplatten", 54.0, 62.0),
        range("gemischt", "Hartmetall gemischt", 52.5, 60.5),
        range("VHM-Fräser & Bohrer", "VHM-Fräser & VHM-Bohrer", 54.0, 62.0),
        range("Widia", "Widia", 54.0, 62.0),
        range("Schlamm", "Hartmetallschlamm", 32.0, 40.0),
    ]
}

fn inquiry<'a>(quotes: &'a [VhmQuote<'a>], at: &'a str) -> VhmSnapshot<'a> {
    VhmSnapshot {
        quotes: &quotes[..4],
        sludge: VhmSludge::AfterAnalysis,
        published_at: "2026-12-16",
        observed_at: at,
        contact: CONTACT,
    }
}

fn numeric<'a>(quotes: &'a [VhmQuote<'a>], at: &'a str) -> VhmSnapshot<'a> {
    VhmSnapshot {
        quotes,
        sludge: VhmSludge::Numeric,
        ..inquiry(quotes, at)
    }
}

fn add_other_pair(db: &PublicDb) {
    db.lock().unwrap().execute_batch(
        "INSERT INTO traders(id,slug,name,first_seen_at,updated_at) VALUES(8,'other','Other','','');
         INSERT INTO materials(id,slug,name_de,unit,updated_at) VALUES(20,'aluminium','Aluminium','EUR/kg','');",
    ).unwrap();
}

fn independent_price(price: f64) -> NewPrice<'static> {
    NewPrice {
        trader_id: TRADER_ID,
        material_id: 20,
        variant: "Schlamm",
        price,
        currency: "EUR",
        unit: "EUR/kg",
        price_kind: "range",
        price_min: Some(32.0),
        price_max: Some(price),
        confidence: Some(0.5),
        source_type: "haendler_angabe",
        published: true,
        source_url: "https://other.invalid/",
        observed_at: RETURN,
        published_at: None,
        valid_from: None,
        valid_to: None,
        notes: "independent",
        extra_json: r#"{"snapshot_owner":"independent"}"#,
        ingested_at: RETURN,
    }
}

fn state(db: &PublicDb) -> [Vec<Vec<Value>>; 8] {
    [
        "SELECT * FROM prices ORDER BY id",
        "SELECT * FROM current_prices ORDER BY trader_id,material_id,variant",
        "SELECT * FROM trader_materials ORDER BY trader_id,material_id",
        "SELECT * FROM vhm_hartmetall_snapshots ORDER BY trader_id,material_id",
        "SELECT * FROM traders ORDER BY id",
        "SELECT * FROM article_acceptance_owners ORDER BY trader_id,material_id",
        "SELECT * FROM materials ORDER BY id",
        "SELECT * FROM sqlite_sequence ORDER BY name",
    ]
    .map(|sql| db.test_query(sql))
}

#[test]
fn vhm_wal_reader_distinguishes_pre_open_schema_from_committed_adoption() {
    // Synthetic v19 file, deliberately without the VHM ledger or owner index.
    // This tests snapshot visibility, not file provenance or writer exclusion.
    let dir = TempDbDir::new("vhm-wal-adoption");
    {
        let conn = Connection::open(dir.path().join("public.db")).unwrap();
        for sql in [
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA user_version=19;",
            traders::SCHEMA,
            traders::TRIGGERS,
            crate::public::materials::SCHEMA,
            prices::SCHEMA,
            prices::VIEW,
        ] {
            conn.execute_batch(sql).unwrap();
        }
        let fixture = PublicDb {
            conn: std::sync::Mutex::new(conn),
        };
        seed_pair(&fixture, true, TRADER_ID, MATERIAL_ID);
        // One detached VHM history row (same pair/source, no Current) and one
        // foreign row: both must survive initialization and adoption verbatim.
        add_other_pair(&fixture);
        fixture.lock().unwrap().execute_batch(
            "INSERT INTO prices(id,trader_id,material_id,variant,price,currency,unit,price_kind,
             price_min,price_max,confidence,source_type,published,source_url,observed_at,
             published_at,notes,extra_json,ingested_at)
             VALUES(186369,10408,1376,'Widia',56.0,'EUR','EUR/kg','range',48.0,56.0,0.5,
             'haendler_angabe',1,'https://www.vhm-hartmetall.de/vhm-preise-aktuell.php',
             '2026-12-01T10:00:00+00:00','2026-11-28','Widia',
             '{\"map_v\":2,\"published_at_basis\":\"page_stated\"}','2026-12-01T10:00:00+00:00');
             INSERT INTO prices(id,trader_id,material_id,variant,price,currency,unit,price_kind,
             price_min,price_max,confidence,source_type,published,source_url,observed_at,
             published_at,notes,extra_json,ingested_at)
             VALUES(186368,8,20,'',12.340000000000001,'EUR','EUR/kg','exact',NULL,NULL,0.25,
             'portal',0,'https://other.invalid/','2026-12-02T10:00:00+00:00',NULL,'foreign','{}',
             '2026-12-02T10:00:00+00:00');",
        ).unwrap();
    }

    let roles = "SELECT name,type,tbl_name FROM sqlite_schema WHERE name IN
        ('idx_prices_vhm_history_semantic_owner','vhm_hartmetall_snapshots') ORDER BY name";
    let legacy = |db: &PublicDb| {
        [
            "SELECT * FROM prices ORDER BY id",
            "SELECT * FROM current_prices ORDER BY variant",
            "SELECT * FROM trader_materials",
        ]
        .map(|sql| db.test_query(sql))
    };
    // Raw SQLite values with REAL bits: type tags distinguish 54 from 54.0,
    // and to_bits distinguishes values a JSON projection would collapse.
    let typed_prices = |db: &PublicDb, sql: &str| -> Vec<Vec<String>> {
        let conn = db.lock().unwrap();
        let mut stmt = conn.prepare(sql).unwrap();
        let cols = stmt.column_count();
        let mut rows = stmt.query([]).unwrap();
        let mut out = Vec::new();
        while let Some(row) = rows.next().unwrap() {
            out.push(
                (0..cols)
                    .map(|i| match row.get::<_, rusqlite::types::Value>(i).unwrap() {
                        rusqlite::types::Value::Null => "null".to_owned(),
                        rusqlite::types::Value::Integer(v) => format!("int:{v}"),
                        rusqlite::types::Value::Real(v) => {
                            format!("real:{}", v.to_bits())
                        }
                        rusqlite::types::Value::Text(v) => format!("text:{v}"),
                        rusqlite::types::Value::Blob(v) => format!("blob:{v:?}"),
                    })
                    .collect(),
            );
        }
        out
    };
    let original_ids = "SELECT * FROM prices WHERE id IN \
        (186368,186369,186370,186371,187744,187745,187746) ORDER BY id";

    let reader = PublicDb::open_read_only(dir.path()).unwrap();
    reader
        .lock()
        .unwrap()
        .execute_batch("PRAGMA query_only=ON; BEGIN")
        .unwrap();
    let before = legacy(&reader);
    assert_eq!(before.each_ref().map(Vec::len), [7, 5, 1]);
    let before_typed = typed_prices(&reader, original_ids);
    assert_eq!(before_typed.len(), 7);
    assert_eq!(
        json!(reader
            .test_query("SELECT count(*) FROM current_prices WHERE price_id IN (186368,186369)")),
        json!([[0]])
    );
    assert!(reader.test_query(roles).is_empty());

    let writer = PublicDb::open(dir.path()).unwrap();
    assert_eq!(legacy(&writer), before);
    assert_eq!(typed_prices(&writer, original_ids), before_typed);
    let initialized = writer.test_query(roles);
    assert_eq!(
        json!(initialized),
        json!([
            ["idx_prices_vhm_history_semantic_owner", "index", "prices"],
            [
                "vhm_hartmetall_snapshots",
                "table",
                "vhm_hartmetall_snapshots"
            ]
        ])
    );
    assert!(writer
        .test_query("SELECT * FROM vhm_hartmetall_snapshots")
        .is_empty());
    assert_eq!(
        writer
            .record_vhm_snapshot(&inquiry(&quotes(), FIRST))
            .unwrap(),
        1
    );
    let committed = state(&writer);
    drop(writer);

    // Even after the writer closes, this transaction still sees the five
    // legacy pointers and no ledger. It cannot serve as an AFTER observation.
    assert_eq!(legacy(&reader), before);
    assert!(reader.test_query(roles).is_empty());
    reader
        .lock()
        .unwrap()
        .execute_batch("ROLLBACK; BEGIN")
        .unwrap();
    assert_eq!(reader.test_query(roles), initialized);
    assert_eq!(state(&reader), committed);
    assert_eq!(
        reader.test_query("SELECT * FROM prices WHERE id<=187746 ORDER BY id"),
        before[0]
    );
    assert_eq!(typed_prices(&reader, original_ids), before_typed);
    assert_eq!(
        json!(reader
            .test_query("SELECT count(*) FROM current_prices WHERE price_id IN (186368,186369)")),
        json!([[0]])
    );
    assert_eq!(reader.test_query("SELECT * FROM prices").len(), 11);
    assert_eq!(reader.test_query("SELECT * FROM current_prices").len(), 4);
    assert!(reader
        .current_price_for(TRADER_ID, MATERIAL_ID, "Schlamm")
        .unwrap()
        .is_none());
    assert_eq!(
        json!(reader.test_query(
            "SELECT variant,price_min,price_max FROM v_current_prices ORDER BY variant"
        )),
        json!([
            ["VHM-Fräser & Bohrer", 54.0, 62.0],
            ["Wendeschneidplatten", 54.0, 62.0],
            ["Widia", 54.0, 62.0],
            ["gemischt", 52.5, 60.5]
        ])
    );
    assert_eq!(
        json!(reader.test_query(
            "SELECT s.published_at,s.sludge_request,t.accepts,t.conditions
            FROM vhm_hartmetall_snapshots s JOIN trader_materials t USING(trader_id,material_id)"
        )),
        json!([["2026-12-16", 1, 1, "Hartmetallschlamm: Preis nach Analyse"]])
    );
}

#[test]
fn vhm_legacy_five_to_four_repeat_and_numeric_return_preserve_history() {
    let (dir, db) = setup("vhm-legacy-transition", true);
    let quotes = quotes();
    let legacy_prices = db.test_query("SELECT * FROM prices ORDER BY id");
    assert_eq!(db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap(), 1);
    let current = db.test_query("SELECT variant,price FROM v_current_prices ORDER BY variant");
    assert_eq!(current.len(), 4);
    for p in &quotes[..4] {
        assert!(current.contains(&vec![json!(p.variant), json!(p.price)]));
    }
    assert_eq!(
        db.test_query("SELECT accepts,conditions FROM trader_materials"),
        vec![vec![
            json!(1),
            json!("Hartmetallschlamm: Preis nach Analyse")
        ]]
    );
    assert_eq!(
        db.test_query("SELECT * FROM prices WHERE id <= 187746 ORDER BY id"),
        legacy_prices
    );
    assert_eq!(
        db.test_query("SELECT street,city,website_status,website_checked_at FROM traders"),
        vec![vec![
            json!(CONTACT.street),
            json!("Remscheid-Lüttringhausen"),
            json!("aktiv"),
            json!(FIRST)
        ]]
    );

    let first = state(&db);
    assert_eq!(
        db.record_vhm_snapshot(&VhmSnapshot {
            contact: VhmContact {
                street: "Nicht übernehmen 1",
                ..CONTACT
            },
            ..inquiry(&quotes, "2026-12-18T02:25:00.01Z")
        })
        .unwrap(),
        0
    );
    assert_eq!(state(&db), first);
    let ids = db.test_query("SELECT price_id FROM current_prices ORDER BY variant");
    drop(db);
    let db = PublicDb::open(dir.path()).unwrap();
    assert_eq!(
        db.test_query("SELECT variant,price FROM v_current_prices ORDER BY variant"),
        current
    );
    assert_eq!(db.record_vhm_snapshot(&inquiry(&quotes, LATER)).unwrap(), 0);
    assert_eq!(db.counts().unwrap().prices, 9);
    assert_eq!(
        db.test_query("SELECT price_id FROM current_prices ORDER BY variant"),
        ids
    );
    assert_eq!(
        db.test_query("SELECT DISTINCT observed_at FROM v_current_prices"),
        vec![vec![json!(LATER)]]
    );
    let inquiry_history = db.test_query("SELECT * FROM prices ORDER BY id");

    assert_eq!(
        db.record_vhm_snapshot(&VhmSnapshot {
            quotes: &quotes,
            sludge: VhmSludge::Numeric,
            published_at: "2026-12-19",
            ..inquiry(&quotes, RETURN)
        })
        .unwrap(),
        0
    );
    let sludge = db
        .current_price_for(TRADER_ID, MATERIAL_ID, "Schlamm")
        .unwrap()
        .unwrap();
    assert_eq!((sludge.price, sludge.price_min), (40.0, Some(32.0)));
    assert!(
        sludge.id > 187750,
        "returning numeric quote is a new observation"
    );
    assert_eq!(db.counts().unwrap().prices, 14);
    assert_eq!(
        db.test_query("SELECT * FROM prices WHERE id <= 187750 ORDER BY id"),
        inquiry_history
    );
    assert_eq!(
        db.test_query("SELECT accepts,conditions FROM trader_materials"),
        vec![vec![json!(1), json!("")]]
    );
}

#[test]
fn vhm_only_captured_legacy_prices_require_the_captured_catalog_ids() {
    for (trader, material) in [(8, MATERIAL_ID), (TRADER_ID, 20)] {
        let (_dir, db) = setup_pair("vhm-wrong-catalog", true, trader, material);
        let before = state(&db);
        assert!(db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).is_err());
        assert_eq!(state(&db), before);

        let (_fresh_dir, fresh) = setup_pair("vhm-fresh-catalog", false, trader, material);
        assert_eq!(
            fresh
                .record_vhm_snapshot(&numeric(&quotes(), FIRST))
                .unwrap(),
            0
        );
        assert_eq!(
            fresh
                .record_vhm_snapshot(&inquiry(&quotes(), LATER))
                .unwrap(),
            1
        );
    }
}

#[test]
fn vhm_rejects_outside_currents_into_the_owned_pair_but_allows_detached_foreign_history() {
    for legacy in [false, true] {
        for controlled in [false, true] {
            let (_dir, db) = setup("vhm-reverse-link", legacy);
            add_other_pair(&db);
            if controlled {
                db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).unwrap();
            }
            let id = {
                let conn = db.lock().unwrap();
                conn.execute(
                    "INSERT INTO prices(trader_id,material_id,variant,price,source_url,observed_at,ingested_at)
                     VALUES(10408,1376,'Schlamm',40,'https://other.invalid/',?1,?1)",
                    [LEGACY_OBSERVED],
                ).unwrap();
                conn.last_insert_rowid()
            };
            for (trader, material) in [(8, MATERIAL_ID), (TRADER_ID, 20), (8, 20)] {
                db.lock()
                    .unwrap()
                    .execute(
                        "INSERT INTO current_prices VALUES(?1,?2,'Schlamm',?3,?4)",
                        params![trader, material, id, LEGACY_OBSERVED],
                    )
                    .unwrap();
                let before = state(&db);
                assert!(matches!(
                    db.record_vhm_snapshot(&inquiry(&quotes(), LATER)),
                    Err(StoreError::Rejected(
                        "unexpected VHM Current outside canonical keys"
                    ))
                ));
                let outside = NewPrice {
                    trader_id: trader,
                    material_id: material,
                    ..independent_price(40.0)
                };
                assert!(db.record_price(&outside).is_err());
                assert!(db
                    .record_price_snapshot(&[outside], &[], "independent")
                    .is_err());
                assert_eq!(
                    state(&db),
                    before,
                    "legacy={legacy} controlled={controlled} {trader}/{material}"
                );
                db.lock()
                    .unwrap()
                    .execute("DELETE FROM current_prices WHERE price_id=?1", [id])
                    .unwrap();
            }
            let history =
                || db.test_query("SELECT * FROM prices WHERE source_url='https://other.invalid/'");
            let before = history();
            assert_eq!(before.len(), 1);
            db.record_vhm_snapshot(&inquiry(&quotes(), LATER)).unwrap();
            assert_eq!(history(), before);
        }
    }
}

#[test]
fn vhm_unreviewed_current_or_acceptance_collisions_leave_every_table_unchanged() {
    for (controlled, mutation) in [
        (
            false,
            "UPDATE prices SET source_url='https://other.invalid/' WHERE variant='Schlamm'",
        ),
        (
            false,
            "UPDATE prices SET source_type='telefonisch' WHERE variant='Widia'",
        ),
        (
            false,
            "UPDATE prices SET published=2 WHERE variant='gemischt'",
        ),
        (
            false,
            "UPDATE prices SET price_min=53.99 WHERE variant='Wendeschneidplatten'",
        ),
        (
            false,
            "UPDATE prices SET extra_json='{\"map_v\":2,\"published_at_basis\":\"page_stated\",\"snapshot_owner\":\"other\"}' WHERE variant='VHM-Fräser & Bohrer'",
        ),
        (
            false,
            "UPDATE prices SET observed_at='2026-12-08T11:53:27.393086205+00:00' WHERE variant='Schlamm'",
        ),
        (
            false,
            "UPDATE current_prices SET price_id=186370 WHERE variant='Schlamm'",
        ),
        (
            false,
            "PRAGMA foreign_keys=OFF; UPDATE prices SET id=888888 WHERE id=186371;
             UPDATE current_prices SET price_id=888888 WHERE price_id=186371; PRAGMA foreign_keys=ON",
        ),
        (
            false,
            "INSERT INTO current_prices VALUES(10408,1376,'Hartmetallschlamm',186371,'2026-12-04T23:04:55.719816551+00:00')",
        ),
        (
            false,
            "INSERT INTO prices(trader_id,material_id,variant,price,source_url,observed_at,ingested_at) VALUES(10408,1376,'Unbekannt',12,'https://foreign.invalid/','2026-12-08T11:53:27.393086204+00:00','2026-12-08T11:53:27.393086204+00:00'); INSERT INTO current_prices VALUES(10408,1376,'Unbekannt',last_insert_rowid(),'2026-12-08T11:53:27.393086204+00:00')",
        ),
        (
            false,
            "PRAGMA foreign_keys=OFF; INSERT INTO current_prices VALUES(10408,1376,'Verwaist',999999,'2026-12-08T11:53:27.393086204+00:00'); PRAGMA foreign_keys=ON",
        ),
        (false, "DELETE FROM current_prices WHERE variant='gemischt'"),
        (false, "DELETE FROM trader_materials"),
        (false, "UPDATE trader_materials SET accepts=0"),
        (
            false,
            "UPDATE trader_materials SET conditions='Hartmetallschlamm: Preis nach Analyse'",
        ),
        (false, "UPDATE trader_materials SET valid_from='2026-12-07'"),
        (
            false,
            "UPDATE trader_materials SET observed_at='2026-12-07T01:00:00+00:00'",
        ),
        (
            false,
            "INSERT INTO article_acceptance_owners VALUES(10408,1376,'https://other.invalid/','other','','2026-12-08T11:53:27.393086204+00:00')",
        ),
        (
            true,
            "UPDATE prices SET price_min=51.0 WHERE id=(SELECT price_id FROM current_prices WHERE variant='Widia')",
        ),
        (
            true,
            "UPDATE trader_materials SET observed_at='2026-12-19T02:25:00.000000000+00:00'",
        ),
        (
            true,
            "INSERT INTO current_prices VALUES(10408,1376,'Schlamm',186371,'2026-12-18T02:25:00.010000000+00:00')",
        ),
        (
            true,
            "PRAGMA foreign_keys=OFF; INSERT INTO current_prices VALUES(10408,1376,'Schlamm',999999,'2026-12-18T02:25:00.010000000+00:00'); PRAGMA foreign_keys=ON",
        ),
        (
            true,
            "INSERT INTO current_prices VALUES(10408,1376,'Hartmetallschlamm',186371,'2026-12-18T02:25:00.010000000+00:00')",
        ),
        (
            true,
            "INSERT INTO prices(trader_id,material_id,variant,price,source_url,observed_at,ingested_at) VALUES(10408,1376,'Unbekannt',12,'https://foreign.invalid/','2026-12-18T02:25:00.010000000+00:00','2026-12-18T02:25:00.010000000+00:00'); INSERT INTO current_prices VALUES(10408,1376,'Unbekannt',last_insert_rowid(),'2026-12-18T02:25:00.010000000+00:00')",
        ),
        (
            true,
            "INSERT INTO traders(id,slug,name,first_seen_at,updated_at) VALUES(8,'other','Other','',''); INSERT INTO current_prices VALUES(8,1376,'Schlamm',186371,'2026-12-18T02:25:00.010000000+00:00')",
        ),
    ] {
        let (_dir, db) = setup("vhm-collision", true);
        let quotes = quotes();
        if controlled {
            db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
        }
        db.lock().unwrap().execute_batch(mutation).unwrap();
        let before = state(&db);
        assert!(
            db.record_vhm_snapshot(&inquiry(&quotes, LATER)).is_err(),
            "{mutation}"
        );
        assert_eq!(state(&db), before, "{mutation}");
    }
}

#[test]
fn vhm_malformed_or_out_of_order_snapshots_do_not_write() {
    let (_dir, db) = setup("vhm-chronology", true);
    let quotes = quotes();
    let before = state(&db);
    assert!(db
        .record_vhm_snapshot(&VhmSnapshot {
            published_at: LEGACY_PUBLISHED,
            ..inquiry(&quotes, LEGACY_OBSERVED)
        })
        .is_err());
    assert_eq!(state(&db), before);
    db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
    let before = state(&db);
    let duplicate = [quotes[0], quotes[0], quotes[2], quotes[3]];
    let mut wrong_label = quotes;
    wrong_label[0].label = "Widia";
    let mut wrong_range = quotes;
    wrong_range[1].minimum = Some(wrong_range[1].price);
    let mut different = quotes;
    different[3].price = 65.0;
    for bad in [
        inquiry(&quotes, "2026-12-18T02:25:00.009999999+00:00"),
        inquiry(&quotes, "2026-12-18T02:25:00.0100000001+00:00"),
        VhmSnapshot {
            published_at: "2026-12-15",
            ..inquiry(&quotes, LATER)
        },
        VhmSnapshot {
            published_at: "2026-02-30",
            ..inquiry(&quotes, LATER)
        },
        VhmSnapshot {
            published_at: "2026-12-19",
            ..inquiry(&quotes, LATER)
        },
        VhmSnapshot {
            quotes: &quotes[..3],
            ..inquiry(&quotes, LATER)
        },
        inquiry(&duplicate, LATER),
        inquiry(&wrong_label, LATER),
        inquiry(&wrong_range, LATER),
        inquiry(&different, FIRST),
        VhmSnapshot {
            contact: VhmContact {
                email: "",
                ..CONTACT
            },
            ..inquiry(&quotes, LATER)
        },
    ] {
        assert!(db.record_vhm_snapshot(&bad).is_err());
        assert_eq!(state(&db), before);
    }
}

#[test]
fn vhm_db_trigger_failure_rolls_back_prices_pointer_acceptance_and_contact() {
    for trigger in [
        "CREATE TRIGGER blocked BEFORE INSERT ON prices WHEN NEW.variant='Widia' BEGIN SELECT RAISE(ABORT,'price'); END",
        "CREATE TRIGGER blocked BEFORE DELETE ON current_prices BEGIN SELECT RAISE(ABORT,'retirement'); END",
        "CREATE TRIGGER blocked BEFORE UPDATE ON trader_materials BEGIN SELECT RAISE(ABORT,'acceptance'); END",
        "CREATE TRIGGER blocked BEFORE UPDATE ON traders BEGIN SELECT RAISE(ABORT,'contact'); END",
        "CREATE TRIGGER blocked AFTER UPDATE ON traders BEGIN UPDATE trader_materials SET conditions='unexpected'; END",
        "CREATE TRIGGER blocked AFTER UPDATE ON traders BEGIN UPDATE traders SET street='unexpected' WHERE id=NEW.id; END",
        "CREATE TRIGGER blocked AFTER UPDATE ON traders BEGIN UPDATE traders SET email='changed@example.invalid' WHERE id=NEW.id; END",
        "CREATE TRIGGER blocked AFTER INSERT ON vhm_hartmetall_snapshots BEGIN UPDATE vhm_hartmetall_snapshots SET current_json='[]'; END",
        "UPDATE traders SET updated_at='2026-12-19T00:00:00Z';
         CREATE TRIGGER blocked AFTER UPDATE ON trader_materials BEGIN UPDATE traders SET email='mutated@example.invalid'; END",
        "CREATE TRIGGER blocked AFTER INSERT ON vhm_hartmetall_snapshots BEGIN INSERT INTO article_acceptance_owners VALUES(NEW.trader_id,NEW.material_id,'different','other','',''); END",
    ] {
        let (_dir, db) = setup("vhm-atomic-trigger", true);
        db.lock().unwrap().execute_batch(trigger).unwrap();
        let before = state(&db);
        assert!(
            db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).is_err(),
            "{trigger}"
        );
        assert_eq!(state(&db), before, "{trigger}");
    }
}

#[test]
fn vhm_owned_schlamm_and_acceptance_require_the_snapshot_writer() {
    let (_dir, db) = setup("vhm-generic-guard", false);
    let quote = |source_url| NewPrice {
        trader_id: TRADER_ID,
        material_id: MATERIAL_ID,
        variant: "Schlamm",
        price: 40.0,
        currency: "EUR",
        unit: "EUR/kg",
        price_kind: "range",
        price_min: Some(32.0),
        price_max: Some(40.0),
        confidence: Some(0.5),
        source_type: "haendler_angabe",
        published: true,
        source_url,
        observed_at: RETURN,
        published_at: Some("2026-12-16"),
        valid_from: None,
        valid_to: None,
        notes: "Hartmetallschlamm",
        extra_json: "{}",
        ingested_at: RETURN,
    };
    let before = state(&db);
    assert!(db.record_price(&quote(API_URL)).is_err());
    assert!(db.record_price(&quote("https://other.invalid/")).is_err());
    assert!(db
        .set_acceptance(TRADER_ID, MATERIAL_ID, true, "", None, None, RETURN, RETURN)
        .is_err());
    assert_eq!(
        state(&db),
        before,
        "fresh DB still requires a complete snapshot"
    );
    let quotes = quotes();
    assert_eq!(
        db.record_vhm_snapshot(&VhmSnapshot {
            quotes: &quotes,
            sludge: VhmSludge::Numeric,
            ..inquiry(&quotes, FIRST)
        })
        .unwrap(),
        0
    );
    let historical = db
        .price_history(TRADER_ID, MATERIAL_ID, "Schlamm", 10)
        .unwrap();
    assert_eq!(db.record_vhm_snapshot(&inquiry(&quotes, LATER)).unwrap(), 1);
    assert_eq!(
        db.price_history(TRADER_ID, MATERIAL_ID, "Schlamm", 10)
            .unwrap(),
        historical
    );
    let before = state(&db);
    assert!(db.record_price(&quote("https://other.invalid/")).is_err());
    assert!(db
        .set_acceptance(TRADER_ID, MATERIAL_ID, true, "", None, None, RETURN, RETURN)
        .is_err());
    assert_eq!(state(&db), before);
}

#[test]
fn vhm_ignored_generic_insert_never_reuses_a_retired_price_id() {
    for controlled in [false, true] {
        let (_dir, db) = setup("vhm-ignored-insert", true);
        add_other_pair(&db);
        let quotes = quotes();
        if controlled {
            db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
        }
        let retired = db
            .current_price_for(TRADER_ID, MATERIAL_ID, "Schlamm")
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(db.record_vhm_snapshot(&inquiry(&quotes, LATER)).unwrap(), 1);
        // Prime this connection's last_insert_rowid with the ID of real,
        // detached VHM history. No reverse Current exists to catch its reuse.
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "INSERT INTO materials(id,slug,name_de,updated_at) VALUES(?1,'primer','Primer','')",
                [retired],
            )
            .unwrap();
            conn.execute_batch(
                "CREATE TRIGGER ignored BEFORE INSERT ON prices BEGIN SELECT RAISE(IGNORE); END",
            )
            .unwrap();
            assert_eq!(conn.last_insert_rowid(), retired);
        }
        let before = state(&db);
        let p = independent_price(40.0);
        assert!(matches!(
            db.record_price(&p),
            Err(StoreError::Rejected(
                "price insert did not affect exactly one row"
            ))
        ));
        assert_eq!(state(&db), before);
        assert!(matches!(
            db.record_price_snapshot(&[p], &[], "independent"),
            Err(StoreError::Rejected(
                "price insert did not affect exactly one row"
            ))
        ));
        assert_eq!(state(&db), before);
    }
}

#[test]
fn vhm_and_generic_inserts_reject_another_keys_orphan_at_the_actual_next_id() {
    for controlled in [false, true] {
        let (_dir, db) = setup("vhm-next-id", true);
        add_other_pair(&db);
        let quotes = quotes();
        if controlled {
            db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
        }
        db.lock().unwrap().execute_batch(
            "PRAGMA foreign_keys=OFF;
             INSERT INTO current_prices SELECT 8,20,'other',seq+1,'' FROM sqlite_sequence WHERE name='prices';
             PRAGMA foreign_keys=ON;",
        ).unwrap();
        let before = state(&db);
        let p = independent_price(40.0);
        for error in [
            db.record_price(&p).unwrap_err(),
            db.record_price_snapshot(&[p], &[], "independent")
                .unwrap_err(),
            db.record_vhm_snapshot(&numeric(&quotes, LATER))
                .unwrap_err(),
        ] {
            assert!(
                matches!(
                    error,
                    StoreError::Rejected("new price ID already referenced by Current")
                ),
                "{error}"
            );
        }
        assert_eq!(state(&db), before);
    }
}

#[test]
fn vhm_first_adoption_preserves_every_captured_legacy_price_against_late_dml() {
    for id in [187744, 187745, 187746, 186370, 186371] {
        for action in [
            format!("UPDATE prices SET valid_to='changed' WHERE id={id}"),
            format!("DELETE FROM prices WHERE id={id}"),
        ] {
            for use_numeric in [false, true] {
                let (_dir, db) = setup("vhm-adoption-history", true);
                // Fires on the acceptance upsert, after every quote pointer
                // has been replaced (or the sludge pointer retired).
                db.lock()
                    .unwrap()
                    .execute_batch(&format!(
                        "CREATE TRIGGER tamper AFTER UPDATE ON trader_materials BEGIN {action}; END"
                    ))
                    .unwrap();
                let before = state(&db);
                let quotes = quotes();
                let result = if use_numeric {
                    db.record_vhm_snapshot(&numeric(&quotes, FIRST))
                } else {
                    db.record_vhm_snapshot(&inquiry(&quotes, FIRST))
                };
                assert!(
                    matches!(result, Err(StoreError::Rejected(_))),
                    "id={id} action={action} numeric={use_numeric}: {result:?}"
                );
                assert_eq!(
                    state(&db),
                    before,
                    "id={id} action={action} numeric={use_numeric}"
                );
            }
        }
    }
}

#[test]
fn vhm_retirement_revalidates_price_before_and_after_delete_despite_triggers() {
    let sludge = "(SELECT price_id FROM current_prices WHERE variant='Schlamm')";
    let triggers = [
        // Mutate the still-current sludge during the first quote write, then
        // try to hide it by restoring published in the DELETE trigger. The
        // pre-delete revalidation must fire before any DELETE runs.
        format!(
            "CREATE TRIGGER mutate_i AFTER INSERT ON prices WHEN NEW.variant='Wendeschneidplatten' BEGIN UPDATE prices SET published=2 WHERE id={sludge}; END;
             CREATE TRIGGER mutate_u AFTER UPDATE ON prices WHEN NEW.variant='Wendeschneidplatten' BEGIN UPDATE prices SET published=2 WHERE id={sludge}; END;
             CREATE TRIGGER restore AFTER DELETE ON current_prices WHEN OLD.variant='Schlamm' BEGIN UPDATE prices SET published=1 WHERE id=OLD.price_id; END"
        ),
        // Zero affected rows.
        "CREATE TRIGGER ignored BEFORE DELETE ON current_prices WHEN OLD.variant='Schlamm' BEGIN SELECT RAISE(IGNORE); END".to_owned(),
        // Post-delete history rewrite / removal / reattachment.
        "CREATE TRIGGER rewrite AFTER DELETE ON current_prices WHEN OLD.variant='Schlamm' BEGIN UPDATE prices SET valid_to='changed' WHERE id=OLD.price_id; END".to_owned(),
        "CREATE TRIGGER gone AFTER DELETE ON current_prices WHEN OLD.variant='Schlamm' BEGIN DELETE FROM prices WHERE id=OLD.price_id; END".to_owned(),
        "CREATE TRIGGER alias AFTER DELETE ON current_prices WHEN OLD.variant='Schlamm' BEGIN INSERT INTO current_prices VALUES(OLD.trader_id,OLD.material_id,'Hartmetallschlamm',OLD.price_id,''); END".to_owned(),
        // Late mutations during the acceptance / ledger / contact writes,
        // after a successful pointer DELETE.
        "CREATE TRIGGER late_acceptance AFTER UPDATE ON trader_materials BEGIN UPDATE prices SET valid_to='changed' WHERE id=(SELECT id FROM prices WHERE variant='Schlamm' ORDER BY id DESC LIMIT 1); END".to_owned(),
        "CREATE TRIGGER late_ledger AFTER INSERT ON vhm_hartmetall_snapshots BEGIN DELETE FROM prices WHERE id=(SELECT id FROM prices WHERE variant='Schlamm' ORDER BY id DESC LIMIT 1); END; CREATE TRIGGER late_ledger_u AFTER UPDATE ON vhm_hartmetall_snapshots BEGIN DELETE FROM prices WHERE id=(SELECT id FROM prices WHERE variant='Schlamm' ORDER BY id DESC LIMIT 1); END".to_owned(),
        "CREATE TRIGGER late_contact AFTER UPDATE ON traders BEGIN UPDATE prices SET valid_to='changed' WHERE id=(SELECT id FROM prices WHERE variant='Schlamm' ORDER BY id DESC LIMIT 1); END".to_owned(),
    ];
    for trigger in &triggers {
        // Legacy first adoption retires the captured sludge price.
        {
            let (_dir, db) = setup("vhm-retirement-trigger", true);
            db.lock().unwrap().execute_batch(trigger).unwrap();
            let before = state(&db);
            let result = db.record_vhm_snapshot(&inquiry(&quotes(), FIRST));
            assert!(
                matches!(result, Err(StoreError::Rejected(_))),
                "legacy {trigger}: {result:?}"
            );
            assert_eq!(state(&db), before, "legacy {trigger}");
        }
        // Controlled numeric price retired by the next inquiry snapshot.
        {
            let (_dir, db) = setup("vhm-retirement-trigger", true);
            let quotes = quotes();
            db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
            db.lock().unwrap().execute_batch(trigger).unwrap();
            let before = state(&db);
            let result = db.record_vhm_snapshot(&inquiry(&quotes, LATER));
            assert!(
                matches!(result, Err(StoreError::Rejected(_))),
                "controlled {trigger}: {result:?}"
            );
            assert_eq!(state(&db), before, "controlled {trigger}");
        }
    }
}

#[test]
fn vhm_postadoption_replaced_grade_history_survives_late_dml() {
    for second_numeric in [false, true] {
        for publication_day_only in [false, true] {
            for mutation in [
                "UPDATE prices SET valid_to='changed' WHERE id={id}",
                "DELETE FROM prices WHERE id={id}",
            ] {
                let (_dir, db) = setup("vhm-replaced-grade", true);
                let first = quotes();
                // Adopt first, so the Widia below is an owned Current row
                // that the next snapshot will displace (not legacy).
                db.record_vhm_snapshot(&numeric(&first, FIRST)).unwrap();
                let prior = db
                    .current_price_for(TRADER_ID, MATERIAL_ID, "Widia")
                    .unwrap()
                    .unwrap();
                // Fire on the acceptance write: by then the new Widia price
                // owns Current, so the prior row is detached history that a
                // trigger can still rewrite or delete without disturbing the
                // new Current/control/contact postimage.
                let tamper = mutation.replace("{id}", &prior.id.to_string());
                db.lock()
                    .unwrap()
                    .execute_batch(&format!(
                        "CREATE TRIGGER tamper AFTER UPDATE ON trader_materials BEGIN {tamper}; END"
                    ))
                    .unwrap();
                let before = state(&db);
                let mut next_quotes = quotes();
                if !publication_day_only {
                    next_quotes[3].price = 63.0; // Widia value change
                }
                let mut snap = if second_numeric {
                    numeric(&next_quotes, LATER)
                } else {
                    inquiry(&next_quotes, LATER)
                };
                if publication_day_only {
                    // Same values, new publication day: record_quote cannot
                    // dedupe-refresh, so it appends and displaces Widia too.
                    snap.published_at = "2026-12-17";
                }
                let result = db.record_vhm_snapshot(&snap);
                assert!(
                    matches!(result, Err(StoreError::Rejected(_))),
                    "numeric={second_numeric} pubday={publication_day_only} {tamper}: {result:?}"
                );
                assert_eq!(
                    state(&db),
                    before,
                    "numeric={second_numeric} pubday={publication_day_only} {tamper}"
                );
            }
        }
    }
}

#[test]
fn vhm_older_detached_history_survives_later_snapshot_dml() {
    for second_numeric in [false, true] {
        for tamper in [
            "UPDATE prices SET valid_to='changed' WHERE id=186370",
            "UPDATE prices SET published=2 WHERE id=186370",
            "DELETE FROM prices WHERE id=186370",
        ] {
            let (_dir, db) = setup("vhm-old-history", true);
            let quotes = quotes();
            // Legacy adoption detaches the captured Widia row (186370); it
            // is no longer any snapshot's immediately-prior Current.
            db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
            assert_ne!(
                db.current_price_for(TRADER_ID, MATERIAL_ID, "Widia")
                    .unwrap()
                    .unwrap()
                    .id,
                186370
            );
            db.lock()
                .unwrap()
                .execute_batch(&format!(
                    "CREATE TRIGGER tamper AFTER UPDATE ON trader_materials BEGIN {tamper}; END"
                ))
                .unwrap();
            let before = state(&db);
            let result = if second_numeric {
                db.record_vhm_snapshot(&numeric(&quotes, LATER))
            } else {
                db.record_vhm_snapshot(&inquiry(&quotes, LATER))
            };
            assert!(
                matches!(result, Err(StoreError::Rejected(_))),
                "numeric={second_numeric} {tamper}: {result:?}"
            );
            assert_eq!(state(&db), before, "numeric={second_numeric} {tamper}");
        }
    }
    // Untampered later snapshots keep the entire detached row, not just its ID.
    let (_dir, db) = setup("vhm-old-history-ok", true);
    let quotes = quotes();
    let widia = || db.test_query("SELECT * FROM prices WHERE id=186370");
    let legacy = widia();
    assert_eq!(legacy.len(), 1);
    db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
    db.record_vhm_snapshot(&inquiry(&quotes, LATER)).unwrap();
    assert_eq!(widia(), legacy);
}

#[test]
fn vhm_detached_history_is_protected_by_pair_source_or_marker_independently() {
    for (trader, material, source, extra) in [
        (TRADER_ID, MATERIAL_ID, "other", "{}"),
        (8, 20, API_URL, "{}"),
        (
            8,
            20,
            "other",
            r#"{ "snapshot_owner": "vhm-hartmetall-v1" }"#,
        ),
        (
            8,
            20,
            "other",
            r#"{"snapshot_owner":"other","snapshot_owner":"vhm-hartmetall-v1"}"#,
        ),
    ] {
        let (_dir, db) = setup("vhm-history-scope", true);
        add_other_pair(&db);
        let quotes = quotes();
        db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
        // Only one piece of evidence remains on this already-detached row.
        // A 1 -> 2 change would be invisible in PriceRow's boolean projection.
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "UPDATE prices SET trader_id=?1,material_id=?2,source_url=?3,extra_json=?4 WHERE id=186370",
                params![trader, material, source, extra],
            ).unwrap();
            conn.execute_batch(
                "CREATE TRIGGER tamper AFTER UPDATE ON traders BEGIN
                   UPDATE prices SET published=2 WHERE id=186370; END",
            )
            .unwrap();
        }
        let before = state(&db);
        let result = db.record_vhm_snapshot(&inquiry(&quotes, LATER));
        assert!(
            matches!(result, Err(StoreError::Rejected(_))),
            "{source} {extra}: {result:?}"
        );
        assert_eq!(state(&db), before);
    }
}

#[test]
fn vhm_insert_rejects_trigger_deleting_outside_orphan_at_new_id() {
    let (_dir, db) = setup("vhm-orphan-trigger", true);
    add_other_pair(&db);
    let first_quotes = quotes();
    db.record_vhm_snapshot(&numeric(&first_quotes, FIRST))
        .unwrap();
    let next_id: i64 = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT seq+1 FROM sqlite_sequence WHERE name='prices'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.lock()
        .unwrap()
        .execute_batch(&format!(
            "PRAGMA foreign_keys=OFF;
             INSERT INTO current_prices VALUES(8,20,'other',{next_id},'');
             PRAGMA foreign_keys=ON;
             CREATE TRIGGER remove_orphan AFTER INSERT ON prices WHEN NEW.id={next_id} BEGIN
               DELETE FROM current_prices WHERE price_id=NEW.id; END"
        ))
        .unwrap();
    let before = state(&db);
    let mut next_quotes = quotes();
    next_quotes[3].price = 63.0; // Widia: first actual INSERT of this snapshot
    let result = db.record_vhm_snapshot(&numeric(&next_quotes, LATER));
    assert!(matches!(result, Err(StoreError::Rejected(_))), "{result:?}");
    assert_eq!(state(&db), before);

    // A refresh of an earlier grade must not redefine the allocator's
    // evidence before Widia is appended in the same transaction.
    db.lock()
        .unwrap()
        .execute_batch(
            "DROP TRIGGER remove_orphan;
         CREATE TRIGGER earlier AFTER UPDATE ON prices WHEN NEW.variant='gemischt' BEGIN
           DELETE FROM current_prices WHERE trader_id=8 AND material_id=20; END",
        )
        .unwrap();
    let result = db.record_vhm_snapshot(&numeric(&next_quotes, LATER));
    assert!(matches!(result, Err(StoreError::Rejected(_))), "{result:?}");
    assert_eq!(state(&db), before);
}

#[test]
fn vhm_snapshot_rejects_late_loss_of_unrelated_orphan() {
    let (_dir, db) = setup("vhm-late-orphan", true);
    add_other_pair(&db);
    let quotes = quotes();
    db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
    let orphan_id: i64 = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT seq+2 FROM sqlite_sequence WHERE name='prices'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.lock()
        .unwrap()
        .execute_batch(&format!(
            "PRAGMA foreign_keys=OFF;
         INSERT INTO current_prices VALUES(8,20,'other',{orphan_id},'');
         PRAGMA foreign_keys=ON;
         CREATE TRIGGER late AFTER UPDATE ON traders BEGIN
           DELETE FROM current_prices WHERE trader_id=8 AND material_id=20; END"
        ))
        .unwrap();
    let before = state(&db);
    let mut next_quotes = quotes;
    next_quotes[3].price = 63.0; // allocation precedes the contact update
    let result = db.record_vhm_snapshot(&numeric(&next_quotes, LATER));
    assert!(matches!(result, Err(StoreError::Rejected(_))), "{result:?}");
    assert_eq!(state(&db), before);
}

#[test]
fn unrelated_orphans_survive_untampered_vhm_and_generic_writes() {
    let (_dir, db) = setup("vhm-unrelated-orphans", true);
    add_other_pair(&db);
    let quotes = quotes();
    db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
    let future_id: i64 = db
        .lock()
        .unwrap()
        .query_row(
            "SELECT seq+100 FROM sqlite_sequence WHERE name='prices'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.lock()
        .unwrap()
        .execute_batch(&format!(
            "PRAGMA foreign_keys=OFF;
         INSERT INTO current_prices VALUES(8,20,'future',{future_id},'future');
         INSERT INTO current_prices VALUES(8,20,'negative',-7,'negative');
         PRAGMA foreign_keys=ON;"
        ))
        .unwrap();
    let foreign = || {
        db.test_query(
            "SELECT * FROM current_prices WHERE trader_id=8 AND material_id=20 ORDER BY variant",
        )
    };
    let before = foreign();
    assert_eq!(before.len(), 2);
    let mut next_quotes = quotes;
    next_quotes[3].price = 63.0;
    db.record_vhm_snapshot(&numeric(&next_quotes, LATER))
        .unwrap();
    assert_eq!(foreign(), before);
    let generic = independent_price(12.0);
    db.record_price(&generic).unwrap();
    assert_eq!(foreign(), before);
    let snapshot = NewPrice {
        variant: "new",
        ..generic
    };
    db.record_price_snapshot(&[snapshot], &[], "independent")
        .unwrap();
    assert_eq!(foreign(), before);
}

#[test]
fn incoming_vhm_marker_outside_serde_domain_is_not_generic() {
    let deep = format!(
        "{{\"snapshot_owner\":\"vhm-hartmetall-v1\",\"deep\":{}}}",
        "[".repeat(130) + &"]".repeat(130)
    );
    for extra in [
        deep.as_str(),
        r#"{"snapshot_owner":"vhm-hartmetall-v1","overflow":1e1000}"#,
        r#"{"snapshot_owner":"independent","snapshot_owner":"vhm-hartmetall-v1","overflow":1e1000}"#,
    ] {
        let (_dir, db) = setup("vhm-json-domain", false);
        add_other_pair(&db);
        let before = state(&db);
        let incoming = NewPrice {
            trader_id: 8,
            variant: "Other",
            extra_json: extra,
            ..independent_price(12.0)
        };
        let result = db.record_price(&incoming);
        assert!(
            matches!(
                result,
                Err(StoreError::Rejected(
                    "VHM price requires the atomic source snapshot contract"
                ))
            ),
            "expected VHM owner rejection: {result:?}; metadata={extra}"
        );
        assert_eq!(state(&db), before, "metadata={extra}");
    }
}

#[test]
fn unrelated_metadata_outside_serde_domain_does_not_block_writes() {
    for extra in [
        r#"{"overflow":1e1000}"#,
        r#"{"snapshot_owner":"vhm-hartmetall-v1","snapshot_owner":"independent","overflow":1e1000}"#,
        "not json",
    ] {
        let (_dir, db) = setup("vhm-unrelated-json-domain", false);
        add_other_pair(&db);
        let incoming = NewPrice {
            trader_id: 8,
            variant: "Other",
            extra_json: extra,
            ..independent_price(12.0)
        };
        db.record_price(&incoming)
            .unwrap_or_else(|error| panic!("metadata={extra}: {error:?}"));
        let unrelated = || db.current_price_for(8, 20, "Other").unwrap().unwrap();
        let before = unrelated();
        assert_eq!(before.extra_json, extra);
        db.record_vhm_snapshot(&numeric(&quotes(), FIRST)).unwrap();
        assert_eq!(unrelated(), before);
    }
}

#[test]
fn vhm_moved_price_with_duplicate_owner_key_is_not_generic() {
    let (_dir, db) = setup("vhm-duplicate-owner", true);
    add_other_pair(&db);
    let quotes = quotes();
    db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
    let id = db
        .current_price_for(TRADER_ID, MATERIAL_ID, "Widia")
        .unwrap()
        .unwrap()
        .id;
    // serde_json uses the final owner key; SQLite json_extract uses the first.
    let marker = r#"{"snapshot_owner":"independent","snapshot_owner":"vhm-hartmetall-v1"}"#;
    assert!(marked_owned_on(&db.lock().unwrap(), marker).unwrap());
    {
        let conn = db.lock().unwrap();
        conn.execute(
            "UPDATE prices SET material_id=20,source_url='https://other.invalid/',extra_json=?1 WHERE id=?2",
            params![marker, id],
        ).unwrap();
        conn.execute(
            "UPDATE current_prices SET material_id=20 WHERE price_id=?1",
            [id],
        )
        .unwrap();
    }
    let before = state(&db);
    let incoming = NewPrice {
        variant: "Widia",
        price_min: Some(54.0),
        published_at: Some("2026-12-16"),
        ..independent_price(62.0)
    };
    assert!(matches!(
        db.record_price(&incoming),
        Err(StoreError::Rejected(_))
    ));
    assert_eq!(state(&db), before);
    assert!(matches!(
        db.record_price_snapshot(&[incoming], &[], "independent"),
        Err(StoreError::Rejected(_))
    ));
    assert_eq!(state(&db), before);
}

#[test]
fn vhm_moved_owned_price_cannot_be_rewritten_by_generic_dedupe() {
    let (_dir, db) = setup("vhm-moved-owned", true);
    add_other_pair(&db);
    let quotes = quotes();
    db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
    let prior = db
        .current_price_for(TRADER_ID, MATERIAL_ID, "Widia")
        .unwrap()
        .unwrap();
    assert_eq!(prior.extra_json, OWNED_EXTRA);
    // Move price + pointer consistently to another material and change the
    // source URL, leaving only the VHM owner marker as ownership evidence.
    db.lock()
        .unwrap()
        .execute_batch(&format!(
            "UPDATE prices SET material_id=20,source_url='https://other.invalid/' WHERE id={};
             UPDATE current_prices SET material_id=20 WHERE price_id={}",
            prior.id, prior.id
        ))
        .unwrap();
    let before = state(&db);
    // At 62 the non-null publication date would make dedupe overwrite the
    // marker. At 63 the generic writer would displace the owned Current.
    for price in [62.0, 63.0] {
        let incoming = NewPrice {
            variant: "Widia",
            price_min: Some(54.0),
            published_at: Some("2026-12-16"),
            ..independent_price(price)
        };
        assert!(matches!(
            db.record_price(&incoming),
            Err(StoreError::Rejected(_))
        ));
        assert_eq!(state(&db), before);
        assert!(matches!(
            db.record_price_snapshot(&[incoming], &[], "independent"),
            Err(StoreError::Rejected(_))
        ));
        assert_eq!(state(&db), before);
    }
    // A different trader has no retirement candidates. The inbound marker
    // alone must be reserved, even when its JSON is not the canonical string.
    let marked = NewPrice {
        trader_id: 8,
        variant: "Other",
        extra_json: r#"{ "snapshot_owner": "vhm-hartmetall-v1" }"#,
        ..independent_price(12.0)
    };
    assert!(matches!(
        db.record_price(&marked),
        Err(StoreError::Rejected(_))
    ));
    assert!(matches!(
        db.record_price_snapshot(&[marked], &[], "vhm-hartmetall-v1"),
        Err(StoreError::Rejected(_))
    ));
    assert_eq!(state(&db), before);
}

#[test]
fn vhm_generic_dedupe_and_replacement_validate_the_actual_current_target() {
    for controlled in [false, true] {
        for template in [
            // Both directions of a cross-key pointer, plus a misplaced API
            // observation whose own key agrees with the wrong Current.
            "INSERT INTO current_prices VALUES(10408,20,'Schlamm',{id},'')",
            "UPDATE prices SET material_id=20 WHERE id={id};
             UPDATE current_prices SET material_id=20 WHERE price_id={id}",
            "UPDATE prices SET material_id=20,source_url='https://other.invalid/' WHERE id={id};
             INSERT INTO current_prices VALUES(10408,20,'Schlamm',{id},'')",
            "PRAGMA foreign_keys=OFF; INSERT INTO current_prices VALUES(10408,20,'Schlamm',999999,''); PRAGMA foreign_keys=ON",
        ] {
            let (_dir, db) = setup("vhm-actual-target", true);
            add_other_pair(&db);
            let quotes = quotes();
            if controlled {
                db.record_vhm_snapshot(&numeric(&quotes, FIRST)).unwrap();
            }
            let sludge_id = db
                .current_price_for(TRADER_ID, MATERIAL_ID, "Schlamm")
                .unwrap()
                .unwrap()
                .id;
            if !controlled {
                assert_eq!(sludge_id, 186371);
            }
            let mutation = template.replace("{id}", &sludge_id.to_string());
            db.lock().unwrap().execute_batch(&mutation).unwrap();
            let before = state(&db);
            for price in [40.0, 41.0] {
                let p = independent_price(price);
                assert!(db.record_price(&p).is_err(), "single {mutation} {price}");
                assert!(db.record_price_snapshot(&[p], &[], "independent").is_err(), "snapshot {mutation} {price}");
                assert_eq!(state(&db), before);
            }
        }
    }
}

#[test]
fn vhm_generic_snapshot_cannot_retire_a_reserved_grade() {
    let (_dir, db) = setup("vhm-generic-retirement", true);
    // The incoming row is outside the reserved material, so only the
    // retirement guard can reject this transaction. The candidate is an
    // extra alias on the VHM pair, not one of the five canonical variants.
    let source = "https://independent.invalid/";
    let conn = db.lock().unwrap();
    conn.execute(
        "INSERT INTO materials(id,slug,name_de,unit,updated_at) VALUES(20,'aluminium','Aluminium','EUR/kg','')",
        [],
    ).unwrap();
    conn.execute(
        "INSERT INTO prices(trader_id,material_id,variant,price,source_type,published,source_url,
          observed_at,extra_json,ingested_at)
         VALUES(10408,1376,'Widia ',44,'haendler_angabe',1,?1,?2,'{\"snapshot_owner\":\"independent\"}',?2)",
        params![source, LEGACY_OBSERVED],
    ).unwrap();
    conn.execute(
        "INSERT INTO current_prices VALUES(10408,1376,'Widia ',?1,?2)",
        params![conn.last_insert_rowid(), LEGACY_OBSERVED],
    )
    .unwrap();
    drop(conn);
    let legacy = db
        .current_price_for(TRADER_ID, MATERIAL_ID, "Widia ")
        .unwrap()
        .unwrap();
    let unrelated = NewPrice {
        trader_id: TRADER_ID,
        material_id: 20,
        variant: "Sonderteile",
        price: 44.0,
        currency: "EUR",
        unit: "EUR/kg",
        price_kind: "exact",
        price_min: None,
        price_max: None,
        confidence: Some(1.0),
        source_type: "haendler_angabe",
        published: true,
        source_url: source,
        observed_at: RETURN,
        published_at: None,
        valid_from: None,
        valid_to: None,
        notes: "Sonderteile",
        extra_json: r#"{"snapshot_owner":"independent"}"#,
        ingested_at: RETURN,
    };
    let before = state(&db);
    assert!(db
        .record_price_snapshot(std::slice::from_ref(&unrelated), &[legacy], "independent")
        .is_err());
    assert_eq!(state(&db), before);

    // The price now belongs to an unrestricted material but the pointer
    // is still on the reserved pair. A DELETE by trader and price_id alone
    // would remove that pointer (and any other alias of the same price).
    db.lock()
        .unwrap()
        .execute(
            "UPDATE prices SET material_id=20 WHERE variant='Widia '",
            [],
        )
        .unwrap();
    let before = state(&db);
    assert!(db
        .record_price_snapshot(std::slice::from_ref(&unrelated), &[], "independent")
        .is_err());
    assert_eq!(state(&db), before);

    // Even a valid pointer may no longer be the proven preimage by DELETE.
    db.lock()
        .unwrap()
        .execute_batch(
            "UPDATE current_prices SET material_id=20 WHERE variant='Widia ';
         CREATE TRIGGER change_pointer AFTER INSERT ON prices BEGIN
           UPDATE current_prices SET updated_at='changed' WHERE variant='Widia '; END",
        )
        .unwrap();
    let before = state(&db);
    assert!(db
        .record_price_snapshot(&[unrelated], &[], "independent")
        .is_err());
    assert_eq!(state(&db), before);
}

#[test]
fn vhm_retirement_leaves_unrelated_current_and_acceptances_untouched() {
    let (_dir, db) = setup("vhm-independent-rows", true);
    db.lock().unwrap().execute_batch(
        "INSERT INTO traders(id,slug,name,first_seen_at,updated_at) VALUES(8,'other','Other','','');
         INSERT INTO materials(id,slug,name_de,unit,updated_at) VALUES(20,'aluminium','Aluminium','EUR/kg','');",
    ).unwrap();
    for (trader_id, material_id, variant) in [
        (TRADER_ID, 20, "Schlamm"),
        (8, MATERIAL_ID, "Schlamm"),
        (8, 20, "Sonderteile"),
    ] {
        db.record_price(&NewPrice {
            trader_id,
            material_id,
            variant,
            price: 12.0,
            currency: "EUR",
            unit: "EUR/kg",
            price_kind: "exact",
            price_min: None,
            price_max: None,
            confidence: Some(1.0),
            source_type: "haendler_angabe",
            published: true,
            source_url: "https://independent.invalid/",
            observed_at: LATER,
            published_at: None,
            valid_from: None,
            valid_to: None,
            notes: "Independent",
            extra_json: "{}",
            ingested_at: LATER,
        })
        .unwrap();
        if (trader_id, material_id) != (TRADER_ID, MATERIAL_ID) {
            db.set_acceptance(
                trader_id,
                material_id,
                true,
                "Independent",
                None,
                None,
                LATER,
                LATER,
            )
            .unwrap();
        }
    }
    let unrelated = [
        "SELECT * FROM prices WHERE source_url='https://independent.invalid/' ORDER BY id",
        "SELECT c.* FROM current_prices c JOIN prices p ON p.id=c.price_id
         WHERE p.source_url='https://independent.invalid/' ORDER BY c.price_id",
        "SELECT * FROM trader_materials WHERE trader_id!=10408 OR material_id!=1376 ORDER BY trader_id,material_id",
    ];
    let before = unrelated.map(|sql| db.test_query(sql));
    assert_eq!(
        db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).unwrap(),
        1
    );
    assert_eq!(unrelated.map(|sql| db.test_query(sql)), before);
    assert!(db
        .current_price_for(TRADER_ID, MATERIAL_ID, "Schlamm")
        .unwrap()
        .is_none());
}

#[test]
fn vhm_all_generic_price_and_acceptance_writes_require_the_snapshot_writer() {
    for legacy in [false, true] {
        for controlled in [false, true] {
            let (_dir, db) = setup("vhm-all-generic-guards", legacy);
            let quotes = quotes();
            if controlled {
                db.record_vhm_snapshot(&inquiry(&quotes, FIRST)).unwrap();
            }
            let before = state(&db);
            for variant in ["Schlamm", "Widia ", "Unbekannt", "Sonderteile"] {
                for source_url in ["https://independent.invalid/", API_URL] {
                    let p = NewPrice {
                        trader_id: TRADER_ID,
                        material_id: MATERIAL_ID,
                        variant,
                        price: 40.0,
                        currency: "EUR",
                        unit: "EUR/kg",
                        price_kind: "range",
                        price_min: Some(32.0),
                        price_max: Some(40.0),
                        confidence: Some(0.5),
                        source_type: "haendler_angabe",
                        published: true,
                        source_url,
                        observed_at: RETURN,
                        published_at: Some("2026-12-16"),
                        valid_from: None,
                        valid_to: None,
                        notes: variant,
                        extra_json: r#"{"snapshot_owner":"independent"}"#,
                        ingested_at: RETURN,
                    };
                    assert!(
                        db.record_price(&p).is_err(),
                        "record_price {variant} {source_url}"
                    );
                    assert!(
                        db.record_price_snapshot(&[p], &[], "independent").is_err(),
                        "record_price_snapshot {variant} {source_url}"
                    );
                }
            }
            for accepts in [false, true] {
                assert!(db
                    .set_acceptance(
                        TRADER_ID,
                        MATERIAL_ID,
                        accepts,
                        "generic",
                        None,
                        None,
                        RETURN,
                        RETURN,
                    )
                    .is_err());
            }
            assert_eq!(
                state(&db),
                before,
                "legacy={legacy} controlled={controlled}"
            );
        }
    }
}

#[test]
fn vhm_newer_or_same_time_contact_is_preserved_without_blocking_prices() {
    for (checked, updated) in [
        (FIRST, FIRST),
        (LATER, LEGACY_OBSERVED),
        (LEGACY_OBSERVED, LATER),
        ("2026-12-18T02:25:00.01Z", LEGACY_OBSERVED),
        (FIRST, LEGACY_OBSERVED),
        (LEGACY_OBSERVED, FIRST),
        ("2026-12-18T04:25:00+01:00", LEGACY_OBSERVED),
        (LEGACY_OBSERVED, "2026-12-18T01:25:00.01-01:00"),
        ("unparseable", LEGACY_OBSERVED),
        (LEGACY_OBSERVED, "2026-02-30T00:00:00Z"),
    ] {
        let (_dir, db) = setup("vhm-contact-order", true);
        db.lock()
            .unwrap()
            .execute(
                "UPDATE traders SET street='Unabhängig 1',postcode='12345',city='Anderer Ort',
                 phone='+49 30 123456',email='other@example.invalid',website_status='pruefung',
                 website_checked_at=?1,updated_at=?2 WHERE id=?3",
                params![checked, updated, TRADER_ID],
            )
            .unwrap();
        let contact = db.test_query("SELECT * FROM traders");
        assert_eq!(
            db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).unwrap(),
            1
        );
        assert_eq!(db.test_query("SELECT * FROM traders"), contact);
        assert_eq!(
            db.test_query("SELECT COUNT(*) FROM current_prices"),
            vec![vec![json!(4)]]
        );
        assert_eq!(
            db.test_query("SELECT observed_at FROM trader_materials"),
            vec![vec![json!(FIRST)]]
        );
    }
}
