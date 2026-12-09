# MKM asset drift — diagnosis of the 09.12.2026 17:17 warning

**Result:** unrelated footer typography, **not whitespace-only drift** and no
demonstrated change to purchase-price visibility or conditions. Keep the guard
fail-closed until a separately authorized, reviewed pin update. **This diagnosis
changed no handler, fixture, dossier, release manifest or production state.**

## Exact warning and reproduction

Owner-reported warning:
`https://mkm-metals.de/assets/css/gesamt.min.css?v=1796826441` —
`visibility asset differs from reviewed content`.

Fresh unauthenticated public GETs at **17:24:41 UTC** returned HTTP 200 at the
exact overview, referenced CSS and imprint URLs, without redirects. The CSS URL
in the page is the warning URL. At **17:26:53 UTC**, the existing read-only
registered-handler binary reproduced the **same error**, exit 1:

```sh
target/predeploy-2449673e/build/debug/examples/mkm_inventory --registered
```

Its MKM handler source copy is byte-identical to the worktree handler. Evidence:
[`registered-guard.json`](../target/mkm-asset-drift-20261209/registered-guard.json)
and [`registered-guard.stderr.txt`](../target/mkm-asset-drift-20261209/registered-guard.stderr.txt).
This command never opens/records a DB
([example](../crates/ingestion/examples/mkm_inventory.rs), lines 12–26).
No Cargo invocation was needed.

The guard checks the reviewed path, one stylesheet, permitted media scope and
absence of inline `<style>`, then hashes the fetched body after CRLF/CR → LF.
It rejects before parsing/recording prices
([handler](../crates/ingestion/src/traders/handlers/mkm_metals.rs), lines
32–56, 73–85, 95–183). The query string alone is not the binding check.

## Exact reviewed bytes versus current bytes

The previous local `/tmp/opencode/mkm-gesamt.css` was recovered and saved as
`gesamt.reviewed-20261205.css`. Its **full SHA-256 exactly matches the current
repository pin**, independently authenticating the comparison baseline. This is
not an attempt to fetch historical content by using an old cache-buster.
The December 5 review is recorded in the
[handler, lines 39–56](../crates/ingestion/src/traders/handlers/mkm_metals.rs),
[owner note, lines 50–68](checkin-20261205-1656-owner.md), and
[dossier, lines 38–40](../dossiers/rp/rp-ludwigshafen-mkm-metals.md).
The [December 4 review](mkm-stylesheet-sichtung-20261204.md) is older context,
**not** today's binding baseline.

| Saved body under `target/mkm-asset-drift-20261209/` | Bytes | SHA-256 |
|---|---:|---|
| `gesamt.reviewed-20261205.css` | 79,983 | `b930e6ab384f486667892d47316225d8eaaa6592754f1dd81e6e3d695f81476d` |
| `gesamt.current.css` | 80,030 | `835f4f06b0f2dcd38f0a2cb28f92d7c87173de0c0e669d908d2f043b5e222499` |
| `metallpreise.html` | 248,260 | `806d6bc85d7e51385ae0605ea5208a8d2e07c7baf6050f6e32e94f8f070d980a` |
| `metallpreise.prior-local.html` | 248,023 | `63da2dca1b848339cb6c63fb8cb23de03106cdea520fa4f2b7f7e1aedbc7ad93` |
| `impressum.html` | 29,272 | `36424f9750fe7cf2f1d481cf78d3b8531563d101836910369b1836fab12d64b8` |
| `site.current.js` | 49,451 | `24fd0f1d5924f054bfb742861020645a43846e90e8bdd6ff43dfe100f5dfca9a` |

**Entire CSS difference:** insert these **47 bytes** immediately before the
existing final newline:

```css
.footer__urheber{font-size: inherit !important}
```

The executable assertion is
`current == reviewed[:-1] + added_rule + b'\n'`.
Every earlier byte, selector, declaration, media condition and rule ordering is
identical. No CR bytes, imports or additional stylesheets were introduced.
The new selector matches **one** link, “Khan Software Solutions”, in the
copyright footer ([current public HTML](https://mkm-metals.de/metallpreise),
saved lines 3677–3690). That element is neither a consumed product element nor
an ancestor of one. Its `font-size: inherit !important` affects that credit,
not the Ankauf tables. No visibility utility, consent rule, price style or
quantity control was changed by this CSS delta.

See [`css-exact-delta.txt`](../target/mkm-asset-drift-20261209/css-exact-delta.txt)
and [`comparison.json`](../target/mkm-asset-drift-20261209/comparison.json).

## Scope checks — do not conflate these facts

| Scope | Evidence and conclusion |
|---|---|
| **Public visibility / privacy consent** | The public GET contains all eight Ankauf tables without authentication or cookies. One stylesheet on the reviewed path, no inline `<style>`, no new CSS hiding technique. Static DOM inspection found no explicit hidden consumed element/ancestor and no intersection with `.footer__urheber`. The cookie UI remains separate (HTML lines 3691–3724); its HTML is unchanged versus the prior local capture. Current first-party JS consent handling loads/disables analytics/chat, not price tables (`site.current.js`, lines 527–643). No new price-consent gate is evidenced. |
| **Scrap buying versus requests/acceptance** | Independent HTML inventory: **61 articles, 47 numeric, 14 request-only**, in eight Ankauf groups. Every article's numeric/request partition matches the separately reviewed [24 November oracle](../crates/ingestion/src/traders/handlers/fixtures/mkm-reviewed-mapping-oracle-20261124.json), not merely its totals. In particular **MKM-SCH-01, MKM-SCH-03, MKM-SCH-02 remain “auf Anfrage”**, not zero/free or numeric scrap quotes (HTML lines 2980–3048). |
| **Service fees** | The unchanged operator FAQ says self-delivery has no acceptance fee; pickup/container services can incur charges deducted from the credit and agreed before the order (HTML lines 3376–3382). Those service charges are **not purchase-price observations**, nor a reason to synthesize a consumer payout. The separate weighing/contamination caveat remains (lines 587–595). |
| **Gross/net** | No `netto`, `brutto`, `MwSt` or `Umsatzsteuer` statement appears in the saved overview. **Tax basis is not established by this check**; absence is not evidence of gross or net. Current shared JS has VAT/reverse-charge arithmetic inside a separate offer/services calculator (`site.current.js`, lines 1026–1086), whose required `data-angebot-posten` / `data-angebot-summe` hooks are absent here. Do not apply that arithmetic or add/remove VAT from the Ankauf rates. |
| **Conditional price contract** | All per-article inventory fields equal the prior local overview: article/title/deep-link/group, entire price cell, source EUR/kg value, quantity minimum, embedded tiers and product date. **45 ladder quotes + 2 flat quotes** (`MKM-NE-05`, `SW10041`) remain, plus 14 requests. Höchstpreis/“ab” is an upper-bound quantity condition, not an unconditional small-lot rate. Current quantity JS selects the qualifying `data-staffel` tier and multiplies by quantity, without tax conversion (lines 81–127); no historical JS byte-equality is claimed. |

After normalizing **only** numeric cache-busters, relative `<time>` labels and
the public anti-spam form timestamp, the **whole HTML difference is the new
footer credit**:
[`page-normalized.diff`](../target/mkm-asset-drift-20261209/page-normalized.diff).
Machine-readable per-article evidence:
[`current-html-inventory.json`](../target/mkm-asset-drift-20261209/current-html-inventory.json).
The old HTML is a recovered local response with its own hash and old asset
reference, **not independently authenticated as an owner-reviewed full-page
snapshot**; the exact CSS baseline is authenticated by the repository pin.

These boundaries match the existing
[owner source-contract review](checkin-20261011-mkm-owner-handoff.md), lines
147–172, and [24 November source/partition decision](mkm-entscheidung-20261124.md),
lines 41–97. The parser preserves `upto`/`price_max`/confidence 0.5 and separates
request acceptances, full price grammar, tiers and dates
([overview parser](../crates/ingestion/src/traders/handlers/mkm_metals/overview.rs),
lines 603–689, 854–855, 921–1082); no semantic broadening is justified here.

## Specific next step / limits

1. Owner may open a **separate narrow MKM source-follow-up**: review this exact
   47-byte footer-only addition and, if accepted, update only the reviewed CSS
   pin/comment with this evidence. Do not remove the guard, broaden price
   grammar/visibility classes, change the 61-article oracle, or “refresh” prices
   manually. The measured candidate digest is evidence, **not permission to
   copy a hash blindly**.
2. Before releasing that follow-up, run the focused existing asset/visibility
   tests (including `reviewed_visibility_assets_are_pinned_and_inline_styles_are_rejected`
   and `reviewed_asset_hash_normalizes_line_endings_but_rejects_content_changes`)
   and the read-only registered handler. Require an actual successful
   **61 / 47 / 14** result with no diagnostics against the still-reviewed source;
   changed article scope would require a new semantic review instead.
3. This diagnosis does **not** make MKM green today. The unchanged registered
   handler still fails closed. It does not by itself block unrelated release
   244/PUR work or resolve the separate v4 manifest/H-timestamp refresh.

Repeatable offline checks:

```sh
python3 target/mkm-asset-drift-20261209/compare.py
python3 target/mkm-asset-drift-20261209/replay-guard.py
python3 target/mkm-asset-drift-20261209/replay-guard.py gesamt.reviewed-20261205.css
```

Observed: comparison exit 0; current-body guard replay exit 1 with the exact
warning; reviewed-body replay exit 0. These only inspect saved evidence, never
feed an unapproved stylesheet into the parser/recording boundary.

Primary-source ownership follows [README lines 202–230](../README.md): operator
content supports its own stated facts, not inferred tax/customer terms.
HTTP metadata/timestamps are in
[`capture-manifest.json`](../target/mkm-asset-drift-20261209/capture-manifest.json)
and [`site-js-manifest.json`](../target/mkm-asset-drift-20261209/site-js-manifest.json).
`SHA256SUMS` records the saved artifact hashes. No browser-rendered visibility,
fresh register audit, detail-page re-audit, production price/freshness check,
MCP/SQL query, DB open/write, production app opener, Cargo/full-workspace run,
commit or deploy was performed. No historical JS pin exists in this guard;
current JS is supporting context only, not a byte-level historical review.
