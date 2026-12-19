---
slug: nw-remscheid-vhm-hartmetall-ankauf
name: VHM Hartmetall Ankauf
trader_type: sonstige
state: NW
city: Remscheid
street: Grünenplatzstraße 1a
postcode: '42899'
phone: ''
email: info@vhm-hartmetall.de
opening_hours: ''
website: https://www.vhm-hartmetall.de
website_status: ''
status: aktiv
description: ''
dropoff_json: ''
pickup_json: ''
certifications: ''
provenance_section: (1) Behaltene Neueinträge
provenance_ankauf_raw: ja
provenance_origin: table
---

# VHM Hartmetall Ankauf

## Überblick

Hartmetall-Ankauf mit vier veröffentlichten EUR/kg-Mengenstaffeln und Hartmetallschlamm nach Analyse (Quellstand 16.12.2026, Abruf 18.12.2026). Zahlen und Quell-Datum kommen aus der vom Website-Script geladenen JSON-API; kein fünfter Schlamm-Preis aus HTML oder Historie. Fünf numerische Staffeln sind für den 04.12. dokumentiert. Die Testdaten mit fünf Festpreisen sind kein Beleg für einen Schlamm-Festpreis im Oktober. Die Produktion zeigt noch den alten Schlamm-Current-Zeiger; dessen sichere Ablösung und die bedingte Annahme benötigen einen freigegebenen Rollout.

## Timeline

### 2026-10-08 — Preisquelle korrigiert (Audit #4784)

- Preis-Seite: https://www.vhm-hartmetall.de/aktueller-hartmetall-preis
- Verifiziertes Script: https://www.vhm-hartmetall.de/script.js?v=vhm-preise-20260928-1 — lädt `/vhm-preise-aktuell.php?_=` mit `Date.now()` und `cache: "no-store"`. Fehler setzen die Website-Preise zurück; ausdrücklich kein Rückfall auf alte 65/63 EUR/kg.
- Live-API: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php — HTTP 200, `ok: true`, `fields.einheit: "alle Preise pro kg"`, `fields.marktHinweis: "Aktuelle Ankaufspreise pro kg bei passender Sorte und sauber sortiertem Material"`.
- Quell-Zeitstempel: `updatedAt: "2026-10-05T08:51:01+00:00"`; Handler übernimmt `published_at: "2026-10-05"`, nicht das Abrufdatum.
- Revision: `b850f7af0b621ab51967ade0ecdb6f69f2714b5146e4e3b3cb41fb3b611ff49a`.

| API-Schlüssel | Stabile bisherige Variante (`hartmetall`) | Preis EUR/kg |
| --- | --- | ---: |
| `wendeschneidplatten` | `Wendeschneidplatten` | 53,00 |
| `hartmetallGemischt` | `gemischt` | 50,00 |
| `vhmFraeserBohrer` | `VHM-Fräser & Bohrer` | 53,00 |
| `widia` | `Widia` | 50,00 |
| `hartmetallschlamm` | Annahmebedingungen `Schlamm` | kein Festpreis: nach Analyse |

- API-Struktur: pro Sorte `text`, `amount`, `schemaAmount`; bei vier Preisen stimmen alle drei Darstellungen überein. Schlamm hat ausdrücklich `amount: null` und `schemaAmount: null`.
- Handler lädt ausschließlich die API mit Cache-Buster und No-Store-Header. Fehlendes/ungültiges JSON, `ok: false`, fehlende Sorten/Felder, unbekannte Einheit, widersprüchliche oder nicht positive Zahlen, fehlendes Quell-Datum und unerwarteter Schlamm-Festpreis führen zu Fehlern, nicht Ersatzpreisen. Zusätzliche API-Sorten werden laut übersprungen. Impressum-Enrichment bleibt unverändert.
- Regressionen zuerst rot ausgeführt; Tests prüfen Preisvarianten, Quell-Datum, Schlamm ohne Fantasiepreis, Fehlerfälle und veränderte API-Zahlen ohne hartcodierte Rückfallpreise. Read-only Live-Test ruft exakt `(handler().scrape)(&client)` auf, ohne `record()`/Store.
- Reproduktion: `cargo test -p schrott-mcp-ingestion vhm_hartmetall --lib -- --include-ignored --nocapture`; Formatprüfung: `rustfmt --edition 2021 --check crates/ingestion/src/traders/handlers/vhm_hartmetall.rs`.
- Ergebnis: 6/6 Handler-Tests grün einschließlich exaktem Livehandler (HTTP 200, 679 Bytes, vier Preise und eine Annahme); `rustfmt --check` und `git diff --check` grün.
- Kein Commit, Deployment oder Produktions-Schreibzugriff. Bereits gespeicherte alte Current-Werte wurden in dieser Arbeit nicht verändert; die Korrektur betrifft die nächste reguläre Ingestion.

### Importiert (Seed-Stand 2026-09-30)

- Hartmetall/VHM/Widia/Wendeschneidplatten, €/kg-Preise. PREISLISTE: https://www.vhm-hartmetall.de/aktueller-hartmetall-preis
- Adresse: Remscheid (Ankauf in Remscheid/NRW/bundesweit)
- Adressbeleg: https://www.vhm-hartmetall.de

### Recherche 05.11.2026

- [Recherche 05.11.2026: **Für den Dossierstandort ist im amtlichen Fachbetrieberegister kein Eintrag gefunden worden**; die belegte Negativaussage mit Reichweite steht in diesem Vermerk; das Feld `certifications` bleibt leer — dort stehen nach der Hauskonvention Zertifikate, keine Negativbefunde. **Entsorgungsfachbetrieb § 56 KrWG:** kein Eintrag im amtlichen Fachbetrieberegister für den Standort Grünenplatzstraße 1a, 42899 Remscheid (Abfrage 05.11.2026). **AltfahrzeugV:** kein Eintrag im amtlichen Fachbetrieberegister für den Standort Grünenplatzstraße 1a, 42899 Remscheid (Abfrage 05.11.2026). **Einträge derselben Standortabfrage (3 km) - keiner an der Dossier-Adresse und keiner unter dem Dossiernamen:** „Betriebsfläche“ (ZZET00800051 / 2), Grünenplatzstr. 4, 42899 Remscheid; „Betriebsfläche“ (ZZET00800051 / 3), Grünenplatzstr. 4, 42899 Remscheid; „Birgit Wüster Schrotthandel“ (ZZET00800051 / 1), Kleinsporkert 1, 42287 Wuppertal; „Tamm GmbH“ (ZZET00800044 / 4), Lüttringhauser Str.. 163, 42369 Wuppertal; „Tamm GmbH“ (ZZET00800044 / 1), Gasstr. 11, 42369 Wuppertal; „Tamm GmbH“ (ZZET00800044 / 2), Gasstr. 11, 42369 Wuppertal; „Tamm GmbH“ (ZZET00800044 / 3), Gasstr. 11, 42369 Wuppertal; „Seibel Entsorgungs GmbH & Co. KG“ (ZZFE00100117 / 4), Otto-Hahn-Straße 85, 42369 Wuppertal. **Reichweite der Registerabfrage (Abruf 05.11.2026):** geprüft wurden im amtlichen Fachbetrieberegister beide Routen („Entsorgungsfachbetriebe“ und „Altfahrzeugverwertung“) mit dem Filter „Art des Betriebs = Egal“ (`is=1`, `e=1`) und dem Suchradius `dst=10`; Namenssuche Route „Entsorgungsfachbetriebe“: `n=VHM` -> **0** Treffer, `n=Hartmetall` -> **0** Treffer, `n=Remscheid` -> **7** Treffer; Namenssuche Route „Altfahrzeugverwertung“: `n=VHM` -> **0** Treffer, `n=Hartmetall` -> **0** Treffer, `n=Remscheid` -> **0** Treffer; Standortsuche um die Dossier-Adresse (validierte PLZ-Abfrage `adr=`) Route „Entsorgungsfachbetriebe“: **3 km** -> **9** Treffer, **5 km** -> **13** Treffer, **10 km** -> **71** Treffer; Route „Altfahrzeugverwertung“: **3 km** -> **0** Treffer, **5 km** -> **0** Treffer, **10 km** -> **3** Treffer. **Ein Register-Nichteintrag ist kein Nachweis, dass ein Betrieb keine Anerkennung besitzt**; die Aussage gilt nur für die am 05.11.2026 geprüften Namensvarianten, Radien und Filter. Die Angaben stammen ausschließlich aus dem amtlichen Fachbetrieberegister (https://fachbetrieberegister.gadsys.de/fachbetrieberegister/) und dem dort hinterlegten Zertifikats-PDF; der Dritt-Spiegel schrottregister.pages.dev wurde nicht als Beleg verwendet.
    Quelle(n): https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=VHM ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=VHM ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Hartmetall ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=Hartmetall ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Remscheid ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=Remscheid ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=3&is=1&e=1 ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=3&is=1&e=1 ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=5&is=1&e=1 ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=5&is=1&e=1 ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=10&is=1&e=1 ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=42899%20Remscheid,%20Deutschland;7.242890;51.217207;7.38630588;51.30703782;7.09947492;51.12737558&dst=10&is=1&e=1 (Abruf 05.11.2026).]

### Korrektur 18.12.2026 — Schlamm wieder nach Analyse

- [Korrektur 18.12.2026: Die aktuelle Betreiber-API liefert vier numerische Mengenstaffeln plus eine ausdrücklich bedingte Schlamm-Anfrage, nicht fünf Preise. Quellstand `updatedAt=2026-12-16T16:20:38+00:00`, Revision `0a51303a3222b32a9afbea57c33fc93ab1aa8428688b0fa922063aebe7c6908f`; öffentliche Antwort am 18.12. um 02:22–02:24 UTC gelesen. ANKAUF in EUR/kg: Wendeschneidplatten, VHM-Fräser/Bohrer und Widia jeweils 54,00–62,00; gemischtes Hartmetall 52,50–60,50. Hartmetallschlamm steht exakt als `Nach Analyse` mit `amount`, `schemaAmount` und `tierCents` jeweils explizit null. Kein Nullpreis, keine übernommene alte Staffel und keine unbedingte Annahme. Preisseite, eingebundenes Script und Materialseite stützen diesen Bedeutungsunterschied; sie gehören zum selben Betreiber und sind keine unabhängigen Preisquellen. Für den 04.12. sind fünf numerische Staffeln dokumentiert. Die Testdatei mit fünf Festpreisen ist dagegen kein Gegenbeleg zum Oktober-Vermerk: In Commit 5f54ad91 wurde nur die Schlamm-Zeile der Festpreis-Fixture von Anfrage auf 28 EUR/kg geändert, ohne damalige Revision oder Quellzeit zu ändern. Sie prüft Formatkompatibilität, keinen Oktober-Kurs. Read-only Produktionsabgleich bestätigt noch fünf Current-Zeiger, darunter Schlamm 32,00–40,00 EUR/kg (Beobachtung 08.12.2026, Quelltag 04.12.2026) und Widia 50,00–58,00; diese alten Werte sind damit kein heutiger Quellenstand. Die Korrektur muss nach separat freigegebenem Rollout atomar vier Preise und eine nur auf Schlamm bezogene Bedingung übernehmen, ausschließlich den belegten eigenen Schlamm-Current-Zeiger zurückziehen und die gesamte Preisgeschichte erhalten. Parseränderung allein korrigiert die Produktion nicht. VERKAUF/GEBÜHREN: in diesem Quellencheck keine entsprechenden Tarife verifiziert. Frontmatter und frühere Recherchevermerke bleiben erhalten; keine Ingestion oder Produktionsänderung. Quellen: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php ; https://www.vhm-hartmetall.de/aktueller-hartmetall-preis#preis-hartmetallschlamm ; https://www.vhm-hartmetall.de/assets/vhm-2026/pricing.js?v=20261216-r10 ; https://www.vhm-hartmetall.de/hartmetallschlamm-ankauf ; research/vhm-source-recheck-20261218-0220.md und ausschließlich lesender Current-Abgleich, 18.12.2026.]

### Prüfung 19.12.2026 - erneuter Produktionsfehler

- [Prüfung 19.12.2026: Schritt `46306/7972` scheiterte um 02:24:18 UTC erneut an fehlenden oder ungültigen Schlamm-Staffeln mit 0 Upserts; bis einschließlich Lauf 7975 gab es keinen späteren VHM-Schritt. Seine gespeicherte Meldung hat dieselbe Länge und denselben SHA-256 wie `46147/7948`, was weder gleiche HTTP-Antworten noch den ausführenden Code belegt. Ein getrennter read-only Produktionsabgleich um 03:18 UTC zeigt weiterhin Widia 50-58 und Schlamm 32-40 EUR/kg sowie Annahme ohne Bedingung. Ein separater Betreiber-API-GET um 03:20:52 UTC lieferte HTTP 200, weiterhin Quellstand 16.12.2026, Widia 54-62 EUR/kg und Schlamm ausdrücklich Nach Analyse; das sind keine nachgewiesenen Antwortbytes des Fehlschritts. Quelle: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php (Abruf 19.12.2026). Korrektur bleibt offen: Ein Quellenbefund oder privater Test ersetzt weder die explizite Pre-Deploy-Freigabe noch einen regulären Rollout mit anschließendem read-only Produktionsnachweis.]

### Prüfung 19.12.2026, 04:17 UTC — Laufzeitbinary älter als die Korrektur

- [Prüfung 19.12.2026: Der produktiv laufende Dienst nutzt noch das Binary vom 05.12.2026 (Dateizeit 16:58:24 UTC, Dienststart 14.12. 06:35:55 UTC); die Nach-Analyse-Behandlung und der atomare Snapshot-Recording-Pfad aus Commit `b2cde299` vom 18.12. sind darin nicht enthalten. Die fortgesetzten Schlamm-Fehler sind damit mit dem alten Binary erklärbar und kein Beleg gegen den Repo-Code: Ein frischer Offline-Build (eigener Target-Ordner auf `/dev/shm`, Nightly 1.100.0) bestand am 19.12. die `vhm_hartmetall`- und `sommer_hanau`-Tests mit 24 bestandenen Tests, 0 fehlgeschlagenen und 1 ignorierten Live-Netz-Test, einschließlich des Record-Dispatch für den Inquiry-Zustand und der atomaren Ablehnung fehlerhafter Scopes. Produktion zeigt um 04:18 UTC unverändert genau das Legacy-Vorbild (Widia `186370` 50–58, Schlamm `186371` 32–40 EUR/kg, Quellstand 2026-12-04, API-URL); Produktions-Ledger und Owner-Index fehlen weiterhin (nur `article_acceptance_owners` vorhanden). Kein Rollout und keine Produktionsänderung; Korrektur bleibt offen bis zur Pre-Deploy-Freigabe und einem read-only Produktionsnachweis danach. Quelle: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php (lokaler Offline-Test gegen die Repo-Fixture vom 18.12.2026).]

### Prüfung 19.12.2026, 04:36 UTC — synthetische End-to-End-Probe

- [Prüfung 19.12.2026: Private synthetische End-to-End-Probe über den unveränderten Pfad Registry → Scheduler (`run_due_with(force=false)`) → echter HTTPS-Handler gegen lokale Fixture → normale Recording-Dispatch → VHM-Store-Writer, in drei grünen Läufen mit je vier Szenarien (19.12., 04:29:58–04:31:32 UTC): gültige Fixture mit 4 Preisen, schlammbezogener Annahme und entferntem Schlamm-Current-Zeiger bei sechs unveränderten synthetischen Ausgangspreiszeilen; ein geändertes Byte (`Nach` → `nach`) mit 0 Upserts und exakt dem dokumentierten Staffelpreis-Fehlergrund einschließlich desselben Meldungs-Hash wie der Produktionsfehlschritt; Impressum-404 und API-206 ebenfalls mit 0 Upserts und logisch unveränderter Public-DB. Ein sofortiger zweiter Scheduler-Aufruf ohne Force blieb in allen vier Fällen wirkungslos. Eine gezielt deaktivierte Anfrage-Verzweigung nur in der privaten Archivkopie machte die Probe rot (0 statt 4 Upserts, Exit 101); nach Wiederherstellung wieder grün. Grenzen: nur synthetische DBs, kein `run_once`-/`spawn_scheduler`-Nachweis, keine historische Pre-Upgrade-Datei, kein Crash-/WAL-/Writer-Ausschließlichkeitsnachweis; der identische Fehlertext beweist keine identischen Produktionsantworten und keinen ausgeführten Produktionscode. Unangewandter Patch-Vorschlag (zwei neue Testdateien, keine neuen Abhängigkeiten, SHA-256 `7991b1ec3550cdf05127169029c61525c4e823f64e442d2d11153d442f80e010`) liegt privat unter `target/checkin-20261219-0417-vhm/offline-regression-wCNbt6Re/`; Übernahme nur nach eigenem Review. Kein Rollout, keine Produktionsänderung, keine Freigabe. Quelle: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php (lokale Fixture vom 18.12.2026, keine neuen Netzabrufe).]

### Prüfung 19.12.2026, 05:21 UTC: API und Preisübernahme

- [Prüfung 19.12.2026: Die Betreiber-API lieferte um 05:21 UTC dieselben 1.068 Bytes wie die Testdatei vom 18.12. (Quellstand 16.12.2026). Widia steht bei 54–62 EUR/kg nach Menge, Hartmetallschlamm ausdrücklich auf „Nach Analyse“. Produktiv sind dagegen Widia `186370` mit 50–58 und Schlamm `186371` mit 32–40 EUR/kg noch als Preise vom 04.12. verknüpft. Im isolierten Test führt das echte Parserergebnis über `record_outcome` zu vier Preisspannen und einer auf Schlamm bezogenen Annahmebedingung. Der Schlamm-Zeiger entfällt, die alten Widia- und Schlammzeilen bleiben erhalten. Dies ersetzt weder einen freigegebenen Rollout noch die Prüfung der Produktion danach. Die Dateizeit des Binaries aus dem 04:17-Vermerk belegt für sich keinen bestimmten Build. Quelle: https://www.vhm-hartmetall.de/vhm-preise-aktuell.php (Abruf 19.12.2026, unabhängig vom früheren Fehlschritt); separater read-only Produktionsabgleich und lokaler Test `vhm_record_dispatch_accepts_fixed_tiered_and_inquiry_states` vom 19.12.2026.]

### Prüfung 19.12.2026, 09:17 UTC — erneuter Schlamm-Fehlschritt

- [Prüfung 19.12.2026: Die Betreiber-API nennt um 09:18 UTC weiterhin Ankaufspreise nach Menge: Widia, Wendeschneidplatten und VHM-Fräser/Bohrer je 54–62 EUR/kg, gemischtes Hartmetall 52,50–60,50 EUR/kg (Quellstand 16.12.). Für Hartmetallschlamm steht nur „Nach Analyse“, kein Fest- oder Nullpreis. Der frühere Schritt 46467/7996 war um 08:27:41 UTC an der Schlamm-Staffel gescheitert und meldete 0 Upserts. Seine API-Antwort ist nicht belegt. Um 09:20 UTC waren produktiv weiterhin fünf Preise verknüpft, darunter Widia mit 50–58 und Schlamm mit 32–40 EUR/kg vom 04.12. Die Korrektur bleibt offen. Quellen: https://www.vhm-hartmetall.de/aktueller-hartmetall-preis ; https://www.vhm-hartmetall.de/vhm-preise-aktuell.php ; getrennter lesender Produktionsabgleich vom 19.12.2026.]
