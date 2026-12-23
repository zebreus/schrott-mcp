# MC Schrott Rostock: Saison-, Annahme- und Feiertagszeiten

**Abruf der Betreiberquellen:** 23.12.2026, ca. **15:34–15:35 UTC (16:34–16:35 Uhr MEZ)**. Alle Betriebszeiten unten sind Ortszeit (Europe/Berlin). Gegenstand ist ausschließlich **MC Schrott Rostock GmbH, Werftstraße 20, 18057 Rostock**, Dossier [`mv-rostock-mc-schrott-rostock`](../dossiers/mv/mv-rostock-mc-schrott-rostock.md). Maßstab sind [README.md](../README.md#feedback-triage-schrott_feedback) und [docs/trader-seed.md](../docs/trader-seed.md#source-of-truth-for-non-live-trader-facts): verifizierte Nicht-Live-Fakten ins Frontmatter, Quellen und zeitliche Grenzen in die angehängte Timeline; ältere Einträge bleiben erhalten.

## Ergebnis und tatsächliche Dossierkorrektur

Der bisherige Feldwert `Mo-Fr 9:00-17:30, Sa 9:00-12:30` war um die **Rostock ausdrücklich zugeordnete Winterausnahme** sowie die belegten Schließtage zu ergänzen. Nicht ganzjährig auf 17:00 Uhr verkürzen und nicht nur wegen eines unveränderten Wiederabrufs einen Eintrag anlegen. Neuer `opening_hours`-Wert:

```yaml
opening_hours: 'Mo-Fr 09:00-17:30 (1. Dezember bis Ende Februar 09:00-17:00), Sa 09:00-12:30, So und gesetzliche Feiertage geschlossen'
```

Das ist der wiederkehrende Wochen-/Saisonplan. Der frühere Annahmeschluss und die einmalige Inventur/Betriebsruhe **2026/27** werden getrennt in der neuen datierten Timeline-Sektion dokumentiert, nicht als jährlich wiederkehrende Öffnungszeiten. Andere Frontmatter-Felder und sämtliche bisherigen Timeline-Einträge bleiben unverändert.

## Primärquellen und entscheidende Belege

| Betreiberquelle | Zweck und entscheidender Inhalt |
| --- | --- |
| [Rostocker Standortseite][standort] (Text, HTML und JSON-LD) | Eigene Anschrift und Gesellschaft, sichtbare Winterwoche, Rostock-spezifische Saisondaten, letzte Annahme, datierte Sonderöffnungszeiten und Bundeslandzuordnung. |
| [Standort-FAQ][faq] (Antwort im HTML-`details` und identisch im `FAQPage`-JSON-LD) | Die Antwort **„Wo liegt die Annahmestelle Rostock und wann ist geöffnet?“** nennt ausdrücklich die Rostocker Adresse und beide Saisonzeiten. Der Markdown-Abruf zeigte nur die Fragen; die Antworten wurden deshalb im HTML nachgelesen. |
| [Standortübersicht][uebersicht] | Eigene Rostock-Zeile und Detailkarte: „Mo–Fr 09:00–17:00 Uhr, Sa 09:00–12:30 Uhr“, letzte Annahme „Mo–Fr 16:45 Uhr, Sa 12:15 Uhr“; derselbe datierte Betriebsruhehinweis. |
| [Öffentliche Anzeigelogik, verlinkte Fassung `main.js?v=e6e88451`][js] | Erklärt den Saisonwechsel, die standortbezogene Feiertagsauswahl und den verkürzten Inventurtag; nur gelesen, nicht ausgeführt. |
| [Impressum][impressum] | Trennt MC Schrott Rostock GmbH (HRB 14530, Amtsgericht Rostock) von der MC Schrott Rathenow GmbH (HRB 32437 P, Amtsgericht Potsdam), die Diensteanbieterin der gemeinsamen Website ist. |

Die Unterseiten sind **keine voneinander unabhängigen Quellen**. Es handelt sich um die ausdrücklichen eigenen Standortangaben des Betreibers; die fünf Brandenburger Plätze dienen nicht als Beleg für Rostocker Zeiten.

### 1. Standort und eigenständige Gesellschaft

Die [Rostocker Standortseite][standort] sagt: „Unsere Annahmestelle in Rostock liegt in der Werftstraße im Businesspark – Sitz der MC Schrott Rostock GmbH.“ Unter Kontakt stehen „Werftstraße 20, 18057 Rostock“, „0381 80876177“ und „rostock (at) mcschrott.de“. Die Rostocker FAQ-Antwort nennt dieselbe Adresse. Die gesonderte [FAQ][faq] zur Preisabweichung erklärt ausdrücklich: „MC Schrott Rostock ist ein eigenständiges Unternehmen“. Das [Impressum][impressum] nennt zusätzlich den eigenen Registereintrag „Rostock: HRB 14530, Amtsgericht Rostock“. Die gemeinsame Website begründet keine Gleichsetzung mit der Brandenburger Gesellschaft.

### 2. Die eigene Rostocker Saisonregel löst 17:00 versus 17:30 Uhr auf

Die **Rostocker** [FAQ-Antwort][faq] lautet auszugsweise:

> Die Annahmestelle liegt in der Werftstraße 20, 18057 Rostock (im Businesspark). Geöffnet ist Mo–Fr 09:00–17:30 Uhr, Sa 09:00–12:30 Uhr (vom 1. Dezember bis Ende Februar Mo–Fr bis 17:00 Uhr); die letzte Annahme erfolgt 15 Minuten vor Schließung, also Mo–Fr 16:45 Uhr, Sa 12:15 Uhr. An gesetzlichen Feiertagen bleibt sie geschlossen.

Die [Standortseite][standort] zeigt beim Dezemberabruf dagegen „Mo–Fr 09:00–17:00 Uhr“, „Sa 09:00–12:30 Uhr“ und „So geschlossen“. Ihre **eigene** Karte `data-location="rostock"` trägt `data-region="Mecklenburg-Vorpommern"` und folgende Zeitdaten:

```json
[{"days":[1,2,3,4,5],"open":"09:00","close":"17:00","summerClose":"17:30"},{"days":[6],"open":"09:00","close":"12:30"}]
```

Auch die Rostocker Mo–Fr-Zeile enthält `data-close="17:00" data-summer-close="17:30"`. Die [Anzeigelogik][js] erklärt: „Vier Standorte schließen Mo–Fr vom 1. März bis einschließlich 30. November eine halbe Stunde später.“ `isBerlinSummerTime()` prüft die Monate 3 bis 11 in Europe/Berlin; `resolveHours()` verwendet den späteren Schluss nur bei einem am konkreten Slot vorhandenen `summerClose`. Für Rostock ist dieser Wert tatsächlich vorhanden. Die ausgeschriebenen Dezemberzeiten und die allgemeine FAQ-Kurzantwort „die übrigen vier Standorte um 17:00 Uhr“ sind deshalb **kein Beleg für einen ganzjährigen Schluss um 17:00 Uhr**. Samstag enthält keinen Saisonwechsel.

### 3. Letzte Annahme ist nicht die Schließzeit

Die [Rostocker Standortseite][standort] sagt:

> Die letzte Annahme ist 15 Minuten vor Schließung – Mo–Fr 16:45 Uhr, Sa 12:15 Uhr –, danach kann kein Material mehr verwogen werden.

Damit sind **16:45 Uhr im Winter** und **12:15 Uhr am Samstag** ausdrücklich veröffentlicht. Für März bis November ergeben sich Mo–Fr **17:15 Uhr rechnerisch** aus der 15-Minuten-Regel und dem Schluss um 17:30 Uhr. Weder die Dezemberanzeige noch die Rostocker FAQ schreibt 17:15 Uhr aus; die FAQ nennt nach der Saisonklammer weiterhin 16:45 Uhr. Die Sommerannahmezeit wird deshalb nicht als wörtlich bestätigte zusätzliche Uhrzeit ausgegeben.

### 4. Inventur und Betriebsruhe: ausdrücklich auch auf der Rostocker Seite

Der Hinweis auf der [Rostocker Standortseite][standort] lautet:

> Am Mittwoch, 23.12.2026 sind alle Annahmestellen nur bis 12:00 Uhr geöffnet (Inventur). Vom 24.12.2026 bis einschließlich 03.01.2027 bleiben alle Annahmestellen geschlossen. Ab Montag, 04.01.2027 sind wir wieder wie gewohnt für Sie da.

Das eigene `specialOpeningHoursSpecification` bestätigt für **23.12.2026** `opens: 09:00`, `closes: 12:00` und für **24.12.2026–03.01.2027** ein Schließfenster. Die Rostocker Karte trägt zusätzlich `data-closed-from="2026-12-24" data-closed-until="2027-01-03"`; `mcs-kurztage` nennt `{"2026-12-23":{"close":"12:00","reason":"wegen Inventur"}}`. Die [Anzeigelogik][js] ergänzt für einen solchen Kurztag „letzte Annahme 15 Minuten vorher.“ **11:45 Uhr am Inventurtag ist daraus berechnet**, nicht im Sonderhinweis als eigene Uhrzeit ausgeschrieben. Die daneben im statischen HTML verbleibenden regulären 16:45 Uhr sind an diesem Kurztag nicht der maßgebliche Annahmeschluss. Ab 04.01.2027 gilt nach dem veröffentlichten Plan wieder die Winterwoche, sofern keine spätere Sondermeldung folgt.

### 5. Feiertage nach Mecklenburg-Vorpommern, nicht nach Brandenburg

Die [Rostocker Seite][standort] sagt „An gesetzlichen Feiertagen geschlossen.“ Karte und Öffnungszeittabelle sind mit **`Mecklenburg-Vorpommern`** ausgezeichnet; die [Anzeigelogik][js] liest den Kalender genau dieser Region. Das im Rostocker HTML enthaltene `mcs-feiertage` führt beispielsweise **`"2027-03-08":"Internationaler Frauentag"`** unter Mecklenburg-Vorpommern; auch das Rostocker `specialOpeningHoursSpecification` verzeichnet diesen Tag geschlossen. Somit wird kein Brandenburger Feiertagskalender auf Rostock übertragen.

Der Betreiber führt in seinen technischen Schließdaten außerdem Heiligabend und Silvester. Das ist **kein Nachweis, dass diese Tage gesetzliche Feiertage sind**. Für den geprüften Jahreswechsel sind beide ohnehin durch die ausdrücklich datierte Betriebsruhe abgedeckt. Daraus wird keine unbelegte, dauerhaft jährlich wiederkehrende Betriebsruhe vom 24.12. bis 03.01. und keine abschließende rechtliche Bewertung des Feiertagskalenders abgeleitet.

## Quellenstandard, Grenzen und Übergabe

- Die Zuordnung von Name, Anschrift und Register wurde zusätzlich mit [North Data][register] abgeglichen (Abruf 23.12.2026, ca. 15:35 UTC / 16:35 MEZ): „McSchrott Rostock GmbH“, „Amtsgericht Rostock HRB 14530“, „Werftstr. 20, D-18057 Rostock“. Diese Registeraufbereitung ist **keine Primärquelle für Öffnungszeiten und keine neue amtliche Registereinsicht**; sichtbare Publikationen reichen bis 09.12.2024. Eine tagesaktuelle amtliche Bestätigung des Registerstatus wurde nicht erhoben; die bestehende Gesellschaftszuordnung wird nicht verändert. Ein zusätzlicher Creditreform-Abruf lieferte keinen auswertbaren Inhalt und wird nicht als Beleg verwendet.
- Die Standortseite ist durch die datierte Inventur/Betriebsruhe und die Preisliste mit Seitenstand 23.12.2026 als aktuell gepflegte eigene Standortquelle erkennbar. Aus einem Abruf wird dennoch keine unabhängige Beobachtung der tatsächlichen Öffnung, Annahme oder Wiedereröffnung.
- Die Sommerannahme um 17:15 Uhr und der Inventurannahmeschluss um 11:45 Uhr bleiben als **Ableitungen** gekennzeichnet. Bei Bedarf ist eine ausdrückliche Bestätigung durch den Rostocker Standort erforderlich. Nachträgliche Sondermeldungen können den veröffentlichten Plan ändern.
- Dieser Stunden-Nachlauf ergänzt das `opening_hours`-Frontmatter und eine datierte Timeline-Sektion. Keine Preise, Preiszeitstempel, Gesellschaftsmerges, GEO- oder Dienstleistungsfelder werden daraus abgeleitet; Altbestand bleibt erhalten. Die neuen Einträge dokumentieren eine tatsächliche Ergänzung des bisher unvollständigen Stundenfelds, keinen bloßen unveränderten Wiederabruf.
- Nur lokale Markdown-Korrekturen und lesende Recherche. **Keine Produktions-/Dienst-/Credential-/Git-Schreibzugriffe, keine Tests, Builds oder Deployments.** Prüfung und Veröffentlichung bleiben beim Owner; ein Dossierpatch beweist keinen geänderten Produktionsstand.

[standort]: https://www.mcschrott.de/standorte/rostock/
[faq]: https://www.mcschrott.de/faq/#faq-standorte
[uebersicht]: https://www.mcschrott.de/standorte/
[js]: https://www.mcschrott.de/assets/js/main.js?v=e6e88451
[impressum]: https://www.mcschrott.de/impressum/
[register]: https://www.northdata.de/McSchrott%20Rostock%20GmbH,%20Rostock/HRB%2014530
