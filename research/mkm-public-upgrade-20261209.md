# MKM exact-source PUBLIC-copy scheduler rehearsal — 09.12.2026

## Result and boundary

**Passed** against exact candidate
`f7ebbb9e851e77e013e1dde32374da728826bb9c`,
tree `9377db583fb9c5a9f8a93652fcec5df061eca4c9`.
This is an external harness linked to **byte-verified, privately frozen candidate
source**, not the release server binary. Parent review and the separate exact
release/private/seed/operational gates remain required. No production repair,
migration, force ingestion, restart, deploy or release approval is asserted.

Successful evidence scope:

`target/mkm-public-upgrade-20261209/run-20261209T175222Z-0fa622b368d0/`

Its `result.json`, `scheduler.json`, `verification.json`,
`supplemental-checks.json`, command records and logs retain the actual proof.
No shipping code, export, dossier, oracle or PUR file was edited by this task.

## Guarded reproduction

The prepared helper/template/tests are owned only under
`target/mkm-public-upgrade-20261209/`. Execution requires an explicit candidate
export, full commit/tree and a separate private-execution flag:

```sh
python3 -B target/mkm-public-upgrade-20261209/test_guards.py
python3 -B target/mkm-public-upgrade-20261209/rehearse.py \
  --source /root/Documents/schrott-mcp/target/predeploy-f7ebbb9e/src \
  --commit f7ebbb9e851e77e013e1dde32374da728826bb9c \
  --tree 9377db583fb9c5a9f8a93652fcec5df061eca4c9 \
  --execute-private-copy
```

The actual authorized execution fetched/recorded once. These commands are
reproducibility instructions, **not an autonomous retry request**.

### Source and dependency binding

- All **8,245 export files** matched Git blob bytes, with no extras/missing files,
  symlinks, working-tree `.git` or nested build target allowed.
- **4,222 build/verifier input files** were copied into the owned private scope.
  Their canonical sorted path/SHA-256 manifest was checked against both export
  and frozen copy before and after execution. The frozen verifier keeps its
  original relative path, so its oracle is the frozen candidate's oracle.
- Frozen MKM handler SHA-256:
  `f4f38751a3f0ebb390c07d9a00821ccb0c27bb0487c20e069a08a2dcf1412da6`.
  Frozen v4 PUR Store module SHA-256:
  `e9fc6a5bb1e427312b4bd5a2851d66db5f2a6e4f75f566402100e26e75b06df1`.
- The external manifest uses exact direct dependency versions from the candidate
  lock. A copied lock was adapted with `cargo update --offline --workspace`;
  every resolved registry name/version/source/checksum had to remain a subset
  of the candidate lock **before** `cargo build --locked --offline`.
  Only the external workspace package was added; unused server dependencies
  were removed. The export's lock was never changed.
- Compilation used **only the existing root Cargo target**, two jobs,
  `CARGO_INCREMENTAL=0`, disabled automatic toolchain installation, a private
  TMPDIR and offline resolution. It did not use, inspect or poll the separately
  running release cycle's build target.

The first attempt at 17:51 UTC stopped at fresh offline lock generation because
the index marks candidate-locked `pin-project-lite 0.2.17` as yanked. It made
**no production connection, app DB open or HTTP call**. Its frozen evidence is
retained at `run-20261209T175127Z-720ca0615ca3/`. The helper was corrected to
preserve the existing candidate lock while adding the external workspace,
without online resolution, version upgrades or a relaxed binding check.

## Isolation and actual scheduler path

1. A new, exclusively created **0700** marked run scope contains all private
   data. No reusable user-supplied data directory or production path is accepted.
2. The **only production connection** was raw Python SQLite to the fixed
   `/var/lib/schrott-mcp/public.db`, escaped URI **`mode=ro`**, verified
   **`query_only=1`**, explicit read transaction and SQLite backup API. Public
   schema/size checks, backup timeout and private backup `quick_check` passed.
   The frozen original `before.db` is **0400** and its hash stayed unchanged.
3. `data/public.db` is a distinct 0600 private clone. Only this compile-time-bound,
   marked private scope reaches `PublicDb::open`. A **new synthetic InternalDb**
   was created there; no production internal DB or keys/accounts were copied.
   The helper never inspected/exported an auth row or key file. Internal SQL
   verification reads only ingestion run/step/fetch tables.
4. The registry had exactly one matching MKM slug/URL. The external Rust harness
   called real `InternalDb::create_run`, then
   `scheduler::run_due_with` with **only that one registered handler** and
   explicitly **PRIVATE-fixture `force=true`**, then real `finish_run` using
   actual returned counts/status. No seeding, direct-record shortcut,
   `mkm_probe`, handwritten price/journal SQL, backdated timestamp or fake step.
5. The scheduler itself performed the normal typed MKM fetch/record route and
   wrote its actual step and canonical overview raw-fetch journal. This is the
   scheduler's normal aggregate fetch journal, not a claim that every auxiliary
   CSS/imprint request has a separate raw-response archive.
6. The **frozen** `scripts/verify-mkm-release.py` ran read-only with explicit
   `--data-dir <private data>` and the actual immediately-pre-run UTC `--since`.

## Observed transition

| Actual event, UTC | Timestamp |
|---|---|
| Initial exact export verification | `2026-12-09T17:52:24.545106787Z` |
| Consistent raw PUBLIC backup | `17:52:46.027325628` – `17:52:46.930403946` |
| Actual `--since` cutoff | `2026-12-09T17:52:47.687396356Z` |
| Real run start / step start | `17:52:47.687402468` / `17:52:47.688616455` |
| Scheduler fetch and typed ledger observation | `17:52:48.268781257` |
| Real step finish / run finish | `17:52:48.313391601` / `17:52:48.314677062` |
| Main verification complete | `17:52:55.320114328` |
| Final all-file export re-verification | `17:54:34.460132233` |

| Check | Verified result |
|---|---|
| Synthetic ingestion bookkeeping | **1 run / 1 step / 1 raw-fetch row**, all matching the actual run/slug; completed `ok`, **47** items, no warnings/canaries |
| Canonical overview fetch | HTTP **200**, **248,260** bytes |
| Frozen MKM release verifier | **61 articles / 47 numeric / 14 request-only / 47 Current**, `ok=true`, `failures=[]` |
| Conditions and source ownership | Reviewed per-article oracle, quantity/tier/flat forms, normalized upper bounds, immutable-price versus fresh-Current timestamps, typed ledger and article-aware material acceptance conditions all passed the unmodified verifier |
| Original price history | **206,132 rows**, all **21 original columns**, field-for-field unchanged with their original IDs |
| Original article ledger history | **139 rows** unchanged, **exactly 1** real new snapshot appended |
| Real unrelated canaries | **4,204 Current rows**, **1,755 acceptance rows**, **3,944 traders**, **83 materials**, **34 legacy `current_prices_new` rows** and **1 Hofmann cutover** unchanged |

There were no existing same-MKM-trader foreign-source Current rows to exercise;
that check correctly reports **0**, not a fabricated injected foreign-source
canary. No retirement or ID rewrite was synthesized. Fourteen is the count of
request-only **articles**, not a claim of fourteen material-acceptance rows.
Gross/net, service-fee and consumer payout semantics were not broadened.

## Integrity and footprint

| Binding/artifact | SHA-256 |
|---|---|
| Frozen 4,222-file content manifest | `1e0ec8fe6896a6221ceebbf7de7a1068b6b5c6c38e8bb911ff0fe66f2ee88e09` |
| Exact executed helper | `2a5108d430fc2a67c734c1901657571053d21a10d7ce6898faa49b2c082fbb8e` |
| Scope-bound Rust harness | `2f0d21b503e442a1cd3712e2b28c17b4295b3c8b7e2f54551bf2103b5cc49dfe` |
| External harness manifest | `529a24f4c8f847197ecf50ef7351c0d336af34a50ddcc80c824678a06ed74548` |
| Actual external executable | `d118020fe1c933f5c27faa1894e1ecb6b1d604c4d5caaab8a933561f3d74bd53` |
| Frozen candidate MKM verifier | `e9be389ce66abc1ef3ea19cc5a2b3632b0b37fc4dd65fb9cf2d0a860b95ca3b5` |
| Source Cargo lock | `c3a57eb330afa9792fa4f1b70009ead2d511313a25a9ecbec23e8e98b04246a6` |
| Actual external Cargo lock | `cc987a7c3cfb15f06e2b235580f42e97e1192c2ee7588615e563724f2ad772e4` |
| Frozen original PUBLIC backup | `639d4e42ee983bfe0a8b71e9828e6e4adaaf4b4659c5e42b3140f87539ed0726` |
| Private post-transition PUBLIC DB | `78c84751f6c7093cf97f6f46b833f4bccf237bfbc5aefaf24e64c4589880a1c7` |

At run completion the successful scope occupied **489,576,630 bytes**; the
prepared task scope, retained failed attempt and measured added root debug-cache
growth together were **884,106,369 bytes (~843 MiB), below 1 GiB**. Only small
report/checksum metadata followed. Process supervision uses bounded logs, file
sizes, timeouts and a 900 MiB growth tripwire, killing only its own child process
group on refusal. No cleanup/cache deletion was performed; no release 8 GiB gate
was altered or bypassed.

**13 synthetic local guard tests passed**, with zero production/HTTP/Cargo calls:
read-only consistent backup, frozen mode, missing/internal/symlink input refusal,
owned marker/mode, exclusive creation, nanosecond UTC ordering, original-history
and unrelated-Current mutation refusal, exact export bytes, identity/worktree
refusal, budget refusal, and no-candidate/no-execution refusal.

The toolchain was Cargo `1.100.0-nightly (3d7cf6e93 2026-09-25)` /
rustc `1.100.0-nightly (5ceaf6608 2026-09-25)`. Build logs retain unrelated existing
PUR/seed warnings without changing those files. Current helper/template bytes
match the exact saved executed copies. Public backup, frozen manifest and export
were rechecked after the transition. Public artifact/tool hashes are indexed in
the evidence `SHA256SUMS`; synthetic internal DB/key contents are not hashed or
exported there.

**Handoff:** parent may independently review this bounded source-linked
scheduler/recording proof alongside its still-separate release-binary gates.
No production app opener, production force-run/private-journal fabrication,
MCP query, full-workspace tests, commit or deploy occurred.
