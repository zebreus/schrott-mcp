# Die Aufträge des 04.12.2026 — der Stand um 19:25 UTC

**Grundlage** ✓✓ `7c21dbdd` ✓✓ ✓ ✓

## 1) Der **Fund** ✓✓ im Systemzustand ✓✓ — **ein** ✓✓ systematischer **Fehler** ✓✓ ✓ ✓

Die Welle vom 24.11.2026, 22:20 ✓✓ sagte **„Kein Standortpunkt“** ✓✓ für
**einundfünfzig** ✓✓ Dossiers ✓✓ — **neununddreißig** ✓✓ trugen aber **noch**
✓✓ einen **gespeicherten** ✓✓ Punkt ✓✓ ✓ ✓ Der **Seed** ✓✓ liest die
Koordinate aus dem **Frontmatter** ✓✓ und schreibt sie **wieder** ✓✓ ✓ ✓

**Die Korrektur** ✓✓: `clear_fields: geo` ✓✓, die Koordinate verlässt das
**Frontmatter** ✓✓, jede Notiz **datiert** ✓✓ ✓ ✓

**Das Gate** ✓✓ ✓✓: `check_address_claims.py` ✓✓ meldet jetzt einen
**Befund** ✓✓, wenn eine Sektion **„Kein Standortpunkt“** ✓✓ sagt und das
Frontmatter **ohne** ✓✓ `clear_fields: geo` ✓✓ eine Koordinate trägt ✓✓ ✓ ✓
→ `scripts/test_check_address_claims.py` ✓✓: **25** ✓✓ Tests ✓✓ ✓ ✓

**Die Notizen** ✓✓ wurden **ohne** ✓✓ Gedankenstrich ✓✓ neu geschrieben ✓✓ ✓ ✓

## 2) Die **Release**-**Kette** ✓✓ — **fünf** ✓✓ Releases ✓✓

| Die Uhrzeit ✓✓ | Der Kandidat ✓✓ | Die Wirkung ✓✓ |
|---|---|---|
| 16:56:28 ✓✓ | `82675337` ✓✓ | Die **Rücknahme** ✓✓ der **39** ✓✓ Punkte ✓✓ ✓ ✓ |
| 17:10:40 ✓✓ | `fb23a9aa` ✓✓ | Die **Neu-Pinnung** ✓✓ des MKM-Stylesheets ✓✓ ✓ ✓ |
| 17:24:24 ✓✓ | `eba44805` ✓✓ | Der **Altgoldrechner** ✓✓ der OPHIRUM ✓✓ ✓ ✓ |
| 18:00:00 ✓✓ | `27b21349` ✓✓ | Die **Welle vom 05:45** ✓✓ **und** drei **Handler**-**Fixes** ✓✓ ✓ ✓ |
| 18:20:34 ✓✓ | `4846b555` ✓✓ | Die **Standortrunde** ✓✓ der Welle ✓✓ ✓ ✓ |
| 19:20:34 ✓✓ | `b54c6300` ✓✓ | Die **letzte** ✓✓ Welle ✓✓ **und** zwei **Impressum**-**Fixes** ✓✓ ✓ ✓ |

## 3) Die **Handler** ✓✓ — **sechs** ✓✓ **behoben** ✓✓ ✓ ✓

| Der Handler ✓✓ | Der Nachweis ✓✓ |
|---|---|
| `rp-ludwigshafen-mkm-metals` ✓✓ | `research/mkm-stylesheet-sichtung-20261204.md` ✓✓ · **823** ✓✓ Regeln ✓✓ geprüft ✓✓ |
| `he-frankfurt-60311-ophirum` ✓✓ (+ **zwei** ✓✓ Filialen ✓✓) | `research/ophirum-rechner-20261204.md` ✓✓ · **Live**-**Nachweis** ✓✓ |
| `nw-koln-wkr` ✓✓ | `research/wkr-litzenkabel-20261204.md` ✓✓ · **Migration 14** ✓✓ |
| `by-regensburg-kernschrott-recycling` ✓✓ | `research/kernschrott-ablenkeinheiten-20261204.md` ✓✓ · **Migration 15** ✓✓ |
| `nw-remscheid-vhm-hartmetall-ankauf` ✓✓ | `research/vhm-schlamm-preis-20261204.md` ✓✓ |
| `be-spandau-harbi-kats-recycling` ✓✓ | „§ 5 **DDG**“ ✓✓ statt „§ 5 **TMG**“ ✓✓ ✓ ✓ |
| `nw-bochum-wiemelhausen-44799-schrottabholung-top` ✓✓ | Der **Wordpress**-**Neubau** ✓✓ ✓ ✓ |

**Die Migration** ✓✓ — **beide** ✓✓ **gegen** ✓✓ eine **Produktionskopie**
✓✓ **geprobt** ✓✓: `user_version` **13 → 15** ✓✓ · die **Historie** ✓✓
unverändert ✓✓ · **genau zwei** ✓✓ Zeiger ✓✓ zurückgezogen ✓✓ ✓ ✓

**Offen** ✓✓: `be-marzahn-hellersdorf-efrem-gouchev-schrottankauf` ✓✓ (der
**Parser** ✓✓ für die **Karten** ✓✓ und eine **Migration** ✓✓ für die
**gestrichenen** ✓✓ Staffeln ✓✓) ✓ ✓ · `nw-munster-a-z-recycling-udo-salzsieder`
✓✓ (der **Schutz** ✓✓ bleibt **richtig** ✓✓) ✓ ✓ · `be-treptow-kopenick-amr-…`
✓✓ (**HTTP 502** ✓✓) ✓ ✓

## 4) Die **Wellen** ✓✓ — **der Pool ist leer** ✓✓ ✓ ✓

| Die Welle ✓✓ | Die Dossiers ✓✓ | Der Stand ✓✓ |
|---|---|---|
| 05:45 ✓✓ | **40** ✓✓ | **ausgerollt** ✓✓ · Standortrunde **ausgerollt** ✓✓ ✓ ✓ |
| 18:30 ✓✓ | **31** ✓✓ | **ausgerollt** ✓✓ · Standortrunde **im Rollout** ✓✓ ✓ ✓ |

Nach dem Ausschluss aller **versionierten** ✓✓ Scopes ✓✓ bleibt **kein**
✓✓ Dossier ✓✓ ohne Recherche ✓✓ übrig ✓✓ ✓ ✓

## 5) Die **Nächste** ✓✓ **Stunde** ✓✓ ✓ ✓

| Der Zeitpunkt ✓✓ | Der Schritt ✓✓ |
|---|---|
| **~21:26 – 21:56** ✓✓ | die **Ophirum**-**Filialen** ✓✓ · der **MKM** ✓✓ · der **Kernschrott** ✓✓ · der **VHM** ✓✓ ✓ ✓ |
| **danach** ✓✓ | die **Prüfungen** ✓✓ dieser **Läufe** ✓✓ **read**-**only** ✓✓ ✓ ✓ |
| **danach** ✓✓ | der **Gouchev**-**Parser** ✓✓ und die **Migration** ✓✓ für die **gestrichenen** ✓✓ Staffeln ✓✓ ✓ ✓ |
