# Unabhängiger begrenzter Wave-Draw-Review — 2026-12-18

## Ergebnis

**Der neue Text-/JSON-Ausschluss und die Schnittmengenprüfung bei `--auswahl` funktionieren in den geprüften Fällen; kein neuer reproduzierbarer Fehler dieser Dateiverarbeitung gefunden.** Bei Fehlern vor der Ausgabe blieben vorhandene Ausgabedateien in **51/51 eigenen negativen CLI-Fällen bytegleich**. Die synthetischen Datenbanken, Auswahl- und Ausschlussdateien wurden durch die CLI nicht verändert.

**`--ausschluss-scope` ist dagegen nicht uneingeschränkt fail-closed:** ungültige Leer-/Optionswerte und ein Start aus einem Unterverzeichnis können Ausschlüsse lautlos umgehen. Diese beiden Restfehler sowie die Grenzen bei unversionierten/umbenannten Dossiers sind **bereits im HEAD-Pool-Modus vorhanden**, nicht neu durch diesen Diff entstanden. Der Diff übernimmt dieselbe Scope-Ermittlung erstmals auch für `--auswahl`.

Keine Produktionsdatenbank gelesen oder geöffnet, keine produktiven Outputs berührt, keine bestehenden Code-/Testdateien geändert, keine Commits, Cargo-, Deployment- oder Service-Aktionen. Geschrieben wurde ausschließlich dieser Bericht und `target/review-wave-draw-20261218/`.

## Prüfbasis und Dateibindung

- Repo: `/root/Documents/schrott-mcp`.
- Fester Vergleichspunkt: `f7ebbb9e851e77e013e1dde32374da728826bb9c` (`HEAD`).
- Diff: `git diff HEAD -- scripts/release/draw_wave_slugs.py`; dazu der vollständige unversionierte Test `scripts/release/tests/test_draw_wave_slugs.py`.
- Beide Quelldateien vor und nach den Läufen identisch gehasht; ausgeführt wurden bytegleiche Snapshots unter dem erlaubten Artefaktverzeichnis.
- Referenz für den vorhandenen Vertrag: `prompts/tiefenrecherche-welle.md:20-37` (Basis-Commit, seither geänderte Dossiers, zusätzliche Ausschlussdateien), ergänzt um den neuen Script-Docstring `scripts/release/draw_wave_slugs.py:26-28`. Keine gesonderte Issue-Spezifikation verfügbar.
- Umgebung: Python **3.14.4**, Git **2.53.0**. Andere Python-/Git-Versionen nicht ausgeführt.

| Datei | SHA-256 |
|---|---|
| `scripts/release/draw_wave_slugs.py` | `ede4c21c86fa1f13b1400e28ddf1582727ee26e9bc2e9cecc113180c7b18ebd6` |
| `scripts/release/tests/test_draw_wave_slugs.py` | `e77a571c44fa0bd2391484b424567d9994ebca6e267ef78e75a5b68d634f3761` |
| HEAD-Version des Scripts | `8b5825a662328c8536f57aa03ec9f884661672279814ed5be6a166fdfd436a1f` |

## Ausführung und Nachweise

### Eigene synthetische CLI-Fälle

**83 Aufrufe** durch `target/review-wave-draw-20261218/review_cases.py`; alle erwarteten Beobachtungen eingetreten. Darunter sind ausdrücklich **10 erfolgreiche Aufrufe, die Restfehler/Scope-Grenzen reproduzieren** — die Zahl ist kein pauschales Produkt-„83 Tests grün“.

**7 zusätzliche Aufrufe** durch `target/review-wave-draw-20261218/baseline_scope.py` gegen die HEAD-Version bestätigen die bereits vorhandenen Scope-Eigenschaften: modifiziertes Dossier korrekt ausgeschlossen; normale ungültige Referenz abgelehnt; Leerwert, Optionswert, Unterverzeichnis, unversioniertes Dossier und alter Rename-Slug verhalten sich im bisherigen Pool-Modus identisch.

Alle eigenen Aufrufe verwenden ausschließlich eigens angelegte SQLite-Fixtures mit vier `traders`-Spalten und explizitem `--db` unter `target/`. Die Scope-Fixtures verwenden echte `git diff`-Aufrufe und mit `git write-tree` erzeugte **Tree-Baselines statt neuer Commits**. Das ist für die getestete Pfaddifferenz semantisch die Baumseite eines Commit-Vergleichs. Objekt-Audit der **22 synthetischen Git-Repositories**: **44 Trees, 32 Blobs, 0 Commit-Objekte**. Kein eigener Commit-basierter Änderungsverlauf wurde erzeugt.

| Bereich | Geprüfte Beobachtung |
|---|---|
| Textdateien | Kommentare, Leerzeilen, CRLF, äußere Leerzeichen und doppelte Slugs funktionieren; leere/comment-only Dateien sind gültig |
| JSON | Arrays, `.JSON`, JSON-Erkennung ohne JSON-Endung, Duplikate und `[]` funktionieren |
| Ungültige Dateien | Fehlend, Verzeichnis, defekter Symlink, ungültiges UTF-8, kaputtes JSON, Objekt statt Array, String statt Array, Nicht-String-Eintrag, leere/whitespace-Slugs, ungültige Textzeilen: beide Modi brechen vor Ausgabe ab |
| Mehrere Ausschlüsse | Vereinigung über Text und JSON; zweite fehlende Datei lässt vorherige gültige Datei nicht zum stillen Weiterlaufen führen |
| `--auswahl` | Überschneidungen mit Text, JSON oder erkanntem Git-Scope abgelehnt; nicht ausgeschlossene Auswahl erfolgreich, auch bei nicht existierender `--db`-Datei |
| Git-Scope, regulär | Modifizierte, gestagte und gelöschte bekannte Dossiers sowie neu gestagte Dossiers ausgeschlossen; zusätzliche Dateiausschlüsse werden vereinigt |
| Erhaltung | 51/51 abgewiesene Hauptmatrix-Aufrufe erhalten die vorab angelegte Sentinel-Ausgabe bytegleich; gehashte DB-/Auswahl-/Ausschlussdateien unverändert |
| Kompatibilität | Vier HEAD/Arbeitsbaum-Paare: Pool und Auswahl jeweils ohne Ausschluss sowie mit gültigem, nicht überlappendem Legacy-Textausschluss; JSON-Ausgabe jeweils **bytegleich**, gleiche Seeds und Parameter |

Die Leerdatei-/`[]`-Akzeptanz ist kein nachgewiesener Fehler: der dokumentierte Vertrag fordert keine nichtleere Ausschlussmenge. BOM-behaftetes JSON und Inline-Kommentare werden abgelehnt, nicht stillschweigend ignoriert.

### Vorhandener unversionierter Test

**8 von 9 Testmethoden ausgeführt und erfolgreich**; `test_invalid_json_exclusions_fail_closed` enthält drei erfolgreiche Unterfälle. Protokoll: `target/review-wave-draw-20261218/provided-tests.log`.

`test_explicit_selection_rejects_slug_in_git_scope` (`scripts/release/tests/test_draw_wave_slugs.py:72-95`) wurde **nicht ausgeführt**, weil er einen Git-Commit erstellt. Seine wesentliche Ausschlussprüfung wurde unabhängig mit commitfreien Tree-Fixtures in beiden Modi durchgeführt. Daher ausdrücklich **keine Behauptung, die vollständige gelieferte Suite ausgeführt zu haben**.

## Standards

Keine dokumentierte Coding-Standard-Verletzung gefunden; keine `AGENTS.md`, `CONTRIBUTING`-/`CODING_STANDARDS`-Quelle für diesen Ausschnitt gefunden. Der verschobene gemeinsame Ausschlussblock ist gegenüber einer zweiten Implementierung im Auswahlzweig angemessen. Keine belastbare neue Smell-Feststellung, die hier einen eigenen Befund rechtfertigt. `git diff --check HEAD -- scripts/release/draw_wave_slugs.py` ohne Befund.

Die vorgesehenen parallelen Review-Unteragenten konnten wegen der bereits erreichten Subagent-Tiefengrenze nicht starten; beide Achsen wurden hier getrennt geprüft. Das ist kein zusätzlicher unabhängiger Review durch weitere Agenten.

## Spec

### R1 — P2, bestehender Restfehler: expliziter Scope kann als leerer Wert oder Git-Option durchgehen

**Vertrag:** `prompts/tiefenrecherche-welle.md:31-32`: „nimmt einen Basis-Commit“ und „schließt die Dossiers aus, die seit ihm […] geändert wurden“.

**Code:** `scripts/release/draw_wave_slugs.py:165-170`.

- `--ausschluss-scope=` ergibt einen falsy String und überspringt den gesamten Git-Block.
- `--ausschluss-scope=--name-only` wird direkt als Git-Option verwendet, nicht als Basisreferenz. Bei bereits gestagter Änderung vergleicht `git diff --name-only --name-only -- dossiers/` nur Arbeitsbaum gegen Index, findet nichts und liefert Exit 0.
- In **beiden Modi** wird `ni-reviewed-example` ausgegeben; ein bestehender Output wird mit der scheinbar erfolgreichen Ziehung ersetzt. Beim Optionsfall lautet die Erfolgsmeldung sogar `Ausgeschlossen (Scope seit --name-only): 0 Dossiers ✓`.
- Eine normale ungültige Referenz (`not-an-existing-review-ref`) ist dagegen fail-closed: Exit 1, Output unverändert, allerdings mit ungefangenem `CalledProcessError` statt eigener Fehlermeldung.

**Reproduzierbare Fixtures:**

- `cases/pool-scope-empty/`, `cases/selection-scope-empty/`.
- `cases/pool-scope-option-instead-of-ref/`, `cases/selection-scope-option-instead-of-ref/`.
- Jeweils `fixture-scope.json` und `invocation.json` unter `target/review-wave-draw-20261218/` enthalten vollständige Baseline, Argumente, CWD, stdout, stderr, Exitcode und Ausgabeslugs.

**Herkunft:** Mit HEAD im Pool-Modus identisch reproduziert (`baseline-scope-results.json`), also kein neu eingeführter Datei-/JSON-Fehler. Bei einem Anspruch „jeder explizite Scope muss fail-closed sein“ bleibt dies unerfüllt. Naheliegende separate Härtung: explizit gesetzten leeren Scope ablehnen und eine gültige Commit-Referenz optionssicher auflösen, bevor sie an `git diff` geht.

### R2 — P2, bestehender Restfehler: Scope-Pfad ist relativ zum Aufrufverzeichnis

**Vertrag:** dieselbe unveränderte Scope-Zusage in `prompts/tiefenrecherche-welle.md:31-32`; kein dokumentierter Hinweis, dass ein Unterverzeichnis Ausschlüsse deaktiviert.

**Code:** `scripts/release/draw_wave_slugs.py:168-170` setzt kein `cwd` und benutzt den relativen Pathspec `dossiers/`.

- Ein Aufruf im Fixture-Repository-Root erkennt das geänderte `dossiers/ni-reviewed-example.md`.
- Ein ansonsten gleichartiger Aufruf aus `nested/` sucht effektiv nach `nested/dossiers/`, meldet **0 ausgeschlossene Dossiers**, liefert Exit 0 und publiziert `ni-reviewed-example`.
- Beide Modi betroffen; auch hier wird die bereits existierende Fixture-Ausgabe überschrieben, weil die Fehlkonfiguration als Erfolg durchgeht.

**Reproduzierbare Fixtures:** `cases/pool-scope-subdirectory/` und `cases/selection-scope-subdirectory/`, insbesondere `invocation.json` mit `cwd` auf `nested/` und `fixture-scope.json` mit tatsächlich geändertem Dossier.

**Herkunft:** Im HEAD-Pool-Modus ebenfalls reproduziert. Ein Repo-Root-unabhängiger Pathspec beziehungsweise eine klar gewählte Git-Arbeitswurzel wäre eine gesonderte Härtung. Der aktuelle neue Text-/JSON-Teil verursacht dieses Problem nicht.

### S1 — bekannte Scope-Grenze: unversionierte Dossiers werden nicht erfasst

`git diff <basis> -- dossiers/` sieht keine noch unversionierten Dateien. Ein neues **gestagtes** Dossier wird in den Positivfällen ausgeschlossen; das gleiche neue **unversionierte** `ni-new-example.md` wird hingegen in beiden Modi publiziert. Fixtures: `cases/{pool,selection}-scope-untracked/`.

Das entspricht der Git-Diff-Grenze; wer „seit der Basis bearbeitet“ auch auf unversionierte Dossiers bezieht, braucht zusätzlich explizite Ausschlüsse oder eine separate Erweiterung. Im HEAD-Pool-Modus ebenfalls vorhanden. Nicht als neue Diff-Regression bewertet.

### S2 — bekannte Scope-Grenze: erkannte Umbenennung schließt nur den neuen Slug aus

Bei aktiviertem Rename-Tracking weist `fixture-scope.json` nach:

```text
R100  dossiers/ni-reviewed-example.md  dossiers/ni-renamed-example.md
```

`--name-only` liefert bei diesem Rename nur den neuen Namen. Deshalb kann der alte Slug `ni-reviewed-example` weiterhin aus dem Pool gezogen beziehungsweise per Auswahl ausgegeben werden, falls er dort noch existiert. Fixtures: `cases/{pool,selection}-scope-renamed-old/`. Im HEAD-Pool-Modus ebenfalls reproduziert. Ob alte Rename-Slugs fachlich noch relevant sind, hängt von der Datenbereinigung ab; keine neue Regression behauptet.

### Weitere Kompatibilitäts- und Abdeckungsgrenzen

- Bewusstes Verhalten des Diffs: fehlende Ausschlussdateien werden nicht mehr übersprungen; `--auswahl` ignoriert Ausschlüsse nicht mehr. Beides sind die beabsichtigten Sicherheitsänderungen, keine ungewollte Legacy-Kompatibilität zugesagt.
- Neue Regex erlaubt Kleinbuchstaben, Zahlen und einzelne bindende Bindestriche. Die 3.945 Markdown-Dossier-Stems im geprüften HEAD entsprechen sämtlich dieser Regex; **keine Aussage über alle Produktions-DB-Slugs**, da die Produktionsdatenbank nicht geöffnet wurde.
- JSON-Slugs werden bewusst nicht getrimmt: `[" ni-reviewed-example "]` wird abgelehnt. JSON-Objekte, UTF-8-BOM und Inline-Textkommentare sind nicht unterstützte Eingabeformen, aber fail-closed.
- Die gelieferten Tests decken die zwei Scope-Restfehler und die beiden genannten Scope-Grenzen nicht ab. Sie testen bei Git-Scope nur eine normale geänderte Datei vom Repo-Root aus.
- Die Erhaltungsaussage gilt für die getesteten Eingabe-/Planungsfehler vor `write_text`; atomare Ausgabe bei Schreibfehlern, vollem Datenträger oder Prozessabbruch wurde nicht nachgewiesen. Die eigentliche Ausgabeschreibweise ist unveränderter Altbestand (`scripts/release/draw_wave_slugs.py:223-224,261-263`).

## Artefakte und Reproduktion

Alles unter `target/review-wave-draw-20261218/`:

- `snapshot/`: bytegleiche geprüfte Script-/Testkopien.
- `head-draw_wave_slugs.py`: unveränderte HEAD-Version für Differenzläufe.
- `review_cases.py`, `results.json`, `cases/*/{invocation,fixture-scope}.json`: Hauptmatrix und vollständige Fallbelege.
- `baseline_scope.py`, `baseline-scope-results.json`: Nachweis bereits vorhandener Scope-Eigenschaften.
- `provided-tests.log`: ausgeführte gelieferte Tests.

Ein vorhandener Fall lässt sich ohne neue Git-Commits erneut ausführen, indem seine gespeicherten `argv` und sein `cwd` benutzt werden, beispielsweise:

```bash
python3 -B -c 'import json,subprocess; from pathlib import Path; p=Path("target/review-wave-draw-20261218/cases/selection-scope-option-instead-of-ref/invocation.json"); r=json.loads(p.read_text()); raise SystemExit(subprocess.run(r["argv"],cwd=r["cwd"]).returncode)'
```

Dies ersetzt ausschließlich die jeweilige synthetische Fixture-Ausgabe. Der Hauptgenerator ist ein **Erstlauf-Generator** und legt seine Fallverzeichnisse absichtlich mit `exist_ok=False` an, statt vorhandene Artefakte automatisch zu löschen.

| Artefakt | SHA-256 |
|---|---|
| `results.json` | `cfe565ba928b3fc13096b38a4eccbcb5053c6d8046f9730d1218b27f845bc4b2` |
| `baseline-scope-results.json` | `7ed468fc6410d7d9b9d5fa3143b2047b49b7bf7ca7db01729617ac126d14a45e` |
| `review_cases.py` | `eef1e6bc2d946bb1de792746ea38a8628929abcf72c28da5de1c0e86f84bfb3e` |
| `baseline_scope.py` | `d6ab96ada6f94e0e867b777d21adcba10dc796115e691187828f5df74c0fff95` |

**Achsenbilanz:** Standards **0 Befunde**; Spec **2 bestehende P2-Scope-Restfehler** (R1/R2) und **2 explizite Scope-Grenzen** (S1/S2). Kein neuer reproduzierbarer Fehler der geprüften Text-/JSON-Verarbeitung; keine pauschale Zusicherung vollständiger fail-closed-Scope-Semantik.

---

## Additiver Nachtrag: akzeptierte Scope-Härtung umgesetzt — 2026-12-18

Dieser Nachtrag dokumentiert die nachfolgend ausdrücklich beauftragte Implementierung. Die vorstehenden Review-Ergebnisse und alten Hashes bleiben als historische Prüfbasis unverändert. Der ursprüngliche Bericht umfasste **14.240 Bytes**, SHA-256 `33737c53c2235709da5b3a9a429e14c8f901b6a54b37b42a8d245801833fa74d`; dieser Präfix wurde beim Ergänzen erhalten.

### Umfang und Ergebnis

Geändert wurden ausschließlich `scripts/release/draw_wave_slugs.py` und `scripts/release/tests/test_draw_wave_slugs.py`; dieser Bericht wurde nur ergänzt. Zusätzliche Prüfprotokolle liegen im bereits vorgesehenen `target/review-wave-draw-20261218/`. Keine Änderungen an provenance/post_rollout, ingestion/PUR oder anderen Implementierungspfaden. Keine weiteren Agenten haben die zwei CLI-Pfade bearbeitet.

**R1 und R2 sind für die geprüfte CLI-Grenze behoben. S1 und S2 sind durch die ausdrücklich akzeptierte konservative Scope-Erweiterung ebenfalls abgedeckt.** Es wurden keine verbliebenen Fehler innerhalb dieser geprüften Anforderungen gefunden.

Die Scope-Ermittlung in `scripts/release/draw_wave_slugs.py:170-201`:

1. Unterscheidet einen nicht gesetzten Scope von einem ausdrücklich leeren Wert. Leere/Whitespace-Werte und optionartige Werte werden abgelehnt.
2. Löst die Basis vor dem Diff mit `git rev-parse --verify --end-of-options <basis>^{tree}` auf genau einen Tree auf. Ein Commit wird auf seinen Tree abgebildet; ein direkter Tree oder darauf auflösbarer Ref ist zulässig. Blob-, Range-, Negations- und Mehrfachwerte werden abgelehnt. Nur eine vollständige positive 40-/64-stellige Objekt-ID gelangt an `git diff`, nie der ungeprüfte Eingabewert.
3. Verwendet den root-verankerten Pathspec `:(top,glob)dossiers/**/*.md`, `--no-relative` und für unversionierte Pfade `--full-name`. Aufrufe aus Unterverzeichnissen ergeben auch bei `diff.relative=true` dieselben Ausschlüsse und JSON-Ausgaben wie am Root.
4. Verwendet `--no-renames`, sodass beide Dossierseiten einer Umbenennung als Löschung/Addition erscheinen; normale Löschungen werden ebenfalls erfasst. Pfade außerhalb von `dossiers/` und Nicht-Markdown-Dateien werden nicht als Dossiers gewertet.
5. Vereinigt geänderte Dossierpfade mit `git ls-files --others`. Bewusst **ohne** `--exclude-standard`: auch ignorierte, noch unversionierte Markdown-Dossiers werden konservativ ausgeschlossen.
6. Verarbeitet beide Pfadlisten mit `-z` als NUL-getrennte Rohbytes, entfernt leere Abschlussfelder und doppelte Pfade und decodiert erst anschließend mit `os.fsdecode`. Git-Quoting, Leerzeichen, Tabs, Zeilenumbrüche in Verzeichnisnamen und unter POSIX nicht-UTF-8-Verzeichnisnamen zerlegen keine Pfade mehr.
7. Fängt ungültige Basis-/Git-/Prozessaufrufe vor Pool-Lesen und Ausgabe mit eigener Fehlermeldung und Exit 1 ab. Keine Ausgabedatei wird für diese Fehler geöffnet.

Pool-Abfrage, Auswahlaufteilung, Seeds, JSON-Schema und Ausgabeschreibweise wurden nicht umgebaut. Nur die relevante Scope-Hilfe/Moduldokumentation wurde an Commit-/Tree-Basen und die neue Scope-Entscheidung angepasst.

### RED → GREEN an der CLI

Die vom Nutzer festgelegte Testgrenze war die echte CLI in isolierten synthetischen Repositories, keine internen Funktionen. Die Umsetzung erfolgte in aufeinanderfolgenden Slices mit jeweils zuerst tatsächlich ausgeführtem fehlschlagendem Test, dann der begrenzten Korrektur:

| Slice | RED-Beobachtung vor der jeweiligen Korrektur | GREEN-Nachweis |
|---|---|---|
| R1 | Leerwert, Optionswert und Range lieferten teilweise Exit 0 und ersetzten den Output; sonst ungefangene Git-Fehler | 13 ungültige Basisformen × beide Modi: Ablehnung, Sentinel unverändert, kein Traceback, keine durch `--output=…` eingeschleuste Datei |
| R2 | Unterverzeichnis meldete 0 statt 1 Dossier; beide Modi unterschieden sich vom Root | Tree-ID und symbolischer Tree-Ref, jeweils Root/Unterverzeichnis, Pool, überlappende und nicht überlappende Auswahl; Ausgabebytes identisch |
| Unversionierte Dossiers | Nur 1 statt 3 Dossiers ausgeschlossen, neue Slugs wurden publiziert | Neue und ignorierte Dossiers in beiden Modi ausgeschlossen; externe Markdown- und interne Nicht-Markdown-Pfade bleiben wirkungslos |
| Renames/Löschungen | Nur 2 statt 3 Dossierpfade erfasst; alter Rename-Slug blieb ziehbar | Beide Rename-Slugs und gelöschter Slug ausgeschlossen, frischer Slug weiterhin zulässig |
| NUL-sichere Pfade | Gequotete/aufgespaltene Namen ergaben falsche Pfadzahl und ließen ausgeschlossene Slugs passieren | Geänderte und unversionierte Pfade mit Sonderzeichen in beiden Modi und von beiden Startverzeichnissen korrekt erfasst |

Zusätzlicher Positivtest: ein unveränderter Tree-Scope meldet 0 Dossiers und lässt unveränderte Dossiers weiterhin zu. Alle sechs neuen Testmethoden prüfen im `tearDown` sämtliche Git-Objekttypen ihrer Fixtures: **keine Commit-Objekte**.

Die neuen Regressionen wurden abschließend erneut gegen den erhaltenen **Vorher-Snapshot** ausgeführt, ohne den aktuellen Code zurückzusetzen: sechs Methoden, **64 fehlgeschlagene Assertions/Subtests**, keine Ausführungsfehler. Dieser bewusst rote Sensitivitätslauf ist in `scope-red.log` und `scope-red.json` dokumentiert und bindet den ursprünglichen Script-Hash `ede4c21c86fa1f13b1400e28ddf1582727ee26e9bc2e9cecc113180c7b18ebd6`.

### Abschließender GREEN-Lauf

- **15 Testmethoden entdeckt, 14 ausgeführt und erfolgreich, 1 bewusst übersprungen.** Der bestehende Commit-erzeugende Test `test_explicit_selection_rejects_slug_in_git_scope` blieb unverändert und wurde weiterhin nicht ausgeführt. Es werden daher keine neuen Commitobjekte und keine vollständige Ausführung aller 15 Methoden behauptet.
- **82 echte CLI-Aufrufe**, davon **72 neue Scope-Fälle** und zehn Aufrufe aus den acht ausgeführten bisherigen Testmethoden einschließlich ihrer Unterfälle.
- **56 abgewiesene CLI-Aufrufe**, davon **49 mit vorher existierendem Output**: alle 49 Outputs bytegleich erhalten. Insbesondere alle 26 ungültigen Scope-Basisfälle bewahren die vorhandene Ausgabe.
- Alle explizit übergebenen synthetischen DB-, Auswahl- und Ausschlussdateien wurden zusätzlich vor/nach den CLI-Aufrufen gehasht: **unverändert**.
- Die 44 direkt aus den Tests gestarteten Fixture-Git-Kommandos wurden protokolliert: jedes `cwd` liegt unter `/tmp/opencode/`, keines im echten Repo. Die neuen CLI-Aufrufe laufen in denselben synthetischen Repositories mit bereinigter Git-Umgebung.
- **Vier weitere Kompatibilitätsaufrufe** gegen die ursprünglichen HEAD-Ausgaben: Pool/Auswahl jeweils ohne Ausschluss und mit gültigem Legacy-Textausschluss; alle JSON-Ausgaben weiterhin **bytegleich**. Somit 86 CLI-Aufrufe für diesen abschließenden GREEN-/Kompatibilitätsnachweis, getrennt von den vorherigen RED- und Zwischenläufen.
- `git --no-optional-locks diff --check HEAD -- scripts/release/draw_wave_slugs.py research/wave-draw-review-20261218.md`: ohne Befund vor dem additiven Berichtsnachtrag; abschließende Whitespace-Prüfung erneut vorgesehen.

Die sechs neuen commitfreien CLI-Tests sind direkt reproduzierbar:

```bash
TMPDIR=/tmp/opencode python3 -B -m unittest -v scripts.release.tests.test_draw_wave_slugs.DrawWaveScopeTests
```

Für denselben Gesamtlauf mit explizitem Skip des bestehenden Commit-Tests:

```bash
TMPDIR=/tmp/opencode python3 -B -c '
import unittest
from scripts.release.tests import test_draw_wave_slugs as tests
method = tests.DrawWaveSlugsTests.test_explicit_selection_rejects_slug_in_git_scope
tests.DrawWaveSlugsTests.test_explicit_selection_rejects_slug_in_git_scope = unittest.skip("no commits requested")(method)
unittest.main(module=tests, verbosity=2)
'
```

Die übersprungene Methode wurde nur im laufenden Prüfprozess markiert, nicht in der Testdatei geändert. Ausführungsumgebung weiterhin Python 3.14.4 und Git 2.53.0.

### Finale Dateibindung der Implementierung

| Datei/Artefakt | SHA-256 |
|---|---|
| `scripts/release/draw_wave_slugs.py` | `1104cbc62288ea9da805d1d51f24ce225ab6cdb563362e8396137e9d503b7a1f` |
| `scripts/release/tests/test_draw_wave_slugs.py` | `f3f28603bd6b5d69589bc192e0653c5073892e7401334a1b50f177466e2d2879` |
| `target/review-wave-draw-20261218/scope-green.json` | `864927c8b54349c7f62e0f2ddeceeed2d9322dc6499b9660ee7b4576c484b5e9` |
| `target/review-wave-draw-20261218/scope-green.log` | `77543e03c5586016ca1dec62ee8d5ca5ef8f0f3c49068f01ebb07046d51133d9` |
| `target/review-wave-draw-20261218/scope-compatibility.json` | `7d729e1589dd7949220c1dc5ed5e12f3e89dcbe33f213254274501c1df5d3381` |

### Konkrete verbleibende Grenzen

- Es bleibt ein **Netto-Diff gegen die gewählte Basis**, keine Durchsuchung der gesamten Bearbeitungshistorie: zwischenzeitlich geänderte und vollständig zurückgesetzte Dossiers sind ohne explizite Ausschlussdatei nicht erkennbar.
- Auflösung, Diff, Untracked-Abfrage und späteres Schreiben bilden keinen atomaren Snapshot. Gleichzeitige Änderungen im selben Worktree können zwischen den Abfragen liegen. Die Basis selbst ist nach Auflösung auf die Objekt-ID festgelegt.
- Der Scope ist absichtlich auf `.md`-Dateien unter dem Root-Verzeichnis `dossiers/` dieses Git-Worktrees begrenzt. `.MD`, fremde Verzeichnisse und andere Worktrees werden nicht mitgescannt. Ausgeschlossen wird wie bisher nach Dateistem/Slug, konservativ auch bei demselben Stem in mehreren Dossier-Unterverzeichnissen.
- Ignorierte neue Markdown-Dossiers zählen nun absichtlich mit; das kann den verfügbaren Pool verkleinern. Bei zu kleinem Pool wird wie bisher keine neue Ausgabe geschrieben.
- Das bestehende direkte `write_text` für erfolgreiche Ausgaben ist unverändert: keine neue Zusicherung atomarer Ausgabe bei vollem Datenträger, Prozessabbruch oder anderen Schreibfehlern. Der Erhaltungsnachweis betrifft die getesteten Eingabe-/Scope-/Auswahlfehler vor der Ausgabe.
- Commit-basierte Ausführung des unveränderten Legacy-Tests, andere Python-/Git-Versionen und ein SHA-256-Git-Repository wurden nicht neu ausgeführt; die neuen isolierten Fixtures verwenden SHA-1-Trees ohne Commitobjekte.

Keine Produktionsdatenbank, Netz-, Cargo-, Release-, Dienst- oder Deployment-Aktionen; keine Git-Schreibaktionen im echten Repo, keine Commits oder Pushes. Der Nachtrag ersetzt ausdrücklich nicht die unberührten anderen Arbeitsstränge.

Abschließende Kontrolle nach dem Nachtrag: Der ursprüngliche 14.240-Byte-Berichtspräfix ist per SHA-256 bytegleich erhalten. AST-Vergleiche bestätigen die unveränderte bisherige Testklasse sowie unveränderte Pool-Abfrage und Sharding-Funktion. Beide Python-Dateien sind syntaktisch gültig; eine explizite Whitespace-Prüfung aller drei Dateien, einschließlich der unversionierten Dateien, und der erneute Git-Diff-Check ergaben keine Befunde. Die Implementierungs-/Testhashes stimmen weiterhin mit dem GREEN-Protokoll überein.
