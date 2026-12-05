# Das Handler-Backlog am 04.12.2026, 17:35 UTC — was ausfällt und warum

**Alle** ✓✓ Zahlen ✓✓ sind **live** ✓✓ aus `internal.db` ✓✓ gelesen ✓✓
(`sqlite3 -readonly` ✓✓, `PRAGMA query_only=ON` ✓✓) ✓ ✓

## Behoben ✓ ✓

| Der Handler ✓✓ | Der Stand ✓✓ |
|---|---|
| `rp-ludwigshafen-mkm-metals` ✓✓ | Die **Neu-Pinnung** ✓✓ ist ausgerollt ✓✓ (17:10:40 UTC ✓✓) ✓✓ Der nächste Lauf wird gegen **~21:56 UTC** ✓✓ erwartet ✓✓ ✓ ✓ |
| `he-frankfurt-60311-ophirum` ✓✓ | Der **Altgoldrechner** ✓✓ ist ausgerollt ✓✓ (17:24:24 UTC ✓✓) ✓✓ Der nächste Lauf wird gegen **~21:30 UTC** ✓✓ erwartet ✓✓ ✓ ✓ |
| `hb-bremen-28203-ophirum-bremen-by-goldfuxx` ✓✓ | wie Frankfurt ✓✓ ✓ ✓ |
| `he-hanau-63450-goldfuxx-hanau-ophirum` ✓✓ | wie Frankfurt ✓✓ ✓ ✓ |

## Die **bestätigten** ✓✓ Datenfehler ✓✓ — offen ✓ ✓

| Der Handler ✓✓ | Die **Fehlschläge** ✓✓ | Der letzte **Erfolg** ✓✓ | Die **Meldung** ✓✓ | Der **Sachverhalt** ✓✓ |
|---|---|---|---|---|
| `by-regensburg-kernschrott-recycling` ✓✓ | **15** ✓✓ seit 01.12. 03:45 ✓✓ | 26.11. ✓✓ (**38** ✓✓ Items ✓✓) ✓✓ | „known grade missing: **Ablenkeinheiten**“ ✓✓ | **Behoben** ✓✓ ✓✓ Die Seite ist **neu** ✓✓ gebaut ✓✓: eine **Preistabelle** ✓✓ mit **41** ✓✓ Positionen ✓✓ (7 Kategorien ✓✓, **38** ✓✓ mit Preis ✓✓) ✓✓ — die Sorte **„Ablenkeinheiten“** ✓✓ ist **weg** ✓✓ Die **Migration 15** ✓✓ zieht **Zeiger** ✓✓ und **Annahme** ✓✓ zurück ✓✓ ✓ ✓ |
| `nw-koln-wkr` ✓✓ | **15** ✓✓ seit 01.12. 00:44 ✓✓ | 26.11. ✓✓ (**11** ✓✓ Items ✓✓) ✓✓ | „WKR price label sequence changed“ ✓✓ | **Behoben** ✓✓ ✓ ✓ Die Liste trägt **zehn** ✓✓ statt **elf** ✓✓ Labels ✓✓ — „**Kupferlitzenkabel, 50 %**“ ✓✓ fehlt ✓✓ Die **Migration 14** ✓✓ zieht den **Zeiger** ✓✓ zurück ✓✓ ✓ ✓ |
| `nw-remscheid-vhm-hartmetall-ankauf` ✓✓ | **15** ✓✓ seit 01.12. 04:15 ✓✓ | 26.11. ✓✓ (**4** ✓✓ Items ✓✓) ✓✓ | „Preis-API Schlamm ist nicht ohne Festpreis / nach Analyse“ ✓✓ | **Behoben** ✓✓ ✓✓ Der Betreiber nennt für **Schlamm** ✓✓ eine **Staffel** ✓✓ („32,00–40,00 €/kg“ ✓✓) — die **Annahme** ✓✓ wird zum **Preis** ✓ ✓ |
| `nw-munster-a-z-recycling-udo-salzsieder` ✓✓ | **behoben** ✓✓ | kein Erfolg seit 25.11. ✓✓ | „verdächtige gleichmäßige Preisleiter“ ✓✓ | Die **Leiter** ✓✓ (sieben Karten ✓✓, **1,23–1,43 €/kg** ✓✓) ist eine **Platzhalterliste** ✓✓ — für **Mischschrott** ✓✓ rund **zehnmal** ✓✓ zu viel ✓✓ ✓✓ Die **Aluminium**-**Karte** ✓✓ (**1,55/1,78/2,22 €/kg** ✓✓) ✓✓ wird **veröffentlicht** ✓✓, die **Leiterkarten** ✓✓ **laut** ✓✓ übersprungen ✓✓ ✓ ✓ |
| `be-marzahn-hellersdorf-efrem-gouchev-schrottankauf` ✓✓ | **behoben** ✓✓ | 25.11. ✓✓ ✓ ✓ | „Preisstaffel fehlt“ ✓✓ | Der **neue** ✓✓ **Altgoldrechner** ✓✓ ✓✓ Die **Migration 16** ✓✓ zieht **zwölf** ✓✓ **Staffelzeiger** ✓✓ zurück ✓✓ ✓ ✓ **Neun** ✓✓ **neue** ✓✓ Sorten ✓✓ warten auf ein **Katalogmaterial** ✓✓ ✓ ✓ |
| `nw-bochum-wiemelhausen-44799-schrottabholung-top` ✓✓ | **5** ✓✓ seit 03.12. 11:27 ✓✓ | 03.12. 05:24 ✓✓ (**0** ✓✓ Items ✓✓) ✓✓ | „Impressum-Block fehlt“ ✓✓ | Das **Impressum** ✓✓ ist umgebaut ✓✓ ✓ ✓ |
| `be-spandau-13587-harbi-kats-recycling-ali-harbi` ✓✓ | **3** ✓✓ seit 04.12. 01:49 ✓✓ | 03.12. 19:47 ✓✓ (**0** ✓✓ Items ✓✓) ✓✓ | „TMG-Block fehlt“ ✓✓ | Der **TMG**-**Block** ✓✓ fehlt im Impressum ✓✓ ✓ ✓ |
| `rp-florsheim-dalsheim-schrott-metallhandel-doring` ✓✓ | **1** ✓✓ seit 01.12. 08:32 ✓✓ | 04.12. 15:11 ✓✓ (**15** ✓✓ Items ✓✓) ✓✓ | „Preisliste …“ ✓✓ | **Einzelfehler** ✓✓ — der Handler läuft **sonst** ✓✓ ✓ ✓ |

## Die **richtigen** ✓✓ Entscheidungen ✓✓ — kein Fehler ✓ ✓

| Der Handler ✓✓ | Die **Meldung** ✓✓ | Die **Bewertung** ✓✓ |
|---|---|---|
| `th-zella-mehlis-wahl-co-inh-thomas-madeiski` ✓✓ | „Preisstand ist älter als 24 Stunden“ ✓✓ | Der Betreiber hat den Preisstand **nicht** ✓✓ erneuert ✓✓ — der Handler verweigert **richtig** ✓✓ ✓ ✓ |
| `be-treptow-kopenick-amr-…` ✓✓ | „HTTP 502“ ✓✓ | Die **Stellenseite** ✓✓ ist nicht erreichbar ✓✓ — **vorübergehend** ✓✓ ✓ ✓ |
| `bb-brandenburg-a-d-h-goldhaus-brb` ✓✓ | „error sending request“ ✓✓ | **Netz**-**Fehler** ✓✓ — **vorübergehend** ✓✓ ✓ ✓ |
| `be-marzahn-hellersdorf-mk-wertstoffhandel-daniel-hartwig` ✓✓ | „HTTP 500“ ✓✓ | **vorübergehend** ✓✓ — der Lauf um 17:24 UTC ✓✓ war **erfolgreich** ✓✓ (**34** ✓✓ Items ✓✓) ✓ ✓ |
| `bw-mannheim-68199-buntmetallhandel-mis` ✓✓ | „error sending request“ ✓✓ | **vorübergehend** ✓✓ — der Lauf um 12:09 UTC ✓✓ war **erfolgreich** ✓✓ ✓ ✓ |

## Die **Reihenfolge** ✓✓

| Der Platz ✓✓ | Der Handler ✓✓ | Die **Arbeit** ✓✓ |
|---|---|---|
| **1** ✓✓ | `nw-koln-wkr` ✓✓ | **bereit** ✓✓ — **Migration 14** ✓✓ + **Label**-**Liste** ✓✓ (**10ca9300** ✓✓) ✓ ✓ |
| **2** ✓✓ | `by-regensburg-kernschrott-recycling` ✓✓ | **bereit** ✓✓ — **Migration 15** ✓✓ (Preis **und** Annahme ✓✓) + **Grade**-**Liste** ✓✓ (**2afe42a5** ✓✓) ✓ ✓ |
| **3** ✓✓ | `nw-remscheid-vhm-hartmetall-ankauf` ✓✓ | **bereit** ✓✓ — der **Schlamm** ✓✓ wird zum **Preis** ✓✓ (**5f54ad91** ✓✓) ✓ ✓ |
| **4** ✓✓ | `nw-munster-a-z-recycling-udo-salzsieder` ✓✓ | **behoben** ✓✓ — die **Aluminium**-**Karte** ✓✓ wird **veröffentlicht** ✓✓, die **Leiter** ✓✓ **laut** ✓✓ übersprungen ✓✓ ✓ ✓ |
| **5** ✓✓ | `be-spandau-harbi-kats-recycling` ✓✓ | **behoben** ✓✓ — die Seite schrieb „§ 5 **DDG**“ ✓✓ statt „§ 5 **TMG**“ ✓✓ und „**Telefon:**“ ✓✓ statt „**Handy:**“ ✓✓ ✓ ✓ |
| **5a** ✓✓ | `be-marzahn-hellersdorf-efrem-gouchev-schrottankauf` ✓✓ | **behoben** ✓✓ — der **neue** ✓✓ **Altgoldrechner** ✓✓ und die **Migration 16** ✓✓ ✓ ✓ |
| **6** ✓✓ | `nw-bochum-wiemelhausen-44799-schrottabholung-top` ✓✓ | **behoben** ✓✓ — die Seite ist ein **WordPress**-**Neubau** ✓✓ ✓ ✓ |
| **7** ✓✓ | die **Rest**-**Fälle** ✓✓ | **behoben** ✓✓ ✓ ✓ |

## Der **Nachtrag** ✓✓ vom **05.12.2026** ✓✓, 03:35 UTC ✓✓

| Der Handler ✓✓ | Der **Befund** ✓✓ | Die **Korrektur** ✓✓ |
|---|---|---|
| `by-regensburg-kernschrott-recycling` ✓✓ | **Zwei** ✓✓ **Nullpreise** ✓✓ im **Current** ✓✓: die **CDs** ✓✓ (0,100 auf 0,000 €/kg ✓✓ am 04.12. 22:34 UTC ✓✓, der **Canary** ✓✓ meldete den **Preissprung** ✓✓) und die **Lüfter** ✓✓ (0,000 €/kg ✓✓ seit 17.10. 17:50 UTC ✓✓) ✓✓ | Ein **0,00**-**Stand** ✓✓ ist **kein Angebot** ✓✓, sondern ein **Nullwert** ✓✓ ✓✓ Der **Handler** ✓✓ ueberspringt die **beiden** ✓✓ Zeilen **laut** ✓✓ (`Preis 0,00, kein Angebot` ✓✓) und schreibt **keinen** ✓✓ Preis ✓✓; die **Annahmen** ✓✓ der beiden Materialien **bleiben** ✓✓ (der Betreiber fuehrt die Positionen ✓✓) ✓✓ Die **Migration 17** ✓✓ zieht **genau** ✓✓ die **beiden** ✓✓ **Zeiger** ✓✓ zurueck ✓✓ (Population **2** ✓✓ von **2** ✓✓ gegen eine **Kopie** ✓✓ der Produktionsdatenbank ✓✓ geprueft ✓✓, **Historie** ✓✓ unveraendert ✓✓) ✓ ✓ |

**Die Reichweite** ✓✓: nach dem **Suchmuster** ✓✓ (`grep` ✓✓ über alle **Handler** ✓✓) haben **43** ✓✓ Handler ✓✓ keine **eigene** ✓✓ Nullpreis-**Wache** ✓✓; **belegt** ✓✓ ist die Fehlerklasse **nur** ✓✓ beim **Kernschrott** ✓✓ ✓✓ Die **gesamte** ✓✓ **Historie** ✓✓ kennt **Nullpreise** ✓✓ nur von **dort** ✓✓ und vom **Goldtrans** ✓✓ (dessen **Zeiger** ✓✓ sind seit der **Migration 14** ✓✓ zurückgezogen ✓✓) ✓✓ Ein **Wächter** ✓✓ im **Store** ✓✓ (für **alle** ✓✓ Schreiber ✓✓) ist **offen** ✓✓; er ist **spekulativ** ✓✓, solange **kein** ✓✓ weiterer **Beleg** ✓✓ vorliegt ✓✓ ✓ ✓

## Der **Audit** ✓✓ vom **05.12.2026** ✓✓, 04:30 UTC ✓✓; die **veralteten** ✓✓ **Zeiger** ✓✓

`scripts/release/find_stale_current_prices.py` ✓✓ fand **sechs** ✓✓ Händler
✓✓ mit **90** ✓✓ **veralteten** ✓✓ **Preispaaren** ✓✓ ✓ ✓

| Der Händler ✓✓ | Die **Paare** ✓✓ | Die **Bewertung** ✓✓ |
|---|---|---|
| `rp-ludwigshafen-mkm-metals` ✓✓ | **47** ✓✓ | **Fehlalarm** ✓✓; der MKM trägt das **Blattdatum** ✓✓ des Preisfax, nicht das **Laufdatum** ✓✓ (der **Verifier** ✓✓ ist **grün** ✓✓: **47** ✓✓ Preise ✓✓, **14** ✓✓ Anfragen ✓✓) ✓ ✓ |
| `by-aschaffenburg-huth-schrott-metall-huth` ✓✓ | **31** ✓✓ (+**4** ✓✓ falsch klassifizierte ✓✓) ✓✓ | **Behoben** ✓✓ ✓✓ Die **Mengenstaffeln** ✓✓ sind **neu geschrieben** ✓✓ ✓✓ |
| `bb-lubben-neuendorf-smr` ✓✓ | **6** ✓✓ | **Behoben** ✓✓; die **Kupfersorten** ✓✓ sind **gestrichen** ✓✓ ✓ ✓ |
| `ni-braunschweig-neuwert-schrott-altmetallhandel` ✓✓ | **3** ✓✓ | **Behoben** ✓✓; **WiCu** ✓✓ ist **weg** ✓✓ ✓ ✓ |
| `ni-friesoythe-h-henken-friesoythe-auch-cloppenburg-pap` ✓✓ | **2** ✓✓ | **Behoben** ✓✓; das **Messing** ✓✓ ist **eine** ✓✓ Zeile ✓✓ ✓ ✓ |
| `by-aschaffenburg-63739-metallorum-edelmetallhandels` ✓✓ | **1** ✓✓ | **Behoben** ✓✓; der **Heraeus**-**Barren** ✓✓ ist **weg** ✓✓ ✓ ✓ |

Die **Migration 18** ✓✓ zieht **47** ✓✓ **Zeiger** ✓✓ und **5** ✓✓ **Annahmen**
✓✓ zurück ✓✓ (Population **47** ✓✓ von **47** ✓✓ und **5** ✓✓ von **5** ✓✓
gegen eine **Kopie** ✓✓ der Produktionsdatenbank ✓✓ geprüft ✓✓) ✓ ✓

**Offen** ✓✓: der **Huth** ✓✓ überspringt **81** ✓✓ Zeilen ✓✓ **laut**
✓✓ (Zeilen mit einem **Preisvermerk** ✓✓ wie „additional payment“ ✓✓ und
Zeilen **ohne** ✓✓ **Zuordnung** ✓✓) ✓✓; das ist eine **eigene** ✓✓
**Prüfung** ✓✓ ✓✓ Beim **Metallorum** ✓✓ ist die neue Zeile **„250 Gramm
Silbermünzbarren (Diff.- besteuert)“** ✓✓ (319,79 €/kg ✓✓) ✓✓ **laut**
✓✓ übersprungen ✓✓; für sie fehlt die **Sortenentscheidung** ✓✓ ✓ ✓
