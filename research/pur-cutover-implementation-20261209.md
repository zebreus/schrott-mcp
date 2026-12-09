# PUR Bonn transactional store cutover — implementation work

**Current source status, 09.12.2026: the atomic store and real ingestion routing
are implemented. The acceptance replay (R1) and damaged-control-state finding
(R2) are independently resolved for the final source hashes. Independent
verification passed 111 store tests and 22 adversarial tests. The owner's 11 recording-path tests and
37 read-only verifier tests pass. The earlier full workspace result of 966
passes applies before R2 and the exact v3 manifest addition; a new exact release
must run its own complete suite. No release or production repair is approved.**

## Implemented integration interface

```rust
pub fn record_pur_bonn_snapshot(
    &self,
    prices: &[NewPrice<'_>],
    acceptances: &[(i64, String)],
) -> Result<PurBonnSnapshotResult, StoreError>;
```

`PurBonnSnapshotResult` is re-exported from `schrott_mcp_store::public` and has
`usize` fields `recorded_prices`, `retired_hannover_prices`,
`retired_bonn_prices`, and `withdrawn_hannover_acceptances`.

The caller must completely resolve all 25 prices and all 24 material
acceptances before calling. The observation/cutover time is taken from the
price batch. The acceptance slice is a unique material-keyed final map, not
the sequential 25 direct plus fallback writes: material `kupfer-gemischt`
has `Annahme via kupfer-spaene-Ankauf`; `stahlschrott-scheren` has
`Annahme via eisenschrott-gussbruch-Ankauf`; `edelstahl-gemischt` has
`Annahme via edelstahl-v2a-Ankauf`; every other direct key has empty
conditions. No best-effort generic price or acceptance fallback is safe.

The store validates the complete mapping, source, metadata, units, positive
normalized values, consistent page date and dynamic note date. The first
successful batch creates fresh price observations rather than deduplicating
into the original Bonn history.

## Exact evidence capture

On 2026-12-09 at **01:58:43.254801 UTC**, a direct Python SQLite connection
used `file:/var/lib/schrott-mcp/public.db?mode=ro`, verified
`PRAGMA query_only=ON` read back as `1`, and used a read transaction.
Only the two public traders' complete current pointer/price rows and
material-acceptance rows, public material slugs, and counts of public article
ownership rows were read. No internal/account/key data or application DB
opener was used. The result still has the research report's exact 25 Hannover
and 26 Bonn pointers, 24 Hannover and 20 Bonn acceptances, and zero article
ownership/snapshot rows for these traders.

The compact public-only capture is preserved at
`research/pur-bonn-legacy-20261209.json`. It is historical input for implementing
the guards, not an already tested executable correction contract. Its observation
timestamps may now be stale after normal production scheduler runs.
Any changed or partial affected population requires a separately reviewed
manifest; it must not be interpreted as a fresh database.

Acceptance withdrawal disposition is specifically:
**“latest site-specific price-derived claim unsupported; no statement never
previously accepted”**. It is not proof of no earlier independent evidence;
the parallel historical research and release-owner review remain necessary.

## Historical owner handoff, 09.12.2026 06:18 UTC

The following describes the earlier interrupted state, superseded by the
implementation update below.

The separate provenance investigation completed its report before the limit:
`research/pur-acceptance-provenance-20261209.md`. Nineteen inspected pre-bad-run
public snapshots have no Hannover acceptance or price rows. The owner accepts
withdrawal of the unsupported current 24 precise positives to unknown as the
bounded evidence disposition, with full preimage preservation and the report's
coverage gaps; this is not execution approval or proof of exclusive ownership.

The parent prepared a snapshot adapter draft at
`research/drafts/pur-bonn-snapshot-adapter.rs`. It is deliberately outside
`crates/`, uncompiled and unregistered because its store method does not exist.
No successful registry -> record -> atomic retirement regression has run.

Next required work remains concrete: implement and test the single transactional
store method, full exact-row guard/preimage ledger, anti-replay protection and
the actual ingestion routing. Then independently review, recapture any changed
production preimage read-only, build a new exact candidate and repeat all
source/private upgrade/rollout gates. **Do not deploy the handler slug correction
alone:** it can leave 37 Bonn current keys and the old Hannover pointers.

## Implementation and recording-seam update, 09.12.2026

- `crates/store/src/public/pur_bonn.rs` owns the immediate transaction, exact
  full-row legacy guards, full preimage/postimage ledger, anti-replay contract,
  25 fresh Bonn observations, 25 Hannover pointer retirements, ten superseded
  Bonn pointer retirements and 24 positive-to-unknown Hannover withdrawals.
  The two still-offered unmapped Bonn grades and legacy acceptance keys
  9/14/17 remain untouched. Opening the DB creates tables only; the correction
  requires the validated first normal Bonn recording batch.
- The embedded complete v1/v2 contracts accept either the historical snapshot
  or a public-only 07:18 recapture. In v2 only the Hannover observation/
  ingestion/acceptance times advanced to `2026-12-09T03:16:39.003801808+00:00`.
  Mixed, later or partially changed populations fail closed. Both require
  91 Bonn and 25 Hannover retained observations; schema extensions are also
  detected by the full-row comparisons.
- The parent moved the adapter from `research/drafts/` to
  `crates/ingestion/src/traders/pur_bonn.rs` and routed the real `record()` seam
  exclusively through it. Catalog/metadata/date preflight is read-only.
  No generic best-effort fallback is used on failure.
- `pur_bonn_price_corrections.price_id` relationally annotates the 35 retired
  price observations. Original history is retained byte-equivalently. The
  packaged history SQL, companion skill and standalone SQL-tool description
  surface correction kind/reason instead of silently presenting retained
  Hannover observations as validated branch quotes.
- The actual registry -> fixture -> record tests were first red (4/4).
  All eight final seam tests are green, including the complete persisted
  25-price/24-acceptance payloads, exact two retained pointers, 65 synthetic
  noncurrent historical observations, unrelated canaries, 16 malformed
  outcomes, missing fallback, foreign/newer evidence, ledger rollback state,
  fresh DB, second run, later price change and the real packaged history query.
  Synthetic older rows model cardinality and preservation only; they are not
  presented as production historical values.

This supersedes only the earlier missing-implementation blocker. New exact
source/binary/private-upgrade/source-scope/operational approval and read-only
post-rollout verification remain mandatory. No production DB/config/service
was changed.

## Acceptance-only replay fix, 09.12.2026

The independent review's additional P2 was reproduced both by the reviewer and
the owner's ninth integration regression before correction. Generic
`set_acceptance` now starts an immediate transaction before checking the
persisted boundary and performing its upsert. Protection is scoped to the
24 typed material keys on the two affected branches, not a permanent ban on
Hannover or a change to unrelated acceptance semantics.

Hannover observation times must follow the cutover decision; Bonn times must
follow the latest typed batch. Existing protected rows require increasing
observation times and nondecreasing processing times, with processing no earlier
than the new observation. In particular `08:05/08:12 -> 08:10/08:15` remains valid.
Old/equal observations cannot become current merely by refreshing processing time.

A newer timestamp is not source proof. Newer independent evidence remains
available for owner review; the next typed batch refuses changed external state
rather than deleting it. UTC/date failures, restarts, cross-connection races,
rollback and unrelated-scope behavior are covered by the expanded tests.

Corrected author digests:

- `pur_bonn.rs`: `cac8d4e87b7808550dbbe066741740a843d9358e56172ccb7f2aa3acf45e08bb`
- `prices.rs`: `5eafd0065384b3e33d26a59a13dde3883e9b792fa82bf539b4ef9628f000fd59`

These are not an independent closure or a new candidate approval. The older
959-test workspace evidence applies to the pre-fix bytes only.

The final working-tree workspace run completed 09.12.2026 11:24 UTC:
966 passed, zero failed, 24 ignored; no source drift. Evidence:
`target/checkin-20261209-0717/post-acceptance-fix/workspace-result.json`,
test-log SHA-256
`86547d71741596892ee2329b058421762dd38d701d00224e28bd3a0308fd62ab`.
This verifies the corrected code, not later manifest revisions or built release
binaries.

## Damaged-control hardening and exact v3, 09.12.2026

Independent review closed R1 but reproduced a second bounded P2: replacing the
persisted batch control with `{}` in an owned fixture removed membership from
the old SQL filter and disabled the acceptance boundary. This requires damaged
or out-of-band modified ledger state; it is not an ordinary API/MCP input.

Applicable control now has its complete typed shape, catalog IDs, unique
24-key acceptance map, conditions, time fields and price payload validated
before the membership decision. Malformed applicable controls fail closed;
unrelated traders retain their generic semantics. This is structural damage
detection, not cryptographic protection against a privileged administrator
consistently forging the entire database.

The public-only [11:22 capture](pur-preimage-20261209-1119.md) was independently
compared by the owner: all 98 changes are the four Hannover timestamp fields,
uniformly `2026-12-09T09:19:55.610677740+00:00`. Normalizing those fields alone
reproduces the entire v2 branch row/count image. Supplementary history-by-source
counts were checked separately. The exact v3 contract was added for this one
complete population; mixed, foreign and later unreviewed populations still fail.

Final author digest for `pur_bonn.rs`:
`0908fe386b487ae2af29fc313d995501340fa9b88ab50c9bc7ed19ef77c52f37`.
`prices.rs` is unchanged from the R1 digest above. The author ran 111 store tests.
The owner ran all 11 recording regressions, including damaged-control rollback,
unrelated behavior, the exact v3 success and mixed-v3 refusal. All 37 independent
Python verifier tests pass, including Rust/Python manifest parity.

The verifier requires a real frozen pre-upgrade public database and real rollout
cutoff. Its full original-history comparison covers all 116 actual observations,
not the synthetic 65 older rows used only by integration fixtures. No production
verifier run or private public-data rehearsal is claimed by these unit tests.

The [final independent review](pur-atomic-review-20261209.md#final-closure--r2-correction-and-exact-v3-1149-utc)
closed R1/R2 and the saved exact v3 contract: 111 supplied store tests plus
22 independent adversarial tests passed. The owner rechecked all three final
store hashes against the reviewed values. No additional module change is
required by that review; exact-candidate and production gates remain open.
