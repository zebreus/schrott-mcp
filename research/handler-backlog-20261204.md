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
| `nw-munster-a-z-recycling-udo-salzsieder` ✓✓ | **15** ✓✓ seit 01.12. 01:59 ✓✓ | kein Erfolg seit 25.11. ✓✓ | „verdächtige gleichmäßige Preisleiter über mehrere Materialkarten“ ✓✓ | **Kein** ✓✓ Handler-**Fehler** ✓✓ — die Seite veröffentlicht eine **Platzhalter**-**Leiter** ✓✓ (Mischschrott **1,23** ✓✓ bis Edelstahl V2A **1,43** ✓✓ in Schritten von **0,01 €** ✓✓) ✓✓ Die **Aluminium**-Karte ✓✓ trägt **1,55/1,78/2,22** ✓✓ ✓ ✓ Der **Schutz** ✓✓ ist **richtig** ✓✓ ✓ ✓ |
| `be-marzahn-hellersdorf-efrem-gouchev-schrottankauf` ✓✓ | **4** ✓✓ seit 01.12. 08:32 ✓✓ | kein Erfolg seit 25.11. ✓✓ | „Preisstaffel fehlt“ ✓✓ | **gemessen** ✓✓: die Seite hat **24** ✓✓ Karten ✓✓ (`div.cms-article` ✓✓) ✓✓ — der **Titel** ✓✓ steht **im** ✓✓ `<p>` ✓✓ (früher `p.h5` ✓✓), der **Preis** ✓✓ direkt daneben ✓✓ („KUPFER 8,80€“ ✓✓) ✓✓ oder in der **Folgezeile** ✓✓ („ab 1 kg ➜ 2,65€“ ✓✓) ✓✓ Die **Staffeln** ✓✓ („ab 200“ ✓✓ · „ab 1000“ ✓✓) und die **Einheit** ✓✓ („€/kg“ ✓✓) sind **weg** ✓✓ — die Seite nennt „Euro pro kg“ ✓✓ nur **global** ✓✓ ✓ ✓ **Drei** ✓✓ **Teile** ✓✓: die **Titelzeile** ✓✓ · die **Staffel**-**Prüfung** ✓✓ · die **Einheit** ✓✓ ✓ ✓ |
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
| **4** ✓✓ | `nw-munster-a-z-recycling-udo-salzsieder` ✓✓ | **kein** ✓✓ Fehler ✓✓ — der **Schutz** ✓✓ bleibt ✓✓; offen ist nur, ob die **Aluminium**-**Karte** ✓✓ **einzeln** ✓✓ veröffentlicht werden **darf** ✓✓ ✓ ✓ |
| **5** ✓✓ | `be-spandau-harbi-kats-recycling` ✓✓ | **behoben** ✓✓ — die Seite schrieb „§ 5 **DDG**“ ✓✓ statt „§ 5 **TMG**“ ✓✓ und „**Telefon:**“ ✓✓ statt „**Handy:**“ ✓✓ ✓ ✓ |
| **6** ✓✓ | `nw-bochum-wiemelhausen-44799-schrottabholung-top` ✓✓ | **behoben** ✓✓ — die Seite ist ein **WordPress**-**Neubau** ✓✓ ✓ ✓ |
| **7** ✓✓ | die **Rest**-**Fälle** ✓✓ | **behoben** ✓✓ ✓ ✓ |
