# Release-Werkzeuge

Die Werkzeuge für den Release-Zyklus liegen hier **versioniert** (vorher nur unversioniert
unter `target/next-release/`, was den Ablauf nicht reproduzierbar machte).

**Stand 18.12.2026:** Kein Kandidat ist freigegeben. Der gepinnte Rollout blockiert
seinen historischen Kandidaten `f7ebbb9e` bedingungslos; für ihn darf keine
Freigabedatei erstellt werden. Die Post-Rollout-Nachprüfung und die
schedulerabhängigen separaten Gates lassen keinen Release-Nachweis zu (fail-closed).
Diagnose und `verified_maintenance_retained` geben keinen öffentlichen Verkehr frei.
Dafür ist nach den erforderlichen separaten Prüfungen eine **explizite separate
Traffic-Freigabe** nötig (siehe [Separate Nachweise](#separate-nachweise)).

## Ablauf

Die Platzhalter in den folgenden Beispielen müssen durch die für den jeweiligen
Schritt geprüften Kandidatenwerte und Dateien ersetzt werden; sie sind keine
Ausführungsfreigabe. Einen Release-Zyklus nur nach Erfüllung seiner vorgesehenen
Review-, Vorbereitungs- und Speichervoraussetzungen starten. Der spätere Rollout
braucht eine separate Freigabe für die exakt geprüften Artefakte. Alle Aufrufe
erfolgen aus der Repo-Wurzel.

Die folgenden vorbereitenden Schritte sind von den deaktivierten Nachprüfungsgates
unabhängig; auch sie sind keine Ausführungsfreigabe:

```bash
# 1) Kandidat bauen: Export des Commit-Baums, Release-Build, Tests, private Probe,
#    Wave-E- und Release-Delta-Erwartungen, Verifier pinnen
bash scripts/release/run_cycle.sh '<commit>' '<short>' /tmp/opencode/release-targets-next.json

# 2) Owner-Gate über die geänderten Dossiers (Overwrite-Scan, Enum-, Deep-Link-/
#    Emdash-Check, Notenformat)
python3 scripts/release/wave_gate.py '<basis-commit-vor-den-dossieränderungen>'
```

Für bereits committete Dossieränderungen nicht deren `HEAD` als Basis verwenden:
Ein Gate über null Dossiers wäre kein erneuter Nachweis dieser Änderungen.

`run_cycle.sh` prüft vor dem Export mit `df --output=avail -B1` bytegenau:
**8 GiB (8.589.934.592 Bytes)** auf dem Root-Dateisystem und
**2 GiB (2.147.483.648 Bytes)** im Temporärverzeichnis. Das Skript bricht mit
Exit 1 ab, wenn eine Schwelle unterschritten wird oder der verfügbare Platz
nicht eindeutig ermittelt werden kann. Die Messung im Owner-Check-in vom
18.12.2026 ab 03:31 UTC lag mit **7.990.800.384 Bytes** unter der Root-Schwelle.
Das Erreichen der Schwellen allein startet oder autorisiert keinen
Release-Zyklus. Vor der Platzprüfung sperrt `run_cycle.sh` das gemeinsame
Checkout-Verzeichnis exklusiv mit `flock --nonblock` (Linux, util-linux).
Die Shell hält den Deskriptor über den gesamten Zyklus offen. Die Sperre gilt
für **alle Kandidaten** auf demselben Verzeichnis-Inode. Bei belegter oder
nicht verfügbarer Sperre bricht das Skript vor dem Export mit Exit 1 ab.
Es gibt keine Sperrdatei zu löschen. Vererbte offene Deskriptoren können die
Sperre über das Ende der Shell hinaus halten.

Die Sperre ist kooperativ: Andere Checkouts, ältere Skripte und manuelle
Aufrufe einzelner Schritte sind separat gegen Überlappung abzusichern.
Sie ersetzt weder die Rollout-Sperre noch den Nachweis der Writer-Exklusivität.
Der Zyklus erzeugt keine Freigabedatei für den Rollout.

### Kandidatenbindung und Ergebnis

#### Private Seed-Probe: zwei Übergänge, keine Freigabe

[`probe_release.py`](../probe_release.py) vergleicht bei einem bereits befüllten
v19-Katalog die private Ausgangskopie mit dem archivierten Erstzustand und diesen
mit dem Zweitzustand. Beide Starts verwenden dasselbe Arbeitsverzeichnis. Eine
Änderung beim ersten Start bleibt damit sichtbar, auch wenn sie beim zweiten
rückgängig gemacht wird. `seed_table_deltas` im privaten Manifest enthält je
Tabelle die geprüften Spalten, die Zeilenzahl, die Zähler pro Übergang und Feld
sowie die drei Werte aus `sqlite_sequence`. Der Vergleich liest SQLite-Werte
mit Typ, ohne JSON neu zu formatieren. IDs, Slugs und ihre Zuordnung müssen
stabil bleiben; ein neuer Katalog oder eine Migration braucht eine eigene Prüfung.

- **Materialien:** Das Profil setzt einen Bestand ohne zusätzliche Altzeilen
  außerhalb des Katalogs voraus. Von acht Spalten muss sich in jeder Zeile genau
  der SQL-Text von `updated_at` ändern. Der neue gemeinsame UTC-Zeitstempel mit
  neun Nachkommastellen muss im jeweiligen Fenster `started_utc` bis `stopped_utc`
  liegen. Dieses umfasst den Prozessstart bis zum Ende, nicht nur den Seed-Aufruf.
  Der alte Text wird nicht als Zeitpunkt interpretiert. Zusätzlich verlangt
  `material_catalog_check` in allen drei Zuständen dieselben Slugs wie im
  `MATERIAL_CATALOG` des Kandidaten und für jeden Slug exakt die SQL-TEXT-Werte
  `name_de`, `category`, `unit` und `description`. So fällt auch ein unverändert
  falscher Materialname auf. Die IDs sind datenbankspezifisch; weder sie noch
  `extra_json` werden aus dem Rust-Katalog abgeleitet.
- **Händler:** Alle 28 regulären Spalten sowie vorhandene `accepts_dropoff` und
  `accepts_pickup` werden verglichen. Beim ersten Start bleiben `first_seen_at`,
  `website_checked_at` und die Altspalten erhalten. Geänderte Zeilen müssen den
  neuen Material-Zeitstempel, `country='DE'` und zwei NULL-Mengengrenzen tragen.
  Ein Wechsel nur des Zeitstempels reicht nicht: `extra_json`, GEO oder ein
  explizit löschbares Feld muss sich ändern. Das beweist noch keinen konkreten
  Schreibgrund. Für unveränderte Zeilen wird keine Umschreibung verlangt. Beim
  zweiten Start müssen alle Werte gleich bleiben. Zusätzlich muss das Seed-Log
  zuerst die Zahl geänderter Händler und dann **0** geschriebene Händler melden.
- **Sequenzen:** Das Profil verlangt die heutige AUTOINCREMENT-Deklaration und
  je Tabelle genau einen ganzzahligen Sequenzstand mindestens auf Höhe der
  größten ID. Der Anstieg je Übergang muss zur Zahl geänderter Zeilen passen.
  0 Händlerwrites bedeuten nicht 0 Datenbankschreibvorgänge.

`verified_price_relations` ergänzt den Rohvergleich innerhalb jedes der drei
privaten Zustände. Für jede Preis- und Annahmezeile müssen die ganzzahligen
Händler- und Material-IDs auf vorhandene Zeilen verweisen. Jeder Current-Zeiger
muss eine gespeicherte Preis-ID referenzieren und denselben Händler, dasselbe
Material und dieselbe Variante (SQL-TEXT, binär verglichen) nennen. Auch ein
in allen drei Zuständen identisch falscher Verweis bricht die Probe vor der
Händlerprojektion, der Worker-Abfrage und einem neuen Manifest ab. Ausgegeben
werden nur die geprüften Zeilenzahlen je Tabelle und Zustand. Historische
Preise brauchen keinen Current-Zeiger. Weder die Aktualität des referenzierten
Preises noch die sachliche Berechtigung der Annahme oder die Integrität der
gesamten Datenbank werden damit bestätigt. Der Nachweis setzt voraus, dass die
privaten Zustände zwischen den Prüfungen nicht anderweitig verändert werden.

Die [historische Bestandsausnahme](../../research/checkin-20261016-0900-owner-disposition.md)
für 24 Annahmen ohne Elternhändler `15757` galt nur für den dort gebundenen
Diff. Die v19-Probe enthält dafür keine Ausnahme: Solange diese Zeilen in der
Ausgangskopie stehen, bricht sie ab und schreibt kein neues Manifest.

Die Sollwerte für Materialien stammen aus dem Git-Blob von
`crates/ingestion/src/pipeline.rs` im aufgelösten Commit, nicht aus einer der
Datenbanken. Die Probe vergleicht den Blob ohne Git-Replacement-Objects mit den
Bytes der Datei im Quelltextexport. Sie liest ausschließlich die unterstützte
Rust-Literalform der Konstante; neue Syntax muss separat geprüft werden. Der
Prüfblock nennt Commit, Pfad, SHA-256 der Quelldatei und des kanonischen
Katalogs sowie die Zahl geprüfter Zeilen je Zustand. Das ist keine Prüfung des
ausgeführten Rust-Codes oder der im Server-Binary eingebetteten Werte:
`binary_catalog_binding_verified` bleibt `false`.

Die separate Händlerprojektion liest die 16 nichtleeren Bundesland-JSON-Dateien aus
**einem** Cargo-Ausgabeordner unter `release/build/` (je nach Version
`schrott-mcp-ingestion/<hash>/out/seed_traders` oder
`schrott-mcp-ingestion-<hash>/out/seed_traders`). Jeder geänderte Händler muss im
Seed vorkommen. Eine einzelne Ausgabe ist kein Beweis, dass genau diese Dateien
in der Binary stecken. Der Vergleich ersetzt weder die Bindung an den
kompilierten Materialkatalog noch die vollständige
Erklärung der ersten Händleränderungen einschließlich `seed_hash` und
[`extra_json`](../../docs/trader-seed.md). `full_audit_implemented` und
`all_changes_explained_by_seed` bleiben `false`. Strukturelle Fehler im
Rohvergleich, Katalogabweichungen, widersprüchliche Händler-Schreibzähler und fehlende Seed-Slugs
brechen die Probe vor der Worker-Abfrage und vor einem neuen Manifest ab.
Unerklärte Projektionsänderungen und Clear-Verstöße werden dagegen als Befunde
im Manifest festgehalten; sie verhindern nicht dessen Ausgabe oder die
Worker-Abfrage und sind kein erfolgreicher Freigabenachweis.
Ein früheres Manifest im selben Verzeichnis ist kein Beleg für den neuen Lauf;
einzelne Manifest-Verbraucher prüfen `seed_table_deltas` nicht selbst.

#### Händlersuche: Indexinhalt vom physischen FTS-Layout unterscheiden

`traders_fts` ist ein FTS5-Index mit externem Inhalt. Ein `SELECT` ohne `MATCH`
liest Händlerfelder aus `traders`; weder diese Zeilen noch ihre Anzahl zeigen,
welche Treffer der Index tatsächlich liefert. Auch gleich viele Wörter pro Händler
können falsche Ergebnisse für eine Phrasensuche liefern, wenn ihre Positionen
vertauscht sind. Der [Seed-Regressionstest](../../crates/ingestion/src/seed_traders.rs)
`seed_updates_search_positions_city_and_postcode_across_reopen` prüft solche
Phrasen sowie Spaltenfilter vor der Seedänderung, danach und nach dem nächsten
Open mit unverändertem Seed.

Für einen **privaten Phasenvergleich** das Originalbackup, das geprüfte Nachbild
der Altannahmenmigration und die Bilder nach erstem und zweitem Open/Seed einzeln
untersuchen. Pro Bild:

1. Die tatsächliche FTS5-Deklaration prüfen: `name, city, postcode`,
   `content='traders'`, `content_rowid='id'`, Standardtokenisierung. Bei anderer
   Deklaration nicht mit diesen Sollwerten fortfahren.
2. In einem **separaten leeren Speicherindex** `fts5(name, city, postcode)`
   anlegen. Aus `traders` genau `id, name, city, postcode` übernehmen, mit der
   tatsächlichen `id` als `rowid`. Keine Begriffe aus dem Ist-Index übernehmen;
   kein `rebuild` und keine Reparatur auf dem Prüfling.
3. Aus beiden Indizes mit `fts5vocab` im Modus `instance` alle Vorkommen als
   `(term, doc, col, offset)` in gleicher Sortierung vergleichen. Fehlende **und**
   überzählige Einträge zählen, nicht bloß Wörter, Händler oder Stichproben.
   Erst danach die Unterschiede zwischen Phasen den Änderungen der drei
   Händlerfelder gegenüberstellen. Änderungen an FTS-Schattentabellen getrennt
   ausweisen: Neue Segmente sind nicht automatisch neue Suchtreffer.

Das prüft die indexierten Wörter, Dokument-IDs, Spalten und Positionen für die
verwendete SQLite-Version. Es erklärt nicht die Herkunft der Händlerwerte und
prüft weder Ranking noch die Abfragen des Release-Workers. Dies ist eine eigene
Diagnose, kein neues automatisches Rollout-Gate und keine Ausnahme im Relationscheck.

#### Gesonderte private Übergangsprüfung: 24 verwaiste Annahmen

[`probe_orphan_acceptances.py`](probe_orphan_acceptances.py) prüft ausschließlich den
[vorgeschlagenen Altbestandsübergang](../../research/checkin-20261016-0900-orphan-acceptances-origin.md)
**vor** einem Store-Open oder Seed. Kein Aufruf aus `run_cycle.sh`, `probe_release.py`
oder dem Rollout, keine Ausnahme im Relationscheck, kein Schreibpfad und keine CLI.

- `verify_private_source(raw, sha256=...)` prüft, ob die private Ausgangskopie für
  genau diese Simulation geeignet ist. Der geordnete Fingerprint über `rowid,*`
  muss alle 24 historischen Zeilen zu `15757` treffen. Genau sie müssen im
  vollständigen `foreign_key_check` den fehlenden Händler melden. Kein weiterer
  tabellarischer `trader_id`-Bezug auf `15757`, keine Wiederanlage des alten Slugs.
  Für `434` sind ID, Slug und `first_seen_at` gebunden. Die 24 Material-ID/Slug-Paare
  müssen jüngere positive Annahmen mit gleichem Beobachtungs- und Änderungszeitpunkt,
  ohne Gültigkeitsgrenzen und ohne Artikel-Owner haben. Das ist keine Gleichsetzung
  der beiden Händler-IDs und kein Beleg heutiger Ankaufskonditionen.
- `verify_private_transition(before, after, before_sha256=..., after_sha256=...)`
  prüft die Ausgangslage erneut und verlangt danach **nur** das Fehlen dieser
  24 Vollzeilen und keine deklarierten FK-Verletzungen mehr. Beide Bilder müssen
  dem geprüften alten v19-Schema entsprechen und `integrity_check` bestehen.
  Verglichen werden die übrigen SQLite-Werte einschließlich Typen und, wo vorhanden,
  Rowids aller 14 gespeicherten Tabellen, darunter `sqlite_sequence`, die vier
  FTS-Schattentabellen und die alte Hilfstabelle `current_prices_new`. Gleichheit
  beweist weder korrekte FTS-Suchergebnisse noch gültige historische Hilfszeiger.

Beide Funktionen benötigen vertrauenswürdige, abgeschlossene, eigenständige
UTF-8-Backupbilder als `bytes` (Rollbackformat, je höchstens 256 MiB) samt getrennt
festgehaltenen SHA-256-Hexwerten. Nur in `:memory:` und `query_only` gelesen. Keine
Live-Dateien, WAL-Hauptdateien oder fremden Images verwenden. Die Pins binden die
Eingaben, nicht deren Herkunft. Erfolg gibt private Zähler und Pins zurück,
`release_authorized` bleibt `false`; bei Fehler `ValueError`. Der Vergleich zweier
Zustände belegt weder die konkrete Transaktion noch einen Writer-Ausschluss. Eine
spätere tatsächliche Migration braucht einen eigenen geprüften Ausführungspfad,
eine gesicherte und frisch gebundene Ausgangslage sowie die reguläre Freigabe.

#### Private Migrationsprobe vor dem Seed: Sicherung und Wiederholung

[`rehearse_orphan_acceptances.py`](rehearse_orphan_acceptances.py) verwendet denselben
Prüfer und dieselben Eingabegrenzen. Nur eine neu angelegte `:memory:`-Kopie wird
verändert. Kein Pfad, keine übergebene Verbindung, keine CLI, kein Rollout-Aufruf.
Die aufrufende Stelle muss Original, Zeilenarchiv, Nachbild und Beleg getrennt und
privat aufbewahren. Keines dieser Artefakte gehört ins Git-Repository.

1. `prepare_private_archive(before, before_sha256=...)` prüft das vollständige
   Ausgangsbild und liest in derselben schreibgeschützten Transaktion `rowid,*` der
   24 Altzeilen in Rowid-Reihenfolge. Das Ergebnis sind UTF-8-JSON-Bytes mit
   Formatkennung, Bild-Pin, Spaltennamen und sämtlichen Werten einschließlich
   NULL und Leertext. **Vor** der Simulation separat sichern, SHA-256 festhalten
   und wieder einlesen. Nur die Zeilen oder nur ihr Hash genügen nicht.
2. `rehearse_private_migration(before, current, before_sha256=..., archive=...,
   archive_sha256=...)` prüft Archiv-Pin und bytegleiche Neuberechnung aus dem
   Original. Beim Erstlauf muss `current` genau `before` sein. Jede der beiden
   Transaktionen prüft Bild und Vollzeilen erneut und entfernt über alle neun
   Werte nur bei weiterhin fehlendem Elternhändler genau 24 Zeilen. Der erste
   Durchgang muss sich bytegleich zurückrollen lassen. Nach dem zweiten prüft
   `verify_private_transition` beide Bilder vollständig. Rückgabe: privates
   Nachbild und Befund mit `removed_this_run=24` sowie `receipt_sha256`.
3. **Nur unmittelbar vor dem ersten Store-Open**: erneut dasselbe Original samt
   Archiv übergeben, diesmal mit dem Nachbild als `current` und dem separat
   aufbewahrten `receipt_sha256` als `completed_receipt_sha256`. Dieser Beleg
   bindet Format, Original-, Archiv- und Nachbild-Pin. Der Prüfer vergleicht
   wieder beide Bilder. Es wird keine schreibbare Verbindung benötigt; das Bild
   bleibt bytegleich, `removed_this_run=0`. `transition.removed_acceptances=24`
   beschreibt weiterhin die Differenz zum Original, nicht einen zweiten Eingriff.

Im bytegebundenen Pfad führen ein fehlender Beleg bei bereits entfernten Zeilen,
ein falscher Beleg, eine Teillöschung oder ein inzwischen verändertes Bild zum
Abbruch. Auch logisch gleiche Bilder mit anderen Headerbytes passen nicht zu
`receipt/v1`. Kein automatischer Wechsel auf einen anderen Belegtyp. Der Digest
ist keine Signatur. Die Probe beweist weder persistente Sicherung noch Ausschluss
fremder Writer, Zuordnung zu einem Release oder Wiederanlauf nach einem Store-Open.
`release_authorized` bleibt `false`.

##### Gesonderte Wiederaufnahme vor dem Store-Open

Für die künstlich geprüfte Abbruchgrenze **nach dem Übergang, vor dem Sichern des
bytegebundenen Belegs** gibt es `resume_private_migration(before, current,
before_sha256=..., archive=..., archive_sha256=...)`. Original und vorab gesichertes,
wieder eingelesenes kanonisches Zeilenarchiv bleiben zwingend. Das aktuelle Bild
muss sich vom Original unterscheiden. Die Funktion prüft die Eignung des Originals,
die Archivbindung und den **vollständigen** logischen Übergang mit
`verify_private_transition` neu. Sie
schreibt nie, wiederholt keine Löschung und gibt die übergebenen Bytes unverändert
zurück. Weder bloße Abwesenheit noch eine Teilentfernung reichen aus.

Der gesonderte `recovery_receipt` hat Format
`schrott-mcp/orphan-acceptances/recovery/v1` und die Felder `before_sha256`,
`archive_sha256`, `after_logical_sha256`. `recovery_receipt_sha256` ist der SHA-256
über dessen kompaktes UTF-8-JSON mit sortierten Schlüsseln. Der beobachtete Byte-Pin
bleibt separat in `transition.after_sha256`; er ist **nicht** Teil dieses logischen
Belegs. Die Wiederaufnahme benötigt keinen verlorenen `receipt/v1`-Digest und
behauptet nicht, ihn wiederhergestellt zu haben. Auch hier `removed_this_run=0`,
`rollback_verified_this_run=false`, `release_authorized=false`.

`probe_orphan_acceptances.logical_state_digest(raw, sha256=...)` liest ein gepinntes
Bild im selben begrenzten v19-Schema nur in `:memory:` mit `query_only`. Der Digest
enthält Schematext (`type,name,tbl_name,sql`), `user_version`, `application_id`,
`encoding` und alle 14 gespeicherten Tabellen, einschließlich `sqlite_sequence`,
FTS-Schattentabellen und `current_prices_new`. Zeilen werden nach Rowid bzw. dem
festgelegten Schlüssel der beiden WITHOUT-ROWID-Tabellen geordnet. Jede Zelle ist
mit ihrer Storageklasse markiert; BLOBs als Hex, REAL-Werte als `float.hex()`,
INTEGER-Werte als Dezimaltext. Tabellennamen, feste Projektionen und Zeilenzahlen
sind mitgebunden; Spaltendefinitionen über den Schematext, nicht laufzeitabhängige
Cursorbezeichnungen. **Nicht gebunden:** `schema_version`, Headerzähler, Rootpages,
physische Seitenlage und freier Seiteninhalt. Der logische Digest allein prüft weder
Migrationseignung noch FK-Freiheit; erst die vollständige Wiederaufnahme prüft
Original, Archiv und Übergang zusammen. Keine Aussage zu korrekten FTS-Suchergebnissen.

Dies ist eine Zustandsprüfung vertrauenswürdiger privater Bilder, kein Nachweis
einer tatsächlich ausgeführten Transaktion oder eines überstandenen Prozessabbruchs.
Ein Headerwechsel im Test belegt weder SQLite-/VFS-Crashsicherheit noch `fsync` oder
Wiederherstellbarkeit. Fehlendes Original/Archiv, Drift oder ein unbekanntes Schema
bleiben harte Abbrüche. Keine Integration in den Produktions- oder Releasepfad,
kein Writer-Ausschluss und keine Lockerung von `receipt/v1` oder Relationsprüfung.

##### Dateiprobe mit Prozessabbruch vor dem Beleg

[`execute_orphan_acceptances.py`](execute_orphan_acceptances.py) erprobt denselben
Schritt auf einer echten SQLite-Arbeitsdatei unter Linux. Kein Produktionspfad,
kein Aufruf durch die Release-Werkzeuge, keine CLI. Nur vertrauenswürdige,
abgeschlossene Rollbackformat-Kopien wie oben. Original-Pin und SHA-256 des mit
`prepare_private_archive` vorab erzeugten Archivs unabhängig aufbewahren.

1. `prepare_private_store(root)` verlangt ein eigenes Verzeichnis mit Modus 0700
   direkt unter `/tmp/opencode` und erzeugt darin einen frischen Versuch mit drei
   privaten Unterverzeichnissen. Das trennt Namen und Rollen, **nicht** Geräte,
   Berechtigungsdomänen oder Ausfallrisiken. Die aufrufende Stelle verantwortet
   Aufbewahrung und Bereinigung auch nach Abbruch.
2. `run_private_file_migration(store, before=..., before_sha256=..., checkpoint=...)`
   verlangt den leeren Versuch. Es sichert das geprüfte Original und die 24
   vollständigen Zeilen in `backup/` und liest beide Dateien zurück. Nur die neu
   angelegte `work/public.db` wird mit SQLite schreibend geöffnet (`mode=rw`,
   DELETE-Journal, `synchronous=FULL`, FK an). **Eine** Transaktion mit
   `BEGIN IMMEDIATE`, erneutem Byte- und Archivvergleich und derselben begrenzten
   Löschung wie in der Speicherprobe. Keine zusätzliche Rollbackprobe im Erstlauf.
   Nach Commit, Schließen und `fsync` auf Datei und Verzeichnis wird der vollständige
   Übergang geprüft. Erst danach bekommt `receipts/receipt.json` den strengen
   Bytebeleg. Neue Dateien werden exklusiv erzeugt, synchronisiert und zurückgelesen;
   Modus 0400 für Sicherung und Belege, 0600 für die Arbeitsdatei.
3. Der optionale vertrauenswürdige Testcallback darf nur beobachten oder den
   Prozess beenden: `after_backup` vor Anlage der Arbeitsdatei, `after_commit`
   vor der Übergangsprüfung, `before_receipt` vor der Belegablage. Ein Prozessende
   nach Commit ohne Beleg erlaubt **keinen** zweiten Erstlauf. Nur explizit
   `resume_private_file_migration(store, before_sha256=..., archive_sha256=...)`
   mit den beiden unabhängig gesicherten Pins aufrufen. Es prüft die gespeicherten
   Dateien erneut über `resume_private_migration` und schreibt ausschließlich
   `receipts/recovery.json`. Kein SQLite-Open der Arbeitsdatei, kein DML,
   `removed_this_run=0`, kein Ersatz für `receipt/v1`.

Fehlende oder zusätzliche Dateien, Journal-/WAL-/SHM-Reste, Links, andere Modi,
abweichende Pins, Teilentfernungen und bereits vorhandene Belege oder Fragmente
sperren die Wiederaufnahme. Fehler bei I/O und `fsync` bleiben Fehler, kein
automatischer Retry. Der Versuch setzt feste vertrauenswürdige Pfade und Mounts
sowie ungestörten Einzelzugriff voraus. Die Prüfungen sind Momentaufnahmen;
SQLite öffnet nach Namen. Kein Nachweis für Writer-Ausschluss, eine manipulationssichere
Versiegelung, Stromausfallfestigkeit, Wiederherstellung der Produktionsdatenbank
oder Herkunft der Dateien. `writer_exclusion_proved`, `durability_proved` und
`release_authorized` bleiben `false`.

Eine vollständig lesbare Belegdatei ist keine Abschlussbestätigung: Nach einem
Fehler beim Datei- oder Verzeichnis-`fsync` können am endgültigen Namen bereits
sämtliche Bytes sichtbar sein. Fehlt die bestätigte erfolgreiche Rückkehr des
gesamten Versuchs, bleibt der Zustand unklar und gesperrt. Vorhandene Dateien
und unabhängig gesicherte Pins bewahren; keinen Beleg entfernen, um eine
Wiederaufnahme zu erzwingen. Nicht automatisch erneut migrieren oder
zurückspielen. Eine erfolgreiche Rückkehr beweist ihrerseits keine
Dauerhaftigkeit nach einem Systemausfall.

**Anforderungen an eine spätere tatsächliche Migration (nicht implementiert):**
Vor dem einmaligen Eingriff den unveränderten Bestand unter nachgewiesenem
Writer-Ausschluss frisch sichern. Die Wiederherstellung aus Backup und Zeilenarchiv
prüfen und die Daten mit dem Kandidaten und dem freigegebenen Vorzustand abgleichen.
Nur den geprüften separaten Übergang zulassen. Bei unklarer Commit-/Beleglage
gesperrt bleiben, niemals aus bloßer Abwesenheit auf Erfolg schließen. Vor dem
Erststart den gesicherten Übergang und seinen Wiederholungsfall prüfen. Für die
anschließenden Open-/Seed-Zustände gelten unverändert die eigenen Prüfungen;
ein bereinigtes Bild allein ist kein Nachweis für das Original. Kein Übertragen
alter Pins oder Freigaben.

##### Grenze zwischen Altannahmenübergang und Seed-Probe

Das unveränderte Original bleibt Referenz für den **separaten** 24-Zeilen-Übergang.
Für den anschließenden reinen Open-/Seed-Vergleich ist dagegen das geprüfte
Nachbild **vor** dem ersten Store-Open die Referenz. Mit dem Original würde die
Entfernung der 24 Annahmen als unerlaubte Seed-Änderung erscheinen. Das Original
in einer der drei Rollen verletzt außerdem die Relationsprüfung dieser Rolle.

Die [synthetischen Übergabetests](tests/test_orphan_handoff.py) prüfen den
Dateiübergang und die beleggebundene Wiederholung. Eine Gegenprobe enthält schon
vorher einen Current-Zeiger auf eine existierende Preis-ID mit anderer Variante.
Der Übergang bewahrt diesen Fehler: Der Beleg passt, `foreign_key_check` ist
anschließend leer und drei Kopien des Nachbilds stimmen im Rohvergleich überein.
Erst `verify_price_relations` weist den Schlüsselfehler zurück. Deshalb weder die
Originalprüfung noch die Relationsprüfung durch den Beleg ersetzen. Die Kopien
stehen nur für die drei Prüfeingaben; es laufen weder Server noch Seed. Keine
Einbindung in den Releasepfad und keine Freigabe.

##### Abnahmekriterien für das Schreibfenster (Entwurf, kein Betriebsbefehl)

Ein gültiger `receipt/v1` beantwortet: *Ist die geprüfte Arbeitskopie das erlaubte
Nachbild ihres gesicherten Originals?* Er beantwortet nicht: *Ist dieses Original
noch der Zustand, den die Anwendung ersetzen dürfte?* Die
[synthetische Gegenprobe](tests/test_orphan_writer_window.py) trennt diese Fragen:
Ein zweiter Prozess erhält in WAL und DELETE bei gehaltenem `BEGIN IMMEDIATE` auf
derselben Datenbank `SQLITE_BUSY`. Nach dem Commit schreibt er erfolgreich, obwohl
die erste Verbindung noch offen ist. In einer zweiten Probe ändert er **nach**
dem SQLite-Backup einer WAL-Quelle einen Preis. Die Dateiprobe liefert für die
ältere Kopie einen gültigen Bytebeleg. Mit einem frischen Ausgangsbackup und den
jeweils korrekten Pins lehnt der unveränderte vollständige Übergangsvergleich
dasselbe Nachbild mit `unexpected_delta:prices` ab. Weder ein neuer Hash noch
eine weitere Löschung ist die Antwort auf zwischenzeitliche Schreibvorgänge.

Für einen künftigen, separat zu prüfenden Ausführungspfad gelten folgende Grenzen:

| Grenze | Erforderlicher Nachweis; bei fehlendem Nachweis kein Übergang |
| --- | --- |
| Vor der ersten Sicherung | Verantwortliche Stelle und **alle** Schreib- und Aktivierungspfade benennen, einschließlich Dienststart/-neustart, Scheduler, manueller und paralleler Wartung. Ihr Ausschluss muss bis zur kontrollierten Übergabe wirksam bleiben, auch nach Abbruch des Migrationsprozesses. Eine Prozessliste, ein inaktiver Dienst, eine Verkehrssperre oder der kooperative Checkout-Lock aus `run_cycle.sh` ist für sich genommen kein solcher Nachweis. |
| Vor dem ersten Eingriff | Unter demselben Ausschluss einen frischen, WAL-konsistenten Vorzustand sichern, nie nur die Hauptdatei einer offenen WAL-DB kopieren. Commit/Tree, Seed, Server, Worker und **den tatsächlichen Migrationsmechanismus** an diese Prüfung binden. Öffentlichen Bestand und Vollzeilenarchiv separat von der Arbeitskopie schützen; die für den Rollback erforderliche Kombination aus öffentlicher und interner DB sowie Schlüsselzustand auf unabhängigem Speicher privat wiederherstellen und prüfen. Zwei sequenzielle Datenbanksicherungen allein beweisen keinen gemeinsamen Zeitpunkt. |
| Nach Commit, vor Store-Open | Der allein zugelassene Migrationswriter muss genau den geprüften 24-Zeilen-Übergang liefern. Nachbild gegen den noch gültigen gesicherten Vorzustand prüfen. Hat ein anderer Writer Zugriff erhalten, ist das Fenster verloren: auch ein formal gültiger früherer Beleg gibt es nicht wieder frei. Bei unklarer Commitlage nur separat geprüfte Zustandsdiagnose; weder automatisch erneut löschen noch automatisch zurückspielen. |
| Übergabe an den ersten zulässigen Writer | Den Ausschluss anderer Writer bis zur nachgewiesenen Übergabe an den exakt geprüften Server beibehalten. Bereits `PublicDb::open` und `seed_metadata` können schreiben, **vor** dem Listener; der Scheduler läuft im Serverprozess. Ein HTTP-Wartungsfenster allein verhindert diese Writes nicht. Vorab beide Open-/Seed-Übergänge und die Worker-Abfragen mit den exakten Binaries isoliert prüfen. Danach bleiben normaler Schedulerlauf, Produktionsabgleich und separate Verkehrsfreigabe eigene Schritte. |

Die Gegenprobe benutzt ausschließlich frische temporäre Testdaten. Sie testet
weder einen Produktions-Lockmanager noch Dienststeuerung, dauerhafte Sicherung,
Rollback unter Writer-Ausschluss oder einen kontrollierten Serverstart. Solange
diese Nachweise fehlen, bleibt die reale Migration gesperrt.

##### Zusammengehörigkeit zweier Sicherungen (synthetische Gegenprobe)

Die [SQLite-Backup-API](https://www.sqlite.org/backup.html) beschreibt einen
Snapshot je gesicherter Datenbank. Die [Tests](tests/test_orphan_pair_backup.py)
untersuchen zwei getrennte, wegwerfbare SQLite-Datenbanken. Sie unterscheiden
drei Aussagen:

- Zwei nacheinander erstellte SQLite-Backups können jeweils `integrity_check=ok`
  liefern und trotzdem gemeinsam einen Zustand darstellen, der während der
  kontrollierten Schreibfolge nie bestand. Ein Gegenlauf ohne Zwischenwrite
  prüft den Unterschied; Integrität einer Einzeldatei belegt keine Paarung.
- Ein `BEGIN IMMEDIATE` auf einer Datenbank sperrt nicht automatisch einen
  Writer der anderen. Der Test zeigt nur das Verhalten seiner eigenen Fixtures,
  keinen vollständigen Ausschluss realer Schreib- oder Aktivierungspfade.
- Vorher separat festgehaltene, rollenbezogene Bytepins können beim **privaten
  Test-Restore** eine ausgetauschte Datei eines bekannten Satzes erkennen. Aus
  den gelieferten Dateien erst nachträglich berechnete Pins belegen deren
  Zusammengehörigkeit nicht. Schon bei der Erfassung zerrissene und dann gepinnte
  Bilder werden durch diesen Vergleich allein nicht erkannt.

Die Tests sind kein Restore-Werkzeug und prüfen weder reale Datenbanken noch den
Schlüsselzustand, unabhängige Aufbewahrung, Dauerhaftigkeit, Stromausfall oder
Writer-Ausschluss. Sie verändern kein Freigabegate: Vor dem realen Eingriff
bleiben ein gemeinsam unter dem nachgewiesenen Ausschluss gesicherter Vorzustand,
die unabhängig geprüfte Wiederherstellung und die exakte Releasebindung nötig.

#### Rollout (durch f7-Block unausführbar)

Die vorliegende `rollout.py` ist auf Commit
`f7ebbb9e851e77e013e1dde32374da728826bb9c`, Tree
`9377db583fb9c5a9f8a93652fcec5df061eca4c9` und `SHORT = "f7ebbb9e"` gepinnt.
`main()` und `gate_check()` prüfen `COMMIT != INCOMPATIBLE_HISTORICAL_COMMIT` und
brechen für genau diesen historischen Commit bedingungslos ab, bevor Lock, Freigabe,
Dienst oder Datenbank berührt werden. Eine passende schema-v1-Freigabedatei, andere
Digests oder bloß andere `RELEASE_*`-Umgebungsvariablen machen f7 nicht kompatibel.
Ein anderer Kandidat braucht eine separat geprüfte und freigegebene Skriptfassung mit
neuen Pins; `pin_pending_corrections.py` verweigert zusätzlich die Erzeugung
historischer f7-Artefakte.

Die blockierte Fassung bindet `RELEASE_COMMIT` und `RELEASE_TREE` als volle
SHA-1-Werte an `COMMIT`/`TREE` im Skript und an `repository_head`/`repository_tree`
im privaten `target/predeploy-<short>/predeploy-probe-manifest.json`. `RELEASE_SHORT`
muss `SHORT` entsprechen. Zu dieser Bindung gehören auch `RELEASE_TARGET_SLUGS`
(genau die 72 eindeutigen Slugs aus `effective_delta.changed_rows`, keine
Stichprobe) und `RELEASE_APPROVAL` (root-eigene `0600`-Freigabedatei). Diese Pins
sind keine Vorgabe für einen neuen Kandidaten.

Der für f7 unerreichbare Erfolgszweig meldet `verified_maintenance_retained` und
`backup_dir`. Das finale `<backup_dir>/manifest.json` desselben Versuchs würde
`release_source_commit`, `release_source_tree` und den vor dem ersten Startauftrag
erfassten Zeitstempel `candidate_started_utc` enthalten. Es ist keine gültige
Eingabe für die deaktivierte Nachprüfung. Weitere Bindung und Grenzen stehen
unter „Private Schema-Umstellung“.

#### Scheduler-Writer: vorläufig kein positiver Instanznachweis

Der [Writer-Reviewbefund und die beschlossene Zwischenlösung](../../research/scheduler-provenance-gate-20261218-0220.md#ergänzende-entscheidung-nach-dem-writer-review)
bleiben von den synthetischen Konsistenztests getrennt: Eine öffentliche
Store-Schnittstelle mit frei übergebbarer Invocation ist kein exklusiver
Scheduler-Schreibpfad. Umgesetzt ist deshalb die Ablehnung jeder öffentlichen
Nicht-NULL-Invocation ohne Schreiben; normale Ticks laufen als `scheduler`/NULL
weiter, und die persistierte Zeile wird nach Insert-/Update-Triggern in derselben
Transaktion nachgeprüft. Die Schemaöffnung hält Pipeline-Initialisierung/-Migration
und die Domain-Schema-Batches in einer Transaktion (Journal-Modus davor,
Privacy-Phase danach ausgenommen). Erstellung und Abschluss prüfen nur die
adressierte `ingestion_runs`-Zeile, nicht Trigger-Wirkungen anderswo;
vorhandene Kindtabellen und Indizes werden erhalten, aber nicht formvalidiert.
Privacy-Schlüsselladen und -Migration laufen **nach** dem Commit und können
fehlschlagen, während Schemaänderungen bereits dauerhaft sind. Das Label allein ist unbeglaubigte Metadaten.
Öffentliche manuelle und erzwungene Läufe dürfen ebenfalls keinen Instanzbeleg
erhalten.

Die Zwischenlösung stellt **keinen positiven Scheduler-Nachweis** bereit.
Endgültige Implementierungs-, Test- und Review-Evidenz gehört in den
[Owner-Check-in](../../research/checkin-20261218-0331-owner.md), nicht in einen
Rolloutbeleg. Strukturell beschränkter Writer, vertrauenswürdige Akquisition und
Writer-Exklusivität bleiben Voraussetzungen einer späteren positiven Herkunft.

#### Post-Rollout-Nachprüfung (deaktiviert)

`post_rollout_check.py` akzeptiert derzeit **keinen** Release-Nachweis.
`read_rollout_binding()` bricht sofort mit `DISABLED_REASON` ab:
`release verification disabled: trusted bundle and sealed observations are not implemented`.
Das CLI gibt JSON mit `checked_utc`, `ok: false` und dieser Meldung als `error`
aus und endet immer mit **Exit 2**. Es liest keine `RELEASE_*`-Eingaben, kein
Manifest, keinen Provenienzbeleg und keine Datenbank, lädt keinen Helper und
startet kein Gate.

Historische v2-Feld-, Snapshot- und Zeilenvergleiche liegen ausschließlich in
`tests/_post_rollout_v2_fixture.py`; der operative Post-Check importiert sie nicht
und enthält keinen alternativen Validator oder Gate-Kommandoaufbau. Auch die
Testhilfe hat keinen Einstiegspunkt und baut keine ausführbaren Kommandos.
Widersprüchliche archivierte Antworten (`ok: true` mit nichtleeren `failures`)
sind dort keine bestandene Diagnose. Frühere Angaben zu
`RELEASE_ROLLOUT_MANIFEST`, `RELEASE_TARGET_SLUGS`/`RELEASE_GEO_SLUGS`, Exit 0 und
`ok: true` beschreiben nicht das aktuelle Verhalten und sind keine
Betriebsanweisung. Auch ein synthetisch bestandener Validator authentifiziert
weder das Manifest und den tatsächlichen Versuch noch die gelesenen Datenbanken
oder deren Schreiber.

#### Separate Nachweise

Der deaktivierte Wrapper startet kein Gate. Release-Delta, MKM und PUR bleiben
separate Prüfungen, keine automatischen Schritte des Wrappers.

- **Pending (`verify-pending-corrections.py` und neu gepinnte Kandidatenkopien):**
  Der Release-Modus wird **nach erfolgreicher Argumentprüfung** vor
  Datenbankzugriff per `argparse`-Fehler mit Exit 2 verweigert; ungültige
  Argumente enden mit bereinigter JSON-Meldung und Exit 1. Die Diagnose (`--diagnostic-only`) öffnet die Datenbanken read-only.
  Ihr JSON-Ergebnis enthält `mode: "diagnostic_only"`, `diagnostic_ok` und immer
  `ok: false` sowie `scheduler_verified: false`. Sie endet mit **Exit 2, wenn `diagnostic_ok` true
  ist**, und mit **Exit 1 bei fehlgeschlagener Datenprüfung**; Exit 0 ist kein
  Erfolgspfad für eine Prüfung (Hilfe zählt nicht als Prüfung). Auch jedes
  **zurückgegebene** Ergebnis von importiertem `verify()` meldet stets
  `ok: false` und `scheduler_verified: false`; ungültige Eingaben können dagegen
  aus `verify()` auswerfen — die CLI-Bereinigung ist keine Importgarantie.
  `diagnostic_ok` beinhaltet nur Daten- und Elternlaufkonsistenz mit den vom
  Aufrufer vorgegebenen Werten. Der eingefrorene historische f7-Pin
  `scripts/verify-pending-corrections-f7ebbb9e.py` bleibt unverändert als Archiv.
  Sein altes `ok: true`/Exit 0 wäre kein Scheduler-Nachweis. Nicht betrieblich
  aufrufen oder als Ersatz verwenden; der aktuelle Wrapper startet ihn nicht.
- **`scheduler_gate_context.py` und abhängige Gates (`verify-mkm-release.py`,
  `verify-handler-release.py`, `verify-kernschrott-release.py`):** Die gemeinsame
  Release-Akquisition ist nicht integriert. `_open_verified_observation()` bricht
  immer mit `ContextError` ab (`shared observation API not integrated`). Die drei
  CLIs blockieren den Release-Modus zusätzlich lokal, **vor Helper-Import,
  Akquisition oder Datenbankzugriff**. Nach erfolgreicher Argumentprüfung liefern
  sie `ok: false` und `scheduler_verified: false` und
  enden mit **Exit 2**. `--diagnostic-only` ist reine read-only Daten-Diagnostik
  (`mode: "diagnostic_only"`, `diagnostic_ok`, immer `ok: false` und
  `scheduler_verified: false`): **Exit 0** nur, wenn alle `diagnostic_ok` true sind,
  **Exit 1** bei negativen Datenbefunden und **Exit 2** bei Eingabe-, Schema- oder
  DB-Fehlern.
- **Soll-Vertrag für künftige Observation – nicht integriert:** Ein
  vertrauenswürdiger Bootstrap müsste das Bundle einschließlich Einstiegspunkt,
  Adapter und gemeinsamem Code **vor Ausführung** authentifizieren.
  `_open_verified_observation(args)` müsste das geschützte Manifest
  (Pfad, Digest, Versuch), die gestoppte Baseline und die ausgewählte Snapshot-Zeile
  prüfen sowie `args.data_dir` an die konfigurierte Quelle binden. Der Kontext
  müsste die tatsächlich verwendeten read-only Snapshot-Verbindungen in
  Lesetransaktionen und die belegten `first`/`final`-Fenster liefern. Erst nach
  Prüfung der Live-Identität am Kontextende dürfte ein Erfolg ausgegeben werden.
  `Observation` (`public`, `internal`, `since`, `baseline_run_id`, `windows`,
  `evidence`) ist nur der Vertrag für die Verbraucher. `evidence` müsste den
  geprüften Manifestversuch und Pfade und Hashes beider verwendeten Snapshots
  benennen. Vom Aufrufer konstruierte Felder sind kein Herkunftsnachweis.
  - **Baseline und Fenster:** `first.baseline_run_id` muss der gestoppten
    Pre-Upgrade-Baseline entsprechen; `final.baseline_run_id` muss mindestens
    die höchste Run-ID im gestoppten Post-Upgrade-Snapshot erreichen. Beide
    Fenster brauchen verschiedene kanonische Invocation-IDs (32 kleine
    Hex-Zeichen, nicht die Null-ID). Es gilt in exakten UTC-Nanosekunden:
    `since == first.started_utc <= first.cutoff_utc < final.started_utc <= final.cutoff_utc`.
    `since` ist der gebundene Kandidatenstart; die Cutoffs müssen aus der
    belegten Beobachtung stammen, nicht aus Aufruferzeit oder DB-Zeitstempeln.
    Ein Elternlauf im ersten Fenster darf außerdem keine ID oberhalb der
    gestoppten finalen Baseline haben.
  - **Elternlauf:** Der tatsächliche Elternlauf des jüngsten Schritts pro Slug
    muss `trigger_kind='scheduler'` und einen terminalen Status
    (`ok`/`partial`/`warning`) haben. Seine `id` muss über der Beobachtungs- und
    der passenden Fenster-Baseline liegen. Seine Invocation muss zum Fenster
    passen; Lauf und Schritt müssen in zeitlicher Reihenfolge vollständig
    darin liegen. Ein älterer erfolgreicher Schritt, ein allgemeiner
    Scheduler-Tick ohne diesen Schritt oder ein Force-Ingest ist kein Ersatz.
- **Unabhängige read-only Datenprüfungen:** `verify-release-delta-<short>.py`
  (falls für den Kandidaten erzeugt), `verify-wave-e-postrollout-<short>.py` und
  `verify-pur-bonn-cutover.py` prüfen öffentliche Sollzustände. Beim PUR-Nachweis
  gehören das geschützte Before-Backup und der tatsächliche Startzeitpunkt
  desselben Rollouts dazu; der Verifier authentifiziert sie nicht selbst (siehe
  historische [PUR-Verifier-Hinweise](../../research/pur-postrollout-verifier-20261209.md)).
  Keine dieser Prüfungen ersetzt Scheduler- oder Herkunftsnachweise oder erteilt
  eine Verkehrsfreigabe. Derzeit ist kein Rollout für solche Nachprüfungen freigegeben.
- **Verkehr:** `verified_maintenance_retained` ist nur ein technischer Status unter
  beibehaltener Maintenance. Weder Rollout noch Wrapper entfernen das
  Maintenance-Flag oder geben öffentlichen Verkehr frei. Dafür ist eine
  **explizite separate Traffic-Freigabe** für den exakt geprüften Kandidaten und
  seine Artefakte nach allen erforderlichen separaten Prüfungen und koordinierter
  Entscheidung nötig. Kein Exitcode (auch kein diagnostischer) und kein
  `verified_maintenance_retained` ersetzt sie.

## Bedeutung der Slug-Dateien

| Werkzeug / Variable | Inhalt der JSON-Datei |
|---|---|
| `rollout.py`: `RELEASE_TARGET_SLUGS` | Der effektive Seed-Delta-Scope aus der freigegebenen Probe, nicht nur eine Stichprobe. Die vorliegende, für f7 blockierte Skriptfassung verlangt genau die 72 eindeutigen Slugs aus `effective_delta.changed_rows`; eine künftige Fassung muss ihre eigene Bindung prüfen. |
| `post_rollout_check.py` (deaktiviert/legacy): frühere `RELEASE_TARGET_SLUGS` / `RELEASE_GEO_SLUGS` | Diese beiden früheren Listen (Geo-Clear-Slugs mit `lat` und `lon` jeweils `null`, **nicht** der gesamte effektive Release-Scope) werden vom aktuellen CLI nicht gelesen und sind keine aktive Nachprüfungsanweisung. Die damalige Abgrenzung bleibt für eine künftige Implementierung wichtig: Beispiele waren weder erzeugt noch inhaltlich geprüft, leere Arrays bewiesen keine Abdeckung, und der gesamte Delta-Scope konnte `geo_cleared_ok: false` auslösen. |

## Dateien

| Datei | Aufgabe |
|---|---|
| `run_cycle.sh` | Zyklussperre → Speicher-Gate → Export → Build → Tests → private Probe → Erwartungs-Manifeste → Verifier-Pins |
| `make_wave_e_expectations.py` | release-gepinntes Wave-E-Erwartungs-Manifest aus der privaten Probe |
| `pin_digests.py` | verankert Manifest-/Digest-/Commit-Konstanten im Verifier und liest sie zurück |
| `install_wave_e_verifier.py` | erzeugt den release-gepinnten Wave-E-Verifier und seinen Vertragstest aus den Vorlagen (`scripts/*-SHORT.py`) |
| `rollout.py` | auf f7ebbb9e gepinnte, f7 bedingungslos blockierende Cutover-Fassung; Mechanik für Backup, Binärtausch, Neustart, Health-Check und Post-Rollout-Lauf erst für einen neuen, separat freigegebenen Kandidaten |
| `post_rollout_check.py` | deaktiviert; CLI liefert ausschließlich Exit 2 und `ok: false`, ohne DB-/Gate-Zugriff oder alternative Legacy-Validierung |
| `tests/_post_rollout_v2_fixture.py` | ausschließlich historische synthetische Assertions ohne Einstiegspunkt oder Gate-Kommandoaufbau; keine Release-Evidenz |
| `scheduler_provenance.py` | geteilte ASCII-/Nanosekunden- und Zeilenkonsistenzprüfung; authentifiziert weder Aktivierungen noch Beobachtungen |
| `tests/test_run_cycle_preflight.py`, `tests/test_run_cycle_guard.py`, `tests/test_run_cycle_lock.py`, `tests/test_install_wave_e_verifier.py` | isolierte Skriptausschnitte bzw. Installer-Kopie im temporären Verzeichnis; führen keinen Release-Zyklus aus. Der Installer-Test pinnt denselben SHORT-Bereich (7–40 Hex) wie `run_cycle.sh`, damit eine Ablehnung nicht erst nach Build/Probe erfolgt |
| `../scheduler_gate_context.py` | fail-closed Beobachtungsvertrag für separate Gates; Release-Akquisition nicht integriert, nur diagnostische Datenpfade ohne Release-Evidenz |
| `wave_gate.py` | Owner-Gate der Recherche-Wellen (Dossier-Form) |
| `revise_wave_e_pin.py` | revidiert die Wave-E-Pin-Basis nach einer Welle, die Scope-Zeilen verbessert hat (mit Selbstprüfung gegen die private Probe) |
| `pin_pending_corrections.py` | pinnt das Gate `verify-pending-corrections.py` auf einen Release (eigene Erwartungsdatei + Gate-Kopie); verweigert historische f7-Artefakte |

## Grundsätze

- **Keine direkten SQL-Produktionsschreibzugriffe:** Read-only-Prüfungen und
  Diagnostik öffnen Datenbanken lesend mit `mode=ro` und `PRAGMA query_only=ON`.
  Der Rollout (durch den f7-Block derzeit nicht ausführbar) wäre **nicht
  read-only**: Nach Freigabe würde er den Dienst stoppen und starten, Binaries
  ersetzen, Modi privater DB-Dateien härten und geschützte Backups sowie einen Lock
  unter `/run` schreiben. Die gestartete Anwendung kann reguläre Migrationen und
  Ingestion ausführen; das ist keine Erlaubnis für manuelle DB-Korrekturen.
- **Fail closed:** Ein Seed-Delta, das nicht vollständig aus den Dossiers erklärbar ist, bricht den
  Zyklus ab (`unexplained_changes`). Store-Migrationen prüfen ihre Population, bevor sie löschen.
- **Nachvollziehbarkeit:** Pins beziehen sich auf die tatsächlich erzeugten und
  geprüften Bytes. Absolute Pfade und Zeitstempel in Manifesten garantieren
  keine byte-identischen Ergebnisse bei wiederholten Aufrufen.
- **Vor dem Rollout** steht die Pre-Deploy-Freigabe für **exakt** den geprüften Commit, den
  Seed-Bestand und die Release-Binaries. Nach einem autorisierten Rollout wäre eine
  read-only Nachprüfung mit dem tatsächlichen Rollout-Zeitpunkt erforderlich; die
  derzeitige `post_rollout_check.py` ist dafür deaktiviert. Ein technischer
  Rollout-Status unter beibehaltener Maintenance ist keine Freigabe des öffentlichen
  Verkehrs; diese verlangt eine explizite separate Traffic-Freigabe.

## Private Schema-Umstellung

Die folgende Beschreibung betrifft die gepinnte, wegen des f7-Blocks nicht
ausführbare Rollout-Fassung. Der gehärtete Rollout verlangt eine explizite,
root-eigene `0600`-Freigabedatei. Sie bindet Commit/Tree, Probe-Manifest, beide
Binaries, Workspace-Testlog, effektive Slug-Liste und die SHA-256-Werte des
Rollout-Skripts und seines Hilfsmoduls `scheduler_provenance.py`
(`scheduler_provenance_sha256`). Der Release-Zyklus erzeugt diese Freigabe nicht.
Die Slug-Liste muss den **gemessenen effektiven Seed-Delta-Scope** abdecken,
nicht nur die anfängliche Regressionsstichprobe.

Vor dem ersten Stop müssten die betroffenen nginx-Einstiegspunkte das
Maintenance-Flag mit dem vollen freigegebenen Commit beachten und bei den
öffentlichen Prüfungen HTTP 503 liefern. Die Stop-Prüfung verlangt
`KillMode=control-group`, eine inaktive Unit und `MainPID`/`ControlPID` jeweils
`0`. Der bis zum Ende gehaltene Release-Lock verhindert nur parallele Rollouts,
die denselben Lock verwenden. Weder Unit-Stopp noch PID-Prüfungen oder Lock
beweisen **Writer-Exklusivität** für die privaten Datenbanken; sie schließen
weder weitere Schreiber außerhalb der Unit noch einen Austausch der DB- oder
Binärdateien aus. Unabhängige Writer-Exklusivität ist weder eingerichtet noch
nachgewiesen. WAL-sichere Backups und Binärtausch würden erst nach dem Stopp folgen.

Das Skript entfernt weder bei Erfolg noch bei einem Fehler das Maintenance-Flag.
Für eine spätere Verkehrsfreigabe müssten die migrierten Datenbanken zusammen
mit dem passenden geschützten Benutzernamenschlüssel gesichert sein und alle
erforderlichen [separaten Nachweise](#separate-nachweise) vorliegen. Zusätzlich
ist die **explizite separate Traffic-Freigabe** für den exakt geprüften
Kandidaten und seine Artefakte nötig. Es gibt keinen automatischen
Produktionsdatenbank-Restore. Ein Restore älterer Kontodaten außerhalb des
eingefrorenen Fensters kann Löschungen/Widerrufe rückgängig machen.
