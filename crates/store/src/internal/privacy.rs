//! Pseudonymous accounts, login-preserving migration and retryable WAL erasure.

use std::io::{Read, Write};
use std::path::Path;

use rusqlite::{params, Connection, Transaction, TransactionBehavior};

use crate::error::StoreError;

pub(super) fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
        params![table, column],
        |r| r.get(0),
    )?)
}

/// Never silently replace a lost key for an already-pseudonymized database.
pub(super) fn load_key(conn: &Connection, dir: &Path) -> Result<[u8; 32], StoreError> {
    let path = dir.join("username-hmac.key");
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = match options.open(&path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
            if users > 0 && has_column(conn, "users", "username_hash")? {
                return Err(StoreError::Privacy(
                    "username-hmac.key is missing; restore the original key, do not regenerate it",
                ));
            }
            let mut create = std::fs::OpenOptions::new();
            create.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt as _;
                create.mode(0o600);
            }
            match create.open(&path) {
                Ok(mut file) => {
                    file.write_all(&schrott_mcp_auth::new_username_key())?;
                    file.sync_all()?;
                    std::fs::File::open(dir)?.sync_all()?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
            options.open(&path)?
        }
        Err(e) => return Err(e.into()),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        if file.metadata()?.permissions().mode() & 0o077 != 0 {
            return Err(StoreError::Privacy("username-hmac.key must have mode 0600"));
        }
    }
    let mut bytes = Vec::new();
    Read::by_ref(&mut file).take(33).read_to_end(&mut bytes)?;
    bytes
        .try_into()
        .map_err(|_| StoreError::Privacy("username-hmac.key must contain exactly 32 bytes"))
}

fn schedule_erasure(tx: &Transaction<'_>) -> Result<(), StoreError> {
    tx.execute(
        "UPDATE account_privacy_state SET checkpoint_pending = 1 WHERE id = 1",
        [],
    )?;
    Ok(())
}

/// Commit logical deletion and its durable erasure request together. A failed
/// checkpoint must never turn a committed deletion/credential consumption into
/// an apparent rollback. Cleanup (including a no-op cleanup) retries the flag.
pub(super) fn with_erasure<T>(
    conn: &mut Connection,
    delete: impl FnOnce(&Transaction<'_>) -> Result<(T, bool), StoreError>,
) -> Result<T, StoreError> {
    let tx = conn.transaction()?;
    let (result, changed) = delete(&tx)?;
    if changed {
        schedule_erasure(&tx)?;
    }
    tx.commit()?;
    match retry_erasure(conn) {
        Ok(true) => {}
        Ok(false) => tracing::warn!("private WAL erasure deferred"),
        Err(_) => tracing::warn!("private WAL erasure retry failed"),
    }
    Ok(result)
}

/// `false` means erasure is still pending, not that logical deletion failed.
/// A reader holding a snapshot can defer physical erasure indefinitely.
fn retry_erasure(conn: &mut Connection) -> Result<bool, StoreError> {
    let pending: bool = conn.query_row(
        "SELECT checkpoint_pending FROM account_privacy_state WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    if !pending {
        return Ok(true);
    }
    let version: i64 = conn.query_row("PRAGMA data_version", [], |r| r.get(0))?;
    let busy: i64 = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))?;
    if busy != 0 {
        return Ok(false);
    }
    // The local mutex excludes this handle's writers, not other connections.
    // Hold the SQLite writer lock while checking for intervening external
    // commits so a concurrent deletion cannot have its pending flag cleared.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: i64 = tx.query_row("PRAGMA data_version", [], |r| r.get(0))?;
    if current != version {
        return Ok(false);
    }
    tx.execute(
        "UPDATE account_privacy_state SET checkpoint_pending = 0 WHERE id = 1",
        [],
    )?;
    tx.commit()?;
    Ok(true)
}

/// IDs and foreign keys survive; old credentials still work after conversion.
pub(super) fn migrate(conn: &mut Connection, key: &[u8; 32]) -> Result<(), StoreError> {
    conn.execute_batch("PRAGMA secure_delete=ON;")?;
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS account_privacy_state (
            id INTEGER PRIMARY KEY CHECK(id = 1),
            key_check TEXT NOT NULL,
            checkpoint_pending INTEGER NOT NULL DEFAULT 0
         );",
    )?;
    let check = schrott_mcp_auth::username_lookup(key, "\0installation-key-check");
    let stored: Option<String> = {
        use rusqlite::OptionalExtension as _;
        tx.query_row(
            "SELECT key_check FROM account_privacy_state WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
    };
    if stored.as_ref().is_some_and(|value| value != &check) {
        return Err(StoreError::Privacy(
            "username-hmac.key does not match this database",
        ));
    }
    tx.execute(
        "INSERT OR IGNORE INTO account_privacy_state(id, key_check) VALUES (1, ?1)",
        params![check],
    )?;
    let mut changed: bool = tx.query_row(
        "SELECT checkpoint_pending FROM account_privacy_state WHERE id = 1",
        [],
        |r| r.get(0),
    )?;
    if has_column(&tx, "users", "username")? {
        let rows = tx
            .prepare("SELECT id, username FROM users")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        for (id, name) in rows {
            tx.execute(
                "UPDATE users SET username = ?1 WHERE id = ?2",
                params![schrott_mcp_auth::username_lookup(key, &name), id],
            )?;
        }
        tx.execute_batch("ALTER TABLE users RENAME COLUMN username TO username_hash;")?;
        changed = true;
    }
    for (table, old, new) in [
        ("sessions", "token", "token_hash"),
        ("oauth_codes", "code", "code_hash"),
        ("oauth_access_tokens", "token", "token_hash"),
        ("oauth_refresh_tokens", "token", "token_hash"),
    ] {
        if has_column(&tx, table, old)? {
            let values = tx
                .prepare(&format!("SELECT {old} FROM {table}"))?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            for value in values {
                tx.execute(
                    &format!("UPDATE {table} SET {old} = ?1 WHERE {old} = ?2"),
                    params![schrott_mcp_auth::sha256_hex(&value), value],
                )?;
            }
            tx.execute_batch(&format!(
                "ALTER TABLE {table} RENAME COLUMN {old} TO {new};"
            ))?;
            changed = true;
        }
    }
    // Neither arbitrary token labels nor reporter attribution is needed.
    changed |= tx.execute("UPDATE api_tokens SET name = 'MCP' WHERE name <> 'MCP'", [])? != 0;
    changed |= tx.execute(
        "UPDATE feedback SET user_id = NULL WHERE user_id IS NOT NULL",
        [],
    )? != 0;
    if changed {
        schedule_erasure(&tx)?;
    }
    tx.commit()?;
    if changed && !retry_erasure(conn)? {
        return Err(StoreError::Privacy(
            "privacy migration committed but WAL checkpoint is busy; stop other database users and reopen",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        internal::{oauth, sharing, users},
        test_support::TempDbDir,
        InternalDb,
    };

    fn contains_marker(bytes: &[u8], marker: &str) -> bool {
        bytes
            .windows(marker.len())
            .any(|window| window == marker.as_bytes())
    }

    fn assert_wal_contains(dir: &TempDbDir, marker: &str) {
        let wal = std::fs::read(dir.path().join("internal.db-wal")).unwrap();
        assert!(contains_marker(&wal, marker), "fixture marker is in WAL");
    }

    fn assert_erased(dir: &TempDbDir, markers: &[&str]) {
        for name in ["internal.db", "internal.db-wal"] {
            let bytes = match std::fs::read(dir.path().join(name)) {
                Ok(bytes) => bytes,
                Err(e) if name.ends_with("-wal") && e.kind() == std::io::ErrorKind::NotFound => {
                    continue
                }
                Err(e) => panic!("read synthetic database: {e}"),
            };
            for marker in markers {
                assert!(
                    !contains_marker(&bytes, marker),
                    "deleted fixture marker remains in {name}"
                );
            }
        }
    }

    fn pending(db: &InternalDb) -> bool {
        db.lock()
            .unwrap()
            .query_row(
                "SELECT checkpoint_pending FROM account_privacy_state WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    fn pin_reader(db: &InternalDb, dir: &Path) -> Connection {
        // Make busy-checkpoint tests immediate rather than waiting five seconds.
        db.lock()
            .unwrap()
            .busy_timeout(std::time::Duration::ZERO)
            .unwrap();
        let reader = Connection::open(dir.join("internal.db")).unwrap();
        reader
            .execute_batch("BEGIN; SELECT COUNT(*) FROM users;")
            .unwrap();
        reader
    }

    #[test]
    fn runtime_retention_erases_private_markers_from_live_database_and_wal() {
        let dir = TempDbDir::new("runtime-retention-wal");
        let db = InternalDb::open(dir.path()).unwrap();
        let old = "2026-01-01T00:00:00Z";
        let now = "2026-12-08T00:00:00Z";
        let feedback = "synthetic-expired-feedback-wal-marker";
        let details = "synthetic-expired-details-wal-marker";
        let blob = "synthetic-expired-result-wal-marker";
        db.create_feedback("low", feedback, details, old).unwrap();
        db.create_result_blob("expired", blob, old, old).unwrap();
        for marker in [feedback, details, blob] {
            assert_wal_contains(&dir, marker);
        }

        db.prune_private_data(now).unwrap();

        assert!(db.find_result_blob("expired").unwrap().is_none());
        assert_eq!(
            db.lock()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM feedback", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_erased(&dir, &[feedback, details, blob]);
        assert!(!pending(&db));
    }

    #[test]
    fn runtime_account_deletion_erases_verifier_from_live_database_and_wal() {
        let dir = TempDbDir::new("runtime-account-wal");
        let db = InternalDb::open(dir.path()).unwrap();
        let marker = "synthetic-deleted-account-verifier-wal-marker";
        let uid = db.create_user("erased", marker, true, "now").unwrap();
        let busy: i64 = db
            .lock()
            .unwrap()
            .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| r.get(0))
            .unwrap();
        assert_eq!(busy, 0);
        assert!(contains_marker(
            &std::fs::read(dir.path().join("internal.db")).unwrap(),
            marker
        ));
        assert_wal_contains(&dir, marker);

        db.delete_user(uid).unwrap();

        assert!(db.find_user_by_id(uid).unwrap().is_none());
        assert_erased(&dir, &[marker]);
        assert!(!pending(&db));
    }

    #[test]
    fn runtime_busy_retention_retries_erasure_without_any_new_expired_rows() {
        let dir = TempDbDir::new("runtime-retention-busy");
        let db = InternalDb::open(dir.path()).unwrap();
        let old = "2026-01-01T00:00:00Z";
        let now = "2026-12-08T00:00:00Z";
        let report = "synthetic-busy-expired-feedback-marker";
        let blob = "synthetic-busy-expired-blob-marker";
        db.create_feedback("low", report, "", old).unwrap();
        db.create_result_blob("expired", blob, old, old).unwrap();
        let reader = pin_reader(&db, dir.path());

        db.prune_private_data(now).unwrap();

        assert!(db.find_result_blob("expired").unwrap().is_none());
        assert_eq!(
            db.lock()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM feedback", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(pending(&db));
        for marker in [report, blob] {
            assert_wal_contains(&dir, marker);
        }
        reader.execute_batch("ROLLBACK").unwrap();
        drop(reader);

        // Exactly the same cutoff: there are no new rows to schedule work.
        db.prune_private_data(now).unwrap();

        assert!(!pending(&db));
        assert_erased(&dir, &[report, blob]);
    }

    #[test]
    fn runtime_busy_account_deletion_commits_and_erasure_is_retried() {
        let dir = TempDbDir::new("runtime-account-busy");
        let db = InternalDb::open(dir.path()).unwrap();
        let marker = "synthetic-busy-deleted-account-verifier-marker";
        let uid = db.create_user("erased", marker, true, "now").unwrap();
        let reader = pin_reader(&db, dir.path());

        db.delete_user(uid).unwrap();

        assert!(db.find_user_by_id(uid).unwrap().is_none());
        assert!(pending(&db));
        assert_wal_contains(&dir, marker);
        // The snapshot really is pinned to the pre-deletion data.
        assert_eq!(
            reader
                .query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        reader.execute_batch("ROLLBACK").unwrap();
        drop(reader);
        db.prune_private_data("2026-12-08T00:00:00Z").unwrap();

        assert!(!pending(&db));
        assert_erased(&dir, &[marker]);
    }

    #[test]
    fn runtime_explicit_and_opportunistic_blob_deletes_cannot_bypass_erasure() {
        for opportunistic in [false, true] {
            for busy in [false, true] {
                let dir = TempDbDir::new("runtime-blob-paths");
                let db = InternalDb::open(dir.path()).unwrap();
                let old = "2026-01-01T00:00:00Z";
                let now = "2026-12-08T00:00:00Z";
                let marker = "synthetic-deleted-blob-payload-marker";
                db.create_result_blob("expired", marker, old, old).unwrap();
                assert_wal_contains(&dir, marker);
                let reader = busy.then(|| pin_reader(&db, dir.path()));

                if opportunistic {
                    db.create_result_blob("live", "{}", now, "2027-01-01T00:00:00Z")
                        .unwrap();
                    assert!(db.find_result_blob("live").unwrap().is_some());
                } else {
                    db.delete_result_blob("expired").unwrap();
                }

                assert!(db.find_result_blob("expired").unwrap().is_none());
                assert_eq!(pending(&db), busy);
                if let Some(reader) = reader {
                    assert_wal_contains(&dir, marker);
                    reader.execute_batch("ROLLBACK").unwrap();
                    drop(reader);
                    db.prune_private_data(now).unwrap();
                }
                assert!(!pending(&db));
                assert_erased(&dir, &[marker]);
            }
        }
    }

    #[test]
    fn runtime_credential_deletes_preserve_results_and_unaffected_credentials() {
        for busy in [false, true] {
            let dir = TempDbDir::new("runtime-credential-paths");
            let db = InternalDb::open(dir.path()).unwrap();
            let now = "2026-12-08T00:00:00Z";
            let far = "2027-01-01T00:00:00Z";
            let uid = db
                .create_user("kept-account", "kept-hash", true, now)
                .unwrap();
            db.create_session("kept-session", uid, now, far).unwrap();
            db.create_session("deleted-session", uid, now, far).unwrap();
            let api_hash = "synthetic-deleted-api-token-hash-marker";
            let api_id = db.create_api_token(uid, "prefix", api_hash, now).unwrap();
            db.create_oauth_code(
                "deleted-code",
                "client",
                "https://app.test/cb",
                uid,
                "challenge",
                "S256",
                "read",
                now,
                far,
            )
            .unwrap();
            db.create_oauth_tokens(
                "kept-access",
                "deleted-refresh",
                uid,
                "client",
                "read",
                now,
                far,
                far,
            )
            .unwrap();
            let session_hash = schrott_mcp_auth::sha256_hex("deleted-session");
            let code_hash = schrott_mcp_auth::sha256_hex("deleted-code");
            let refresh_hash = schrott_mcp_auth::sha256_hex("deleted-refresh");
            let markers = [
                api_hash,
                session_hash.as_str(),
                code_hash.as_str(),
                refresh_hash.as_str(),
            ];
            for marker in markers {
                assert_wal_contains(&dir, marker);
            }
            let reader = busy.then(|| pin_reader(&db, dir.path()));

            assert!(!db.delete_api_token(api_id, uid + 1).unwrap());
            assert!(db.delete_api_token(api_id, uid).unwrap());
            assert!(!db.delete_api_token(api_id, uid).unwrap());
            db.delete_session("deleted-session").unwrap();
            assert_eq!(
                db.take_oauth_code("deleted-code").unwrap().unwrap().user_id,
                uid
            );
            assert!(db.take_oauth_code("deleted-code").unwrap().is_none());
            db.delete_refresh_token("deleted-refresh").unwrap();

            assert!(db.find_session("deleted-session").unwrap().is_none());
            assert!(db.find_refresh_token("deleted-refresh").unwrap().is_none());
            assert!(db.find_api_token_by_hash(api_hash).unwrap().is_none());
            assert_eq!(pending(&db), busy);
            if let Some(reader) = reader {
                for marker in markers {
                    assert_wal_contains(&dir, marker);
                }
                reader.execute_batch("ROLLBACK").unwrap();
                drop(reader);
                db.prune_private_data(now).unwrap();
            }
            assert!(!pending(&db));
            assert_erased(&dir, &markers);
            assert_eq!(
                db.find_user_by_username("kept-account")
                    .unwrap()
                    .unwrap()
                    .id,
                uid
            );
            assert_eq!(
                db.find_session("kept-session").unwrap().unwrap().user_id,
                uid
            );
            assert_eq!(
                db.find_access_token("kept-access")
                    .unwrap()
                    .unwrap()
                    .user_id,
                uid
            );
            assert_eq!(
                db.lock()
                    .unwrap()
                    .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap(),
                0
            );
        }
    }

    #[test]
    fn runtime_erasure_error_does_not_report_committed_account_deletion_as_failed() {
        let dir = TempDbDir::new("runtime-erasure-error");
        let db = InternalDb::open(dir.path()).unwrap();
        let marker = "synthetic-deleted-account-checkpoint-error-marker";
        let uid = db.create_user("erased", marker, true, "now").unwrap();
        db.lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER fail_erasure_ack BEFORE UPDATE OF checkpoint_pending
                 ON account_privacy_state WHEN NEW.checkpoint_pending = 0
                 BEGIN SELECT RAISE(FAIL, 'synthetic erasure acknowledgement failure'); END;",
            )
            .unwrap();

        db.delete_user(uid).unwrap();

        assert!(db.find_user_by_id(uid).unwrap().is_none());
        assert!(pending(&db));
        db.lock()
            .unwrap()
            .execute_batch("DROP TRIGGER fail_erasure_ack;")
            .unwrap();
        db.prune_private_data("2026-12-08T00:00:00Z").unwrap();
        assert!(!pending(&db));
        assert_erased(&dir, &[marker]);
    }

    #[test]
    fn runtime_scheduling_error_rolls_back_deletion_and_blob_insert_error_rolls_back_prune() {
        let dir = TempDbDir::new("runtime-erasure-atomicity");
        let db = InternalDb::open(dir.path()).unwrap();
        let now = "2026-12-08T00:00:00Z";
        let uid = db.create_user("retained", "hash", true, now).unwrap();
        db.create_session("retained-session", uid, now, "2027-01-01T00:00:00Z")
            .unwrap();
        db.lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER fail_erasure_schedule BEFORE UPDATE OF checkpoint_pending
                 ON account_privacy_state WHEN NEW.checkpoint_pending = 1
                 BEGIN SELECT RAISE(FAIL, 'synthetic scheduling failure'); END;",
            )
            .unwrap();

        assert!(db.delete_user(uid).is_err());
        assert!(db.find_user_by_id(uid).unwrap().is_some());
        assert!(db.find_session("retained-session").unwrap().is_some());
        assert!(!pending(&db));
        db.lock()
            .unwrap()
            .execute_batch("DROP TRIGGER fail_erasure_schedule;")
            .unwrap();
        db.create_result_blob("live", "{}", now, "2027-01-01T00:00:00Z")
            .unwrap();
        db.create_result_blob(
            "expired",
            "synthetic-uncommitted-blob-delete-marker",
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:00Z",
        )
        .unwrap();

        assert!(db
            .create_result_blob("live", "duplicate", now, "2027-01-01T00:00:00Z")
            .is_err());
        assert!(db.find_result_blob("expired").unwrap().is_some());
        assert!(!pending(&db));
    }

    #[test]
    fn runtime_restart_keeps_pending_erasure_when_reader_is_still_busy() {
        let dir = TempDbDir::new("runtime-restart-busy");
        let db = InternalDb::open(dir.path()).unwrap();
        let marker = "synthetic-restarted-deleted-account-marker";
        let uid = db.create_user("erased", marker, true, "now").unwrap();
        let reader = pin_reader(&db, dir.path());
        db.delete_user(uid).unwrap();
        assert!(pending(&db));
        drop(db);

        // Startup still fails closed, without undoing the committed deletion.
        assert!(matches!(
            InternalDb::open(dir.path()),
            Err(StoreError::Privacy(_))
        ));
        let latest = Connection::open(dir.path().join("internal.db")).unwrap();
        assert!(latest
            .query_row(
                "SELECT checkpoint_pending FROM account_privacy_state WHERE id = 1",
                [],
                |r| r.get::<_, bool>(0),
            )
            .unwrap());
        assert_eq!(
            latest
                .query_row("SELECT COUNT(*) FROM users", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(latest);
        assert_wal_contains(&dir, marker);
        reader.execute_batch("ROLLBACK").unwrap();
        drop(reader);

        let reopened = InternalDb::open(dir.path()).unwrap();
        assert!(reopened.find_user_by_id(uid).unwrap().is_none());
        assert!(!pending(&reopened));
        assert_erased(&dir, &[marker]);
    }

    // Run in a child test process so process::exit bypasses SQLite/connection
    // destructors. This leaves real uncheckpointed WAL, not a clean-close mock.
    #[test]
    fn runtime_erasure_crash_writer_child() {
        let Some(dir) = std::env::var_os("SCHROTT_TEST_ERASURE_CRASH_DIR") else {
            return;
        };
        let dir = Path::new(&dir);
        let db = InternalDb::open(dir).unwrap();
        let old = "2026-01-01T00:00:00Z";
        let uid = db
            .create_user(
                "crashed-deletion",
                "synthetic-crashed-verifier-marker",
                true,
                old,
            )
            .unwrap();
        db.create_feedback("low", "synthetic-crashed-feedback-marker", "", old)
            .unwrap();
        db.create_result_blob("expired", "synthetic-crashed-blob-marker", old, old)
            .unwrap();
        let _reader = pin_reader(&db, dir);
        db.delete_user(uid).unwrap();
        db.prune_private_data("2026-12-08T00:00:00Z").unwrap();
        assert!(pending(&db));
        assert!(db
            .find_user_by_username("crashed-deletion")
            .unwrap()
            .is_none());
        std::process::exit(0);
    }

    #[test]
    fn runtime_crash_recovery_retries_durable_pending_erasure() {
        let dir = TempDbDir::new("runtime-crash-recovery");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "internal::privacy::tests::runtime_erasure_crash_writer_child",
            ])
            .env("SCHROTT_TEST_ERASURE_CRASH_DIR", dir.path())
            .status()
            .unwrap();
        assert!(status.success());
        let markers = [
            "synthetic-crashed-verifier-marker",
            "synthetic-crashed-feedback-marker",
            "synthetic-crashed-blob-marker",
        ];
        for marker in markers {
            assert_wal_contains(&dir, marker);
        }

        let reopened = InternalDb::open(dir.path()).unwrap();

        assert!(reopened
            .find_user_by_username("crashed-deletion")
            .unwrap()
            .is_none());
        assert!(reopened.find_result_blob("expired").unwrap().is_none());
        assert!(!pending(&reopened));
        assert_erased(&dir, &markers);
    }

    #[test]
    fn legacy_accounts_tokens_and_foreign_keys_survive_without_plaintext() {
        let dir = TempDbDir::new("privacy-upgrade");
        let path = dir.path().join("internal.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            &users::SCHEMA
                .replace("username_hash", "username")
                .replace("token_hash", "token"),
        )
        .unwrap();
        conn.execute_batch(
            &oauth::SCHEMA
                .replace("code_hash", "code")
                .replace("token_hash", "token"),
        )
        .unwrap();
        conn.execute_batch(sharing::SCHEMA).unwrap();
        let now = "2026-01-01T00:00:00Z";
        let far = "2027-01-01T00:00:00Z";
        conn.execute(
            "INSERT INTO users VALUES (42, 'private-legacy-alice', 'password-verifier', 1, ?1)",
            [now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sessions VALUES ('legacy-session-secret', 42, ?1, ?2)",
            params![now, far],
        )
        .unwrap();
        conn.execute("INSERT INTO oauth_codes VALUES ('legacy-code-secret', 'client', 'https://app.test/cb', 42, 'challenge', 'S256', 'read', ?1, ?2)", params![now, far]).unwrap();
        conn.execute("INSERT INTO oauth_access_tokens VALUES ('legacy-access-secret', 42, 'client', 'read', ?1, ?2)", params![now, far]).unwrap();
        conn.execute("INSERT INTO oauth_refresh_tokens VALUES ('legacy-refresh-secret', 42, 'client', 'read', ?1, ?2)", params![now, far]).unwrap();
        conn.execute("INSERT INTO feedback(user_id, severity, feedback, created_at) VALUES (42, 'low', 'wrong price', ?1)", [now]).unwrap();
        drop(conn);

        let db = InternalDb::open(dir.path()).unwrap();
        let user = db
            .find_user_by_username("private-legacy-alice")
            .unwrap()
            .unwrap();
        assert_eq!(user.id, 42);
        assert_eq!(user.password_hash, "password-verifier");
        assert_eq!(
            db.find_session("legacy-session-secret")
                .unwrap()
                .unwrap()
                .user_id,
            42
        );
        assert!(db
            .find_access_token("legacy-access-secret")
            .unwrap()
            .is_some());
        assert!(db
            .find_refresh_token("legacy-refresh-secret")
            .unwrap()
            .is_some());
        assert!(db.take_oauth_code("legacy-code-secret").unwrap().is_some());
        let conn = db.lock().unwrap();
        assert!(!has_column(&conn, "users", "username").unwrap());
        let fk_errors: i64 = conn
            .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fk_errors, 0);
        let reporter: Option<i64> = conn
            .query_row("SELECT user_id FROM feedback", [], |r| r.get(0))
            .unwrap();
        assert_eq!(reporter, None);
        drop(conn);
        drop(db);
        let bytes = std::fs::read(path).unwrap();
        for secret in [
            "private-legacy-alice",
            "legacy-session-secret",
            "legacy-access-secret",
            "legacy-refresh-secret",
        ] {
            assert!(!bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()));
        }
        let reopened = InternalDb::open(dir.path()).unwrap();
        assert_eq!(
            reopened
                .find_user_by_username("private-legacy-alice")
                .unwrap()
                .unwrap()
                .id,
            42
        );
    }

    #[test]
    fn fresh_accounts_are_pseudonymous_and_missing_or_wrong_keys_fail_closed() {
        let dir = TempDbDir::new("privacy-new");
        let db = InternalDb::open(dir.path()).unwrap();
        let id = db
            .create_user("Alice", "password-verifier", true, "now")
            .unwrap();
        assert_eq!(db.find_user_by_username("Alice").unwrap().unwrap().id, id);
        assert!(db.find_user_by_username("alice").unwrap().is_none());
        let conn = db.lock().unwrap();
        let hash: String = conn
            .query_row("SELECT username_hash FROM users", [], |r| r.get(0))
            .unwrap();
        assert!(hash.starts_with("u1_"));
        assert_ne!(hash, schrott_mcp_auth::sha256_hex("Alice"));
        drop(conn);
        drop(db);
        let key_path = dir.path().join("username-hmac.key");
        let original = std::fs::read(&key_path).unwrap();
        std::fs::write(&key_path, [9; 32]).unwrap();
        assert!(matches!(
            InternalDb::open(dir.path()),
            Err(StoreError::Privacy(_))
        ));
        std::fs::remove_file(&key_path).unwrap();
        assert!(matches!(
            InternalDb::open(dir.path()),
            Err(StoreError::Privacy(_))
        ));
        std::fs::write(&key_path, original).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(InternalDb::open(dir.path()).is_ok());
    }

    #[test]
    fn malformed_and_over_permissive_keys_are_rejected() {
        let dir = TempDbDir::new("privacy-key-validation");
        drop(InternalDb::open(dir.path()).unwrap());
        let path = dir.path().join("username-hmac.key");
        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, b"short").unwrap();
        assert!(matches!(
            InternalDb::open(dir.path()),
            Err(StoreError::Privacy(_))
        ));
        std::fs::write(&path, original).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(matches!(
                InternalDb::open(dir.path()),
                Err(StoreError::Privacy(_))
            ));
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert!(InternalDb::open(dir.path()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn installation_key_symlinks_are_rejected() {
        let dir = TempDbDir::new("privacy-key-symlink");
        drop(InternalDb::open(dir.path()).unwrap());
        let path = dir.path().join("username-hmac.key");
        let saved = dir.path().join("saved-key");
        std::fs::rename(&path, &saved).unwrap();
        std::os::unix::fs::symlink(&saved, &path).unwrap();
        assert!(matches!(
            InternalDb::open(dir.path()),
            Err(StoreError::Io(_))
        ));
    }
}
