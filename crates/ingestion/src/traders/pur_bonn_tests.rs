//! Registry -> actual fixture outcome -> production recording seam.
//! All SQL writes here are to an owned synthetic database, never production.

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use schrott_mcp_store::{InternalDb, PublicDb};
use serde_json::Value;

use super::handlers::pur_umwelt_bonn;

const LEGACY: &str = include_str!("../../../../research/pur-bonn-legacy-20261209.json");
const HTML: &str = include_str!("../../tests/fixtures/pur-preise-20261205.html");
const HANNOVER: &str = "ni-hannover-p-u-richter-umweltdienste-rheinland";

fn fixture() -> (crate::test_support::TempDbDir, PublicDb, InternalDb) {
    let dir = crate::test_support::TempDbDir::new("pur-atomic-record");
    let public = PublicDb::open(dir.path()).unwrap();
    let internal = InternalDb::open(dir.path()).unwrap();
    let mut conn = Connection::open(dir.path().join("public.db")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    let tx = conn.transaction().unwrap();
    let legacy: Value = serde_json::from_str(LEGACY).unwrap();
    for branch in legacy["branches"].as_array().unwrap() {
        let trader = branch["trader_id"].as_i64().unwrap();
        let observed = branch["observed_at"].as_str().unwrap();
        tx.execute(
            "INSERT INTO traders(id,slug,name,status,first_seen_at,updated_at)
             VALUES(?1,?2,?2,'pruefung',?3,?3)",
            params![trader, branch["slug"].as_str().unwrap(), observed],
        )
        .unwrap();
        for row in branch["current"].as_array().unwrap() {
            tx.execute(
                "INSERT OR IGNORE INTO materials(id,slug,name_de,category,unit,updated_at)
                 VALUES(?1,?2,?2,'synthetic',?3,?4)",
                params![
                    row[1].as_i64().unwrap(),
                    row[2].as_str().unwrap(),
                    row[5].as_str().unwrap(),
                    observed
                ],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO prices(id,trader_id,material_id,variant,price,currency,unit,
                 price_kind,confidence,source_type,published,source_url,observed_at,
                 published_at,notes,extra_json,ingested_at)
                 VALUES(?1,?2,?3,?4,?5,'EUR',?6,'exact',1,'haendler_angabe',1,
                 ?7,?8,?9,?10,?11,?8)",
                params![
                    row[0].as_i64().unwrap(),
                    trader,
                    row[1].as_i64().unwrap(),
                    row[3].as_str().unwrap(),
                    row[4].as_str().unwrap().parse::<f64>().unwrap(),
                    row[5].as_str().unwrap(),
                    pur_umwelt_bonn::URL,
                    observed,
                    branch["published_at"].as_str().unwrap(),
                    row[6].as_str().unwrap(),
                    legacy["shared_price"]["extra_json"].as_str().unwrap()
                ],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO current_prices(trader_id,material_id,variant,price_id,updated_at)
                 VALUES(?1,?2,?3,?4,?5)",
                params![
                    trader,
                    row[1].as_i64().unwrap(),
                    row[3].as_str().unwrap(),
                    row[0].as_i64().unwrap(),
                    row[7].as_str().unwrap()
                ],
            )
            .unwrap();
        }
        for row in branch["acceptances"].as_array().unwrap() {
            let mid = row[0].as_i64().unwrap();
            if matches!(mid, 2 | 14 | 544) {
                let (slug, unit) = match mid {
                    2 => ("stahlschrott-scheren", "EUR/t"),
                    14 => ("zinn", "EUR/kg"),
                    _ => ("edelstahl-gemischt", "EUR/kg"),
                };
                tx.execute(
                    "INSERT OR IGNORE INTO materials(id,slug,name_de,category,unit,updated_at)
                     VALUES(?1,?2,?2,'synthetic',?3,?4)",
                    params![mid, slug, unit, observed],
                )
                .unwrap();
            }
            let at = row[2].as_str().unwrap_or(observed);
            tx.execute(
                "INSERT INTO trader_materials(trader_id,material_id,accepts,conditions,
                 observed_at,updated_at) VALUES(?1,?2,1,?3,?4,?4)",
                params![trader, mid, row[1].as_str().unwrap(), at],
            )
            .unwrap();
        }
    }
    // The pinned real legacy population has 91 Bonn observations, only 26
    // current. These 65 synthetic earlier rows exercise preservation without
    // pretending to reproduce the unqueried production history values.
    for id in 1..=65 {
        tx.execute(
            "INSERT INTO prices(id,trader_id,material_id,price,source_url,observed_at,ingested_at,notes)
             VALUES(?1,1438,3,100,'https://www.pur-umwelt.com/schrottpreise/',
             '2026-09-29T00:00:00Z','2026-09-29T00:00:00Z','synthetic noncurrent history')",
            [id],
        ).unwrap();
    }
    tx.commit().unwrap();
    drop(conn);
    (dir, public, internal)
}

fn rows(public: &PublicDb, sql: &str) -> Vec<Vec<Value>> {
    public.query_sql(sql).unwrap().rows
}

fn prices_before(public: &PublicDb) -> Vec<Vec<Value>> {
    rows(public, "SELECT * FROM prices WHERE id<=188105 ORDER BY id")
}

fn state(public: &PublicDb) -> Vec<Vec<Vec<Value>>> {
    let mut snapshot = [
        "SELECT * FROM prices ORDER BY id",
        "SELECT * FROM current_prices ORDER BY trader_id,material_id,variant",
        "SELECT * FROM trader_materials ORDER BY trader_id,material_id",
        "SELECT * FROM traders ORDER BY id",
        "SELECT * FROM source_article_snapshots ORDER BY id",
        "SELECT * FROM article_acceptance_owners ORDER BY trader_id,material_id",
        "SELECT * FROM sqlite_sequence ORDER BY name",
    ]
    .map(|sql| rows(public, sql))
    .to_vec();
    for table in rows(
        public,
        "SELECT name FROM sqlite_schema
         WHERE type='table' AND name LIKE 'pur_%' ORDER BY name",
    ) {
        let name = table[0].as_str().unwrap();
        assert!(name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'));
        let mut contents = rows(public, &format!("SELECT * FROM {name}"));
        contents.sort_by_cached_key(|row| serde_json::to_string(row).unwrap());
        snapshot.push(contents);
    }
    snapshot
}

fn now() -> DateTime<Utc> {
    "2026-12-09T08:00:00Z".parse().unwrap()
}

fn outcome() -> super::HandlerOutcome {
    pur_umwelt_bonn::prices_from_html(&HTML.replace("23.11.2026", "08.12.2026"), 200).unwrap()
}

#[tokio::test]
async fn pur_atomic_record_retires_wrong_branch_and_superseded_keys_without_rewriting_history() {
    let (_dir, public, internal) = fixture();
    let before = prices_before(&public);
    let identities = rows(&public, "SELECT * FROM traders ORDER BY id");
    let registry = super::handlers::all();
    let handler = registry
        .iter()
        .find(|h| h.url == pur_umwelt_bonn::URL)
        .unwrap();
    let result = super::record(&public, &internal, handler.slug, &outcome(), &now())
        .await
        .unwrap();
    assert_eq!(result.recorded, 25);
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM current_prices WHERE trader_id=1096"
        )[0][0],
        0
    );
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM trader_materials WHERE trader_id=1096"
        )[0][0],
        0,
        "unsupported precision becomes unknown, not accepts=0"
    );
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM current_prices WHERE trader_id=1438"
        )[0][0],
        27,
        "25 fresh keys plus two still-offered unmapped grades"
    );
    assert_eq!(
        rows(
            &public,
            "SELECT price_id FROM current_prices WHERE trader_id=1438
             AND price_id IN (123554,123563) ORDER BY price_id"
        ),
        vec![vec![Value::from(123554)], vec![Value::from(123563)]],
        "the exact still-offered brake-disc and aluminium-tableware pointers survive",
    );
    assert_eq!(
        rows(
            &public,
            "SELECT correction_kind,COUNT(*) FROM pur_bonn_price_corrections
             GROUP BY correction_kind ORDER BY correction_kind"
        ),
        vec![
            vec![Value::from("misattributed_branch"), Value::from(25)],
            vec![Value::from("superseded_mapping"), Value::from(10)]
        ],
    );
    let queries =
        include_str!("../../../../plugins/schrottindex/skills/schrottindex/references/queries.sql");
    let history = queries
        .split(";\n")
        .filter(|sql| !sql.trim().is_empty())
        .last()
        .unwrap()
        .replace("replace-with-discovered-trader-slug", HANNOVER);
    let annotated = rows(&public, &history);
    assert_eq!(annotated.len(), 1);
    assert_eq!(annotated[0][0], HANNOVER);
    assert_eq!(annotated[0][11], "misattributed_branch");
    assert!(
        !annotated[0][12].as_str().unwrap().is_empty(),
        "the actual downloadable history example must surface the correction reason"
    );
    assert_eq!(
        prices_before(&public),
        before,
        "all old observations must remain byte-equivalent"
    );
    assert_eq!(
        rows(&public, "SELECT COUNT(*) FROM prices")[0][0],
        141,
        "first cutover appends 25 fresh observations, not in-place refresh of old rows"
    );
    for price in &outcome().prices {
        let persisted = public
            .query_sql(&format!(
                "SELECT p.price,p.currency,p.unit,p.price_kind,p.price_min,p.price_max,
             p.confidence,p.source_type,p.published,p.source_url,p.observed_at,
             p.published_at,p.notes,p.extra_json FROM current_prices c
             JOIN prices p ON p.id=c.price_id JOIN materials m ON m.id=c.material_id
             WHERE c.trader_id=1438 AND m.slug='{}' AND c.variant='{}'",
                price.material.replace('\'', "''"),
                price.variant.replace('\'', "''"),
            ))
            .unwrap()
            .rows;
        assert_eq!(persisted.len(), 1);
        assert_eq!(
            &persisted[0][..13],
            &[
                Value::from(price.price),
                Value::from("EUR"),
                Value::from(price.unit),
                Value::from("exact"),
                Value::Null,
                Value::Null,
                Value::from(1.0),
                Value::from("haendler_angabe"),
                Value::from(1),
                Value::from(pur_umwelt_bonn::URL),
                Value::from(now().to_rfc3339()),
                Value::from("2026-12-08T00:00:00+00:00"),
                Value::from(price.label.clone()),
            ]
        );
        let extra: Value = serde_json::from_str(persisted[0][13].as_str().unwrap()).unwrap();
        assert_eq!(extra["map_v"], 2);
        assert_eq!(extra["published_at_basis"], "page_stated");
    }
    let legacy: Value = serde_json::from_str(LEGACY).unwrap();
    let expected_acceptances: Vec<_> = legacy["branches"][0]["acceptances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|old| {
            vec![
                old[0].clone(),
                Value::from(1),
                old[1].clone(),
                Value::Null,
                Value::Null,
                Value::from(now().to_rfc3339()),
                Value::from(now().to_rfc3339()),
            ]
        })
        .collect();
    assert_eq!(
        rows(
            &public,
            "SELECT material_id,accepts,conditions,valid_from,valid_to,observed_at,updated_at
             FROM trader_materials WHERE trader_id=1438 AND material_id NOT IN (9,14,17)
             ORDER BY material_id"
        ),
        expected_acceptances,
    );
    assert_eq!(
        rows(&public, "SELECT * FROM traders ORDER BY id"),
        identities
    );
    assert_eq!(rows(&public, "SELECT material_id FROM trader_materials WHERE trader_id=1438 AND material_id IN (9,14,17) ORDER BY material_id"),
        vec![vec![Value::from(9)], vec![Value::from(14)], vec![Value::from(17)]],
        "separate legacy Bonn acceptance issues are not silently erased");
    let again = super::record(
        &public,
        &internal,
        handler.slug,
        &outcome(),
        &(now() + chrono::Duration::minutes(15)),
    )
    .await
    .unwrap();
    assert_eq!(again.recorded, 25);
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM current_prices WHERE trader_id=1438"
        )[0][0],
        27
    );
    assert_eq!(rows(&public, "SELECT COUNT(*) FROM prices")[0][0], 141);
    assert_eq!(prices_before(&public), before);

    // A later actual source price change still uses normal observation history
    // and jump diagnostics; exact legacy evidence must not freeze future rates.
    let changed = pur_umwelt_bonn::prices_from_html(
        &HTML
            .replace("23.11.2026", "08.12.2026")
            .replace("8.800", "88.000"),
        200,
    )
    .unwrap();
    let result = super::record(
        &public,
        &internal,
        handler.slug,
        &changed,
        &(now() + chrono::Duration::minutes(30)),
    )
    .await
    .unwrap();
    assert_eq!(result.recorded, 25);
    assert!(result
        .canaries
        .iter()
        .any(|note| note.contains("kupfer-millberry")));
    assert_eq!(rows(&public, "SELECT COUNT(*) FROM prices")[0][0], 142);
    assert_eq!(prices_before(&public), before);
}

#[tokio::test]
async fn pur_atomic_record_on_a_genuinely_fresh_database_needs_no_legacy_retirement() {
    let (dir, public, internal) = fixture();
    Connection::open(dir.path().join("public.db"))
        .unwrap()
        .execute_batch(
            "DELETE FROM current_prices; DELETE FROM prices; DELETE FROM trader_materials;",
        )
        .unwrap();
    let first = super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap();
    assert_eq!(first.recorded, 25);
    assert_eq!(rows(&public, "SELECT COUNT(*) FROM prices")[0][0], 25);
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM current_prices WHERE trader_id=1438"
        )[0][0],
        25
    );
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM trader_materials WHERE trader_id=1438"
        )[0][0],
        24
    );
    assert_eq!(
        rows(
            &public,
            "SELECT COUNT(*) FROM trader_materials WHERE trader_id=1096"
        )[0][0],
        0
    );
}

#[tokio::test]
async fn pur_atomic_record_incomplete_or_undated_source_cannot_mutate_any_public_state() {
    for mutation in 0..16 {
        let (_dir, public, internal) = fixture();
        let before = state(&public);
        let mut out = outcome();
        match mutation {
            0 => {
                out.prices.pop();
            }
            1 => {
                out.published_at = None;
            }
            2 => {
                out.fetch_url = "https://example.invalid/foreign".to_owned();
            }
            3 => {
                out.prices[0].variant = "unreviewed".into();
            }
            4 => {
                out.prices[0].material = "missing-catalog-material";
            }
            5 => {
                out.skip_price_acceptances = true;
            }
            6 => {
                out.trader_info.phone = "unreviewed enrichment".to_owned();
            }
            7 => {
                out.published_at = Some("2027-01-01T00:00:00Z".to_owned());
            }
            8 => {
                out.prices[0].currency = "USD";
            }
            9 => {
                out.prices[0].price = -1.0;
            }
            10 => {
                out.prices[0].unit = "USD/kg";
            }
            11 => {
                out.prices[0].confidence = None;
            }
            12 => {
                out.status_code = 503;
            }
            13 => {
                out.acceptances.push(super::ScrapedAcceptance {
                    material: "kupfer-millberry",
                    conditions: String::new(),
                    label: "unreviewed".into(),
                });
            }
            14 => {
                out.published_at = Some("invalid-date".into());
            }
            _ => {
                out.published_at = Some("2026-12-08T12:00:00Z".into());
            }
        }
        assert!(
            super::record(&public, &internal, pur_umwelt_bonn::SLUG, &out, &now())
                .await
                .is_err(),
            "mutation {mutation} must fail closed"
        );
        assert_eq!(
            state(&public),
            before,
            "mutation {mutation} partially wrote data"
        );
    }
}

#[tokio::test]
async fn pur_atomic_record_refuses_a_foreign_or_newer_legacy_row_without_partial_writes() {
    for change in [
        "UPDATE prices SET source_url='https://example.invalid/independent' WHERE id=188083",
        "UPDATE trader_materials SET updated_at='2026-12-09T09:00:00Z' WHERE trader_id=1096 AND material_id=3",
    ] {
        let (dir, public, internal) = fixture();
        Connection::open(dir.path().join("public.db")).unwrap().execute(change, []).unwrap();
        let before = state(&public);
        assert!(super::record(&public, &internal, pur_umwelt_bonn::SLUG, &outcome(), &now())
            .await.is_err());
        assert_eq!(state(&public), before);
    }
}

#[tokio::test]
async fn pur_atomic_record_cannot_use_the_old_hannover_owner() {
    let (_dir, public, internal) = fixture();
    let before = state(&public);
    assert!(
        super::record(&public, &internal, HANNOVER, &outcome(), &now())
            .await
            .is_err()
    );
    assert_eq!(state(&public), before);
}

#[tokio::test]
async fn pur_atomic_record_missing_fallback_fails_in_preflight_without_writes() {
    let (dir, public, internal) = fixture();
    Connection::open(dir.path().join("public.db"))
        .unwrap()
        .execute_batch(
            "DELETE FROM trader_materials WHERE material_id=544;
                        DELETE FROM materials WHERE id=544;",
        )
        .unwrap();
    let before = state(&public);
    let error = super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap_err();
    assert!(
        error.to_string().contains("fallback material is missing"),
        "{error}"
    );
    assert_eq!(state(&public), before);
}

#[tokio::test]
async fn pur_atomic_record_ignores_noncurrent_history_for_jump_canaries() {
    let (dir, public, internal) = fixture();
    Connection::open(dir.path().join("public.db"))
        .unwrap()
        .execute("UPDATE prices SET material_id=5,price=0.05 WHERE id=1", [])
        .unwrap();
    let history = rows(&public, "SELECT * FROM prices WHERE id=1");
    let result = super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap();
    assert!(result.canaries.is_empty(), "{:?}", result.canaries);
    assert_eq!(rows(&public, "SELECT * FROM prices WHERE id=1"), history);
}

#[tokio::test]
async fn pur_atomic_record_preserves_unrelated_current_prices_and_acceptance_claims() {
    let (dir, public, internal) = fixture();
    Connection::open(dir.path().join("public.db")).unwrap().execute_batch(
        "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
         VALUES(999,'synthetic-unrelated','Unrelated','2026-09-01T00:00:00Z','2026-09-01T00:00:00Z');
         INSERT INTO prices(id,trader_id,material_id,price,source_url,observed_at,ingested_at)
         VALUES(900000,999,3,200,'https://example.invalid/unrelated','2026-09-01T00:00:00Z','2026-09-01T00:00:00Z');
         INSERT INTO current_prices(trader_id,material_id,price_id,updated_at)
         VALUES(999,3,900000,'2026-09-01T00:00:00Z');
         INSERT INTO trader_materials(trader_id,material_id,accepts,conditions,observed_at,updated_at)
         VALUES(999,3,0,'independent refusal','2026-09-01T00:00:00Z','2026-09-01T00:00:00Z');"
    ).unwrap();
    let before = [
        "SELECT * FROM prices WHERE trader_id=999",
        "SELECT * FROM current_prices WHERE trader_id=999",
        "SELECT * FROM trader_materials WHERE trader_id=999",
        "SELECT * FROM traders WHERE id=999",
    ]
    .map(|sql| rows(&public, sql));
    super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap();
    let after = [
        "SELECT * FROM prices WHERE trader_id=999",
        "SELECT * FROM current_prices WHERE trader_id=999",
        "SELECT * FROM trader_materials WHERE trader_id=999",
        "SELECT * FROM traders WHERE id=999",
    ]
    .map(|sql| rows(&public, sql));
    assert_eq!(after, before);
}

#[tokio::test]
async fn pur_atomic_record_generic_acceptance_replays_cannot_undo_the_cutover() {
    let (_dir, public, internal) = fixture();
    super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap();
    let before = state(&public);
    let legacy: Value = serde_json::from_str(LEGACY).unwrap();
    for row in legacy["branches"][0]["acceptances"].as_array().unwrap() {
        let material = row[0].as_i64().unwrap();
        for trader in [1096, 1438] {
            for (observed, processed) in [
                (
                    "2026-12-08T21:13:30.566058965+00:00",
                    "2026-12-09T08:30:00Z",
                ),
                ("2026-12-09T08:00:00Z", "2026-12-09T08:30:00Z"),
                ("2026-12-09T08:10:00Z", "2026-12-09T08:05:00Z"),
                ("invalid-date", "2026-12-09T08:30:00Z"),
            ] {
                assert!(
                    public
                        .set_acceptance(
                            trader,
                            material,
                            true,
                            row[1].as_str().unwrap(),
                            None,
                            None,
                            observed,
                            processed,
                        )
                        .is_err(),
                    "generic replay accepted for trader {trader}, material {material}"
                );
                assert_eq!(
                    state(&public),
                    before,
                    "rejected replay partially mutated state"
                );
            }
        }
    }

    // Independent evidence can still arrive. Observation and processing times
    // are separate coordinates, not one max(timestamp) freshness threshold.
    for trader in [1096, 1438] {
        public
            .set_acceptance(
                trader,
                3,
                true,
                "independent evidence",
                None,
                None,
                "2026-12-09T08:05:00Z",
                "2026-12-09T08:12:00Z",
            )
            .unwrap();
        public
            .set_acceptance(
                trader,
                3,
                true,
                "newer independent evidence",
                None,
                None,
                "2026-12-09T08:10:00Z",
                "2026-12-09T08:15:00Z",
            )
            .unwrap();
        let accepted = state(&public);
        assert!(public
            .set_acceptance(
                trader,
                3,
                true,
                "older replay with a newer processing time",
                None,
                None,
                "2026-12-09T08:09:00Z",
                "2026-12-09T08:30:00Z",
            )
            .is_err());
        assert_eq!(state(&public), accepted);
    }
    let independent = state(&public);
    assert!(super::record(
        &public,
        &internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &(now() + chrono::Duration::minutes(30))
    )
    .await
    .is_err());
    assert_eq!(
        state(&public),
        independent,
        "normal snapshots must preserve newer independent evidence for owner review"
    );
}

#[tokio::test]
async fn pur_atomic_record_malformed_persisted_control_scope_fails_closed() {
    let (_base_dir, base, base_internal) = fixture();
    super::record(
        &base,
        &base_internal,
        pur_umwelt_bonn::SLUG,
        &outcome(),
        &now(),
    )
    .await
    .unwrap();
    let valid: Value = serde_json::from_str(
        rows(&base, "SELECT latest_batch_json FROM pur_bonn_cutovers")[0][0]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let mut faults = vec!["{}".to_owned(), "null".into(), "[]".into()];
    for changed in 0..8 {
        let mut malformed = valid.clone();
        match changed {
            0 => {
                malformed["acceptances"] = Value::Array(vec![]);
            }
            1 => {
                malformed["acceptances"].as_array_mut().unwrap().pop();
            }
            2 => {
                malformed["acceptances"][1] = malformed["acceptances"][0].clone();
            }
            3 => {
                malformed["acceptances"][0][0] = Value::from(999999);
            }
            4 => {
                malformed["acceptances"][0][1] = Value::from("incorrect scope conditions");
            }
            5 => {
                malformed["at"] = Value::from("invalid-date");
            }
            6 => {
                malformed["published"] = Value::Null;
            }
            _ => {
                malformed["prices"] = Value::Null;
            }
        }
        faults.push(malformed.to_string());
    }
    for malformed in faults {
        let (dir, public, internal) = fixture();
        super::record(
            &public,
            &internal,
            pur_umwelt_bonn::SLUG,
            &outcome(),
            &now(),
        )
        .await
        .unwrap();
        let conn = Connection::open(dir.path().join("public.db")).unwrap();
        conn.execute(
            "INSERT INTO traders(id,slug,name,first_seen_at,updated_at)
             VALUES(999,'synthetic-unrelated','Unrelated','2026-09-01T00:00:00Z','2026-09-01T00:00:00Z')",
            [],
        ).unwrap();
        // Fault injection into owned synthetic control state, not an ordinary
        // API/MCP input or a claim that a read-only caller can modify the ledger.
        conn.execute(
            "UPDATE pur_bonn_cutovers SET latest_batch_json=?1",
            [&malformed],
        )
        .unwrap();
        drop(conn);
        let before = state(&public);
        for trader in [1096, 1438] {
            assert!(
                public
                    .set_acceptance(
                        trader,
                        3,
                        true,
                        "cannot prove safe scope",
                        None,
                        None,
                        "2026-12-09T08:05:00Z",
                        "2026-12-09T08:10:00Z",
                    )
                    .is_err(),
                "damaged applicable control state disabled the guard"
            );
            assert_eq!(state(&public), before);
        }
        public
            .set_acceptance(
                999,
                3,
                true,
                "unrelated scope retains generic semantics",
                None,
                None,
                "legacy observation",
                "legacy processing",
            )
            .unwrap();
        assert_eq!(
            public.existing_acceptance(999, 3).unwrap(),
            Some((true, "unrelated scope retains generic semantics".into()))
        );
    }
}

#[tokio::test]
async fn pur_atomic_record_accepts_only_the_complete_reviewed_refreshes() {
    let after_refresh: DateTime<Utc> = "2026-12-18T07:00:00Z".parse().unwrap();
    for (refreshed, manifest) in [
        (
            "2026-12-09T09:19:55.610677740+00:00",
            "pur-bonn-20261209-v3",
        ),
        (
            "2026-12-09T15:22:55.445469146+00:00",
            "pur-bonn-20261209-v4",
        ),
        (
            "2026-12-09T21:25:51.358612688+00:00",
            "pur-bonn-20261209-v5",
        ),
        (
            "2026-12-17T23:22:39.930298563+00:00",
            "pur-bonn-20261217-v6",
        ),
        (
            "2026-12-18T05:26:32.853012100+00:00",
            "pur-bonn-20261218-v7",
        ),
    ] {
        for mutation in 0..4 {
            let (dir, public, internal) = fixture();
            let conn = Connection::open(dir.path().join("public.db")).unwrap();
            conn.execute(
                "UPDATE prices SET observed_at=?1,ingested_at=?1 WHERE trader_id=1096",
                [refreshed],
            )
            .unwrap();
            conn.execute(
                "UPDATE trader_materials SET observed_at=?1,updated_at=?1 WHERE trader_id=1096",
                [refreshed],
            )
            .unwrap();
            if mutation == 1 {
                conn.execute(
                    "UPDATE trader_materials SET updated_at='2026-12-09T03:16:39.003801808+00:00'
                 WHERE trader_id=1096 AND material_id=3",
                    [],
                )
                .unwrap();
            } else if mutation >= 2 {
                let offset = if mutation == 2 { -1 } else { 1 };
                let unknown = (refreshed.parse::<DateTime<Utc>>().unwrap()
                    + chrono::Duration::nanoseconds(offset))
                .to_rfc3339_opts(chrono::SecondsFormat::Nanos, false);
                conn.execute(
                    "UPDATE prices SET observed_at=?1,ingested_at=?1 WHERE trader_id=1096",
                    [&unknown],
                )
                .unwrap();
                conn.execute(
                    "UPDATE trader_materials SET observed_at=?1,updated_at=?1 WHERE trader_id=1096",
                    [&unknown],
                )
                .unwrap();
            }
            drop(conn);
            let before = state(&public);
            let original_prices = prices_before(&public);
            let result = super::record(
                &public,
                &internal,
                pur_umwelt_bonn::SLUG,
                &outcome(),
                &after_refresh,
            )
            .await;
            if mutation != 0 {
                assert!(
                    result.is_err(),
                    "reviewed refresh must not accept a mixed/unreviewed population (mutation {mutation})"
                );
                assert_eq!(state(&public), before);
            } else {
                assert_eq!(result.unwrap().recorded, 25);
                assert_eq!(
                    rows(&public, "SELECT manifest_id FROM pur_bonn_cutovers"),
                    vec![vec![Value::from(manifest)]]
                );
                assert_eq!(
                    rows(
                        &public,
                        "SELECT COUNT(*) FROM current_prices WHERE trader_id=1096"
                    )[0][0],
                    0
                );
                assert_eq!(
                    rows(
                        &public,
                        "SELECT COUNT(*) FROM current_prices WHERE trader_id=1438"
                    )[0][0],
                    27
                );
                assert_eq!(prices_before(&public), original_prices);
            }
        }
    }
}
