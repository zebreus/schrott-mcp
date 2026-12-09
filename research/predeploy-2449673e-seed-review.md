# Pre-deploy source/seed-input review — 2449673e

**Disposition: APPROVED, bounded to the 72 reviewed dossier source inputs and
the qualified PUR source-attribution corrections in this exact candidate.**
No source blocker remains in this scope. **Compiled seed, exact binaries,
private upgrade/probe artifacts and deployment are NOT approved by this report.**
Original candidate `316f7396` remains **BLOCKED**; its report is not rewritten.

- Commit: `2449673ef87bf504a2f4a9839f0042924a7b50dc`.
- Tree independently resolved: `d526ccc60dc5ace9ec7cfdcd2ed8b0ae4e931cbe`.
- Read-only export: `target/predeploy-2449673e/src`.
- Scope: `/tmp/opencode/plugin-release-316f7396-effective-slugs.json`,
  **72 unique slugs**, SHA-256
  `93860ed265169996278b2692096c8ac195337f95a294151b9e2de68b11ecf62d`.
- Standards: [README source/overwrite rules](../README.md#feedback-triage-schrott_feedback)
  and [seed contract](../docs/trader-seed.md). Prior bounded findings:
  [316 source review and correction follow-up](predeploy-316f7396-seed-review.md).

## All 72 inputs accounted for

**69 unchanged + Wettenberg + Hannover + Bonn = 72.** More precisely,
**69 of the previously approved 70** dossiers are unchanged; Hannover, the
remaining previously approved dossier, received further changes and was
re-reviewed below. Do not claim all 70 are byte-unchanged.

The audit compares each complete dossier against its original `316f7396` Git
blob and the original review's recorded SHA-256, then against the new commit and
export. `manifest.json.dossiers` enumerates **every slug**, both Git object IDs,
both SHA-256 values, export equality, field differences and timeline preservation.
For each unchanged row, the old/new **Git blob IDs and full bytes are identical**;
its original cautious-note approval therefore carries forward without pretending
to freshly verify unresolved legacy trader facts.

Additional independently checked boundaries:

- **72/72** new exported dossier bytes match their new candidate Git objects.
  The export's entire **3,945-dossier** file population and every corresponding
  Git blob also match; there are no extra/missing dossier input paths.
- Every original `## Timeline` body survives as an **exact byte prefix** in all
  72 files, including the three changed files. The same holds relative to
  correction baseline `22612dab7a973dcdf705396de24fe181b97a879a`.
  Historical mistakes remain visible with additive corrections, not overwritten.
- **All 72 frontmatter blocks are unchanged since `22612dab`.** Compared with
  `316f7396`, the only frontmatter change is the reviewed **Bonn phone**.
  No new identity, address, GEO, certification, status or service-field approval
  is introduced.
- Seed compiler `crates/ingestion/build.rs`, seed application
  `crates/ingestion/src/seed_traders.rs` and handler registry are unchanged from
  `316f7396` and match the export. This does **not** substitute for checking the
  newly generated embedded JSON or boot delta.

## Changed-input dispositions

| Dossier | Candidate Git blob | Disposition |
|---|---|---|
| `dossiers/he/he-wettenberg-krofdorf-blum-marco-schrottentsorgung.md` | `ccf85188c038b77a9c63172a78b861b7ec63f779` | **B2 correction accepted** |
| `dossiers/ni/ni-hannover-p-u-richter-umweltdienste-rheinland.md` | `0179f4a659520063966bae4ac8cdfea7c0e12ba7` | **Qualified overview/append accepted** |
| `dossiers/nw/nw-bonn-pur-umwelt-p-u-richter.md` | `fc7badc61359bc47b0165caea0785ba4fddaf258` | **B1 and qualified overview/appends accepted** |

### Bonn phone — B1 resolved in the new source, not retroactively in 316

The candidate retains `phone: '+49 228 95129-0'` and its additive 9 December
field-specific evidence note. Fresh independent operator `/kontakt` and
`/impressum` captures both publish that Bonn number and Friesdorfer Straße 176;
the Impressum identifies the same company, HRB 8793 Amtsgericht Bonn.
Neither contains `9512918`. The correction avoids reasserting an unsupported old
seed number. Two pages of one operator are **not** two independent identity
sources; no claim that the old number is disconnected is made.

### Wettenberg fees — B2 resolved by explicit withdrawal, history retained

The corrected file is byte-identical to the already accepted B2 correction:
the 9 December note withdraws 6 December's unsupported fee/eight-week freshness
claim; the overview limits October amounts to historical candidate evidence.
All older entries, including the erroneous one, remain unchanged.

A fresh independent homepage GET again finds **none** of the seven historical
amounts or an eight-week promise. Its price section/FAQ asks for an individual
offer according to container size, waste type and location. This supports the
withdrawal; it does not prove that the operator never privately quotes such terms.
Julias Container is still not silently equated with the unresolved scrap seed.

### PUR Bonn/Hannover dossier changes — qualified scope accepted

The two updated overviews and appended 9 December notes accurately distinguish:

1. **Positive Bonn evidence:** the current metal page is titled “Metall- &
   Schrotthandel Bonn – Tagespreise & Ankaufsrechner”, names **Anlieferung Bonn,
   Friesdorfer Straße 176**, and **Fahrzeugwaage Bonn-Bad Godesberg**. Independently
   counted **29 unique numeric ticker positions**, all EUR/t, dated **08.12.2026**.
   AGB §7 preserves the 10% deduction below 200 kg, mixed/sheet payment **above**
   100 kg and advance price request from 500 kg. The **15/20 EUR net** weighing
   charges are fees, not purchase rates.
2. **Genuine company-wide metal purchase:** the secondary-material page title
   includes **Bonn & Hannover**, and its hidden FAQ/JSON-LD says “Ja. Metalle
   kaufen wir zu tagesaktuellen Preisen an – die aktuelle Liste finden Sie unter
   Metallankauf.” AGB §1 includes Hannover/Seelze; §7 mentions delivery **or
   collection**. These sources do not support reviving “Hannover is container-only”,
   closure, rejection or `accepts=0`.
3. **Unproved branch-specific tariff:** those general statements do not identify
   a Hannover receiving yard or establish the exact numeric tariff/conditions
   for Entenfangweg or Hannover collection. Conversely, Bonn delivery evidence
   does not establish that the list is **never** usable outside Bonn. Both
   overviews preserve that distinction.
4. **Observed bad attribution, not exclusive historical ownership:** the cited,
   hash-checked saved public capture contains **25 Hannover current prices,
   24 positive acceptance rows and 26 Bonn current prices**. This independently
   corroborates the dossier's quoted snapshot counts, **not a fresh production
   measurement**. The notes describe the latest price-derived write effects,
   preserve earlier acceptance-provenance uncertainty and require guarded
   correction/history retention rather than asserting no earlier independent
   evidence ever existed. The separate
   [provenance follow-up](pur-acceptance-provenance-20261209.md) adds zero rows in
   19 historical snapshots but explicitly does not prove continuous absence.
5. **Pending production repair:** the prose says the source attribution must be
   repaired, not that production already changed. No source/certification/GEO/
   service reapproval or backdated new Bonn observation is asserted.

The inherited Bonn structured description still describes its dated October
price snapshot; unchanged frontmatter is not being recertified as a new tariff.

## Handler/source boundary, without repeating the runtime audit

The new exported handler is bound to Git blob
`ef0b92bc963219e1344cbf9054fbc317d6848e9f`, SHA-256
`7c47720e5fa688bb7d585abb50e857e27eede3e61f4106926f4e5f0314268c81`.
Its source-visible changes restore the **Bonn slug**, keep the same primary URL
and EUR/t→EUR/kg normalization, and derive note dates from the parsed source
date instead of hardcoding 23 November. This attribution is source-supported.
The four skipped labels are not treated as operator withdrawals: fresh HTML
still prices **Bremsscheiben** and **Alu-Geschirr**.

The new typed ingestion adapter dispatches this source to the atomic store;
it is not a second Hannover tariff source. The candidate/export hashes of
`public/{pur_bonn.rs,prices.rs,mod.rs}` exactly match the three final hashes in
[the independent atomic/v3 review](pur-atomic-review-20261209.md#final-closure--r2-correction-and-exact-v3-1149-utc).
That report's **111 store + 22 external tests** and exact-v3 disposition remain
separately owned evidence; this review did not rerun or expand that runtime
audit, execute a cutover, inspect a production DB, or establish a fresh preimage.

## Fresh dossier gates

All four commands passed, exit **0**, against baseline `22612dab`; current
dossier bytes were first checked equal to the exact candidate/export:

- `wave_gate.py`: 2 dossiers, 2 added bullets; form/enums/overwrite checks green.
- `check_pre_wave_notes.py`: 0 deviations.
- `check_note_order.py`: exact prefix/tail/order, no duplicates.
- `check_note_claims.py 22612dab 2449673e`: 0 unsupported field-change claims.

Logs and their SHA-256 values are in the evidence manifest. These are source
shape checks, not source truth or compiled-seed tests; no Cargo build/test was
started here.

## Evidence and remaining release boundary

All new artifacts are under **`target/predeploy-2449673e-seed-review/`**; no old
report, export/build file, dossier or implementation was changed by this review.

| Artifact | SHA-256 |
|---|---|
| `manifest.json` | `8e4f5ed1d7e5afb8452187958b0abeed183665f2f66ec7db8831e5ee4f4251ee` |
| `source-scope-supplement.json` | `1e37e3dc6ba863ae389633d5a39dd2b25e2ca033351f972f6b9a3919dc0d8a97` |
| `dossiers-since-316.diff` | `e9dd6ca3b86b70c9292a1f9ba36cd80f13b2a385d86932b177cea915e8668eb1` |
| `dossiers-since-226.diff` | `d9dc0e48ad669627e067c6c0edb536e1978376ca5b9f410f451cb5c9113bc9fb` |
| Corrected Wettenberg dossier snapshot | `d946f03ce82657a09459a0fa52aad03993b019e4dd5da1001e05d67138166355` |
| New Hannover dossier snapshot | `ce0e2b59d1707b7971534c487136d061e7b3470731ad8dbd4bad2d223bc6cd61` |
| New Bonn dossier snapshot | `7a02a9612ef8b23c3b178c80c5a232ea0fc8d20cb18303a7645e894e5eca12ec` |

Six independent primary GETs returned HTTP **200** at **11:57:28 UTC** on
9 December. `manifest.json.source_captures` binds each URL, bytes and SHA-256.
All five PUR captures reproduce the earlier reviewed primary HTML exactly;
the fresh Julias homepage has SHA-256
`5618480c145ba58872afdebdd2314613ecc9422b9977a4979cebf9dd3aef2afc`.
The manifest also binds the prior report/evidence and relevant source objects;
the supplement binds saved-public-count corroboration and atomic-review hashes.

**Still required:** fresh exact compiled-seed/binary/build/test and private
first/second-boot artifact gates, plus separate rollout/preimage/operational
approval. The former 72-row effective count, 936-test result and old binary
hashes are **not** evidence for this candidate's runtime delta. Any measured
new scope must be reconciled separately. No polling/waiting for the ongoing
build, production/account/key access, commit, deployment or restart occurred.

Disk note: review artifacts are approximately **0.6 MiB**; no database/build
copy was created. Available disk was already **6.60 GiB**, below the requested
7 GiB floor before this review wrote artifacts. Capacity restoration remains an
owner operational issue, not a source-input approval.
