# Independent privacy/store pre-publication review — 2026-12-08

## Scope and verdict

Reviewed the **current uncommitted changes against HEAD**, including untracked
`crates/store/src/internal/privacy.rs`: authentication storage, migration,
account deletion, application/proxy logging, retention and rollback. Plugin
packaging and legal-template drafting are outside this review; processing and
retention promises were checked against implementation.

**One medium-severity finding. No demonstrated account-loss, foreign-key break,
credential-continuity failure or newly introduced OAuth vulnerability.**
Production deployment remains gated by the finding and operational checks below.

No production database/account rows, secrets or production username key were
read. No production service/configuration was changed, restarted or deployed.
Implementation files were not edited; only this report and isolated synthetic
review artifacts were written. No commit was made.

## Finding

### P2 / medium — runtime deletion leaves recoverable private data in the live WAL

**Locations:** `crates/store/src/internal/mod.rs:55-75,79-81`;
`crates/store/src/internal/privacy.rs:73,149-166`.
Related promises: `docs/chatgpt-plugin-and-privacy.md:91-107`;
`crates/server/src/mcp/tools.rs:42`.

The retention transaction and account deletion remove SQL rows, but neither
arranges a truncating WAL checkpoint or records pending erasure work.
`secure_delete=ON` does not overwrite older WAL frames. The migration handles
this correctly with `checkpoint_pending` and `wal_checkpoint(TRUNCATE)`, but that
logic runs only for a schema conversion or already-pending migration.

**Concrete reproduction against the current store API, using only synthetic data:**

1. Open a fresh `InternalDb`, leaving its connection open as the server does.
2. Create an old feedback report and an expired result blob containing unique
   private-text markers; create an account with a unique verifier marker.
3. Call `prune_private_data("2026-12-08T00:00:00Z")` and `delete_user(id)`.
4. An independent SQLite connection confirms zero feedback rows, and account
   and result lookups return `None`.
5. Reading **that synthetic database's** `internal.db-wal` still finds all three
   markers: deleted feedback, deleted result text and deleted password verifier.
6. An explicit `PRAGMA wal_checkpoint(TRUNCATE)` removes the markers.

This occurs **without a pinned reader**. There is no application-level time
bound on truncating/reclaiming these historical frames: a quiet running server
can retain them beyond the advertised cleanup period. This is the live store's
WAL, not an old external backup already covered by the historical-copy caveat.
It does not let a normal API caller retrieve deleted records; its impact is
recoverable data in a filesystem/database copy and incomplete at-rest retention.

**Required disposition:** implement and verify bounded, retryable WAL erasure
maintenance for runtime retention/deletion, including busy readers and crash
recovery; alternatively explicitly narrow the deletion claims and obtain an
operator-approved policy for residual live-WAL data before publication.
Do not treat a failed checkpoint as proof that the preceding SQL deletion
rolled back. Add an on-disk/WAL assertion, not only row-count assertions.

Reproducer retained in the gitignored
`target/review-temp/privacy-owner-review-20261208/`. Run from the repository root:

```sh
CFLAGS=-pipe \
TMPDIR="$PWD/target/review-temp" \
CARGO_TARGET_DIR="$PWD/target" \
/root/.cargo/bin/cargo run --offline \
  --manifest-path target/review-temp/privacy-owner-review-20261208/Cargo.toml
```

Its output contains only synthetic check labels/booleans. A normal initial
compile hit the pre-existing full `/tmp` tmpfs; no unknown artifacts were
deleted. The final successful reproduction used the root filesystem under
`target/review-temp`.

## Fresh verification evidence

- `/root/.cargo/bin/cargo test -p schrott-mcp-auth -p schrott-mcp-store --lib -- --test-threads=2`:
  **5 auth + 81 store tests passed**.
- `/root/.cargo/bin/cargo test -p schrott-mcp-server --bin schrott-mcp-server -- --test-threads=2`:
  **33 server tests passed**. These include unknown-method log labels,
  password/CSRF-confirmed deletion, and OAuth code exchange/refresh.
- Additional isolated current-API probes passed:
  - Legacy usernames and browser sessions resolve to the original account ID.
  - Legacy authorization codes/access/refresh tokens become SHA-256 lookups;
    existing API-token hashes and IDs survive; custom labels become `MCP`.
  - Deleting the migrated account cascades sessions, API tokens, **unconsumed
    authorization codes**, access tokens and refresh tokens. Feedback survives
    without attribution; `pragma_foreign_key_check` reports zero violations.
  - Holding a legacy read transaction makes the migration checkpoint busy:
    opening fails closed **after commit**, leaving `checkpoint_pending=1`.
    Releasing the reader and reopening retries successfully, clears the marker
    and preserves account/session lookup; synthetic legacy plaintext is absent
    from the resulting database and WAL.
  - An injected SQLite trigger failure during session conversion rolls back
    the username transformation and privacy-state creation. Removing that
    synthetic fault and reopening successfully migrates the original account.
- Existing tests additionally cover key loss, mismatch, malformed length,
  permissions and symlink rejection. Key creation is synced before migration;
  no replacement-key/rotation workaround was attempted.
- Static logging review: MCP method labels are fixed/allowlisted; worker stderr
  and token-mint database errors are no longer echoed; the explicit tracing
  allowlist prevents `RUST_LOG` from enabling dependency HTTP/TLS dumps.
- `git diff --check` passed during review.

These independent checks are synthetic, not an exhaustive OS/power-loss
fault-injection campaign. The later private-backup evidence supplied by the
parent is distinguished below.

## Bounded follow-up: private upgrade helper and supplied rehearsal evidence

Inspected the newly added
`crates/store/examples/privacy_upgrade_probe.rs`. **No additional finding.**

- `:51-88`: canonical-directory allowlisting and the exact rehearsal marker
  are checked before opening SQLite. Existing DB/WAL/SHM/key artifacts are
  checked for symlinks and, on Unix, multiple hardlinks.
- `:89-168`: the helper keeps legacy records private in process memory, checks
  account IDs/password verifiers/professional status/creation times, resolves
  each legacy session/access/refresh token to its original account, compares
  table populations, checks FKs and feedback unlinking, exercises single-use
  codes after count comparison, then checks account lookup after reopening.
- `:170-195`: successful output is an explicit aggregate-only object; errors
  emit one fixed message rather than low-level errors or database values.

Independently built the example and ran **11 refusal checks plus one successful
synthetic migration**. Rejected cases: a marked directory outside the allowed
roots, missing marker, a directory symlink escaping the approved root, and
symlink/hardlink variants of each DB/WAL/SHM/key artifact. All watched,
reviewer-owned synthetic files remained byte-identical after refusal.
The allowed fixture produced exactly the expected aggregate JSON without
synthetic usernames/verifiers/tokens in output.

Guard-check harness:
`target/review-temp/privacy-owner-review-20261208/probe_guard_check.py`.
All fixtures were on the root filesystem; no live snapshot was copied or
inspected by this reviewer.

**Parent-supplied evidence, not independently repeated:** a protected WAL-safe
snapshot sourced read-only from production successfully migrated and resolved
3 accounts, 4 sessions, 2,201 access tokens, 3 refresh tokens and 1 single-use
code. The parent reports preserved populations, zero FK violations, unlinked
feedback, successful reopen lookup and a separate production-path refusal
check; the private snapshot and copied key were removed afterward.

This supersedes the earlier snapshot attempt that failed for tmpfs space before
migration: the source-tree private rehearsal is now **reported successful**,
and its helper/evidence logic has received this bounded independent audit.
It is **not release-binary approval**, nor does it resolve runtime-WAL retention,
prove every token metadata field unchanged independently, or demonstrate a
production rollback/key-restore procedure.

## Deployment blockers / owner gates

1. **Dispose of the live-WAL retention finding** and rerun logical **and on-disk**
   deletion tests.
2. **Complete the normal release-artifact gate.** A successful source-tree
   private rehearsal is now supplied by the parent and its helper has been
   independently audited above; it is no longer described as unperformed.
   Record that aggregate evidence with the exact source revision and apply the
   normal built-artifact/rollout checks. This review does not grant release-binary
   approval or independently recopy the production snapshot.
3. **Prove coordinated rollback and key backup/restore.**
   `docs/chatgpt-plugin-and-privacy.md:154-159` correctly warns that an old binary
   cannot use renamed private columns. Retain the matching restricted database
   backup/key and exact old binary; stop all private-database writers during
   cutover. A binary-only rollback fails, and restoring an older database after
   reopening traffic can lose new accounts/revocations/deletions or resurrect
   deleted credentials. Establish the freeze/rollback window and restore
   procedure before enabling writes.
4. **Apply and verify scoped proxy logging changes during authorized rollout.**
   `ops/nginx/README.md:7-33` explicitly says the snippet is not installed.
   Validate all HTTP/HTTPS/www/legacy redirect blocks and inherited logging;
   verify no identifying access/error records are appended before asserting
   `SITE_PRIVACY_LOGGING_VERIFIED=true`. Existing log archives require a
   separately authorized, site-scoped retention decision.
5. **Verify the actual backup/log retention policy and protect the key.**
   Environment flags/defaults do not delete backups. Confirm that restores
   preserve `username-hmac.key` with the correct database and restrictive
   permissions, and that backup access/expiry are enforced rather than merely
   described. Do not regenerate or rotate the username key to recover logins.

## 2026-12-08 — post-remediation P2 re-review and explicit disposition

**Disposition: P2 RESOLVED in the reviewed source tree.** The original finding,
reproduction and earlier gate list above are preserved as historical evidence.
This disposition supersedes their unresolved-P2 status and closes **owner
gate 1 only**. No new source-code finding was demonstrated in this bounded
re-review. **Production release is not approved by this disposition.**

### Actual implementation reviewed

- `crates/store/src/internal/privacy.rs:71-98`: logical deletion and
  `checkpoint_pending=1` commit in the same transaction. Postcommit checkpoint
  failure/busy status is logged with fixed text and does not change successful
  deletion/credential-consumption results into an apparent rollback.
- `privacy.rs:100-129`: pending work triggers a truncating checkpoint; busy/error
  work remains durable. A SQLite `data_version` comparison inside an immediate
  transaction guards acknowledgement against intervening external commits.
- `privacy.rs:162-218`: reopening retries pending work through the migration
  path; label/feedback-attribution changes now also schedule erasure.
- `crates/store/src/internal/mod.rs:53-88`: retention and account deletion use
  the shared transaction/erasure path. A cleanup with zero newly expired rows
  still retries pending work.
- `crates/store/src/internal/sharing.rs:29-69`,
  `crates/store/src/internal/users.rs:176-187,255-267`, and
  `crates/store/src/internal/oauth.rs:144-182,259-270`: explicit/opportunistic
  blob deletion, session/PAT revocation, code consumption and refresh deletion
  use the same path; blob prune/insert now commit or roll back together.
- The hourly caller remains present in `crates/server/src/main.rs:122-132`.
  `docs/chatgpt-plugin-and-privacy.md:103-108` and
  `crates/server/src/web/legal.rs:208-211` now distinguish logical retention
  from physical WAL reclamation and disclose deferred retries. No claim of
  instantaneous or guaranteed physical erasure despite permanently pinned
  readers is being approved.

Reviewed source SHA-256 values:

```text
0194f99692effff8129a94541ae624b035c65d6deaaa1063e65efc26e875edff  internal/privacy.rs
7aeee1ccd8851a6e17e24e749af9d6e9d0bad645b49abc4d79042686d104f992  internal/mod.rs
838a17df9da91e18a6b8a778817d030317145b78d3f19d74b09cb99e18b03be3  internal/users.rs
a7b987ee95a6f5292ddb6e52b2c5011273a9f2a57032d660fc7f4bc567472d88  internal/oauth.rs
a6dbf7f60b25472a57d71263d495f1d301f5824399ec823d9d131b000c4dd7a6  internal/sharing.rs
```

### Fresh independent execution

All commands used `/root/.cargo/bin/cargo` and
`TMPDIR=/root/Documents/schrott-mcp/target/review-temp-owner`.
No `/tmp` build or fixture directory was used for this re-review.

- Auth/store library tests: **5 auth + 92 store passed**, including all
  **15 privacy tests**. The privacy tests include real abrupt child-process
  exit, busy-reader restart, atomic rollback and postcommit-maintenance failure.
- Server binary tests: **33 passed**. Total: **130 existing tests passed**;
  the 15 privacy tests are included in, not added to, the 92 store tests.
- Independently adapted the original reviewer-owned reproducer into
  `target/review-temp-owner/privacy-owner-wal-recheck-20261208/`, without editing
  implementation or its tests. The original vulnerable-version harness remains
  preserved under `target/review-temp/privacy-owner-review-20261208/`.
- The original feedback/result/password-verifier case now finds all deleted
  markers absent from **both the open database and live WAL**, with no manual
  checkpoint by the reproducer.
- With a pinned reader, retention/account deletion returned success, deleted
  rows stayed absent and pending work remained set while old WAL bytes remained.
  Releasing the reader and invoking cleanup with the **identical cutoff and no
  new expired rows** erased the bytes and cleared pending work; an unrelated
  live session still resolved.
- An acknowledgement-failure trigger did not turn committed account deletion
  into failure; later cleanup cleared pending work. A separate scheduling-failure
  trigger rolled back account deletion and its session cascade.
- Independently exercised explicit/opportunistic blob deletion, session/PAT
  deletion, single-use code consumption and refresh deletion: deleted payloads,
  lookup hashes and code metadata were absent from DB/WAL; ownership checks,
  single-use/boolean return semantics and unrelated live credentials survived.
- A reviewer-written subprocess exited via `process::exit` with pending erasure
  and real uncheckpointed WAL, bypassing destructors. Reopening erased its
  deleted feedback/result markers without reviving data or losing a live session.
- Separately forced an external commit between a truncating checkpoint and an
  immediate transaction, confirming the SQLite `data_version` change on which
  the acknowledgement guard relies. This validates the SQLite contract; it is
  not a claim of exhaustive race/fault injection of every implementation window.
- Legacy busy-checkpoint recovery, injected migration rollback, legacy token
  continuity and all credential FK cascades were rerun successfully.
- `git diff --check` passed.

Independent reproducer command:

```sh
CFLAGS=-pipe \
TMPDIR="$PWD/target/review-temp-owner" \
CARGO_TARGET_DIR="$PWD/target" \
/root/.cargo/bin/cargo run --offline \
  --manifest-path target/review-temp-owner/privacy-owner-wal-recheck-20261208/Cargo.toml
```

### Still-open production gates

The source-level P2 is closed, **not the production rollout**. Earlier owner
gates **2–5 remain open**: exact release-artifact verification/approval;
coordinated database/key/old-binary rollback and write-freeze procedures; scoped
nginx application and effective-log verification; actual backup/log retention,
key protection and restore verification. Permanently busy readers or continuing
maintenance failures still require operational attention.

The parent's aggregate-only real-snapshot rehearsal and the earlier helper
refusal audit remain source-tree evidence already distinguished above; neither
was repeated against live data here. This re-review read no production database
rows or production key, changed no implementation, committed nothing, and
performed no deployment or service/configuration change.
