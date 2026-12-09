# Independent bounded PUR ingestion review — 2026-12-09

## Disposition: PARTIAL — no new concrete P0/P1/P2 ingestion finding

Reviewed only the new ingestion adapter, its recording dispatch and its tests,
against [location ownership](pur-location-owner-20261209.md) and the proposed
[cutover interface](pur-cutover-implementation-20261209.md).
The parser, HTML and historical JSON were read as contract context.
**The store implementation was not reviewed or awaited. No Rust build/test was
run, and no compiled-green, atomic-repair or release approval is claimed.**
The parent's earlier four red seam tests are reported evidence, not a result
independently reproduced here. Five seam-test definitions are now present.

Reviewed on `main`, HEAD `fb131aa97b6e95d09bf5d0099c6884502a25b8d5`,
at approximately **07:28 UTC**:

| Reviewed ingestion file | SHA-256 |
| --- | --- |
| `crates/ingestion/src/traders/pur_bonn.rs` | `0f96f803ef7f4aa219f4069bff1190e437a3ceec648d51191e3c7389c540d1c1` |
| `crates/ingestion/src/traders/pur_bonn_tests.rs` | `e5ddaf3c7cb25227ab07464e61748ea35c4c85165d1957947615bd302574b9cf` |
| `crates/ingestion/src/traders/mod.rs` | `0b8e37e89916ba5744649212c29d5471bdfe078d88b628decd2eff78a1571716` |

## Standards / local safety inspection

No concrete standards/safety violation identified in these changes:

- `pur_bonn.rs:29–47` rejects wrong source, non-success HTTP, incomplete count,
  incompatible acceptance/enrichment payloads, and missing/invalid/future dates.
- Before the sole mutating call at `:136–138`, the adapter resolves the trader,
  every priced material and every fallback material, normalizes units and reads
  prior prices. Missing catalog dependencies abort instead of best-effort writes.
  There is no generic `record_price`, `set_acceptance`, contact update or SQL
  write in this preflight. This is a **static call-structure check**, not a
  dynamically verified store transaction/rollback claim.
- Existing unit normalization and fallback definitions are reused. The adapter
  does not add another independently maintained material mapping.
- `mod.rs:617–627` rejects this exact PUR URL under any other handler slug before
  generic recording, and sends the Bonn slug exclusively to the atomic adapter.
  An adapter/store error is returned; there is no generic fallback afterward.

## Spec / ownership, precision and ordering

- **Ownership:** the adapter resolves the Bonn slug from the catalog, rather than
  moving historical Hannover observations or trusting a caller-supplied trader
  ID. No Hannover identity, description, service or negative acceptance mutation
  is requested by the adapter.
- **Provenance/time:** every prepared row uses the exact PUR URL,
  `haendler_angabe`, `published=true`, actual supplied observation/ingestion time,
  explicit page `published_at`, and `published_at_basis=page_stated`
  (`pur_bonn.rs:111–132`). It forwards the parser's dynamic label, not a new
  hardcoded date, and does not infer a date from a price change.
- **Acceptance ordering:** `:90–104` folds direct writes and then each row's
  fallbacks in source order; only afterward is the final material-keyed map
  sorted/collected. For the actual fixture order, 25 prices cover 22 direct
  materials and produce **24** unique acceptances. Exactly three conditions are
  nonempty: `kupfer-gemischt` via `kupfer-spaene`, `stahlschrott-scheren` via
  `eisenschrott-gussbruch`, and `edelstahl-gemischt` via `edelstahl-v2a`.
  The later V2A-Späne fallback correctly replaces the preceding V4A fallback.
- **Mapping:** independent fixture reconstruction matches all 25 reviewed
  material/variant/amount/unit contracts. Four unmapped/process grades remain
  skips, not withdrawal directives. The 14 overlapping, 12 old-only and 11
  new-only Bonn keys reconcile to **27** retained/new keys only if the two
  still-offered unmapped legacy grades are preserved and the other ten retired.
- **History/canaries:** the adapter supplies fresh observation time and does not
  itself rewrite history. Jump canaries compare against the pre-write Bonn
  material/variant, only with matching currency/unit and a positive baseline
  (`:74–87`); they are returned only after the store call succeeds.
  Exactly-25 fail-closed validation replaces generic count-drop/growth warnings
  for this bounded snapshot. Fresh history on first cutover, subsequent
  deduplication and replay protection remain store obligations, not established
  by `recorded = rows.len()`.

## Meaningful tests present; completion evidence still required

The five tests use the real registry/HTML-outcome/`record()` seam and owned
synthetic DBs. Their assertions meaningfully cover wrong-branch retirement,
27-key reconciliation, fresh first observations, unchanged old fixture rows and
trader identities, idempotent retry, a later changed-price/jump canary, fresh DB
operation, eight malformed outcomes, two conflicting legacy preimages and refusal
of the old Hannover owner. These are stronger than checking a handler constant.

Before calling this path verified, close these **coverage/integration gaps**;
they are not findings that the unfinished store already violates its contract:

1. Run the compiled seam tests once the store exists. The adapter itself does
   **not** validate the exact 25 unique keys, all numeric/metadata contracts or
   label/date agreement; the specified store must reject those atomically.
   In particular the altered-variant mutation currently depends on that guard.
2. Assert the **persisted** 25-row key/value/unit/source/date/note contract and
   the complete 24-key acceptance/conditions map, not only cardinalities.
   Assert the two specific still-offered legacy keys, not just a count of 27.
   Parser-only assertions and a correct preparation model cannot prove storage
   preserved these fields.
3. Exercise a missing **fallback** material, bad HTTP/explicit acceptance payload
   and invalid date as fail-closed cases. The present missing-material case
   changes the first priced material; it does not exercise fallback resolution.
4. Seed at least one **non-current historical observation** and unrelated
   current/acceptance canaries. The current fixture reconstructs the 51 current
   legacy observations, not the older non-current history. Its broad history
   comparison is useful but cannot protect history that was never inserted.
   Include persistent correction/replay state in final store rollback tests;
   the ingestion helper's `state()` currently inspects four public tables only.

## Independent evidence and limits

Ran **11 static/fixture-contract checks successfully** using Python's standard
library; these reconstruct the HTML/mapping/fallback contract and inspect call
structure. **They do not execute or compile Rust and are not green seam tests.**
No store code, network, production database/key, service or live ingestion was
accessed. No source was changed and no commit was made. This task writes only
this report and ignored evidence/snapshots.

Reproduce:

```sh
PYTHONDONTWRITEBYTECODE=1 \
python3 target/review-temp/pur-ingestion-20261209/check_contract.py
```

Evidence under `target/review-temp/pur-ingestion-20261209/`:

| Artifact | SHA-256 |
| --- | --- |
| `check_contract.py` | `acab2d05c63b197ae642a6e67e9ecb66ecc4cd0a36dfc9ca31dad094853c956f` |
| `contract-evidence.json` | `b70555896c6717f2f5801280caa1ab9bd0526d0794192d91ade6ac56a2b36f7f` |

The evidence records context digests and acceptance details; `*.snapshot`
preserves the reviewed inputs. Ingestion hashes remained unchanged through this
review. Store completion, fixture updates, compiled green tests and a separately
requested final store/cross-path review remain mandatory. **Overall release
approval remains pending; candidate `316f7396` is not approved by this report.**
