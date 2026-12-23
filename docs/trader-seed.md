# Trader seed and dossier coordinates

`dossiers/<state>/<slug>.md` is compiled by `crates/ingestion/build.rs`
into embedded seed JSON. Rebuild the binary after dossier changes; the
seed applies the embedded data, not live Markdown files.

## Source of truth for non-live trader facts

The dossiers are the repository's source of truth for researched, non-live
trader facts: identity, address, contacts, opening hours, services, status and
coordinates. Put verified corrections in the relevant frontmatter fields and
append dated sources and any remaining uncertainty to the Timeline; preserve
existing research history. A finding left only in a check-in report, local
patch or production database is not a completed dossier correction.

Live price observations and their timestamps belong in the database, not in
static dossier fields. Handler enrichment can reveal a discrepancy in a
non-live fact; verify it and carry the reviewed result back into the dossier
rather than treating the database as the authoritative research record.

Publishing a reviewed dossier correction and deploying its embedded seed are
separate steps. Commit and push source-backed corrections without claiming
production is fixed. Deployment still requires its own pre-deploy approval;
only a read-only post-rollout comparison can confirm the production value.
This policy does not change the seed's field-level keep, clear and ownership
rules documented below.

## Material catalog refresh is not source freshness

`seed_metadata` also upserts the static material catalog. Its
`materials.updated_at` is the time that catalog definition was applied/refreshed,
including when the definition did not change. Repeated upserts can advance the
SQLite sequence without adding material rows. Neither effect proves new research,
a fresh price, or a trader's acceptance of that material.

Use price `published_at` / `observed_at` and acceptance evidence for those separate
questions. A new catalog entry alone creates no price or acceptance. Source-specific
grades and overlapping material fractions remain distinct; the catalog is not a
globally disjoint taxonomy. Units are normalization targets, not price quotations.
This timestamp is publicly queryable; external SQL consumers must not interpret
it as a source-verification timestamp.

## Explicit enrichment clears (opt-in)

Blank enrichment fields listed below normally **keep stored enrichment**, not delete it.
To withdraw a specific stored value, use an optional flat frontmatter scalar:

```yaml
phone: ''
website: ''
clear_fields: 'phone,website'
```

Only these fields are allowed:

| Clear field | Stored empty default |
|---|---|
| `phone`, `email`, `website`, `opening_hours`, `description` | `''` |
| `website_status` | `unbekannt` |
| `certifications` | `[]` |
| `dropoff_json`, `pickup_json` | `{}` |
| `geo` | both `lat` and `lon` become SQL `NULL` |

- Missing/empty `clear_fields` (also whitespace-only or YAML null) retains
  the previous keep and hash contract. No corpus-wide rewrite is needed.
- Tokens are trimmed and sorted lexicographically for canonical hashing.
  Unknown/forbidden names, duplicates and empty tokens in a nonempty list
  fail closed. For example `phone,`, `phone,,email` and `phone,phone` fail.
  YAML lists/maps are not accepted: this directive is a scalar.
- A clear field must be absent or empty in the same dossier. Any populated
  value conflicts, including whitespace strings, `unbekannt`, `[]` or `{}`.
  Build codegen rejects this; runtime validates the **entire batch before
  any DB write**, including seeds not produced by codegen.
- Clear defaults are applied through the normal seed upsert, without a
  special SQL mutation. Other enrichment fields retain their normal keep
  behavior. Clearing `website` does not implicitly clear `website_status`;
  select both explicitly when appropriate. `website_checked_at` is retained.
- `geo` is the only coordinate clear token and always clears the pair. It
  conflicts with either populated `lat` or `lon`; individual `lat`/`lon`
  tokens remain forbidden. Without the explicit token, absent/empty pairs
  preserve stored GEO as described below.
- Slug, name, state, city, street/postcode, trader type and trader status
  cannot be cleared by this API. This is not a general record-deletion API.
- A clear means “no curated current fact”, **not** proof of closure,
  rejection of customers/materials, free service or negative certification.
  Document the withdrawn claim, evidence and date in Timeline; preserve
  historical notes. Directive selection remains an owner review decision.

A directive remains authoritative while present: later enrichment of a
clear-marked field is removed on the next seed, even if `seed_hash` survived
unchanged. Repeated seeds with already-empty defaults do not write or move
`updated_at`; changes preserve `first_seen_at`. Changing/removing a directive
changes its hash ownership; removal resumes ordinary keep behavior and does
not restore old values. Rebuild before applying a changed directive.

## Explicit core-address preservation (opt-in)

`street` and `postcode` are core fields, not enrichment fields: on a changed
seed an empty dossier value replaces the stored address (see the GEO contract
below). Where the seed must not own the address at all — the stored value is
handler enrichment whose assignment is still undecided — list the field in
the opt-in scalar instead of curating a value:

```yaml
street: ''
postcode: ''
preserve_fields: 'postcode,street'
```

- Only `street` and `postcode` are allowed tokens. Unknown names, duplicates
  and empty tokens in a nonempty list fail closed, and a token conflicts with
  any populated seed value for that field (including whitespace). Build
  codegen and runtime validation reject the whole batch before any DB write;
  the owner gate checks the token form as well.
- A preserved field keeps the stored value through every seed write. On
  insert it starts empty until a handler enriches it. Listing a field is not
  evidence for its assignment, for dropoff, or for GEO; document the open
  question in Timeline and preserve historical notes.
- Missing/empty/whitespace-only `preserve_fields` retains the historical hash
  contract for every other dossier. A nonempty directive joins the payload
  hash; adding/changing it causes one write (with the value preserved), and
  removing it resumes the core-field behavior above, so the next changed seed
  blanks the field again. Rebuild before applying a changed directive.
- The directive is disjoint from `clear_fields`: `street`/`postcode` remain
  non-clearable, and both directives may appear in one dossier.

## GEO contract

### Legacy service flags and retained claims

Old databases may still contain `accepts_dropoff` / `accepts_pickup` columns.
They are not part of the current trader schema or the MCP documented contract;
their old defaults (including `accepts_dropoff=1` on new inserts into an old
table) are **not verified service facts**. Use the conditional `dropoff_json` /
`pickup_json` objects instead; missing `allowed` means unknown, not yes or no.
Raw SQL users can still see the obsolete columns: do not infer service from
them or assume that a seed updates them to match the JSON.

An empty dossier service field keeps stored JSON, including an old
`{"allowed":true}`. Changing `status` to `pruefung` does not withdraw it.
Withdrawing such a claim requires its own reviewed `clear_fields` directive;
neither a status correction nor an address withdrawal proves the stored claim.

Core address fields follow a different contract: `street` and `postcode` are
passed directly to the normal trader upsert. On a changed seed, an empty dossier
address therefore **replaces the stored address with an empty string**. They are
not supported `clear_fields` tokens, but that does not imply blank-address
preservation. Review address withdrawals independently from enrichment clears.
If the seed must not own the field at all, use `preserve_fields` instead (see
above); that keeps enrichment without curating it.
Existing GEO is still retained when no dossier coordinate pair is supplied;
withdrawing or changing an address does not validate or invalidate that pair.

- `lat` and `lon` are evidence-backed WGS84 decimal scalars (quoted or
  plain). Document source, retrieval date and point accuracy in Timeline.
- Both supplied: finite latitude −90…90 and longitude −180…180 required.
  The pair replaces stored coordinates on insert or dossier change.
- Both missing/empty (including YAML null): preserve the existing DB pair,
  unless `clear_fields: 'geo'` explicitly withdraws it. New traders without
  a pair retain NULL coordinates.
- Only one supplied, non-numeric, non-finite or out-of-range: build fails.
  Seed validation also rejects invalid pairs before any DB writes.
- No Rust geocoding, address lookup or inferred coordinates. An address
  change without a supplied pair does **not** invalidate or correct old GEO.
  Removing dossier coordinates does **not** delete stored coordinates.

Coordinate evidence is reviewed by humans; numeric validation cannot prove
that a point belongs to the trader or identifies an entrance rather than
an address/building centroid. Existing dossier pairs will become authoritative
on the first run of the rebuilt binary and may replace old DB GEO.

## Columns the seed owns

On an actual insert or update the seed explicitly writes `country = 'DE'`
and `NULL` into both typed quantity columns (`min_quantity_kg`,
`max_quantity_kg`); it does not preserve different stored values there.
Service conditions live in `dropoff_json` / `pickup_json`. No production writer
in this repository currently sets other values in those three columns. A
future writer needs a preservation contract before claiming them. Other
columns follow their own rules above, including `preserve_fields` and
`clear_fields`; this is not whole-row ownership.

On an update, `id`, `slug`, `first_seen_at` and the retired
`accepts_dropoff` / `accepts_pickup` columns of an old database retain their
stored values. `website_checked_at` is passed through unchanged as well.

## `extra_json` ownership

The seed importer owns three keys inside `extra_json`: `seed_section`,
`ankauf_raw` and `seed_hash`. On an actual write, it replaces these keys and
preserves other top-level keys, including enrichment such as `review`,
`aliases` and `other_urls`, with one historical exception:

- The merge runs only on the **top level**. `seed_file` was retired in
  `d9d551f0` and its removal was accepted by the owner; the top-level key is
  removed on a seed write, but a nested `seed_file` is preserved.
- Raw JSON values retain their value text, even when deeply nested. Outer
  key order, spelling and whitespace can change; duplicate top-level keys
  collapse to the last occurrence, while nested duplicates remain in their
  raw value. This follows the `serde_json` raw-value parser, whose validation
  is not identical to parsing every value into `serde_json::Value`.
- Input that the raw-value parser cannot read as a JSON object (for example
  invalid text, `[]`, `null` or a number) receives the seed-only payload.
- When the stored hash is readable and the unchanged-row skip applies,
  `extra_json` stays byte-for-byte identical and `updated_at` does not move.
  Hash extraction also uses raw values so unrelated deep nesting does not
  force repeated writes.
- Reading existing state and the upsert are separate operations; preserving a
  simultaneous writer's intervening change is not guaranteed. A rollout
  still requires the separate writer-exclusion and audit gates.

## Idempotency

Supplied coordinates participate numerically in `extra_json.seed_hash`.
Equivalent decimal spellings do not trigger updates. Dossiers without a
pair keep the historical hash contract (no corpus-wide GEO migration).
Unchanged effective payloads skip writes and preserve `updated_at`;
`first_seen_at` survives changes. If DB GEO differs from a supplied dossier
pair even with the same hash, the next seed restores the authoritative pair.

Regression checks use temporary local databases only:

```sh
CARGO_BUILD_JOBS=1 cargo test -p schrott-mcp-ingestion seed_traders::tests --lib
cargo test -p schrott-mcp-store seed_hash_reads_last_string_and_ignores_deep_enrichment --lib
rustc --edition=2021 --test crates/ingestion/build.rs -o /tmp/opencode/seed-build-tests
/tmp/opencode/seed-build-tests
```
