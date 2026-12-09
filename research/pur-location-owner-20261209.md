# PUR tariff location ownership — 9 December 2026

## Outcome / release disposition

**Confirmed existing handler ownership regression; not a new seed-only error.**
`aeeb884c044ac7862789e5135c4f41a176374860` changed the tariff handler's trader
from **Bonn** to **Hannover** on 5 December. Production now publishes **25
Hannover current prices and 24 positive material acceptances** consistent with
that handler, while **26 Bonn current prices** have stopped refreshing.

The current operator source positively supports **Bonn delivery prices**.
It does **not** establish the same numeric tariff at Entenfangweg in Hannover,
at a Seelze yard, or for Hannover collection. It also does **not** establish
that the tariff is exclusively unavailable outside Bonn. Thus:

- **Approve location attribution to Bonn; do not approve Hannover-specific
  numeric publication from these sources alone.**
- **Do not conclude Hannover is closed, does not purchase metals, or rejects
  these materials.** The company advertises metal purchase in a service whose
  title explicitly includes both cities.
- The demonstrated error is unreviewed branch ownership / unsupported
  site-specific attribution, **not proof that any numeric rate is economically
  false in Hannover**.
- The cautious Hannover description correction in candidate `316f7396` is
  source-supported. It does not repair prices or material acceptances.
  Correcting Bonn's phone and Wettenberg's fees cannot by itself clear this
  remaining source-validity issue. This report does not approve rollout,
  authorize a data repair, or reopen unrelated private/legal/operational gates.

Only this research note and ignored research artifacts were written. No
implementation, dossier, production data, service, commit, or deployment was
changed.

## Scope, method, and reproducible signal

Read-only production snapshots:

- `/var/lib/schrott-mcp/public.db`, **2026-12-09 01:48:14 UTC**: public trader
  fields, price observations/current keys, material acceptance rows.
- `/var/lib/schrott-mcp/internal.db`, **01:48:41 UTC**: only grouped metadata
  from `ingestion_steps` and `raw_fetches`, restricted to the two exact PUR
  handler slugs. No account, authentication, user, session, feedback, or
  private customer/result data was queried.
- Connections used SQLite URI **`mode=ro`**, **`PRAGMA query_only=ON`** (read
  back as `1`), and read transactions. No application DB opener/migration or
  ingestion command was run.

Fast red check, already executed:

```text
python3 target/pur-location-owner-20261209/check-owner.py
{"registered_slug": "ni-hannover-p-u-richter-umweltdienste-rheinland",
 "source_current_prices": {
   "ni-hannover-p-u-richter-umweltdienste-rheinland": 25,
   "nw-bonn-pur-umwelt-p-u-richter": 26}}
AssertionError: Bonn-source handler is registered to Hannover;
               Bonn tariff remains published as Hannover-specific prices
Exit code: 1
```

The check reads the real registered handler constant and actual production
`v_current_prices`; it does not merely check a comment or dossier. It is a
research diagnostic, not an installed regression test or an approval mechanism
if later operator evidence establishes a shared tariff.

Hypotheses checked: routing changed to Hannover (**confirmed**); an explicitly
shared branch tariff justifies it (**not established**); only a dossier note is
wrong (**rejected by DB/code evidence**); Bonn legacy keys remain current after
the identity/mapping change (**confirmed**).

## 1. Current primary sources and exact location scope

Direct unauthenticated GETs on 9 December, HTTP **200** for every URL below.
Original HTML and extracted text are in ignored
`target/pur-location-owner-20261209/`; the HTML, including hidden FAQ answers
and JSON-LD, was examined, not only rendered text.

| Source | Fetch UTC | Bytes | HTML SHA-256 |
|---|---|---:|---|
| [S1: `/metallankauf`](https://pur-umwelt.com/metallankauf) | 01:48:14 | 50,464 | `a1b4cda3ed5bacd847865b50a0d586e4745b08e793e02b2ba78401cf1610397f` |
| [S2: `/agb`](https://pur-umwelt.com/agb) | 01:48:15 | 44,152 | `2b8c20edfb47dc5b1f73e8f1c1f7cabc17e5afeab6fc3cf0c021ef402f94e8a8` |
| [S3: `/kontakt`](https://pur-umwelt.com/kontakt) | 01:48:15 | 35,385 | `e349929cb836922710fa9bd62cff4f8f241be99b456eaaaedd2f28347a8c7bb0` |
| [S4: `/impressum`](https://pur-umwelt.com/impressum) | 01:48:16 | 28,525 | `5ced64aaf7192746c94977ee28fc202f84cff17266751e5cd3a590f8a869ee4f` |
| [S5: `/leistungen/sekundaerrohstoffe`](https://pur-umwelt.com/leistungen/sekundaerrohstoffe) | 01:48:17 | 43,065 | `12ce1bed48b95fa60ec6e4c408a38fc363979071da289357473a92f9083456e4` |

### Positive Bonn-specific evidence

S1's title and JSON-LD WebPage name are **“Metall- & Schrotthandel Bonn –
Tagespreise & Ankaufsrechner”**. Its lead says **“Metall- und Schrotthandel in
Bonn”**. Below the actual tariff and calculator:

> Anlieferung Bonn
> Friesdorfer Straße 176

> Fahrzeugwaage Bonn-Bad Godesberg

It describes direct delivery to the yard, inspection, weighing and payment.
Delivery hours are Mo–Fr 07:00–12:15 / 13:00–17:00, Sa 08:00–12:00; Saturday
access only via Sankt-Augustinus-Straße. The scale is up to 50 t, with
single/double weighing **15/20 EUR net**. These scale fees are not scrap prices.
The only Hannover reference in S1 HTML is the shared footer contact block;
the main tariff/delivery content does not identify a Hannover receiving yard.

The current price date is **08.12.2026**, not 23.11.2026. There are **29 unique
numeric tariff rows**, all EUR/t. The 25 mapped Hannover prices match those
source rows exactly after the stated t-to-kg conversion; none required a
guessed rate. The four skipped rows are `Bremsscheiben`, `Eisenspäne`,
`Alu-Geschirr`, `Verhüttung`. A separate HTML-parser comparison saved in
`live-tariff-comparison.json` checked every one of the 25 DB key/value/unit
contracts, not just examples.

### Company-wide scope is not branch-specific tariff approval

S2 §1 expressly includes **“einschließlich des Standorts Hannover/Seelze”**,
and includes metal/scrap purchase among the company's contracts. §7(1):

> Die auf der Website, im Schrottpreis-Ticker oder telefonisch genannten
> Preise sind unverbindliche Tagespreise. Maßgeblich ist der Preis am Tag der
> Anlieferung bzw. Abholung, nach Sichtprüfung und Verwiegung auf unserer
> geeichten Waage.

§7(2): 10% deduction below 200 kg per metal grade; payment for sheet/mixed
scrap only **above** 100 kg per material group; ask the price in advance from
500 kg per grade. §8 locates the vehicle scale **“am Betriebshof Bonn”**.
Neither §1 nor §7 says the listed numeric rates apply at both branch addresses.
The reference to collection prevents inferring that all business must be
physical delivery in Bonn.

S5's HTML title is **“Sekundärrohstoffe in Bonn & Hannover | PUR Umwelt”**.
The hidden FAQ answer and FAQPage JSON-LD both say:

> Ja. Metalle kaufen wir zu tagesaktuellen Preisen an – die aktuelle Liste
> finden Sie unter Metallankauf.

This is genuine evidence of company advertising covering both cities, not
proof that Hannover is container-only. It links the current list, so shared
use is plausible. However, it specifies neither the tariff's application to
Entenfangweg nor delivery/collection deductions or a receiving yard there.
It cannot establish identical branch tariffs by itself.

### Same legal entity, two distinct branch identities

S4 identifies **P. U. Richter Umweltdienste Rheinland GmbH**, Friesdorfer
Straße 176, 53175 Bonn, **HRB 8793 Amtsgericht Bonn**, VAT ID DE 207117381.
S3 separately lists:

| Branch | Address | Business contact | Yard-specific evidence |
|---|---|---|---|
| Bonn / Rheinland | Friesdorfer Straße 176, 53175 Bonn | +49 228 95129-0; entsorgung@pur-umwelt.com | Vehicle scale 50 t, +49 228 61963957; matches S1 delivery |
| Hannover / Niedersachsen | Entenfangweg 7-9, 30419 Hannover | +49 511 27929-800; hannover@pur-umwelt.com | Mo–Fr 07:00–17:00; Hannover/Seelze container link; no distinct price/delivery/scale commitment |

An official address/footer under one GmbH does not merge the two trader
identities. The checked contact/imprint pages do not establish an alternative
Seelze receiving address. The older dossier's Almhorster Straße 6 lead remains
a lead, not authorization to relocate the trader or attribute prices there.

## 2. Code and historical boundary

Relevant files:

- `crates/ingestion/src/traders/handlers/pur_umwelt_bonn.rs:1–42` names Bonn,
  but line 32 supplies the **Hannover** `SLUG`; URL is S1.
- `crates/ingestion/src/traders/handlers/mod.rs:281` registers that handler
  once. There is not a second current Bonn handler alongside it.
- `crates/ingestion/src/traders/mod.rs:674–687,812–850` resolves the trader
  **from handler_slug**, not from the source address.
- The PUR outcome has `skip_price_acceptances: false`, `acceptances: vec![]`
  (`pur_umwelt_bonn.rs:106–110`). Generic recording writes direct and fallback
  positive material acceptances to the **same trader**
  (`traders/mod.rs:871–912`). “No explicit acceptances” therefore does not
  mean “no acceptance side effects”.

`git show aeeb884c -- crates/ingestion/src/traders/handlers/pur_umwelt_bonn.rs`
shows this exact transition:

```diff
-pub const SLUG: &str = "nw-bonn-pur-umwelt-p-u-richter";
+pub const SLUG: &str = "ni-hannover-p-u-richter-umweltdienste-rheinland";
```

It also rewrote grade mapping and tests. No branch-price approval is supplied
by that code change. The previous handler existed well before 4 December:
git history reaches `b55a9057` on 29 September, and production has successful
Bonn steps from 29 September.

The handler in pinned candidate
`316f73968e196532d437a7f9fc89463d69f03b30` is byte-identical to the inspected
checkout file: SHA-256
`c9489604a041e9a779b22f84c75784379978138aace4dd168be22185b63a187f`.
This is an inherited candidate defect, not a local uncommitted rewrite.

### Production handler metadata reconciles the dossier notes

| Handler slug | Successful steps | Boundary runs | Last successful start UTC | Items |
|---|---:|---|---|---:|
| `nw-bonn-pur-umwelt-p-u-richter` | 234 | 171 through **6689** | **05.12 15:36:11.288483949** | 25–26 per step |
| `ni-hannover-p-u-richter-umweltdienste-rheinland` | **13** | **6711** through **6999** | **08.12 21:13:30.238937489** | **25 every step; 325 total** |

Bonn's 19 failed steps were 12–17 November, before the redesigned source was
adapted; they do not evidence closure. Hannover's first successful step was
**05.12 20:37:18.655396426 UTC**. The first/last Hannover fetches are
05.12 20:37:19.279892432 / 08.12 21:13:30.566058965; all 13 fetched exactly S1
and returned 200. Last fetch metadata: hash `d5e9e856629b4e01`, 50,464 bytes.
This journal hash is the application's hash, **not** the SHA-256 above.

Explicit historical checks:

- **Run 6689**: Bonn, 26 items, 05.12 15:36:11.288483949–
  15:36:12.453990047 UTC. Thus the revised Bonn dossier's claim that a real
  Bonn handler ran then is **correct as history**.
- **Run 6759**: Hannover, 25 items, 06.12 08:43:29.495172740–
  08:43:30.179858538 UTC. The Hannover correction accurately reports the
  technical assignment, but does not independently validate it.

The older Hannover note claiming “hier wird nicht angenommen” and claiming the
AGB deny Hannover purchase overstates the source. Its later correction is
necessary; deleting prices must not revive that negative claim.

## 3. Exact public DB population and keys

Snapshot identifiers:

| Location | `traders.id` | `traders.slug` | Current prices | Distinct priced materials | Positive `trader_materials` |
|---|---:|---|---:|---:|---:|
| Bonn | **1438** | `nw-bonn-pur-umwelt-p-u-richter` | **26** | **17** | **20** |
| Hannover | **1096** | `ni-hannover-p-u-richter-umweltdienste-rheinland` | **25** | **22** | **24** |

Counts are also directly visible in `v_current_prices`, not just underlying
pointer rows. Hannover status is `pruefung`, Bonn `aktiv`. Hannover's
`dropoff_json` and `pickup_json` are both `{}` (unknown), not rejection.
Production still carries the obsolete Hannover container-only description;
the candidate's cautious description would correct that field, not the rows
below.

### Source identity / retained price observations

All rows below have `source_type=haendler_angabe`, `published=1`.
These two exact URLs across all public price owners resolve only to these
two trader IDs.

| Trader ID | Exact `source_url` | Retained `prices` rows | ID bounds |
|---:|---|---:|---|
| 1096 | `https://pur-umwelt.com/metallankauf` | **25** | **188081–188105**, all current |
| 1438 | `https://pur-umwelt.com/metallankauf` | **45** | 91831–123569 |
| 1438 | `https://www.pur-umwelt.com/schrottpreise/` | **46** | 4906–43955 |

**Do not interpret 25 retained Hannover rows as only one ingestion or infer
the start date from their current `observed_at`.** The normal writer deduplicates
unchanged prices against current observations and updates `observed_at`,
`ingested_at`, notes, URL and publication date
(`store/src/public/prices.rs:2042–2113`). The 13 successful steps are separate
evidence. The latest stored Hannover `observed_at` is
**2026-12-08T21:13:30.566058965+00:00**, `published_at`
**2026-12-08T00:00:00+00:00** for all 25. Bonn's 26 current observations all
have `observed_at` **2026-12-05T15:36:12.410879310+00:00** and `published_at`
**2026-11-23T00:00:00+00:00**.

### Hannover: exact 25 current price keys

All have trader ID **1096** and source S1. `∅` means the exact empty variant
string, not a wildcard. Currency EUR throughout.

| Material ID | Material slug | Variant | `prices.id` / `current_prices.price_id` | Price/unit |
|---:|---|---|---:|---|
| 11 | `aluminium-blech` | `rein/alt` | 188089 | 1.40 EUR/kg |
| 4942 | `aluminium-felgen` | `unsauber` | 188090 | 1.70 EUR/kg |
| 10 | `aluminium-guss` | `ohne Eisen` | 188092 | 1.30 EUR/kg |
| 107764 | `aluminium-isoprofile` | ∅ | 188091 | 1.50 EUR/kg |
| 107762 | `aluminium-spaene` | ∅ | 188093 | 0.70 EUR/kg |
| 67204 | `batterien-blei` | ∅ | 188101 | 0.29 EUR/kg |
| 13 | `blei` | ∅ | 188100 | 1.00 EUR/kg |
| 15 | `edelstahl-v2a` | ∅ | 188097 | 0.70 EUR/kg |
| 15 | `edelstahl-v2a` | `Späne` | 188099 | 0.50 EUR/kg |
| 16 | `edelstahl-v4a` | ∅ | 188098 | 1.30 EUR/kg |
| 3 | `eisenschrott-gussbruch` | ∅ | 188083 | 170 EUR/t |
| 19 | `elektromotoren` | `klein` | 188103 | 0.65 EUR/kg |
| 1376 | `hartmetall` | ∅ | 188105 | 25.00 EUR/kg |
| 18 | `kabel-alu` | ∅ | 188094 | 0.80 EUR/kg |
| 4945 | `kabel-mit-stecker` | ∅ | 188096 | 1.20 EUR/kg |
| 107811 | `kabel-ohne-stecker` | ∅ | 188095 | 3.00 EUR/kg |
| 532 | `kupfer-gemischt` | `Raff 95%` | 188085 | 7.00 EUR/kg |
| 5 | `kupfer-millberry` | ∅ | 188084 | 8.80 EUR/kg |
| 4939 | `kupfer-spaene` | ∅ | 188086 | 6.50 EUR/kg |
| 7 | `messing` | ∅ | 188087 | 4.80 EUR/kg |
| 7 | `messing` | `Späne` | 188088 | 4.50 EUR/kg |
| 4 | `mischschrott` | `Händler` | 188081 | 160 EUR/t |
| 4 | `mischschrott` | `Privat, ab 100 kg` | 188082 | 120 EUR/t |
| 12 | `zink` | ∅ | 188102 | 1.70 EUR/kg |
| 8000 | `zinn-geschirr` | ∅ | 188104 | 13.00 EUR/kg |

### Hannover: exact 24 material-acceptance keys

`trader_materials` is keyed by **(trader_id, material_id)**, not variant.
All 24 rows have trader ID **1096**, `accepts=1`, null validity limits, and
both `observed_at` and `updated_at` equal to
**2026-12-08T21:13:30.566058965+00:00**.

The 22 direct material IDs are:

```text
3,4,5,7,10,11,12,13,15,16,18,19,532,1376,4939,4942,4945,8000,
67204,107762,107764,107811
```

Two additional fallback-only keys:

| Material ID | Slug | Exact conditions |
|---:|---|---|
| 2 | `stahlschrott-scheren` | `Annahme via eisenschrott-gussbruch-Ankauf` |
| 544 | `edelstahl-gemischt` | `Annahme via edelstahl-v2a-Ankauf` |

Direct key **532** has `Annahme via kupfer-spaene-Ankauf` because the fallback
write overwrote the earlier direct empty conditions. Every other direct row
has empty conditions. This exactly matches the current generic recording path
and its `MATERIAL_FALLBACKS` order.

**Provenance limit:** `trader_materials` has no source URL/owner or append-only
history; these matches identify the latest handler writes, not prove there was
never independent earlier acceptance evidence. Both
`article_acceptance_owners` and `source_article_snapshots` have **zero** rows
for these two traders. Do not blanket-delete 24 acceptance rows on a mere
assumption that a blank provenance column proves exclusive ownership.

### Bonn: legacy keys that a slug-only fix would leave behind

Of the old Bonn 26 and proposed corrected Bonn 25 keys, **14 overlap**, **12**
are old-only and **11** new-only. A slug-only fix with the generic writer can
therefore leave **37** current Bonn keys. New writes do not automatically
retire keys no longer emitted (`store/src/public/prices.rs:815–831`).

All old-only keys below have trader **1438**, S1 and the Bonn timestamps above:

| Material ID / slug | Old variant | Price ID | Current rate | Disposition to review |
|---|---|---:|---|---|
| 11 / `aluminium-blech` | `rein alt` | 123560 | 1.40 EUR/kg | Replace with `rein/alt` |
| 10 / `aluminium-guss` | `Felgen unsauber` | 123561 | 1.70 EUR/kg | Replace with `aluminium-felgen` / `unsauber` |
| 10 / `aluminium-guss` | `ohne Fe` | 123564 | 1.30 EUR/kg | Replace with `ohne Eisen` |
| 9 / `aluminium-profile` | `Iso` | 123562 | 1.50 EUR/kg | Replace with `aluminium-isoprofile` / ∅ |
| 13 / `blei` | `Akku` | 91852 | 0.29 EUR/kg | Replace with `batterien-blei` / ∅ |
| 17 / `kabel-kupfer` | `mit Stecker` | 123567 | 1.20 EUR/kg | Replace with `kabel-mit-stecker` / ∅ |
| 17 / `kabel-kupfer` | `ohne Stecker` | 123566 | 3.00 EUR/kg | Replace with `kabel-ohne-stecker` / ∅ |
| 532 / `kupfer-gemischt` | `Späne` | 123557 | 6.50 EUR/kg | Replace with `kupfer-spaene` / ∅ |
| 4 / `mischschrott` | `Privat ab 100 kg` | 123552 | 120 EUR/t | Replace with `Privat, ab 100 kg` |
| 8000 / `zinn-geschirr` | `Geschirr` | 91855 | 13.00 EUR/kg | Replace with ∅ |
| 3 / `eisenschrott-gussbruch` | `Bremsscheiben` | 123554 | 200 EUR/t | **Still offered; not withdrawn merely because new parser skips** |
| 11 / `aluminium-blech` | `Geschirr` | 123563 | 1.20 EUR/kg | **Still offered; mapping review, not source disappearance** |

The 14 overlapping Bonn keys and current price IDs are:

```text
blei/∅=91851; edelstahl-v2a/∅=123568; edelstahl-v2a/Späne=91850;
edelstahl-v4a/∅=123569; eisenschrott-gussbruch/∅=123553;
elektromotoren/klein=91854; hartmetall/∅=91856; kabel-alu/∅=123565;
kupfer-gemischt/Raff 95%=123556; kupfer-millberry/∅=123555;
messing/∅=123558; messing/Späne=123559; mischschrott/Händler=123551;
zink/∅=91853
```

Bonn's 20 acceptance keys are material IDs
`2,3,4,5,7,9,10,11,12,13,14,15,16,17,18,19,532,544,1376,8000`.
ID **14** (`zinn`) remains from 29 September. Its historical price row
**4929**, variant `Geschirr`, note `Zinngeschirr`, was formerly classified
under pure tin; it is **not current**. That is a distinct older material
classification/acceptance issue, not this branch-owner regression. Do not
quietly include it in the Hannover retirement or infer source acceptance of
pure tin.

## 4. Demonstrated bugs versus unresolved questions

**Demonstrated**

1. A previously Bonn-owned handler changed location without a corresponding
   Hannover-specific source commitment; it now actually publishes the
   Bonn-addressed list under Hannover.
2. Its automatic positive acceptance side effects also target Hannover, with
   no branch/collection qualification. Merely correcting prose or deleting
   numeric pointers does not remove that unsupported precision.
3. Bonn stopped refreshing after run 6689 even though S1 is live and now dated
   8 December.
4. The mapping changed as well: unretired Bonn old keys would coexist with new
   keys after a simple slug fix. This is a technical duplication hazard, not
   proof that the operator withdrew those materials.
5. Every current Hannover price note hardcodes **“Stand 23.11.2026”**
   (`pur_umwelt_bonn.rs:90–97`) while its parsed `published_at` correctly says
   **08.12.2026**. The raw-label provenance is internally contradictory.

**Unresolved — not negative findings**

- Whether the numeric tariff is also used for Hannover/Seelze orders or
  collections; whether transport/quantity adjustments differ.
- Whether physical scrap delivery is permitted at Entenfangweg, another
  Hannover/Seelze address, or only at Bonn.
- Whether any of the overwritten Hannover acceptance rows had independent
  pre-handler support. Current public rows alone cannot reconstruct that.
- Canonical handling of still-priced brake discs and aluminium tableware.
  A handler skip is not operator retirement.

The smallest useful operator clarification is: **For the list dated
08.12.2026, do these exact rates apply to delivery at Entenfangweg 7-9 or a
named Seelze address, and/or collection in that region? Which receiving
address, weighing point, transport deductions and quantity conditions apply?**
An answer should be recorded with date, branch and scope, not generalized
from one material or from common company ownership. No operator was contacted
in this task.

## 5. Smallest safe correction / retirement / backfill plan

**Proposed only; none executed.**

1. **Correct future ownership first, atomically with retirement.** Restore the
   source handler to `nw-bonn-pur-umwelt-p-u-richter`; do not create a second
   Hannover handler for the same list without affirmative branch evidence.
   Remove the hardcoded label date and derive label/date consistently from
   the source. Preserve actual units and published quantity conditions.
   Do not let an old running handler recreate Hannover rows during cutover.
2. **Guarded Hannover current-pointer retirement.** Re-read the exact 25 keys
   above at cutover. Match trader, material, variant, current price ID and the
   complete source/value/unit/date contract. Refuse unexplained populations
   or foreign/newly changed rows rather than perform a broad source-URL or
   trader-wide delete. Remove only approved `current_prices` pointers.
   **Keep all `prices` observations and original trader IDs.** Store an
   explicit correction manifest/reason so historical Hannover observations
   are not mistaken for independently validated Hannover rates.
3. **Review the 24 acceptance rows separately.** First preserve their complete
   previous values in a versioned correction manifest. The schema has no
   source ownership/history, so check for independent evidence before
   withdrawing a row. If established to be only a price-derived site claim,
   retire that positive claim to **unknown** under exact timestamp/conditions
   guards; **do not set `accepts=0`** or “kein Ankauf”. Keep independently
   supported company/collection scope in qualified evidence, not as invented
   yard acceptance. If exclusivity cannot be established, require owner
   disposition rather than silently erase possible prior evidence.
4. **Fresh Bonn ingestion, not historical row reassignment.** Record a fresh,
   current observation from S1 under trader 1438 at actual verification time,
   using the actual page date. Do **not** `UPDATE prices SET trader_id=1438`
   for Hannover history; do not backdate a new observation to a prior run,
   or fabricate missed snapshots. Restore ongoing Bonn scheduling.
5. **Explicit mapping reconciliation.** After validating the replacement
   mapping and ensuring replacement rows exist, retire the **ten** superseded
   Bonn keys in the table above with exact guards, preserving history.
   Keep the two still-published skipped grades until their mapping has an
   explicit disposition; parser absence is not retirement evidence. If both
   old classifications are retained as supported and the new 25 emitted
   grades are accepted, the arithmetic is **27 Bonn current keys**, not 25.
   If review finds a classification wrong, retire/correct it as such, with
   provenance, not by claiming that the source price disappeared. Review
   legacy acceptance IDs 9/17/14 separately; absence from the new price map
   does not itself justify rejecting those material categories.
6. **Regression and rollout evidence before approval.** Exercise the real
   registry → scrape fixture → record path against a synthetic DB containing
   both branch identities and the legacy keys. Assert Bonn-only ownership,
   unchanged Hannover identity/services, exact mapped prices/variants/units,
   direct/fallback acceptance scope, dynamic source date, exact retirement
   counts, transaction rollback on a guard mismatch, idempotent second run,
   preserved historical IDs/values and protection of a foreign/newer row.
   After an authorized repair, repeat the read-only production counts and
   source-key check. Do not treat a seed-only boot probe as this verification.

If the release owner wants to separate the central website/privacy work, that
requires an explicit separately bounded release/source decision; this note
cannot certify continued Hannover tariff publication. Conversely, this
existing handler issue is **not** grounds to discard the valid cautious
Hannover description correction.

## Evidence artifacts

Ignored local files under `target/pur-location-owner-20261209/`:

| Artifact | SHA-256 |
|---|---|
| `check-owner.py` | `5bce1adf898ba1291ab11fa040a12ff389c5f73fa0b65c12bdca207a5660a8c4` |
| `public-snapshot.json` | `79458e0280e32034f002fa8f147cba0f3dc1d558e1c211fdc60b197328a74a45` |
| `handler-metadata.json` | `ba86ec8e03a273c759a25854eaa03af3dde208b5f3b57c2ca417dbf96045e56d` |
| `public-crosschecks.json` | `051306449086382d34b65a07c82dfd92b12dedeeac4fe4233955d08c049fba10` |
| `live-tariff-comparison.json` | `dd799c579ea13776aa6f44d884143eb1e6e7d4ff6afbe82f0a8cae03d8f344e3` |

Existing repo context, treated as historical claims and checked against primary
source/code/production rather than accepted on authority:
`dossiers/nw/nw-bonn-pur-umwelt-p-u-richter.md`,
`dossiers/ni/ni-hannover-p-u-richter-umweltdienste-rheinland.md`,
`research/release-20261205-pur-scope.json`,
`research/predeploy-316f7396-seed-review.md`,
and the handler diff/history above. No subagents or builds were needed.
