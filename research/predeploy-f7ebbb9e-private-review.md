# Exact f7ebbb9e artifact/private/UI review — 2026-12-09

## Disposition

**PASSED for the bounded artifact-binding, synthetic private upgrade/restore,
public UI/ZIP and actual MCP worker scopes below. This is NOT overall release,
deployment, production-write or traffic-unfreeze approval.**

All execution was explicitly authorized for the exact f7 candidate. No shipping
runtime code was edited. Operational/configuration approval and the separately
owned public-data/source gates remain distinct. The blocked historical 316
review and the 244 preparation do not substitute for this fresh evidence.

## Exact identities and fresh binding

```text
commit    f7ebbb9e851e77e013e1dde32374da728826bb9c
tree      9377db583fb9c5a9f8a93652fcec5df061eca4c9
manifest  b8eb1253cf3399749096f82555949ad7094d2f1a7780d511d45010c9271114c6
server    72ae4e1b28936736858f80870d47f062ff489ce263e308bfc055160ec6a97f4e
worker    bea14f097d3f1f8467a43c70e6adf9cb9ea013affef45a56f649864ef1819557
```

Artifacts: `target/predeploy-f7ebbb9e/`. Fresh, independently recomputed checks:

- **8,245 exported files**, Git blob contents and executable/symlink modes
  match the pinned commit/tree, with no extra/missing/mismatched export entries.
  Object-list SHA-256:
  `47101d961d87ab2c626de512841977294cfd39068281e8d6408902609d902445`.
- Manifest, both binaries, build/test/fmt/probe digests match. Logged build/test
  commands bind the exact exported source and target paths, locked/offline
  invocation, completion timestamps and exit zero.
- Retained workspace log: **13 suites, 975 passed, 0 failed, 24 ignored**.
  Workspace-log SHA-256:
  `4d5b61c4da71dc20f35c616cfa7a9276938948026f6e6cda77f9b21a6549fa8e`.
  This is freshly verified retained-log evidence, **not** another workspace
  rebuild/run by this reviewer.
- All **16 compiled seed JSON files** match their manifest byte hashes and
  complete generated-file inventory. Individual paths/hashes are retained in
  the binding evidence; this is artifact verification, not seed factual review
  or a new code-generation build.
- All five private-store source hashes match the owner's historical post-P2
  closure, including `internal/privacy.rs`:
  `0194f99692effff8129a94541ae624b035c65d6deaaa1063e65efc26e875edff`.
  Source continuity did not waive any exact-binary execution checks.

Full binding was run first and recomputed again before each final scenario.
This is file/tree/log/hash binding plus executable behavior, not an independent
bit-for-bit release rebuild or signed build attestation.

## Fresh private exact-release-binary evidence

Run: `target/private-artifact-review-next-20261209/runs/f7ebbb9e-private-01/`.

**96 checks passed across 11 boots; maximum duration 5.150 s.** Each boot
hash-checked its executable and had the independent nine-second watchdog.
No watchdog fired; every boot ended before the scheduler's initial 15 s delay.
All fixtures were reviewer-created, with directories 0700 and DB/key files 0600.

The legacy fixture was created by a private boot/signup of the retained exact
old server, SHA-256
`9e619ee754e12742574f732fe911e1c1c025b220f5a1f6e450e6f1673a24eee2`,
then populated only with synthetic users/credentials/feedback.

### Upgrade, credentials, deletion and matching-pair restore: passed

- A read-only/query-only SQLite backup captured the committed synthetic legacy
  fixture with real uncheckpointed WAL; it did not copy a live main DB blindly.
- The exact f7 server migrated it. Before HTTP mutations, compared **every field
  in all nine fixture tables**: IDs, verifiers, account/credential ownership,
  OAuth metadata and populations survived except intended lookup hashing,
  PAT label normalization and feedback unlinking. Foreign-key violations: zero.
- Verified cleared pending-erasure state and absence of synthetic old username/
  lookup credential/label plaintext markers from the migrated DB and live WAL.
- Actual f7 HTTP accepted all six legacy paths: password login, browser session,
  PAT, OAuth access, PKCE authorization-code exchange and refresh. Replayed
  single-use codes and consumed refresh credentials were rejected.
- Captured a restricted WAL-safe **migrated DB + matching generated key** pair.
  Restored it in a fresh private directory and reran all six credential flows
  through the exact f7 server successfully.
- Password/CSRF-confirmed secondary-account deletion removed that account's
  sessions/PATs/unconsumed codes/access/refresh credentials, retained unlinked
  feedback and left zero FK violations. Fresh reauthentication supplied CSRF;
  no claim is made that process-local CSRF state persists across restart.

### Key failures and committed-migration recovery: passed

- Missing original key: startup exits 1, explicitly requests original-key restore
  and does not generate a replacement.
- Wrong 32-byte key: startup exits 1 for DB/key mismatch.
- Original matching synthetic key restored: startup/password/session/access/PAT
  checks succeed again.
- Group-readable 0640 key: startup exits 1; the owned fixture key was returned
  to 0600.
- A pinned legacy reader causes startup to exit 1 **after migration commits**:
  the schema is already renamed and `checkpoint_pending=1` is durable. Releasing
  the reader and rebooting f7 recovers and preserves credential lookups.

### Rollback hazards freshly reproduced

- The exact old binary returns healthy against the migrated schema, while
  browser authentication redirects and password login reports the missing legacy
  username column. **Binary-only rollback and health-only verification are unsafe.**
- Restoring the legacy DB with the old binary restores password/session/access/
  PAT operation, but also restores the account/session deleted after that
  backup. **Stale restore can resurrect deleted credentials.**

These are synthetic mechanism/failure-mode proofs, not a production restore or
an independently repeated real-private-account rehearsal.

## Fresh exact public/UI/ZIP/confined-worker evidence

Accepted run:
`target/private-artifact-review-next-20261209/runs/f7ebbb9e-public-02/`.

The exact hash-checked server and sibling exact worker were copied outside
`/root` to one newly owned `/tmp/opencode` child. The root-started server used
only compiled public seeds and fresh synthetic signup/session/PAT/result state,
a controlled local base URL/HOME, and a minimal explicit environment with no
inherited proxy/loader/service variables. No external OAuth calls occurred.

- `/plugin`, `/privacy`, `/terms`, `/support`: **200 and no-store**.
- Legal rendering correctly shows **Schrottindex-Team**, confirmed
  **Hetzner / Deutschland**, missing address/contact draft language, intended
  **30-day backups explicitly unverified**, and unverified proxy logging.
  These are controlled synthetic settings, not proof production configuration
  is installed or legal details are complete.
- ZIP: **seven exact entries**, static files/manifests match the pinned export
  with configured-origin rewriting; schema matches **exact live public DDL**;
  no private/shadow schema or actual synthetic password/session/PAT/key markers.
  The ZIP correctly remains publicly cacheable (`public, max-age=3600`).
- Real HTTP **signup → fresh CSRF → PAT → MCP `schrott_query_sql`** succeeds;
  `SELECT COUNT(*) AS n FROM traders` returns **3945** through the sibling worker.
  No direct worker/CLI substitute result was accepted.
- Worker proof is the actual root-started pinned server HTTP execution path plus
  its tree-bound compiled `pre_exec` drop-to-nobody/limits, not an independent
  `/proc` credential trace. Worker-source SHA-256:
  `bfbd7f2f5a5f71d5a781d23f2e7df451f85c05127e633a87181bdfb9430db9b0`.
- Internal DB/key remained 0600; only public DB/WAL/SHM and executable paths
  were exposed for nobody. Public boot: **1.086 s**, no watchdog firing; entire
  process group stopped/reaped before ingestion.

Accepted ZIP SHA-256:
`4962ff109e6d3d41c52961fff125c7ece540aac3905a50c60465149e3f9de79b`.
Live public DDL SHA-256:
`950f834e9b709120d834dc078eedd50bd026548468cca3fc006f0ec962e78be6`.

### Preserved failed harness attempt and correction

`f7ebbb9e-public-01` passed pages/ZIP but correctly failed its actual worker
check: umask 077 masked the helper's requested binary-directory mode to 0700.
Server evidence records worker spawn `Permission denied`; metadata confirmed
that owned directory mode. **This was not reported as a successful worker test.**

Only the ignored helper was corrected to explicitly chmod its public binary
directory to 0755, with a regression test under umask 077. **25 helper guard tests
passed**, then a fresh exact-binary run passed as above. Shipping code/binaries
were unchanged. Both attempts remain retained; the failed attempt was 0.979 s,
also below its watchdog/scheduler bound.

## Disk coordination and retained evidence

No large fixture copy started while the parent's disk hold was active.
After the parent's cache-safe signal, metadata-based budgets were checked
before private/public writes and before the retry. This reviewer deleted no
cache or real fixture/runtime evidence.

- New private run: **591,794,432 bytes**.
- Two retained public runtimes together: **380,738,704 bytes**, below the
  requested **419,430,400-byte / 400 MiB cap**.
- Final observed root free space: **1,412,251,648 bytes** (about 1.32 GiB).
  `/tmp/opencode` filesystem free space: **281,481,216 bytes**.
- Public runtimes are preserved behind mode-0700 roots; their internal DB/key
  files remain 0600:
  `/tmp/opencode/schrott-public-smoke-lmm7oclw` and
  `/tmp/opencode/schrott-public-smoke-mmzjtqoc`.

Under `target/private-artifact-review-next-20261209/`:

```text
7445b240e1d82b13b1d600fbcb6f418e54eade23003ff1d928412619f8fe2387  configs/f7ebbb9e-final-authorized.json
30df2d17b112bb5cfad12051e92a0c1d97c9214a116521e32f51d247276290bf  configs/public-smoke-profile.json
664cd8d77a5a84764e15d97a9e2dce05444bfed9de1661d3bfa26d152b1d194b  verify_binding.py
d47dab9e3e72812b995b31a18642784f235a8448c8f61b9a665dbcfd6a3660d4  synthetic_release_audit.py
4ab14be3f1a7e4f4db329fada0c5a86e6fee8d45c38cafca9101bd3b3d2e3145  public_http_smoke.py
064f67dca5a53d6246a4f1252a130234fa1877fa5e8b6a504ac405bceef86fa1  evidence/f7ebbb9e-final-binding.json
9d67fa90d6442f8aaeaf2047174d256c2e98cfb8f792dbd2160374a8b7520bc7  evidence/f7ebbb9e-public-helper-guard-tests-v2.log
b88ae85e17a4a55218237dd99a91da4b37039845cf7601640f70249ca989e7a7  runs/f7ebbb9e-private-01/synthetic-results.json
58582794a3a3c01c5deb1e64369562400b9c005640716b108dec79fa580570e0  runs/f7ebbb9e-public-01/public-smoke-results.json
06a41af2f0272fe3684d1777c35919e4335d33b5cfb236374181c6f05cc3c40c  runs/f7ebbb9e-public-02/public-smoke-results.json
67a918f1ccd3938e56ba93055ff9e095639cf2523d6cf77e8a8e0d85ab5fa38b  evidence/f7ebbb9e-post-execution-resource-metadata.json
```

## Remaining release boundaries

1. The parent's green **PUR 116-history** and **MKM 206,132-history /
   139-ledger** public-copy probes are separate source evidence, not executions
   of this exact release binary by this reviewer. Neither fresh synthetic
   public seed boot nor ZIP/schema matching proves real-history migration
   equivalence. Public data/source/seed review remains with its owners.
2. The exact hardened rollout script, its tests, approval/config digests and
   effective maintenance/privacy configuration still require their independent
   operational review. This reviewer did not activate or approve them.
3. Before any authorized cutover: public maintenance/draining and **all** old
   private writers frozen before WAL-safe pre-cutover DB/key-or-recorded-absence/
   old-binary backups; compatible authenticated smoke, not health alone; and a
   durable matching **migrated DB/key pair before user writes**.
4. On failure keep maintenance on. An old-data rollback is only safe within the
   still-frozen window and requires coordinated offline DB/key/binary/sidecar
   handling. After user writes resume, use explicit forward repair/reconciliation,
   not silent stale restore that revives deletions/revocations.
5. Actual backup/access/expiry enforcement, production proxy logging and missing
   legal contacts remain owner facts/configuration gates; synthetic page checks
   do not establish them.

No production private account rows or key bytes were read/copied; no production
write, service/configuration change/restart, deployment, commit, Cargo/full
workspace build or shipping implementation edit was performed by this reviewer.
Nothing in this report authorizes production rollout or unfreezing traffic.
