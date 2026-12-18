# Private release recheck preparation — 2026-12-09

**Later execution:** the explicitly authorized exact f7 private and public
binary checks are now recorded in
`research/predeploy-f7ebbb9e-private-review.md`. The preparation state below is
historical; it does not supersede that bounded result or grant overall rollout
approval.

## Disposition: READY HARNESS / PENDING EXACT FINAL BINARY

**No candidate is approved by this preparation.** The historical
`research/predeploy-316f7396-private-review.md` remains blocked. Candidate
`2449673e` is also **not the final private-upgrade target**: the parent reports a
new PUR refresh/preimage revision under review. No 244/316 candidate was booted
for this preparation, and no new private-upgrade/restore result is claimed.

The final candidate commit/tree, manifest and exact executable paths/digests
must be supplied and freshly verified before executing the prepared scenario.
Unchanged privacy source does not transfer an old executable's approval.

## New reusable harness

Owned directory: `target/private-artifact-review-next-20261209/`.
All current directories are **0700** and files **0600**; `runs/` is empty.
The historical scripts/artifacts were not edited.

- `verify_binding.py`: accepts a pinned config; independently checks the full
  exported Git blob/mode inventory, exact commit/tree, manifest digest, both
  executable digests, build/test/fmt/probe logs and compiled seed JSON bytes.
  It does **not** open any SQLite database/key or boot a candidate.
- `synthetic_release_audit.py`: adapts the retained completed historical
  scenario, parameterizing candidate/config/output and preserving its bounded
  boot/credential/restore logic. It requires `purpose=final_candidate`,
  `execution_authorized=true` and explicit `--execute-final`; both obsolete
  316 and 244 commits are rejected as final execution targets. Complete binding
  is recomputed before creating any fixture or running any executable.
- `configs/2449673e-preparation-only.json`: pinned binding-only config;
  execution is disabled.
- `configs/final-candidate.pending.json`: deliberately incomplete and
  unauthorized; fails closed until final paths/identities arrive.
- `original-*.py`: digest-checked provenance copies of the old harnesses.
- `README.md`: exact binding/final-execution commands and scope.

Outputs use exclusive creation and fresh run IDs, so a later run cannot
overwrite earlier evidence. The retained old executable is pinned to
`9e619ee754e12742574f732fe911e1c1c025b220f5a1f6e450e6f1673a24eee2`
and sourced only from the retained target fixture, not a production database or
key. Every boot checks its executable hash; the independent **9 s watchdog**
and **under-10 s** completion assertion remain ahead of the scheduler's 15 s
initial delay.

### Preparation checks actually executed

**18 harness guard/provenance/syntax tests passed**, with **zero candidate boots
and zero fixture runs**. They cover preparation/obsolete-candidate refusal,
pending/unauthorized-final refusal, manifest mismatch before Git operations,
path escape/symlink refusal, non-overwriting evidence, retained original hashes,
preserved fixture scenario, authorization/binding-before-fixture ordering and
the nine-second watchdog. These are preparation tests, not final-binary
migration tests.

No Cargo/full-workspace build, debug-test rebuild, candidate boot or network
ingestion was performed.

## 244 binding-only preparation evidence

```text
commit    2449673ef87bf504a2f4a9839f0042924a7b50dc
tree      d526ccc60dc5ace9ec7cfdcd2ed8b0ae4e931cbe
manifest  8e9ea4e5fd4d4d87801d3af1111aec738f2fc8973ba91cdc4c1a9183f5539dfa
server    d728d695e02017b71a36065e0da81bd1894a200d5067bd3e8530a27bca19d463
worker    33af340800613fde1099a7a5ec44c8cdde6143dc2cc2589623fb85a6c6422139
```

Independent checks passed:

- All **8,224 exported files**, Git blob contents and executable/symlink modes
  match that commit. Object-list SHA-256:
  `65c4a5a5898d545d5e0597e0f9548faac05b30bcc94284b478d5709a6c271476`.
- Manifest, server/worker and retained build/test/fmt/probe digests match.
  Logged commands use the exact exported source/target paths, locked/offline
  build/test invocation and exit zero.
- Retained workspace log: **13 suites, 973 passed, 0 failed, 24 ignored**.
  This is verified retained-log evidence, **not** a fresh workspace test run.
- All **16 compiled seed JSON files** match the manifest's byte digests and
  complete generated-file inventory. This checks artifact bytes, not seed
  factual correctness, PUR preimage freshness or semantic approval.
- All five private-store source hashes match the historical owner's P2 closure.
  This is continuity context only; the final binary still needs fresh checks.

Canonical preparation evidence:
`target/private-artifact-review-next-20261209/evidence/2449673e-preparation-binding-v2.json`.
The earlier `...-binding.json` is retained from before the additional explicit
legacy-binary identity guard; v2 binds the current verifier.

## Pending final execution

After the owner supplies and authorizes the exact final candidate:

1. Write a new complete final config, pinning full commit/tree, manifest digest,
   server/worker paths/digests and test summary. Do not relabel 244 as final.
2. Recheck that candidate's complete exported source/build/test/seed-byte binding.
3. Execute fresh synthetic old-legacy → **final exact release binary** migration:
   preserve fields/IDs/FKs and password/session/PAT/OAuth access/code/refresh
   operation, single-use semantics and account-deletion cascades.
4. Freshly capture/restore the matching migrated DB/generated-key pair; test
   missing/wrong/permissive key refusal and recovery with the original key.
5. Recheck busy-reader committed-migration recovery, old-binary health/auth
   incompatibility and stale-restore credential resurrection. Record bounded
   boots, executable/config/harness hashes and the final disposition.

No final candidate paths have been tested by this report. Source/seed/PUR,
public UI/ZIP/confined-query and operational/configuration gates remain
separate reviews. In particular public maintenance, freezing every private
writer, protected pre-cutover backups and a matching post-migration DB/key
snapshot must be independently approved before any production/unfreeze step.

## Preparation evidence identities

All paths below are relative to the new harness directory:

```text
664cd8d77a5a84764e15d97a9e2dce05444bfed9de1661d3bfa26d152b1d194b  verify_binding.py
d47dab9e3e72812b995b31a18642784f235a8448c8f61b9a665dbcfd6a3660d4  synthetic_release_audit.py
d85143d774b7b4a1743ff4d01b4c91eadcd2ab2e7db3e6557c52344aeb04c0a3  test_harness_guards.py
6b7dca5af0cfc1261cda3a4591e737b712ffe412158623d4596c74d6ecd87853  configs/2449673e-preparation-only.json
8a6f4824ed3e3beb49b311e5bfacee1a198c0f166e8348efabe86da658a5b68c  configs/final-candidate.pending.json
12d51f9285e0e26761e43aa2a42a757f9c88c208efd064be53b25fbed9a36254  evidence/2449673e-preparation-binding-v2.json
22d4182d00e0c2747ab8a7450e8e7869d11906b055d779cbc4965be0a306d69b  evidence/preparation-guard-tests.log
```

No production private account rows or key bytes were read. No production write,
service operation/configuration change, deployment, commit or implementation
edit was performed. No old review artifact was changed.
