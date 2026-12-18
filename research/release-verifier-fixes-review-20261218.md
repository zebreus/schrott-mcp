# Unabhängiger Offline-Review der Release-Verifier-Fixes seit f7 – 2026-12-18

## Ergebnis in Kürze

**Keine Produktions- oder Releasefreigabe.** Geprüft wurden ausschließlich die sieben vom Owner genannten Arbeitsbaumdateien gegen die historischen Findings in `research/f7-verifier-review-20261218.md`. Alle Ausführungen liefen offline mit eigens erzeugten synthetischen SQLite-Datenbanken in `target/review-release-verifier-fixes-20261218/` beziehungsweise dem durch den Review-Guard dorthin umgeleiteten `isolated-tmp/`. Es gab keinen Zugriff auf Produktions- oder vorhandene Datenbanken, kein Netz, keine Services, kein Cargo, keinen Commit und keine Git-Schreiboperation. PUR und die historischen f7-Artefakte wurden in diesem Review nicht geschrieben.

Gegenüber den vier beauftragten Zielen wurde **kein neuer reproduzierbarer Defekt** in den sieben Dateien gefunden:

1. Pending-Erwartungen werden vor dem JSON-Parsing per SHA-256 der exakten Datei-Bytes geprüft; der Pin-Generator pinnt die von ihm serialisierten UTF-8-Bytes und prüft das erzeugte Gate selbst.
2. Die MSG-Current-Prüfung vergleicht Trader, Material und Variante in beiden Join-Richtungen und erkennt doppelte Price-IDs. Ein zusätzlicher fremder Current-Pointer kann sich nicht hinter 124 korrekten MSG-Zeilen verstecken.
3. Wave E trennt erhaltene Baseline-Skalarwerte von Rehearsal-Notes/Seed-Hashes und übernimmt `captured_utc` nur aus einem Manifest, dessen `repository_head`, `repository_tree` und strikt `private_only=true` zum Kandidaten passen.
4. Delta nennt dynamisch `len(FIELDS)=12`; die Template-Änderung ist nur der Docstring, die Laufzeit-AST bleibt unverändert.

Verbleibende Herkunfts- und Scope-Grenzen sind unten getrennt aufgeführt. Insbesondere authentifiziert ein Byte-Pin die Eingaben eines Generators nicht gegen eine falsche, aber in sich konsistente private Rehearsal-/Manifest-Kombination.

## SHA-256 der sieben untersuchten Dateien

Vor und nach sämtlichen Läufen identisch; der Review hat keine dieser Dateien verändert:

| Datei | SHA-256 vor/nach |
| --- | --- |
| `scripts/verify-pending-corrections.py` | `063e270b1d835647d86ef54432f41c8b36a387cff02fef26ce21383a876b81c9` |
| `scripts/release/pin_pending_corrections.py` | `d14d42e7b2f9c52e1d2239dd021370d34eecaf070ddbebbb5caed03275a5ceac` |
| `scripts/test_verify_pending_corrections.py` | `bd67834387e03c3d400c01d98083e743812b904d576655d106769a004ab52cf9` |
| `scripts/release/make_wave_e_expectations.py` | `025ba2d631dce633d1d6e422751b0816f6b8aacbc0b4512801ef38edb5ee434a` |
| `scripts/make_release_delta_expectations.py` | `d4f55c276f16798cb91bf03b7b62640ab203efa0600ef9a1aa28f20c6cdf9758` |
| `scripts/verify-release-delta-SHORT.py` | `545a2838b42cd64fdb93f2cda54f16b14ff6a982b3245f3097fb6e8fbdaeea7e` |
| `scripts/release/tests/test_expectation_provenance.py` | `1430919093c43b8c2deb5132ff0e5c655f12642b6916361bd0db4086e6790749` |

Basis war `f7ebbb9e851e77e013e1dde32374da728826bb9c`; `git diff --check f7ebbb9e -- <sieben Dateien>` endete mit Exit 0 und ohne Ausgabe. Die acht historischen f7-Dateien wurden nur gelesen/gehasht und waren vor/nach unverändert; ihre vollständigen Hashes stehen in `target/review-release-verifier-fixes-20261218/summary.json`.

## Disposition der historischen Findings

### 1. MSG Current/Price-Identität und Duplikate – behoben

`scripts/verify-pending-corrections.py:163-183` liest Current-Zeilen, die entweder mit ihrem Current-Trader oder über den referenzierten Price mit MSG verbunden sind. Für jede Zeile werden `(trader_id, material_id, variant)` aus Current und Price verglichen; wiederholte Price-IDs erzeugen `MSG: duplicate Current price ID`. Erst danach zählt eine Zeile mit MSG-Source-URL als managed.

Der zusätzliche unabhängige Lauf bildet dieselben Gegenbeispiele gegen den f7-Code nach: Current-Material, Current-Variante, doppelte Price-ID, Price-Trader und Price-Material waren dort mit 124 Current-Zeilen falsch grün (`base_false_green=true` in `additional-results.json`). Im aktuellen Code sind alle rot (123 managed bzw. explizite Identitäts-/Duplikat-Failures). Ebenfalls rot sind Current-Trader und Price-Variante, die bereits im alten Join herausfielen, nun aber mit Identitätsfehler gemeldet werden.

Entscheidend ist der Zusatzfall: Zusätzlich zu allen 124 korrekten MSG-Pointern wurde ein legaler fremder Current-Pointer (`foreign trader/material/variant → MSG price_id=1`) eingefügt. Die CLI bleibt trotz `msg_managed_count=124` rot mit:

- `MSG: Current/price identity mismatch`
- `MSG: duplicate Current price ID`

Die synthetischen Schemata verwenden die einschlägigen realen Bedingungen: Price-Fremdschlüssel auf Trader/Material, Current-Primärschlüssel `(trader_id, material_id, variant)` und Current-Fremdschlüssel auf `prices(id)`. Alle Mutationen bestehen `PRAGMA foreign_key_check` leer und behalten 124 Current-Zeilen; die Ablehnung kommt also aus der Identitäts-/Duplikatlogik, nicht aus einer Schema-Verletzung.

### 2. Expectation-Bytes vor JSON und Generator-Pin – behoben

`scripts/verify-pending-corrections.py:48-52` liest `read_bytes()`, vergleicht den SHA-256 und ruft erst danach `json.loads(raw)` auf. Der Default-Pin `1726746650784d42dbf2365e768e8062e71609a4ba676bbc561b979a0917d37d` entspricht der vorgefundenen Default-Erwartungsdatei.

Unabhängig reproduziert wurden Ablehnungen für:

- wohlgeformte JSON-Mutation eines Seed-Hashes, deren DB-Wert passend manipuliert war (kein grüner End-to-End-Lauf);
- `not JSON`, `{}`;
- ein angehängtes Leerzeichen;
- UTF-8-BOM vor ansonsten unveränderten Bytes.

`scripts/release/pin_pending_corrections.py:84-94` serialisiert die Erwartungen zu einem `payload`-Bytefeld, schreibt genau diese Bytes, berechnet daraus den Digest und ersetzt exakt einen Hex-64-Pin im Gate. Der Selbstcheck in Zeilen 102–109 lädt die erzeugte Datei durch das erzeugte Gate. Die unabhängigen CLI-Läufe bestätigen: `SEED_EXPECTATIONS_SHA256 == sha256(exact emitted file bytes)` und der positive synthetische Gate-Lauf ist grün und lässt die DB-Bytes unverändert.

### 3. Wave E: Baseline-Skalarwerte, Rehearsal-Hashes und Capture – behoben

`scripts/release/make_wave_e_expectations.py:38-50` prüft vor der DB-Kopie und vor jeder Ausgabe:

- `repository_head == --release`;
- `repository_tree == --tree`;
- `private_only is True` (also keine `1`/`"true"`-Wahrheiten);
- parsebares `captured_utc` mit UTC-Offset null.

Danach übernimmt der Generator in Zeilen 73–88 nur `notes_sha256` und `seed_hash` aus dem Rehearsal, während `values` unverändert die Baseline-Einträge sind. Der Basis-Text in Zeilen 99–104 nennt `len(base['fields'])` erhaltene Skalare, die Baseline-Datei, das gebundene Rehearsal und den Manifest-Zeitstempel; das feste Oktober-Datum ist entfernt.

Synthetisch wurde ein Fall verwendet, in dem Baseline- und Rehearsal-Skalarwerte absichtlich verschieden sind. Ergebnis: Baseline-Werte bleiben exakt erhalten, Notes-Hash und Seed-Hash stammen aus der Rehearsal-DB, `rehearsal_manifest_sha256` ist der Hash der exakten Probe-Bytes. Falsche Head-/Tree-Werte, `private_only=false|1|"true"` sowie fehlendes/ungültiges/nicht-UTC `captured_utc` wurden abgelehnt; eine vorhandene Ausgabe-Datei blieb in allen geprüften Ablehnungen byteweise unverändert. Ein `Z`-Zeitstempel wurde positiv akzeptiert.

### 4. Delta: 12 Felder und unveränderte Template-Laufzeit – behoben

`scripts/make_release_delta_expectations.py:20-23` definiert die 12 Felder einschließlich `city`; Zeile 83 erzeugt die Beschreibung mit `{len(FIELDS)}`. `scripts/verify-release-delta-SHORT.py:6-8` nennt nur noch „documented scalar fields in FIELDS“ und kein falsches „11“.

Der AST-Vergleich gegen f7 zeigt: Nach Entfernung des Modul-Docstrings ist die Template-AST identisch. Zusätzlich wurde aus dem aktuellen Template synthetisch ein Gate erzeugt; der positive Lauf meldet `scalar_checks=12`, und jede der zwölf einzelnen Skalar-Mutationen (`name` bis `website_status`) wurde mit Exit 1 und passendem `"<field> target mismatch"` abgelehnt.

### 5. Historische Pending-Tests erhalten

Alle 9 Testmethoden des f7-Standes sind in `scripts/test_verify_pending_corrections.py` quellsegment-identisch erhalten; aktuell enthält die Datei 12 Tests. Die drei neuen Methoden decken generierten Digest-Schutz, MSG-Key-Identität und doppelte Price-Pointer ab. Die mitgelieferte Suite lief aus einer byte-identischen eingefrorenen Kopie grün.

## Ausgeführte Nachweise

Artifacts: `target/review-release-verifier-fixes-20261218/`

| Nachweis | Ergebnis |
| --- | --- |
| `scripts/test_verify_pending_corrections.py` (gefrorene Kopie) | 12 Tests OK |
| `scripts/release/tests/test_expectation_provenance.py` (gefrorene Kopie) | 4 Tests OK |
| `run_review.py` unabhängige Gruppen | 10 Tests OK, 28 CLI-/Generator-Aufrufe im Treiber gezählt |
| `additional_checks.py` unabhängige Gruppen | 10 Tests OK, Delta-Template mit 12 Skalar-Mutationen |
| `git diff --check f7ebbb9e -- <sieben Dateien>` | Exit 0, keine Ausgabe |

Reproduktionskommandos:

```bash
RELEASE_REVIEW_ROOT="$PWD/target/review-release-verifier-fixes-20261218" \
PYTHONPATH="$PWD/target/review-release-verifier-fixes-20261218/guard" \
PYTHONDONTWRITEBYTECODE=1 \
python3 -B target/review-release-verifier-fixes-20261218/run_review.py

RELEASE_REVIEW_ROOT="$PWD/target/review-release-verifier-fixes-20261218" \
PYTHONPATH="$PWD/target/review-release-verifier-fixes-20261218/guard" \
PYTHONDONTWRITEBYTECODE=1 \
python3 -B target/review-release-verifier-fixes-20261218/additional_checks.py
```

Die Treiber frieren die Kandidaten in `snapshot/` ein, damit Generatoren nicht in das Repository schreiben. Der Review-Guard (`guard/sitecustomize.py`) begrenzt SQLite-Pfade und Schreibzugriffe auf den Artefaktordner, verweigert Netz und lässt als Kindprozesse nur Python sowie lesende Git-Inspektion (`show`/`diff`/`rev-parse`) zu. Logs und maschinenlesbare Ergebnisse: `pending-suite.log`, `provenance-suite.log`, `independent-tests.log`, `cli-results.json`, `summary.json`, `additional-results.json`, `reviewed.diff`.

## Verbleibende Grenzen und Reconciliationbedarf

Diese Punkte sind **keine neuen Defekte der vier beauftragten Fixes**, müssen vom Owner aber getrennt behandelt werden:

1. **Herkunft der Generatoreingaben.** Die Byte-Pins verhindern nachträgliche Änderungen der ausgegebenen Erwartungsdatei, beweisen aber nicht, dass die konkret übergebene Rehearsal-DB die zum Manifest gehörende Probe ist. Wave E bindet Head/Tree/`private_only`/`captured_utc` des übergebenen Manifests; Pending- und Delta-Generatoren authentifizieren die DB↔Manifest-Zugehörigkeit nicht kryptographisch. Vor einem echten Einsatz muss die Probe aus dem Depot/Releasepaket separat mit Commit, Tree, privatem Status, Capture und Datenbank-Herkunft abgeglichen werden. Ein falsches, aber selbstkonsistentes Eingabepaar würde selbstkonsistent gepinnt.

2. **Vertrauensanker ist das geprüfte Gate.** Wer Gate und Erwartungsdatei gemeinsam ersetzt, kann einen neuen Pin konsistent erzeugen. Die Prüfung beweist Integrität relativ zu einem unabhängig geprüften/ausgelieferten Gate, keine eigenständige Signatur oder Deployment-Identität.

3. **MSG-Scope bleibt die MSG-Source-URL.** Konsistente Current-Zeilen anderer Quellen werden nicht als managed MSG-Zeilen gezählt. Für einen fremden Pointer auf eine MSG-Price-ID greift dagegen die Identitäts-/Duplikatprüfung. Die fachliche Source-to-Material-Inventarliste wird durch diese Relationstreue nicht ersetzt.

4. **Keine Release-Gesamtaussage.** Pending sampelt Public/Internal weiterhin unabhängig und beweist weder Cross-DB-Snapshot, Trigger-Typ, vollständige Handler-Abdeckung noch Source-to-Material-Mapping. Die Wave-E-Laufzeitverifier und `post_rollout_check` waren ausdrücklich nicht Teil dieses Schreibscopes und wurden nicht ausgeführt; ebenso wurden historische f7-Suites nur gehasht, nicht erneut ausgeführt.

5. **Kleine operative Beobachtungen ohne Falsch-Grün:** Der Pending-Pin-Generator schreibt die Erwartungsdatei, bevor er die Existenz genau eines Pins prüft; bei einem Pin-Formatfehler beendet er sich nonzero ohne Gate, sodass eine dann allenfalls vorhandene Erwartungsdatei zu verwerfen ist. Ein Digest-Mismatch im Pending-Gate endet mit Traceback/Nonzero statt strukturierter JSON-Failure – fail-closed, aber weniger komfortabel.

## Fazit

Die vier historischen Ziele sind im geprüften Diff mit synthetischen positiven und negativen CLI-/Suite-Läufen nachgewiesen. Für einen späteren Kandidaten bleibt die getrennte Herkunftsbindung von Manifest und Rehearsal-DB sowie der eigentliche Release-/Rollout-Nachweis erforderlich; aus diesem Offline-Review folgt keine Produktionsfreigabe.
