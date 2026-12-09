# PUR Bonn transactional store cutover — implementation work

**DESIGN ONLY: implementation was interrupted by the agent usage limit.
No store module, schema wiring, replay guard or transactional repair exists yet.
This is not approval, deployment, or a production repair.**

## Proposed integration interface (not implemented)

```rust
pub fn record_pur_bonn_snapshot(
    &self,
    prices: &[NewPrice<'_>],
    acceptances: &[(i64, String)],
) -> Result<PurBonnSnapshotResult, StoreError>;
```

The proposed `PurBonnSnapshotResult` would be re-exported from
`schrott_mcp_store::public` and have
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

The store must validate the complete mapping, source, metadata, units, positive
normalized values, consistent page date and dynamic note date. The first
successful batch must create fresh price observations rather than deduplicating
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

## Owner handoff, 09.12.2026 06:18 UTC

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
