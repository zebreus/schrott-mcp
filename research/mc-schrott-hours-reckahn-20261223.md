# MC Schrott Reckahn: Öffnungs- und Annahmezeiten

**Abruf:** 23.12.2026, ca. 14:18–14:20 UTC (15:18–15:20 MEZ). Alle Uhrzeiten unten sind Ortszeit. Untersucht wurde ausschließlich die Annahmestelle **Meßdunker Straße 2, 14797 Kloster Lehnin/OT Reckahn**. Die Öffnungszeitenbelege stammen von der Betreiberwebsite; ihre Unterseiten sind keine voneinander unabhängigen Quellen.

## Wiederkehrende Öffnungszeiten und Standortzuordnung

- Die [Reckahner Standortseite][standort] nennt ausdrücklich „Meßdunker Straße 2, 14797 Kloster Lehnin/OT Reckahn“ sowie „Mo–Fr 08:00–16:00 Uhr“, „Sa, So“ geschlossen und „An gesetzlichen Feiertagen geschlossen.“ Die [Standortübersicht][uebersicht] führt dieselbe Adresse und verlinkt auf genau diese Detailseite.
- Die Antwort auf die Frage „Wo liegt die Annahmestelle Kloster Lehnin OT Reckahn und wann ist geöffnet?“ in der [Standort-FAQ][faq] nennt dieselbe Adresse und sagt: „Geöffnet ist Mo–Fr 08:00–16:00 Uhr; die letzte Annahme erfolgt 15 Minuten vor Schließung, also 15:45 Uhr.“ Diese FAQ-Antwort enthält keine Saisonausnahme.
- Das im Dossier empfohlene `opening_hours` lautet daher `Mo-Fr 08:00-16:00, Sa/So und gesetzliche Feiertage geschlossen`. Es beschreibt den **Wochenplan**, nicht die datierte Sonderöffnung oder Betriebsruhe.

## Saisonregel nicht auf Reckahn übertragen

Die [Anzeigelogik des Betreibers][js] sagt: „Vier Standorte schließen Mo–Fr vom 1. März bis einschließlich 30. November eine halbe Stunde später.“ Die Funktion `resolveHours` verwendet einen späteren Schluss jedoch nur, wenn der konkrete Zeitslot einen Wert `summerClose` enthält. Der Reckahn-Eintrag der [Standortübersicht][uebersicht] enthält für Montag bis Freitag `"open":"08:00","close":"16:00"`, **ohne `summerClose`**; die Zeile der [Detailseite][standort] hat ebenfalls `data-open="08:00" data-close="16:00"`, aber kein `data-summer-close`. Auch die standortspezifische FAQ nennt für Reckahn nur 08:00–16:00. Nach den am Abrufdatum veröffentlichten Daten ist für Reckahn somit **keine saisonale Verlängerung angegeben**; aus der Regel für andere Plätze darf keine zusätzliche halbe Stunde erfunden werden.

## Letzte Annahme und Inventur/Betriebsruhe 2026/27

- **Regulär:** Die [Standortseite][standort] sagt: „Die letzte Annahme ist 15 Minuten vor Schließung – 15:45 Uhr“. Das ist nicht die Schließzeit 16:00 Uhr.
- **Einmalig:** Die [Reckahner Standortseite][standort] meldet: „Am Mittwoch, 23.12.2026 sind alle Annahmestellen nur bis 12:00 Uhr geöffnet (Inventur).“ Ihre `specialOpeningHoursSpecification` nennt für diesen Tag zusätzlich `opens: 08:00` und `closes: 12:00`. Weiter heißt es: „Vom 24.12.2026 bis einschließlich 03.01.2027 bleiben alle Annahmestellen geschlossen. Ab Montag, 04.01.2027 sind wir wieder wie gewohnt für Sie da.“ Das sind datierte Ausnahmen, keine jährlich wiederkehrende Regel.
- **Annahmeschluss am Inventurtag:** Der Text der Betriebsruhe nennt dafür keine separate Uhrzeit. Die [Standortseite][standort] enthält die Daten `{"2026-12-23":{"close":"12:00","reason":"wegen Inventur"}}`; das [Skript][js] ergänzt bei einem solchen Kurztag die Anzeige „letzte Annahme 15 Minuten vorher.“ Daraus ergeben sich **11:45 Uhr rechnerisch**, nicht als ausdrücklich ausgeschriebene Inventur-Uhrzeit. Die statisch ausgegebene reguläre Angabe 15:45 Uhr bleibt daneben stehen und darf an diesem Kurztag nicht isoliert als tatsächlicher Annahmeschluss verstanden werden.

## Quellenstandard und offene Fragen

- Das [Impressum][impressum] nennt die MC Schrott Rathenow GmbH als Diensteanbieterin und **HRB 32437 P, Amtsgericht Potsdam**. Eine [Registeraufbereitung][register] führt die entsprechend bezeichnete Gesellschaft unter dieser Nummer als „aktiv“; sie ist **keine amtliche Registereinsicht**, und ihre sichtbaren Registerbekanntmachungen reichen nur bis 2022. Ein früherer Registerabgleich ist im [Brandenburger Dossier](../dossiers/bb/bb-brandenburg-an-der-havel-mc-schrott-annahmestelle.md) für den 03.10.2026 dokumentiert. Die aktuelle Standortseite enthält eine datierte Sonderregel und eine Preisliste mit Stand 23.12.2026. Somit werden die Filialzeiten als veröffentlichte eigene Standortangaben des Betreibers behandelt, nicht als unabhängige Bestätigung aus Aggregatoren.
- Das Impressum nennt daneben eine **separate Gesellschaft** in Rostock. Aus der gemeinsamen Website wird keine rechtliche Identität und keine automatische Zuordnung eines Rostocker Datensatzes zu dieser Reckahner Filiale abgeleitet.
- Offen bleibt eine ausdrückliche Bestätigung der **11:45 Uhr** für den Inventurtag; die Zeit ist nur aus Kurzschluss und 15-Minuten-Regel berechnet. Bei Bedarf direkt bei Reckahn nachfragen. Die tatsächliche Durchführung der Schließung bzw. Wiedereröffnung wurde nicht unabhängig beobachtet; spätere Sonderregelungen sind erneut zu prüfen.
- Eine tagesaktuelle **amtliche** Einsicht in HRB 32437 P wurde nicht durchgeführt. Die Registeraufbereitung ist nur ein unterstützender Abgleich und kein eigener Beleg für die Öffnungszeiten oder einen Gesellschaftswechsel.

[standort]: https://www.mcschrott.de/standorte/kloster-lehnin-reckahn/
[faq]: https://www.mcschrott.de/faq/#faq-standorte
[uebersicht]: https://www.mcschrott.de/standorte/
[js]: https://www.mcschrott.de/assets/js/main.js
[impressum]: https://www.mcschrott.de/impressum/
[register]: https://www.online-handelsregister.de/handelsregisterauszug/br/Potsdam/HRB/32437P/McSchrott-Rathenow-GmbH
