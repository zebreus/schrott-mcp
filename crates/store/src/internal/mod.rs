//! Private database (`internal.db`): users, sessions, tokens, OAuth state,
//! ingestion bookkeeping and the raw fetch log. Never exposed via MCP.
//! Split by domain; each submodule owns its tables, row types and queries.

use std::sync::Mutex;

use super::error::StoreError;

pub mod geocode;
pub mod oauth;
pub mod pipeline;
mod privacy;
pub mod sharing;
pub mod users;

pub use geocode::geocode_key;
pub use oauth::{AccessTokenRow, OAuthClientRow, OAuthCodeRow, RefreshTokenRow};
pub use pipeline::{is_canonical_scheduler_invocation, FetchRecord, RunRow};
pub use users::{ApiTokenSecret, ApiTokenView, SessionRow, UserRow};

/// Private internal database handle.
pub struct InternalDb {
    conn: Mutex<rusqlite::Connection>,
    username_key: [u8; 32],
}

impl InternalDb {
    /// Open (creating parent dirs and schema) the internal database.
    ///
    /// Pipeline initialization/validation and the four domain schema batches
    /// commit together; failure in that phase rolls back its logical SQLite
    /// changes. Directory creation and journal setup precede it. Privacy key
    /// loading/creation and privacy migration follow the schema commit and can
    /// fail with schema changes already durable: not every open error is atomic.
    pub fn open(data_dir: &std::path::Path) -> Result<Self, StoreError> {
        std::fs::create_dir_all(data_dir).map_err(|e| {
            StoreError::Db(rusqlite::Error::InvalidPath(data_dir.join(e.to_string())))
        })?;
        let mut conn = rusqlite::Connection::open(data_dir.join("internal.db"))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        // One caller-owned schema transaction, with no intermediate commit
        // or savepoint. The batches contain ordinary DDL only. Ingestion has
        // no cross-domain FKs; users precedes the remaining FK dependents.
        let tx = conn.transaction()?;
        pipeline::migrate(&tx)?;
        tx.execute_batch(users::SCHEMA)?;
        tx.execute_batch(geocode::SCHEMA)?;
        tx.execute_batch(oauth::SCHEMA)?;
        tx.execute_batch(sharing::SCHEMA)?;
        tx.commit()?;
        // Preserve the separate privacy/key-file phase after schema commit.
        let username_key = privacy::load_key(&conn, data_dir)?;
        privacy::migrate(&mut conn, &username_key)?;
        Ok(Self {
            conn: Mutex::new(conn),
            username_key,
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::Lock)
    }

    /// Delete expired authentication/download data and old free-text reports.
    /// Caller supplies a trusted UTC timestamp, not a request argument.
    /// Also retries pending WAL erasure even if no additional rows expire.
    pub fn prune_private_data(&self, now: &str) -> Result<(), StoreError> {
        let mut conn = self.lock()?;
        privacy::with_erasure(&mut conn, |tx| {
            let mut deleted = 0;
            for table in [
                "sessions",
                "oauth_codes",
                "oauth_access_tokens",
                "oauth_refresh_tokens",
                "result_blobs",
            ] {
                deleted += tx.execute(
                    &format!("DELETE FROM {table} WHERE julianday(expires_at) <= julianday(?1)"),
                    [now],
                )?;
            }
            deleted += tx.execute(
                "DELETE FROM feedback WHERE julianday(created_at) <= julianday(?1, '-90 days')",
                [now],
            )?;
            Ok(((), deleted != 0))
        })
    }

    /// Deleting an account cascades its sessions/tokens; reports are unlinked.
    /// Success means logical deletion committed; busy WAL erasure is retried.
    pub fn delete_user(&self, user_id: i64) -> Result<(), StoreError> {
        let mut conn = self.lock()?;
        privacy::with_erasure(&mut conn, |tx| {
            let deleted = tx.execute("DELETE FROM users WHERE id = ?1", [user_id])?;
            Ok(((), deleted != 0))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::InternalDb;
    use crate::test_support::TempDbDir;

    fn temp_db(name: &str) -> (TempDbDir, InternalDb) {
        let dir = TempDbDir::new(name);
        let db = InternalDb::open(dir.path()).expect("test db opens");
        (dir, db)
    }

    #[test]
    fn oauth_code_is_single_use() {
        let (_dir, db) = temp_db("single-use");
        let now = "2026-01-01T00:00:00Z";
        let far = "2027-01-01T00:00:00Z";
        db.upsert_oauth_client("cli_test", &["https://app.test/cb".to_owned()], now)
            .expect("client registers");
        let uid = db
            .create_user("codeuser", "hash", true, now)
            .expect("user created");
        db.create_oauth_code(
            "code_abc",
            "cli_test",
            "https://app.test/cb",
            uid,
            "challenge",
            "S256",
            "read",
            now,
            far,
        )
        .expect("code stored");
        assert!(db
            .take_oauth_code("code_abc")
            .expect("take works")
            .is_some());
        assert!(db
            .take_oauth_code("code_abc")
            .expect("take works")
            .is_none());
    }

    #[test]
    fn duplicate_username_is_rejected() {
        let (_dir, db) = temp_db("dup-user");
        let now = "2026-01-01T00:00:00Z";
        db.create_user("dup", "h1", true, now).expect("first ok");
        assert!(db.create_user("dup", "h2", true, now).is_err());
    }

    #[test]
    fn blobs_round_trip_and_expire() {
        let (_dir, db) = temp_db("blob");
        db.create_result_blob(
            "abc",
            "{\"a\":1}",
            "2026-01-01T00:00:00Z",
            "2026-01-08T00:00:00Z",
        )
        .expect("stored");
        let got = db.find_result_blob("abc").expect("lookup works");
        assert_eq!(got.map(|(p, _)| p).as_deref(), Some("{\"a\":1}"));
        assert!(db.find_result_blob("nope").expect("lookup works").is_none());
        // Storing prunes expired rows.
        db.create_result_blob(
            "fresh",
            "{}",
            "2026-02-01T00:00:00Z",
            "2026-02-08T00:00:00Z",
        )
        .expect("stored");
        assert!(db.find_result_blob("abc").expect("lookup works").is_none());
        assert!(db
            .find_result_blob("fresh")
            .expect("lookup works")
            .is_some());
    }
    #[test]
    fn feedback_stores_and_rejects_bad_severity() {
        let dir = TempDbDir::new("feedback");
        let db = InternalDb::open(dir.path()).expect("test db opens");
        let id = db
            .create_feedback("high", "stale price", "item 12", "2026-01-01T00:00:00Z")
            .expect("valid feedback stores");
        assert_eq!(id, 1);
        assert!(db
            .create_feedback("cosmic", "x", "", "2026-01-01T00:00:00Z")
            .is_err());
    }

    #[test]
    fn retention_removes_expired_data_but_keeps_live_credentials() {
        let (_dir, db) = temp_db("privacy-retention");
        let past = "2026-01-01T00:00:00Z";
        let now = "2026-12-08T00:00:00Z";
        let far = "2027-01-01T00:00:00Z";
        let uid = db.create_user("retention", "hash", true, past).unwrap();
        db.create_session("expired", uid, past, past).unwrap();
        db.create_session("live", uid, now, far).unwrap();
        db.create_oauth_tokens(
            "old-access",
            "old-refresh",
            uid,
            "client",
            "read",
            past,
            past,
            past,
        )
        .unwrap();
        db.create_oauth_tokens("access", "refresh", uid, "client", "read", now, far, far)
            .unwrap();
        db.create_result_blob("expired-result", "{}", past, past)
            .unwrap();
        db.create_feedback("low", "expired report", "", past)
            .unwrap();
        db.create_feedback("low", "current report", "", now)
            .unwrap();
        db.prune_private_data(now).unwrap();
        assert!(db.find_session("expired").unwrap().is_none());
        assert!(db.find_session("live").unwrap().is_some());
        assert!(db.find_access_token("old-access").unwrap().is_none());
        assert!(db.find_refresh_token("old-refresh").unwrap().is_none());
        assert!(db.find_access_token("access").unwrap().is_some());
        assert!(db.find_refresh_token("refresh").unwrap().is_some());
        assert!(db.find_result_blob("expired-result").unwrap().is_none());
        let conn = db.lock().unwrap();
        let reports: i64 = conn
            .query_row("SELECT COUNT(*) FROM feedback", [], |r| r.get(0))
            .unwrap();
        let linked: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM feedback WHERE user_id IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(reports, 1);
        assert_eq!(linked, 0);
    }

    #[test]
    fn deleting_accounts_cascades_every_authentication_credential() {
        let (_dir, db) = temp_db("privacy-delete");
        let now = "2026-01-01T00:00:00Z";
        let far = "2027-01-01T00:00:00Z";
        let uid = db.create_user("delete-me", "hash", true, now).unwrap();
        db.create_session("session", uid, now, far).unwrap();
        db.create_oauth_tokens("access", "refresh", uid, "client", "read", now, far, far)
            .unwrap();
        db.create_api_token(uid, "prefix", "hash", now).unwrap();
        assert_eq!(db.list_api_tokens(uid).unwrap()[0].name, "MCP");
        db.delete_user(uid).unwrap();
        assert!(db.find_user_by_username("delete-me").unwrap().is_none());
        assert!(db.find_session("session").unwrap().is_none());
        assert!(db.find_access_token("access").unwrap().is_none());
        assert!(db.find_refresh_token("refresh").unwrap().is_none());
        assert!(db.list_api_tokens(uid).unwrap().is_empty());
    }
}
