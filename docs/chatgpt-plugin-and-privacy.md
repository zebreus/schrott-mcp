# SQL-first plugin and privacy design

## Deliverable

The website exposes `/plugin` and `/downloads/schrottindex-plugin.zip`.
The archive contains portable `plugin.json` and `mcp.json`, separate OpenAI
OAuth settings (`openai-auth.json`), installation notes,
`skills/schrottindex/SKILL.md`, SQL examples and a generated schema reference.
It contains no account records, trader records, prices or credentials.

`crates/server/src/plugin.rs` is the package module: one call takes the public
database and configured origin and returns a ZIP. The server builds it once
after database migrations and serves immutable bytes. Schema DDL comes from
`PublicDb::schema_ddl()`, not from a hand-maintained column cache. SQLite/FTS
shadow internals are excluded. The query tool keeps its standalone schema
summary; a host does not need skills to use SQL.

The backend remains Rust and SQL-first. The skill teaches material discovery,
joins, variants, price kinds, units, validity, source/date interpretation,
unknown values, coverage limits and user-authorized feedback. It is guidance,
not a security mechanism. The existing read-only worker confinement remains
the enforcement mechanism.

This package is not an approved public-directory listing. Publisher/domain
verification, listing icon, completed legal information, actual ChatGPT testing
and review evidence remain separate work. See the dated research note in
`research/chatgpt-plugin-requirements-20261208.md`.

The canonical portable MCP schema currently forbids per-server `extensions`,
while OpenAI documents `extensions.com.openai.auth` for public submissions.
The default download stays strict-schema-compatible and uses MCP OAuth
discovery. Its README explains how to prepare an OpenAI-specific submission
copy with the separately supplied auth object. Do not claim that reference
file is automatically loaded or that either package is directory-approved.
Sources checked on 2026-12-08:
[canonical MCP schema](https://agent-plugins.org/schemas/1.0.0/mcp.schema.json),
[OpenAI packaging/auth guidance](https://developers.openai.com/plugins/build/plugins.md).

## Account pseudonymization

Usernames are no longer retained as display names or database plaintext.
`InternalDb` accepts the supplied username transiently and stores a
domain-separated HMAC-SHA-256 lookup (`u1_…`). Passwords retain random-salt
Argon2id hashing. Random-salt password hashing cannot directly serve as a
unique indexed username lookup; a plain unkeyed username SHA-256 would permit
easy dictionary enumeration from a database copy.

The installation key is `DATA_DIR/username-hmac.key`, a random 32-byte file
created atomically with mode `0600`, synced before migrating account data.
It is ignored by Git and must be protected separately from database exports.
Back it up securely with its own access controls. Missing, mismatched,
malformed or over-permissive keys fail closed. **Never generate a replacement
for an existing pseudonymized database:** restore the matching original key.
Key rotation requires an explicit migration design because original usernames
are intentionally unavailable.

The one-time migration:

1. Transforms legacy names and renames `users.username` to `username_hash`.
2. Hashes legacy browser session/OAuth code/access/refresh secrets, renaming
   their lookup columns. Newly issued secrets are also stored only as hashes.
3. Preserves account IDs, password hashes, case sensitivity, sessions and token
   validity; existing credentials continue to resolve.
4. Removes arbitrary personal token names and reporter/account attribution.
   The store no longer accepts a reporter account or a custom token name.
5. Uses one transaction, secure deletion and a truncating WAL checkpoint.
   A pending-checkpoint marker makes interrupted checkpoint work retryable.

This does not erase older backups, filesystem snapshots, proxy archives,
client-side copies or logs. It is pseudonymization, not anonymity.

The dashboard displays an account number, offers password- and CSRF-confirmed
deletion and revokes sessions/OAuth/personal tokens through foreign-key
cascades. Account data remains until deletion; no recovery email is collected.

## Logging and retention

Application logs contain no per-account access identifiers. MCP requests log
only allowlisted method labels, success/error and elapsed time. Arbitrary
method strings and worker stderr are not echoed. Dependency debug tracing is
disabled by an explicit allowlist; `RUST_LOG` cannot enable HTTP/TLS dumps.
The ingestion journal records public trader-source collection, not user activity.

`ops/nginx/schrottindex-privacy.conf` disables access logging and identifying
error logging for the relevant virtual hosts. **It is a deployment artifact,
not automatically applied by compiling the application.** Apply it to every
HTTP/HTTPS, www and legacy redirect block; replace existing explicit log
directives rather than adding duplicates. See `ops/nginx/README.md`.
Do not delete global nginx logs covering unrelated websites.

Private data is pruned at startup and hourly:

| Data | Live retention |
| --- | --- |
| Browser sessions | 30-day expiry, then next cleanup |
| OAuth codes | 10-minute expiry, then next cleanup |
| OAuth access tokens | 1-hour expiry, then next cleanup |
| OAuth refresh tokens | 30-day expiry/rotation, then next cleanup |
| Personal API tokens | Until revocation/account deletion |
| Download results | 7-day expiry, then next cleanup |
| Unlinked feedback | 90 days |

These are live-row retention limits, not a promise of instantaneous physical
erasure from storage. Runtime deletions must also persist pending WAL-erasure
work and attempt a truncating checkpoint after commit. Busy readers can delay
physical reclamation; retry on each hourly maintenance pass even if no new rows
expire, and on restart. A deferred checkpoint does not undo a successful logical
deletion or revive account credentials.

Result downloads are unguessable bearer links, not account-scoped access.
Their payloads are not linked to an account; SQL literals or trader contact
details can nevertheless contain personal data. Responses use `no-store` and
`no-referrer`; the public integration ZIP is separately cacheable. Feedback
cannot be perfectly anonymized merely by removing its account ID.

## Legal pages and required operator inputs

Routes: `/privacy`, `/terms`, `/support`. All pages are linked from the
shared footer, and signup links the terms and privacy notice.
The German text describes actual processing, including public sole-trader
contacts, free text, authentication metadata, necessary cookies, external
MCP hosts, purposes, rights, retention and remaining historical copies.
It is a starting text for operator/legal review, not a compliance certificate.

The owner selected **Schrottindex-Team** as the public operator name; the
website uses it directly without a name-specific disclaimer. Address and
contact remain blank. Intended backup retention is **30 days**, and hosting at
**Hetzner in Germany is confirmed by the owner**. `ops/site.env.example`
records these non-secret deployment inputs; the example is not loaded automatically.

Set these non-secret deployment values when the actual details are confirmed:

```text
SITE_OPERATOR_NAME=Schrottindex-Team
SITE_OPERATOR_ADDRESS=<actual serviceable postal address>
SITE_CONTACT_EMAIL=<monitored contact>
SITE_HOSTING_PROVIDER=Hetzner
SITE_HOSTING_COUNTRY=Deutschland
SITE_HOSTING_VERIFIED=true
SITE_BACKUP_RETENTION_DAYS=30
SITE_BACKUP_RETENTION_VERIFIED=true
SITE_PRIVACY_LOGGING_VERIFIED=true
```

Set each verification flag only after confirming the corresponding fact or
operational configuration. The backup period defaults to an intended 30 days;
until verified, the page describes it as a target, not an already enforced
deletion guarantee. The setting does not delete backups. Hosting suggestions
remain explicitly unconfirmed until verified. Missing legal details or
unverified operations leave a prominent draft banner. Do not invent legal
identity/hosting facts, publish draft pages as finalized legal notices, or
claim there is no personal data.

## Release checks

- Bump the plugin manifest version when changing its skill, schema contract or
  connection definition; hosts can cache packages by identity/version.
- Run workspace tests, including private upgrade and credential-continuity
  tests, ZIP/schema tests, public route tests, account lifecycle tests and
  retention tests.
- Rehearse the upgrade against a private, access-restricted backup, including
  preservation of counts/IDs, user lookup and token lookup. Do not print names,
  password hashes, tokens or the username key. Apply normal production gates.
  `cargo run -p schrott-mcp-store --example privacy_upgrade_probe -- <snapshot-dir>`
  exercises a legacy private snapshot and emits aggregate checks only.
  It accepts canonical directories beneath `/tmp/opencode` or this checkout's
  `target/private-upgrade-probes`, with a `.privacy-upgrade-rehearsal` file
  containing `PRIVATE-REHEARSAL` followed by a newline. Symlinked/hardlinked
  database/key artifacts and production paths are rejected. Make a WAL-safe
  SQLite backup through a read-only source connection into a mode-0700 directory;
  never use `cp` on a live database. Remove only that owned snapshot/key after use.
- Preserve the matching key and database together across backup/restore.
  An old binary cannot operate the renamed private schema: rollback requires
  a coordinated private database backup, not merely a binary swap.
  Keep traffic and all private-database writers frozen across cutover and
  smoke verification. Retain the exact old binary and WAL-safe pre-upgrade
  databases. After migration, protect a matching migrated database/key pair
  before admitting traffic. A rollback to old private data is permitted only
  inside that frozen window; once traffic has resumed, use an explicit
  forward-repair/data-reconciliation plan rather than silently restoring old
  accounts, revocations or deletions. Do not copy secret keys into Git or logs.
- Validate scoped nginx configuration with `nginx -t` before a graceful reload.
- Confirm actual operator details, hosting and backup/log retention before
  removing the draft banner. Old identifying logs/backups need a separately
  authorized, scoped retention/purge decision.
- After rollout, verify legal/plugin routes and ZIP contents, normal login and
  OAuth/token flows without logging secrets; confirm requests no longer append
  identifying proxy records.

## Verification and rollout status, 2026-12-08

- Full workspace tests passed with two test threads; 24 intentionally ignored
  live-network tests were not run.
- After the final implementation changes, auth tests (5), store tests (92),
  server tests (33, including the operator/hosting/retention follow-up) and
  associated documentation tests passed. These include
  legacy username/token migration, unchanged account IDs and credentials,
  key-loss/mismatch/permissions/symlink failures, retention, account deletion,
  OAuth code exchange/refresh, public routes, ZIP contents and schema drift.
- Both portable manifests validated against the canonical Agent Plugins
  1.0.0 JSON Schemas fetched from agent-plugins.org.
- Rust formatting and `git diff --check` passed. Clippy passed for auth/store/
  server and their targets; reported warnings concern unchanged existing code.
- The nginx snippet passed `nginx -t` in an isolated temporary configuration.
  It has not been installed or reloaded into production.
- The owner check-in also rehearsed the migration on a mode-0700, WAL-safe
  snapshot of the actual production private database: all original usernames,
  password verifiers, account IDs, sessions, OAuth access/refresh tokens and
  single-use codes resolved correctly after migration; all table populations
  were preserved before code-consumption tests, no foreign-key violations
  remained, feedback was unlinked and restart lookup passed. Only aggregates
  were emitted. The owned snapshot and generated key were removed afterward.
  Production-path refusal was tested separately. This source-tree rehearsal
  does not replace the exact-commit/binary release gate.
- The runtime-WAL review finding prompted transactional pending-erasure tracking
  on private deletions, post-commit truncation attempts and no-new-expiry/restart
  retries. Implementer verification reports 15 privacy tests, 92 store tests,
  5 auth tests and 33 server tests passing, including busy readers, abrupt
  process exit, rollback and post-commit maintenance failures. The protected
  production-snapshot migration probe passed again after this correction.
  The original privacy reviewer independently closed P2 after fresh WAL
  reproductions and 130 auth/store/server tests; reviewed source hashes match
  the owner tree. The final full workspace run after the correction also
  passed, including 778 ingestion tests and all 92 store/33 server tests.
  The 24 ignored live-network tests remain excluded. See the preserved initial
  finding and final disposition in `research/review-20261208-privacy-owner.md`.
- **Not deployed.** Production databases, binaries, vhost configuration and
  historical logs/backups are unchanged. Operator address/contact details and
  verification of the intended 30-day backup/logging policy remain
  required before legal finalization and the normal gated production upgrade.
