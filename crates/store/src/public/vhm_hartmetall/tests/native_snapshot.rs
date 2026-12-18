//! Bounded experiment, not a release reader: trusted in-memory fixtures only.
//! No file provenance, production-sized image, handler/Open bracket or approval.

use super::*;
use crate::public::{materials, traders};
use rusqlite::{
    serialize::{Data, OwnedData},
    DatabaseName, Error, ErrorCode, Row,
};
use std::{io::Read as _, sync::Mutex};

const UPDATE: &str = "UPDATE main.prices SET price=price+1 WHERE id=186370";
const DDL: &str = "CREATE TABLE main.native_probe_write(id INTEGER)";
const LEGACY_AT: &str = "2026-12-08T11:53:27.393086204+00:00";

#[derive(Clone, Copy, Debug)]
enum Phase {
    Before,
    After,
}

/// Selected typed history, independent of the recorder's private row mapper.
#[derive(Debug, PartialEq)]
struct QuoteRow {
    id: i64,
    variant: String,
    amount: f64,
    minimum: Option<f64>,
    maximum: Option<f64>,
    observed: String,
    published: Option<String>,
    extra: String,
}

#[derive(Debug, PartialEq)]
struct Projection {
    history: Vec<QuoteRow>,
    current: Vec<(String, i64, String)>,
    acceptance: (i64, String, Option<String>, Option<String>, String, String),
    ledger: Option<(String, String, i64, String)>,
    foreign_owners: i64,
    roles: Vec<(String, String, String)>,
    fts: Vec<(i64, String)>,
    payload: Vec<u8>,
}

fn rows<T>(
    conn: &Connection,
    sql: &str,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Vec<T> {
    conn.prepare(sql)
        .unwrap()
        .query_map([], map)
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn project(conn: &Connection) -> Projection {
    Projection {
        history: rows(
            conn,
            "SELECT id,variant,price,price_min,price_max,observed_at,published_at,extra_json
             FROM main.prices ORDER BY id",
            |r| {
                Ok(QuoteRow {
                    id: r.get(0)?,
                    variant: r.get(1)?,
                    amount: r.get(2)?,
                    minimum: r.get(3)?,
                    maximum: r.get(4)?,
                    observed: r.get(5)?,
                    published: r.get(6)?,
                    extra: r.get(7)?,
                })
            },
        ),
        current: rows(
            conn,
            "SELECT variant,price_id,updated_at FROM main.current_prices ORDER BY variant",
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ),
        acceptance: conn
            .query_row(
                "SELECT accepts,conditions,valid_from,valid_to,observed_at,updated_at
                 FROM main.trader_materials WHERE trader_id=10408 AND material_id=1376",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
            )
            .unwrap(),
        ledger: conn
            .query_row(
                "SELECT observed_at,published_at,sludge_request,current_json
                 FROM main.vhm_hartmetall_snapshots WHERE trader_id=10408 AND material_id=1376",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .unwrap(),
        foreign_owners: conn
            .query_row("SELECT count(*) FROM main.article_acceptance_owners", [], |r| r.get(0))
            .unwrap(),
        roles: rows(
            conn,
            "SELECT name,type,tbl_name FROM main.sqlite_schema WHERE name IN
             ('vhm_hartmetall_snapshots','article_acceptance_owners','idx_prices_vhm_history_semantic_owner')
             ORDER BY name",
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        ),
        fts: rows(
            conn,
            "SELECT rowid,name FROM main.traders_fts WHERE traders_fts MATCH 'VHM' ORDER BY rowid",
            |r| Ok((r.get(0)?, r.get(1)?)),
        ),
        payload: conn
            .query_row("SELECT payload FROM main.native_probe_payload WHERE id=1", [], |r| r.get(0))
            .unwrap(),
    }
}

fn assert_expected(projection: &Projection, phase: Phase) {
    let mut expected = Vec::new();
    for (id, variant, minimum, amount) in [
        (186370, "Widia", 50.0, 58.0),
        (186371, "Schlamm", 32.0, 40.0),
        (187744, "Wendeschneidplatten", 54.0, 62.0),
        (187745, "gemischt", 52.5, 60.5),
        (187746, "VHM-Fräser & Bohrer", 54.0, 62.0),
    ] {
        expected.push(QuoteRow {
            id,
            variant: variant.into(),
            amount,
            minimum: Some(minimum),
            maximum: Some(amount),
            observed: LEGACY_AT.into(),
            published: Some("2026-12-04".into()),
            extra: r#"{"map_v":2,"published_at_basis":"page_stated"}"#.into(),
        });
    }
    let first_pointer = "2026-12-04T23:04:55.719816551+00:00";
    let later_pointer = "2026-12-05T05:10:36.774278939+00:00";
    let (current, conditions, at) = match phase {
        Phase::Before => {
            assert_eq!(projection.ledger, None);
            (
                vec![
                    ("Schlamm", 186371, first_pointer),
                    ("VHM-Fräser & Bohrer", 187746, later_pointer),
                    ("Wendeschneidplatten", 187744, later_pointer),
                    ("Widia", 186370, first_pointer),
                    ("gemischt", 187745, later_pointer),
                ],
                "",
                LEGACY_AT,
            )
        }
        Phase::After => {
            for (id, variant, minimum, amount) in [
                (187747, "Wendeschneidplatten", 54.0, 62.0),
                (187748, "gemischt", 52.5, 60.5),
                (187749, "VHM-Fräser & Bohrer", 54.0, 62.0),
                (187750, "Widia", 54.0, 62.0),
            ] {
                expected.push(QuoteRow {
                    id,
                    variant: variant.into(),
                    amount,
                    minimum: Some(minimum),
                    maximum: Some(amount),
                    observed: FIRST.into(),
                    published: Some("2026-12-16".into()),
                    extra: r#"{"map_v":2,"published_at_basis":"page_stated","snapshot_owner":"vhm-hartmetall-v1"}"#.into(),
                });
            }
            let (observed, published, sludge, fingerprint) = projection.ledger.as_ref().unwrap();
            assert_eq!(
                (observed.as_str(), published.as_str(), *sludge),
                (FIRST, "2026-12-16", 1)
            );
            assert_eq!(
                serde_json::from_str::<Value>(fingerprint).unwrap(),
                json!([
                    [187747, 62.0, 54.0],
                    [187748, 60.5, 52.5],
                    [187749, 62.0, 54.0],
                    [187750, 62.0, 54.0],
                    null
                ])
            );
            (
                vec![
                    ("VHM-Fräser & Bohrer", 187749, FIRST),
                    ("Wendeschneidplatten", 187747, FIRST),
                    ("Widia", 187750, FIRST),
                    ("gemischt", 187748, FIRST),
                ],
                "Hartmetallschlamm: Preis nach Analyse",
                FIRST,
            )
        }
    };
    assert_eq!(projection.history, expected);
    assert_eq!(
        projection.current,
        current
            .into_iter()
            .map(|(variant, id, at)| (variant.into(), id, at.into()))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        projection.acceptance,
        (1, conditions.into(), None, None, at.into(), at.into())
    );
    assert_eq!(projection.foreign_owners, 0);
    assert_eq!(
        projection.roles,
        [
            (
                "article_acceptance_owners",
                "table",
                "article_acceptance_owners"
            ),
            ("idx_prices_vhm_history_semantic_owner", "index", "prices"),
            (
                "vhm_hartmetall_snapshots",
                "table",
                "vhm_hartmetall_snapshots"
            ),
        ]
        .map(|(name, kind, table)| (name.into(), kind.into(), table.into()))
    );
    assert_eq!(projection.fts, vec![(10408, "VHM".into())]);
    assert_eq!(projection.payload, vec![0; 16]);
}

struct Image {
    owned: OwnedData,
    bytes: Vec<u8>,
    projection: Projection,
}

fn owned_fixture(phase: Phase) -> Image {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    // Deliberately initialized schemas, not a pre-PublicDb::open observation.
    for schema in [
        traders::SCHEMA,
        materials::SCHEMA,
        prices::SCHEMA,
        SCHEMA,
        traders::TRIGGERS,
    ] {
        conn.execute_batch(schema).unwrap();
    }
    conn.execute_batch(
        "CREATE TABLE native_probe_payload(id INTEGER PRIMARY KEY,payload BLOB NOT NULL);
         INSERT INTO native_probe_payload VALUES(1,zeroblob(16));",
    )
    .unwrap();
    let db = PublicDb {
        conn: Mutex::new(conn),
    };
    seed_pair(&db, true, TRADER_ID, MATERIAL_ID);
    if matches!(phase, Phase::After) {
        assert_eq!(
            db.record_vhm_snapshot(&inquiry(&quotes(), FIRST)).unwrap(),
            1
        );
    }
    let conn = db.lock().unwrap();
    let projection = project(&conn);
    assert_expected(&projection, phase);
    let serialized = conn.serialize(DatabaseName::Main).unwrap();
    assert!(serialized.len() <= 1024 * 1024);
    let bytes = serialized.to_vec(); // Equality reference, not an alias of SQLite memory.
    let owned = match serialized {
        Data::Owned(data) => data,
        Data::Shared(_) => panic!("ordinary fixture serialization must own its allocation"),
    };
    drop(conn);
    drop(db); // Neither source connection nor a mutable memory alias survives.
    Image {
        owned,
        bytes,
        projection,
    }
}

fn assert_readonly<T>(result: rusqlite::Result<T>) {
    match result {
        Err(Error::SqliteFailure(code, _)) => {
            assert_eq!(code.code, ErrorCode::ReadOnly);
            assert_eq!(code.extended_code, rusqlite::ffi::SQLITE_READONLY);
        }
        _ => panic!("expected native SQLITE_READONLY, not success or a different refusal"),
    }
}

fn assert_unchanged(conn: &Connection, image: &[u8], projection: &Projection) {
    assert_eq!(&*conn.serialize(DatabaseName::Main).unwrap(), image);
    assert_eq!(&project(conn), projection);
    assert_eq!(
        conn.query_row("PRAGMA query_only", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}

fn readonly_probe(phase: Phase) {
    let Image {
        owned,
        bytes,
        projection,
    } = owned_fixture(phase);
    let mut reader = Connection::open_in_memory().unwrap();
    reader.deserialize(DatabaseName::Main, owned, true).unwrap();
    reader
        .execute_batch("PRAGMA query_only=OFF; BEGIN")
        .unwrap();
    assert_unchanged(&reader, &bytes, &projection);
    assert_readonly(reader.execute(UPDATE, []));
    assert_unchanged(&reader, &bytes, &projection);
    assert_readonly(reader.execute_batch(DDL));
    assert_unchanged(&reader, &bytes, &projection);
    assert_readonly(reader.blob_open(
        DatabaseName::Main,
        "native_probe_payload",
        "payload",
        1,
        false,
    ));
    assert_unchanged(&reader, &bytes, &projection);
    let mut payload = Vec::new();
    {
        let mut blob = reader
            .blob_open(
                DatabaseName::Main,
                "native_probe_payload",
                "payload",
                1,
                true,
            )
            .unwrap();
        blob.read_to_end(&mut payload).unwrap();
    }
    assert_eq!(payload, vec![0; 16]);
    reader.execute_batch("ROLLBACK").unwrap();
    assert_unchanged(&reader, &bytes, &projection);
    println!("native {phase:?}: SQLite {}, {} bytes, three exact READONLY refusals; bytes and selected projection unchanged", rusqlite::version(), bytes.len());
}

#[test]
fn vhm_native_owned_readonly_before() {
    readonly_probe(Phase::Before);
}

#[test]
fn vhm_native_owned_readonly_after() {
    readonly_probe(Phase::After);
}

#[test]
fn vhm_native_separate_writable_control_detects_each_mutation() {
    for phase in [Phase::Before, Phase::After] {
        let Image {
            owned,
            bytes,
            projection,
        } = owned_fixture(phase);
        let mut writer = Connection::open_in_memory().unwrap();
        writer
            .deserialize(DatabaseName::Main, owned, false)
            .unwrap();
        writer.execute_batch("PRAGMA query_only=OFF").unwrap();
        assert_unchanged(&writer, &bytes, &projection);
        assert_eq!(writer.execute(UPDATE, []).unwrap(), 1);
        assert_eq!(
            project(&writer).history[0].amount,
            projection.history[0].amount + 1.0
        );
        writer.execute_batch(DDL).unwrap();
        assert_eq!(writer.query_row("SELECT count(*) FROM main.sqlite_schema WHERE name='native_probe_write' AND type='table'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
        {
            let mut blob = writer
                .blob_open(
                    DatabaseName::Main,
                    "native_probe_payload",
                    "payload",
                    1,
                    false,
                )
                .unwrap();
            blob.write_at(&[7; 16], 0).unwrap();
        }
        assert_eq!(project(&writer).payload, vec![7; 16]);
        assert_ne!(
            &*writer.serialize(DatabaseName::Main).unwrap(),
            bytes.as_slice()
        );
        println!("native {phase:?}: separate writable control accepted UPDATE, main DDL and BLOB mutation");
    }
}
