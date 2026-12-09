# Pre-deploy owner gate: 316f7396

## Candidate and verified build evidence

- Full source commit: `316f73968e196532d437a7f9fc89463d69f03b30`.
- Source tree: `de0ebe1860bfda59923385e6ddda90c4ee68c00e`.
- Server SHA-256: `ac63f692e50bdd166f09cc37e9ee74331f3c0e08637bfc43702fba673e234b99`.
- Query-worker SHA-256: `543550e02fef13d1734896f58cef4b926d28c77ecdb98016521a2c3b775d115a`.
- Private release cycle: `target/predeploy-316f7396/`.
- Export matches all 8191 committed files. Locked/offline release build passed.
- Release-export workspace tests: 936 passed, 0 failed, 24 intentionally ignored
  live-network tests. Format gate and 8 wave/7 delta verifier contract tests passed.
- Probe manifest SHA-256:
  `6c7e9f2c0215fcccd8ed6087f9480c5bea6b5d6129523aa3f9a355fdb80ad056`.

The private boot probe is idempotent (72 initial seed writes, zero second-boot
writes); no price/material/trader population change was measured.

## Actual effective seed scope

The candidate includes existing, not-yet-deployed dossier work from `main`.
The effective scope is **72 rows**, not the single regression sample used to
start the probe. All 72 change notes; one Hannover PUR description and one Bonn
PUR telephone field also change. The automated probe explains every field from
the embedded seed, with no unexplained field or clear-directive violation.
An independent source/dossier audit is required before approving this scope.

The effective rollout target list is
`/tmp/opencode/plugin-release-316f7396-effective-slugs.json`, derived directly
from the manifest. The generated release-delta verifier covers all 72 rows.

## Exact-binary HTTP and confinement evidence

`site-policy/binary-http-smoke.json` records a synthetic fixture running copies
of the **hash-checked release binaries**, not only a Rust test router.
The copies lived in a disposable, executable temp directory so the worker could
actually execute after dropping to `nobody`; no production binary was replaced.

- `/plugin`, `/privacy`, `/terms`, `/support`: HTTP 200, no-store.
- Configured operator name and owner-confirmed Hetzner/Germany shown directly;
  intended 30-day backup retention remains explicitly unverified.
- ZIP: seven expected entries, generated schema, no synthetic credentials.
- Synthetic signup/PAT followed by real `schrott_query_sql` through the confined
  worker returned 3945 seeded traders.
- Private DB/key modes restricted; test terminated before the 15-second
  scheduler delay. Owned copies/fixture/key were removed. No production change.

## Prepared site policy, not installed

`target/predeploy-316f7396/site-policy/prepared-manifest.json` binds original and
proposed vhosts, profile, snippet and systemd drop-in by hashes. Original live
files must still match those source hashes before any installation.

- Scope is three canonical/www HTTP(S) blocks plus two legacy redirect blocks.
- Per-site access/error logging disabled; no unrelated vhost/global log changes.
- Root-controlled maintenance flag returns 503 at server scope.
- Full prepared nginx configuration passed isolated `nginx -t`.
- A separate isolated real `www-data` worker proved HTTP 200 -> flag -> 503 ->
  flag removed -> 200. No live `/run` flag or production listener was used.
- Profile retains blank address/contact and unverified backup enforcement.
  Its desired logging-verification flag may be applied only after actual
  scoped nginx installation/reload and effective-log verification.
- No global private umask: public DB/WAL must remain readable by the confined
  worker. Live internal DB/WAL/SHM must instead be restricted individually.

## Gate status

**BLOCKED for production.** The independent seed review approved 70 rows but
blocked Bonn's unsupported telephone overwrite and Wettenberg's renewed claim
of current numerical container fees. The owner re-read the operator pages and
corrected both dossiers additively in the working tree, preserving every old
Timeline note. The four dossier gates pass. Those corrections require a new
source commit, newly bound binaries and a fresh effective-delta audit;
`316f7396` must not be approved retroactively.

The private-artifact review confirmed exact binding and synthetic migration/
credential/key-pair restore, and independently demonstrated that an old binary
can answer health while authentication fails against the migrated schema.
A stale old-schema restore can resurrect deleted credentials. Its evidence is
useful but not overall approval of the blocked candidate.

Existing PUR price-location attribution is also under separate diagnosis; the
handler's `Bonn` module registers the Hannover slug. A company-wide purchase
claim is not a site-specific numerical price approval.

Site-policy review and hardened-cutover implementation/testing remain in
progress. The legacy rollout's live-backup/restart sequence must not be used
for this private-schema change.

Required sequence: exact-artifact/operational approval, root release lock,
verified public maintenance, stopped private writer, protected old DB/key/
binary backups, normal application migration, health/HTTP/schema checks,
protected matching migrated DB/key snapshots, normal scheduler and read-only
post-rollout verification, then explicit owner traffic unfreeze.

Logical deletions and physical WAL erasure remain distinct. Do not equate any
successful build or source review with completed proxy/backup enforcement,
ChatGPT-directory approval, a completed rollout or an untested rollback.

## Follow-up, 09.12.2026 06:18 UTC

Both original seed corrections were committed and pushed as `22612dab`.
The PUR location report confirms a separate inherited handler ownership error:
25 Hannover price pointers and 24 positive acceptance claims remain unsupported
at that precise branch scope. The source handler correction is tested locally,
but an atomic guarded data cutover is **not implemented**. It must not be
deployed alone. See `pur-location-owner-20261209.md`,
`pur-acceptance-provenance-20261209.md` and
`pur-cutover-implementation-20261209.md`.

Site-policy configuration review is bounded green; activation is still pending.
The independent operational review found a backup-directory durability gap.
The corrected fsync barriers pass 23 owner-run synthetic tests, but independent
re-review stopped at the usage limit. Original `316f7396` artifacts remain useful
historical evidence only; no approval JSON or production operation was created.
