# PUR v6 — begrenzte unabhängige Arbeitsbaum-Prüfung, 18.12.2026

## Ergebnis und Reichweite

**BESTANDEN im geprüften Source-/Capture-/Modellumfang: 0 konkrete Spec-Abweichungen, 0 konkrete Standards-Befunde. Keine Produktions- oder Shipping-Freigabe.**

Die benannten Arbeitsbaum-Bytes ergänzen `pur-bonn-20261217-v6` als genau ein weiteres vollständiges Legacy-Bild. Die tatsächlich gesicherte PUBLIC-Erfassung `target/pur-preimage-20261218-0130/capture.json` passt vollständig zu diesem Bild. Gegenüber dem gesicherten v5-Capture ändern sich ausschließlich **98 Hannover-Zeitfelder**; kein Intervall, keine pauschale Erlaubnis neuerer Zeiten und kein Teilbild wird zugelassen.

**Nicht nachgewiesen:** ausgeführtes Rust-/Ingestion-Verhalten, ein tatsächlicher Cutover oder die vollständige Erhaltung der 65 im Capture nicht einzeln enthaltenen Bonner Altpreiszeilen. Ein eingefrorenes vollständiges PUBLIC-Before-Backup und dessen spätere Prüfung bleiben ein separates Gate. Auch ein späterer Ist-Stand wird durch diese Prüfung nicht erfasst oder eingefroren.

Geprüft wurde auf `main`, `HEAD = Basis = f7ebbb9e851e77e013e1dde32374da728826bb9c`, mit `git diff f7ebbb9e -- <vier Dateien>`. `git log f7ebbb9e..HEAD --oneline` war leer. Ein Drei-Punkt-Diff gegen HEAD wäre hier leer und würde die beauftragten **uncommitteten** Änderungen verfehlen. Andere vorhandene Arbeitsbaumänderungen wurden nicht bewertet oder verändert.

## Fixierte Dateien und SHA-256

Alle vier vollständigen Hashes stimmen mit den beauftragten Präfixen überein und waren nach den eigenen Prüfungen unverändert.

| Geprüfte Arbeitsbaum-Datei | SHA-256 der Dateibytes |
|---|---|
| `crates/store/src/public/pur_bonn.rs` | `bdb12b3bed822989e499ac80c1dff5ad5b355ee74f5e814bf1ae3d510c55302b` |
| `crates/ingestion/src/traders/pur_bonn_tests.rs` | `23a5a4803186eba4ab73471b29ae44a42e69ec23bd44d3228b3943c6acc5e6d8` |
| `scripts/verify-pur-bonn-cutover.py` | `6558e80375a8f326ee8b0107a7f0aa05bb1cfd1e2d1684b43296136cd9bfd7fb` |
| `scripts/test_verify_pur_bonn_cutover.py` | `cd71e4e4061a48aea5efd74121acd57310759a9a6179bf871bfb2ab9b534c9ba` |

Die gesicherten vier v5-Sourcekopien unter `target/review-pur-v5-20261218-0130/worktree__*` wurden selbst nachgehasht und stimmen mit der v5-Prüfung überein (`15df15e6…`, `0b507f54…`, `cb187482…`, `3a874bcd…`). Sie bilden den zusätzlichen direkten v5→v6-Vergleich, nicht lediglich eine Schlussfolgerung aus dem alten Bericht.

| Primäre Belege | SHA-256 |
|---|---|
| `target/pur-preimage-20261210-0001/capture.json` — v5 | `c68ce8673b7a5370cc7bfe985be096f35a05bed7116626e7684e55278e9dc9b8` |
| `target/pur-preimage-20261218-0130/capture.json` — v6 | `aead4efaa8cfe42b4ef5d5730e82db96b773fe9dd5b90b8946b62ebf01c81c22` |
| `research/pur-v5-independent-review-20261218.md` | `f81940cb2803bc7c7317f2d8ca809da5209d017630e316f8e11511a7f6adbed1` |

## Capture-Abgleich: neu ausgeführt, nicht nur alte Bewertung übernommen

Eigener rekursiver Vergleich beider vollständigen JSON-Dateien, mit Ausschluss doppelter Schlüssel, Prüfung von Schlüsselmengen, Listenlängen/-reihenfolge, NULLs, numerischen Typen und binären f64-Werten:

| Hannover 1096: Feldänderung | Anzahl | Alter → neuer Wert |
|---|---:|---|
| `current[*].observed_at` | 25 | v5 → v6 |
| `current[*].ingested_at` | 25 | v5 → v6 |
| `acceptances[*].observed_at` | 24 | v5 → v6 |
| `acceptances[*].updated_at` | 24 | v5 → v6 |
| **Summe** | **98** | |

- **v5:** `2026-12-09T21:25:51.358612688+00:00`
- **v6:** `2026-12-17T23:22:39.930298563+00:00`

Alle anderen erfassten Branch-Felder einschließlich IDs, Slugs, Preise, Varianten, Materialzuordnung, Pointer und deren `updated_at`, Publikationsdaten, Notes, Metadaten, Annahmen, Counts und `history_by_source` sind unverändert. Insbesondere bleibt Hannover `pointer_updated_at = 2026-12-05T20:37:19.279892432+00:00`; Bonn ist vollständig gleich.

| Standort | Current-Preise | Alle Preise | Annahmen | Article-Owner / -Snapshots |
|---|---:|---:|---:|---:|
| Hannover / 1096 | 25 | 25 | 24 | 0 / 0 |
| Bonn / 1438 | 26 | 91 | 20 | 0 / 0 |

Auch Query, `columns` einschließlich Typen/Defaults/PK-Metadaten und `user_version = 19` stimmen überein. Das ist **kein** vollständiger DDL-/Trigger-/Indexvergleich.

Die Capture-Hülle ändert sich an sechs weiteren skalaren Stellen: ID, Start-/Snapshot-/Endzeit sowie zweimal der Sourcehash von `pur_bonn.rs`. Insgesamt sind es **104 skalare Änderungen**. Nur diese 104 Werte zurückzusetzen reproduziert die **gesamte v5-Datei byteidentisch**. Der im v6-Capture protokollierte Store-Hash `15df15e6…` ist korrekt der frühere v5-Arbeitsbaum, nicht der hier geprüfte neue v6-Sourcehash.

Das v6-Capture dokumentiert Snapshot-Uhrmarke `2026-12-18T01:32:31.037159+00:00`, `mode=ro`, `query_only_readback=1` und eine explizite Lesetransaktion; die Sourcehash-Maps vor/nach sind gleich. Das sind hier gelesene historische Metadaten, **kein neuer DB-Zugriff und keine unabhängige Bestätigung der damaligen DB-Ausführung**.

## Spec

### Vollständiger exakter Match und Parität

**Kein konkreter Befund.** Store `crates/store/src/public/pur_bonn.rs:25–26,338–377,640–655` wählt v6 ausschließlich über

```rust
before == expected_legacy(&legacy, REVIEWED_V6_AT)
```

und danach unverändert v5 bis v1; alle übrigen nichtleeren Legacy-Bilder enden weiter in `unreviewed or partial PUR legacy population`. `scripts/verify-pur-bonn-cutover.py:30–37,454–463` verwendet denselben Manifestnamen und Timestamp, verlangt aber zusätzlich das vollständige identische Ledger-Preimage und den identischen Scope des eingefrorenen Before-Backups. Die unterschiedlichen Aufgaben von Store und Postrollout-Verifier bleiben erhalten; ein Fresh-Manifest ist weiterhin **keine** Verifier-Freigabe für einen Produktionscutover.

Das vollständige normalisierte Capture — **51 Preis-/Pointerbilder + 44 Annahmebilder = 1.729 Zeilenfelder; mit Scope-Counts/IDs 1.737 skalare Felder** — stimmt sowohl mit dem tatsächlichen Python-`expected_legacy(V6)` als auch einer eigenen Transkription der Rust-Source-Konstruktoren überein. Diese vollständige Konstruktionsparität wurde für **alle sechs Versionen** geprüft. Die Rust-Transkription benutzt die Rust-Tupel einschließlich ihrer exakten Dezimal-f64-Strings und Notes, nicht die Python-Mappingtabelle. **Sie ist kein ausgeführtes Rust.**

Die v5-Feststellung „neuer Timestamp nicht zugelassen“ bleibt für die damals fixierten Bytes richtig: Die heutigen v6-Capturedaten passen weiterhin zu keinem der fünf eingefrorenen v5-Bilder und zu keinem der vier Basisbilder. Erst der jetzt geprüfte additive v6-Zweig lässt genau dieses Bild zu. Der Manifestname bezeichnet den Refresh am **17.12.**, nicht das Capture-/Cutover-Datum 18.12.; v5 bleibt entsprechend `pur-bonn-20261209-v5`.

### Bestehende Guards und Historien-Schreibregeln unverändert

**Kein konkreter Befund.** Nach Entfernung nur der drei additiven v6-Produktionsblöcke — Konstante, exakter Dispatch-Zweig, Evidenzkommentar — ist der Rust-Teil vor `#[cfg(test)]` **byteidentisch zur gesicherten v5-Source**. Nach zusätzlicher Entfernung der drei v5-Blöcke ist er **byteidentisch zur Basis**. Python ist nach Entfernung allein des jeweiligen Dictionary-Eintrags ebenfalls byteidentisch zu v5 bzw. Basis.

| Rückführungsnachweis | SHA-256 |
|---|---|
| Rust-Produktionsanteil ohne v6 = v5 | `bfb3c28071cd6afcd296a408087eb5bb8a55569be72cfaaeb7d7ad4914aca570` |
| Rust-Produktionsanteil ohne v5/v6 = Basis | `eeb7bb8a0805eae0f61e706695fa584ee9824d2ce6491301fb032f40cd93c849` |
| Python ohne v6 = v5 | `cb187482c4c1ad6482696aae28a281ecc5bf2ab4f8584cf7273f64f83a4c0904` |
| Python ohne v5/v6 = Basis | `9997eded77f63b0d4f61a316ba5d5d1a1000ffbb000ff882baebe4fe31de27c9` |

Damit bleiben insbesondere Generic-Write-Schutz, R1/R2-Acceptance-Guards, Batchvalidierung, Chronologie, Foreign-Owner-Prüfung, Fresh-/Replay-Pfade, Postcondition und Transaktionsablauf unverändert.

Zur Historie konkret (`pur_bonn.rs:505–543,657–700,743–802`): Beim Erstcutover verhindert `!first` die Refresh-/Dedupe-Übernahme bestehender Preis-IDs; alle 25 Bonn-Beobachtungen werden neu angehängt. Historische `prices` werden weder gelöscht noch für den Erstcutover aktualisiert. Spätere Refreshes dürfen nur die vom Vertrag geschaffenen gemappten Beobachtungen aktualisieren; die zwei alten behaltenen Pointer bleiben außerhalb der gemappten Neupreise. Die geänderten Tests behaupten Historienerhaltung ausdrücklich, wurden hier aber nicht als Rust-/DB-Tests ausgeführt.

**Evidenzgrenze, kein neuer Diff-Defekt:** `population`/`expected_legacy` schützen aktuelle vollständige Zeilen, Annahmen und Counts; die **65 nicht aktuellen Bonner Altpreiszeilen sind dort nicht einzeln gepinnt**. Gleiche Counts und `history_by_source`-Aggregate beweisen nicht deren unveränderte Inhalte. Der unveränderte Python-Verifier fordert deshalb ein echtes Before-Backup und vergleicht **alle 116 Originalzeilen nach ID und vollständigem Inhalt**, auch bei Löschung/Owner-Wechsel (`verify-pur-bonn-cutover.py:425–439,477–486,546–563`). Dieser zusätzliche Lauf wurde nicht durchgeführt. Der v6-Kommentar `pur_bonn.rs:887–894` beschreibt diese Grenze richtig.

### Abweichende Misch-/Folgepopulationen bleiben abgewiesen

**BESTANDEN im Modell und in den extrahierten reinen Python-Gates; kein SQL-/Rust-Laufzeitnachweis.** Gegen sämtliche sechs exakten Bilder wurden geprüft:

| Negative Fälle | Anzahl |
|---|---:|
| Jede einzelne skalare Mutation, f64 jeweils nächster darstellbarer Wert | 1.737 |
| Jedes entfernte Objektfeld | 1.743 |
| Ein unbekanntes zusätzliches Feld je Objekt | 98 |
| Listenverkürzung, Duplikat oder Umkehrung | 12 |
| Jedes der 98 v6-Zeitfelder einzeln mit jeder der fünf älteren Versionen gemischt | 490 |
| Nur Preise bzw. nur Annahmen auf eine der fünf älteren Versionen zurückgesetzt | 10 |
| Ganze Hannover-Population auf unbekannten Timestamp gesetzt | 5 |
| **Summe** | **4.095** |

Die fünf ganzen unbekannten Populationen sind v6 **−1 ns**, **+1 ns**, die nächste Sekunde, ein hypothetischer Folge-Refresh `2026-12-18T05:22:39.930298563+00:00` und dieselbe Zeit mit abweichender `Z`-Schreibweise. Alle passen zu keinem bekannten vollständigen Bild. Die ±1-ns-Abstände werden als exakt 1 erkannt; zeitliche Gleichheit durch UTC-Normalisierung allein macht das rohe Legacy-Bild nicht identisch. Ganze Rücksetzungen auf eine bekannte alte Version bleiben dagegen ausdrücklich erlaubt und wählen deren eigenes Manifest.

Zusätzlich wurden die **vier unveränderten reinen Preimage-Prüfstatements direkt aus dem AST von `verify_snapshot`** ausgeführt: Manifestzugehörigkeit, JSON-Preimage, vollständiger Expected-Match und Before-Scope-Match. Alle 4.095 negativen Fälle ergeben dort `legacy_preimage_mismatch`; ein abweichender Before-Scope ergibt `before_database_preimage_mismatch`, falsche Datumsnamen/Fresh ergeben `legacy_manifest_required`. Der gesamte `verify_snapshot`-Ablauf wurde **nicht** ausgeführt.

**Folgepopulationen nach einem bereits protokollierten Cutover sind davon zu unterscheiden:** Store `:626–637` fordert weiterhin den identischen gespeicherten Postzustand, eine ältere Batchzeit wird abgewiesen und ein gleicher Zeitpunkt ist nur mit identischem Fingerprint inert erlaubt. Externe Änderungen werden vor einem Folgeschreiben abgewiesen; vollständige neue Batches auf einem unveränderten Vertragszustand bleiben wie zuvor erlaubt. Auch der Python-Verifier prüft unverändert `current_state_json` (`:471–473`). Das ist Source-Evidenz, nicht ein neuer Restart-/DB-Lauftest.

### Testquellen: erweitert, Schutztests nicht entfernt

- **Store:** 25 Tests (Basis 21, v5 23). Alle neun ausdrücklich mit R1/R2 benannten Blöcke und alle anderen alten Testblöcke unverändert, außer dem gezielt erweiterten gemeinsamen Versionsloop `:1186–1315`. Neue v6-Blöcke `:2203–2235` und `:2621–2653`: exaktes Manifest/Preimage, alle Originalpreise unverändert, gemischte Felder und Halbpopulationen, ±1 ns/unbekannte Sekunde, Preis-/Annahme-/Pointeränderungen, Historienlöschung und Bonn-Zeitänderung; bei Fehler jeweils unveränderter Gesamtzustand.
- **Ingestion:** weiterhin 11 Tests; allein `:812–909` erweitert den Refreshloop auf v3/v4/v5/v6 × vollständig/mixed/−1 ns/+1 ns. Erfolg prüft Manifest und unveränderte Originalpreise; Fehler unveränderten Zustand. Alle zehn anderen Tests bytegleich.
- **Python:** 42 Testmethoden (Basis 38, v5 40). Alle alten Methoden bytegleich; zwei neue v6-Methoden `:341–374` für Erfolg einschließlich 116 Originalzeilen und vier negative Preimages.

Diese Zahlen sind ein nachgeprüftes **Source-Inventar**, kein Ergebnis von 25/11/42 ausgeführten Repository-Tests.

## Standards

**0 konkrete Befunde.** Relevante dokumentierte Konventionen sind u. a. `README.md:8–9,41–48,108–121` (englische Codebezeichner, domänenbezogene Aufteilung, Beobachtungshistorie/Forward-only-Current) und `docs/adding-a-trader-handler.md:3,15–20,32–36` (keine spekulativen Helfer, explizite Zuordnung/Varianten/Provenienz). Der Diff bleibt im vorhandenen Muster einzelner benannter exakter Capture-Versionen; keine neue Mapping-/Parser- oder Zeitintervall-Abstraktion. Kein belastbarer wesentlicher zusätzlicher Fowler-Smell im begrenzten Diff gefunden. Explizite versionsspezifische Positiv-/Negativtests sind hier kein ausreichender Grund für einen Refactor.

Keine gesonderte `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING*` oder `CODING_STANDARDS*` gefunden. `git diff --check f7ebbb9e -- <vier Dateien>`: **Exit 0**. Der Skill-Hinweis `docs/agents/issue-tracker.md` fehlt ebenfalls; für zukünftige trackerbasierte Reviews wäre `/setup-matt-pocock-skills` auszuführen. Für diese Offline-Prüfung dient der konkrete Nutzerauftrag mit den lokalen Capture-/v5-Belegen als Spec; kein Trackerzugriff war nötig.

Standards und Spec wurden durch **denselben unabhängigen Reviewer** bewertet. Zwei angefragte Unterprüfer wurden vom Harness mit `Subagent depth limit reached (1)` nicht gestartet; keine Zwei-Reviewer-Unabhängigkeit wird behauptet.

## Tatsächlich ausgeführt und Artefakte

```text
python3 -B target/review-pur-v6-20261218/review_check.py
12 Prüfgruppen, 0 Fehler, 0 Fehlschläge — BESTANDEN
4.095 negative Modell-/reine Python-Gate-Fälle abgewiesen
Sources unchanged: true
SQLite connection attempts: []
```

Aus der vorhandenen Python-Suite wurde nur `test_manifest_full_rows_match_rust_contract` direkt **ohne `setUp` und ohne DB-Fixture** ausgeführt. Der Prüfprozess verbietet `sqlite3.connect` zusätzlich über einen Audit-Hook. Keine vollständige Python-Verifier-Suite, kein Cargo, keine kompilierten Rust-/Integrationstests, keine DB-Abfrage oder -Erzeugung, kein Netzwerk, kein Service-/Schedulerzugriff, kein Commit und keine Shipping-Dateiänderung.

Unter `target/review-pur-v6-20261218/` liegen eingefrorene Arbeitsbaum-/Basis-/v5-Sourcekopien, beide Capture-Dateien, die v5-Berichtskopie, Diff, Prüfprogramm, Log und maschinenlesbares Ergebnis. Nur dieser Ordner und dieser Bericht wurden geschrieben.

| Eigene Prüfartefakte | SHA-256 |
|---|---|
| `review_check.py` | `48070120cd86904ec2ccf8f5d6c92a1094823b68d5fe84509e88943cf7faca1f` |
| `summary.json` | `b5929f89f0ce9d62ab9002e8b12ebe608f5b12715e17eb4b29f87c388833f4d8` |
| `python-checks.log` | `e1e71b1fae8093b672ef70fd8c84b77d847debbabe1e910630299625562177cc` |
| `reviewed.diff` | `edec1cf0b21be09b35857dba8dc588152bd48f5b0b6473fdabef2aa8271d8e4a` |

Nur ergänzend als historische Texte/Sidecars gelesen, nicht als Ersatz für den eigenen Capture-Vergleich oder eine neue Live-Prüfung:

| Ergänzender Beleg | SHA-256 |
|---|---|
| `research/pur-preimage-20261218-0130-independent.md` | `64265674746490fbfd92c19e8c51b812bf379fb9bb5a3c6455843dc4cc038ace` |
| `target/pur-preimage-20261218-0130/owner-comparison.json` | `59c25e26f1c1cf9166081d0cdb6650c063bc3f9e7643cf9e33cfa120c3a18aed` |
| `target/pur-preimage-20261218-0130/owner-foreign-sources.json` | `af5e3f3c3b19c953fd4deea9e58c9d4ea522d0e3ba50f3dca6283fab194ee4ec` |

**Zusammenfassung nach Achsen:** Standards 0 Befunde; Spec 0 konkrete Abweichungen. Offen bleiben ausdrücklich Laufzeitnachweise und vollständige Produktionshistorien-/Frischeevidenz; dieser Bericht autorisiert weder Rollout noch Daten-Cutover.
