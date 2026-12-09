# Exact-artifact private-store release review — 2026-12-09

## Disposition

**BLOCKED for production overall.** The bounded artifact-binding and synthetic
private migration/DB+key restore checks below passed **only for the old exact
candidate `316f73968e196532d437a7f9fc89463d69f03b30` and its recorded binaries**.
They do not override the separate seed review's source blockers or the still-open
independent operational approval gate.

No new candidate server/store defect was demonstrated. This does **not** approve
the old rollout procedure, an old-binary-only rollback, deployment, or unfreezing
traffic. The parent reports a separate operational hardening implementation and
isolated nginx checks in progress. That new script, its tests, exact-script
approval mechanism and effective configuration were **not independently audited
by this reviewer**; their operational review gate remains open.

Scope excludes the 72-row dossier/seed audit and the parent's public-page,
plugin-ZIP and confined-query-worker execution checks.

### Parent-supplied source-blocker update

The parent reports the independent seed reviewer **blocked this exact candidate**
for an unsupported Bonn phone overwrite and a Wettenberg note reasserting
withdrawn fees. Additive corrections preserving timeline history and an
investigation of existing PUR Bonn/Hannover handler misattribution are in
progress. Those findings were not independently investigated in this private
store review. **Do not deploy `316f7396` on the strength of the private checks.**

The synthetic upgrade/key-restore/rollback evidence remains useful historical
evidence for the reviewed privacy paths; unchanged source does not transfer
release-artifact approval to another executable. Any corrected candidate needs
fresh exact commit/tree/export/build/binary/test binding, release-binary private
upgrade and matching DB/key restore smoke checks, seed/handler review, and
operational/config approval before production or unfreezing traffic. No new
candidate has been approved or tested by this report.

## Exact binding independently checked

```text
commit  316f73968e196532d437a7f9fc89463d69f03b30
tree    de0ebe1860bfda59923385e6ddda90c4ee68c00e
server  ac63f692e50bdd166f09cc37e9ee74331f3c0e08637bfc43702fba673e234b99
worker  543550e02fef13d1734896f58cef4b926d28c77ecdb98016521a2c3b775d115a
```

Artifacts: `target/predeploy-316f7396/build/release/`.

- Independently compared **all 8,191 exported files** with the candidate Git
  objects, including executable/symlink modes: no missing, extra, content- or
  mode-mismatched files. Exported object-list SHA-256:
  `b3157a43b82c2e502c32853178315a403263c5495841d7efd825c5f52887bdb0`.
- Recomputed both release executable hashes and the manifest/build/test/fmt/probe
  digests; all match the retained manifest. The build log records the exact
  exported-source working directory, `--release --locked --offline`, both
  release packages and exit zero. The test log records the same source and
  target directory, `cargo test --workspace --locked --offline`, exit zero and
  **13 suites: 936 passed, 0 failed, 24 ignored**.
- Freshly reran the retained, tree-bound auth/store/server **test executables**:
  **5 + 92 + 33 = 130 passed**, zero failures. These are fresh executions, not a
  second complete workspace run or a release-profile unit-test claim.
- All five private-store source hashes in the owner's post-remediation P2
  disposition match the candidate export. In particular `internal/privacy.rs`:
  `0194f99692effff8129a94541ae624b035c65d6deaaa1063e65efc26e875edff`.
  The earlier source-level P2 closure is not reopened here.

Retained binding digests:

```text
6c7e9f2c0215fcccd8ed6087f9480c5bea6b5d6129523aa3f9a355fdb80ad056  predeploy-probe-manifest.json
0b91627a15daba8e475d528abc3fa3cb54516a76a4e2fcf91fba22745e90461b  build.log
bdda53cc4cb78f34818759d0ed1f12084a5cdebe648c32803ed370660fe68ebc  workspace-tests.log
6a9f18dc493cf8de4e6b886c19de5536c99c7206da9d899f14feb25fe4cfd194  probe_release.py
d40e6c7f18f1adbe198fdac14d2c85dc2983e56b0ab70a94e201fe20b82974ed  fmt-check.log
```

This is direct tree/file/log/hash binding plus execution of the pinned release
server, not an independently reproducible bit-for-bit release rebuild or signed
build attestation. Subsequent operational working-tree edits are not part of
this candidate tree and need their own digest-bound review.

## Existing PRIVATE probe: metadata/schema only

Examined only file/directory/key metadata and `PRAGMA table_info` in the
already-generated `source`, `data-first-boot` and `data` snapshots:

- The source snapshot has legacy `users.username`, `sessions.token`,
  `oauth_codes.code` and OAuth access/refresh `token` columns, with no key file.
- Both candidate-boot snapshots have the corresponding hashed lookup columns
  and a **32-byte, mode-0600** key file.
- The enclosing `target/predeploy-316f7396` directory is **0700**. Its snapshot
  children are 0755 and DB files 0644, but protected by that enclosing directory
  and `/root` (0700). New production backup procedures should still explicitly
  enforce 0700 directories/0600 DBs and keys rather than rely on ancestry.

No private snapshot account rows, credential values or key bytes were read.
Consequently these existing boots establish schema conversion/reopen, **not an
independently repeated real-account continuity check**. Their 72/0 seed results
remain the separate reviewer's scope. The original source-tree private snapshot
credential/ID/FK evidence remains separately attributed to
`research/review-20261208-privacy-owner.md`.

## Fresh exact-release-binary experiments

Reviewer-owned fixtures and evidence are under
`target/private-artifact-review-316f7396/` (0700; all fixture directories 0700,
keys 0600). The fixture was created by a private boot/signup of a copy of the
installed old server, then populated only with synthetic users, browser
sessions, PATs, OAuth clients/codes/access/refresh credentials and feedback.
No actual private account or production key was used.

Old executable identities:

```text
9e619ee754e12742574f732fe911e1c1c025b220f5a1f6e450e6f1673a24eee2  old server, copied and executed privately
efd907188cf7038b0d72a3d1e1ce4ca4fe3ef200627be6b19556171e8b9e4b23  installed old worker, hash only
```

The completed harness records **94 successful check labels across 11 boots**.
Every executable was hash-checked before boot. An independent nine-second
kill watchdog bounded each process; the longest completed boot was **5.222 s**,
none fired its watchdog, and all stopped before the scheduler's initial 15 s
delay. No ingestion was intentionally or incidentally started.

### Upgrade and matching-pair restore: passed

1. A mode-ro/query-only SQLite backup captured the committed synthetic fixture
   while its source had a real uncheckpointed WAL. It preserved both users and
   both single-use codes; it did not rely on copying a live main DB.
2. The exact candidate server migrated this legacy backup. Before any HTTP
   mutation, independently compared **every field in all nine fixture tables**:
   IDs, password verifiers, professional/creation fields, credential ownership,
   OAuth metadata and populations were unchanged except the intended username/
   token hash transformations, PAT label normalization and feedback unlinking.
3. Verified zero foreign-key violations, cleared pending-erasure state and
   absence of the synthetic legacy username/credential/label markers from both
   the migrated DB and live WAL.
4. The running release binary accepted legacy password login, browser session,
   PAT and OAuth access token; legacy PKCE authorization-code exchange and
   refresh worked, and replay of each consumed code/refresh was rejected.
5. Captured a restricted, WAL-safe **migrated database + matching generated key**
   pair before these HTTP mutations. Restoring it to a new private directory
   and booting the same candidate preserved the key and passed the same six
   credential-flow checks.
6. Password/CSRF-confirmed deletion of the second synthetic account removed its
   sessions/PATs/unconsumed codes/access/refresh credentials, retained unlinked
   feedback and left zero FK violations. Fresh reauthentication supplied the
   process-local CSRF token; this is not a claim that CSRF state persists across
   restart.

### Key failures and recovery: passed

- Migrated populated DB without its key: startup exits **1**, says to restore
  the original key, and does not recreate a replacement.
- Wrong 32-byte key: startup exits **1** for database/key mismatch.
- Restoring the original synthetic matching key: startup/login/session/access/
  PAT checks pass again.
- Group-readable key (0640): startup exits **1** for required mode 0600.

The generated key is therefore a restore dependency, not disposable deployment
state. The candidate syncs a newly created key and its directory before
migration (`internal/privacy.rs:44-48`).

### Old-binary rollback hazard: demonstrated

- **Binary-only rollback is unsafe, and `/health` is insufficient:** the exact
  old server boots and returns a healthy response against the migrated schema,
  but the old browser session redirects to login and password login returns an
  error identifying the missing legacy username column. Do not equate service
  active/HTTP 200 health with compatible private authentication.
- Restoring the **legacy DB backup with the exact old server** restores password,
  browser-session, OAuth-access and PAT operation in the synthetic fixture.
- That same restore also makes the synthetic account/session deleted after the
  backup valid again. This concretely demonstrates credential resurrection
  from a stale rollback, not just possible loss of newly created accounts.

### Failed startup need not mean migration rolled back

A pinned legacy reader caused candidate startup to exit **1 after ~5 s** with
the explicit “migration committed but WAL checkpoint is busy” error. Independent
SQL checks on the synthetic copy found the **already-renamed schema** and
durable `checkpoint_pending=1`. Releasing the reader and rebooting the candidate
cleared the startup failure and preserved password/session/access/PAT lookup.
Never respond to this failure by blindly starting the old binary on that DB.

## Operational blocker and required freeze sequence

The **candidate-exported old** `scripts/release/rollout.py` has SHA-256
`7f5b2a27ce1d037cf6a2e5a0aa858ba1a53ae5b3aae602d4a56f0e1915bfbd24`.
Its backup occurs with the old service still live (`:173-174`), followed by
binary replacement and restart (`:188-200`). It has no complete traffic/writer
freeze, key preservation or post-migration DB/key snapshot. SQLite online backup
is individually consistent but does not close the **backup-to-stop write gap**.

The parent now reports replacement controls: digest-approved script, release
lock, externally verified public maintenance/503, stop-before-backup, protected
old DB/key/binaries, pinned install/start/smoke, a protected migrated DB/key pair,
and maintenance left enabled on success/failure. **These are proposed/supplied
controls, not independent operational approval from this report.**

Before approving this schema-breaking cutover, the operational reviewer/owner
must establish and audit:

1. Exact candidate identities above, exact operational script/config/test
   digests, explicit owner approval, and exclusive release locking.
2. Public maintenance **before** backup, including all host/redirect/proxy paths;
   drain requests and stop the old service **and every other private writer**.
   A maintenance file alone does not freeze direct-loopback clients, old open
   connections, schedulers, CLI helpers or background services.
3. With writers quiescent, protected WAL-safe pre-cutover backups of both DBs,
   exact old server/worker, and the original key **or explicit recorded absence**.
   Verify integrity, permissions, ownership, durability and a restore procedure.
4. Keep public traffic frozen while starting the exact candidate and checking
   authenticated behavior/schema-compatible operation, not `/health` alone.
   Account for immediate startup retention and the 15 s ingestion scheduler:
   do not assume public maintenance suspends candidate background writers.
5. Before any user writes resume, durably preserve and verify a matching
   **migrated DB/key pair**. A key generated on first upgrade cannot be recovered
   from the legacy backup that predates it. Snapshot all required DBs using
   WAL-safe methods; do not blindly copy live main DB files.
6. Explicit owner go/no-go while maintenance remains on. On failure, keep it
   on; stop all candidate writers before any authorized restore and handle WAL/
   SHM sidecars as part of a coherent offline restore, never mixing them with
   another DB generation. No automatic production DB restore is approved.
7. An old-data/old-binary restore is allowed only within the still-frozen window.
   **After traffic/user writes resume, use explicit forward repair or reviewed
   reconciliation**, not silent stale restore: deleted/revoked credentials can
   return and new users/state can be lost. Establish the backup/access/expiry
   policy and key retention rather than treating an environment flag as proof.

The synthetic checks prove these restore mechanisms and failure modes, **not**
that production has been frozen, backed up, restored or configured correctly.
Scoped nginx/privacy/config activation and backup-retention verification remain
separate owner gates.

## Retained fresh evidence and boundaries

Within `target/private-artifact-review-316f7396/`:

```text
5c00c3adfe0d987acae4273b0260e30056d65a9941512b783658055feff93fc4  verify_binding.py
9c05f8f20374ab710658b9a876a8dad46004a6a8db6e2d9835839f975d03d8bf  binding-results.json
cffa2cdbaf859ac6f94c27f66491c053794b2021d4b145b58cab9cafc37298b5  synthetic_release_audit.py
82341a264d4bb1af8d77a34d27dbe94cd10a0d5dec67c40660d12b47682ff8a9  synthetic-results.json
d1b9787dfc55dddb9b407c5878518c2fc7ddbd2d551b1c8ebbafc74c612737dc  fresh-auth-tests.log
a6349d719019acf53dbfb29639a312bf0459bff2ca324a8f1ec6ff93a45a0238  fresh-store-tests.log
d2ba6a5173012b3fa1e8d94f5f71fd94dbefd1f35dd21c50db0778e6cd495254  fresh-server-tests.log
```

Earlier reviewer-only harness attempts were corrected for HTTP header casing
and process-local CSRF setup; their synthetic fixtures remain separate from the
completed `synthetic-v4` evidence. No candidate implementation changes resulted.

No production DB/key/account rows were inspected; no production writes, service
changes/restarts, deployment, commit, implementation edit or `/tmp` target build
was performed by this reviewer. Only the installed executable identities were
read/copied; all executable behavior and data mutations were private/synthetic.
No production operation or automatic restoration is authorized by this report.
