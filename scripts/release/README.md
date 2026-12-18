# Release-Werkzeuge

Die Werkzeuge für den Release-Zyklus liegen hier **versioniert** (vorher nur unversioniert
unter `target/next-release/`, was den Ablauf nicht reproduzierbar machte).

## Ablauf

Die Platzhalter in den folgenden Beispielen müssen durch die für den jeweiligen
Schritt geprüften Kandidatenwerte und Dateien ersetzt werden; sie sind keine
Ausführungsfreigabe. Einen Release-Zyklus nur nach Erfüllung seiner vorgesehenen
Review-, Vorbereitungs- und Speichervoraussetzungen starten. Der spätere Rollout
braucht eine separate Freigabe für die exakt geprüften Artefakte. Alle Aufrufe
erfolgen aus der Repo-Wurzel.

```bash
# 1) Kandidat bauen: Export des Commit-Baums, Release-Build, Tests, private Probe,
#    Wave-E- und Release-Delta-Erwartungen, Verifier pinnen
bash scripts/release/run_cycle.sh '<commit>' '<short>' /tmp/opencode/release-targets-next.json

# 2) Owner-Gate über die geänderten Dossiers (Overwrite-Scan, Enum-, Deep-Link-/
#    Emdash-Check, Notenformat)
python3 scripts/release/wave_gate.py HEAD

# 3) Rollout als root, nur nach separater Freigabe und verifiziertem
#    Maintenance-Fenster (Stop, DB/Key/Binary-Backup, Migration, gepaarte
#    Sicherung, Scheduler-Lauf). Pins aus der freigegebenen Fassung von
#    rollout.py nehmen (siehe unten).
RELEASE_SHORT='<short>' RELEASE_COMMIT='<commit>' RELEASE_TREE='<tree>' \
  RELEASE_TARGET_SLUGS='/tmp/opencode/release-targets-next.json' \
  RELEASE_APPROVAL='/root/release-approvals/<candidate>.json' \
  python3 scripts/release/rollout.py

# 4) Nachprüfung read-only, erst nach erfolgreichem Rollout

# Kandidatgebundene Post-Rollout-Nachprüfung: RELEASE_ROLLOUT_MANIFEST muss
# auf das tatsächliche finale manifest.json des Rollouts zeigen. rollout.py
# schreibt es nach
# /root/Documents/schrott-mcp-rollout-backups/rollout-<short>-<stamp>/manifest.json
# und gibt backup_dir im Erfolg aus. Nur status
# "verified_maintenance_retained" ist eine gültige Eingabe; Zwischen- und
# Fehlermanifeste werden vor SQLite- und Gate-Zugriff mit Exit 2 abgelehnt.
# RELEASE_COMMIT und RELEASE_TREE sind die vollständigen Pins des
# Kandidaten, RELEASE_SHORT dessen Präfix. Sie müssen zu
# release_source_commit/release_source_tree im Manifest passen. Der Wrapper
# übernimmt candidate_started_utc unverändert als --since des gepinnten
# Pending-Verifiers. Maintenance bleibt bestehen; ein grünes Ergebnis ist
# keine Freigabe für öffentlichen Verkehr.
#
# Achtung: post_rollout_check.py prüft die **Geo-Clear-Zeilen** des
# Release-Scopes, nicht den Release-Scope selbst. RELEASE_TARGET_SLUGS
# bedeutet dort also etwas anderes als beim Rollout (dort: der
# Release-Scope). Der Check ist nur aussagekräftig, wenn die
# Geo-Listen getrennt vom Delta-Scope übergeben werden:
RELEASE_ROLLOUT_MANIFEST='<backup_dir>/manifest.json' \
  RELEASE_COMMIT='<commit>' RELEASE_TREE='<tree>' RELEASE_SHORT='<short>' \
  RELEASE_TARGET_SLUGS='/tmp/opencode/geo-slugs-release.json' \
  RELEASE_GEO_SLUGS='/tmp/opencode/essen-slugs.json' \
  python3 scripts/release/post_rollout_check.py

# 5) Release-Delta separat prüfen, falls für diesen Kandidaten erzeugt.
python3 'scripts/verify-release-delta-<short>.py'
```

MKM- und PUR-Nachweise sind separate read-only Gates und werden vom Wrapper
nicht automatisch ausgeführt. Der MKM-Verifier verwendet `--since`; der
PUR-Verifier benötigt dagegen `--before-db` und `--rollout-at` (siehe unten).

### Kandidatenbindung und Ergebnis

- `rollout.py` ist nicht generisch: `RELEASE_COMMIT`, `RELEASE_TREE` und
  `RELEASE_SHORT` müssen exakt den Konstanten `COMMIT`, `TREE` und `SHORT` der
  **tatsächlich freigegebenen Skriptfassung** entsprechen. Commit und Tree sind
  volle SHA-1-Werte. Dieselben Werte mit der Freigabe und dem privaten
  `target/predeploy-<short>/predeploy-probe-manifest.json` abgleichen; dort stehen
  Commit und Tree als `repository_head` und `repository_tree`. Die
  Freigabedatei bindet außerdem den Hash des Rollout-Skripts. Die vorliegende
  Fassung ist auf den inzwischen veralteten Kandidaten `f7ebbb9e` gebunden.
  Ein anderer Kandidat braucht eine entsprechend geprüfte und freigegebene
  Fassung, nicht bloß andere Umgebungsvariablen.
- Bei Erfolg gibt `rollout.py` den Status `verified_maintenance_retained` und
  `backup_dir` aus. `RELEASE_ROLLOUT_MANIFEST` muss auf das finale
  `<backup_dir>/manifest.json` **dieses tatsächlichen Laufs** zeigen, nicht auf
  das Probe-Manifest oder `post-rollout-verification.json`. Zwischenstände und
  Fehlermanifeste sind keine gültige Eingabe. Das Manifest enthält
  `release_source_commit`, `release_source_tree` und `candidate_started_utc`.
- Für die Nachprüfung müssen Commit und Tree als vollständige kleingeschriebene
  SHA-1-Werte mit den Manifestfeldern übereinstimmen. `RELEASE_SHORT` muss ein
  mindestens siebenstelliges Commit-Präfix sein und **genau** zum Namen der
  Kandidaten-Verifier passen; hierfür denselben `SHORT` wie beim Rollout nutzen.
  `scripts/verify-wave-e-postrollout-<short>.py` und
  `scripts/verify-pending-corrections-<short>.py` müssen reguläre Dateien sein,
  keine Symlinks. Einen generischen Pending-Verifier gibt es nicht als Fallback.
- `candidate_started_utc` ist der vor dem ersten Kandidatenstart erfasste
  UTC-Zeitpunkt. Er muss gültig (`Z` oder `+00:00`) und darf nicht in
  der Zukunft sein. Der Wrapper übergibt ihn unverändert als `--since` an den
  gepinnten Pending-Verifier. Die Ausgabe dokumentiert Bindung und Zeit unter
  `rollout_binding`, beim Pending-Gate außerdem `since` und `since_source`.
  Der Wrapper vergleicht Manifestfelder, authentifiziert aber nicht die Herkunft
  des Manifests; diese muss anhand des geschützten Rollout-Ergebnisses separat
  geprüft werden.
- Ungültige oder fehlende Bindung, Slug-Dateien oder Kandidaten-Verifier ergeben
  Exit 2 und `ok: false`, bevor SQLite geöffnet oder ein Gate gestartet wird.
  Ein geprüfter roter Befund ergibt Exit 1. Für Erfolg braucht die Nachprüfung
  Exit 0 und `ok: true`: Geo- und anwendbare Einzelprüfungen müssen stimmen, der
  Kandidaten-Wave-E- und der Pending-Verifier jeweils Exit 0 **und** JSON
  `ok: true` liefern. Die historische Wave-E-Ausgabe `6b3da663` ist nur
  diagnostisch, sofern sie nicht selbst der Kandidat ist.
- Der Rollout wartet auf einen nach Kandidatenstart begonnenen und abgeschlossenen
  Ingestion-Lauf mit Status `ok`, `partial` oder `warning`. Die Abfrage prüft
  ID, Zeiten und Status, **nicht den Auslöser**: Auch ein erzwungener Lauf kann
  diese technische Bedingung erfüllen. Der reguläre Scheduler-Ursprung muss
  deshalb separat sichergestellt und nachgewiesen werden; ein Force-Ingest ist
  kein zulässiger Ersatz. Auch ein normaler Lauf belegt nicht, dass jeder
  betroffene Händler bereits an der Reihe war. Für händlerspezifische Nachweise
  deren reguläre Scheduler-Phase abwarten; keine manuelle DB-Korrektur als Ersatz.
- Auch bei `verified_maintenance_retained` und grüner Nachprüfung bleibt die
  Maintenance bestehen. Weder der Rollout noch der Wrapper geben damit den
  öffentlichen Verkehr frei; dafür sind alle erforderlichen separaten Prüfungen
  und eine koordinierte Entscheidung nötig.

## Bedeutung der Slug-Dateien

| Werkzeug / Variable | Inhalt der JSON-Datei |
|---|---|
| `rollout.py`: `RELEASE_TARGET_SLUGS` | Der effektive Seed-Delta-Scope aus der freigegebenen Probe, nicht nur eine Stichprobe. Die aktuelle Skriptfassung verlangt genau die 72 eindeutigen Slugs aus `effective_delta.changed_rows`. |
| `post_rollout_check.py`: `RELEASE_TARGET_SLUGS` | Geo-Clear-Slugs, für die beide Koordinaten leer sein müssen; **nicht** der gesamte effektive Release-Scope. |
| `post_rollout_check.py`: `RELEASE_GEO_SLUGS` | Weitere Geo-Clear-Slugs, im Beispiel die separat zusammengestellte Essen-Liste. Auch hier müssen beide Koordinaten leer sein. |

Die angegebenen Dateipfade sind Beispiele, keine automatisch erzeugten oder
inhaltlich geprüften Listen. Für die Nachprüfung sind **beide** Dateien Pflicht;
jede muss ein JSON-Array gültiger Slug-Strings enthalten. Der Wrapper prüft die
Vereinigung beider Listen auf vorhandene Zeilen mit `lat` und `lon` jeweils
`null`; er ermittelt oder prüft die Vollständigkeit des beabsichtigten
Geo-Clear-Scopes nicht selbst. Auch leere Arrays sind technisch zulässig und
beweisen keine Abdeckung. Verwendet man stattdessen den gesamten Delta-Scope,
können korrekt vorhandene Koordinaten `geo_cleared_ok: false` auslösen.

### Separate Nachweise

Der Wrapper startet den gepinnten Wave-E- und Pending-Verifier sowie den oben
beschriebenen historischen diagnostischen Wave-E-Lauf. Er startet **weder** den
Release-Delta-Verifier noch die händlerspezifischen MKM- und PUR-Verifier.
Soweit der freigegebene Kandidat sie erfordert, sind diese zusätzlich und
read-only nach ihren jeweiligen Voraussetzungen auszuführen:

- `python3 scripts/verify-release-delta-<short>.py`, wenn ein Delta-Verifier erzeugt wurde.
- `python3 scripts/verify-mkm-release.py --since '<candidate_started_utc>'` nach dem
  passenden normalen MKM-Scheduler-Lauf; auch den für den Kandidaten geprüften
  Oracle- und Quellenstand berücksichtigen.
- `python3 scripts/verify-pur-bonn-cutover.py --before-db '<backup_dir>/pre-upgrade/public.db'
  --rollout-at '<candidate_started_utc>'` mit dem echten, geschützten
  Public-Backup desselben Rollouts und dessen tatsächlichem Startzeitpunkt.
  Herkunft von Backup und Zeitpunkt separat prüfen; siehe die historischen
  [PUR-Verifier-Hinweise](../../research/pur-postrollout-verifier-20261209.md).

Für MKM und PUR ist `candidate_started_utc` unverändert dem tatsächlichen,
wie oben geprüften Rollout-Manifest zu entnehmen; die Verifier selbst
authentifizieren die Herkunft dieser Eingaben nicht.

Grüne Wrapper-Ergebnisse ersetzen keine dieser jeweils erforderlichen Prüfungen.

## Dateien

| Datei | Aufgabe |
|---|---|
| `run_cycle.sh` | Export → Build → Tests → private Probe → Erwartungs-Manifeste → Verifier-Pins |
| `make_wave_e_expectations.py` | release-gepinntes Wave-E-Erwartungs-Manifest aus der privaten Probe |
| `pin_digests.py` | verankert Manifest-/Digest-/Commit-Konstanten im Verifier und liest sie zurück |
| `install_wave_e_verifier.py` | erzeugt den release-gepinnten Wave-E-Verifier und seinen Vertragstest aus den Vorlagen (`scripts/*-SHORT.py`) |
| `rollout.py` | Backup, Binärtausch, Neustart, Health-Check, Post-Rollout-Lauf |
| `post_rollout_check.py` | read-only Nachprüfung nach dem Rollout |
| `wave_gate.py` | Owner-Gate der Recherche-Wellen (Dossier-Form) |
| `revise_wave_e_pin.py` | revidiert die Wave-E-Pin-Basis nach einer Welle, die Scope-Zeilen verbessert hat (mit Selbstprüfung gegen die private Probe) |
| `pin_pending_corrections.py` | pinnt das Gate `verify-pending-corrections.py` auf einen Release (eigene Erwartungsdatei + Gate-Kopie) |

## Grundsätze

- **Keine direkten SQL-Produktionsschreibzugriffe:** Rollout und Post-Rollout-
  Prüfer öffnen Produktionsdatenbanken lesend mit `mode=ro` und
  `PRAGMA query_only=ON`. Der Rollout selbst ist **nicht read-only**: Nach
  Freigabe stoppt und startet er den Dienst, ersetzt Binaries, härtet Modi
  privater DB-Dateien und schreibt geschützte Backups sowie einen Lock unter
  `/run`. Die gestartete Anwendung kann reguläre Migrationen und Ingestion
  ausführen; das ist keine Erlaubnis für manuelle DB-Korrekturen.
- **Fail closed:** Ein Seed-Delta, das nicht vollständig aus den Dossiers erklärbar ist, bricht den
  Zyklus ab (`unexplained_changes`). Store-Migrationen prüfen ihre Population, bevor sie löschen.
- **Nachvollziehbarkeit:** Pins beziehen sich auf die tatsächlich erzeugten und
  geprüften Bytes. Absolute Pfade und Zeitstempel in Manifesten garantieren
  keine byte-identischen Ergebnisse bei wiederholten Aufrufen.
- **Vor dem Rollout** steht die Pre-Deploy-Freigabe für **exakt** den geprüften Commit, den
  Seed-Bestand und die Release-Binaries. Nach dem Rollout wird der Post-Rollout-Verifier mit dem
  tatsächlichen Rollout-Zeitpunkt read-only ausgeführt.

## Private Schema-Umstellung

Der gehärtete Rollout verlangt zusätzlich eine explizite, root-eigene
`0600`-Freigabedatei. Sie bindet Commit/Tree, Probe-Manifest, beide Binaries,
Workspace-Testlog, effektive Slug-Liste und den SHA-256 des tatsächlich
ausgeführten Rollout-Skripts. Der Release-Zyklus erzeugt diese Freigabe nicht.
Die Slug-Liste muss den **gemessenen effektiven Seed-Delta-Scope** abdecken,
nicht nur die anfängliche Regressionsstichprobe.

Vor dem ersten Stop müssen die scoped nginx-Entry-Points das Maintenance-Flag
auswerten und öffentliche Prüfungen HTTP 503 ergeben. Das Flag enthält den
vollen freigegebenen Commit. Ein exklusiver Release-Lock bleibt bis zum Ende
gehalten; `KillMode=control-group` muss alle privaten App-Schreiber stoppen.
Erst danach folgen WAL-sichere Backups und der Binärtausch.

Das Skript entfernt weder auf Erfolg noch bei Fehler das Maintenance-Flag.
Vor Freigabe des Verkehrs müssen die migrierten Datenbanken mit dem passenden
geschützten Benutzernamenschlüssel gesichert und alle erforderlichen
Post-Rollout-Prüfungen read-only grün sein. Es gibt keinen automatischen
Produktionsdatenbank-Restore. Ein Restore älterer Kontodaten außerhalb des
eingefrorenen Fensters kann Löschungen/Widerrufe rückgängig machen.

**Stand 09.12.2026:** Die zunächst auf `316f7396` gebundene Implementierung ist
noch kein ausführbarer Produktionsauftrag. Dieser Kandidat ist wegen zweier
Seed-Befunde gesperrt. Nach deren Korrektur müssen Kandidat, Testzahlen, Scope
und operative Pins neu geprüft werden; keine Freigabedatei für `316f7396`
erstellen. Die Bedienlogik ist synthetisch zu testen und unabhängig zu prüfen,
bevor sie für einen korrigierten Kandidaten freigegeben wird.
