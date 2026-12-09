# PUR real public-data private rehearsal — 9 December 2026

## Status

**The exact exported-source `2449673e` private public-data rehearsal passed.**
The preliminary working-source rehearsal also passed. No production correction,
deployment, release approval or release-binary binding is implied. Parent review
is required. The previously delivered verifier, tests and report remain
parent-owned and are not edited by this task.

## Reproducible bounded helper

```bash
python3 -B scripts/release/probe_pur_bonn.py --self-test
python3 -B scripts/release/probe_pur_bonn.py --source /absolute/reviewed/source
```

For a future exact exported source, supply that export's directory explicitly.
Optionally require its previously recorded `--expect-source-sha256`. `--cargo`
can select a specific Cargo/rustup proxy. The helper does not use a branch name
or assume the working tree is an approved release.

Exact exported-source invocation used:

```bash
python3 -B scripts/release/probe_pur_bonn.py \
  --source-root /root/Documents/schrott-mcp/target/predeploy-2449673e/src \
  --expect-commit 2449673ef87bf504a2f4a9839f0042924a7b50dc \
  --expect-tree d526ccc60dc5ace9ec7cfdcd2ed8b0ae4e931cbe
```

`--source-root` aliases `--source`. Expected-commit mode byte-verifies **every
exported file** against the Git commit's blob objects, requires the specified
tree, rejects working-tree/target directories or extra/missing/changed files,
and does not run Cargo in or mutate the export. The owner's separate background
release cycle was not polled; its build target was not used.

The source binding is a SHA-256 of canonical sorted relative-path/file-hash JSON:
root `Cargo.toml` / `Cargo.lock`, all regular files under `crates` and `dossiers`,
and `.cargo` when present. The current helper also includes optional root
`rust-toolchain.toml` / `rust-toolchain` and copies that pin to the external
harness; the preliminary 4,220-file binding below preceded this addition.
Source symlinks are refused. The helper makes a private
content snapshot, rechecks it against the input, and compiles path dependencies
against that frozen snapshot without modifying the input source. This includes
the dossiers consumed by the ingestion build script, but does **not** seed them
into the private DB.

An external tiny Rust harness links the actual ingestion/store libraries.
Compilation is offline and single-job using the **existing repository target
root**, not a new full-workspace target or parallel workspace test run. Resolved
registry-package versions/checksums must be a subset of the supplied source lock.
The actual external harness lock and binary are separately hashed; this harness
is not the release server binary. Toolchain version strings are recorded.
Cargo is offline and automatic Rustup toolchain installation is disabled.

## Isolation and real-data proof

- Every invocation exclusively creates a new marked, owned **0700**
  `target/pur-public-upgrade-*` scope. No generic recursive cleanup exists.
- The only production connection is raw Python SQLite to the fixed
  `/var/lib/schrott-mcp/public.db`, escaped URI `mode=ro`, verified
  `query_only=1`, explicit read transaction and SQLite backup API. No application
  production opener, production writes, production internal DB or keys/accounts
  are accessed.
- `before.db` is a frozen 0400 public backup. Its exact full legacy scope must
  match a verifier-pinned manifest before any HTTP fetch; otherwise the run is
  blocked without relaxing a guard. A working `data/public.db` is its private
  clone. All 116 original PUR price rows are actual backup contents, including
  the 65 older noncurrent Bonn observations.
- Only the clone is opened by `PublicDb`. A fresh synthetic `InternalDb` is created
  inside that private data directory; it is not copied from production. Neither
  its generated key nor account/auth content is exported in evidence.
- The scope-bound harness must find exactly one registry handler for the exact
  public PUR URL, owned by Bonn, with no Hannover handler. It calls that live
  handler once, with redirects/proxies disabled, and performs no automatic retry
  or fixture substitution.
- It calls the real `traders::record` exactly once at actual UTC time, with an
  immediately preceding actual UTC cutoff marker. No handwritten price repair,
  timestamp backdating or direct store-method shortcut is substituted.
- The frozen verifier then checks `before.db` versus the working clone using the
  actual cutoff. Required results are Hannover 0 current prices / 0 acceptances,
  Bonn 27 current prices, 25 + 10 relational corrections and **all 116 original
  price rows field-for-field unchanged**. Other payload/postimage/history guards
  remain the verifier's responsibility.
- Frozen before/source/tool hashes are rechecked. Results contain aggregate JSON,
  source/harness/verifier hashes and actual timestamps, not raw database rows,
  source response bodies or auth/account data.

Compiler diagnostics, the external harness/source snapshot, databases and aggregate
JSON evidence remain inside the owned private scope. Failed attempts are retained,
never swept away or interpreted as approval. A site/handler rejection, stale or
changed preimage, build failure or verifier failure yields a blocked result.

## Limited local tests

The helper's final **eight** local guard tests passed, including SQLite backup value
preservation, unchanged source file, exclusive creation, missing-source refusal
without DB creation, aggregate-output restrictions, owner-marker refusal and
translation of verifier baseline/schema/count refusals into fixed blocked JSON.
These tests do not access production, fetch HTTP or build Rust. Python syntax and
whitespace checks passed. The final self-check is recorded in
`target/pur-public-upgrade-20261209T115621Z-e25c48e6dd55/result.json`.

Six additional limited export/guard checks passed in
`target/pur-public-upgrade-20261209T115300Z-6e79bad24e62/export-guards.json`:
exact frozen-copy hash, independence from subsequent synthetic working-tree
mutation, expected-hash mismatch refusal before copy, source-symlink refusal,
internal-input refusal before opening/copying, and preservation of the exact
successful helper bytes/hash. These checks performed zero production accesses
and zero HTTP calls. The earlier repeated seven-test self-check is recorded in
`target/pur-public-upgrade-20261209T115300Z-1a8aee65b921/result.json`.

Initial preliminary attempt `target/pur-public-upgrade-20261209T114923Z-cc7325855e3e`
was blocked before compilation/backup/fetch because Cargo was absent from `PATH`.
The helper now resolves the installed Cargo proxy explicitly.

## Completed exact exported-source candidate rehearsal

Evidence:
`target/pur-public-upgrade-20261209T115632Z-dd99da890969/result.json`.
The helper byte-verified **all 8,224 exported files** against commit
`2449673ef87bf504a2f4a9839f0042924a7b50dc`, tree
`d526ccc60dc5ace9ec7cfdcd2ed8b0ae4e931cbe`, before freezing 4,221 build-input files.
No export contents were modified.

| Actual event on 2026-12-09 (UTC) | Timestamp |
|---|---|
| Export byte verification | `11:56:35.171383175` |
| Offline external build, root target only | `11:56:36.401369598` – `11:57:10.827808226` |
| Raw production-public backup | `11:57:11.170684755` – `11:57:11.698320187` |
| Exactly one registered live-handler fetch | `11:57:12.038653807` – `11:57:12.707287273` |
| Immediately-before-record cutoff | `2026-12-09T11:57:12.707306299Z` |
| Actual record observation | `2026-12-09T11:57:12.707306500Z` |
| Real normal recording completed | `11:57:12.835489417` |
| Full verification completed | `11:57:14.544289800` |

The actual v3 population was accepted without guard changes. One HTTP 200 response
contained 50,464 bytes; the registered handler produced/recorded 25 prices, skipped
four labels and emitted zero canaries. The frozen verifier passed: **Bonn 27 /
Hannover 0 current prices, Hannover 0 acceptances, 35 corrections (25 + 10), all
116 real original price rows unchanged**, including all 65 older Bonn rows.
The 24 typed acceptance payloads, three retained legacy acceptance keys, two
specific retained old pointers and 25 new contract observations also passed.
Final history counts were Bonn 116 / Hannover 25. Again, cutoff and observation
were only 201 ns apart.

| Candidate-specific artifact/binding | SHA-256 |
|---|---|
| Frozen 4,221-file input content manifest | `46dae0a5f6e539f5a69b1828de569e1672ad40bb9252de49e7bbd3a351a56838` |
| Helper used for candidate run | `dc26d19da6f1c1fb7315a1744b0930ea7ede177207411fa9cf62be7c01b467bc` |
| External harness Rust source | `26dac403300a9dc93c5ea2b2c72611c0f835fc68580cb4d450d5fc014fb6d316` |
| External harness manifest | `e3e1fb7606757bb8799acb1ebfe9d3a4ed462534ab3be6f7dcf89fa0505988e2` |
| Actual compiled external harness | `6bbe9b060efa08b890e7b794623e1900f75471d677d035a3da749644ab0a9ce9` |
| Parent-owned verifier copied/used | `cb7f1199aea825706106eb40eff9a98fdfbbdee54d5670fc60066326bf15d974` |
| Source Cargo lock | `c3a57eb330afa9792fa4f1b70009ead2d511313a25a9ecbec23e8e98b04246a6` |
| Actual external harness Cargo lock | `2888afd638bff82365df847b569825fdbabdfe2ac4d5da02a85c7d523a639bfd` |
| Frozen original public backup, unchanged | `9ffff79e5a9aa6d85771eaacccd3015768ef9fde8287d0c1cc2f20a22e3a78a4` |
| Private post-transition public DB | `5f2b425899bbd720ff1ee260420b575e2597a1fd2d720460da60d4d24675a916` |

The candidate scope retains aggregate `handler.json`, `verification.json`,
`result.json`, the file-hash manifest, exact helper/verifier/harness sources,
external lock/binary, frozen baseline and private working clone. This proves the
bounded real public-data transition against byte-verified candidate source, **not
release-server binary equivalence or approval of the owner's still-separate
build/test/private/seed/operational cycle**.

## Completed preliminary working-source rehearsal

Evidence scope:
`target/pur-public-upgrade-20261209T115022Z-162ac1dc9aaa/`.
Its `result.json`, `handler.json` and `verification.json` are aggregate-only.
`source-files.json` defines the content binding. The scope also contains the
frozen original `before.db`, private working `data/public.db`, captured verifier,
exact `helper-used.py`, external harness source/lock, compiled harness copy and
offline build diagnostics.

| Actual event (UTC) | Timestamp |
|---|---|
| Frozen source/run start | `2026-12-09T11:50:22.903635998Z` |
| Offline build | `11:50:24.190969118` – `11:50:57.789686213` |
| Raw public backup | `11:50:58.049302486` – `11:50:58.582561503` |
| Exactly one live PUR fetch | `11:50:58.900573616` – `11:51:00.038200912` |
| Immediately-before-record cutoff | `2026-12-09T11:51:00.038232561Z` |
| Actual record observation | `2026-12-09T11:51:00.038232762Z` |
| Record completed | `2026-12-09T11:51:00.167248969Z` |
| Final evidence completed | `2026-12-09T11:51:01.851003407Z` |

The frozen input was the explicitly requested working source at
`/root/Documents/schrott-mcp`, copied before compilation, **not an approved commit
or final exported release**. Its 4,220-file content snapshot matched before/after
freeze and stayed unchanged through verification. The live public preimage
matched the owner's complete exact **v3** manifest; no guard was broadened.
The cutoff and observation are only **201 ns apart**; the successful comparison
therefore used the verifier's nanosecond-safe ordering, not microsecond truncation.

| Aggregate result | Verified value |
|---|---:|
| Registry entries for exact PUR URL / scrape calls / record calls | 1 / 1 / 1 |
| HTTP status / source bytes | 200 / 50,464 |
| Parsed/recorded prices / skipped labels / canaries | 25 / 25 / 4 / 0 |
| Bonn / Hannover current prices | 27 / 0 |
| Bonn typed / retained legacy acceptances / Hannover acceptances | 24 / 3 / 0 |
| Branch misattribution / superseded-mapping corrections | 25 / 10 |
| Original prices fully preserved, all fields and IDs | **116** |
| Older noncurrent Bonn rows proven against actual frozen backup | **65** |
| Retained specific old pointers | 2 |
| New contract observations | 25 |
| Final Bonn / Hannover price history | 116 / 25 |

### Exact hashes

| Artifact/binding | SHA-256 |
|---|---|
| Frozen input content manifest | `dd883ebb0454e3051c1821c80642e62720294cdcc33c426a1bd92e7fdd23dad6` |
| Helper used for the successful run | `3f98c602d8d73053ad4128a3140f878da6fed37a0b530ef71debbc83a8998841` |
| External harness Rust source | `7068b24f6575ecf0df6292c9ecacae32b29815229992cc57568ce40e1922d1b0` |
| External harness manifest | `f0efdc63cc3f9d1f03c438901c8061df627e470b0dee04e374719b7e2e959fc7` |
| Actual compiled external harness | `9d418c8a27d831bbe02c03b119a4b3475f7d746bf75a8c29f4346738654f987c` |
| Captured parent-owned verifier | `cb7f1199aea825706106eb40eff9a98fdfbbdee54d5670fc60066326bf15d974` |
| Source Cargo lock | `c3a57eb330afa9792fa4f1b70009ead2d511313a25a9ecbec23e8e98b04246a6` |
| External harness Cargo lock | `2888afd638bff82365df847b569825fdbabdfe2ac4d5da02a85c7d523a639bfd` |
| Frozen original public backup (unchanged through run) | `9ffff79e5a9aa6d85771eaacccd3015768ef9fde8287d0c1cc2f20a22e3a78a4` |
| Private post-transition public DB | `5be6465a1c452bf19403e02720b4a6ce6981e7f72f48d161def106bc252872d4` |

Toolchain: `cargo 1.100.0-nightly (3d7cf6e93 2026-09-25)` and
`rustc 1.100.0-nightly (5ceaf6608 2026-09-25)`. The external lock retained only
registry-package versions/checksums already in the supplied source lock.

Each successful rehearsal fetched exactly once. The second, separate candidate
rehearsal followed the owner's explicit new source/commit/tree steering; there
was no automatic retry. No candidate Rust/source edits, production configuration
changes, commit, push, deployment, production application opener or production
correction occurred. Parent review and release binary/private/seed/operational
gates remain separate.

## Subsequent owner review, 17:22 UTC

The owner read the complete current 567-line helper, reproduced all eight local
guard tests and reran the saved candidate's frozen verifier against its actual
PUBLIC before/after copies and actual cutoff. The aggregate verification passed
again, including all 116 original price rows. Current reviewed helper SHA-256:
`a2ed34e910a5cb6272e78cedbba2025b06f6c84b7ed14123bcd637e696216753`.
This includes later local-test/guard additions; it is deliberately not equated
with the earlier candidate-run helper digest `dc26d19d…`.

The bounded private-source rehearsal and helper safety are accepted by the
owner. The live preimage has since advanced to the separately captured v4
timestamp, so a new exact candidate must repeat the public-copy rehearsal.
No release-binary/private-auth/operational or production approval is transferred.
