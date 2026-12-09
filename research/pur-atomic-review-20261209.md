# Independent PUR atomic store / cross-path review — 2026-12-09

**Latest disposition, 11:49 UTC: GREEN for the final pinned store bytes and exact
saved v3 guard. R1 and R2 are closed; see the final section. Earlier blocking
sections below are retained as history. This is not deployment/release approval.**

## Disposition: BLOCKED — R1, one reproduced P2 acceptance-replay gap

**No P0/P1 identified. One concrete P2 remains open.** The atomic price cutover,
its ingestion path and the history-query coupling otherwise passed the bounded
checks below. This is not approval of a predeploy candidate, a production repair
or a release. Candidate `316f7396` is not approved.

Scope: `crates/store/src/public/{pur_bonn.rs,mod.rs,prices.rs}`, the PUR ingestion
adapter/dispatch/tests, and the four plugin/server coupling files listed below.
Requirements/context: [location-owner report](pur-location-owner-20261209.md),
[acceptance disposition](pur-acceptance-provenance-20261209.md), and
[cutover interface](pur-cutover-implementation-20261209.md).

## R1 — P2: generic acceptance writer can replay a withdrawn Hannover positive

**Location:** `crates/store/src/public/prices.rs:2241–2273`
(`set_acceptance`), alongside `pur_bonn.rs:73–98` (the guard covers prices only).

After a valid atomic cutover withdraws the Hannover material rows to unknown,
the public generic acceptance API accepts their original, older timestamps and
recreates the positive claim. It does not consult the durable cutover boundary.
This bypass does **not** require raw SQL writes, changing price provenance,
changing a trader identity or tampering with the correction ledger.

Independently reproduced against the actual store API and a synthetic complete
v1 population, after successful retirement of all 25 Hannover prices and 24
acceptances:

```rust
assert_eq!(db.existing_acceptance(1096, 3)?, None);
db.set_acceptance(
    1096, 3, true, "", None, None,
    "2026-12-08T21:13:30.566058965+00:00",
    "2026-12-08T21:13:30.566058965+00:00",
)?; // unexpectedly succeeds after the 2026-12-09T08:00:00 cutover
assert_eq!(db.existing_acceptance(1096, 3)?, Some((true, "".into())));
```

The safety assertion expecting rejection fails with:

```text
STALE REPLAY ACCEPTED; current acceptance after replay: Some((true, ""))
```

Thus a stale acceptance-only backfill can publish the unsupported positive
again even though generic **price** replays are blocked. The next atomic
snapshot's exact-postimage check would reject this changed population; that
does not undo the already-published claim and can also block normal refreshing.

**Required resolution:** enforce a narrowly scoped, durable acceptance replay/
chronology boundary before the generic acceptance mutation. Preserve the ability
to surface genuinely newer independent evidence for owner review; do not ban
Hannover acceptance forever or turn unknown into `accepts=0`. Add regressions for
the exact stale Hannover replay and stale overwrites of the Bonn final acceptance
map, while preserving unrelated/new independent rows. Reverify corrected hashes.

Minimal existing-binary reproduction, with **expected nonzero exit**:

```sh
TMPDIR="$PWD/target/tmp" \
target/debug/build/pur-atomic-independent-review/ab9a821476d223f8/out/pur_atomic_independent_review-ab9a821476d223f8 \
  --exact tests::repro_stale_acceptance_replay_must_not_resurrect_withdrawn_hannover_claim \
  --nocapture
```

## Standards / implementation boundaries found sound

- **Transaction boundary:** `BEGIN IMMEDIATE` precedes evidence selection.
  Complete validation, retirement, acceptance withdrawal/replacement, new prices,
  correction preimages and postimage persistence share one transaction.
  Both supplied failure injection and an independent final-ledger-update failure
  restore prices, pointers, acceptances, ledgers and `sqlite_sequence`.
- **Exact guards:** only complete v1/v2 preimages or genuinely empty PUR scope are
  accepted. Current pointer identity/time, every affected price field, material
  slug, all acceptance fields, article-owner/snapshot absence and **91 Bonn / 25
  Hannover historical totals** are bound. A partial scope retaining history is
  not mistaken for fresh. No best-effort deletion or restoration is attempted.
- **Full affected preimages:** the ledger retains current pointer/price rows and
  acceptance rows with original values, plus scope/history counts. It is not
  claimed to copy the contents of all 65 untouched non-current Bonn observations.
- **Generic price APIs:** the new guard runs before deduplication. Independent
  checks reject both known PUR URLs through `record_price` and
  `record_price_snapshot`, before/after cutover and on fresh scope; the article
  API also refuses the wrong typed scope. Foreign-source deduplication cannot
  overwrite an existing current Bonn PUR observation.

## Spec / cross-path and history findings

- The first legacy cutover creates **25 fresh Bonn observations**, retires exactly
  **25 Hannover + 10 superseded Bonn pointers**, withdraws **24 Hannover positives
  to row absence**, and retains the two still-offered unmapped Bonn pointers.
  Final Bonn current count is **27**, not 25 or 37.
- All **116 original synthetic observations** (91 Bonn, 25 Hannover) retain their
  original IDs, trader assignments and fields. Trader identity/service sentinels
  and unrelated current-price/acceptance canaries survive. Later unchanged-value
  refreshes touch only contract-created current IDs; changed values append new
  observations rather than deduplicating into original history.
- `pur_bonn_price_corrections.price_id` relationally labels **25**
  `misattributed_branch` and **10** `superseded_mapping` observations, with exact
  original affected row preimages and qualified reasons. History remains present
  with original trader IDs/published flags; those flags are not source approval.
- Actual ingestion recording independently accepts a later page-date change,
  transports matching date/notes without appending duplicate unchanged rates,
  then appends exactly one changed Millberry observation and emits one jump
  canary. Original history remains unchanged. Regressed page dates and excessive
  timestamp precision fail without writes.
- New independent Hannover acceptance evidence is preserved, not silently swept
  away; the next typed snapshot fails closed. This intended safeguard does not
  resolve R1's acceptance of an **older** replay in the first place.
- The final supplied ingestion fixture now has 65 explicitly synthetic non-current
  Bonn observations and the pinned 91/25 totals. Its eight compiled tests cover
  the 16 invalid outcomes, missing fallback, exact persisted 25-row payload and
  24-key final map, exact two retained pointers, correction labels, unrelated
  canaries, history preservation and ledger-inclusive rollback state. Earlier
  bounded-review coverage gaps are materially addressed; guards were not relaxed
  to accommodate the fixture.

## Bounded plugin / SQL-history coupling

No additional concrete P0/P1/P2 found in these changes:

- The packaged history example uses `LEFT JOIN ... ON c.price_id = p.id`,
  retaining unannotated observations while surfacing `correction_kind` and
  `reason`. The correction table's primary key prevents join multiplication.
- The real packaged SQL executes on the post-cutover synthetic DB and exposes
  Hannover's `misattributed_branch` label/reason in the supplied ingestion test.
- Downloadable skill, generated schema guidance and standalone SQL-tool
  description distinguish retained observations from validated original-location
  quotes; absence of a correction entry is not independent source proof.
- Schema export remains DDL-only, and the seven-file ZIP contract is unchanged.
  No new focused MCP tool was introduced.

## Fresh execution evidence

| Independent execution | Result |
| --- | --- |
| Supplied store library suite, locked/offline | **100 passed** |
| Final supplied PUR ingestion seam suite, locked/offline | **8 passed** |
| Additional external Rust adversarial suite | **8 passed, 1 failed — R1** |
| R1 rerun directly from the compiled test binary | **1 failed — same reproduced behavior** |
| Existing server binary: plugin tests + MCP tool-guidance tests | **4 passed** |

These are real Rust runs, not the earlier Python contract reconstruction. The
ingestion run at **07:43:26–07:43:28 UTC** records identical before/after source
hashes. The server coupling run at **07:45:48 UTC** records identical coupling
hashes and its exact test-binary digest. The parent's complete 34-server-test
claim and full-workspace background result are not substituted for this evidence.

Artifacts are under `target/review-temp/pur-atomic-20261209/`; `evidence.json`
binds all logs, harness inputs/lockfile, source snapshots and the independent
binary. Relevant SHA-256:

| Artifact | SHA-256 |
| --- | --- |
| `evidence.json` | `b6e201e0373f92ad71ac0fea9e7fee8dc8e577210e5c1d0db654a0e7671160eb` |
| `store-supplied-tests-rustup.log` | `b1c0ea38923c2daaccb171d7b93ca8894a00f2571f52710e8eb90482e0c0f34b` |
| `independent-adversarial-tests-run3.log` | `f08de05a9a37b412507488f2815691b1484ebb9f0b2e0910f657f492d009a97f` |
| `stale-acceptance-repro-direct.log` | `a6b2b9f33195b537b0e21df7b4be7baf5f6cb5958f30915eb108d52e179c4836` |
| `ingestion-supplied-tests.log` | `59927faf4f40b0d8cd296b3def06b74f2d37098a6d2c0db5d991d98929602210` |
| `coupling-tests-direct.log` | `b2dec8d01042bbc669b28fa6124b94ec0337344def253befc52731d1ab3fdc55` |

### Frozen reviewed inputs — 07:46:43 UTC, `main`

Paths are relative to the repository root.

| File | SHA-256 |
| --- | --- |
| `crates/store/src/public/pur_bonn.rs` | `6017e5c627a9150852f7b5221dacb16987f1bbc5fc16637636b04f7cc405bfdc` |
| `crates/store/src/public/mod.rs` | `22eed3cfff725b3d8629103a852cdd0c4a0469e41577766a14594eeee2e3bd4a` |
| `crates/store/src/public/prices.rs` | `11a66a424d110963dfcb6096eeb8b52969fd28d77755e999a31d8bcb5176094c` |
| `crates/ingestion/src/traders/pur_bonn.rs` | `0f96f803ef7f4aa219f4069bff1190e437a3ceec648d51191e3c7389c540d1c1` |
| `crates/ingestion/src/traders/mod.rs` | `78f1d5cdf6c62b790a2a9e7363f9deadc751075c6735ea347b035a7a0bbf0601` |
| `crates/ingestion/src/traders/pur_bonn_tests.rs` | `8669b2c7ba41192e3471e672a69b8cdb2cf99d0962ac9e7df496c1ffc6a63c4b` |
| `plugins/schrottindex/skills/schrottindex/SKILL.md` | `f094f209306d37bf0c95b11b00c2030f5dbc012a8832f5e140caf3be4ff2d3ee` |
| `plugins/schrottindex/skills/schrottindex/references/queries.sql` | `9030455776a8f437f2ed1291720aba5b8d92aac36240b0a1b36853fc610b4f08` |
| `crates/server/src/plugin.rs` | `cfadcbf2bc0ffce3d65936f9b4fa7238d5cb5c7a22d4151815c05e65306959ee` |
| `crates/server/src/mcp/tools.rs` | `46d189fb1f42ed784e784e120906524b747ee24587070ad240f0aef2f8e2b359` |

No production database was needed or opened. No live service/configuration,
production key/account data, rollout, source edit or commit was performed.
Only this report and ignored synthetic review artifacts were written. Builds
reused the root target; direct test-binary runs avoided the later Cargo lock.

**Overall release remains pending/blocked:** resolve R1, reverify corrected exact
bytes and the final full-workspace evidence, then build/probe/source-review a new
exact candidate and repeat binary/private-upgrade/operational gates. None of the
module results above approves obsolete pins, a live repair or traffic reopening.

## Final frozen-source binding — 07:50 UTC

**Disposition unchanged: BLOCKED by R1/P2.** All ten reviewed hashes in the table
above still match the active working files, the completed workspace source
manifest, and the fresh independent harness's before/after bindings.

Independently verified the supplied
`target/checkin-20261209-0717/workspace-tests.log` SHA-256:
`00cee1bcd15a422b8bb5e85c9382c6f56c4b58b4dcc1e78aeb9af74679bf918f`.
Its 13 result summaries total **959 passed, 0 failed, 24 ignored**; the supplied
native completion/result records exit **0**. I additionally rehashed all
**4,227 files** in `workspace-source-before.json` at **07:49:37 UTC** and found
**zero drift**. The ten reviewed files are an exact matching subset. This checks
the completed run's evidence and current source binding; it is not a second
independently executed full-workspace run.

With the Cargo lock released, freshly rebuilt/reran the independent harness
locked/offline using the **existing root target**, at **07:48:58–07:49:00 UTC**.
It again produced **8 passed, 1 failed**, exit **101**, with the same concrete
`STALE REPLAY ACCEPTED; ... Some((true, ""))` assertion. All ten source hashes
were unchanged before/after. The failing regression lives in the separate
ignored review harness, explaining why the ordinary 959-test workspace suite
can be green while R1 remains reproducible.

Latest bindings under `target/review-temp/pur-atomic-20261209/`:

| Artifact | SHA-256 |
| --- | --- |
| `independent-frozen-final.log` | `abbbaab85b0e5094de35ad6df129f06e0b6c251aea3fcf9cdb55cde6da3b5415` |
| `final-harness-bindings.json` | `4ee546c98d50a2f90aa4ae581120971572de93ed22e7f7fda1f376012a5a7da5` |
| `final-workspace-binding.json` | `c58d50d7d13b65a26858d625684265483ecb6c42771bb0e86a45409e8daa01ac` |
| `final-evidence.json` | `5971548d8ad0a8e583fc892385118b0994397928ae1012d4c2b808405f0b55fb` |

`final-evidence.json` binds the fresh harness/lockfile/binary and repeats the
exact ten source hashes. No source, production state or release pin was changed.
**The workspace result is working-tree source evidence only: neither R1 nor the
new-candidate, release-binary, private-upgrade or operational gates are cleared.**

### Late consistency check — new regression appeared at 07:51 UTC

The final check at **07:51:06 UTC** detected a subsequent change:
`crates/store/src/public/pur_bonn.rs` now had SHA-256
`20979a94a3870acd31105678c8f47f6b4942bdec4aaf5970aa13c4b129ffcb31`.
Compared with the frozen snapshot, this adds only
`pur_bonn_r1_stale_acceptance_replay_must_not_resurrect_withdrawn_hannover_claim`
inside the test module. The runtime implementation and `prices.rs` were
unchanged; the other nine reviewed file hashes still matched.

This is a useful new safety regression, **not an implemented R1 correction**.
The independently reproduced runtime gap therefore remains open at this observed
snapshot. The 959-pass workspace record and 4,227-file no-drift verification above
are explicitly bounded to the earlier manifest/time; they must **not** be claimed
as green evidence for this subsequent test-tree revision. No fresh suite result
for the added test is claimed here. A corrected/frozen follow-up must be rehashed
and reverified before any final module sign-off.

## Independent runtime-fix reverification — 11:29 UTC

**R1 RESOLVED for intact-ledger API use.** The original ordinary generic-API
replay no longer reproduces after a fresh link. **Module disposition remains
pending a new P2/R2 malformed-control-state finding or its explicit scope
disposition below.** This supersedes the earlier open-R1 status, not any release
or production-preimage gate.

### Freshly verified correction

`set_acceptance()` now acquires `BEGIN IMMEDIATE` before reading the replay
boundary and keeps proof/upsert/commit in one transaction. The 24 persisted
material IDs are protected for each affected branch, including shifted catalog
IDs. Hannover uses its original withdrawal boundary; Bonn uses its latest typed
snapshot boundary. A protected write must advance observation time and cannot
rewind processing time or process an observation before its own observation time.
The guard correctly does **not** compare a new observation against the previous
processing time as though those were the same coordinate.

Independent fresh executions:

| Suite | Result |
| --- | --- |
| Complete supplied store library suite | **106 passed** |
| Supplied actual PUR ingestion seam suite | **9 passed** |
| Original external harness, including the former failing R1 repro | **9 passed** |
| Expanded external chronology/fault suite | **16 passed, 2 failed — both R2** |

The first three ran **07:59:36–08:00:07 UTC**; expanded runs at
**11:22:31–11:25:27 UTC** retained identical before/after hashes for all ten
reviewed files. The expanded passes independently establish:

- All **48** protected Hannover/Bonn material keys reject old/equal observation
  times even with a newer processing time, including equivalent UTC spellings.
- **08:05 / 08:12 → 08:10 / 08:15** is accepted for both branches; equal processing
  time with a strictly later observation is also accepted. Regressions of either
  coordinate and processing-before-observation fail without partial writes.
- Missing/invalid/excess-precision/non-UTC timestamps and malformed existing
  timestamp metadata fail without mutating state.
- Reopening a separate handle preserves protection. A later Bonn refresh does
  not incorrectly move Hannover's withdrawal boundary.
- Legacy keys outside the final 24-key map, unrelated traders and pre-decision
  scope retain their generic semantics. Shifted material IDs are protected by
  their actual persisted IDs, not production-specific numeric constants.
- Injected `RAISE(FAIL)` rolls back earlier trigger side effects to prices,
  correction state and `sqlite_sequence`, for both Hannover and Bonn.
- **16 barrier-started races**, using two independent public DB connections
  across both branches, always retain the newer independent row.
- New independent evidence remains visible; the next typed snapshot fails
  closed and does not erase it. Original price-replay, history, date-change and
  jump-canary checks continue to pass.

### R2 — P2: structurally malformed persisted scope metadata disables the guard

**Location:** `pur_bonn.rs:116–129`, particularly the `json_each(...acceptances)`
filter followed by `None => Ok(())`.

**Prerequisite / limit:** this is a damaged or out-of-band modified durable ledger,
not an ordinary timestamp-only API replay. The synthetic tests explicitly change
the public DB ledger using fixture SQL. No validated snapshot API was shown to
produce this malformed state, and no read-only MCP caller is shown able to write
it. This is distinct from the original R1, which needed no ledger modification.

After a successful fresh or full pinned-legacy cutover:

```sql
-- Fault injection against an owned synthetic fixture ONLY.
UPDATE pur_bonn_cutovers SET latest_batch_json = '{}';
```

Calling the real `set_acceptance()` with the old Hannover material-3 observation
and a newer processing time then returns `Ok`, recreating the unsupported
positive. The same damaged-ledger test accepts the stale Bonn material-3 replay.
The existing cutover row and branch identities remain present.

The confirming test records:

```text
damaged persisted scope allowed legacy acceptance replays:
[(1096, Some((true, "stale after damaged legacy scope"))),
 (1438, Some((true, "stale after damaged legacy scope")))]
```

Invalid JSON (`not-json`) correctly errors, but valid JSON with the required
scope structure missing (`{}`) yields no matching key and is treated as an
ordinary unprotected scope. Thus the intended malformed-metadata fail-closed
property is incomplete for durable control metadata.

**Resolution/disposition needed:** distinguish an absent cutover/unprotected
material from an existing cutover with an invalid/incomplete scope contract.
Fail closed for malformed applicable control metadata while preserving unrelated
valid scope. Add shape/completeness regressions, or explicitly disposition
corrupted ledger metadata as outside the supported contract before claiming the
broader malformed-state safety/approval requested here. The verified ordinary
R1 chronology correction should not be reverted.

### Corrected hashes and format-only boundary

| File | Independently tested SHA-256 |
| --- | --- |
| `crates/store/src/public/pur_bonn.rs` | `cac8d4e87b7808550dbbe066741740a843d9358e56172ccb7f2aa3acf45e08bb` |
| `crates/store/src/public/prices.rs` | `5eafd0065384b3e33d26a59a13dde3883e9b792fa82bf539b4ef9628f000fd59` |
| `crates/ingestion/src/traders/pur_bonn_tests.rs` | `689fff3ac1c236b27c10c5677bf4d966747139786f1a9edf619a055e44794f2b` |

The other runtime/coupling hashes match the earlier table, except for the
separately inspected **format-only** module declaration move in
`crates/store/src/public/mod.rs`:

- Tested/runtime-suite hash:
  `22eed3cfff725b3d8629103a852cdd0c4a0469e41577766a14594eeee2e3bd4a`.
- Current reviewed formatting hash:
  `fc31f1d8d05db9184ef075df866975402e44b0b9a36751b3175e7b582d2ec88f`.
- Exact difference: move `mod pur_bonn;` after `pub mod prices;`; no runtime
  implementation change. Both bindings are preserved, not silently equated.

Independently checked the supplied post-fix workspace log at
`target/checkin-20261209-0717/post-acceptance-fix/workspace-tests.log`:
SHA-256 `86547d71741596892ee2329b058421762dd38d701d00224e28bd3a0308fd62ab`;
summaries total **966 passed, 0 failed, 24 ignored**, with recorded exit **0**.
Its ten reviewed hashes match the runtime-test inputs. Rehashing all **4,227**
manifest files found exactly the one subsequent format-only difference above.
This is verification of the supplied workspace evidence, not a second full
workspace execution by this reviewer. It does not include the external R2 tests.

### Persistent reverification evidence

Paths are relative to `target/review-temp/pur-atomic-20261209/`.

| Artifact | SHA-256 |
| --- | --- |
| `r1-fixed-store-tests.log` | `bdbfd0a3512e40b25186be3d64e294a25dbdcaca082a33a6f35392874e35c00f` |
| `r1-fixed-ingestion-tests.log` | `c16204ca796cf544d1dbb70b9587cbf6ff0ae6bbae3aec8450894dde6ab2d2cc` |
| `r1-fixed-original-harness.log` | `6e67a4694227a8d9699ff4d87e26921ed2af89bd6870938f14d0e34b578526ec` |
| `r1-r2-confirmed-adversarial.log` | `968be0f62a91fa77af36561ea0a971e3c315b0063521fdef4579307f03501924` |
| `r1-runtime-reverification-evidence.json` | `f6801c48bb8aa9b58e68e78248143b17384aac5f6eb2cc85bcd8cc9b4e81cff2` |

The final JSON binds all ten tested/current source hashes, both source boundaries,
the complete external harness/lockfile/binary and intermediate run/workspace
bindings. Reproduction uses the existing root target:

```sh
PATH=/root/.cargo/bin:$PATH TMPDIR="$PWD/target/tmp" CARGO_TARGET_DIR="$PWD/target" \
/root/.cargo/bin/cargo test \
  --manifest-path target/review-temp/pur-atomic-20261209/harness/Cargo.toml \
  --locked --offline -- --nocapture
```

No source or production state was changed by this review; only this report and
ignored synthetic artifacts were written. No new Rust target/cache was created.
**No candidate, v3 production-preimage contract, live repair, release binary or
private-upgrade approval is granted.** The pre-fix 959-test result remains
historical; any later exact candidate/export must supply its own fresh gates.

## Final closure — R2 correction and exact v3, 11:49 UTC

**GREEN — R1 and R2 independently resolved for the exact store hashes below.
No new concrete P0/P1/P2 finding identified in this final bounded review.**
This supersedes all earlier open-R1/R2 and pending-module dispositions in this
report. It approves the reviewed source module and saved v3 guard only, not a
candidate binary, current live database state, repair execution or deployment.

### Final exact bytes

| File | SHA-256 |
| --- | --- |
| `crates/store/src/public/pur_bonn.rs` | `0908fe386b487ae2af29fc313d995501340fa9b88ab50c9bc7ed19ef77c52f37` |
| `crates/store/src/public/prices.rs` | `5eafd0065384b3e33d26a59a13dde3883e9b792fa82bf539b4ef9628f000fd59` |
| `crates/store/src/public/mod.rs` | `fc31f1d8d05db9184ef075df866975402e44b0b9a36751b3175e7b582d2ec88f` |

These hashes matched before/after the fresh **11:43:15–11:43:56 UTC** store/original
harness runs and **11:47:01–11:47:08 UTC** expanded harness run, and again during
final evidence binding. The formatted `public/mod.rs` bytes are included in this
fresh execution evidence, rather than being silently equated with the old hash.

### R2 closure and R1 continuity

The applicable branch's control row is now selected first. A typed, object-only
fingerprint validator rejects missing/duplicate/unknown fields, incorrect scalar
or tuple types, incorrect 25-price/24-acceptance populations, invalid catalog
scope/conditions, invalid/nonmidnight publication time and inconsistent control
chronology **before membership lookup**. `{}`, empty/missing acceptance arrays
and both original R2 repros now reject without changes. An otherwise unprotected
material of an applicable branch cannot bypass malformed-control validation;
unrelated traders remain outside that control scope.

With valid control metadata, the R1 behavior remains correct: old/equal
observations cannot be rescued by newer processing times; independent observation
and processing coordinates advance pairwise; **08:05/08:12 → 08:10/08:15** remains
accepted. Equivalent valid UTC spellings/JSON whitespace remain usable. Newer
independent evidence survives and makes a later typed snapshot fail closed.
The existing shifted-ID, restart, rollback/sequence, generic price replay,
history/date/canary and **16 two-connection race-round** checks all still pass.

**Integrity boundary:** this validates structural/control consistency and the
reviewed catalog scope. It does not authenticate arbitrary SQLite contents,
prove independent source support from timestamps, or promise resistance to a
privileged administrator consistently forging otherwise valid control/data.
No such forgery-resistance or read-only-MCP write capability is claimed.

### Exact v3 closure

Independently checked saved PUBLIC capture
`target/pur-preimage-20261209-1119/capture.json`, SHA-256
`36387729b2517ab8eb67b6f5e41cf747dc1e85c8add46e4a0079b1b1604feeea`,
against the expanded v2 reference and the unchanged compact legacy row inputs.
Exactly **98** field changes exist, all Hannover:

- 25 price `observed_at` and 25 `ingested_at` fields;
- 24 acceptance `observed_at` and 24 `updated_at` fields;
- all advance uniformly from the pinned v2 time to
  **`2026-12-09T09:19:55.610677740+00:00`**.

All other captured fields, types and exact binary64 values match; Bonn's entire
reference image is unchanged. History totals remain **91 Bonn / 25 Hannover**.
The v3 addition is one explicitly named complete-image equality, not a timestamp
range or a weakening of field/population guards.

Independent synthetic v3 tests accept that exact image, record v3's manifest ID,
retire **25 Hannover + 10 Bonn** pointers, withdraw **24** Hannover positives,
preserve the two still-offered legacy pointers and all original fixture history,
and retain the **35** relational correction labels. Mixed v2/v3 timestamps,
uniform unlisted times **one nanosecond either side**, modified values/source/
publication/conditions/pointers, changed Bonn timestamps and missing history
are rejected with unchanged full state. Identical replay is inert.

This approves the **saved exact v3 input contract**, not a fresh live-production
measurement. A later scheduler refresh or any other changed production preimage
must still be refused until separately reviewed; this review did not open a
production database or revalidate live operator content.

### Fresh final execution and persistent evidence

- **111 supplied store tests passed**, zero failures.
- The prior **18-test external suite passed**, including both formerly failing
  R2 assertions and the original R1 repro.
- The final expanded external suite passed **22 tests**, zero failures. It
  includes those 18, so they are not counted twice.
- Independent saved-capture comparison verified the exact 98-field v3 delta.
- The parent's 11 ingestion integration and 37 Python verifier tests remain
  separately owned evidence; they were not independently rerun or represented as
  this reviewer's executions here.

Artifacts under `target/review-temp/pur-atomic-20261209/`:

| Artifact | SHA-256 |
| --- | --- |
| `final-r2-v3-store-tests.log` | `d4fe8829592684f5730c3492e49d037f8950c5408feae92b88f9ce4730b86230` |
| `final-r2-v3-original-external.log` | `03a24bf56c1e6a6dcba0635cf2a8282f98e5e7d33013378e5443176f16a3fb8b` |
| `final-r2-v3-expanded-external.log` | `7107c7aba838c55109149d071889a64a686684239daa95d639ae56ae2c5def55` |
| `final-v3-capture-check.json` | `3b1f6c5156abaa4411e8432cbc6e4b81adde542ea450a6b105296597ffbdf7c4` |
| `final-r2-v3-review-evidence.json` | `754037cd48828e8d353e66a132f6b6391103c3be09691962089cef63d2a02a77` |

The final JSON binds source hashes, before/after run manifests, the comparison
script, complete external harness/lockfile and rebuilt test-binary digest.
All Rust runs used the existing root target and offline dependencies. Only this
report and ignored review artifacts were changed; no source edit, production
write, production account/key access, commit or deployment was performed.

**Release gates remain separate:** no approval of obsolete candidate `316f7396`,
a new exact candidate/build, release binaries, private-upgrade behavior, final
workspace/export evidence or traffic reopening is inferred from this module
closure. Those must be verified against their own final exact artifacts.
