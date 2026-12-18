# Owner-Check-in: Review der f7-Verifier – 2026-12-18

## Einordnung und Ergebnis

**Keine Produktionsfreigabe.** Nach Vorgabe des Owners ist f7 wegen des aktuellen PUR-Preimage überholt; das aktuelle Preimage wurde in diesem Review nicht selbst gelesen oder bestätigt. Untersucht wurden ausschließlich die acht vorgefundenen, unversionierten f7-Verifier-, Erwartungs- und Testdateien, das zugehörige Probe-Manifest und dessen Quell-/Seedvorlagen. Kein Live-DB-Zugriff, kein produktiver Verifierlauf, kein Cargo, kein Deployment, kein Commit und keine Datenbankdatei geschrieben. Die synthetischen SQLite-Fixtures existierten nur im Arbeitsspeicher.

Die f7-Artefakte sind für ihren **historischen** Probe-Stand weitgehend konsistent: Commit, Tree, Manifest-Digest, die Scopes und die aus den Seedvorlagen berechenbaren Notiz-Hashes stimmen. Die synthetischen Tests liefern Vertrauen in viele Vergleichsbedingungen, beweisen aber weder den wirklichen Releasezustand noch die Herkunft der im Review nicht gelesenen Datenbank. Zwei relevante Lücken des Pending-Verifiers sind reproduzierbar: Eine formal gültig veränderte Erwartungsdatei wird ohne Inhalts-Digest akzeptiert, und inkonsistente `current_prices`-Verknüpfungen können bei angeblich 124 MSG-Preisen fälschlich grün bleiben. Dazu kommen zwei eindeutige Dokumentationsfehler.

## Findings und konkrete Nacharbeit

### 1. Bedingtes Falsch-Grün bei MSG-Current-Verknüpfungen

**Befund:** `scripts/verify-pending-corrections-f7ebbb9e.py:159-164,193-194` zählt die Resultatzeilen des Joins über `c.price_id` und prüft die Identität des **Price**-Datensatzes. Es vergleicht aber weder `c.trader_id/material_id/variant` mit `p.trader_id/material_id/variant` noch die Einzigartigkeit der referenzierten `p.id`. Die f7-Quellvorlage `target/predeploy-f7ebbb9e/src/crates/store/src/public/prices.rs:31-66` verlangt zwar einen eindeutigen Current-Schlüssel und einen existierenden Price-Fremdschlüssel, aber keinen zusammengesetzten Gleichheits-Fremdschlüssel für diese Attribute.

**Synthetische Reproduktion:** `target/review-f7-verifiers-20261218/test_f7_additional_memory.py` verwendet die einschlägigen PK-/FK-Bedingungen, nicht Produktionsdaten. Alle drei voneinander getrennten Mutationstests ergeben `ok: true` und `msg_managed_count: 124`, obwohl

- der Current-Schlüssel auf eine andere Material-/Variant-Kombination zeigt,
- zwei Current-Schlüssel auf denselben Price zeigen (nur **123 unterschiedliche Price-IDs** und damit ein fehlender Current-Preis), oder
- ein von MSG referenzierter Price einem anderen Trader gehört.

`PRAGMA foreign_key_check` bleibt bei den synthetischen Gegenbeispielen leer. Dies ist ein Nachweis einer Prüflücke **bei inkonsistenten Verknüpfungen**, keine Behauptung, dass solche Zeilen tatsächlich existieren. Die ohnehin ausdrücklich ausgeschlossene fachliche Source-to-Material-Zuordnung bleibt eine weitere Grenze.

**Nacharbeit für einen zukünftigen, neu gebundenen Verifier:** Current-/Price-Schlüssel auf Übereinstimmung prüfen, inkonsistente Verknüpfungen explizit als Fehler melden und eindeutige relevante Price-IDs/Identitäten zählen; die drei Gegenbeispiele und einen unveränderten Gut-Fall als Regressionstests übernehmen. Dabei die beabsichtigte Prüfung gegen die ausgewählte Soll-Inventarliste gesondert definieren.

### 2. Pending-Erwartungen sind nicht inhaltlich gepinnt

**Befund:** `scripts/verify-pending-corrections-f7ebbb9e.py:47-69` prüft Commit-, Tree- und Probe-Digest-Felder, die sieben Slugs und die Form der Fingerprints, aber **keinen SHA-256 der Erwartungsdatei selbst**. Der Probe-Digest ist dabei ein String in dieser Datei, kein Bindeglied, das die sieben Inhalte authentifiziert. Der lokale SHA-256 der vorgefundenen Datei ist `4ff4a217377b97a4a6566806a1e8ef4402be7783723e4070c1a457cb4265d296`; er ist im Pending-Verifier nicht hinterlegt. Delta- und Wave-E-Verifier dagegen vergleichen ihre Standard-Erwartungsdateien mit einem im jeweiligen Skript gepinnten Digest.

**Synthetische Reproduktion:** `test_pending_accepts_validly_formatted_mutated_seed_pin` ändert einen 16-stelligen Seed-Fingerprint bei unveränderten Metadaten; `load_seed_expectations()` akzeptiert ihn. Ein weiterer Test zeigt den vollständigen `verify()`-Pfad mit passend geänderten synthetischen Erwartungs- und Fixture-Werten: Ergebnis grün trotz Abweichung von den vorgefundenen f7-Erwartungsinhalten. Das belegt keine tatsächliche Manipulation dieser Dateien. Die neun ausgeführten Pending-Quellvorlagentests ersetzen die Notiz-Erwartungen für ihre Fixtures selbst und prüfen diese Integritätsbindung nicht.

**Nacharbeit:** Für den nächsten Kandidaten Datei-Digest an einer unabhängig geprüften Stelle im Verifier/Releasepaket binden und vor dem Parsen erzwingen; Form-/Scope-Mutation und inhaltliche Mutation mit gültigen Hexwerten inklusive End-to-End-Fail-closed testen. Der Digest ist eine Integritätsbindung an ein vertrauenswürdig fixiertes Skript, keine eigenständige kryptographische Signatur oder Deployment-Identitätsprüfung.

### 3. Falsche Herkunfts-/Umfangstexte

- `scripts/wave-e-f7ebbb9e-seed-expectations.json:21` nennt für das f7-Post-Seed-Rehearsal **2026-10-27**. Das tatsächlich referenzierte Manifest nennt `captured_utc` **2026-12-09T17:56:59.068886+00:00**, der f7-Commit selbst ist vom **2026-12-09T17:45:42Z**. Das Datumsfeld ist somit mindestens irreführend; die betreffende Stelle ist Freitext, kein Laufzeitvergleich.
- `scripts/verify-release-delta-f7ebbb9e.py:6-8` und `scripts/release-delta-f7ebbb9e-seed-expectations.json:94-95` sprechen von **11** Skalaren. Die tatsächliche `FIELDS`-Liste (`verify-release-delta-f7ebbb9e.py:25-28`) enthält **12** einschließlich `city`, entsprechend 72 × 12 = **864** Skalarprüfungen. Wave E hat dagegen tatsächlich 11 Felder.

**Nacharbeit:** Für zukünftige Artefakte Datum aus dem gebundenen Manifest ableiten und die Anzahl aus `FIELDS` erzeugen oder korrekt dokumentieren. Keine dieser Korrekturen wurde hier an den vorhandenen f7-Dateien vorgenommen.

## Nachgewiesene Bindungen und Scopes

| Gegenstand | Ergebnis |
| --- | --- |
| Repository-Commit / Tree | `f7ebbb9e851e77e013e1dde32374da728826bb9c` / `9377db583fb9c5a9f8a93652fcec5df061eca4c9`; passen zum Probe-Manifest, zu allen drei Erwartungsdateien, den Skriptkonstanten und `git`-Objektinformationen. HEAD zeigte denselben Commit; daraus folgt nichts über einen sauberen Arbeitsbaum oder einen laufenden Dienst. |
| Probe-Manifest | Tatsächlicher SHA-256 `b8eb1253cf3399749096f82555949ad7094d2f1a7780d511d45010c9271114c6`; übereinstimmend in den drei Skripten und Erwartungsdateien. |
| Release-Delta | Erwartungsdatei SHA-256 `9ea4018670afa3ae4e23d4091b7f6836203420bf5d6d3c966c918286b2e03e3d` entspricht dem Code-Pin. 72 eindeutige Erwartungs-Slugs = 72 `scope_slugs` = 72 `effective_delta.changed_rows` = 72 `target_rows_scope` im konkreten Manifest. Die Manifest-Änderungen sind 72-mal `notes`, einmal zusätzlich `description`; der Target- und Effektivscope müssen nicht generell identisch sein. |
| Query-Worker-Manifestdaten | Alle 72 Worker-Slugs stimmen mit dem Delta überein; für jede Zeile stimmen die dort vorhandenen 10 Werte `name`, `street`, `postcode`, `phone`, `website`, `website_status`, `status`, `lat`, `lon`, `dropoff_json` mit den Delta-Erwartungen überein. Das Manifest enthält für diese Prüfung nicht sämtliche übrigen Delta-Felder oder Seed-Hashes. |
| Wave E | Erwartungsdatei SHA-256 `41de7b38955d1a9504f02ebc9eda88c0d79774857fcc95b8244faec1221c61dc` und historisches Manifest SHA-256 `871453ff9f2b54e262a93212c83e42788b29a82a6e2b05b1876300d74768787f` entsprechen den Code-Pins. Die 60 eindeutigen Erwartungs-Slugs stimmen exakt mit den 60 Slugs des historischen Manifests überein; sein Selection-Digest-Feld ist `c1260bbc4c4ba1cc7c7f7e3e6fb09227a9a7ce9e935bbe75bb26dff533646f03`. Delta und Wave E überschneiden sich in einer Zeile (`nw-koln-reimann`). |
| Pending | Sieben eindeutige Seed-Zeilen: fünf Clear-Zeilen, Schrott24 und Gutzmann; kein Schnitt mit dem 72er Delta. MSG ist ein separater Preis-/Ingestion-Scope, keine der sieben Seed-Erwartungszeilen. Die Sollmengen in der Vorlage sind 19 Gutzmann- und 124 MSG-Upserts. |
| Quellvorlagen | Der f7-Pending-Verifier unterscheidet sich von `target/predeploy-f7ebbb9e/src/scripts/verify-pending-corrections.py` nur in den vier Release-/Datei-Pins. Delta und Wave E unterscheiden sich von den jeweiligen `*-316f7396.py`-Vorlagen nur in Release-/Datei-Pins; die beiden f7-Vertragstests nur in den Import-/Modulnamen. Die beschriebenen Prüflücken sind daher nicht als durch die f7-Pin-Ersetzung neu eingeführte Logik zu interpretieren. |

### Abgleich mit Seed-Quellvorlagen

- Alle **16** im Manifest benannten Codegen-JSONs wurden byteweise gegen deren im Manifest enthaltene SHA-256-Werte geprüft; sie enthalten **3.945** eindeutige Seed-Slugs. Das belegt Konsistenz mit den gebundenen Dateien, nicht unabhängig die Korrektheit des ursprünglich gemeldeten Builds.
- Alle Erwartungs-Slugs sind in den gebundenen Seed-Dateien vorhanden. Für **72/72** Delta-, **60/60** Wave-E- und **7/7** Pending-Einträge stimmen die erwarteten Notiz-SHA-256-Werte mit den Codegen-Notizen überein (ein Delta-/Wave-E-Slug überschneidet sich).
- `check_delta_seed_hashes.py` berechnet die 64-Bit-Seed-Fingerprints anhand von `seed_traders.rs::payload_hash` und den 72 Delta-Sollwerten unabhängig in Python nach: **72/72 identisch**. Der Fingerprint ist der gespeicherte `DefaultHasher`-Wert, keine kryptographische Signatur und kein Beweis, dass eine Datenbank/Deployment jemals diesen Wert hatte.
- Für Wave E und Pending fehlen Teile der effektiven Werte in den jeweiligen Erwartungsdateien. Unter der ausdrücklich nur hypothetischen Annahme „Seedwert oder Default statt erhaltener Anreicherung“ stimmen **53/60** bzw. **5/7** Fingerprints. Die sieben bzw. zwei übrigen sind **offen, nicht als Defekte bewiesen**: `seed_traders.rs:320-377,411-477` erlaubt erhaltene Anreicherung und Schreibvarianten. Die konkreten Slugs stehen in `target/review-f7-verifiers-20261218/seed-hash-recomputation.json`. Eine Auflösung würde Zugriff auf weitere belegte effektive Rehearsalwerte erfordern; den gab es hier nicht.
- Rein textuelle Unterschiede zwischen Seed- und Effektiv-Skalarwerten betreffen im Abgleich nur leeren Seed-`website_status` gegenüber einem nichtleeren Effektivwert: 44 Delta- und 21 Wave-E-Vergleiche. Blank als solcher bedeutet laut Quelllogik nicht, dass der effektive Status ebenfalls leer sein muss.

## Synthetische Ausführung und Grenzen

Die Ergebnisse und reproduzierbaren Hilfsskripte liegen unter `target/review-f7-verifiers-20261218/`:

1. `PYTHONDONTWRITEBYTECODE=1 python3 target/review-f7-verifiers-20261218/run_memory_contracts.py` — **24 entdeckt, 23 bestanden, 1 ausdrücklich übersprungen** (`memory-contracts.log`). Enthält die beiden vorhandenen f7-Vertragstests und die Pending-Quellvorlagentests mit auf den f7-Verifier umgebundenem Modul. Die unmodifizierten Tests wurden über einen Adapter auf isolierte Shared-`:memory:`-SQLite-Datenbanken und virtuelle Bytevergleiche umgeleitet. Darin enthalten: Mutation aller **864** Delta- und **660** Wave-E-Skalarwerte, beispielhafte Notiz-/Fingerprint-/Geo-/Service-Mutationen, fehlende/doppelte Zeilen und die Pending-Step-/Fetch-/MSG-Verträge. Die Service-Mutation deckt nicht einzeln alle drei Servicefelder ab.
2. Die eine Wave-E-Prüfung der **realen Dateisystem-Read-only-Semantik bei vorhandener Datenbank** wurde übersprungen, weil die In-Memory-Adaption sie nicht belegen kann. Die In-Memory-`query_only`-Prüfung ist kein Ersatz für Dateisystem-`mode=ro`.
3. `PYTHONDONTWRITEBYTECODE=1 python3 target/review-f7-verifiers-20261218/test_f7_additional_memory.py` — **7 bestanden** (`additional-memory-tests.log`). Hier dokumentieren einige grüne Tests gerade die oben beschriebenen **negativen Gegenbeispiele**. Zusätzlich wurde für alle drei echten `connect()`-Funktionen nur der fehlende Dateipfad mit `mode=ro` getestet: Er wird abgewiesen und nicht erzeugt. Eine vorhandene Dateidatenbank wurde nicht geöffnet.
4. `check_artifact_bindings.py` und `check_delta_seed_hashes.py` erzeugten `artifact-bindings.json` und `seed-hash-recomputation.json`; beide liefen mit Exit 0. Die 8 vorgefundenen f7-Dateien waren vor und nach den Tests anhand ihrer SHA-256-Werte unverändert und bleiben unversioniert.

Die Tests erzeugen ihre Daten aus Erwartungen bzw. synthetischen Werten; sie verifizieren nicht die private Datenbank oder Produktionswerte. Der Release-Delta-Verifier prüft Zustand für diese 72 Zeilen, nicht die Ursache einer Übereinstimmung oder die Identität eines installierten Binaries. Wave E prüft ausdrücklich keine GEO-, Service-, Quellen- oder Deployment-Identität. Pending sampelt Public/Internal unabhängig, prüft keinen Trigger-Typ und nicht alle Handler, Dossiers oder Material-Mappings. Exakte Gleichheitsvergleiche können bei berechtigter späterer Anreicherung zudem rot werden, ohne für sich allein eine Regression zu beweisen. Vor einer etwaigen späteren Beurteilung braucht der Owner einen neuen, tatsächlich passenden Kandidaten und ein aktuelles Preimage sowie getrennte Release-/Rollout-Nachweise; aus diesem historischen Review folgt keine neue Freigabe.
