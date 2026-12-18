# Zeitbindung der Post-Rollout-Nachprüfung – 18.12.2026

[rollout.py](../scripts/release/rollout.py) schreibt `candidate_started_utc` für den ersten Kandidatenstart in sein `manifest.json`. Nur das finale `status: "verified_maintenance_retained"` belegt den technischen Abschluss **unter beibehaltener Maintenance**. Der Erzeuger hat kein Feld `production_cutover_completed`; Zwischenstände und Fehlermanifeste sind keine gültigen Eingaben. Auch eine grüne Nachprüfung ist keine Public-Freigabe.

`RELEASE_ROLLOUT_MANIFEST` muss auf dieses tatsächliche Ergebnismanifest zeigen. `release_source_commit` und `release_source_tree` müssen mit den vollständigen `RELEASE_COMMIT`/`RELEASE_TREE` übereinstimmen, `RELEASE_SHORT` mit dem Commit-Präfix. Der Start muss ein gültiger UTC-Zeitpunkt (`Z` oder `+00:00`) sein und darf nicht in der Zukunft liegen. Fehlende oder ungültige Eingaben (einschließlich der Geo-Sluglisten) oder fehlende Kandidaten-Verifier ergeben Exit 2 und `ok: false`, bevor SQLite geöffnet oder ein Gate gestartet wird.

Der Pending-Verifier für `RELEASE_SHORT` erhält den unveränderten Startwert als `--since`. Es gibt keinen generischen Fallback. Das JSON zeigt Manifestpfad, Status, Pins und Zeit in `rollout_binding`; das Pending-Ergebnis nennt `since` und `since_source`. Ein Gate ist nur mit Exit 0 und booleschem `ok: true` grün; die historische Wave-E-Ausgabe bleibt diagnostisch. Die Prüfung bindet die Felder des angegebenen Manifests, authentifiziert dessen Herkunft aber nicht.

## Synthetischer CLI-Nachweis

```sh
TMPDIR=/tmp/opencode python3 -B -m unittest -v scripts.release.tests.test_post_rollout_check
```

- **RED:** Der Pending-Aufruf erhielt den alten fixen Cutoff statt der Fixture-Zeit. Ein fehlendes Manifest oder fehlender Kandidaten-Pin ließ SQLite-Zugriff zu; ein Gate mit Exit 7 und `ok: true` ergab fälschlich Gesamtexit 0. Ein doppelt belegter Status konnte den Fehlerstatus überschreiben.
- **GREEN:** 10 Tests bestanden. Beide UTC-Schreibweisen kommen unverändert am gepinnten Gate an. Fehlende, nicht passende oder ungültige Eingaben (einschließlich früherer und fehlgeschlagener Status sowie Zukunftszeit) blockieren ohne SQLite- oder Gate-Ereignis. Exit 7 mit `ok: true` macht beide erforderlichen Gates im jeweiligen Test rot.
- **Read-only:** Byteidentische CLI-Kopie mit separatem Aufrufverzeichnis, synthetischer SQLite-Datei und Gate-Stubs. Der Test beobachtet `mode=ro` und `PRAGMA query_only=ON` vor den Abfragen; die Datenbankbytes bleiben identisch. Keine Produktionsdatenbank, kein Netzwerk, kein Service, kein Deploy, kein Cargo und keine Commits.

Arbeitsbasis: `f7ebbb9e851e77e013e1dde32374da728826bb9c`. SHA-256 der geprüften Arbeitsdateien:

| Datei | SHA-256 |
| --- | --- |
| `scripts/release/post_rollout_check.py` | `7da916aae488bc99f50f112c37189807d7f7350c40ed8e8da7f813f2256c2664` |
| `scripts/release/tests/test_post_rollout_check.py` | `89257b4c9be9a32e21c1ef6062bf1a095415393803f6886f80f1d6796d3952a2` |
