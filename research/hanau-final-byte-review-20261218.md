# Sommer Hanau – unabhängige Offline-Prüfung, 18.12.2026

**Status: VERALTET als Spec-Review.** `research/hanau-handler-diagnose-20261218.md` änderte sich während der Prüfung. Die geprüfte Fassung begann mit SHA-256 `f59e3f12…`; die abweichenden Bytes sind **nicht** freigeprüft. Handler, Fixture und beide Betreiber-Captures blieben bei den Vor-/Nachmessungen identisch. Für **diese** Bytes stimmt das Mapping: 9 Ankaufskurse, 3 begründete Silber-Skips, Quelldatum 17.12. Der Verkaufsteil der gespeicherten Seite trägt keinen Kurs bei. Das ist kein allgemeiner Nachweis, dass der Parser Preise auch nach einem Layoutwechsel sicher zuordnet.

## Befunde mit Gegenproben

Alle Veränderungen in dieser Tabelle betreffen nur lokale HTML-Testeingaben. Keine davon wurde auf der Betreiberseite beobachtet.

| Befund | Minimale Änderung bzw. Kontrolle | Ergebnis und Bedeutung |
|---|---|---|
| **Ein ganzer Verkaufsblock kann als Ankauf durchgehen.** `sommer_hanau.rs:197–225` bindet die Spalte an den Elternknoten des nächsten Sechszeilers, nicht an die nachgewiesene Betragsspalte. | Rechte Fixture-Spalte leer lassen, alle Beträge in eine benachbarte Region mit `aria-label="Verkaufspreise"` innerhalb des H2-Fensters verschieben, Münze `3900,00 €`. | **9/3 akzeptiert, Münze 3.900 EUR/Stk**. Schon ein einzelner Münzabsatz mit `aria-label="Verkaufspreis"` wird so übernommen. Dagegen scheitert eine *einzelne* Münzzeile in einem anderen Container: `Zeilen außerhalb der Preisspalte`. Verkauf **nach** dem Fenster lässt die Originalausgabe unverändert. |
| **DOM-Text ist nicht zwingend ein angezeigter Preis.** `sommer_hanau.rs:209–210,259–276` berücksichtigt `hidden` und `aria-hidden="true"` im durchlaufenen Abschnitt, nicht Inline-CSS. | Nur den Münzbetrag in `<strong style="display:none">` setzen. | Er bleibt als **3.270 EUR/Stk** im Ergebnis. Auch ein allein per CSS verstecktes Eurozeichen beim 333er reicht dem Parser. Kein solcher Widerspruch in den geprüften Preisabsätzen. |
| **Die Rangfolge verhindert Wertetausch, kann aber richtige Aktualisierungen sperren.** Der Parser vergleicht die numerischen Beträge, auch über die Grenzen von Grammkurs, Stückpreis und Silber ohne ausgewiesene Einheit hinweg (`sommer_hanau.rs:25–53,149–172`). | Auf der Vollseite nur Zahngold von `52,25` auf `52,56 €` setzen; 585er bleibt bei `52,55 €`. Kontrolle: `52,54 €`. | **52,56 → gesamte Liste abgelehnt**, 52,54 → 9/3. Beide Eingaben haben dieselben Labels, Absätze und Einheiten. Schon ein Gleichstand zweier übersprungener Ag-Werte sperrt die Goldkurse. Die strikte Rangfolge passt zu Oktober und Dezember, ist aber keine belegte Betreiberregel. |
| **Rangtreue Ersetzungen sind keine erkennbaren Permutationen.** Rechts gibt es keine Produkt-IDs. | Schmelzware `101,95 → 100,95`, Handelsware `103,95 → 101,95`; unveränderte Struktur. | Beide neuen Beträge werden für die jeweiligen Positionen ausgegeben. Ein absichtlich verschobener Altwert ist ohne Zusatzbeleg nicht von zwei echten Kursänderungen zu unterscheiden. |

**Was die Guards tatsächlich leisten:** Zwei vollständige Layouts statt einer Zählprüfung. Geprüft werden beide echten H2-Grenzen, Datum und `Gold je Gramm`, exakte Labelreihenfolge, Zeilenzahl **pro Absatz** einschließlich innerer Leerabsätze, Elternknoten nichtleerer Folgeabsätze sowie ein vollständiger positiver Eurobetrag je Platz. Eine Leerzeile vor den Zahngoldbetrag zu verschieben wird bei gleicher Zahl und Reihenfolge der Beträge abgewiesen. Unbekannte, doppelte, fehlende oder umsortierte Labels, fehlender Grammanker und `52,25 €/kg` werden ebenfalls abgelehnt. Leere Absätze sind nicht fest an ihren Elternknoten gebunden.

Der Test in `sommer_hanau.rs:490–517` verwirft alle **66** paarweisen Betragsvertauschungen der Dezember-Fixture und alle **55** der Alt-Fixture. Bei genau diesen verschiedenen Werten kann nur die ursprüngliche Zuordnung die feste strikte Rangfolge erfüllen; es wird nicht umsortiert oder automatisch „repariert“. Die Negativkontrolle aus der ursprünglichen Diagnose Z. 62 wurde separat gegen beide Handler gespielt: alter Zahngoldwortlaut, Handelsware beibehalten, nur Zahngoldbetrag entfernt → **HEAD schreibt in die Ausgabe 103,95 für Zahngold**, geprüfter Handler gibt einen Parsefehler zurück.

## Betreiberbeleg und tatsächliche Ausgabe

`preise.html:178,190,197,216,279` belegt Ankauf, Stand **17.12.2026 12:18 Uhr** und den Grammanker. `Service & Beratung` beendet die Liste; `Gute Anlagen` (293–303) beschreibt den Verkauf von Barren und Münzen. „Handelsware“ ist hier dagegen ein Label **innerhalb** des Ankaufs. Beide Spalten wurden direkt gegeneinander gelesen (`preise.html:223–238 / 245–258`), nicht aus der Reihenfolge des alten Fehlertexts erschlossen.

| Betreiberlabel | Material / Variante im Handler | Ergebnis |
|---|---|---:|
| 333er / 585er / 750er Gold | `gold` / `333`, `585`, `750` | 29,10 / 52,55 / 67,50 EUR/g |
| 900er / 986er Gold | `gold` / `900`, `986` | 89,90 / 99,05 EUR/g |
| 999er Gold Schmelzware | `gold` / **`999`** (bisheriger Schlüssel) | **101,95 EUR/g** |
| 999er Gold Handelsware | `gold` / **`999 Handelsware`** (eigener Schlüssel) | **103,95 EUR/g** |
| Zahngold | `zahngold` / `""`; Label `Zahngold` | **52,25 EUR/g** |
| Goldmünzen 1 oz 999 (handelsfähig) | `gold` / `1 oz 999 Goldmünze handelsfähig` | **3.270,00 EUR/Stk** |
| Ag 800 / Ag 925 / Ag 999 Schmelzware | keine Preiszeile | 3 Skips mit 0,60 / 0,80 / 1,05 € und „Einheit auf der Seite nicht ausgewiesen“ |

Die Münze ist als einzelne handelbare 1-oz-Münze bezeichnet und durch Leerabsätze abgegrenzt. `EUR/Stk` ist die bestehende Stückkonvention, **nicht** wörtlicher Seitentext und keine Umrechnung aus Gramm. `published_at = 2026-12-17T00:00:00+00:00` bezeichnet den Kalendertag, nicht eine UTC-Publikationsuhrzeit.

`ankauf.html:178–181,195–197,282–284` ist die Verfahrensseite desselben Betreibers, keine unabhängige Preisquelle. Sie nennt Zahngold, Wiegen/Prüfen und Abrechnung zum Tagespreis bei abgeschlossener Bewertung. **20 € Gebühr** bei größeren Posten (Entfall bei Prüfwert über 20 € **und** Verkauf) sind weder 20 g noch ein Ankaufskurs. Keine der beiden Seiten belegt eine 20-g-Grenze oder unbegrenzten Sofortankauf. Der verlangte Silberstempel für Versilbertes liefert keine Preiseinheit. Als Body statt der Preisseite eingespielt ergibt die Verfahrensseite `Ankaufpreisliste fehlt`, keine Kurse.

## Altverhalten und Persistenzgrenze

- Die 42-zeilige Fixture ist kein Vollseitenabzug. Ihre **11 linken und 9 rechten `<p>`-Blöcke** sind bytegleich mit den jeweiligen Blöcken im einmalig in `preise.html` enthaltenen Preisfenster; rechts entfallen fünf nachlaufende Leerabsätze. Innere Leerabsätze und das auf zwei `strong` verteilte `99,05 €` bleiben erhalten. Fixture, Fenster und redigierte Preisvollseite liefern feldgleich obige Ausgabe.
- Auf der identischen Oktober-Fixture ergeben HEAD und geprüfter Handler **8 Kurse / 3 Skips**: gleiche Labels, Materialien, Varianten, Einheiten, Preisbits und Datum. Auf der Dezember-Vollseite scheitert HEAD wie diagnostiziert. Die Altkompatibilität gilt **nicht** für jede zuvor akzeptierte Eingabe: Gruppierung `3.472,00 €` statt `3472,00 €`, ein einzelner Nullbetrag oder Datum ohne Uhrzeit wurden von HEAD toleriert, nun scheitert die Liste. Das sind beobachtete Folgen der strengeren Formatprüfung, keine Fehler auf den Capture-Bytes.
- Nur Quellprüfung: `crates/ingestion/src/traders/mod.rs:768–792,826–864,1230–1253` reicht die Variante unverändert und das Label als `notes` weiter. `EUR/g` und `EUR/Stk` werden nicht umgerechnet. Deduplizierung und Current-Upsert in `crates/store/src/public/prices.rs:2071–2116,2174–2187` verwenden `(trader_id, material_id, variant)`: Handelsware ersetzt Schmelzware nicht. Auch bei unverändertem Zahngoldpreis kann `notes` auf das kürzere Label aktualisiert werden. Der generische Pfad schreibt einzelne Angebote, kein Hanau-Vollsnapshot zum Entfernen später fehlender Varianten. Kein Nachweis über tatsächliche DB-Zeilen oder Historie.

## Bytes und Reproduktion

Startbasis `f7ebbb9e851e77e013e1dde32374da728826bb9c`, damaliger Arbeitsbaum: Handler geändert, Dezember-Fixture ungetrackt. **SHA-256 vor → nach**; `=` bedeutet, dass der Abschlusswert erneut berechnet wurde und exakt dem vollständigen Startwert entspricht.

| Prüfobjekt | Vorher | Nachher |
|---|---|---|
| `crates/ingestion/src/traders/handlers/sommer_hanau.rs` | `6f49b2cd262ffc81fbd17792c7921c435e6c72989c7f217a2261bba59696aa78` | = |
| `fixtures/sommer-hanau-preise-20261217.html` (unter `handlers/`) | `d7c719f9c7d504ab6121b393dd0063c68be2ee944a8e577e78e2bd1793901e3a` | = |
| `research/hanau-handler-diagnose-20261218.md` | `f59e3f129b0beca524e836dd0f1cf13c0c33ba328168d31c98f1faf595fa6e24` | **`ffb1dbb495ce9b7091d53747c99ed5c20edbee4659819a2caf1cde974c086eec`** |
| `preise.html` (redigierte lokale Vollseite) | `4bc696ddcdb816c2c42f0fb13e79f09f515c3bfee3dd6e315b13d9dd674ec80d` | = |
| `ankauf.html` (redigierte lokale Vollseite) | `1d8bc3c5b20c2e96b7c8dda6a8b1e7273957e47793a37607ae7eb697eb01ed8f` | = |
| `preisfenster.html` | `d1c903dfa90cbe68e92515e1adc95191a2f80b1b419f03ec9cf0b36122bf7a58` | = |

Die drei HTML-Referenzen liegen in `target/hanau-handler-diagnose-20261218/`. Der separate Prüflauf liegt in `target/review-hanau-final-20261218/`: `abschluss.sha256` enthält die Abschlussmessung, `run-6f49b2cd262ffc81/summary.json` die 43 Einzelproben samt Eingabehash und Ergebnis, `extra-results.json` die Vollseiten-, Verkaufsblock-, Rang- und HEAD-Gegenproben. `tests.log`: **10/10** isolierte Rust-Tests (8 lokal, 2 HEAD). Neu kompiliert wurden unveränderte Handlerkopien mit `rustc`, gepinnten lokalen `scraper`-/`chrono`-Bibliotheken und den originalen Hilfsfunktionen; der Adapter ersetzt nur Transport und Umgebung. Keine Aussage über ein Produktionsbinary oder einen späteren Betreiberstand.

```sh
python3 -B target/review-hanau-final-20261218/review.py --expect-sha256 6f49b2cd262ffc81fbd17792c7921c435e6c72989c7f217a2261bba59696aa78
python3 -B target/review-hanau-final-20261218/extra.py
```

Für einen aktuellen Spec-Abschluss ist eine neue Prüfung gegen eine festgehaltene Diagnosefassung nötig. Keine Handleränderung, kein Cargo-, Netz-, Produktions-, Dienst-, DB- oder Git-Schreibzugriff; PUR blieb unberührt.
