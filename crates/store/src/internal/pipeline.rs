//! Ingestion bookkeeping: runs, per-scraper steps and the raw fetch log.
//!
//! Run creation/finish verify the addressed `ingestion_runs` row before commit,
//! not arbitrary trigger side effects on other rows. Step/fetch helpers report
//! SQL statement execution only: they do not verify persisted-row postconditions
//! or guarantee preservation of run rows against triggers on their own tables.

use rusqlite::params;

use super::InternalDb;
use crate::error::StoreError;

/// The one shared definition of the provenance-free base columns of
/// `ingestion_runs`, as the project has always written them. Fresh
/// DDL, the ALTER migrations and the verification allowlist all expand
/// these macros, so the three can never drift apart textually.
/// (Macros emit plain literals because `concat!` only accepts
/// literals on this toolchain.)
macro_rules! runs_base_columns {
    () => {
        "id INTEGER PRIMARY KEY AUTOINCREMENT, started_at TEXT NOT NULL, \
         finished_at TEXT, status TEXT NOT NULL DEFAULT 'running', \
         detail TEXT NOT NULL DEFAULT ''"
    };
}

/// The `trigger_kind` column definition, shared by fresh DDL, ALTER
/// and verification.
macro_rules! trigger_kind_column_def {
    () => {
        "trigger_kind TEXT NOT NULL DEFAULT 'unknown' \
         CHECK (trigger_kind IN ('unknown', 'scheduler', 'forced', 'manual'))"
    };
}

/// The `scheduler_invocation` column definition, shared by fresh DDL,
/// ALTER and verification. A non-NULL stored assertion must be canonical
/// *TEXT*: `typeof` must be `'text'` (not a BLOB of the same bytes), the
/// **byte** length must be 32 (`length()` on TEXT counts characters, so byte
/// length goes through a BLOB cast), every character must be lowercase hex,
/// and the all-zero ID is excluded. The BLOB cast uses the database encoding:
/// this byte-length predicate assumes UTF-8 and rejects canonical 32-ASCII
/// non-NULL assertions in UTF-16 databases (64 encoded bytes). No encoding
/// conversion is attempted. These constraints validate syntax, not the
/// assertion's origin or its writer.
macro_rules! scheduler_invocation_column_def {
    () => {
        "scheduler_invocation TEXT DEFAULT NULL \
         CHECK ((scheduler_invocation IS NULL) OR \
             (trigger_kind = 'scheduler' \
              AND typeof(scheduler_invocation) = 'text' \
              AND length(scheduler_invocation) = 32 \
              AND length(CAST(scheduler_invocation AS BLOB)) = 32 \
              AND scheduler_invocation NOT GLOB '*[^0-9a-f]*' \
              AND scheduler_invocation <> '00000000000000000000000000000000'))"
    };
}

const TRIGGER_KIND_COLUMN_DEF: &str = trigger_kind_column_def!();
const SCHEDULER_INVOCATION_COLUMN_DEF: &str = scheduler_invocation_column_def!();

/// Complete known `ingestion_runs` CREATE statements (in the form
/// SQLite stores them in `sqlite_master`: no `IF NOT EXISTS`, no
/// trailing semicolon), against which the stored DDL is compared
/// token-for-token. Anything else is an unknown shape and fails
/// closed. These are the only three shapes the project has ever
/// written: the original table, the trigger_kind-only table, and the
/// final table with invocation assertions.
const LEGACY_RUNS_CREATE: &str =
    concat!("CREATE TABLE ingestion_runs (", runs_base_columns!(), ")");
const TRIGGER_ONLY_RUNS_CREATE: &str = concat!(
    "CREATE TABLE ingestion_runs (",
    runs_base_columns!(),
    ", ",
    trigger_kind_column_def!(),
    ")"
);
const FINAL_RUNS_CREATE: &str = concat!(
    "CREATE TABLE ingestion_runs (",
    runs_base_columns!(),
    ", ",
    trigger_kind_column_def!(),
    ", ",
    scheduler_invocation_column_def!(),
    ")"
);

pub(super) const SCHEMA: &str = concat!(
    "\nCREATE TABLE IF NOT EXISTS ingestion_runs (\n    ",
    runs_base_columns!(),
    ",\n    ",
    trigger_kind_column_def!(),
    ",\n    ",
    scheduler_invocation_column_def!(),
    "\n);\n",
    "CREATE TABLE IF NOT EXISTS ingestion_steps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER NOT NULL REFERENCES ingestion_runs(id) ON DELETE CASCADE,
    scraper TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'running',
    items_upserted INTEGER NOT NULL DEFAULT 0,
    message TEXT NOT NULL DEFAULT '',
    started_at TEXT NOT NULL,
    finished_at TEXT
);
CREATE TABLE IF NOT EXISTS raw_fetches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER NOT NULL REFERENCES ingestion_runs(id) ON DELETE CASCADE,
    scraper TEXT NOT NULL,
    url TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 0,
    content_hash TEXT NOT NULL DEFAULT '',
    byte_len INTEGER NOT NULL DEFAULT 0,
    fetched_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_steps_run ON ingestion_steps(run_id);
",
);

/// The all-zero ID is never a real service invocation: canonical
/// `INVOCATION_ID`s are 32 lowercase hex digits, nonzero.
const ZERO_INVOCATION_ID: &str = "00000000000000000000000000000000";

/// Whether `value` is a canonical scheduler invocation ID: exactly 32
/// lowercase hex digits and not the all-zero ID. No trimming or
/// case-folding. Canonical form alone does not authenticate origin.
pub fn is_canonical_scheduler_invocation(value: &str) -> bool {
    value.len() == 32
        && value != ZERO_INVOCATION_ID
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Compare only our three known DDLs; no general-purpose SQL parser. Ignore
/// ASCII layout between tokens, never case, punctuation or bytes in literals.
/// The project emits no quoted identifiers, comments or escaped string literals.
fn tokenize_sql(mut sql: &str) -> Option<Vec<&str>> {
    let mut tokens = Vec::new();
    while !sql.is_empty() {
        sql = sql.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let Some(&first) = sql.as_bytes().first() else {
            break;
        };
        let end = match first {
            b'\'' => 2 + sql[1..].find('\'')?,
            b'(' | b')' | b',' | b'=' => 1,
            b'<' if sql.starts_with("<>") => 2,
            b if b.is_ascii_alphanumeric() || b == b'_' => sql
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count(),
            _ => return None,
        };
        let (token, rest) = sql.split_at(end);
        tokens.push(token);
        sql = rest;
    }
    Some(tokens)
}

/// Which complete, known `ingestion_runs` definition a stored CREATE
/// statement is token-identical to. Any other shape — extra or missing
/// columns, altered types/defaults/CHECKs, quoted identifiers,
/// different literal contents — is `None` (unknown) and fails closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunsSchemaShape {
    /// Pre-provenance table (base columns only).
    Legacy,
    /// Base columns plus `trigger_kind`.
    TriggerOnly,
    /// Base columns plus both provenance columns (final).
    Final,
}

fn runs_schema_shape(stored_sql: &str) -> Option<RunsSchemaShape> {
    let tokens = tokenize_sql(stored_sql)?;
    if tokens == tokenize_sql(LEGACY_RUNS_CREATE)? {
        Some(RunsSchemaShape::Legacy)
    } else if tokens == tokenize_sql(TRIGGER_ONLY_RUNS_CREATE)? {
        Some(RunsSchemaShape::TriggerOnly)
    } else if tokens == tokenize_sql(FINAL_RUNS_CREATE)? {
        Some(RunsSchemaShape::Final)
    } else {
        None
    }
}

/// The exact CREATE statement SQLite has stored for `ingestion_runs`.
fn stored_runs_sql(conn: &rusqlite::Connection) -> Result<String, StoreError> {
    use rusqlite::OptionalExtension as _;
    conn.query_row(
        "SELECT sql FROM sqlite_master
         WHERE type = 'table' AND name = 'ingestion_runs'",
        [],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(StoreError::from)?
    .ok_or(StoreError::Rejected("ingestion_runs table is missing"))
}

/// Initialize the pipeline schema and upgrade legacy runs in the caller's
/// schema transaction. This helper never begins, commits or savepoints it.
/// `InternalDb::open` commits only after the four domain schema batches also
/// succeed; pipeline-validation or domain-DDL failure rolls back that phase's
/// logical SQLite changes. Journal setup and later privacy key loading/migration
/// are separate phases, so this is not whole-open atomicity.
///
/// The stored CREATE statement must be token-identical to one of the
/// complete known project definitions ([`LEGACY_RUNS_CREATE`],
/// [`TRIGGER_ONLY_RUNS_CREATE`], [`FINAL_RUNS_CREATE`]); anything else
/// is an unknown shape and is rejected, rolling the transaction back
/// without accepting the unknown definition. Missing provenance columns
/// are added with the shared column definitions above, and the
/// migrated schema is re-verified token-identically as the final
/// definition before commit — a mismatch also rolls back. The exact schema
/// allowlist covers **only `ingestion_runs`**. Existing child tables
/// (`ingestion_steps`, `raw_fetches`) and indexes are preserved by
/// `IF NOT EXISTS`, but their shapes are not validated.
///
/// Fresh databases receive the final run definition from [`SCHEMA`]; no
/// run-column upgrade is needed there or on a final-schema reopen. Missing
/// child tables/indexes may still be initialized. Legacy rows receive
/// `trigger_kind = 'unknown'` and
/// `scheduler_invocation = NULL`: their origin was not recorded when
/// they ran, and this migration must not guess it (in particular not
/// from `status` or `detail`) or backfill evidence. `ADD COLUMN`
/// preserves run ids, `ingestion_steps` / `raw_fetches` rows and their
/// foreign keys exactly.
///
/// Validate all stored provenance rows before committing, including on
/// every reopen of an exact-final schema: earlier writers may have bypassed
/// CHECKs. Invalid types, trigger labels or non-NULL invocation values reject
/// the open without rewriting any row. Historical NULLs remain NULL. This
/// canonical-form check validates an untrusted assertion, not its origin;
/// it cannot authenticate a scheduler tick or its writer.
pub(super) fn migrate(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(SCHEMA)?;
    let shape = runs_schema_shape(&stored_runs_sql(tx)?)
        .ok_or(StoreError::Rejected("unknown ingestion_runs schema"))?;
    match shape {
        RunsSchemaShape::Legacy => {
            tx.execute_batch(&format!(
                "ALTER TABLE ingestion_runs ADD COLUMN {TRIGGER_KIND_COLUMN_DEF};"
            ))?;
            tx.execute_batch(&format!(
                "ALTER TABLE ingestion_runs ADD COLUMN {SCHEDULER_INVOCATION_COLUMN_DEF};"
            ))?;
        }
        RunsSchemaShape::TriggerOnly => {
            tx.execute_batch(&format!(
                "ALTER TABLE ingestion_runs ADD COLUMN {SCHEDULER_INVOCATION_COLUMN_DEF};"
            ))?;
        }
        RunsSchemaShape::Final => {}
    }
    if runs_schema_shape(&stored_runs_sql(tx)?) != Some(RunsSchemaShape::Final) {
        return Err(StoreError::Rejected(
            "ingestion_runs migration did not reach the final schema",
        ));
    }
    let malformed: bool = tx.query_row(
        "SELECT EXISTS (
             SELECT 1 FROM ingestion_runs
             WHERE typeof(trigger_kind) <> 'text'
                OR trigger_kind NOT IN ('unknown', 'scheduler', 'forced', 'manual')
                OR (scheduler_invocation IS NOT NULL AND (
                       trigger_kind <> 'scheduler'
                    OR typeof(scheduler_invocation) <> 'text'
                    OR length(scheduler_invocation) <> 32
                    OR length(CAST(scheduler_invocation AS BLOB)) <> 32
                    OR scheduler_invocation GLOB '*[^0-9a-f]*'
                    OR scheduler_invocation = '00000000000000000000000000000000'
                ))
         )",
        [],
        |row| row.get(0),
    )?;
    if malformed {
        return Err(StoreError::Rejected(
            "malformed ingestion_runs provenance row",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RunRow {
    pub id: i64,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub status: String,
    pub detail: String,
    /// Caller-supplied label: `'unknown'`, `'scheduler'`, `'forced'` or
    /// `'manual'` (enforced by CHECK). Even `'scheduler'` alone is never
    /// evidence of the actual caller or of a scheduler tick.
    pub trigger_kind: String,
    /// Untrusted stored scheduler-invocation assertion, or NULL (no claim).
    /// Open/read validation checks only its scheduler label and canonical
    /// TEXT form, not its writer's identity or the origin of the run.
    /// All public Store creation APIs currently require NULL, including
    /// scheduler-labelled runs. Positive proof remains unavailable until
    /// a reviewed structural scheduler-only mechanism and independently
    /// trusted-writer acquisition exist; a raw/historical value is no proof.
    pub scheduler_invocation: Option<String>,
}

/// One entry for the raw fetch journal.
#[derive(Debug, Clone)]
pub struct FetchRecord<'a> {
    pub run_id: i64,
    pub scraper: &'a str,
    pub url: &'a str,
    pub status_code: i64,
    pub content_hash: &'a str,
    pub byte_len: i64,
    pub fetched_at: &'a str,
}

impl InternalDb {
    /// Start a pipeline run, returning its id.
    ///
    /// Probes and tests use this entry point; it records no provenance
    /// beyond the default `'unknown'`.
    pub fn create_run(&self, now: &str) -> Result<i64, StoreError> {
        self.create_run_with_trigger_kind(now, "unknown")
    }

    /// Start a pipeline run with a caller-supplied label in the same INSERT.
    ///
    /// `trigger_kind` must be `'unknown'`, `'scheduler'`, `'forced'` or
    /// `'manual'`; the column CHECK rejects anything else without a row.
    /// The label is metadata, not attestation: any caller can supply
    /// `'scheduler'`, which alone is NEVER scheduler evidence. This entry
    /// point always stores NULL `scheduler_invocation`, as do all public
    /// Store creation paths (see [`Self::create_run_with_provenance`]).
    pub fn create_run_with_trigger_kind(
        &self,
        now: &str,
        trigger_kind: &str,
    ) -> Result<i64, StoreError> {
        self.create_run_with_provenance(now, trigger_kind, None)
    }

    /// Compatibility entry point for atomically creating a labelled run.
    ///
    /// Interim fail-closed behavior: **every** `Some(_)` invocation is
    /// rejected before any write, even if canonical. Only `None` is accepted,
    /// never silently substituted for a supplied assertion. The current public
    /// split-crate API cannot authenticate a scheduler-only caller, so positive
    /// scheduler proof is unavailable until a reviewed structural boundary and
    /// operational trusted-writer acquisition exist. A caller-supplied
    /// `'scheduler'` label with NULL remains usable but never qualifies as proof.
    /// Before commit, the inserted row must retain the requested start/label,
    /// NULL invocation/finish time, `running` status and empty detail. A missing
    /// row or a trigger rewrite rejects and rolls back the transaction.
    pub fn create_run_with_provenance(
        &self,
        now: &str,
        trigger_kind: &str,
        scheduler_invocation: Option<&str>,
    ) -> Result<i64, StoreError> {
        if scheduler_invocation.is_some() {
            return Err(StoreError::Rejected(
                "public run creation cannot assert a scheduler invocation",
            ));
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "INSERT INTO ingestion_runs (started_at, trigger_kind, scheduler_invocation)
             VALUES (?1, ?2, NULL)",
            params![now, trigger_kind],
        )?;
        if changed != 1 {
            return Err(StoreError::Rejected("ingestion run was not inserted"));
        }
        let id = tx.last_insert_rowid();
        // Read persisted values after all INSERT triggers, not RETURNING's
        // pre-AFTER-trigger values or just the direct changed-row count.
        let persisted: bool = tx.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM ingestion_runs
                 WHERE id = ?1 AND started_at = ?2 AND trigger_kind = ?3
                   AND scheduler_invocation IS NULL AND finished_at IS NULL
                   AND status = 'running' AND detail = ''
             )",
            params![id, now, trigger_kind],
            |row| row.get(0),
        )?;
        if !persisted {
            return Err(StoreError::Rejected(
                "ingestion run insert postcondition failed",
            ));
        }
        tx.commit()?;
        Ok(id)
    }

    /// Finish the addressed run, preserving its start time, label and invocation.
    /// Before commit, verify those originals and the requested finish time,
    /// status and detail. A missing/rewritten row rejects and rolls back.
    pub fn finish_run(
        &self,
        id: i64,
        status: &str,
        detail: &str,
        now: &str,
    ) -> Result<(), StoreError> {
        let mut conn = self.lock()?;
        // A failed statement (e.g. an AFTER trigger with FAIL) need not
        // undo its own changes. Even successful triggers can rewrite a row.
        let tx = conn.transaction()?;
        let (started_at, trigger_kind, scheduler_invocation): (String, String, Option<String>) = tx
            .query_row(
                "SELECT started_at, trigger_kind, scheduler_invocation FROM ingestion_runs WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
        let changed = tx.execute(
            "UPDATE ingestion_runs SET finished_at = ?1, status = ?2, detail = ?3 WHERE id = ?4",
            params![now, status, detail, id],
        )?;
        if changed != 1 {
            return Err(StoreError::Rejected("ingestion run was not updated"));
        }
        let persisted: bool = tx.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM ingestion_runs
                 WHERE id = ?1 AND finished_at = ?2 AND status = ?3 AND detail = ?4
                   AND started_at = ?5 AND trigger_kind = ?6 AND scheduler_invocation IS ?7
             )",
            params![
                id,
                now,
                status,
                detail,
                started_at,
                trigger_kind,
                scheduler_invocation
            ],
            |row| row.get(0),
        )?;
        if !persisted {
            return Err(StoreError::Rejected(
                "ingestion run finish postcondition failed",
            ));
        }
        tx.commit()?;
        Ok(())
    }

    /// Start tracking one scraper inside a run.
    pub fn create_step(&self, run_id: i64, scraper: &str, now: &str) -> Result<i64, StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO ingestion_steps (run_id, scraper, started_at) VALUES (?1, ?2, ?3)",
            params![run_id, scraper, now],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Finish one scraper step (SQL execution only; no persisted-row check).
    pub fn finish_step(
        &self,
        id: i64,
        status: &str,
        items_upserted: i64,
        message: &str,
        now: &str,
    ) -> Result<(), StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE ingestion_steps
             SET finished_at = ?1, status = ?2, items_upserted = ?3, message = ?4
             WHERE id = ?5",
            params![now, status, items_upserted, message, id],
        )?;
        Ok(())
    }

    /// Append to the raw fetch log.
    pub fn log_fetch(&self, rec: &FetchRecord<'_>) -> Result<(), StoreError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO raw_fetches
             (run_id, scraper, url, status_code, content_hash, byte_len, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                rec.run_id,
                rec.scraper,
                rec.url,
                rec.status_code,
                rec.content_hash,
                rec.byte_len,
                rec.fetched_at
            ],
        )?;
        Ok(())
    }

    /// Most recent pipeline runs (newest first).
    ///
    /// Provenance is validated for exactly the rows returned (bounded
    /// by `limit`, never a whole-table scan): `trigger_kind` must be
    /// stored as TEXT, and non-NULL `scheduler_invocation` must be
    /// stored as TEXT, belong to a `'scheduler'` row, and be canonical.
    /// This also catches corruption introduced after open. Validation is
    /// of stored assertion syntax only; it does not authenticate origin.
    pub fn last_runs(&self, limit: i64) -> Result<Vec<RunRow>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, started_at, finished_at, status, detail, trigger_kind, scheduler_invocation
             FROM ingestion_runs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            // rusqlite's String/Option<String> decoders reject non-TEXT values.
            Ok(RunRow {
                id: r.get(0)?,
                started_at: r.get(1)?,
                finished_at: r.get(2)?,
                status: r.get(3)?,
                detail: r.get(4)?,
                trigger_kind: r.get(5)?,
                scheduler_invocation: r.get(6)?,
            })
        })?;
        let mut runs = Vec::new();
        for row in rows {
            let row = row?;
            if !matches!(
                row.trigger_kind.as_str(),
                "unknown" | "manual" | "forced" | "scheduler"
            ) || row.scheduler_invocation.as_deref().is_some_and(|id| {
                row.trigger_kind != "scheduler" || !is_canonical_scheduler_invocation(id)
            }) {
                return Err(StoreError::Rejected(
                    "malformed ingestion_runs provenance row",
                ));
            }
            runs.push(row);
        }
        Ok(runs)
    }

    /// Start time of the last **finished** step of a scraper — whatever its
    /// status. The scheduler needs it to carry the cadence of a handler over
    /// a restart: a stamp that advances after every run, successful or not.
    pub fn last_step_started_at(&self, scraper: &str) -> Result<Option<String>, StoreError> {
        use rusqlite::OptionalExtension as _;
        let conn = self.lock()?;
        conn.query_row(
            "SELECT started_at FROM ingestion_steps
             WHERE scraper = ?1 AND finished_at IS NOT NULL
             ORDER BY id DESC LIMIT 1",
            params![scraper],
            |r| r.get(0),
        )
        .optional()
        .map_err(StoreError::from)
    }

    /// Items recorded by the last finished, non-failed step of a scraper.
    /// Canary baseline: `None` on the very first run (nothing to compare).
    pub fn last_ok_step_items(&self, scraper: &str) -> Result<Option<i64>, StoreError> {
        use rusqlite::OptionalExtension as _;
        let conn = self.lock()?;
        conn.query_row(
            "SELECT items_upserted FROM ingestion_steps
             WHERE scraper = ?1 AND status IN ('ok', 'warning') AND finished_at IS NOT NULL
             ORDER BY id DESC LIMIT 1",
            params![scraper],
            |r| r.get(0),
        )
        .optional()
        .map_err(StoreError::from)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::{params, Connection};

    use super::{
        is_canonical_scheduler_invocation, runs_schema_shape, FetchRecord, InternalDb,
        RunsSchemaShape,
    };
    use crate::test_support::TempDbDir;

    const NOW: &str = "2026-01-01T00:00:00Z";
    const VALID_INVOCATION: &str = "0123456789abcdef0123456789abcdef";

    /// Synthetic raw assertion for schema/read/update tests only. This does
    /// not use the public creation API and authenticates no writer or tick.
    fn raw_scheduler_assertion(db: &InternalDb) -> i64 {
        let conn = db.lock().unwrap();
        conn.execute(
            "INSERT INTO ingestion_runs (started_at, trigger_kind, scheduler_invocation)
             VALUES (?1, 'scheduler', ?2)",
            params![NOW, VALID_INVOCATION],
        )
        .expect("raw canonical fixture assertion stores");
        conn.last_insert_rowid()
    }

    /// Logical contents, including stored DDL, row ids, value types/bytes
    /// and AUTOINCREMENT sequences. All fixtures use rowid tables.
    fn sqlite_snapshot(conn: &Connection) -> Vec<(String, Vec<Vec<rusqlite::types::Value>>)> {
        fn rows(conn: &Connection, sql: &str) -> Vec<Vec<rusqlite::types::Value>> {
            let mut stmt = conn.prepare(sql).expect("snapshot query prepares");
            let columns = stmt.column_count();
            stmt.query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
                .expect("snapshot query runs")
                .collect::<Result<_, _>>()
                .expect("snapshot rows decode")
        }

        let tables = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        let mut snapshot = vec![(
            "sqlite_master".to_owned(),
            rows(
                conn,
                "SELECT type, name, tbl_name, rootpage, sql FROM sqlite_master ORDER BY type, name",
            ),
        )];
        for table in tables {
            let sql = format!(
                "SELECT * FROM \"{}\" ORDER BY rowid",
                table.replace('"', "\"\"")
            );
            snapshot.push((table, rows(conn, &sql)));
        }
        snapshot
    }

    #[test]
    fn rejected_run_schema_leaves_ingestion_schema_rows_and_foreign_keys_unchanged() {
        for with_children in [false, true] {
            let dir = TempDbDir::new("rejected-pipeline-schema");
            // A minimal incompatible database must not gain even unrelated
            // domain objects when pipeline validation rejects it.
            let conn = Connection::open(dir.path().join("internal.db")).unwrap();
            conn.execute_batch(
                "PRAGMA foreign_keys=ON;
                 CREATE TABLE ingestion_runs (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     started_at TEXT NOT NULL,
                     finished_at TEXT,
                     status TEXT NOT NULL DEFAULT 'running',
                     detail TEXT NOT NULL DEFAULT '',
                     unexpected TEXT DEFAULT ''
                 );",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO ingestion_runs (id, started_at, status, detail, unexpected)
                 VALUES (41, ?1, 'ok', 'original detail', 'original extra value')",
                [NOW],
            )
            .unwrap();
            if with_children {
                conn.execute_batch(super::SCHEMA).unwrap();
                conn.execute(
                    "INSERT INTO ingestion_steps (id, run_id, scraper, started_at)
                     VALUES (51, 41, 'fixture', ?1)",
                    [NOW],
                )
                .unwrap();
                conn.execute(
                    "INSERT INTO raw_fetches (id, run_id, scraper, url, fetched_at)
                     VALUES (61, 41, 'fixture', 'https://example.test/fixture', ?1)",
                    [NOW],
                )
                .unwrap();
                conn.execute_batch("DROP INDEX idx_steps_run;").unwrap();
            }
            let before = sqlite_snapshot(&conn);
            drop(conn);

            for attempt in 1..=2 {
                assert!(matches!(
                    InternalDb::open(dir.path()),
                    Err(crate::error::StoreError::Rejected(
                        "unknown ingestion_runs schema"
                    ))
                ));
                let conn = Connection::open(dir.path().join("internal.db")).unwrap();
                assert_eq!(
                    sqlite_snapshot(&conn),
                    before,
                    "rejected open {attempt}, existing children: {with_children}"
                );
                let fk_errors: i64 = conn
                    .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
                        row.get(0)
                    })
                    .unwrap();
                assert_eq!(fk_errors, 0);
            }
        }
    }

    #[test]
    fn public_provenance_api_rejects_every_non_null_assertion_without_writing() {
        let dir = TempDbDir::new("public-provenance-fail-closed");
        let db = InternalDb::open(dir.path()).unwrap();
        let before = sqlite_snapshot(&db.lock().unwrap());
        for kind in ["scheduler", "unknown", "manual", "forced", "cron"] {
            for invocation in [
                VALID_INVOCATION,
                "ffffffffffffffffffffffffffffffff",
                "",
                "00000000000000000000000000000000",
                "malformed\0invocation",
            ] {
                assert!(
                    db.create_run_with_provenance(NOW, kind, Some(invocation))
                        .is_err(),
                    "public {kind}/{invocation:?} must not mint an assertion"
                );
                assert_eq!(sqlite_snapshot(&db.lock().unwrap()), before);
            }
        }
        assert!(db.last_runs(100).unwrap().is_empty());
        assert_eq!(
            db.create_run(NOW).unwrap(),
            1,
            "no failed call advances ids"
        );
        for kind in ["scheduler", "unknown", "manual", "forced"] {
            let id = db.create_run_with_provenance(NOW, kind, None).unwrap();
            db.finish_run(id, "ok", "untrusted caller-supplied label", NOW)
                .unwrap();
            assert_eq!(trigger_kind(&db, id), kind);
            assert_eq!(scheduler_invocation(&db, id), None);
        }
    }

    #[test]
    fn creating_a_run_requires_one_committed_insert() {
        let dir = TempDbDir::new("uncommitted-run");
        let db = InternalDb::open(dir.path()).unwrap();
        let prior = db.create_run(NOW).unwrap();
        for (when, action) in [("BEFORE", "IGNORE"), ("AFTER", "FAIL, 'fixture'")] {
            db.lock()
                .unwrap()
                .execute_batch(&format!(
                    "CREATE TRIGGER blocked {when} INSERT ON ingestion_runs
                     BEGIN SELECT RAISE({action}); END;"
                ))
                .unwrap();
            assert!(db
                .create_run_with_provenance(NOW, "scheduler", None)
                .is_err());
            let runs = db.last_runs(10).unwrap();
            assert_eq!(runs.len(), 1, "{when}");
            assert_eq!(runs[0].id, prior);
            assert_eq!(runs[0].trigger_kind, "unknown");
            assert!(runs[0].scheduler_invocation.is_none());
            db.lock()
                .unwrap()
                .execute_batch("DROP TRIGGER blocked")
                .unwrap();
        }
    }

    #[test]
    fn creating_a_run_rejects_successful_after_insert_rewrites() {
        use rusqlite::types::Value::{Integer, Text};

        for (column, replacement, expected) in [
            (
                "scheduler_invocation",
                format!("'{VALID_INVOCATION}'"),
                Text(VALID_INVOCATION.to_owned()),
            ),
            (
                "trigger_kind",
                "'manual'".to_owned(),
                Text("manual".to_owned()),
            ),
            (
                "started_at",
                "'rewritten'".to_owned(),
                Text("rewritten".to_owned()),
            ),
            (
                "finished_at",
                "'rewritten'".to_owned(),
                Text("rewritten".to_owned()),
            ),
            ("status", "'ok'".to_owned(), Text("ok".to_owned())),
            (
                "detail",
                "'injected'".to_owned(),
                Text("injected".to_owned()),
            ),
            ("id", "99".to_owned(), Integer(99)),
        ] {
            let dir = TempDbDir::new("after-insert-rewrite");
            let db = InternalDb::open(dir.path()).unwrap();
            let prior = db.create_run(NOW).unwrap();
            db.lock()
                .unwrap()
                .execute_batch(&format!(
                    "CREATE TRIGGER rewritten AFTER INSERT ON ingestion_runs
                 BEGIN UPDATE ingestion_runs SET {column} = {replacement} WHERE id = NEW.id; END;"
                ))
                .unwrap();
            drop(db);
            let db = InternalDb::open(dir.path()).expect("pre-existing triggers are not banned");
            let before = sqlite_snapshot(&db.lock().unwrap());
            {
                // Prove the fixture succeeds in SQLite and really rewrites
                // the row; SQL failure must not make the API test pass.
                let mut conn = db.lock().unwrap();
                let probe = conn.transaction().unwrap();
                assert_eq!(probe.execute(
                    "INSERT INTO ingestion_runs (started_at, trigger_kind, scheduler_invocation)
                     VALUES (?1, 'scheduler', NULL)",
                    [NOW],
                ).unwrap(), 1);
                let observed: rusqlite::types::Value = probe
                    .query_row(
                        &format!("SELECT {column} FROM ingestion_runs ORDER BY id DESC LIMIT 1"),
                        [],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(observed, expected, "fixture must rewrite {column}");
                probe.rollback().unwrap();
            }
            let result = db.create_run_with_provenance(NOW, "scheduler", None);
            assert!(
                result.is_err(),
                "successful {column} rewrite must reject: {result:?}"
            );
            assert_eq!(
                sqlite_snapshot(&db.lock().unwrap()),
                before,
                "rollback {column}, including sequences"
            );
            db.lock()
                .unwrap()
                .execute_batch("DROP TRIGGER rewritten;")
                .unwrap();
            assert_eq!(
                db.create_run(NOW).unwrap(),
                prior + 1,
                "{column} must not consume an id"
            );
        }
    }

    #[test]
    fn creating_a_run_rolls_back_a_successful_before_insert_replacement() {
        let dir = TempDbDir::new("before-insert-replacement");
        let db = InternalDb::open(dir.path()).unwrap();
        let prior = db.create_run(NOW).unwrap();
        db.lock()
            .unwrap()
            .execute_batch(&format!(
                "CREATE TRIGGER replaced BEFORE INSERT ON ingestion_runs
             WHEN NEW.trigger_kind = 'manual'
             BEGIN
                 INSERT INTO ingestion_runs (started_at, trigger_kind, scheduler_invocation)
                 VALUES (NEW.started_at, 'scheduler', '{VALID_INVOCATION}');
                 SELECT RAISE(IGNORE);
             END;"
            ))
            .unwrap();
        let before = sqlite_snapshot(&db.lock().unwrap());
        {
            // SQLite cannot assign to NEW in a BEFORE trigger. This trigger
            // inserts a changed replacement and ignores the outer insert:
            // execute still succeeds (Ok(0)), with durable effects unless
            // the enclosing transaction rejects and rolls back.
            let mut conn = db.lock().unwrap();
            let probe = conn.transaction().unwrap();
            assert_eq!(probe.execute(
                "INSERT INTO ingestion_runs (started_at, trigger_kind) VALUES (?1, 'manual')",
                [NOW],
            ).unwrap(), 0);
            let assertion: String = probe
                .query_row(
                    "SELECT scheduler_invocation FROM ingestion_runs ORDER BY id DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(assertion, VALID_INVOCATION);
            probe.rollback().unwrap();
        }
        assert!(db.create_run_with_trigger_kind(NOW, "manual").is_err());
        assert_eq!(sqlite_snapshot(&db.lock().unwrap()), before);
        db.lock()
            .unwrap()
            .execute_batch("DROP TRIGGER replaced;")
            .unwrap();
        assert_eq!(db.create_run(NOW).unwrap(), prior + 1);
    }

    #[test]
    fn run_postconditions_allow_non_mutating_audit_triggers() {
        let dir = TempDbDir::new("run-audit-triggers");
        let db = InternalDb::open(dir.path()).unwrap();
        db.lock().unwrap().execute_batch(
            "CREATE TABLE run_audit (id INTEGER PRIMARY KEY AUTOINCREMENT, event TEXT NOT NULL);
             INSERT INTO run_audit VALUES (100, 'seed');
             CREATE TRIGGER audited_before BEFORE INSERT ON ingestion_runs
             BEGIN INSERT INTO run_audit (event) VALUES ('before'); END;
             CREATE TRIGGER audited_insert AFTER INSERT ON ingestion_runs
             BEGIN INSERT INTO run_audit (event) VALUES ('insert'); END;
             CREATE TRIGGER audited_finish AFTER UPDATE OF finished_at ON ingestion_runs
             BEGIN INSERT INTO run_audit (event) VALUES ('finish'); END;"
        ).unwrap();
        drop(db);
        let db = InternalDb::open(dir.path()).expect("audit triggers may pre-exist open");
        let id = db.create_run_with_trigger_kind(NOW, "scheduler").unwrap();
        assert_eq!(
            id, 1,
            "audit inserts must not substitute their ids for the run id"
        );
        db.finish_run(id, "ok", "requested", NOW).unwrap();
        let run = db.last_runs(1).unwrap().remove(0);
        assert_eq!(run.id, id);
        assert_eq!(run.started_at, NOW);
        assert_eq!(run.trigger_kind, "scheduler");
        assert_eq!(run.scheduler_invocation, None);
        assert_eq!(run.finished_at.as_deref(), Some(NOW));
        assert_eq!(run.status, "ok");
        assert_eq!(run.detail, "requested");
        let events = db
            .lock()
            .unwrap()
            .prepare("SELECT event FROM run_audit ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(events, ["seed", "before", "insert", "finish"]);
    }

    #[test]
    fn finishing_a_missing_run_is_an_error() {
        let dir = TempDbDir::new("missing-run");
        let db = InternalDb::open(dir.path()).unwrap();
        assert!(db.finish_run(1, "ok", "not recorded", NOW).is_err());
        assert!(db.last_runs(1).unwrap().is_empty());
    }

    #[test]
    fn failed_finish_rolls_back_even_after_the_update() {
        let dir = TempDbDir::new("failed-finish");
        let db = InternalDb::open(dir.path()).unwrap();
        let id = raw_scheduler_assertion(&db);
        db.lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER blocked AFTER UPDATE OF finished_at ON ingestion_runs
                 BEGIN SELECT RAISE(FAIL, 'fixture'); END;",
            )
            .unwrap();
        assert!(db.finish_run(id, "ok", "not committed", NOW).is_err());
        let run = db.last_runs(1).unwrap().remove(0);
        assert_eq!(run.id, id);
        assert_eq!(run.status, "running");
        assert!(run.finished_at.is_none());
        assert!(run.detail.is_empty());
        assert_eq!(run.scheduler_invocation.as_deref(), Some(VALID_INVOCATION));
    }

    #[test]
    fn finishing_a_run_rejects_successful_update_rewrites() {
        use rusqlite::types::Value::{Integer, Null, Text};

        const FINISHED: &str = "2026-01-01T00:01:00Z";
        for (asserted, column, replacement, expected) in [
            (
                false,
                "scheduler_invocation",
                format!("'{VALID_INVOCATION}'"),
                Text(VALID_INVOCATION.to_owned()),
            ),
            (true, "scheduler_invocation", "NULL".to_owned(), Null),
            (
                true,
                "scheduler_invocation",
                "'ffffffffffffffffffffffffffffffff'".to_owned(),
                Text("ffffffffffffffffffffffffffffffff".to_owned()),
            ),
            (
                false,
                "trigger_kind",
                "'manual'".to_owned(),
                Text("manual".to_owned()),
            ),
            (
                false,
                "started_at",
                "'rewritten'".to_owned(),
                Text("rewritten".to_owned()),
            ),
            (
                false,
                "finished_at",
                "'rewritten'".to_owned(),
                Text("rewritten".to_owned()),
            ),
            (
                false,
                "status",
                "'failed'".to_owned(),
                Text("failed".to_owned()),
            ),
            (
                false,
                "detail",
                "'injected'".to_owned(),
                Text("injected".to_owned()),
            ),
            (false, "id", "99".to_owned(), Integer(99)),
        ] {
            let dir = TempDbDir::new("after-update-rewrite");
            let db = InternalDb::open(dir.path()).unwrap();
            let id = if asserted {
                raw_scheduler_assertion(&db)
            } else {
                db.create_run_with_trigger_kind(NOW, "scheduler").unwrap()
            };
            db.lock()
                .unwrap()
                .execute_batch(&format!(
                    "CREATE TRIGGER rewritten AFTER UPDATE OF finished_at ON ingestion_runs
                 WHEN NEW.finished_at = '{FINISHED}'
                 BEGIN UPDATE ingestion_runs SET {column} = {replacement} WHERE id = NEW.id; END;"
                ))
                .unwrap();
            let before = sqlite_snapshot(&db.lock().unwrap());
            {
                let mut conn = db.lock().unwrap();
                let probe = conn.transaction().unwrap();
                assert_eq!(probe.execute(
                    "UPDATE ingestion_runs SET finished_at = ?1, status = 'ok', detail = 'requested' WHERE id = ?2",
                    params![FINISHED, id],
                ).unwrap(), 1);
                let observed: rusqlite::types::Value = probe
                    .query_row(
                        &format!("SELECT {column} FROM ingestion_runs ORDER BY id DESC LIMIT 1"),
                        [],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(
                    observed, expected,
                    "fixture must rewrite {column}, asserted: {asserted}"
                );
                probe.rollback().unwrap();
            }
            let result = db.finish_run(id, "ok", "requested", FINISHED);
            assert!(
                result.is_err(),
                "successful {column} rewrite must reject, asserted: {asserted}: {result:?}"
            );
            assert_eq!(
                sqlite_snapshot(&db.lock().unwrap()),
                before,
                "rollback {column}, asserted: {asserted}"
            );
            db.lock()
                .unwrap()
                .execute_batch("DROP TRIGGER rewritten;")
                .unwrap();
            db.finish_run(id, "ok", "requested", FINISHED).unwrap();
            let run = db.last_runs(1).unwrap().remove(0);
            assert_eq!(run.id, id);
            assert_eq!(run.started_at, NOW);
            assert_eq!(run.finished_at.as_deref(), Some(FINISHED));
            assert_eq!(run.status, "ok");
            assert_eq!(run.detail, "requested");
            assert_eq!(run.trigger_kind, "scheduler");
            assert_eq!(
                run.scheduler_invocation.as_deref(),
                asserted.then_some(VALID_INVOCATION)
            );
        }
    }

    fn trigger_kind(db: &InternalDb, run_id: i64) -> String {
        db.last_runs(100)
            .expect("runs readable")
            .into_iter()
            .find(|run| run.id == run_id)
            .expect("run present")
            .trigger_kind
    }

    fn scheduler_invocation(db: &InternalDb, run_id: i64) -> Option<String> {
        db.last_runs(100)
            .expect("runs readable")
            .into_iter()
            .find(|run| run.id == run_id)
            .expect("run present")
            .scheduler_invocation
    }

    /// A database written by the pre-`trigger_kind` schema, including a
    /// finished step and a raw fetch that reference a legacy run.
    fn legacy_db(name: &str) -> TempDbDir {
        let dir = TempDbDir::new(name);
        let conn = Connection::open(dir.path().join("internal.db")).expect("legacy db opens");
        conn.execute_batch(
            "PRAGMA foreign_keys=ON;
             CREATE TABLE ingestion_runs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 finished_at TEXT,
                 status TEXT NOT NULL DEFAULT 'running',
                 detail TEXT NOT NULL DEFAULT ''
             );
             CREATE TABLE ingestion_steps (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 run_id INTEGER NOT NULL REFERENCES ingestion_runs(id) ON DELETE CASCADE,
                 scraper TEXT NOT NULL,
                 status TEXT NOT NULL DEFAULT 'running',
                 items_upserted INTEGER NOT NULL DEFAULT 0,
                 message TEXT NOT NULL DEFAULT '',
                 started_at TEXT NOT NULL,
                 finished_at TEXT
             );
             CREATE TABLE raw_fetches (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 run_id INTEGER NOT NULL REFERENCES ingestion_runs(id) ON DELETE CASCADE,
                 scraper TEXT NOT NULL,
                 url TEXT NOT NULL,
                 status_code INTEGER NOT NULL DEFAULT 0,
                 content_hash TEXT NOT NULL DEFAULT '',
                 byte_len INTEGER NOT NULL DEFAULT 0,
                 fetched_at TEXT NOT NULL
             );
             CREATE INDEX idx_steps_run ON ingestion_steps(run_id);",
        )
        .expect("legacy schema applies");
        conn.execute(
            "INSERT INTO ingestion_runs (id, started_at, finished_at, status, detail)
             VALUES (10, ?1, ?1, 'ok', 'legacy ok detail')",
            [NOW],
        )
        .expect("legacy ok run");
        conn.execute(
            "INSERT INTO ingestion_runs (id, started_at, finished_at, status, detail)
             VALUES (11, ?1, ?1, 'partial', 'legacy partial detail')",
            [NOW],
        )
        .expect("legacy partial run");
        conn.execute(
            "INSERT INTO ingestion_steps
                 (run_id, scraper, status, items_upserted, started_at, finished_at)
             VALUES (10, 'legacy-scraper', 'ok', 3, ?1, ?1)",
            [NOW],
        )
        .expect("legacy step");
        conn.execute(
            "INSERT INTO raw_fetches (run_id, scraper, url, fetched_at)
             VALUES (10, 'legacy-scraper', 'https://example.test/x', ?1)",
            [NOW],
        )
        .expect("legacy fetch");
        dir
    }

    #[test]
    fn late_domain_schema_failure_rolls_back_pipeline_and_all_domain_ddl() {
        for (conflict, expected_error) in [
            (
                "CREATE INDEX feedback ON schema_guard(payload);",
                "index named feedback",
            ),
            (
                "CREATE VIEW data_feedback AS SELECT payload FROM schema_guard;",
                "use DROP VIEW to delete view data_feedback",
            ),
        ] {
            let dir = legacy_db("late-domain-schema-failure");
            let conn = Connection::open(dir.path().join("internal.db")).unwrap();
            conn.execute_batch(
                "CREATE TABLE schema_guard (id INTEGER PRIMARY KEY, payload BLOB NOT NULL);
                 INSERT INTO schema_guard VALUES (7, X'0001FF');
                 DROP INDEX idx_steps_run;",
            )
            .unwrap();
            conn.execute_batch(conflict).unwrap();
            assert_eq!(
                runs_schema_shape(&super::stored_runs_sql(&conn).unwrap()),
                Some(RunsSchemaShape::Legacy)
            );
            let before = sqlite_snapshot(&conn);
            drop(conn);

            for attempt in 1..=2 {
                let error = InternalDb::open(dir.path())
                    .err()
                    .expect("late sharing DDL must fail");
                assert!(matches!(&error, crate::error::StoreError::Db(_)), "{error}");
                assert!(
                    error.to_string().contains(expected_error),
                    "must fail in sharing, not earlier: {error}"
                );
                eprintln!("late sharing failure {attempt}: {error}");
                let conn = Connection::open(dir.path().join("internal.db")).unwrap();
                assert_eq!(
                    sqlite_snapshot(&conn),
                    before,
                    "late DDL failure {attempt}: {expected_error}"
                );
                assert!(
                    !dir.path().join("username-hmac.key").exists(),
                    "privacy key loading must follow schema commit"
                );
            }
        }
    }

    #[test]
    fn known_run_schemas_preserve_rows_foreign_keys_ids_and_reopen_idempotently() {
        for shape in [
            RunsSchemaShape::Legacy,
            RunsSchemaShape::TriggerOnly,
            RunsSchemaShape::Final,
        ] {
            let dir = legacy_db("known-pipeline-shape");
            let conn = Connection::open(dir.path().join("internal.db")).unwrap();
            if shape != RunsSchemaShape::Legacy {
                conn.execute_batch(&format!(
                    "ALTER TABLE ingestion_runs ADD COLUMN {};\n\
                     UPDATE ingestion_runs SET trigger_kind =\n\
                     CASE WHEN id = 10 THEN 'scheduler' ELSE 'manual' END;",
                    super::TRIGGER_KIND_COLUMN_DEF
                ))
                .unwrap();
            }
            if shape == RunsSchemaShape::Final {
                conn.execute_batch(&format!(
                    "ALTER TABLE ingestion_runs ADD COLUMN {};",
                    super::SCHEDULER_INVOCATION_COLUMN_DEF
                ))
                .unwrap();
                conn.execute(
                    "UPDATE ingestion_runs SET scheduler_invocation = ?1 WHERE id = 10",
                    [VALID_INVOCATION],
                )
                .expect("raw canonical fixture assertion is not authenticated evidence");
            }
            assert_eq!(
                runs_schema_shape(&super::stored_runs_sql(&conn).unwrap()),
                Some(shape)
            );
            let before = sqlite_snapshot(&conn);
            drop(conn);

            let db = InternalDb::open(dir.path()).expect("known schema opens");
            let after = sqlite_snapshot(&db.lock().unwrap());
            // Every old column, dependent row and AUTOINCREMENT sequence
            // survives. Only missing run columns may have been appended.
            for (table, old_rows) in before.iter().filter(|(table, _)| table != "sqlite_master") {
                let new_rows = &after.iter().find(|(name, _)| name == table).unwrap().1;
                assert_eq!(new_rows.len(), old_rows.len(), "{shape:?}/{table}");
                for (old, new) in old_rows.iter().zip(new_rows) {
                    assert_eq!(&new[..old.len()], old.as_slice(), "{shape:?}/{table}");
                }
            }
            for definition in &before[0].1 {
                if definition[2] != rusqlite::types::Value::Text("ingestion_runs".to_owned()) {
                    assert!(
                        after[0].1.contains(definition),
                        "dependent DDL/FKs: {shape:?}"
                    );
                }
            }
            for run in db.last_runs(10).unwrap() {
                let expected_kind = if shape == RunsSchemaShape::Legacy {
                    "unknown"
                } else if run.id == 10 {
                    "scheduler"
                } else {
                    "manual"
                };
                assert_eq!(run.trigger_kind, expected_kind);
                assert_eq!(
                    run.scheduler_invocation.as_deref(),
                    (shape == RunsSchemaShape::Final && run.id == 10).then_some(VALID_INVOCATION)
                );
            }
            assert!(db.create_step(999, "orphan", NOW).is_err());
            drop(db);
            let reopened = InternalDb::open(dir.path()).expect("known schema reopens");
            assert_eq!(
                sqlite_snapshot(&reopened.lock().unwrap()),
                after,
                "{shape:?}"
            );
            assert_eq!(
                reopened.create_run(NOW).unwrap(),
                12,
                "original run sequence survives"
            );
        }
    }

    #[test]
    fn legacy_runs_gain_unknown_trigger_without_guessing_and_keep_foreign_keys() {
        let dir = legacy_db("trigger-legacy");
        let db = InternalDb::open(dir.path()).expect("legacy db upgrades");

        // Neither an 'ok' nor a 'partial' legacy row may be relabelled:
        // their origin was never recorded, so both stay 'unknown'.
        let runs = db.last_runs(10).expect("runs readable");
        assert_eq!(
            runs.iter().map(|run| run.id).collect::<Vec<_>>(),
            vec![11, 10]
        );
        assert_eq!(
            runs.iter()
                .map(|run| run.trigger_kind.as_str())
                .collect::<Vec<_>>(),
            vec!["unknown", "unknown"]
        );
        assert_eq!(runs[0].status, "partial");
        assert_eq!(runs[1].status, "ok");
        // No evidence is backfilled onto rows that predates the column.
        assert_eq!(runs[0].scheduler_invocation, None);
        assert_eq!(runs[1].scheduler_invocation, None);

        // Dependent rows and both foreign keys survive the upgrade, and
        // new dependents can still attach to a legacy run.
        assert_eq!(
            db.last_step_started_at("legacy-scraper")
                .expect("step read"),
            Some(NOW.to_owned())
        );
        assert_eq!(
            db.last_ok_step_items("legacy-scraper").expect("step read"),
            Some(3)
        );
        let step = db
            .create_step(10, "after-upgrade", NOW)
            .expect("step attaches to legacy run");
        assert!(step > 0);
        db.log_fetch(&FetchRecord {
            run_id: 10,
            scraper: "after-upgrade",
            url: "https://example.test/y",
            status_code: 200,
            content_hash: "hash",
            byte_len: 1,
            fetched_at: NOW,
        })
        .expect("fetch attaches to legacy run");
        assert!(
            db.create_step(999, "orphan", NOW).is_err(),
            "foreign keys stay enforced after the upgrade"
        );
        {
            let conn = db.lock().expect("db lock");
            let fk_errors: i64 = conn
                .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
                    r.get(0)
                })
                .expect("fk check");
            assert_eq!(fk_errors, 0);
            let columns: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('ingestion_runs')
                     WHERE name = 'trigger_kind'",
                    [],
                    |r| r.get(0),
                )
                .expect("column count");
            assert_eq!(columns, 1);
            let sql: String = conn
                .query_row(
                    "SELECT sql FROM sqlite_master
                     WHERE type = 'table' AND name = 'ingestion_runs'",
                    [],
                    |r| r.get(0),
                )
                .expect("table sql");
            // The upgraded table is token-identical to the complete
            // final project definition — no substring proof.
            assert_eq!(
                runs_schema_shape(&sql),
                Some(RunsSchemaShape::Final),
                "upgraded schema: {sql}"
            );
            // The evidence column itself defaults to NULL (no positive
            // default) and is nullable TEXT.
            let (type_name, notnull, default): (String, i64, Option<String>) = conn
                .query_row(
                    "SELECT type, \"notnull\", dflt_value
                     FROM pragma_table_info('ingestion_runs')
                     WHERE name = 'scheduler_invocation'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .expect("invocation column info");
            assert_eq!(type_name, "TEXT");
            assert_eq!(notnull, 0);
            assert_eq!(default.as_deref(), Some("NULL"));
        }
        drop(db);

        // Reopening must be a no-op migration, not a duplicate-column error.
        let reopened = InternalDb::open(dir.path()).expect("legacy db reopens");
        assert_eq!(trigger_kind(&reopened, 10), "unknown");
        assert_eq!(trigger_kind(&reopened, 11), "unknown");
        assert_eq!(scheduler_invocation(&reopened, 10), None);
        assert_eq!(scheduler_invocation(&reopened, 11), None);
        assert_eq!(
            reopened
                .last_step_started_at("legacy-scraper")
                .expect("step read after reopen"),
            Some(NOW.to_owned())
        );
    }

    #[test]
    fn trigger_kind_is_atomic_checked_and_survives_reopen_and_finish() {
        let dir = TempDbDir::new("trigger-fresh");
        let db = InternalDb::open(dir.path()).expect("fresh db opens");

        let unknown = db.create_run(NOW).expect("probe run");
        let manual = db
            .create_run_with_trigger_kind(NOW, "manual")
            .expect("manual run");
        let scheduler = db
            .create_run_with_trigger_kind(NOW, "scheduler")
            .expect("scheduler run");
        let forced = db
            .create_run_with_trigger_kind(NOW, "forced")
            .expect("forced run");
        // The compatibility entry point can label a row 'scheduler' but
        // can never mint positive invocation evidence.
        // Existing/raw canonical assertions remain readable, but are not
        // authenticated scheduler evidence.
        let asserted_scheduler = raw_scheduler_assertion(&db);
        // A bare insert relying on column defaults is unknown/NULL.
        let defaulted = {
            let conn = db.lock().expect("db lock");
            conn.execute(
                "INSERT INTO ingestion_runs (started_at) VALUES (?1)",
                params![NOW],
            )
            .expect("defaulted run");
            conn.last_insert_rowid()
        };

        // Identical status/detail for every origin: finishing a run must
        // never rewrite (or appear to infer) its provenance.
        for id in [
            unknown,
            manual,
            scheduler,
            forced,
            asserted_scheduler,
            defaulted,
        ] {
            db.finish_run(id, "ok", "identical detail", NOW)
                .expect("run finishes");
        }

        assert_eq!(trigger_kind(&db, unknown), "unknown");
        assert_eq!(trigger_kind(&db, manual), "manual");
        assert_eq!(trigger_kind(&db, scheduler), "scheduler");
        assert_eq!(trigger_kind(&db, forced), "forced");
        assert_eq!(trigger_kind(&db, asserted_scheduler), "scheduler");
        assert_eq!(trigger_kind(&db, defaulted), "unknown");
        assert_eq!(scheduler_invocation(&db, unknown), None);
        assert_eq!(scheduler_invocation(&db, manual), None);
        assert_eq!(scheduler_invocation(&db, scheduler), None);
        assert_eq!(scheduler_invocation(&db, forced), None);
        assert_eq!(
            scheduler_invocation(&db, asserted_scheduler).as_deref(),
            Some(VALID_INVOCATION)
        );
        assert_eq!(scheduler_invocation(&db, defaulted), None);

        let count_before = db.last_runs(100).expect("runs readable").len();
        assert!(db.create_run_with_trigger_kind(NOW, "cron").is_err());
        assert!(db.create_run_with_trigger_kind(NOW, "").is_err());
        assert_eq!(
            db.last_runs(100).expect("runs readable").len(),
            count_before,
            "a rejected trigger creates no partial row"
        );
        {
            let conn = db.lock().expect("db lock");
            assert!(conn
                .execute(
                    "INSERT INTO ingestion_runs (started_at, trigger_kind)
                     VALUES (?1, NULL)",
                    params![NOW],
                )
                .is_err());
        }
        drop(db);

        let reopened = InternalDb::open(dir.path()).expect("fresh db reopens");
        assert_eq!(trigger_kind(&reopened, unknown), "unknown");
        assert_eq!(trigger_kind(&reopened, manual), "manual");
        assert_eq!(trigger_kind(&reopened, scheduler), "scheduler");
        assert_eq!(trigger_kind(&reopened, forced), "forced");
        assert_eq!(scheduler_invocation(&reopened, scheduler), None);
        assert_eq!(
            scheduler_invocation(&reopened, asserted_scheduler).as_deref(),
            Some(VALID_INVOCATION)
        );
    }

    #[test]
    fn canonical_invocation_ids_are_32_lowercase_nonzero_hex() {
        assert!(is_canonical_scheduler_invocation(VALID_INVOCATION));
        assert!(is_canonical_scheduler_invocation(
            "ffffffffffffffffffffffffffffffff"
        ));
        for invalid in [
            String::new(),
            "0".repeat(32),
            VALID_INVOCATION.to_uppercase(),
            VALID_INVOCATION[..31].to_owned(),
            "0123456789abcdef0123456789abcdef0".to_owned(),
            "gggggggggggggggggggggggggggggggg".to_owned(),
            " 0123456789abcdef0123456789abcdef".to_owned(),
            "0123456789abcdef0123456789abcde ".to_owned(),
            "0123456789abcdef-123456789abcdef".to_owned(),
        ] {
            assert!(
                !is_canonical_scheduler_invocation(&invalid),
                "must reject {invalid:?}"
            );
        }
    }

    #[test]
    fn raw_invocation_assertions_require_scheduler_trigger_and_canonical_id() {
        let dir = TempDbDir::new("invocation-marker");
        let db = InternalDb::open(dir.path()).expect("fresh db opens");

        let asserted = raw_scheduler_assertion(&db);
        db.finish_run(asserted, "ok", "identical detail", NOW)
            .expect("run finishes");
        assert_eq!(
            scheduler_invocation(&db, asserted).as_deref(),
            Some(VALID_INVOCATION),
            "finish_run never rewrites provenance"
        );
        let count_before = db.last_runs(100).expect("runs readable").len();

        // A positive marker on any non-scheduler trigger is rejected.
        for kind in ["unknown", "manual", "forced"] {
            assert!(
                db.create_run_with_provenance(NOW, kind, Some(VALID_INVOCATION))
                    .is_err(),
                "non-scheduler {kind} must not carry an invocation"
            );
        }
        // Non-canonical IDs are rejected even for the scheduler.
        for invalid in [
            "".to_owned(),
            "0".repeat(32),
            VALID_INVOCATION.to_uppercase(),
            VALID_INVOCATION[..31].to_owned(),
            format!("{VALID_INVOCATION}0"),
            "g".repeat(32),
        ] {
            assert!(
                db.create_run_with_provenance(NOW, "scheduler", Some(&invalid))
                    .is_err(),
                "public API must reject the supplied assertion {invalid:?}"
            );
            // Public Some(_) rejection is intentionally stricter than the
            // raw storage syntax rule; exercise that CHECK independently.
            assert!(db.lock().unwrap().execute(
                "INSERT INTO ingestion_runs (started_at, trigger_kind, scheduler_invocation)
                 VALUES (?1, 'scheduler', ?2)",
                params![NOW, invalid.as_str()],
            ).is_err(), "raw CHECK must reject {invalid:?}");
        }
        assert_eq!(
            db.last_runs(100).expect("runs readable").len(),
            count_before,
            "rejected provenance creates no partial row"
        );

        // The raw storage CHECK validates syntax, independently of the
        // stricter public Some(_) ban. Neither rule authenticates a writer.
        {
            let conn = db.lock().expect("db lock");
            for kind in ["unknown", "manual", "forced"] {
                assert!(
                    conn.execute(
                        "INSERT INTO ingestion_runs
                             (started_at, trigger_kind, scheduler_invocation)
                         VALUES (?1, ?2, ?3)",
                        params![NOW, kind, VALID_INVOCATION],
                    )
                    .is_err(),
                    "raw SQL: {kind} with an invocation"
                );
            }
            assert!(conn
                .execute(
                    "INSERT INTO ingestion_runs
                         (started_at, trigger_kind, scheduler_invocation)
                     VALUES (?1, 'scheduler', ?2)",
                    params![NOW, "0".repeat(32)],
                )
                .is_err());
            // Canonical *bytes* are not enough: typeof must be TEXT.
            // The TEXT column affinity does not convert BLOBs, so the
            // typeof arm of the CHECK rejects this.
            assert!(
                conn.execute(
                    "INSERT INTO ingestion_runs
                         (started_at, trigger_kind, scheduler_invocation)
                     VALUES (?1, 'scheduler', ?2)",
                    params![NOW, VALID_INVOCATION.as_bytes()],
                )
                .is_err(),
                "BLOB invocation must not pass as canonical TEXT"
            );
            // Character length is not byte length: 31 ASCII chars plus
            // one two-byte char is 32 characters / 33 bytes, and 16
            // two-byte chars are 32 bytes / 16 characters. Neither is
            // 32 ASCII bytes (and both fail the hex pattern too).
            let multibyte_tail = format!("{}é", &VALID_INVOCATION[..31]);
            assert!(conn
                .execute(
                    "INSERT INTO ingestion_runs
                         (started_at, trigger_kind, scheduler_invocation)
                     VALUES (?1, 'scheduler', ?2)",
                    params![NOW, multibyte_tail.as_str()],
                )
                .is_err());
            let wide = "é".repeat(16);
            assert!(conn
                .execute(
                    "INSERT INTO ingestion_runs
                         (started_at, trigger_kind, scheduler_invocation)
                     VALUES (?1, 'scheduler', ?2)",
                    params![NOW, wide.as_str()],
                )
                .is_err());
            conn.execute(
                "INSERT INTO ingestion_runs
                     (started_at, trigger_kind, scheduler_invocation)
                 VALUES (?1, 'scheduler', NULL)",
                params![NOW],
            )
            .expect("scheduler with NULL evidence stays allowed");
        }
    }

    /// A database whose `ingestion_runs` already carries `extra_column`
    /// next to the pre-provenance base columns.
    fn db_with_extra_run_column(name: &str, extra_column: &str) -> TempDbDir {
        let dir = TempDbDir::new(name);
        let conn = Connection::open(dir.path().join("internal.db")).expect("db opens");
        conn.execute_batch(&format!(
            "CREATE TABLE ingestion_runs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at TEXT NOT NULL,
                 finished_at TEXT,
                 status TEXT NOT NULL DEFAULT 'running',
                 detail TEXT NOT NULL DEFAULT '',
                 {extra_column}
             );
             INSERT INTO ingestion_runs (started_at, finished_at, status, detail)
             VALUES ('{NOW}', '{NOW}', 'ok', 'pre-existing row');"
        ))
        .expect("pre-existing schema applies");
        dir
    }

    #[test]
    fn incompatible_preexisting_provenance_columns_are_rejected() {
        let cases: Vec<(&str, String)> = vec![
            // Positive default would mint evidence on future rows.
            (
                "inv-positive-default",
                format!("scheduler_invocation TEXT DEFAULT '{VALID_INVOCATION}'"),
            ),
            // NOT NULL cannot represent "no evidence".
            (
                "inv-notnull-positive",
                format!(
                    "scheduler_invocation TEXT NOT NULL DEFAULT '{VALID_INVOCATION}'"
                ),
            ),
            (
                "inv-wrong-type",
                "scheduler_invocation INTEGER DEFAULT NULL".to_owned(),
            ),
            // Nullable TEXT with NULL default but no CHECK does not
            // guarantee "non-NULL requires a scheduler trigger".
            ("inv-no-check", "scheduler_invocation TEXT DEFAULT NULL".to_owned()),
            // A 'scheduler' trigger default would label new rows forged.
            (
                "trigger-positive-default",
                "trigger_kind TEXT NOT NULL DEFAULT 'scheduler' \
                 CHECK (trigger_kind IN ('unknown', 'scheduler', 'forced', 'manual'))"
                    .to_owned(),
            ),
            (
                "trigger-wrong-type",
                "trigger_kind INTEGER NOT NULL DEFAULT 'unknown' \
                 CHECK (trigger_kind IN ('unknown', 'scheduler', 'forced', 'manual'))"
                    .to_owned(),
            ),
            // A weakened invocation CHECK (scheduler-only, no
            // typeof/byte-length/pattern/nonzero) is not the known
            // final definition, however many familiar words it keeps.
            (
                "inv-weakened-check",
                format!(
                    "{}, scheduler_invocation TEXT DEFAULT NULL \
                     CHECK (scheduler_invocation IS NULL OR trigger_kind = 'scheduler')",
                    super::TRIGGER_KIND_COLUMN_DEF
                ),
            ),
            // The complete final definition plus an extra column whose
            // literal even quotes the required fragments: substring
            // presence over the whole DDL would pass this; exact
            // whole-definition matching must not.
            (
                "final-plus-extra-column",
                format!(
                    "{}, {}, extra_col TEXT DEFAULT 'typeof(scheduler_invocation) length(scheduler_invocation)=32'",
                    super::TRIGGER_KIND_COLUMN_DEF,
                    super::SCHEDULER_INVOCATION_COLUMN_DEF
                ),
            ),
        ];
        for (name, extra_column) in &cases {
            let dir = db_with_extra_run_column(name, extra_column);
            assert!(
                InternalDb::open(dir.path()).is_err(),
                "incompatible pre-existing column must be rejected: {name}"
            );
        }
    }

    #[test]
    fn opening_exact_final_schema_rejects_malformed_stored_provenance_without_changes() {
        use rusqlite::types::Value::{Blob, Null, Text};

        let scheduler = Text("scheduler".to_owned());
        let canonical = Text(VALID_INVOCATION.to_owned());
        let cases = [
            (
                "blob-id",
                scheduler.clone(),
                Blob(VALID_INVOCATION.as_bytes().to_vec()),
            ),
            (
                "nul-in-id",
                scheduler.clone(),
                Text(format!("{}\0f", &VALID_INVOCATION[..30])),
            ),
            (
                "nul-after-id",
                scheduler.clone(),
                Text(format!("{VALID_INVOCATION}\0")),
            ),
            ("empty-id", scheduler.clone(), Text(String::new())),
            ("zero-id", scheduler.clone(), Text("0".repeat(32))),
            (
                "uppercase-id",
                scheduler.clone(),
                Text(VALID_INVOCATION.to_uppercase()),
            ),
            (
                "short-id",
                scheduler.clone(),
                Text(VALID_INVOCATION[..31].to_owned()),
            ),
            (
                "long-id",
                scheduler.clone(),
                Text(format!("{VALID_INVOCATION}0")),
            ),
            ("non-hex-id", scheduler.clone(), Text("g".repeat(32))),
            ("multibyte-id", scheduler, Text("é".repeat(16))),
            ("manual-id", Text("manual".to_owned()), canonical.clone()),
            ("forced-id", Text("forced".to_owned()), canonical.clone()),
            ("unknown-id", Text("unknown".to_owned()), canonical),
            ("invalid-trigger", Text("cron".to_owned()), Null),
            ("blob-trigger", Blob(b"scheduler".to_vec()), Null),
            ("nul-trigger", Text("scheduler\0".to_owned()), Null),
        ];
        for (name, trigger, invocation) in cases {
            let dir = TempDbDir::new(name);
            drop(InternalDb::open(dir.path()).expect("fresh fixture opens"));
            let conn = Connection::open(dir.path().join("internal.db")).unwrap();
            // Synthetic historical corruption only. Keep the exact final
            // DDL but bypass its CHECKs while seeding one malformed row.
            conn.execute_batch(
                "PRAGMA foreign_keys=ON;
                 PRAGMA ignore_check_constraints=ON;
                 DROP INDEX idx_steps_run;",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO ingestion_runs (id, started_at, trigger_kind, scheduler_invocation)
                 VALUES (41, ?1, ?2, ?3)",
                params![NOW, trigger, invocation],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO ingestion_steps (id, run_id, scraper, started_at)
                 VALUES (51, 41, 'fixture', ?1)",
                [NOW],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO raw_fetches (id, run_id, scraper, url, fetched_at)
                 VALUES (61, 41, 'fixture', 'https://example.test/fixture', ?1)",
                [NOW],
            )
            .unwrap();
            conn.execute_batch("PRAGMA ignore_check_constraints=OFF;")
                .unwrap();
            // Valid newer rows must not hide an older corrupt assertion.
            // Preserve a historical NULL alongside a canonical raw assertion;
            // neither form authenticates the writer or a scheduler tick.
            conn.execute(
                "INSERT INTO ingestion_runs (id, started_at, trigger_kind)
                 VALUES (42, ?1, 'scheduler')",
                [NOW],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO ingestion_runs (id, started_at, trigger_kind, scheduler_invocation)
                 VALUES (43, ?1, 'scheduler', ?2)",
                params![NOW, VALID_INVOCATION],
            )
            .unwrap();
            assert_eq!(
                runs_schema_shape(&super::stored_runs_sql(&conn).unwrap()),
                Some(RunsSchemaShape::Final)
            );
            let before = sqlite_snapshot(&conn);
            drop(conn);

            for attempt in 1..=2 {
                assert!(
                    matches!(
                        InternalDb::open(dir.path()),
                        Err(crate::error::StoreError::Rejected(
                            "malformed ingestion_runs provenance row"
                        ))
                    ),
                    "open {attempt} must reject {name}"
                );
                let conn = Connection::open(dir.path().join("internal.db")).unwrap();
                assert_eq!(sqlite_snapshot(&conn), before, "rejected {name}");
            }
        }
    }

    #[test]
    fn provenance_rows_with_non_text_invocation_are_rejected_on_read() {
        // Synthetic corruption introduced after open: bypassed CHECKs can
        // store a BLOB despite exact final DDL. The already-open handle must
        // independently reject it at read; even a canonical raw assertion
        // would authenticate neither its writer nor a scheduler tick.
        let dir = TempDbDir::new("invocation-blob-row");
        let db = InternalDb::open(dir.path()).expect("fresh db opens");
        let asserted = raw_scheduler_assertion(&db);
        assert_eq!(
            scheduler_invocation(&db, asserted).as_deref(),
            Some(VALID_INVOCATION)
        );
        {
            let conn = db.lock().expect("db lock");
            conn.execute("PRAGMA ignore_check_constraints=ON", [])
                .expect("bypass on");
            conn.execute(
                "INSERT INTO ingestion_runs
                     (started_at, trigger_kind, scheduler_invocation)
                 VALUES (?1, 'scheduler', ?2)",
                params![NOW, VALID_INVOCATION.as_bytes()],
            )
            .expect("blob row stored under bypassed CHECK");
            conn.execute("PRAGMA ignore_check_constraints=OFF", [])
                .expect("bypass off");
            let blobs: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM ingestion_runs
                     WHERE typeof(scheduler_invocation) = 'blob'",
                    [],
                    |r| r.get(0),
                )
                .expect("blob count");
            assert_eq!(blobs, 1, "fixture really stored a BLOB invocation");
        }
        assert!(
            db.last_runs(10).is_err(),
            "BLOB-typed invocation assertions must not be surfaced"
        );
    }

    #[test]
    fn trigger_kind_only_db_gains_null_scheduler_invocation() {
        // A database written by the trigger_kind-only schema keeps its
        // recorded provenance and gains NULL invocation evidence.
        let dir = db_with_extra_run_column(
            "trigger-only",
            "trigger_kind TEXT NOT NULL DEFAULT 'unknown' \
             CHECK (trigger_kind IN ('unknown', 'scheduler', 'forced', 'manual'))",
        );
        let db = InternalDb::open(dir.path()).expect("trigger-only db upgrades");
        let runs = db.last_runs(10).expect("runs readable");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].trigger_kind, "unknown");
        assert_eq!(runs[0].scheduler_invocation, None);
    }
}
