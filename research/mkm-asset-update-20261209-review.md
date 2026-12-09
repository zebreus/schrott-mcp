# Independent MKM asset-update review — 2026-12-09

**GREEN, bounded to the saved CSS change and final pin/comment-only source
update. No new concrete P0/P1/P2 or required source change found.**

Completed **2026-12-09 17:41:59 UTC**. This is not production-ready status,
an exact release-candidate approval, or permission to deploy.

## Exact source boundary

The initial review used only saved evidence and source objects from commit
`2449673ef87bf504a2f4a9839f0042924a7b50dc`; the active handler was not inspected
until the parent explicitly delivered native author completion. The final
handler was then independently compared with that immutable commit:

| Input | SHA-256 |
|---|---|
| Prior `crates/ingestion/src/traders/handlers/mkm_metals.rs` | `6d395379811c41c9301a07ec51d0f61d5a23d626c7e252bc1d12fb2b4157bfa9` |
| Final handler, rehashed before/after tests and closure | `f4f38751a3f0ebb390c07d9a00821ccb0c27bb0487c20e069a08a2dcf1412da6` |
| Unchanged `mkm_metals/overview.rs` | `e159339cfed872098cf07dd0ef102e6a5b4cf5014117ca0463c03aaa0706da20` |
| Unchanged November 24 mapping/partition oracle | `0e940a84f57566f0975a2990472dff4614ae109549346944586d9041eed5bff6` |

The complete source difference is **one CSS digest replacement plus eight
documentation-comment lines**. All bytes from `pub fn handler()` onward
are identical. Removing comment-only lines leaves precisely the one digest
replacement, with no dual-hash allowance.

An independent `git ls-tree` inventory, not merely the author's supplied list,
identified **16 protected MKM module/fixture/oracle files**. Each current file
was compared byte-for-byte with the pinned commit and rehashed at closure:
all unchanged. Full paths/hashes:
[`final-source-check.json`](../target/review-temp/mkm-asset-update-20261209/final-source-check.json).
Independent diff:
[`independent-handler.diff`](../target/review-temp/mkm-asset-update-20261209/independent-handler.diff).

Stylesheet path/query/media validation, no-inline-style/import guards,
normalization, strict row grammar, mappings, quantities, dates, visibility
checks and recording behavior were not broadened. The whole-body pin changes
which exact stylesheet is accepted; subsequent content drift still fails.

## Saved CSS and selector

Inputs below are from `target/mkm-asset-drift-20261209/`, not fresh reviewer
HTTP requests:

| Saved input | Bytes | SHA-256 |
|---|---:|---|
| `gesamt.reviewed-20261205.css` | 79,983 | `b930e6ab384f486667892d47316225d8eaaa6592754f1dd81e6e3d695f81476d` |
| `gesamt.current.css` | 80,030 | `835f4f06b0f2dcd38f0a2cb28f92d7c87173de0c0e669d908d2f043b5e222499` |
| `metallpreise.html` | 248,260 | `806d6bc85d7e51385ae0605ea5208a8d2e07c7baf6050f6e32e94f8f070d980a` |
| `metallpreise.prior-local.html` | 248,023 | `63da2dca1b848339cb6c63fb8cb23de03106cdea520fa4f2b7f7e1aedbc7ad93` |
| `impressum.html` | 29,272 | `36424f9750fe7cf2f1d481cf78d3b8531563d101836910369b1836fab12d64b8` |
| `site.current.js` | 49,451 | `24fd0f1d5924f054bfb742861020645a43846e90e8bdd6ff43dfe100f5dfca9a` |

The old CSS is authenticated by its exact **committed content pin**. The
recovered old HTML has local-capture provenance only; there is no equivalent
authenticated historical JS baseline.

The independent checker proved:

```python
new_css == old_css[:-1] + b".footer__urheber{font-size: inherit !important}" + b"\n"
```

Exactly **47 bytes** were inserted before the original final newline. Every
preceding byte is unchanged; neither body contains CR, and no `@import`
exists. A lexical balance check confirms a separate trailing rule, not an
insertion into an unclosed block/string/comment. Negative controls with an
extra hiding declaration, an earlier byte change, or an extra table rule all
fail the exact-delta comparison.

The simple class selector matches exactly one **“Khan Software Solutions”**
anchor in the saved footer copyright span (HTML lines 3677–3690). Independent
static-tree checks found:

- No match among **818 consumed element/ancestor-path nodes**, following the
  pinned parser's actual row/title/cell/tier/action-link boundary.
- Also no match anywhere in any selected purchase table's descendants or
  ancestors, a more conservative check.
- One stylesheet at the exact same-origin reviewed path, numeric cachebuster,
  no changed media scope, and no inline `<style>`.
- No `hidden`, reviewed hiding utility, or inline `display:none` on consumed
  paths. Intentionally hidden captions/calculator labels are not treated as
  consumed price text.

These are **saved static HTML and lexical CSS checks**, not browser-rendered
visibility, layout, script execution, or a full CSS-engine proof.

## Partition, conditions and source meaning

The reviewer wrote a separate stdlib HTML-tree inventory checker rather than
running the diagnosis's comparison script. It extracted **8 purchase groups,
61 unique articles, 47 numeric and 14 request-only rows**. For every article:

- Exact title, deep link and group match the pinned handler mapping.
- Material/variant match the independently committed November 24 oracle.
- Numeric/request membership matches that oracle **by identity**, not merely
  totals. `MKM-SCH-01`, `MKM-SCH-03` and `MKM-SCH-02` remain request-only.
- Complete price cell, source EUR/kg value, visible quantity minimum, embedded
  tiers/baseline, action links and machine-readable product date are unchanged
  versus the prior-local page.
- There are **45 numeric ladder rows** and precisely the two expected numeric
  flat rows, `MKM-NE-05` and `SW10041`. Every ladder agrees with its visible
  upper price/minimum and baseline; flat request links identify their own row.

Höchstpreis/“ab” remains a **conditional upper bound**, not an unconditional
small-lot quote. Product dates remain heterogeneous calendar dates, not a
new common publication/freshness timestamp.

After normalizing only numeric cachebusters, relative `<time>` labels and the
public form timestamp, the entire saved page differs only in the footer-credit
span. The unchanged consent dialog is outside the purchase tables/consumed
paths. All purchase rows are present in the saved unauthenticated response;
this is not rendered behavior under every consent state.

The separate FAQ (HTML lines 3376–3382) says self-delivery has no acceptance
fee, while pickup/container services can incur prior-agreed deductions. These
are not purchase-price rows and must not become a synthesized net payout.
Weighing/contamination caveats remain present (lines 587–595).

No overview gross/net/VAT declaration was found. **Tax basis remains unknown**;
absence does not establish tax inclusion/exclusion. The saved current JS
quantity function (lines 81–127) selects a qualifying tier and multiplies by
quantity. Its separate offer/services VAT calculator (lines 1026–1086) has no
activation hooks in this overview. Consent handling (lines 527–643) concerns
the saved analytics/chat context. These limited source observations do not
establish historical JS equivalence or justify changing price semantics.

## Final bounded verification

After native author completion:

| Evidence | Independent disposition |
|---|---|
| Saved-asset/source-contract checker | **105 assertions passed**; original saved bundle unchanged before/after |
| Fresh focused asset-test rerun, 17:40:19 UTC | **2 passed / 0 failed**, existing root Cargo cache; source hash unchanged |
| Fresh independent execution of existing root `mkm_inventory`, with saved local HTML/imprint arguments | **exit 0; 8/61/47/14/2; diagnostics `[]`**; no network or DB |
| Reviewer tree inventory versus every actual offline parser article | **No gaps** in identity, mapping, price, quantity, tiers, date or partition |
| Reviewer comparator negative controls | All **7** detect individual quantity, price, request flag, material, date, tiers or duplicate-article corruption; comparator tests, not parser mutation tests |
| Separate pre-existing audit script and oracle, extracted from pinned commit | **exit 0; `candidate_article_contract_gaps=[]`** against fresh offline output |
| Author saved registered public GET, completed 17:36:31 UTC | Hashes verified; 61/47/14, no diagnostics; **not a reviewer fresh live GET** |
| Author full MKM test log | Verified saved summary: **50 passed / 0 failed**; not independently rerun |

Independent focused command:

```text
cargo test --locked -p schrott-mcp-ingestion --lib traders::handlers::mkm_metals::tests::reviewed_ -- --nocapture
```

Both `reviewed_asset_hash_normalizes_line_endings_but_rejects_content_changes`
and `reviewed_visibility_assets_are_pinned_and_inline_styles_are_rejected`
passed. The later instruction explicitly authorized this focused Cargo rerun;
no full workspace or new large target directory was used.

The independently executed offline binary hash was
`b253f0bd38842d0c39b5867f2b713149672b7a7984c7712a64dbdf9b294d18d6`.
Its output was byte-identical to the author's saved registered snapshot:
`96e83757bc3c58b6f9e5615a4bc000b5c355d7246ff79230eb87fb7c26c0bfc5`.
The existing `production_ready=false` marker is unchanged. This is not an
exact release-build provenance attestation.

The author's later saved CSS matches the reviewed body exactly. Its saved HTML
SHA is `49b00179475f96cb83f9701b6dd9306333a059e49fc67fa6432e37590cc349ad`.
The reviewer independently re-extracted every row from that later HTML:
all contracts agree with the first capture; normalized whole HTML is identical.
All **22 author bundle entries** match their `SHA256SUMS`; that bundle also
remained unchanged during closure.

## Evidence and limits

Independent artifacts: `target/review-temp/mkm-asset-update-20261209/`.
Final evidence:
[`final-review-evidence.json`](../target/review-temp/mkm-asset-update-20261209/final-review-evidence.json),
SHA-256 **`8dff61e5bb5029b557e65bba42f66eafca0aa9c3f0330823b7d7061f5b44a32d`**.
It binds exact input/protected-source hashes, commands, results, negative
controls, and author-live versus reviewer-offline provenance. Checkers,
inventories and complete test/audit outputs are adjacent.

**Bounded source gate closed GREEN.** No source edits, production database/key
access, production writes, commit or deployment. No reviewer live GET,
browser/detail-page/register revalidation or full workspace run is claimed.
New exact candidate/build/release and deployment gates remain separate parent
work. Prior PUR v4 and atomic R1/R2 closures are unchanged and outside this
MKM review.
