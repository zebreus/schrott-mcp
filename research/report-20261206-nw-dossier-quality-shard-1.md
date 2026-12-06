# Northwest trader dossier quality pass — 06.12.2026

## Scope and method

Reviewed and updated the 20 NW dossier files listed below. Existing timelines were retained. Independent web searches were used to find fresh indexed leads and contradictions; search-result snippets are explicitly treated as leads, not as direct inspection of operator pages. No production database was read or written, no address was geocoded, and no price or fee data was invented or promoted from aggregator content.

## Material findings

- **Gilberg, Köln:** a new named candidate, “Schrotthandel Gilberg Franz,” appears at Am Tekelkamp 9, 50769 Köln-Worringen. Only directory/search-index evidence found; not proven to be the generic mobile seed and not safe for a fill. See dossier for linked results and uncertainty.
- **Jennebach Ewald, Borgentreich:** newly surfaced “Schrott Jennebach E.” at Auenhauser Str. 1, 34434 Borgentreich, and Cylex result with phone 05645 787946. These are directory leads only; no operator confirmation.
- **Axel Jennebach, Petershagen:** an additional directory candidate at Im Dorf 15 appeared, distinct from the existing Döhrener Str. 31 lead. Not merged; address and operator relation unresolved.
- **SWD, Bochum:** live search indexes now also surface Von-der-Recke-Str. 44 alongside the older Kortländer address. No evidence resolves the operator/address conflict; neither address is promoted.
- **H&L, Herne:** current index results repeat Hauptstr. 379 with inconsistent postcodes 44649/44653. The discrepancy remains a blocker; no GEO set.
- Other searches mostly repeated existing directory leads or produced no qualifying new operator evidence. Existing uncertainty and distinctions between purchase, service, sale and fees remain intact. No dossier received an unsupported frontmatter fill.

## Addresses flagged for possible geocoding (not geocoded)

These surfaced as new or newly relevant candidate addresses and need source/identity confirmation before geocoding as a trader or customer-acceptance point:

1. **Am Tekelkamp 9, 50769 Köln** — Gilberg Franz directory lead.
2. **Auenhauser Str. 1, 34434 Borgentreich** — Jennebach Ewald directory lead.
3. **Im Dorf 15, Petershagen** — separate Axel Jennebach/autoverwertung directory lead; postcode not established in the surfaced result.
4. **Von-der-Recke-Str. 44, Bochum** — conflicting SWD directory result; address needs reconciliation, not geocoding as accepted.

These are follow-up candidates only. Their presence in a directory is not evidence of a public drop-off site.

## Exact dossier files changed

- `dossiers/nw/nw-minden-chow-s.md`
- `dossiers/nw/nw-koln-reimann.md`
- `dossiers/nw/nw-koln-gilberg.md`
- `dossiers/nw/nw-kamen-tabaka.md`
- `dossiers/nw/nw-schwerte-pytka.md`
- `dossiers/nw/nw-viersen-dais.md`
- `dossiers/nw/nw-borgentreich-jennebach-ewald.md`
- `dossiers/nw/nw-rheda-wiedenbruck-m-und-o.md`
- `dossiers/nw/nw-koln-b-v.md`
- `dossiers/nw/nw-herne-h-l.md`
- `dossiers/nw/nw-erftstadt-reichwald.md`
- `dossiers/nw/nw-detmold-schmidt-peter-tino.md`
- `dossiers/nw/nw-petershagen-jennebach-axel.md`
- `dossiers/nw/nw-bochum-swd.md`
- `dossiers/nw/nw-essen-schrotthandel-missal-metzler.md`
- `dossiers/nw/nw-bruggen-allmeta-altmetallhandel-standort-bracht.md`
- `dossiers/nw/nw-munster-smb-schrott-und-metallhandel.md`
- `dossiers/nw/nw-herford-leel.md`
- `dossiers/nw/nw-minden-moller.md`
- `dossiers/nw/nw-ennigerloh-nachtigaller.md`

This report is the only additional file created: `research/report-20261206-nw-dossier-quality-shard-1.md`.

## Verification

`git status --short` showed only the 20 dossier modifications before report creation. `python3 tools/check_frontmatter.py` ran repository-wide and exited 1 with 241 errors in unrelated dossiers; none of the reported errors named the 20 target dossiers. No production database operation was performed.
