# MKM reviewed asset update — 09.12.2026 17:17 follow-up

**Implementation verified locally; parent independent review, commit and exact
release cycle remain pending. No production repair or gross/net classification
is asserted.**

## Authorized change

Only [`mkm_metals.rs`](../crates/ingestion/src/traders/handlers/mkm_metals.rs)
was changed: the whole-body CSS hash and its evidence comment, after owner
approval of the [completed diagnosis](mkm-asset-drift-20261209-1717.md).

| Pin | SHA-256 |
|---|---|
| Previous, reviewed 05.12.2026 | `b930e6ab384f486667892d47316225d8eaaa6592754f1dd81e6e3d695f81476d` |
| Approved current body, 80,030 bytes | `835f4f06b0f2dcd38f0a2cb28f92d7c87173de0c0e669d908d2f043b5e222499` |

Fresh public GETs at **17:33:51 UTC** reconfirmed the exact
`https://mkm-metals.de/assets/css/gesamt.min.css?v=1796826441` body and the
previously reviewed **47-byte-only** addition before its final newline:

```css
.footer__urheber{font-size: inherit !important}
```

Every earlier byte matches the old pinned body. The latter remains available
as research at
`target/mkm-asset-drift-20261209/gesamt.reviewed-20261205.css`; there is **no
dual-hash allowance**. A further content change still fails the unchanged
whole-body digest check.

All bytes from `pub fn handler()` onward are identical to the pre-change
handler. The MKM overview, recording modules and all MKM fixtures/oracles
(16 protected files) are byte-identical to HEAD. No visibility/path/media/
inline-style/import, complete-price-cell grammar, quantity/tier, tax/customer,
61-article mapping/partition, date or recording guard was broadened. Dossier,
prices, PUR files and release manifests were not edited by this follow-up.
Exact diff and integrity checks:
[`handler-change.patch`](../target/mkm-asset-update-20261209/handler-change.patch),
[`source-scope.json`](../target/mkm-asset-update-20261209/source-scope.json).

## Fresh verification, 17:34:56–17:36:31 UTC

Commands used `CARGO_BUILD_JOBS=2`,
`TMPDIR=/root/Documents/schrott-mcp/target/review-temp-owner`, and
`PATH=/root/.cargo/bin:$PATH`. An initial launcher attempt found Cargo absent
from the inherited PATH before compiling/running any test; adding its existing
bin directory resolved that environment issue.

| Check | Result |
|---|---|
| `cargo test --locked -p schrott-mcp-ingestion --lib traders::handlers::mkm_metals::tests::reviewed_ -- --nocapture` | **2 passed / 0 failed**: stylesheet references/inline-style rejection and line-ending normalization/content-change rejection |
| `cargo test --locked -p schrott-mcp-ingestion --lib traders::handlers::mkm_metals -- --nocapture` | **50 passed / 0 failed**, 82.87 seconds; includes explicit hidden products/ancestors, strict grammar/tier mutations, fee/sales decoys, 61-article oracle, recording/ownership/history regressions |
| `cargo build --locked -p schrott-mcp-ingestion --example mkm_inventory` | **exit 0**, ingestion actually recompiled after the pin change |
| `target/debug/examples/mkm_inventory --registered` | **exit 0** at **17:36:31 UTC**: **8 groups / 61 articles / 47 numeric / 14 requests / 2 flat quotes**, `diagnostics=[]` |
| `python3 scripts/audit-mkm-overview.py target/mkm-asset-update-20261209/metallpreise.html --candidate-json target/mkm-asset-update-20261209/registered.stdout.txt` | **exit 0**, all per-article source contracts and separately reviewed material/variant mappings match: `candidate_article_contract_gaps=[]` |
| `rustfmt --edition 2021 --check crates/ingestion/src/traders/handlers/mkm_metals.rs` and handler-only `git diff --check` | **exit 0** |

No new test or fixture was necessary: only the reviewed constant/comment
changed, existing guard regressions passed, and the newly compiled registered
path exercised the real approved body. No tests were removed or weakened.
Unrelated existing compiler warnings in PUR/seed code were not edited.

The registered command used the **fresh root-target binary**, not the previous
244 predeploy example. Its SHA-256 is
`b253f0bd38842d0c39b5867f2b713149672b7a7984c7712a64dbdf9b294d18d6`,
mtime **17:36:30 UTC**; it differs from the pre-build root example. Handler
source SHA-256 before/after the build remained
`f4f38751a3f0ebb390c07d9a00821ccb0c27bb0487c20e069a08a2dcf1412da6`.
The [registered example branch](../crates/ingestion/examples/mkm_inventory.rs),
lines 12–26, fetches/validates/parses only: no DB open, seeding or recording.
TempDB recording inside existing unit tests is separate from this live fetch.

## Evidence and handoff

All new verification artifacts are under `target/mkm-asset-update-20261209/`:

- `source-recheck.json`: current primary-source URLs, status, timestamps,
  response hashes and exact approved-delta assertion.
- `verification.json`: every successful command, timestamps, environment,
  source/binary identity and result; adjacent stdout/stderr files retain logs.
- `registered.stdout.txt`: fresh registered snapshot,
  SHA-256 `96e83757bc3c58b6f9e5615a4bc000b5c355d7246ff79230eb87fb7c26c0bfc5`.
- `independent-audit.stdout.txt`: per-article audit,
  SHA-256 `0d2c64844bcc8cb3b4598b0ae567e148c0693de7f138060c20cbcfe8aa9225fa`.
- `SHA256SUMS`: hashes for the complete saved evidence bundle.

The snapshot's existing `production_ready=false` marker is unchanged; local
registered success is not a deployment claim. Buying quotes remain conditional
upper bounds, requests remain nonnumeric acceptances, service fees remain
separate, and gross/net remains unestablished by this source review.

**Next step:** parent independently reviews this pin/comment-only diff and
evidence before including it in the new exact release candidate. No independent
full candidate/workspace build was started here. No MCP/SQL production query,
production DB access/write, app opener, cache deletion, commit or deploy.
