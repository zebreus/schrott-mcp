# Pre-deploy owner gate: 2449673e

## Status: BLOCKED for current live preimage; completed build evidence retained

Published candidate on `main`:

- Commit: `2449673ef87bf504a2f4a9839f0042924a7b50dc`
- Tree: `d526ccc60dc5ace9ec7cfdcd2ed8b0ae4e931cbe`
- Exact export/build/probe scope: `target/predeploy-2449673e/`

Commit/push succeeded. This is source publication, not deployment approval.
Obsolete candidate `316f7396` remains blocked permanently for its own bytes.

## Completed source-level gates

- Atomic PUR cutover, replay boundaries, damaged-control hardening and exact
  saved v3 preimage independently reviewed: 111 store tests and 22 additional
  adversarial tests passed. Owner rechecked the three reviewed source hashes.
- Eleven real recording-path integration regressions passed, including original
  fixture-history preservation, rollback, v3/mixed-v3 and damaged-control cases.
- All 37 independent Python post-rollout verifier tests and 34 server tests pass.
  Bundle/standalone SQL guidance exposes correction reasons in retained history.
- Dossier owner gates, 15 seed tests, rustfmt and staged diff checks passed.
- Hardened rollout script: 23 supplied tests plus the separately documented
  12 independent durability checks. Script remains pinned to the blocked old
  candidate and must not be executed against production.

These are source/module checks. Earlier 959/966 full-workspace results do not
cover the final candidate bytes.

## Exact-candidate work started

The normal release cycle was launched with protected `umask 077`, disk-backed
temporary test storage and the candidate's full commit. It exports the Git tree,
builds the release server/worker, runs the complete exported workspace, performs
private boot/seed probes and generates new verifier expectations.

The earlier 72-slug effective list is only an input regression scope. The new
probe must measure its actual effective delta; no old field counts, binary
digests or test totals are transferred as approval.

Separately delegated:

1. A guarded private PUBLIC database rehearsal exercising the real live handler
   and `record()` on a consistent read-only-source backup, then comparing all
   116 original price observations with the post-rollout verifier.
2. Exact candidate dossier/source review, distinguishing byte-identical prior
   evidence from the corrected Bonn phone, Wettenberg fees and subsequent PUR
   attribution/service qualifications.

The boot probe alone does not exercise the PUR transition, which occurs only
on the first validated normal recording batch.

## Remaining mandatory gates

- Successful fresh release build/full workspace/probe with exact hashes and
  source/export/compiled-seed parity.
- Independent source disposition and measured effective seed-delta review.
- Real PUBLIC-copy PUR transition rehearsal bound to exported source.
- Fresh release-binary private schema/credential/matching-DB-key restore checks.
- Updated operational pins and exact-script/config/approval binding; no approval
  file until every required gate is actually green.
- Only then authorized maintenance/frozen-writer rollout; actual frozen backup
  and real rollout marker, normal scheduler, read-only post-rollout verifiers.

No production SQL write, deployment, service restart, nginx change or traffic
freeze/unfreeze has occurred.

## Reproducible-cache-only cleanup

Available space initially fell below the disk-gate threshold. Before launching the cycle,
the owner inventoried 443 obsolete `316f7396` **debug** library/object/build
executable cache paths. All hardlinks were proven inside that exact old debug
scope, all stats were rechecked before unlinking, and only the inventoried regular
files were removed. Freed 946,802,142 unique bytes; no directory was recursively
deleted. Archived release server/worker hashes were checked before/after and
remain unchanged. Source exports, SQLite snapshots, seed JSON and review/log
evidence were retained.

Inventory/result:
`target/checkin-20261209-0717/old-debug-library-cache{,-v2,-cleanup}.json`.
The manual space check then reported 8 rounded GiB available. The release cycle
was launched with its original disk gate unchanged; its final results are pending.

## Completed cycle audited at 17:17 UTC

The preceding launch notes are historical. The native completion notification
arrived; the owner then read the finished cycle log and bound manifest:

- All **8224** exported files match the candidate Git objects.
- Locked/offline release build passed.
- Server: `d728d695e02017b71a36065e0da81bd1894a200d5067bd3e8530a27bca19d463`.
- Worker: `33af340800613fde1099a7a5ec44c8cdde6143dc2cc2589623fb85a6c6422139`.
- Full exported workspace: **973 passed, zero failed, 24 ignored**, 13 suites.
  Log SHA-256:
  `6549bf6f432c00e118cb7f8d6c21efb0d25775931523b9d1b5b1ad652ea9c89c`.
- Probe manifest:
  `8e9ea4e5fd4d4d87801d3af1111aec738f2fc8973ba91cdc4c1a9183f5539dfa`.
- First/second boot seed writes **72 / 0**. Effective delta: 72 notes and one
  description, no phone overwrite and no unexplained changes. Worker read all
  72 scoped rows. Format and eight wave/seven delta contract tests passed.
- Independent source-input review is green: **69 unchanged plus three
  re-reviewed inputs**, not 70 unchanged. See
  `predeploy-2449673e-seed-review.md`.

The owner read the complete guarded public-rehearsal helper, reproduced its eight
local tests and reran the **frozen candidate verifier** on the saved actual
PUBLIC before/after copies using the actual 11:57 cutoff. It passed again:
Bonn 27/Hannover 0 current, Hannover 0 acceptances, 35 corrections, all **116
original actual price observations** unchanged. The external harness is linked
to byte-verified candidate source, not the release server binary; private-auth
binary/restore and operational gates remain separate.

### Why the candidate still cannot deploy

The normal old Hannover handler refreshed only its 98 timestamp fields at
15:22 UTC. The owner captured and compared the full public preimage read-only at
17:18 UTC. Candidate v3 must reject that changed population, and no production
write/old-backup restore is authorized to force a match.

An exact v4 source contract is being reviewed separately; it requires a new
commit/export/build/probe binding. The completed 973-test result and these binary
hashes are retained for `2449673e` only and must not be relabeled as v4 evidence.
