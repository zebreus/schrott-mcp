# Pre-deploy seed/source review — 316f7396

**Disposition: BLOCKED for this exact 72-row effective delta.** Seventy rows are
approved for their bounded changes; two require correction/evidence below.
History preservation is green, but “explained by seed” is not source approval.
This is not deployment authorization or approval of the entire existing catalog.

- Candidate: `316f73968e196532d437a7f9fc89463d69f03b30`;
  tree: `de0ebe1860bfda59923385e6ddda90c4ee68c00e`.
- Comparison: private pristine `source/public.db` versus private migrated
  `data/public.db`, plus `data-first-boot/public.db`, all beneath
  `target/predeploy-316f7396/`. SQLite opened `mode=ro`, `query_only=ON`.
- Standard: [README](../README.md#feedback-triage-schrott_feedback), especially
  source hierarchy, namesake/merge checks and documented nonempty overwrites
  (lines 179–281); [seed contract](../docs/trader-seed.md).
- No production access, account/key inspection, rebuild, dossier/code changes,
  commit, deployment or restart performed by this review. Only this report and
  local audit artifacts were written.

## Blocking findings

### B1 — Bonn phone: unsupported overwrite of a source-congruent value

`nw-bonn-pur-umwelt-p-u-richter`: **`+49 228 95129-0` → `0228 9512918`**.
These are different numbers, not formatting variants. Candidate dossier line 11
still carries the initial-import value (`git blame`: `5fe1ac829`, 30 September);
the appended 5 December note concerns the price handler and supplies no new phone
evidence. The unchanged seed application reasserts populated enrichment when the
notes/hash change (`crates/ingestion/src/seed_traders.rs:413–441,461–514`).

Direct operator [Impressum](https://pur-umwelt.com/impressum) and
[site-specific contact](https://pur-umwelt.com/kontakt), fetched 9 December,
both explicitly publish **+49 228 95129-0**, with Bonn, Friesdorfer Straße 176;
the Impressum identifies the same company and HRB 8793. Neither captured page
contains `9512918`. The existing public value agrees with this primary source.
This does not prove the old number is disconnected; it does mean the proposed
nonempty overwrite lacks its required evidence. **Phone change blocked; appended
historical note alone is acceptable.**

### B2 — Wettenberg note re-promotes withdrawn numerical fees

`he-wettenberg-krofdorf-blum-marco-schrottentsorgung`: the new
“unabhängiger Aktualitätscheck” of 6 December says the operator currently lists
fixed fees **349/549/599/649/799/949/1,249 EUR**, including eight weeks' standing
time. Its own preserved **23 November** timeline expressly says that list was
removed and retained only as historical October evidence. No new captured
6 December primary evidence accompanies the reassertion; the wave report merely
repeats it.

The directly captured [operator homepage](https://www.julias-container.de/) now
lists container sizes but **none of those seven amounts or eight-week terms**;
its FAQ says price depends on size, waste type and location and asks customers
to request an offer. The [Impressum](https://www.julias-container.de/impressum)
supports Marco Blum/address, not the numerical tariff. No structured purchase
prices change, but unsupported fee freshness would become public queryable
`notes`. **Appended note blocked** pending dated primary evidence or an additive
correction restoring the historical/unverified scope. Do not erase either older
timeline entry.

**Required next step:** owner disposition of B1/B2, then a new exact candidate
and fresh seed/source/upgrade gates. Do not cure this with direct production SQL
or approve this exact binary on the strength of the automated green result.

## Independently verified boundaries

- **72/72** effective trader changes independently reproduced using **all
  database columns**, not just the probe's selected columns: notes 72,
  description 1, phone 1; additionally `updated_at` and `extra_json.seed_hash`
  change on those same 72 rows. No other `extra_json` key changes/removals;
  all `first_seen_at` values survive. Slug sets/count remain **3,945**.
- Every old notes string survives as an **exact byte prefix**, followed by
  additions: **75 new timeline bullets across 72 rows**. All new full notes
  equal the embedded generated seed. No truncation, replacement or lost public
  history detected. All 3,945 trader rows are identical after first/second boot.
- All 72 dossiers are byte-identical to pre-plugin `main`
  `1115ffece43cfd0127fe751bdf80fe2dffd96ef2`, the exported candidate and working
  files. Latest scoped edits are six earlier main commits: `7cf18dc9` (1),
  `41d37df9` (23), `28d10da8` (42), `765b75ff` (2), `11cb129f` (3),
  `8050492a` (1). Plugin commit changes neither dossiers nor seed compiler/
  application nor the PUR handler. Thus these are **pre-existing unpublished
  seed backlog**, not new plugin dossier edits; that does not waive review.
- **No structured name, type, status, address, GEO or service/acceptance field
  changes, and no identity merge**, in the effective DB delta. The 20 PLZ
  clarification notes expressly
  distinguish catalog syntax from independent identity/address evidence.
  Directory leads remain leads, not field approvals.
- Full row-content hashes match before/after for **201,310 prices**, **4,251
  current prices**, **1,795 trader-material associations**, 137 article
  snapshots, 40 acceptance owners, the one Hofmann cutover and
  `current_prices_new`. Logical FTS content is unchanged. All 83 material
  definitions are unchanged except catalog-refresh `updated_at`; this is not
  source freshness ([contract](../docs/trader-seed.md#material-catalog-refresh-is-not-source-freshness)).
- Hannover's **description change is approved**: replacing the categorical
  “reiner Fokus auf Containerdienst / keine Schrottannahme” with the operator's
  company-wide metal-purchase claim and explicit uncertainty about Entenfangweg
  is supported by captured primary HTML: title “Sekundärrohstoffe in Bonn &
  Hannover”, FAQ “Ja. Metalle kaufen wir zu tagesaktuellen Preisen an”.
  The metal page specifies Bonn delivery/weighbridge; AGB §1 covers
  Hannover/Seelze but does not prohibit its metal purchase. The appended
  6 December correction preserves and expressly corrects the false preceding
  5 December note. No Hannover delivery, pickup or site-specific price approval
  is inferred.
- Targeted first-party checks also support the new **limited** observations for
  Dehner (company/services, not an approved Frankfurt acceptance address),
  Pfeiffer (operator candidate, not proven continuity with the old seed),
  REINMAINSCHROTT (placeholder Berlin address, no Stey identity proof), GÜN
  (towing locations, not scrap purchase), and RecyclingFix (named container
  operator; 14 free rental days then 3 EUR/day plus VAT, **not scrap prices**).
  Direct OSM objects support the Calden latitude typo correction, Bochum
  object distinction and Trier address-point clarification; not trader identity.

## Complete row disposition

Each slug maps to `dossiers/<first-two-letters>/<slug>.md`.
`seed-review-evidence.json.rows` records its dossier blob/SHA-256, recent main
history, exact added text/URLs and before/after notes hashes.
**A** = approved only for this effective change; **C** = A, syntax-only PLZ
clarification; **B1/B2** = blocked as above. All rows append notes; only the two
explicit scalar annotations below change anything beyond notes/hash/timestamp.

| Slug | Review scope | Decision |
|---|---|---|
| be-treptow-kopenick-amr-metalle-und-rohstoffe-amr-schrottpla | Outage; old observations not current prices | A |
| by-arnstein-heugrumbach-97450-funk-johannes-schrott-und-metallhandel | New-company register leads; no succession/acceptance inference | A |
| he-bad-soden-salmunster-63628-seipel-michael | PLZ clarification | C |
| he-bad-vilbel-61118-nagel | Property-company namesakes kept separate | A |
| he-calden-34379-muller-reiner | Leads; OSM 50→51 latitude typo correction only | A |
| he-dietzenbach-63128-manuel | Directory contacts/competing Lorenzo lead remain unverified | A |
| he-dillenburg-35688-schmidt-ludwig | GbR lead does not establish seed identity/scrap purchase | A |
| he-ebsdorfergrund-35085-gantenberg | Directory lead, no primary-source promotion | A |
| he-eppertshausen-64859-dieburger-schrotthandel | Shared-address firm relationship left open | A |
| he-eschenburg-35713-metzger-marco | PLZ clarification | C |
| he-frankfurt-60388-loew-alfred | PLZ clarification | C |
| he-frankfurt-60433-eschersheimer-goldhaus-hornoff-ganzenmul | PLZ clarification | C |
| he-frankfurt-dehner-schrott-metallhandel-containerdie | Primary operator/services; branch acceptance address unproven | A |
| he-fulda-36043-josef-ziegler-rohprod | PLZ clarification | C |
| he-furth-odw-gerhardt-andreas | Container-platform leads, no metal-purchase inference | A |
| he-gieen-peter-schnaubelt-industrie-rohstoffe | MP Schneider not treated as successor | A |
| he-gieen-schrotthandel-rinderknechtt | Namesakes separate; directory closure not adopted | A |
| he-griesheim-muhlum-schrottlogistik | N-S-R not merged; no operator confirmation | A |
| he-haiger-35708-grab-gretl | PLZ clarification | C |
| he-haiger-35708-monno-hans | PLZ clarification | C |
| he-hanau-63452-guth | PLZ clarification | C |
| he-hanau-steinheim-stey-schrotthandler | REINMAINSCHROTT placeholder/identity warning | A |
| he-homberg-34576-gun | Towing operator, conflicting 5/5a leads; no scrap claim | A |
| he-kassel-34123-chemes | PLZ clarification | C |
| he-kirchhain-35274-rader-hans-joachim | PLZ clarification | C |
| he-kirchhain-l-pfeiffer-schrotthandel | LP primary candidate; old-seed identity still open | A |
| he-kirtorf-36320-hahny-s | PLZ clarification | C |
| he-lampertheim-katalysatoren-recycling-steinbach | Other catalyst firms not attributed | A |
| he-langenselbold-63505-hontsch-maria | PLZ clarification | C |
| he-oberursel-61440-lackner | PLZ clarification | C |
| he-offenbach-63069-tm-metallhandel-company | Tool-trade directory category, not scrap proof | A |
| he-offenbach-63075-schrott-becker | PLZ clarification | C |
| he-pfungstadt-64319-gotz-joachim | RecyclingFix operator/rental fee, not scrap acceptance | A |
| he-rhein-main-60311-westarp-bernhard | PLZ clarification | C |
| he-runkel-65594-kerkerbach | PLZ clarification | C |
| he-russelsheim-65428-otto-matthias | No identifiable operator; others not attributed | A |
| he-weiterstadt-64331-dk | PLZ clarification | C |
| he-weiterstadt-64331-wai | PLZ clarification | C |
| he-wettenberg-krofdorf-blum-marco-schrottentsorgung | Numerical fee freshness contradicts preserved withdrawal | **B2** |
| he-wetzlar-md-demir | Child-protection address conflict remains open | A |
| he-wiesbaden-65199-stussak | PLZ clarification | C |
| he-wiesbaden-65203-altfahrzeugentsorgung-rhein-main | Other vehicle operators not attributed | A |
| he-wiesbaden-kohlheck-altmetall-entsorgung-delis | New Dotzheim address is only a candidate | A |
| he-wiesbaden-marchenland-schrott-altmetallhandel-winterstein | Bayern namesake excluded | A |
| he-wolfhagen-34466-arbter-stefan | PLZ clarification | C |
| ni-hannover-p-u-richter-umweltdienste-rheinland | **Description** narrowed; false prior note explicitly corrected | A |
| nw-bochum-swd | Conflicting leads; OSM objects distinguished, no new site | A |
| nw-bonn-pur-umwelt-p-u-richter | Historical price note acceptable; **phone overwrite unsupported** | **B1** |
| nw-borgentreich-jennebach-ewald | New address/phone remain directory leads | A |
| nw-bruggen-allmeta-altmetallhandel-standort-bracht | Mönchengladbach facts not transferred to Bracht | A |
| nw-detmold-schmidt-peter-tino | Directory repetition not current operator proof | A |
| nw-ennigerloh-nachtigaller | Conflicting address leads unresolved | A |
| nw-erftstadt-reichwald | Lead cluster, no new acceptance claim | A |
| nw-essen-schrotthandel-missal-metzler | Operator roles/address unresolved; no numerical course | A |
| nw-herford-leel | Person/address lead does not prove public acceptance | A |
| nw-herne-h-l | PLZ conflict; candidate domain not claimed directly reviewed | A |
| nw-kamen-tabaka | Directory address not verified operator/customer site | A |
| nw-koln-b-v | Directory lead, no fields approved | A |
| nw-koln-gilberg | Franz identity/address candidate, not generic-seed match | A |
| nw-koln-reimann | Negative search explicitly not complete trade-register proof | A |
| nw-minden-chow-s | Competing Chow persons/addresses kept separate | A |
| nw-minden-moller | Mario operator offer not assigned to generic seed | A |
| nw-munster-smb-schrott-und-metallhandel | Aggregated courses not SMB purchase evidence | A |
| nw-petershagen-jennebach-axel | Two-address lead conflict; no merge | A |
| nw-rheda-wiedenbruck-m-und-o | Directory follow-up adds no price approval | A |
| nw-schwerte-pytka | AK.TYP candidate not equated with generic mobile seed | A |
| nw-viersen-dais | Repeated directory profile not independent confirmation | A |
| rp-hanhofen-67374-jenny-tavernier-schrotthandel | GmbH/other-address lead, no identity merge | A |
| rp-koblenz-56070-strunck-mario | Third street lead; unpriced operator offer kept separate | A |
| rp-mulheim-a-d-mosel-becker-stefan-altmetallhandel | Direct directory reread remains single lead | A |
| rp-tiefenthal-gotz-altwaren-metalle-demontage-team-bod | URL typo repair only; Bodo/Ferdinand identity open | A |
| rp-trier-pfalzel-sascha-kaiser-schrott-metallhandel | Existing point confirmed; historical distance clarified | A |

Totals: **BE 1 + BY 1 + HE 43 + NI 1 + NW 21 + RP 5 = 72**;
**50 A + 20 C + 2 blocked**.

## Exact evidence binding

All paths below are relative to `target/predeploy-316f7396/`; hashes are SHA-256.
DB/WAL hashes were independently recalculated; do not identify WAL-backed state
by the main DB file alone.

| Artifact | SHA-256 |
|---|---|
| `predeploy-probe-manifest.json` | `6c7e9f2c0215fcccd8ed6087f9480c5bea6b5d6129523aa3f9a355fdb80ad056` |
| `seed_review_audit.py` | `50a510af6e0acffcba89147261f40327c78faec9fef5defdb4343a2bc1547565` |
| `seed-review-evidence.json` | `80c1ebd93edab7657f7f345e074643e035b474458bbec61934ced78f7eabf13a` |
| `source/public.db` | `f389f3c53dea813e99a2b205cde172466e379fdaca4fb95dca3527fccc24aa81` |
| `data/public.db` (also first boot main file) | `54515a383c7c2d02cc3d71c545aea04b98318d215f7531aedc5870ce48661b89` |
| `data-first-boot/public.db-wal` | `147cc4082f541affb4b38c4ab7708be1039184b929071d94680b9cceff48f634` |
| `data/public.db-wal` | `730326af5d451c26b64405af0530c3651d1d4d6b9c413756a7a182096756694e` |
| `seed-review-sources/manifest.json` | `298e36355b7c8a190864859fbda916190b12bbba455063e13deacfb1298d33e7` |
| `seed-review-sources/pur-impressum.html` | `5ced64aaf7192746c94977ee28fc202f84cff17266751e5cd3a590f8a869ee4f` |
| `seed-review-sources/pur-kontakt.html` | `e349929cb836922710fa9bd62cff4f8f241be99b456eaaaedd2f28347a8c7bb0` |
| `seed-review-sources/julias-home.html` | `f8c65561fb1ddcdd8ea9b56d31a9a125bcff98d6a8cee09092762c41378f7d19` |
| `seed-review-sources/julias-impressum.html` | `2072399ff59463e79751199444859d7188b40aaccee9f4f8a14e027298b26000` |

Source manifest binds **20 direct primary-source/OSM captures**, all HTTP 200,
9 December 01:41:30–01:41:32 UTC, including URLs, timestamps, bytes and individual
hashes. Evidence JSON binds all 72 dossier blobs, public before/after hashes and
whole-table comparisons. Public combined DB/WAL digests:
pristine `62f4143745867ceaa16d45b1ac9c9300676bcd27888eae7ac1cfd5e4436f76bf`;
first boot `759d372e24dfdeee16817cfc3cfa39658a1bf26f422d8cd14622887507e74c34`;
second boot `e36fc4d1f3634a7d54c17cb524cfe813be4fce476a57ac66a0a69568fdcb6ff9`.

## Remaining boundaries, not silently approved

- Existing PUR handler `pur_umwelt_bonn.rs:32` still registers the **Hannover**
  slug. The new note correctly exposes that mismatch; this review confirms no
  boot-time price mutation, **not** source validity of future Hannover prices.
  Its company-wide advertising does not prove site-specific pricing.
- Unresolved lead identities, public acceptance and legacy coordinates/services
  stay unresolved. Approving cautious notes does not reverify inherited fields
  or certify exhaustive negative searches.
- The recorded 936 passing / 24 ignored tests and 72→0 boot result are useful
  mechanical evidence, not replacements for the two missing source gates.
  Binary binding, private migration/rollback, legal/proxy configuration and
  rollout safety remain with the other reviewers/owner.

## Follow-up — working-tree corrections reviewed, 09.12.2026 01:49 UTC

**Correction disposition: B1 and B2 are addressed in the exact working-tree
dossier bytes identified below. Original candidate `316f7396` remains BLOCKED.
No new candidate, embedded seed, binary or upgrade delta is approved.**

Independent `git diff 316f73968e196532d437a7f9fc89463d69f03b30 -- dossiers`
contains exactly the two expected dossiers. The other **70/70** original scoped
dossiers still match their previously recorded SHA-256 values.

- **B1 source correction accepted:** Bonn's only frontmatter change is
  `phone: '+49 228 95129-0'`; its new 9 December timeline note documents the old
  value, operator evidence and field-specific scope without claiming two
  independent sources or that the old number is disconnected. Fresh independent
  GETs of `/kontakt` and `/impressum` both returned HTTP 200 and reproduce the
  originally captured primary pages exactly: the Bonn number/address and
  Impressum HRB 8793 support the correction. `9512918` occurs in neither page.
  The proposed source value now equals the pristine public snapshot's number;
  that is source evidence, **not yet proof of the next binary's behavior**.
- **B2 source correction accepted:** Wettenberg's frontmatter is unchanged.
  The new 9 December note expressly withdraws the 6 December numerical-fee/
  eight-week freshness claim, restores October-only historical scope and
  maintains the unresolved seed/operator identity. Its revised overview no
  longer presents the amounts as current tariffs. A fresh independent HTTP 200
  homepage capture again contains none of the seven historical amounts or an
  eight-week promise; the price FAQ asks for an individual offer based on
  container size, waste type and location. This confirms only the reviewed
  homepage's published scope, not that the operator never quotes such terms.
- **History preservation accepted:** both complete pre-correction `## Timeline`
  bodies survive as exact byte prefixes, followed only by their new correction
  section. In particular Wettenberg's October, 23 November and erroneous
  6 December entries are untouched. Bonn changes only phone plus its append;
  Wettenberg changes only the overview paragraph plus its append. No new
  address, GEO, service or identity approval is introduced.

Evidence directory: `target/predeploy-316f7396/seed-correction-review/`.
The manifest binds snapshots of both corrected dossiers, their original blobs,
exact timeline-prefix checks, all 70 unchanged scoped slugs, diff and three
fresh source captures (9 December 01:49:30 UTC).

| Follow-up artifact | SHA-256 |
|---|---|
| `manifest.json` | `bdad7a28218b55c8dc4b338721bab099967f5262e72c33c7dbf5df154724350f` |
| `dossiers.diff` | `1a8489f8a2451d48bee324097684bf8a9fe762c4657a7db41d7b0db66585302b` |
| `nw-bonn-pur-umwelt-p-u-richter.md` | `286c61eeeca3b86541122c5f0451b367d6be7150f136be6b9f6a97c4e13e19dc` |
| `he-wettenberg-krofdorf-blum-marco-schrottentsorgung.md` | `d946f03ce82657a09459a0fa52aad03993b019e4dd5da1001e05d67138166355` |
| `pur-impressum.html` | `5ced64aaf7192746c94977ee28fc202f84cff17266751e5cd3a590f8a869ee4f` |
| `pur-kontakt.html` | `e349929cb836922710fa9bd62cff4f8f241be99b456eaaaedd2f28347a8c7bb0` |
| `julias-home.html` | `48841253a6f4b7b148ff41f458e0a943f8a436d4ed204b1f9c73a15df8c509d1` |

**Remaining gate:** bind these corrections to a new exact commit/tree, regenerate
and verify the embedded seed, and repeat the private first/second-boot effective
delta/source/upgrade checks. The old 72-row count and binary hashes cannot be
carried forward as proof. Separate PUR location/handler diagnosis was not
reopened or duplicated. This follow-up made no dossier/implementation edits,
database access, production changes, build or commit.
