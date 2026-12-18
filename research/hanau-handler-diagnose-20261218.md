# Sommer GmbH, Hanau · Parserdiagnose 18.12.2026 UTC

**Nachtrag: lokal behoben, nicht ausgerollt.** Die ursprüngliche Diagnose und die roten Ergebnisse unten beziehen sich auf `f7ebbb9e`. Zum anschließenden Fix und dem Offline-Vergleich siehe [Testgetriebene Korrektur](#testgetriebene-korrektur).

**Rot im ursprünglichen lokalen Handler `he-hanau-63450-sommer`.** Der Betreiber zeigt **12** Etiketten und **12** Beträge, der alte Handler erwartet **11** und meldet nur die **10** ihm bekannten Treffer. Neu gegenüber der Fixture: `999er Gold Handelsware` **zusätzlich** zur Schmelzware und `Zahngold` **ohne** den bisherigen Klammerzusatz. Der Fehler ist weder ein Beleg für fehlende Zahngoldpreise noch ein Grund, den Guard zu lockern.

## Primärbeleg und Grenzen

Zwei anonyme HTTPS-GETs, `curl -q --proto '=https' -sS --fail --max-time 25 --connect-timeout 8 --max-filesize 3000000 --compressed`, jeweils HTTP 200, `text/html; charset=UTF-8`, kein Redirect. Zeit = HTTP `Date`; Größen und SHA-256 beziehen sich auf die dekomprimierten Bodies. Alle lokalen Artefakte in `target/hanau-handler-diagnose-20261218/` (nicht versioniert). In den gespeicherten Vollseiten ist ausschließlich der Wert von `SR7.E.nonce` in Z. 101 außerhalb des Preisfensters durch `<REDACTED>` ersetzt.

| Betreiberseite, 18.12. UTC | Bytes | SHA-256 vor Redaktion | SHA-256 der lokalen Datei |
|---|---:|---|---|
| [Preise](https://goldankauf-hanau.de/preise/) 01:35:11 · `preise.html` | 63 335 | `0a340578db9df2b93a480128c383015e10e0e774696d3c5b700d6b9247291dc9` | `4bc696ddcdb816c2c42f0fb13e79f09f515c3bfee3dd6e315b13d9dd674ec80d` |
| [Ankaufverfahren](https://goldankauf-hanau.de/ankauf/) 01:38:46 · `ankauf.html` | 69 265 | `806696f4df29392e3bbf6e7c7c56d1ca588166f86973825d375ef43a85e73240` | `1d8bc3c5b20c2e96b7c8dda6a8b1e7273957e47793a37607ae7eb697eb01ed8f` |

- Identität: `preise.html:339–343` nennt Sommer GmbH, Lothringer Str. 3-5, 63450 Hanau. Adresse, Firma und Domain entsprechen [dem Dossier](../dossiers/he/he-hanau-63450-sommer.md#sommer-gmbh). Kein Identitätskonflikt, daher keine weitere Register-/Verzeichnissuche. `/ankauf/` ist die in Z. 159 verlinkte **gleiche Betreiberquelle**, nur für Konditionen, keine unabhängige Bestätigung der Preise.
- Richtung: „wir kaufen Ihr Edelmetall problemlos an“ (Z. 178), H2 „Aktuelle Ankaufpreise für Gold“ (190) **bis vor** H2 „Service & Beratung“ (279). Der spätere Abschnitt „Gute Anlagen“ (293–303) bietet Barren/Münzen an Kunden an: **Verkauf, ausgeschlossen**. „Handelsware“ innerhalb des Ankauffelds ist dagegen ein eigenes Ankauflabel.
- Stand **17.12.2026 12:18 Uhr** (197; Zeitzone nicht ausgewiesen), nicht der Abruf-/Logtag. „mehrfach am Tag aktualisiert“ (179), „Alle Angaben ohne Gewähr!“ (238). Momentaufnahme, keine Preisgarantie. Der Handler übernimmt nur den Kalendertag, nicht die Uhrzeit.
- „Gold je Gramm“ (216). Zwei parallele Spalten mit derselben Struktur: sechs `<br>`-Zeilen, danach einzelne Absätze und deckungsgleiche Leerzeilen vor Münzen und vor Silber. Die Zuordnung unten stammt aus **beiden** Spalten in Reihenfolge, nicht aus dem Fehlertext. `preisfenster.html` ist der unveränderte Ausschnitt inklusive beider H2, 3 704 Bytes, SHA-256 `d1c903dfa90cbe68e92515e1adc95191a2f80b1b419f03ec9cf0b36122bf7a58`.

| Label links | Betrag rechts | Einheit / Abgrenzung | Z. links / rechts |
|---|---:|---|---|
| 333er / 585er / 750er Gold | 29,10 / 52,55 / 67,50 € | je Gramm | 223–225 / 245–247 |
| 900er / 986er Gold | 89,90 / 99,05 € | je Gramm; 986-Betrag und € in zwei `strong` | 226–227 / 248–249 |
| 999er Gold Schmelzware | 101,95 € | je Gramm | 228 / 250 |
| **999er Gold Handelsware** | **103,95 €** | je Gramm; nicht mit Schmelzware zusammenlegen | 229 / 251 |
| **Zahngold** (`Zahngold&nbsp;`) | **52,25 €** | noch im Grammblock; keine Angabe „Sofortankauf nur bis 20 g“ | 230 / 252 |
| Goldmünzen 1 oz 999 (handelsfähig) | 3.270,00 € | Preis für die bezeichnete 1-oz-Münze; bestehende Stückkonvention `EUR/Stk`, kein Grammkurs. „Stk“ ist nicht wörtlich auf der Seite ausgewiesen. | 232 / 254 |
| Ag 800 / Ag 925 / Ag 999 Schmelzware | 0,60 / 0,80 / 1,05 € | **keine Silber-Bezugseinheit**; drei begründete Skips, nicht von Gold erben | 234–236 / 256–258 |

**Konditionen:** `preise.html:354–364` unterscheidet Öffnungs- und Ankaufszeiten (Ankauf Mo–Fr 10–16 Uhr, Sa nach Vereinbarung). `ankauf.html:178–181,195–197,282–284` nennt Wiegen/Prüfen, ggf. mehrere Tage für aufwendige Posten, Abrechnung zum Tagespreis bei abgeschlossener Bewertung, Ausweisdokument und Ankaufsbeleg. Bearbeitungsgebühr für größere Posten 20 €; entfällt bei Prüfergebnis **über** 20 € **und** Verkauf. Keine Preiszeile und keine 20-g-Regel. Zahngold ist genannt, aber die frühere Sofortankauf-Bedingung ist auf beiden Seiten nicht belegt; daraus folgt auch kein unbegrenzter Sofortankauf. Die Angabe zum Silberstempel für Versilbertes liefert keine Ag-Preiseinheit.

## Reproduktion ohne Cargo, Netz oder DB

Aus dem Repo-Root, auf dem vorhandenen lokalen Build-Cache. Dieser Befehl kompiliert immer den Arbeitsbaum; Ausgabe **vor** der Korrektur (Altfassung reproduzierbar mit `probes.py`):

```sh
python3 -B target/hanau-handler-diagnose-20261218/loop.py
```

```text
handler sha256=3a41676977cb0b57068fa24f9276ae0c3792fb09fbf84a112193d144112e81f9
RED https://goldankauf-hanau.de/preise/ Preisetiketten unerwartet (gefunden: 333er Gold | 585er Gold | 750er Gold | 900er Gold | 986er Gold | 999er Gold Schmelzware | Goldmünzen 1 oz 999 (handelsfähig) | Ag 800 | Ag 925 | Ag 999 Schmelzware)
```

**Exit 1**, wiederholt, ca. 0,33 s inkl. `rustc`. `1` nur bei exakt diesem URL-/Detail-Paar; `2` anderer Fehler/abweichendes Mapping; `0` nur bei der unten beschriebenen Snapshot-Erwartung. Vor und nach Redaktion identischer Fehler. Die Mappingprüfung wurde separat mit synthetischen Ausgaben geprüft (Soll akzeptiert, verschobener Betrag, Variantenkollision und falsche Münzeinheit abgelehnt). Kein grüner Lauf des ursprünglichen Handlers auf der unveränderten Liste.

- Stand `f7ebbb9e851e77e013e1dde32374da728826bb9c`, beteiligte Hanau-Quellen gegen Git abgeglichen. `loop.py` kompiliert `replay.rs` jeweils neu per `rustc 1.100.0-nightly (5ceaf6608 2026-09-25)`. `#[path]` lädt [sommer_hanau.rs](../crates/ingestion/src/traders/handlers/sommer_hanau.rs#L31) **unverändert**; Aufruf `handler()` → `(h.scrape)` → `scrape` → privates `parse`. Originaltypen und `parse_eur`/`is_thousands_grouped`/`parse_de_date` wörtlich aus [traders/mod.rs](../crates/ingestion/src/traders/mod.rs#L70) Z. 70–184, 214–236, 472–495, Datei-Hash geprüft. `scraper 0.24.0` und `chrono 0.4.45` aus lokalem Cache, Versionen/Dependency-Fingerprints abgeglichen; direkte `.rlib`/`.rmeta` gepinnt. Kein vorhandenes `live_handlers`-Binary ausgeführt (kein unabhängiger Digest-Beleg; kein Dateireplay).
- Adapter ersetzt HTTP-Client/`fetch_text` durch `(200, eingefrorener Body)` und beschränkt `IngestError` auf `Parse { url, detail }`. **Tatsächlicher lokaler Handler, nicht nachgebauter Labelvergleich**; kein Test des Produktionsbinaries, des HTTP-Transports, der Fehlerformatierung oder des Schedulers. Der vom Owner gemeldete 01:34-Log ist Symptomreferenz, nicht der gespeicherte Response. Identische historische Bytes, Zeitpunkt der Umstellung und DB-Zustand unbekannt.
- Codepfad: [Registrierung](../crates/ingestion/src/traders/handlers/mod.rs#L205) → [Dispatch](../crates/ingestion/src/traders/mod.rs#L563). Der ursprüngliche `sommer_hanau.rs` (`f7ebbb9e`, Z. 17–29, 75–118) filtert erst mit `LABELS.contains`, vergleicht dann exakt die bekannte Reihenfolge und **erst danach** die Betragszahl. `lines_in`/`push_line` (162–186) normalisieren das Leerzeichen, nicht die fehlende Klammer. Beide neuen Texte sind unbekannt; deshalb keine 12er-Rohliste im Log. Der Fehler liegt vor dem positionsgebundenen Mapping (118–149) und laut [Scheduler](../crates/ingestion/src/traders/scheduler.rs#L182) vor `record_outcome`, nicht in der Zahlen- oder Datumsumwandlung.

## Eingrenzung und Gegenproben

`python3 -B target/hanau-handler-diagnose-20261218/probes.py` → **Exit 0 für bestätigte Diagnose**, nicht für einen Fix. Auf den oben genannten Handler-Hash festgelegt. Nur der HTML-Input wird variiert. Vorhersagen in Reihenfolge: (1) alter Zahngoldwortlaut legt zweiten Guard frei; (2) neue Handelsware erklärt das Mehr an Beträgen, nicht allein den ersten Fehler; (3) Leerzeichen/Layout allein könnten den Fehler verursachen.

| Probe | Ergebnis |
|---|---|
| Vollseite → reales H2-Fenster → künstlicher 230-Byte-Block mit zehn erkannten Labels ohne Beträge | dreimal exakt rot. Weglassen eines der zehn Labels ändert jeweils die Meldung, nicht in Erfolg. Der Minimalblock belegt nur den ersten Guard. |
| Original-Fixture 05.10. aus dem Handler → nur ` (Sofortankauf nur bis 20 g)` entfernen | 8 Preise + 3 Skips → exakt rot; ein reversibler Unterschied genügt. |
| Aktueller Body, nur alten Klammerzusatz wieder einsetzen | `Preisanzeige unerwartet: 12 statt 11 Beträge` |
| Nur neues Handelsware-Label entfernen → auch dessen Betrag entfernen | beides weiterhin exakt rot |
| Neues Paar entfernen **und** alten Klammerzusatz wieder einsetzen | 8 Preise + 3 Skips, `2026-12-17T00:00:00+00:00` (synthetische Altform) |
| Nur `&nbsp;` entfernen bzw. Layout vereinfachen | je exakt rot; (3) widerlegt |
| **Künstliche Negativkontrolle**: alter Wortlaut, Handelsware behalten, stattdessen Zahngoldbetrag 52,25 entfernen | alter Parser akzeptiert 11 erkannte Labels / 11 Beträge und weist Zahngold fälschlich 103,95 zu. **Keine Beobachtung in Produktion.** |

## Testgetriebene Korrektur

Nach gesonderter Freigabe am 18.12. geändert: [Sommer-Handler einschließlich Tests](../crates/ingestion/src/traders/handlers/sommer_hanau.rs), [neue öffentliche Testfixture](../crates/ingestion/src/traders/handlers/fixtures/sommer-hanau-preise-20261217.html), diese Notiz und nur lokale Diagnoseartefakte im oben genannten `target`-Verzeichnis. Die alte Inline-Fixture (1 329 Bytes Inhalt) stimmt bytegenau mit Git `f7ebbb9e` überein. Die neue Fixture enthält die öffentlichen Preisabsätze in Originalreihenfolge; Datum, Einheit, Zeilen, Trennabstände und Zeilenumbrüche gegen das Fenster abgeglichen. Keine Skripte, Nonces oder Kontaktdaten. Abruf 18.12., Dateiname nach **Quellstand 17.12.** Kein erneuter Netzabruf im Fixlauf.

- [Parser](../crates/ingestion/src/traders/handlers/sommer_hanau.rs#L99): genau ein echtes H2-Ankaufsfenster bis „Service & Beratung“, eigener gültiger `Stand`, zwingend „Gold je Gramm“. Die beiden geprüften Schemata sind vollständig, keine frei kombinierbaren Zusatzzeilen. Erst die ungekürzte Labelspalte, dann die deckungsgleiche Betragsspalte mit sechs `<br>`-Zeilen, einzelnen Absätzen und Münzabständen prüfen. Kein Filtern unbekannter Zeilen. Nur vollständige positive `Ziffern,CC €`-Zellen, auch für die drei Ag-Skips; kein Verkauf, kein Teilresultat bei Fehler.
- Schmelzware bleibt `gold` / `999` (historischer Schlüssel), Handelsware ist `gold` / `999 Handelsware`. Zahngold bleibt `zahngold` / leere Variante mit dem **jeweiligen Originalwortlaut**. Keine Übertragung der früheren 20-g-Bedingung. Münze unverändert `1 oz 999 Goldmünze handelsfähig`, `EUR/Stk`.
- **Beleggrenze:** Die rechte Spalte hat keine Material-IDs. Ein identisch formatierter Wertaustausch ist anhand der DOM-Position allein nicht prüfbar. Als konservativen Zusatzguard verifizieren wir strikt die in **beiden** Belegen sichtbare Betragsrangfolge: Ag 800 < 925 < 999 < Gold 333 < Zahngold < Gold 585 < 750 < 900 < 986 < 999 Schmelzware < [999 Handelsware] < Münze. Die Beträge werden weder sortiert noch neu zugeordnet. Damit scheitert jede reine Permutation der belegten Beträge, auch ein Tausch 585/Zahngold. Das ist **keine Marktregel**: echte Gleichstände oder Rangwechsel, abweichende Schreibweisen oder neue Layouts müssen neu geprüft werden. Einen inhaltlich falschen, aber formal gültigen neuen Preis mit gleicher Rangposition kann der Parser nicht von einer Preisänderung unterscheiden.

### Lokale Prüfergebnisse

Aus dem Repo-Root **nacheinander** ausführen (gemeinsamer Adapter, lokale Cache-Pins):

```sh
python3 -B target/hanau-handler-diagnose-20261218/tests.py
python3 -B target/hanau-handler-diagnose-20261218/verify.py
python3 -B target/hanau-handler-diagnose-20261218/loop.py
```

`tests.py` verwendet `rustc --test` auf dem beschriebenen Adapter und den echten eingebetteten Handler-Tests. Rot → grün in einzelnen Schritten: zuerst Dezember-Fall mit exaktem Logfehler (2 grün, 1 rot); danach zunächst fälschlich akzeptierte Leerzeilenverschiebung, `ab 0,80 €`, Tausch `30,75`/`55,40`, fremder Verkaufs-Stand sowie Spaltenbruch jeweils rot beobachtet und abgesichert. Endstand **8/8 grün**. `rustfmt --edition 2021 --check` auf dem Handler und `git diff --check` für dessen Änderung ohne Befund.

`verify.py` kompiliert nacheinander die mit Git abgeglichene Kopie `sommer_hanau_f7ebbb9e.rs` und die aktuelle Quelldatei. Alle Fälle laufen über `handler().scrape` mit lokalem Body. `probes.py` verwendet weiterhin ausschließlich die hashgeprüfte alte Kopie.

| Replay | Vorher | Nachher |
|---|---|---|
| Oktober-Fixture | 8 Kurse, 3 Skips | identische Replay-Ausgabe inkl. Datum und ursprünglichem Zahngold-Label |
| Neue Fixture, originales H2-Fenster, redigierte Vollseite | jeweils exakter Logfehler | je 9 Kurse, 3 Ag-Skips, `2026-12-17T00:00:00+00:00`; Einzelwerte und Varianten geprüft |
| Gemischtes Schema ohne Zahngoldbetrag | falsche 103,95 EUR/g akzeptiert | Parse-Fehler |
| Paarweise Betragstausche Oktober / Dezember | 55 akzeptiert / 66 abgewiesen¹ | 55/55 und 66/66 abgewiesen |
| Paarweiser Tausch der Labels Oktober / Dezember | 55 bzw. 66 abgewiesen¹ | 55/55 und 66/66 abgewiesen |
| Weitere Negativfälle Oktober / Dezember | 8/17 bzw. 17/17 abgewiesen¹ | jeweils 17/17 abgewiesen |

¹ Die Altfassung lehnte die Dezember-Liste schon ohne Mutation ab; das ist kein Nachweis funktionierender Einzelguards. Nachher blieb die Ausgabe bei zusätzlichen Verkaufsblöcken vor und nach dem Fenster unverändert. Der ursprüngliche `loop.py` ist im Arbeitsbaum grün. Keine Cargo-/Workspace-, DB-, Service-, Deploy- oder Commit-Aktion, kein Nachweis über den Produktivstand. Unabhängige Prüfung durch den Owner bleibt ausstehend.
