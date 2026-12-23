# MC-Schrott: Decken die deklarierten Release-/Probe-Scope-Bindungen die sechs korrigierten Dossiers ab?

**Statischer Befund, 23.12.2026 · fester Commit `5650159651aa07431a9efdb4823226714026c610`.**
Geprüft wurde ausschließlich, ob die im Repository deklarierten Release-/Probe-Scope-Bindungen
die sechs inzwischen korrigierten MC-Schrott-Dossiers überhaupt abdecken. Ausgang: Die
aktuellen main-Dossiers sind Quelle für Nicht-Live-Fakten; ein neuer Kandidat, Build oder
Rollout ist nicht freigegeben. Gelesen wurden nur öffentliche Repo-Dateien am genannten Commit
(`git show` / `git grep` auf den Commit); Änderungen im Arbeitsbaum blieben außerhalb der
Betrachtung. Keine Tests, Builds, Probe- oder Release-Skripte
ausgeführt, keine Pins geändert, keine Git-Schreibzugriffe, keine Hostkonfiguration, keine
privaten Artefakte, keine Produktion. Dieser Bericht behauptet keine Laufzeit- oder
Freigabewirkung.

## Gegenstand: die sechs korrigierten Dossiers

| Dossier am Commit | `opening_hours` | Korrekturcommit |
|---|---|---|
| `dossiers/bb/bb-brandenburg-an-der-havel-mc-schrott-annahmestelle.md:11` | Mo-Fr 09:00-17:30 (1. Dezember bis Ende Februar 09:00-17:00), Sa 09:00-12:30, So und gesetzliche Feiertage geschlossen | `6f8f6254` |
| `dossiers/bb/bb-nauen-mc-schrott-annahmestelle.md:13` | Mo-Fr 10:00-16:00, Sa/So und gesetzliche Feiertage geschlossen | `6f8f6254` |
| `dossiers/bb/bb-rathenow-mc-schrott-annahmestelle.md:11` | wie Brandenburg | `6f8f6254` |
| `dossiers/bb/bb-werder-ot-plotzin-mc-schrott-annahmestelle.md:11` | wie Brandenburg | `6f8f6254` |
| `dossiers/bb/bb-kloster-lehnin-ot-reckahn-mc-schrott-annahmestelle.md:13` | Mo-Fr 08:00-16:00, Sa/So und gesetzliche Feiertage geschlossen | `3482b04a` |
| `dossiers/mv/mv-rostock-mc-schrott-rostock.md:11` | Mo-Fr 09:00-17:30 (1. Dezember bis Ende Februar 09:00-17:00), Sa 09:00-12:30, So und gesetzliche Feiertage geschlossen | `56501596` |

Die sechs Slugs stehen als Konstanten im Handler-Modul
(`crates/ingestion/src/traders/handlers/mc_schrott.rs:73–81`); das ist keine
Release-/Probe-Scope-Bindung.

## Deklarierte Scope-Bindungen am Commit

| Bindung | Quelle | Deklarierter Scope | MC-Schrott-Slugs enthalten? |
|---|---|---|---|
| Rollout-Pins | `scripts/release/rollout.py:41–46` | `COMMIT`/`TREE`/`SHORT` = `f7ebbb9e…` / `9377db58…` / `f7ebbb9e`; `INCOMPATIBLE_HISTORICAL_COMMIT` = derselbe Commit | — |
| Rollout-Block | `scripts/release/rollout.py:171–172` | bricht für genau diesen historischen Commit bedingungslos ab | — |
| Rollout-Zielscope | `scripts/release/rollout.py:238–244` (Manifestbindung `:200–201`) | genau 72 eindeutige Slugs, gleich der Menge aus `effective_delta.changed_rows` des privaten, an f7 gebundenen Manifests | im Repo-Beleg (Zeile darunter) nein; privates Manifest hier nicht einsehbar |
| Release-Delta-Erwartungen f7 | `scripts/release-delta-f7ebbb9e-seed-expectations.json:3–5,20,94` | 72 `scope_slugs` („exactly the 72 trader rows this release changes") | nein (0 von 6) |
| Wave-E-Erwartungen f7 | `scripts/wave-e-f7ebbb9e-seed-expectations.json:3–4,20` | 60 Wave-E-Slugs | nein |
| Pending-Erwartungen f7 (Archiv) | `scripts/pending-corrections-f7ebbb9e-seed-expectations.json:2–5` | 7 Händler | nein |
| Pending-Gate (Seed-Teil) | `scripts/verify-pending-corrections.py:26–43` | `CLEARS` (5) + `GOTHA` + `PORTAL`; Erwartungsdatei `pending-corrections-eadaf8c6-seed-expectations.json` mit `release_commit` `1464a7ac…` | nein |
| Probe-Zielscope (Default) | `scripts/probe_release.py:74–87` | neun Slugs („The nine dossier corrections this release carries") | nein |
| Probe-Zielscope (Override) | `scripts/probe_release.py:89–97`, `scripts/release/run_cycle.sh:18,153` | Slug-Datei (`PROBE_TARGET_SLUGS_FILE`), deren Pfad der Aufrufer wählt | kein MC-bezogener Aufruf oder Datei-Pin am festen Commit belegt |
| Post-Rollout-Nachprüfung | `scripts/release/post_rollout_check.py:13,20–22,25–36` | deaktiviert, liest keine Release-Eingaben | kein Scope |
| Pin-Erzeuger Pending-Gate | `scripts/release/pin_pending_corrections.py:78–79` | verweigert historische f7-Artefakte | — |

`scripts/release/README.md:6–12` hält fest, dass kein Kandidat freigegeben ist; `:430–449` und
`:583–589` beschreiben die f7-Bindung und die 72-Slug-Regel als nicht auf neue Kandidaten
übertragbar.

## Konkrete Abweichungen

1. **Keiner der untersuchten Pins bindet einen Commit mit den Korrekturen.** Die 312 verschiedenen
   literalen `release_commit`-Werte unter `scripts/` am festen Commit enthalten weder `6f8f6254` noch
   `3482b04a` oder `56501596` noch einen Nachfahren davon. Jüngster gepinnter Release-Commit
   ist `f7ebbb9e…` (106 Commits vor dem festen Commit, 104 vor dem ersten Korrekturcommit).
   Für die sechs Dossiers existiert damit keine deklarierte Kandidaten-Scope-Bindung.
2. **Die vier `*-seed-expectations.json` unter `scripts/` mit den MC-Slugs sind
   historisch und tragen die Vorkorrekturwerte.**
   - `scripts/release-delta-ac80f50-seed-expectations.json` (`:3–5`),
     `scripts/release-delta-c1359c2-seed-expectations.json`,
     `scripts/release-delta-dcb80c9-seed-expectations.json`: je genau die sechs MC-Slugs, aber
     im alten Stundenstand, z. B. Brandenburg `:38` „Mo-Fr 9:00-17:30, Sa 9:00-12:30",
     Reckahn `:63` „Mo-Fr 8:00-16:00", Nauen `:88` „Mo-Fr 9:00-16:00", Rostock `:163`.
   - `scripts/release-delta-f7c962d6-seed-expectations.json`: 153 Slugs, davon zwei
     MC-Slugs (Reckahn `:1791`/`:1799`, Nauen `:2415`/`:2423`) mit denselben alten Werten.
   Diese Pins sind an ältere Commits und Trees gebunden und widersprechen den jetzigen
   Dossierwerten; sie sind kein Abnahmenachweis für die Korrekturen.
3. **Der gepinnte Rollout-Scope schließt MC aus und ist zusätzlich blockiert.** Der im Repo
   sichtbare Scope-Nachweis zu f7, die 72 Slugs in
   `scripts/release-delta-f7ebbb9e-seed-expectations.json:20`, enthält keinen MC-Slug; das
   private Manifest selbst ist hier nicht einsehbar. `scripts/release/rollout.py:171–172`
   blockiert f7, und `rollout.py:2–8` sowie `scripts/release/README.md:439–441` verlangen für
   einen anderen Kandidaten eine separat geprüfte Skriptfassung mit neuen Pins.
4. **Der Probe-Zielscope ist am festen Commit nicht auf MC gebunden.** Der Default
   (`scripts/probe_release.py:74–87`) nennt neun andere Slugs; ein abweichender Zielscope
   wird aus der vom Aufrufer benannten Datei gelesen (`scripts/release/run_cycle.sh:18,153`).
   Daraus folgt weder, wo eine künftige Datei liegt, noch eine Begrenzung des eingebetteten
   Seeds oder des gemessenen Delta-Scopes auf diese Zielmenge.

## Ehrlicher Nichtbefund

- Ob der **gemessene** effektive Delta-Scope eines künftigen Kandidaten die sechs Zeilen
  enthielte, ist statisch nicht entscheidbar: `scripts/make_release_delta_expectations.py:36,77`
  leitet `scope_slugs` aus `effective_delta.changed_rows` einer privaten Probe ab. Dazu wurde
  hier nichts behauptet und nichts ausgeführt.
- Die 72-Slug-Liste des Rollouts selbst liegt im privaten Manifest bzw. in der privaten
  Zieldatei; im Repo sichtbar sind nur die Bindungsregel (`rollout.py:238–244`) und die
  f7-Erwartungsdatei.
- Die Seed-Einbettung ist nicht die Lücke: `bb` und `mv` gehören zu den eingebetteten
  Bundesland-Dateien (`crates/ingestion/src/seed_traders.rs:221–222`; gespiegelt in
  `scripts/probe_release.py:1225–1227`). Das ist keine Release-/Probe-Scope-Bindung und sagt
  nichts über Laufzeit oder Produktion aus.

## Folgerungen für die Prüfung

- **Formvergleich:** Als Basis **vor** den Korrekturen dient der Elterncommit der ersten
  Korrektur `a58dae7842f2dcabb93d5e86ccda07bcc394f5d5` statt `HEAD`
  (`scripts/release/README.md:31–37`). `scripts/release/wave_gate.py:21,117–132` vergleicht
  diese Basis aber mit dem **Arbeitsbaum** einschließlich ungetrackter Dossiers. Für einen
  festen MC-Vergleich sind deshalb zusätzlich der Diff beider Commitstände und die
  Gleichheit der sechs geprüften Dateien mit dem Endcommit zu kontrollieren. Zum späteren,
  vom statischen Befund getrennten [Formvergleich](checkin-20261223-1617-owner.md#konkrete-arbeit-am-mc-release-scope)
  gehörten auch Dossiers außerhalb der MC-Gruppe.
- **Probe-Zielmenge und effektives Delta nicht gleichsetzen.** `run_cycle.sh:18,153`
  verlangt eine Zieldatei; für die ausdrückliche Nachverfolgung der MC-Korrekturen sollte
  die spätere geprüfte Zielmenge alle sechs Slugs enthalten, gegebenenfalls zusammen mit
  weiteren Korrekturfällen. Die Datei beschränkt aber weder Seed noch Delta: Der Seed wird
  aus allen 16 erzeugten Bundesland-Dateien geladen (`probe_release.py:1217–1240`), und
  `before`/`after` umfassen ohne Slug-Filter den Händlerbestand (`:1365–1367`). Erst dessen
  Vergleich erzeugt `effective_delta.changed_rows`; daraus liest der Erwartungserzeuger
  seine Slugs (`make_release_delta_expectations.py:36,77`). Das Manifest hält beide Mengen
  ausdrücklich getrennt (`probe_release.py:1267–1272`).
- **Abdeckung muss feldbezogen nachgewiesen werden.** Die Zielzeilen-Projektion in
  `production_state` enthält nicht einmal `opening_hours` (`probe_release.py:1162–1171`);
  auch die Query-Worker-Leseprobe über die **Delta-Slugs** lässt dieses Feld aus
  (`:1381–1403`). Eine Sechs-Slug-Datei allein prüft somit keine Stundenübernahme.
  Der Erwartungserzeuger liest dagegen `opening_hours` aus dem geprobten Nachzustand
  der geänderten Zeilen (`make_release_delta_expectations.py:20–23,52–61`). Das ist
  kein unabhängiger Sollwert. Später sind die Dossiers, die erzeugten Seedwerte,
  Vor-/Nachzustände aller sechs Stundenfelder und die kandidatenbezogenen Erwartungen
  gesondert zu vergleichen. Bereits korrekte Zeilen können außerhalb des effektiven Deltas
  liegen; ein fehlender Delta-Eintrag beweist für sich keinen Fehler.
- **Kein grüner Vollabgleich aus diesem Code.** `evaluate_effective_delta` zählt die
  ausgewählten Spalten, setzt aber `full_audit_implemented` und
  `all_changes_explained_by_seed` ausdrücklich auf `False`
  (`probe_release.py:830–844,918–931`). Bereits `scripts/release/run_cycle.sh:323–325`
  verlangt **beide** sowie `partial_projected_seed_check_ok` als `True`. Das sperrt den
  Zyklus vor den Wave-E-Erwartungen (`:332–338`), den Release-Delta-Erwartungen bei
  nichtleerem Delta (`:351–370`) und den Pending-Pins (`:373–378`). Der Rollout selbst
  verlangt ebenfalls `all_changes_explained_by_seed=True` (`rollout.py:230–231`). Eine
  Zieldatei behebt keine dieser Sperren.

**Owner-Nachprüfung:** Die zitierten Skripte wurden gegen den festen Commit abgeglichen.
Die Pin-Inventur bestätigt 895 literale `release_commit`-Vorkommen mit 312 verschiedenen
Werten unter `scripts/`, sämtlich vor der ersten MC-Korrektur; jüngster Pin und die vier
MC-haltigen `*-seed-expectations.json`-Dateien stimmen mit dem obigen Befund überein.
Die zunächst behauptete notwendige Wirkung der Zieldatei auf Seed-/Delta-Abdeckung ist
hiermit korrigiert. Die statische Prüfung und der getrennte Dossier-Formvergleich sind
keine Projekt-/Seed-Tests. Kein Release-Zyklus, keine neue Kandidatenbindung, Freigabe
oder Produktionsaussage.
