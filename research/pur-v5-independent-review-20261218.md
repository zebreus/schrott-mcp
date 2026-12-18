# PUR v5 — begrenzte unabhängige Source-Prüfung, 18. Dezember 2026

## Ergebnis

**BESTANDEN im geprüften Source-/Capture-Umfang; keine aktuelle Produktionsfreigabe.**
Der lokale Diff ergänzt genau ein vollständiges historisches Preimage unter
`pur-bonn-20261209-v5`. Keine Lockerung auf Zeitintervalle, beliebige neuere
Zeitstempel oder Teilpopulationen gefunden. **0 konkrete Standards-Befunde,
0 konkrete Spec-Abweichungen** in den vier beauftragten Dateien.

**FEHLEND in dieser unabhängigen Prüfung:** ausgeführte Rust-/Integrationstests
und ein aktuelles, neu owner-geprüftes, vollständig passendes Produktionspreimage.
Der im Auftrag gemeldete Hannover-Stand
`2026-12-17T23:22:39.930298563+00:00` passt weder zu v4 noch zu v5 und bleibt
abgewiesen. Dieser Zeitstempel wurde hier **nicht neu live gelesen**.

Basis: `git diff HEAD --` ausschließlich für die unten genannten vier Dateien,
`HEAD=f7ebbb9e851e77e013e1dde32374da728826bb9c` auf `main`.
Andere vorhandene Änderungen wurden nicht bewertet oder verändert.

## Fixierte Source-Bytes

SHA-256 der tatsächlich geprüften lokalen Dateien:

| Datei | SHA-256 |
|---|---|
| `crates/store/src/public/pur_bonn.rs` | `15df15e61deef81f8bc7f86d6e7469133f4f6856b741137b75750a5d93729022` |
| `crates/ingestion/src/traders/pur_bonn_tests.rs` | `0b507f54ae3e57f2787963daa40e1b7a0b40ee1933c884afe28ddd7f70f4f01d` |
| `scripts/verify-pur-bonn-cutover.py` | `cb187482c4c1ad6482696aae28a281ecc5bf2ab4f8584cf7273f64f83a4c0904` |
| `scripts/test_verify_pur_bonn_cutover.py` | `3a874bcdab80493fef06c34bd5b9b2f0cb3c50be06b7beb3346771622b8d5f1f` |

Alle vier Hashes waren nach den eigenen Prüfungen unverändert.
Gesicherter Diff: SHA-256
`185804295e274c40b61638f5f33678fcc49312ec5994cbef0a24da35898ebc52`.
Lokale und HEAD-Sourcekopien, Diff, Prüfprogramm, Log und maschinenlesbares
Ergebnis liegen ausschließlich in `target/review-pur-v5-20261218-0130/`.

## Capture-Beleg: exakt 98 Felder, sonst gleiche PUBLIC-Daten

| Artefakt | Byte-SHA-256 |
|---|---|
| `target/pur-preimage-20261209-1717/capture.json` | `0acd669c27e61233f1d8aeb4c338a1eb404feeef5923f671e422bd42a3d74b00` |
| `target/pur-preimage-20261210-0001/capture.json` | `c68ce8673b7a5370cc7bfe985be096f35a05bed7116626e7684e55278e9dc9b8` |
| `target/pur-preimage-20261210-0001/owner-comparison.json` | `55917eb6482f313ae0948f35191b79f9c9cd96ffc76d2d9e30ac1940d0e29288` |

**BESTANDEN:** eigener rekursiver, typstrenger Vergleich beider Captures,
nicht lediglich Vertrauen auf `owner_review: pass`.
Genau folgende Hannover-Felder (Trader 1096) wechseln von
`2026-12-09T15:22:55.445469146+00:00` auf
`2026-12-09T21:25:51.358612688+00:00`:

| Felder | Anzahl |
|---|---:|
| aktuelle Preiszeilen: `observed_at` | 25 |
| aktuelle Preiszeilen: `ingested_at` | 25 |
| Annahmen: `observed_at` | 24 |
| Annahmen: `updated_at` | 24 |
| **Summe** | **98** |

Sämtliche übrigen Branch-Felder einschließlich IDs, Slugs, Zeilenreihenfolge,
Pointer, Preise und exakter f64-Werte, Metadaten, Annahmen, Counts und
`history_by_source` sind gleich; ebenso `columns`, `user_version=19`,
Query und unveränderliche Capture-Rahmendaten. Hannover: 25 aktuelle/25 gesamte
Preise und 24 Annahmen; Bonn: 26 aktuelle/91 gesamte Preise und 20 Annahmen.

Die **Capture-Hülle selbst ist nicht byteidentisch**: Capture-ID, Start-,
Snapshot- und Endzeit sowie in beiden Sourcehash-Maps der Eintrag für
`crates/store/src/public/pur_bonn.rs` unterscheiden sich. Der dort beim v5-Capture
festgehaltene Stand entspricht HEAD (`e9fc6a5bb1e427312b4bd5a2851d66db5f2a6e4f75f566402100e26e75b06df1`),
nicht dem lokalen v5-Diff. Diese Metadaten sind nicht Teil der Behauptung
„alle übrigen PUBLIC-Daten gleich“.
Alle Angaben in `owner-comparison.json` stimmen mit der unabhängigen Prüfung
überein. Das v5-Capture dokumentiert Snapshot
`2026-12-10T00:02:27.983952+00:00`, `mode=ro`, `query_only_readback=1`
und explizite Lesetransaktion; hier wurde kein neuer DB-Zugriff ausgeführt.

## Spec

**BESTANDEN: vollständiger exakter Match und Versionsname.**
`crates/store/src/public/pur_bonn.rs:337–376,639–653` ergänzt v5 ausschließlich
über `before == expected_legacy(&legacy, REVIEWED_V5_AT)`, danach greifen weiter
v4 bis v1 und zuletzt der Fehler für unreviewte/partielle Populationen.
Konstante und Kommentar stehen in Zeile 25 bzw. 874–882.
Das Manifest bleibt ausdrücklich `pur-bonn-20261209-v5`, obwohl Capture und
Test-Cutover nach Mitternacht liegen.

Das vollständige normalisierte Capture stimmt sowohl mit dem tatsächlichen
Python-`expected_legacy` als auch einer unabhängig transkribierten
Rust-Source-Modellierung überein: **51 vollständige Preis-/Pointerbilder,
44 vollständige Annahmebilder und alle modellierten Scope-Counts,
insgesamt 1.737 skalare Felder**. Vergleich jeweils inklusive Nulls,
numerischer Typen und f64-Bitmuster. Die Modellierung ist ausdrücklich
**kein ausgeführtes Rust**. Dieselbe vollständige Python/Source-Modell-Parität
wurde für alle fünf Versionen geprüft, nicht nur für die kompakten Preiswerte.

**BESTANDEN: alte Verträge unverändert.**
Nach Entfernung genau der drei additiven v5-Produktionsblöcke
(Konstante, exakter Dispatch-Zweig, Evidenzkommentar) ist der Rust-Teil vor
`#[cfg(test)]` **byteidentisch zu HEAD**:
SHA-256 `eeb7bb8a0805eae0f61e706695fa584ee9824d2ce6491301fb032f40cd93c849`.
Python ist nach Entfernung allein des v5-Dictionary-Eintrags ebenfalls
byteidentisch zu HEAD:
`9997eded77f63b0d4f61a316ba5d5d1a1000ffbb000ff882baebe4fe31de27c9`.
Damit bleiben insbesondere v1–v4, Fresh-/Replay-Pfade, vollständige
Vergleichshelfer und R1/R2-Guard-Implementierung unverändert.
Alle neun ausdrücklich mit R1/R2 benannten Store-Testblöcke sind unverändert.
Auch die übrigen alten Testblöcke bleiben erhalten; nur der gemeinsame
Store-Versionsloop und der Ingestion-Refreshloop werden gezielt erweitert.
Alle 38 alten Python-Testmethoden sind byteidentisch, zwei kommen hinzu.

**BESTANDEN im Modell-/Python-Umfang: mixed/unbekannt/±1 ns fail closed.**
Eigene negative Prüfungen gegen sämtliche fünf bekannten Bilder:

- 1.737 Einzelwertmutationen, darunter nächste darstellbare f64-Werte;
- 1.743 entfernte Felder, 98 zusätzliche Felder, 12 Listenform-/Ordnungsänderungen;
- jede der 98 v5-Zeitstellen einzeln mit v4 gemischt;
- ganze Hannover-Population jeweils bei −1 ns, +1 ns, unbekannter Sekunde,
  gemeldetem aktuellem Zeitstempel und gleicher Zeit mit abweichender `Z`-Schreibweise;
- zwei halb gemischte Populationen (nur Preise bzw. nur Annahmen auf v4).

**3.695 negative Modellfälle insgesamt**, jeweils in Python und dem
Rust-Source-Modell abgewiesen. Nanosekundenabstände werden als exakt 1 erkannt,
nicht auf Mikrosekunden gerundet.
Der tatsächliche Python-Verifier fordert in Zeile 453–462 sowohl ein bekanntes
Manifest als auch das vollständige identische Ledger-Preimage und den identischen
Before-DB-Scope; diese produktive Logik ist unverändert.

Die Testquellen enthalten die passenden Laufzeitfälle:
Store `:2165–2188,2574–2605` (v5-Erfolg, gemischte/benachbarte/unbekannte oder
anderweitig veränderte Preimages mit unverändertem Zustand bei Fehler);
Ingestion `:812–904` (v3/v4/v5 × vollständig/mixed/−1 ns/+1 ns);
Python-Testdatei `:308–339` (v5 nach Mitternacht und drei negative Preimages).
Das ist **Source-Nachweis**, kein hier ausgeführter Cargo-/SQLite-Test.

## Standards

Keine zusätzliche `AGENTS.md`-/CONTRIBUTING-/Standards-Datei im Repo gefunden.
Die Änderung folgt dem vorhandenen Muster einzelner benannter, exakter
Capture-Versionen. Kein belastbarer neuer Standardverstoß oder wesentlicher
heuristischer Code-Smell im begrenzten Diff gefunden; eine neue Abstraktion
für eine einzelne additive Whitelist-Version wäre nicht erforderlich.
`git diff --check HEAD -- <vier Dateien>`: **Exit 0**.

Spec und Standards wurden in dieser unabhängigen Prüfung durch denselben Reviewer
bewertet, nicht durch zwei zusätzliche Prüfer.

## Tatsächlich ausgeführt / ausdrücklich fehlend

Ausgeführt:

```text
python3 -B target/review-pur-v5-20261218-0130/review_check.py
12 Tests, 0 Fehler, 0 Fehlschläge — BESTANDEN
```

Diese zwölf Prüfgruppen enthalten die 3.695 Modell-Negativfälle und genau
die vorhandene `test_manifest_full_rows_match_rust_contract`-Methode,
direkt **ohne deren DB-erzeugendes `setUp`** aufgerufen.
Details: `target/review-pur-v5-20261218-0130/python-checks.log` und `summary.json`.

**Nicht ausgeführt:** Cargo, kompilierte Rust-Tests, die gesamte
Python-Verifier-Suite, Live- oder Backup-DB-Abfragen. Die Zahlen
**23 Store / 11 Ingestion / 40 Python** wurden als aktuelles Source-Testinventar
bestätigt; deren fokussierte Ausführung liegt beim Parent und wird hier nicht
als eigenes Laufresultat behauptet. Ebenso **keine Behauptung eines erneuten
vollständigen 975-Test-Laufs für diese lokalen Bytes**.

**Offene Evidenzgrenzen:** Die 65 älteren Bonn-Preiszeilen sind in diesen
Capture-Bildern nur durch Counts/History-Summaries vertreten. Ihre vollständige
Byte-/Felderhaltung wurde hier nicht an einem tatsächlichen eingefrorenen
Before-DB-Backup geprüft; keine synthetischen Werte werden als Produktionshistorie
ausgegeben.

Keine Shipping-Änderung, kein Commit, keine SQLite-Verbindung/DB-Schreiboperation,
keine Serviceaktion, kein Netzwerkzugriff und kein Zugriff auf private Daten.
Nur dieser Bericht und der freigegebene Review-Artefaktordner wurden geschrieben.
**Die erfolgreiche historische v5-Source-Prüfung autorisiert weder Rollout noch
aktuellen Daten-Cutover; der gemeldete heutige Stand ist von v1–v5 nicht abgedeckt.**
