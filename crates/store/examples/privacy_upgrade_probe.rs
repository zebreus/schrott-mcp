//! Upgrade a marked PRIVATE snapshot and report aggregate checks only.
//! Never invoke this against production. The canonical directory must be
//! underneath /tmp/opencode or target/private-upgrade-probes and contain the
//! explicit rehearsal marker.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};
use schrott_mcp_store::InternalDb;

type ProbeResult<T> = Result<T, Box<dyn std::error::Error>>;

fn require(condition: bool) -> ProbeResult<()> {
    if condition {
        Ok(())
    } else {
        Err("private upgrade invariant failed".into())
    }
}

fn credentials(conn: &Connection, table: &str, column: &str) -> ProbeResult<Vec<(String, i64)>> {
    Ok(conn
        .prepare(&format!("SELECT {column}, user_id FROM {table}"))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?)
}

fn corpus_counts(conn: &Connection) -> ProbeResult<Vec<i64>> {
    [
        "users",
        "sessions",
        "api_tokens",
        "oauth_clients",
        "oauth_codes",
        "oauth_access_tokens",
        "oauth_refresh_tokens",
        "feedback",
        "result_blobs",
        "ingestion_runs",
        "ingestion_steps",
        "raw_fetches",
    ]
    .iter()
    .map(|table| {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .map_err(Into::into)
    })
    .collect()
}

fn probe(dir: &Path) -> ProbeResult<serde_json::Value> {
    let dir = dir.canonicalize()?;
    let temp_root = Path::new("/tmp/opencode").canonicalize()?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let disk_root = repo
        .join("target/private-upgrade-probes")
        .canonicalize()
        .ok();
    let allowed = dir != temp_root && dir.starts_with(&temp_root)
        || disk_root
            .is_some_and(|root| root.starts_with(&repo) && dir != root && dir.starts_with(root));
    require(allowed)?;
    require(
        std::fs::read_to_string(dir.join(".privacy-upgrade-rehearsal"))? == "PRIVATE-REHEARSAL\n",
    )?;
    // Refuse links which could redirect the write-capable migration outside
    // the marked snapshot, including an installation key or SQLite sidecar.
    for file in [
        "internal.db",
        "internal.db-wal",
        "internal.db-shm",
        "username-hmac.key",
    ] {
        let path = dir.join(file);
        if path.exists() || path.is_symlink() {
            require(!std::fs::symlink_metadata(&path)?.file_type().is_symlink())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt as _;
                require(std::fs::metadata(&path)?.nlink() == 1)?;
            }
        }
    }
    let path = dir.join("internal.db");
    let before = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    before.execute_batch("PRAGMA query_only=ON;")?;
    let legacy: bool = before.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('users') WHERE name = 'username')",
        [],
        |r| r.get(0),
    )?;
    require(legacy)?;
    let users = before
        .prepare("SELECT id, username, password_hash, professional, created_at FROM users")?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let sessions = credentials(&before, "sessions", "token")?;
    let access = credentials(&before, "oauth_access_tokens", "token")?;
    let refresh = credentials(&before, "oauth_refresh_tokens", "token")?;
    let codes = credentials(&before, "oauth_codes", "code")?;
    let counts = corpus_counts(&before)?;
    drop(before);

    let db = InternalDb::open(&dir)?;
    for (id, name, password, professional, created_at) in &users {
        let user = db
            .find_user_by_username(name)?
            .ok_or("account lookup failed")?;
        require(
            user.id == *id
                && user.password_hash == *password
                && user.professional == (*professional != 0)
                && user.created_at == *created_at,
        )?;
    }
    for (token, user_id) in &sessions {
        require(
            db.find_session(token)?
                .is_some_and(|row| row.user_id == *user_id),
        )?;
    }
    for (token, user_id) in &access {
        require(
            db.find_access_token(token)?
                .is_some_and(|row| row.user_id == *user_id),
        )?;
    }
    for (token, user_id) in &refresh {
        require(
            db.find_refresh_token(token)?
                .is_some_and(|row| row.user_id == *user_id),
        )?;
    }
    let after = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    after.execute_batch("PRAGMA query_only=ON;")?;
    require(corpus_counts(&after)? == counts)?;
    let fk_errors: i64 =
        after.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    require(fk_errors == 0)?;
    let linked: i64 = after.query_row(
        "SELECT COUNT(*) FROM feedback WHERE user_id IS NOT NULL",
        [],
        |r| r.get(0),
    )?;
    require(linked == 0)?;
    drop(after);
    // Exercise single-use behavior only after comparing population counts.
    for (code, user_id) in &codes {
        require(
            db.take_oauth_code(code)?
                .is_some_and(|row| row.user_id == *user_id),
        )?;
        require(db.take_oauth_code(code)?.is_none())?;
    }
    drop(db);
    let reopened = InternalDb::open(&dir)?;
    for (id, name, _, _, _) in &users {
        require(
            reopened
                .find_user_by_username(name)?
                .is_some_and(|user| user.id == *id),
        )?;
    }
    Ok(serde_json::json!({
        "private_upgrade_ok": true,
        "accounts_checked": users.len(),
        "sessions_checked": sessions.len(),
        "access_tokens_checked": access.len(),
        "refresh_tokens_checked": refresh.len(),
        "single_use_codes_checked": codes.len(),
        "population_counts_preserved": true,
        "foreign_key_violations": fk_errors,
        "feedback_account_links": linked,
        "restart_lookup_ok": true,
    }))
}

fn main() {
    let result = std::env::args()
        .nth(1)
        .ok_or_else(|| "private snapshot directory required".into())
        .and_then(|path| probe(Path::new(&path)));
    match result {
        Ok(report) => println!("{report}"),
        Err(_) => {
            // Never print database values, credentials or low-level errors.
            eprintln!("private upgrade probe failed; no record data emitted");
            std::process::exit(1);
        }
    }
}
