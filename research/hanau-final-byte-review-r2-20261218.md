# Sommer Hanau – Folgeprüfung der Diagnose, 18.12.2026

**Status für die unten gehashten Bytes: Mapping bestätigt; die Aussage „kein Verkauf“ in Diagnose Z. 70 gilt nur eingeschränkt.** Die Diagnose blieb während R2 bytegleich. Handler, Fixture und Betreiber-Captures entsprechen den in [R1](hanau-final-byte-review-20261218.md) geprüften Bytes. Damit ist der zuvor offene Vergleich mit der Diagnose für diese Fassung abgeschlossen. Das ist keine allgemeine Parser- oder Produktionsfreigabe.

## Abgleich mit den Quellen

Die [Diagnose](hanau-handler-diagnose-20261218.md) (Z. 17–31, 71, 90–92) gibt die gespeicherte Ankaufsliste korrekt wieder. Beide Spalten in `preise.html:223–236,245–258` und die frühere Replay-Ausgabe stimmen überein: **9 Ankaufskurse, 3 Silber-Skips**, Quelldatum `2026-12-17T00:00:00+00:00` (Kalendertag des Stands 17.12., 12:18 Uhr). Schmelzware bleibt `gold` / `999` mit **101,95 EUR/g**, Handelsware ist separat `gold` / `999 Handelsware` mit **103,95 EUR/g**. `Zahngold` hat die leere Variante und **52,25 EUR/g**, ohne 20-g-Bedingung. Die 1-oz-Münze bleibt bei **3.270,00 EUR/Stk** nach bestehender Stückkonvention, nicht aufgrund einer wörtlichen Stückangabe. Für die drei Ag-Beträge fehlt die Bezugseinheit. `ankauf.html:178–181,195,282–284` bestätigt das Verfahren: Die 20 **Euro** sind eine Gebühr, weder Gewichtsgrenze noch Preiszeile. Die Diagnose trennt das frühere Fehlverhalten vom aktuellen Handler; die Oktober-Fixture bleibt bei 8 Kursen und 3 Skips.

## Zwei synthetische Grenzen – keine Beobachtungen auf den Betreiberseiten

- **Verkaufsspalte:** Der tatsächliche Verkaufsteil „Gute Anlagen“ liegt hinter der H2-Grenze „Service & Beratung“ (`preise.html:279,293–303`) und trägt keinen Kurs bei. Auch die Aussage zu zusätzlichen Verkaufsblöcken **vor und nach** dem Fenster (Diagnose Z. 97) stimmt. Als allgemeine Zusicherung ist „kein Verkauf“ (Z. 70) dagegen zu weit: In der früheren Probe `relocated-complete-column` stand die vollständige Betragsspalte **innerhalb** des Fensters in einer als `Verkaufspreise` bezeichneten Ersatzregion. Der Handler nahm sie an: 9/3, Münze **3.900 EUR/Stk**. Er bindet Folgeabsätze an den Elternknoten des Sechszeilers, prüft aber nicht die Verkaufskennzeichnung dieser Region (`sommer_hanau.rs:213–225`). **Kein falscher Verkaufskurs im Originalcapture.**
- **Rangfolge:** Diagnose Z. 72 beschreibt die Grenze korrekt. Bei unveränderter Menge verschiedener Beträge scheitert jede reine Permutation; rangtreue Ersetzungen sind nicht von neuen Kursen zu unterscheiden. Die Rangfolge ist keine Betreiberregel. In der früheren Probe änderte sich nur Zahngold: **52,54 EUR/g** wurde akzeptiert, **52,56 EUR/g** verwarf bei unverändertem 585er-Kurs von **52,55 EUR/g** die ganze Liste (`small-noncrossing-update` / `small-independent-update`; Handler Z. 149–172). **Im Original steht 52,25 EUR/g; dort gab es keinen Rangwechsel.**

## SHA-256 vor und nach R2

Jede Datei wurde zu Beginn und nach dem inhaltlichen Abgleich erneut gehasht. Der angegebene vollständige Wert gilt jeweils für **beide** Messungen.

| Datei | SHA-256 vorher = nachher |
|---|---|
| `research/hanau-handler-diagnose-20261218.md` | `6dd7fce2f4cbb52ff58eeb9aa5703848ebcbc8ac6072f1b9997d400aea377349` |
| `crates/ingestion/src/traders/handlers/sommer_hanau.rs` | `6f49b2cd262ffc81fbd17792c7921c435e6c72989c7f217a2261bba59696aa78` |
| `crates/ingestion/src/traders/handlers/fixtures/sommer-hanau-preise-20261217.html` | `d7c719f9c7d504ab6121b393dd0063c68be2ee944a8e577e78e2bd1793901e3a` |
| `target/hanau-handler-diagnose-20261218/preise.html` | `4bc696ddcdb816c2c42f0fb13e79f09f515c3bfee3dd6e315b13d9dd674ec80d` |
| `target/hanau-handler-diagnose-20261218/ankauf.html` | `1d8bc3c5b20c2e96b7c8dda6a8b1e7273957e47793a37607ae7eb697eb01ed8f` |
| `target/hanau-handler-diagnose-20261218/preisfenster.html` | `d1c903dfa90cbe68e92515e1adc95191a2f80b1b419f03ec9cf0b36122bf7a58` |
| `research/hanau-final-byte-review-20261218.md` (R1, unverändert) | `17bea4f8ab0ebe5e8656d1052c7911d0b0899bc5509001231ede413c30dec8d0` |

R2 war ein lesender Abgleich mit den Quellen und den gespeicherten [Replay-Ergebnissen](../target/review-hanau-final-20261218/extra-results.json), kein neuer Testlauf. Kein Cargo-, Netz-, Produktions-, Dienst-, DB- oder Git-Schreibzugriff. Einzige neue Datei: dieser Bericht.
