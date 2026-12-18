# Unabhängige Prüfung der lokalen Rollout-Pins — 18.12.2026

**Disposition: PASSED BOUNDED** für die zwei nachstehend gebundenen lokalen Diffs einschließlich der geprüften Sicherheitsregressionen. **Produktion: BLOCKIERT.** Keine Freigabe für f7, einen anderen Kandidaten, eine Migration, einen Restore oder die Wiederöffnung des Verkehrs.

Der vom Owner gemeldete Live-PUR-Zeitstempel `2026-12-17T23:22:39.930298563+00:00` liegt jenseits der bekannten v1–v5-Vorzustände. Auch neues MKM-CSS ist möglich. Keine Live-Abfrage durch diesen Reviewer. Die historischen f7-Nachweise können diese aktuellen Fragen nicht beantworten.

## Abgrenzung und Bindung

`main`, HEAD = `f7ebbb9e851e77e013e1dde32374da728826bb9c`, Tree = `9377db583fb9c5a9f8a93652fcec5df061eca4c9`. Keine Folgecommits. Verglichen wurde der **Working Tree**, nicht ein leerer Commit-zu-HEAD-Diff:

```sh
git diff f7ebbb9e -- scripts/release/rollout.py scripts/release/tests/test_rollout.py
```

| Datei | SHA-256 der geprüften lokalen Bytes |
| --- | --- |
| `scripts/release/rollout.py` | `ed3606e8da5842c47590e52f69eb2f2eab4e38d1ccffc0bce76c4e08c19da6ed` |
| `scripts/release/tests/test_rollout.py` | `078c56f814db29d62aca67d4080225b7fbd940c47e6b01e24da457c62754b297` |

Die umgekehrten Pin-, Text-, Pfad- und Zählerersetzungen ergeben für **beide** Dateien bytegenau die Git-Basis. Die Basis-Hashes entsprechen der [historischen unabhängigen R1-Nachprüfung](predeploy-316f7396-rollout-review.md#independent-r1-re-review--2026-12-09-0722-utc); keine Änderung der damaligen fsync-Korrektur. `git diff --check` für beide Pfade ohne Befund. Keine anderen lokalen Diffs geprüft.

## Standards

**0 neue konkrete Befunde.** Nach [Release-Grundsätzen und privater Umstellung](../scripts/release/README.md#grundsätze) bleiben explizite geschützte Freigabe und Hashbindungen, exklusiver Lock, vollständiger Commit im Maintenance-Marker, beide öffentlichen 503-Prüfungen und erneute Prüfung vor Installation erhalten. Unverändert: beide Verzeichnis-fsync-Barrieren vor Unterbrechung, Stop vor WAL-sicheren Backups, private Dateimodi, gepaarte Nachsicherung, Fehler-Eindämmung ohne automatischen Restore und ohne Entfernen des Markers. Das ist keine Prüfung einer wirksamen Live-Konfiguration oder tatsächlicher Speicherausfallsicherheit.

## Spec

**0 Repin-Fehler.** `rollout.py:2,40–42,171–173` bindet f7/Tree/Short und exakt 975 bestandene Tests bei null Fehlern statt 936. `tests/test_rollout.py:43,63,263–274` verwendet denselben Probe-Pfad und die 975/974-Grenze. Keine zusätzliche Verhaltensänderung. Die lokal geänderte Bedienlogik ist **nicht** das unveränderte Skript im f7-Export; der Skript-Digest ist separat gebunden.

**Unveränderte Grenzen:** Die Zahl 72 ist für den effektiven eindeutigen Slug-Scope erzwungen, nicht für die erste Boot-Messung (nichtnegative Ganzzahl; die synthetische Standardfixture nutzt 3945). Boot zwei muss null ergeben. Die historische Messung 72→0 ist separat belegt. Suite-/Ignored-Zahlen werden mit dem Manifest verglichen, nicht als 13/24 hardcodiert. Die Präsenzprüfung der Zielzeilen, Health und das DB/Schlüssel-Pairing ersetzen weder fachliche Cutoff-Verifier noch authentifizierte Kompatibilitätsprüfung. Ein technisch grüner Lauf bliebe eingefroren.

## Frische synthetische Prüfung

Python 3.14.4: **23 mitgelieferte + 17 eigene Prüfungen bestanden**, keine Fehler, Ausfälle oder Skips. Die 17 umfassen 16 Fach-/Sicherheitsfälle und einen Selbsttest der Isolationswächter. Bytegleiche Kopien unter `snapshot/` verlagerten auch das sonst fest verdrahtete `target/tmp` unter den exklusiven Review-Pfad. Hashes der Originale und Kopien vor/nach der Prüfung abgeglichen. In den Tests nur synthetische DB-/Schlüssel-/Freigabefixtures; HTTP und Service injiziert. Im finalen Lauf keine externen Prozess- oder Netzwerkversuche, keine unerwarteten Guard-Blockaden. Ein anfänglicher Fehlalarm beim fd-relativen Aufräumen eines synthetischen WAL-Verzeichnisses wurde im Review-Harness durch Auflösung des `dir_fd` korrigiert, dann beide Suiten erneut ausgeführt.

- Eigene Fälle: alte oder fehlende Env-Pins, alte Freigabe-, Manifest-, Export- und Markeridentität, Freigabe-Symlink, falsche/duplizierte 72er-Menge. Auch mit neu berechneten synthetischen Bindungen blockieren 0/936/973/974/976, 975 mit Fehler, falscher Befehl, alte Quell-/Build-Pfade sowie fehlerhafter oder doppelter Exit. Positivkontrolle: 936 + 39 über zwei Suites.
- Falscher `KillMode`, Binäränderung beim Backup, fsync-Ausfall bei vorhandenem Backup-Root und synthetischem Schlüssel, Verlust der letzten 503-Prüfung sowie Schlüsselwechsel beim letzten Start blockieren wie erwartet. Nach Unterbrechung bleiben die geprüften Fehlerfälle unter Maintenance; keine automatische Rücksicherung.

## Ausschließlich historische f7-Evidenz

Aus `target/predeploy-f7ebbb9e/` (09.12.2026) wurden Manifest, Server, Worker, Build-/Format-/Testlogs und Scope-Kopie **als gespeicherte Dateien** erneut gehasht, nicht ausgeführt. Manifest `b8eb1253cf3399749096f82555949ad7094d2f1a7780d511d45010c9271114c6`; Workspace-Log `4d5b61c4da71dc20f35c616cfa7a9276938948026f6e6cda77f9b21a6549fa8e`: erneut gezählt **13 Suites, 975 bestanden, 0 fehlgeschlagen, 24 ignoriert**, passender Befehl, Export-/Build-Pfade und einmal Exit 0. Manifest: **72→0** Seed-Schreibvorgänge; die gebündelte Liste entspricht den 72 eindeutigen Delta-Slugs trotz historischem `316`-Namen der ursprünglichen Scope-Quelle.

Die [damalige private Prüfung](predeploy-f7ebbb9e-private-review.md) dokumentiert **96 Checks in 11 Boots sowie ZIP/MCP-Erfolg** nur für damalige Artefakte und Fixtures. Nicht wiederholt, keine neue Bestätigung aktueller Daten oder Quellen. Vor einem separat autorisierten Vorhaben bleiben aktuelle PUR-/MKM-Prüfung, exakte Kandidaten-, Artefakt- und Konfigurationsprüfung, vollständige Sperre und Drain aller Zugänge/Schreiber, sichere Backups, authentifizierte Prüfung und tatsächliche Cutoff-Nachkontrollen erforderlich. Kein alter Nachweis ersetzt diese Gates.

## Reproduktion und Nachweise

Relativ zu `target/review-rollout-20261218-0130/`: `reviewed.diff`, `git-identities.json`, `diff-check.log`, `supplied-tests.log`, `independent-tests.log`, `test-results.json`, `retained-artifact-binding.json`, `snapshot/` und beide Hilfsskripte. `evidence.json` enthält Einzelhashes und Ergebnis; SHA-256 dieses Laufs: `2b27a8689dad951b8e734f51d7a81bbc4d3768e2c9a3752ba088eceac2dc8885`.

```sh
python3 -B target/review-rollout-20261218-0130/review_rollout.py
python3 -B target/review-rollout-20261218-0130/collect_evidence.py
```

Beide Prüfachsen wurden durch denselben unabhängigen Reviewer bearbeitet (verschachtelte Subagenten am Tiefenlimit nicht verfügbar). Keine Shipping-Änderung, kein Commit, kein Cargo, keine Live-Accounts, Produktions-DBs oder Schlüssel, keine Service-, Konfigurations- oder Traffic-Aktion und keine operative Freigabedatei. Neue Dateien ausschließlich im genannten Review-Verzeichnis und diesem Bericht.
