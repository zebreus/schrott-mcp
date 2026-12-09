# PUR future-attribution and note-date correction

## Bounded result, not production completion

`pur_umwelt_bonn.rs` again registers the Bonn trader, the positively supported
delivery scope of the operator tariff. The HTTP scraper and offline tests now
share `prices_from_html`; price notes use its parsed source date rather than
the unrelated literal `23.11.2026`. Missing dates remain unknown.
The existing 25 mappings, units, quantity variants and four diagnosed skips are
unchanged. No acceptance, trader identity or historical row was rewritten.

## Reproduced red, then green

The interrupted agent left actual red/green logs, subsequently read by the
owner, under ignored `target/pur-handler-fix-20261209/`:

- `01-owner-red.log`: registry test failed with actual Hannover versus expected
  Bonn. It reaches the real `handlers::all()` registration.
- `03-date-red.log`: three outcome tests failed because an 8 December, changed
  or missing date still emitted the literal 23 November note.
- `04-handler-green.log`: 10 passed, one explicitly ignored live-network test.

The owner independently reran:

```sh
TMPDIR=/root/Documents/schrott-mcp/target/review-temp-owner \
CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 \
/root/.cargo/bin/cargo test -p schrott-mcp-ingestion pur_umwelt_bonn --locked --offline
```

Result: **10 passed, 0 failed, 1 ignored**. Tests check every actual outcome
value/variant/unit, fixed EUR/exact/confidence provenance, deduplication,
price-derived acceptance setting, no explicit negative acceptance, four skips,
8 December and changed source dates and the missing-date case. The four dossier
gates and 15 seed tests also pass; workspace formatting passes.

Handler SHA-256 after owner formatting:
`7c47720e5fa688bb7d585abb50e857e27eede3e61f4106926f4e5f0314268c81`.

## Mandatory next seam

**Do not deploy this handler-only correction.** Generic recording would preserve
the wrong Hannover pointers and coexist with superseded Bonn variants. The
proposed store snapshot/ledger/replay guard is still unimplemented; its adapter
is explicitly an uncompiled draft outside `crates/`. No end-to-end atomic
repair test or fresh exact release build exists.

The independent handler/dossier follow-up review hit the usage limit, so this
is owner-verified source progress, not the missing independent release approval.
Production still showed 25 Hannover and 26 Bonn pointers at 06:18 UTC.
