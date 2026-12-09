# PUR post-rollout public-data verifier — 9 December 2026

**Implemented, owner-reviewed, all 38 synthetic tests green. No production
verification, repair, deployment, commit, configuration or Rust change performed
by this verifier task. This is not predeploy approval.**

## Invocation and evidence boundary

Python 3.11+; stdlib only:

```bash
python3 scripts/verify-pur-bonn-cutover.py \
  --before-db /path/to/protected-pre-upgrade-public-backup.db \
  --rollout-at '<actual-rollout-start-in-UTC-RFC3339>'
```

`--db` defaults to `/var/lib/schrott-mcp/public.db`. Both files must already
exist. Supply the actual frozen PUBLIC pre-upgrade backup from the authorized
rollout, never an internal DB or a seed/synthetic DB. Backup provenance and the
real rollout marker remain operator responsibilities; the script cannot
authenticate their origin.

Both connections use escaped SQLite URIs with `mode=ro`, verified
`query_only=1`, restricted public-table/column authorizers and explicit read
transactions. Every after-DB check uses one SQLite snapshot; the frozen before
DB has its own single snapshot. No `immutable=1` live-reader shortcut, application
opener, migration, network, private/account/key access or repair is used.
The CLI emits one aggregate JSON object, or a fixed error code, and exits 0/1.

## Required checks

- Accept only pinned legacy manifests `pur-bonn-20261209-v1` / `v2` / `v3`, never the
  fresh-DB manifest. Both branches retain their exact IDs/slugs. Trader seed
  descriptions, phones and service fields are deliberately not whole-row compared.
- Refuse a same-file baseline (including symlinks/hard links), completed cutover
  baseline, wrong schema, foreign PUR-source owner or partial legacy population.
  The before scope must equal the ledger's complete preimage: 91/25 price-history
  counts, 26/25 pointers, 20/24 acceptance payloads, and zero scoped article owners.
- Compare **all 116 original price rows**, by ID and every SQL column/value/type,
  before versus after. The 65 older Bonn rows come from the supplied backup,
  not invented reconstructions of the 51 captured current-row images.
- Require exactly 35 relational corrections (25 branch misattributions and ten
  superseded mappings), exact full preimages/reasons and unchanged original owners.
- Require Hannover current prices/acceptances 0/0; Bonn current prices 27:
  the complete 25-key mapping plus original pointers 123554 / 123563.
  Require the final 24 typed acceptance payloads/conditions and untouched
  legacy acceptance keys 9/14/17.
- Match actual public scope to the ledger postimage. Validate complete latest
  batch fingerprint, source, UTC/date, note/amount/unit conversion and metadata.
  Validate every additional contract-created observation and count history as
  the frozen baseline plus those observations, including superseded new history.
- Require `rollout_at < decided_at <= latest_observed_at`. UTC `Z` / `+00:00`
  with zero through nine fractional digits is compared without microsecond
  truncation, floating epoch conversion or SQLite `julianday` rounding.
- Fail closed on external/newer evidence; never erase, adopt or fix it.
  Bounds are 10,000 scoped history rows per trader and 1 MiB per ledger JSON image;
  larger scope/schema changes require review.

An unrolled-out production schema/population is **expected red**. Do not wire
this checker as a circular pre-build/predeploy prerequisite. Existing generic
release-delta, private-upgrade, seed, binary and operational gates remain separate
and were not changed.

## Verification

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover \
  -s scripts -p 'test_verify_pur_bonn_cutover.py' -v
```

36 tests passed. Fixtures exercise both manifests; later refresh/changed-price
history; mutations to every original price column including older noncurrent
history; counts, mapping, retained pointers, acceptance payloads, corrections,
ledger images and fingerprints; foreign/newer evidence; stale/equal/nanosecond
cutoffs; missing DBs/tables; completed/same-file baselines; schema drift; URI
escaping; forbidden writes/private reads; file hashes; and concurrent-writer
snapshot consistency on each connection. A parity test compares the independent
embedded manifest rows against the Rust contract. All fixture data is synthetic;
no large Rust target or production database was opened.

## Owner review and exact v3 extension

The owner read the complete verifier and freshly reproduced all 36 original
tests. The SQLite authorizer, URI escaping, snapshot consistency, full
116-observation baseline proof and the distinction from predeploy approval
are accepted within this bounded code review.

After review of `pur-preimage-20261209-1119.md`, the owner added the exact
v3 timestamp `2026-12-09T09:19:55.610677740+00:00` and a dedicated synthetic
v3-after-noon fixture. This does not accept a timestamp range or a later unknown
population. The manifest parity test now also requires each accepted manifest
and timestamp to exist in the actual Rust contract. The owner reran the changed
suite after the matching Rust addition: **37 passed, zero failures**. The earlier
36-pass result alone does not cover these changed bytes. No production verifier
run is claimed.

Owner-checked v3 SHA-256 (historical):

- Verifier: `cb7f1199aea825706106eb40eff9a98fdfbbdee54d5670fc60066326bf15d974`
- Tests: `4c8d7c9e43256bcc88ab10bb0304e39776350b65fdcc63d3ce3017d2d7e4a235`

## Exact v4 timestamp-only extension, 17:18 UTC

The [new full public capture](pur-preimage-20261209-1717.md) differs only in the
same 98 Hannover time fields, now uniformly
`2026-12-09T15:22:55.445469146+00:00`. The verifier adds one named exact
manifest, not an accepted time range. A dedicated v4 fixture cuts over after
18:00; all **38** tests pass, including Rust/Python manifest parity.

Current owner-checked SHA-256:

- Verifier: `9997eded77f63b0d4f61a316ba5d5d1a1000ffbb000ff882baebe4fe31de27c9`
- Tests: `9bb67f1c693e1f667c5efc17bae63cbd73e67d41c6b0dfb63295b229aa2419d0`

The saved v3 rehearsal remains historical evidence for `2449673e`; a new exact
v4 candidate/source-copy rehearsal is required before execution approval.
