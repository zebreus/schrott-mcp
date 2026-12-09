# PUR Hannover acceptance provenance — follow-up, 9 December 2026

## Outcome and bounded owner disposition

Follow-up to [the location-owner report](pur-location-owner-20261209.md),
specifically its unresolved earlier-acceptance question and correction-plan
step 3. **No independent earlier positive acceptance was found for any of the
24 exact Hannover keys. All 19 inspected historical public backups have zero
Hannover `trader_materials` rows, including zero negative rows.** This is a
positive measurement of those saved database states, not proof of continuous
absence or that Hannover never bought these materials.

The earliest located DB state is **5 December 02:29:18 UTC**; the latest
pre-first-bad-run state is **17:04:47 UTC**. The first bad-handler run starts
at **20:37:18 UTC**, according to the already collected, narrowly scoped
handler metadata in the original report §2. No internal DB was reopened here.
The commit itself, `aeeb884c044ac7862789e5135c4f41a176374860`, is dated
**15:50:24 UTC**: **16** backups precede that commit; another **3** follow
the commit but precede the first bad-handler run. Do not confuse those two
historical boundaries.

**Recommended owner disposition for all 24 keys: withdraw the currently
unsupported branch-specific positive claim to unknown, preserving the complete
latest row in the correction ledger below.** This is a source-scope / evidence
quality decision, **not an assertion of exclusive writer ownership**, not a
restoration of a known earlier negative state, and not execution approval.
Do **not** substitute `accepts=0`, “kein Ankauf”, “keine Annahme”, closure,
or a categorical statement that the material was never previously accepted.
No key has independently established Hannover-yard support to retain or restore
in the inspected evidence. Equally, no key has evidence sufficient to deny
acceptance. The gaps described below remain explicit.

Preserve this qualified positive statement separately:

> PUR advertises metal purchase as a company service for Bonn and Hannover.
> Delivery at Entenfangweg, a particular Hannover/Seelze receiving yard,
> collection terms and the application of the exact listed tariff there remain
> unverified.

The operator's service page is titled **“Sekundärrohstoffe in Bonn & Hannover”**
and says **“Ja. Metalle kaufen wir zu tagesaktuellen Preisen an – die aktuelle
Liste finden Sie unter Metallankauf.”** Its company/region scope is genuine;
it does not enumerate these 24 material keys as independently confirmed
acceptances at the Hannover address. Source:
<https://pur-umwelt.com/leistungen/sekundaerrohstoffe>, HTML already captured
9 December 01:48:17 UTC, **43,065 bytes**, SHA-256
`12ce1bed48b95fa60ec6e4c408a38fc363979071da289357473a92f9083456e4`
(`target/pur-location-owner-20261209/leistungen-sekundaerrohstoffe.html`).
The original report §1 supplies the related Bonn-delivery and AGB evidence.
This follow-up does not turn old container-only dossier language back into
a current prohibition.

## Read-only scope and snapshot coverage

Discovery was names/paths first: the repo's `target/` and its known
`predeploy-316f7396/source/`, plus the rollout backup root identified in
`scripts/release/rollout.py:68`. The latter contains exactly **19**
`rollout-*` directories, each with `data/public.db`. The repo `target/`
listing has only one `predeploy-*` directory; its pristine `source/public.db`
is a **9 December** snapshot, not an earlier history point. The named
`/var/backups` directory had no schrott-mcp backup entry. This is a bounded
search of these locations, not a global assertion that older backups do not
exist. Unrelated projects and private-artifact directories were not searched
recursively.

Only the **20 exact `public.db` files** below were queried. Each connection
used SQLite URI **`mode=ro`**, **`PRAGMA query_only=ON`**, read back as **1**,
and an explicit read transaction. No application DB opener or migration ran.
Queries selected only public trader identity/service-state fields, the exact
trader's material rows, table/schema names and restricted counts. No internal
DB, private auth/account/key file or personal/customer data was opened.
There were no production DB connections or writes, builds, dossier/code edits,
commits or deployments. Only this research note was added.

Every database SHA-256 was checked again after its queries and was unchanged.
All **20** `public.db-wal` files are **0 bytes**, SHA-256
`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`;
there is no uncounted WAL payload behind these file hashes.

For **every one of the 19 historical snapshots**, exact slug
`ni-hannover-p-u-richter-umweltdienste-rheinland` resolves to **trader 1096**.
All five restricted counts are **0**:

1. `trader_materials` (all values, not just `accepts=1`);
2. `prices` (retained observations);
3. `current_prices`;
4. `article_acceptance_owners`;
5. `source_article_snapshots`.

The empty material-row list's canonical JSON SHA-256 is
`4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945`
(`[]`). This rules out a surviving earlier positive row **in each inspected
saved state**, rather than merely failing to find a provenance URL.
`dropoff_json` and `pickup_json` are `{}` at the earliest and latest historical
endpoints checked, and `status=pruefung`; those are not rejection evidence.

### Exact historical artifact inventory

Full path for each row:
`/root/Documents/schrott-mcp-rollout-backups/<directory>/data/public.db`.
Directory timestamps are backup labels; the independent file-mtime endpoints
are 02:29:18.986440 and 17:04:47.316974 UTC on 5 December. Neither filenames
nor mtimes constitute an append-only event history.

| Directory | Bytes | `user_version` | Public DB SHA-256 |
|---|---:|---:|---|
| `rollout-83bd6c77-20261205T022918Z` | 148639744 | 16 | `f4621f754d91ca6cb543dd3cf1d1c5c6a5f5f00c013f9fde2012e72e31b0ebbe` |
| `rollout-27d57dbf-20261205T034952Z` | 148865024 | 16 | `4ee5b010492e05a897b0efa7e965d89f7bc46bf785f2df8934934a6dd22465da` |
| `rollout-ea735c63-20261205T041457Z` | 149008384 | 17 | `aa5a9de715aef249ae1d5f8381b4e098608e5076319e1c0e8b2f422fb9eff72e` |
| `rollout-7e9b9ca8-20261205T045515Z` | 149016576 | 17 | `fd7081490cf1d26addce120367f839a1880514d4ce9ff1ecdc7115ba79405a2f` |
| `rollout-5a293d09-20261205T054419Z` | 149037056 | 18 | `3d1f06450668ad85eb3b0e4406b7148fcbfdbe10d6bd394e25b710966bbc3b6b` |
| `rollout-99bc95d5-20261205T064636Z` | 149057536 | 18 | `044e47406d9d0f2d0447dbcb96e84dc8b57a5869ff5a8c92ac1f61d7220d7c7f` |
| `rollout-cf555b60-20261205T075754Z` | 149159936 | 18 | `fc1cf647116e85e3358bacdd2659673fc10d0c5875cb34a011353a034ec05478` |
| `rollout-16ab26a0-20261205T085833Z` | 149176320 | 18 | `fe1c653dde765f5614a5b0e2039d4df5cb4926f501b7121684a73d96fd40ba79` |
| `rollout-d2b5e656-20261205T114412Z` | 149245952 | 18 | `a9697a3b7ac794aa868295806f0387b89fa78e1c97d228cf1ce1c1dc76682041` |
| `rollout-3e15490f-20261205T124323Z` | 149319680 | 18 | `d15058ab339c142733f0bca5528cf1a6647489ee78aa5dd11c4bb0fb08577ceb` |
| `rollout-4ab3a78f-20261205T130824Z` | 149438464 | 18 | `920dc335b5a03ca0aecf8555745689e1cc0c913a2938278194eb833e67e5e47e` |
| `rollout-ccf689d1-20261205T131859Z` | 149442560 | 18 | `0a82db16adb7e49b8d3948474514bbd699d5b6ac87c786043038f9ea599d31b5` |
| `rollout-a1493eec-20261205T133648Z` | 149450752 | 18 | `b36b4b16c896d3ee836d75b50624cafa4f15872ff512959c4b7d9f2a8526472f` |
| `rollout-1d698011-20261205T134959Z` | 149458944 | 18 | `2750cba2c74575677d5e8606c86117c216a7b864f880da25b8eb3ae9b7158bbe` |
| `rollout-ea2fc76b-20261205T153837Z` | 149520384 | 18 | `c515daac68f83802e0f983dc2a611e0cb65e6051f8d47d511d46795e48417eec` |
| `rollout-53f794ab-20261205T154844Z` | 149639168 | 19 | `74869ac14ea52abe80fd33c702d8ba5a23c87c26a9a2f19206f84c240a47dcc9` |
| `rollout-950ffdf6-20261205T160309Z` | 149643264 | 19 | `b74aaa9e476d886ebd5ff1108f3fe8c416f9635e5241c90c1fc8261b6a27065b` |
| `rollout-51cebde0-20261205T165122Z` | 149655552 | 19 | `7455334665b14bf0cffbc991921c6345d1540898585741a0fb6f0e02ebed2079` |
| `rollout-c8c9d977-20261205T170446Z` | 149839872 | 19 | `786ba674b70b875f2271f2b649f94e83dc13f8a2d87e20d5a2e8bfb697548624` |

Latest comparison artifact:
`/root/Documents/schrott-mcp/target/predeploy-316f7396/source/public.db`,
**157667328 bytes**, `user_version=19`, file mtime
**2026-12-09T01:35:54.205593+00:00**, SHA-256
`f389f3c53dea813e99a2b205cde172466e379fdaca4fb95dca3527fccc24aa81`.
Its Hannover counts are **24 material rows, all positive; 25 retained prices;
25 current pointers; 0 article acceptance owners; 0 source article snapshots**.
The full eight-column material-row list below has canonical SHA-256
`d3c1c4a371f88e37ff343f36d8a8f158ff5abf13fc9f89adb283de39ce36c717`.
Canonicalization is Python
`json.dumps(rows, ensure_ascii=False, sort_keys=True, separators=(',', ':'))`
encoded UTF-8, ordered by `material_id`, with no trailing newline.
This latest snapshot corroborates the original report's later public capture;
it is not a fresh live-production revalidation.

## Earliest repository history and the evidence it does / does not supply

These are tracked historical records and implementation evidence, not newly
verified operator commitments:

| Historical point | Exact relevant fact | Proper inference |
|---|---|---|
| `8cfbf8eddb80f014673111f733fa2ba17080ad9e`, 27 September 11:55:24, `recherche/ni.md:5,26` | Legend defines “Ankauf unklar” as existence established but no online purchase commitment verified; the PUR Hannover row is “Entsorgung/Schrott”, “Ankauf unklar”. | Earliest located research record explicitly marks purchase **unclear**, not 24 positive materials and not a refusal. |
| `67ea43f882e38576c91fef339d544b3b1b1834ae`, 27 September 12:34:51, `seed/traders/ni.json` | Exactly **1** matching row among **303** NI seeds; `status=pruefung`, `notes=Entsorgung/Schrott`, `provenance.ankauf_raw=Ankauf unklar`; no material list. | Seed identity/type is not proof of material-level purchase. The legacy `NewTrader` import defaults `accepts_dropoff=true`; that boolean is not a material acceptance row or a source commitment. |
| `eff32d92851fbd93ad6a8d6549e140018ae2e9d5` (29 September), then `27c99eddc21771a9a3e2bccabd2e118a0e2a8b2d` (30 September), same seed path | Exactly one matching row at each revision; blank `dropoff_json` / `pickup_json`, still `Ankauf unklar`, no material list. | No independent positive per-material seed assertion in these checked versions. |
| `5fe1ac8299407c9a52c7ddc3e0ae2e9bccb9a39f`, 30 September, Hannover dossier | Imported frontmatter remains `pruefung`, `Ankauf unklar`, empty service fields; timeline only “Entsorgung/Schrott”. | Dossier conversion did not establish the 24 keys. |
| `ba71867d5b16f1ed6641d6fa83a50caa10eaea4e`, 6 October; `c2814e057f171a9c3e3cb001e79961c09dc321cd`, 1 November; `c26551bbb5df36040fb55b0132530f4c022def46`, 5 December 15:29:37, Hannover dossier | Research quotes tariff delivery as “frei Friesdorfer Straße 176 in 53175 Bonn-Bad Godesberg” and later “Anlieferung Bonn”; frontmatter service fields remain blank and purchase provenance unclear. | This constrains **what that quoted source establishes**. Old prose asserting Hannover non-acceptance overreaches and must not become negative repair evidence. No independent exact Hannover-key support appears here. |
| `09da28dae7153598789c62b8269524ae4a74e028` = `aeeb884c^`, seed importer | `SeedTrader` has no material-acceptance list; `apply_seed_traders` calls `upsert_trader`, not `set_acceptance` (`src/seed_traders.rs:34–87,481–524`). | These dossier/seed fields do not themselves write the 24 rows. This does not exclude other writers. |

The pre-change handler's **six** on-ancestry file revisions, from creation
`b55a905777cc824d0e3348772702247219eda4f2` on 29 September through
`435e56ea…`, `6d052017…`, `6d5ef762…`, `ca654bfc…` and `5d32aa7918fc0640c0f5e730cba892b48f5379ce`
on 16 November, all declare the **Bonn** slug. Their corresponding registries
each contain **one** `pur_umwelt_bonn::handler()` registration.
At `aeeb884c^`, the handler registry has that call at line 281 and zero exact
Hannover-slug occurrences. `git log --all -S '<exact Hannover slug>' --
crates/ingestion/src/traders crates/ingestion/src/seed_traders.rs
crates/ingestion/build.rs` returned only **`aeeb884c`**, which introduces the
Hannover slug into the handler. This establishes the tracked handler change,
not the absence of manual/API/material writes in production.

The current overwrite mechanism is explicit:
`crates/ingestion/src/traders/mod.rs:871–912` writes direct positives and
fallback positives under the handler's resolved trader;
`crates/store/src/public/prices.rs:2239–2260` uses
`ON CONFLICT(trader_id, material_id) DO UPDATE` for **all six non-key columns**.
The schema has no `created_at`, source owner/URL or append-only acceptance
history. Its composite key is `(trader_id, material_id)`.
Thus current timestamps cannot distinguish an insert from the overwriting
of independently sourced earlier content. The zero-count historical states
add real evidence but do not change that schema limitation.

### Historical source-object hashes

These SHA-256 values bind exact `git show <revision>:<path>` bytes, not a
rendered excerpt. `dossier` below means
`dossiers/ni/ni-hannover-p-u-richter-umweltdienste-rheinland.md`;
`handler` means `crates/ingestion/src/traders/handlers/pur_umwelt_bonn.rs`.

| Revision / path | Bytes | SHA-256 |
|---|---:|---|
| `8cfbf8e:recherche/ni.md` | 54993 | `5b59b9e49dee3fb9afd5d173a70aa90b978ca44d8186daf6dc5890134c629e91` |
| `67ea43f:seed/traders/ni.json` | 151125 | `0780b75c764cf6eb680f9c92ca2149938151b156a6aa0e105690da8ce17fdc18` |
| `eff32d9:seed/traders/ni.json` | 219576 | `4185c2fc03013055274de9574cf8742aca0b359e1519a45efc359aa428032288` |
| `27c99ed:seed/traders/ni.json` | 219119 | `63de0d452a281ebd97e6b76e53b6b3e35ea9b3aa8248f774a33e0b355054e9ee` |
| `5fe1ac8:dossier` | 676 | `876dca3ecaa8628e7b80cb6a8314eec6956855ebe7f0838b6a5f99910d25f8dc` |
| `ba71867:dossier` | 2556 | `d76ac3dfa4f3778e7df59542db9884cb6d020b990a1b69ce6fefb7e080692133` |
| `c2814e0:dossier` | 7378 | `0468868977d90a1f9d4fb611ab02279f666a97e2e0011f87984385e8625f4f6c` |
| `c26551b:dossier` | 12577 | `92f062f85affb39f6536cfd9bc7345454f3c7d4fcf221a89be6b25f70fe482bc` |
| `aeeb884c^:crates/ingestion/src/seed_traders.rs` | 46753 | `031886b14a97f54f8ae835790714f606535b57472656429c9dd61cdf749fe3b2` |
| `aeeb884c^:crates/ingestion/src/traders/handlers/mod.rs` | 10086 | `b715757689aadf50a6dc063ccb553831939ad71d4afa498b293d5e6b9780fd32` |
| `aeeb884c^:handler` | 30439 | `357d6d8f11d6c38ebb4dac2975a978217a2811166f81cb78c2e29f45fb2604c8` |

## Explicit per-key disposition

Every key below is `(1096, material_id)`. **U** means the recommended guarded
withdrawal of the current Hannover-specific positive to **unknown**, with the
complete prior row retained in this ledger. It does **not** mean acceptance
is false. For **each** row: present in **0/19** historical snapshots; independent
earlier Hannover-specific positive support **not found**, exclusivity **not
proved**. There is no material-specific exception supported by this search.

Latest pathway classification is the demonstrated current writer behavior,
not a claim that no other writer ever touched the key. There are **22 direct
material keys**, of which one is also overwritten by a fallback, and **2
fallback-only keys**.

| Material ID | Material slug | Latest pathway | Disposition |
|---:|---|---|---|
| 2 | `stahlschrott-scheren` | Fallback from `eisenschrott-gussbruch` | U |
| 3 | `eisenschrott-gussbruch` | Direct | U |
| 4 | `mischschrott` | Direct | U |
| 5 | `kupfer-millberry` | Direct | U |
| 7 | `messing` | Direct | U |
| 10 | `aluminium-guss` | Direct | U |
| 11 | `aluminium-blech` | Direct | U |
| 12 | `zink` | Direct | U |
| 13 | `blei` | Direct | U |
| 15 | `edelstahl-v2a` | Direct | U |
| 16 | `edelstahl-v4a` | Direct | U |
| 18 | `kabel-alu` | Direct | U |
| 19 | `elektromotoren` | Direct | U |
| 532 | `kupfer-gemischt` | Direct, then fallback overwrite from `kupfer-spaene` | U |
| 544 | `edelstahl-gemischt` | Fallback from `edelstahl-v2a` | U |
| 1376 | `hartmetall` | Direct | U |
| 4939 | `kupfer-spaene` | Direct | U |
| 4942 | `aluminium-felgen` | Direct | U |
| 4945 | `kabel-mit-stecker` | Direct | U |
| 8000 | `zinn-geschirr` | Direct | U |
| 67204 | `batterien-blei` | Direct | U |
| 107762 | `aluminium-spaene` | Direct | U |
| 107764 | `aluminium-isoprofile` | Direct | U |
| 107811 | `kabel-ohne-stecker` | Direct | U |

## Correction ledger: complete latest values, not an executed repair

The following is the **full eight-column `trader_materials` preimage** in the
latest public snapshot, without inferred ownership fields. There are **24**
rows, **21** empty conditions and **3** nonempty conditions. Nulls and empty
strings are distinct and preserved. These values must not be changed into
historical “never accepted” evidence.

```json
[
  {"trader_id":1096,"material_id":2,"accepts":1,"conditions":"Annahme via eisenschrott-gussbruch-Ankauf","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":3,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":4,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":5,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":7,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":10,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":11,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":12,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":13,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":15,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":16,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":18,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":19,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":532,"accepts":1,"conditions":"Annahme via kupfer-spaene-Ankauf","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":544,"accepts":1,"conditions":"Annahme via edelstahl-v2a-Ankauf","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":1376,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":4939,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":4942,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":4945,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":8000,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":67204,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":107762,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":107764,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"},
  {"trader_id":1096,"material_id":107811,"accepts":1,"conditions":"","valid_from":null,"valid_to":null,"observed_at":"2026-12-08T21:13:30.566058965+00:00","updated_at":"2026-12-08T21:13:30.566058965+00:00"}
]
```

### Remaining uncertainty and execution boundary

- **Uncovered time:** no DB snapshot was located here for 27 September–
  5 December 02:29; snapshots are discrete, not continuous; the last saved
  pre-run state is about **3 h 32 min** before the first bad-handler run.
  An earlier independently sourced acceptance inserted/removed between saved
  states, or inserted after the last backup and then overwritten, remains
  logically possible. Repository history cannot rule out a manual/API writer.
- **Earliest positive evidence:** no inspected pre-run DB state has a
  positive Hannover key. The 9 December snapshot positively establishes all
  24 rows with their latest 8 December values, not their original creation
  time. The previous report's first successful handler run is evidence of
  the erroneous ingestion pathway, not a per-key insert audit log.
- **Owner decision, not fabricated provenance:** proceeding with U is
  defensible as withdrawal of unsupported current site precision after this
  bounded search, while retaining the uncertainty and company-wide positive
  statement. Do not label the repair “proven exclusively handler-created”.
  New independent branch evidence would require a separately evidenced
  retain/restore decision, not a silent exception.
- **Any future authorized correction** must re-read the live rows, compare
  all eight columns and the exact 24-key population with the ledger, preserve
  the actual preimage in the versioned correction manifest, and refuse
  unexplained/newer/foreign values. Stop recreation by the misregistered
  handler and coordinate the exact current-price pointer correction from the
  original report. Withdraw a positive assertion, not the trader or its
  qualified services. Keep historical prices under their original IDs and
  owners. This document contains no executed repair SQL or rollout approval.
