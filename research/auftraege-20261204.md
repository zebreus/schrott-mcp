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

## 5) Der Stand um 23:03 UTC ✓✓ — die **Läufe** ✓✓ ✓ ✓

| Der Handler ✓✓ | Der **Lauf** ✓✓ | Das Ergebnis ✓✓ |
|---|---|---|
| `rp-ludwigshafen-mkm-metals` ✓✓ | 22:04:32 ✓✓ | `ok` ✓✓ — **47** ✓✓ Preise ✓✓ · der **Verifier** ✓✓ **grün** ✓✓ ✓ ✓ |
| `he-frankfurt-60311-ophirum` ✓✓ | 21:34:19 ✓✓ | `ok` ✓✓ — **6** ✓✓ Preise ✓✓ ✓ ✓ |
| `he-hanau-63450-goldfuxx-hanau-ophirum` ✓✓ | 21:49:29 ✓✓ | `ok` ✓✓ — **6** ✓✓ Preise ✓✓ ✓ ✓ |
| `hb-bremen-28203-ophirum-bremen-by-goldfuxx` ✓✓ | 22:34:46 ✓✓ | `ok` ✓✓ — **6** ✓✓ Preise ✓✓ ✓ ✓ |
| `nw-koln-wkr` ✓✓ | 19:33:53 ✓✓ | `ok` ✓✓ — **10** ✓✓ Preise ✓✓ ✓ ✓ |
| `by-regensburg-kernschrott-recycling` ✓✓ | 22:34:45 ✓✓ | `warning` ✓✓ — **37** ✓✓ Preise ✓✓ · **1** ✓✓ **Quarantäne** ✓✓ ✓ ✓ |
| `nw-remscheid-vhm-hartmetall-ankauf` ✓✓ | **ausstehend** ✓✓ | der **Sechsstunden**-**Turnus** ✓✓ ✓ ✓ |

## 6) Die **Nächsten** ✓✓ **Schritte** ✓✓ ✓ ✓

| Der Zeitpunkt ✓✓ | Der Schritt ✓✓ |
|---|---|
| **jetzt** ✓✓ | der **VHM**-**Lauf** ✓✓ ✓ ✓ |
| **~07:30 UTC** ✓✓ | der **Gouchev**-**Tageslauf** ✓✓ ✓ ✓ |
| **danach** ✓✓ | die **neun** ✓✓ **neuen** ✓✓ Gouchev-**Sorten** ✓✓ mit Material prüfen ✓✓ ✓ ✓ |
| **danach** ✓✓ | die **Restfälle** ✓✓: der **Münster**-**Schutz** ✓✓ · der **Wahl**-**Preisstand** ✓✓ · der **AMR** ✓✓ ✓ ✓ |

## 7) Der **Nachtrag** ✓✓ vom **05.12.2026** ✓✓, 03:45 UTC ✓✓

| Der Punkt ✓✓ | Der Stand ✓✓ |
|---|---|
| Der **Kernschrott** ✓✓ | **zwei** ✓✓ **Nullpreise** ✓✓ im **Current** ✓✓ (CDs ✓✓, Lüfter ✓✓) ✓✓; der **Handler** ✓✓ liest einen **0,00**-**Stand** ✓✓ als **kein Angebot** ✓✓, die **Migration 17** ✓✓ zieht **genau** ✓✓ die **beiden** ✓✓ **Zeiger** ✓✓ zurück ✓✓ ✓ ✓ |
| Die **Gouchev**-**Sorten** ✓✓ | `Kupfer verzinnt` ✓✓ wird **veröffentlicht** ✓✓ (der **Katalog** ✓✓ kennt die Fraktion ✓✓ schon ✓✓) ✓✓; `Kupfer Schiene` ✓✓ und `Kupfer Heizspirale` ✓✓ bleiben **laut** ✓✓ **Skips** ✓✓ (keine **Katalogfraktion** ✓✓) ✓ ✓ |
| Der **Pool** ✓✓ | **leer** ✓✓ ✓ ✓ |
| Die **Restfälle** ✓✓ | der **Münster**-**Schutz** ✓✓ · der **Wahl**-**Preisstand** ✓✓ · der **AMR** ✓✓ (**502** ✓✓) ✓ ✓ |

## 8) Die **Welle** ✓✓ vom **05.12.2026** ✓✓, 05:45 UTC ✓✓; der **Preis**-**Pool** ✓✓

Der **Pool** ✓✓ der **Anleitung** ✓✓ (`website=''` ✓✓ oder `street=''` ✓✓)
ist **leer** ✓✓: alle **1662** ✓✓ Kandidaten ✓✓ liegen **bereits** ✓✓ in
einer der **69** ✓✓ **Scope**-**Dateien** ✓✓ (**1860** ✓✓ Slugs ✓✓) ✓ ✓
Der **Pool** ✓✓ ist **ohne** ✓✓ **Doppelarbeit** ✓✓ **nicht** ✓✓ zu
füllen ✓✓ ✓ ✓

Der **nächste** ✓✓ **Pool** ✓✓: **1919** ✓✓ Dossiers ✓✓ mit **lebender**
✓✓ **Website** ✓✓, **ohne** ✓✓ **Preis** ✓✓ und **ohne** ✓✓ **Annahme**
✓✓; von **1919** ✓✓ hatte nur **eines** ✓✓ je einen **Handler**-**Lauf**
✓✓ ✓ ✓ Daraus **60** ✓✓ **frische** ✓✓ Dossiers ✓✓ in **drei** ✓✓
**bundesland-disjunkten** ✓✓ **Shards** ✓✓ (**NW** ✓✓ · **BW** ✓✓ · **BY**
✓✓) ✓✓ ✓ ✓
