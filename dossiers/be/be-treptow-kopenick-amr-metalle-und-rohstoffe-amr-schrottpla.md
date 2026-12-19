---
slug: be-treptow-kopenick-amr-metalle-und-rohstoffe-amr-schrottpla
name: AMR Metalle und Rohstoffe GmbH (AMR Schrottplatz)
trader_type: schrottplatz
state: BE
city: Treptow-Köpenick
street: Schnellerstr. 20E
postcode: '12439'
phone: 030 53013220
email: kontakt@amr-schrottplatz.de
opening_hours: Mo-Fr 8:00-17:00, Sa 9:00-13:00
website: http://www.amr-schrottplatz.de
website_status: unbekannt
status: pruefung
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: Schrottankauf Berlin (BE) — Recherche
provenance_ankauf_raw: ja
provenance_origin: table
---

# AMR Metalle und Rohstoffe GmbH (AMR Schrottplatz)

## Überblick

Historischer AMR-Eintrag an Schnellerstr. 20E, Berlin; Betreiberzuordnung in Prüfung. Die alte AMR-Domain liefert HTTP 502 bzw. einen TLS-Zertifikatsfehler. HRB 162848 B wird im Register inzwischen als Hironimus mit anderem Unternehmensgegenstand geführt. ASB bietet auf eigener Website Schrottankauf und Warenannahme an der bisherigen Anschrift an, nennt aber einen anderen Rechtsträger (HRB 22295 FF). Übernahmezeitpunkt und Rechtsnachfolge sind nicht belegt; weder ASB noch Hironimus werden ungeprüft in diesen Datensatz übernommen. Die vier gespeicherten AMR-Preise vom 07.10.2026 sind historische Beobachtungen, keine heutigen Kurse. Kontakte und Zeiten bleiben historische Angaben; keine Schließung aus der Abrufstörung ableiten.

## Timeline

### Technische Nachprüfung 15.10.2026

- [Prüfung 15.10.2026: Owner reproduziert den Journalfehler 11:25 im DB-freien Live-Handler erneut: HTTP 502, Exit 1. Zwei unabhängige HTTP-Startseitenabrufe sowie die HTTP-Impressumsgegenprobe liefern ebenfalls 502 mit nginx-Fehlerseite; keine Betreiberinhalte gelesen. HTTPS-Startseite und HTTPS-Impressum scheitern bei normaler Zertifikatsprüfung ausdrücklich an certificate has expired. Damit keine sichere HTTPS-Ersatzquelle bestätigt; keine TLS-Umgehung oder URL-/Parserlockerung. Die genaue Ursache des entfernten 502 ist nicht festgestellt und liegt nicht nachweislich im Rustparser. Read-only JOIN auf public.db bestätigt weiterhin vier current_prices-Zeilen, alle zuletzt beobachtet am 07.10.2026 10:29:14 UTC: keine neuen Preise und kein heutiger Kursnachweis. Ankauf, Verkauf, Gebühren, Kontakte und Zeiten nicht frisch inhaltlich verifiziert. Historischer Status und Frontmatter unverändert; Abrufstörung ist kein Schließungsbeleg. Quellen/Abrufgrenzen: http://www.amr-schrottplatz.de ; http://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; https://www.amr-schrottplatz.de/ ; https://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; lokaler DB-freier Live-Handler und ausschließlich lesende Produktionsabfrage, 15.10.2026 nach 17:00 UTC.]

### Technische Nachprüfung 14.10.2026

- [Recherche 14.10.2026: Owner reproduziert den regulären HTTP502 im DB-freien Live-Handler, Exit 1. Unabhängiger HTTP-www-Abruf ebenfalls 502; HTTPS-www-Startseite und Impressum mit normaler Zertifikatsprüfung beide explizit certificate has expired, keine Betreiberinhalte gelesen. Daher weder sichere HTTPS-Ersatzquelle noch neue Preise oder neue Betreiberlage bestätigt. Read-only current_prices/prices-Abfrage: vier AMR-Zeilen, jüngste Beobachtung 07.10.2026 10:29:14 UTC; Werte können veraltet sein und sind kein Preisnachweis vom heutigen Abruf. ANKAUF/VERKAUF/GEBÜHREN nicht neu verifiziert. Frontmatter und alte Recherchehistorie unverändert; kein TLS-Bypass, keine Cachepreise, kein Produktionswrite und kein Schließungsurteil. Quelle(n): http://www.amr-schrottplatz.de ; https://www.amr-schrottplatz.de ; https://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; read-only SELECT auf /var/lib/schrott-mcp/public.db, 14.10.2026.]

### Technische Quellenprüfung 08.10.2026

- [Recherche 08.10.2026: Regulärer Ingestion-Lauf 1146 fehlgeschlagen: HTTP 502 von http://www.amr-schrottplatz.de. Owner reproduziert den Fehler unabhängig per curl --fail --location: sowohl www- als auch nackte HTTP-Domain liefern 502; HTTPS-www scheitert vor Abruf an abgelaufenem TLS-Zertifikat (curl 60). Daher keine sichere bestätigte Ersatz-URL, keine TLS-Prüfung abgeschaltet und kein Parser-/Preisfallback erfunden. Dies ist eine technische Abrufstörung, kein Nachweis einer Betriebsschließung oder neuer Preise. Stammdaten und frühere Verifikation erhalten; Zeiten/Kontakte heute nicht erneut bestätigt. Quellen: http://www.amr-schrottplatz.de/ ; http://amr-schrottplatz.de/ ; https://www.amr-schrottplatz.de/ ; /var/lib/schrott-mcp/internal.db, ausschließlich SELECT zu Lauf 1146.]

### Importiert (Seed-Stand 2026-09-30)

- Altmetall + Hartmetall + Demontage, Container
- Adresse: Schnellerstr. 20E, 12439 Berlin
- Bezirk: Treptow-Köpenick Adressbeleg: ISH-/AMR-Komplex, Detailseite (be.md Runde 3/4)

### Recherche 01.10.2026

- [Recherche 01.10.2026: Betreiber-Website amr-schrottplatz.de verifiziert (Start + Impressum/Datenschutz): Schnellerstr. 20E, 12439 Berlin und Tel. 030 53013220 deckungsgleich (DB-Schreibweise 030 53 013 220 identisch); E-Mail kontakt@amr-schrottplatz.de (DB-gleich) und Zeiten Mo-Fr 8:00-17:00, Sa 9:00-13:00 gefüllt; HRB 162848 (AG Charlottenburg) zweitbelegt; Privat-/Geschäftskunden nur Timeline-Vermerk; Quelle(n): http://www.amr-schrottplatz.de + http://www.amr-schrottplatz.de/impressum-und-datenschutz/]

### Fortgesetzte technische Prüfung 12.10.2026

- [Prüfung 12.10.2026: Der reguläre Ingestion-Lauf 1449 scheiterte am 12.10. um 04:46:58 UTC erneut mit HTTP 502 von http://www.amr-schrottplatz.de; ein aktueller HTTPS-Abruf ließ sich ebenfalls nicht verifizieren. Read-only-Abfrage der öffentlichen `current_prices`/`prices` zeigt weiterhin vier AMR-Zeilen, deren jüngste Beobachtung vom 07.10.2026 10:29:14 UTC stammt. Diese Preise sind damit möglicherweise veraltet; die Produktionsdatenbank blieb strikt read-only und die Werte wurden nicht verändert. Keine belastbare Ersatz-URL belegt; frühere Prüfung vom 08.10. hält den HTTP-502 beider HTTP-Hostvarianten und das abgelaufene TLS-Zertifikat des HTTPS-www-Endpunkts fest. Daraus wird weder eine Betriebsschließung noch eine sichere aktuelle Preisliste abgeleitet. Quelle(n): http://www.amr-schrottplatz.de/ ; Ingestion-Lauf 1449 und SELECT auf `/var/lib/schrott-mcp/internal.db` sowie `/var/lib/schrott-mcp/public.db`, Abruf 12.10.2026; `research/checkin-20261008-amr-owner.md`.]
- [Nachprüfung 12.10.2026: Der reguläre Ingestion-Lauf 1473 (zwischen 10:49:50 und 10:49:54 UTC) protokollierte erneut HTTP 502 von http://www.amr-schrottplatz.de und endete mit einem Händlerfehler. Die read-only-Verknüpfung von `current_prices` mit `prices` ergab weiterhin vier aktuelle AMR-Zeilen; die jüngste zugrunde liegende Beobachtung stammt vom 07.10.2026 10:29:14 UTC. Damit liegt kein neuer AMR-Preisnachweis vor; die gespeicherten Werte können veraltet sein. Produktionswerte blieben unverändert. Der Lauf 1473 sowie beide Produktionsdatenbanken wurden ausschließlich lesend geprüft; keine Ersatz-URL oder aktuelle Preisliste ist belegt. Quelle(n): http://www.amr-schrottplatz.de/ ; Ingestion-Lauf 1473 und SELECT auf `/var/lib/schrott-mcp/internal.db` sowie `/var/lib/schrott-mcp/public.db`, Abruf 12.10.2026.]

### Technische Nachprüfung 13.10.2026

- [Prüfung 13.10.2026: Der reguläre Ingestion-Step um 17:04:50 UTC scheiterte erneut mit HTTP 502 und `items_upserted=0`. Ein unabhängiger Abruf von http://www.amr-schrottplatz.de ergab ebenfalls 502; Abrufe von https://www.amr-schrottplatz.de und https://amr-schrottplatz.de waren nicht transportierbar. Die ausschließlich lesende Verknüpfung von `current_prices` und `prices` findet weiterhin vier AMR-Zeilen; die jüngste Beobachtung bleibt vom 07.10.2026 10:29:14 UTC. Es gibt keinen neuen Preisbeleg und keine bestätigte Ersatz-URL. Weder Betriebsschließung noch aktuelle Preise werden daraus abgeleitet; Produktionsdatenbanken blieben read-only. Quelle(n): http://www.amr-schrottplatz.de/ ; HTTPS-Abrufversuche beider Hostvarianten; Ingestion-Step 17:04:50 UTC aus `/var/lib/schrott-mcp/internal.db`; SELECT auf `/var/lib/schrott-mcp/public.db`, 13.10.2026.]

### Technische Nachprüfung 06.12.2026

- [Prüfung 06.12.2026: Der installierte Scheduler meldete für AMR um 15:46 UTC erneut HTTP 502. Ein unabhängiger HTTP-Abruf der www- und nackten Domain lieferte ebenfalls 502; beide HTTPS-Hostvarianten waren im heutigen Abruf nicht transportierbar. Eine sichere Ersatzquelle ist damit weiterhin nicht bestätigt; kein TLS-Bypass, URL-Wechsel oder Parser-Fallback. Read-only `current_prices`/`prices`-Abgleich bestätigt vier AMR-Zeilen; alle haben weiterhin `observed_at=2026-10-07T10:29:14.898857953+00:00` (Kabel/Kupfer 2,19; Kupfer gemischt 6,49; Kupfer Millberry 7,00; Messing 3,97 EUR/kg). Das sind alte Beobachtungen, kein Preisnachweis für den heutigen Tag; ihre fachliche Aktualität lässt sich ohne Quelle nicht verifizieren. Es wird weder eine Betriebsschließung noch eine Preisänderung behauptet. Keine Produktionsdaten geändert; Frontmatter, Status und vorhandene Preise unverändert. Quelle(n): `http://www.amr-schrottplatz.de/`, `http://amr-schrottplatz.de/`, HTTPS-Abrufversuche beider Hosts; Warnereignis aus `journalctl` und ausschließlich lesende Produktionsabfrage, 06.12.2026.]

### Korrektur 18.12.2026 — Betreiberzuordnung offen

- [Korrektur 18.12.2026: `status` von `aktiv` auf `pruefung` und `website_status` von `aktiv` auf `unbekannt` geändert. HTTP-Startseite und Impressum liefern in der Gegenprobe um 02:22 UTC jeweils 502; HTTPS scheitert an einem abgelaufenen Zertifikat. Das bestätigt keine aktive Website, aber auch keine Betriebsschließung. Die amtliche Suche zu HRB 162848 B nennt Hironimus Im- und Export Handelsgesellschaft mbH, AMR als frühere Firma; AD und CD dokumentieren zum 29.06.2026 die Umfirmierung, Plehmpfad 25 und den Handel mit elektronischen Kleinartikeln. Beide Abdrucke gehören zu derselben Registerquelle. Diese Geschäftsanschrift ist kein Schrottplatzbeleg und wird nicht in die Dossieradresse übernommen. Gegenbeleg am bisherigen Standort: ASB bietet auf eigener Leistungsseite Warenannahme und Schrottankauf an Schnellerstraße 20 E, 12439 Berlin, mit derselben Festnetznummer 030 53013220 an; das Impressum nennt dafür ASB Metall & Recycling GmbH und HRB 22295 FF, nicht AMR/Hironimus. Das registerbasierte Webvalid-Profil verwendet ASB Altmetall & Recycling GmbH (Berichtigung 02.06.2026); die Namensabweichung bleibt offengelegt. Übernahmezeitpunkt, Rechtsnachfolge und tatsächlicher Betrieb vor Ort sind nicht unabhängig bestätigt. ASB-Seiten sind eine gemeinsame Eigenquelle, Verzeichnisangaben nur historische Leads. Keine Umbenennung dieses Slugs und keine Übertragung fremder Preise. ANKAUF: die vier AMR-Current-Zeilen wurden read-only unverändert mit Beobachtungsdatum 07.10.2026 bestätigt, kein heutiger Kursnachweis. VERKAUF/GEBÜHREN: keine aktuellen AMR-Belege. Historische Kontakte, Zeiten und Recherchevermerke bleiben erhalten. Quellen/Abrufgrenzen: http://www.amr-schrottplatz.de/ ; http://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; https://www.amr-schrottplatz.de/ ; https://www.handelsregister.de/rp_web/normalesuche/welcome.xhtml (HRB 162848 B, AD/CD, 02:23–02:24 UTC); https://asb-metall.de/ ; https://asb-metall.de/impressum/ (02:26–02:28 UTC, Owner-Gegenlese danach); https://www.webvalid.de/company/ASB+Altmetall+%26+Recycling+GmbH,+R%C3%BCdersdorf+bei+Berlin/HRB+22295+FF ; https://www.ubb.de/old/htm/Wertstoffentsorgung/main.php?bl_id=1&w_id=364 ; read-only Produktionsabgleich und research/amr-availability-recheck-20261218-0220.md.]

### Technische Nachprüfung 19.12.2026

- [Prüfung 19.12.2026: Die produktiven Schritte 46098 in Lauf 7941 (18.12., 18:34 UTC) und 46257 in Lauf 7965 (19.12., 00:38 UTC) meldeten jeweils HTTP 502 mit 0 Upserts und wortgleicher gespeicherter Meldung. Ein davon getrennter begrenzter anonymer Abruf der Startseite um 01:24 UTC lieferte erneut HTTP 502 (150 Bytes, nginx-Fehlerseite). Read-only erneut bestätigt: weiterhin 8 AMR-Preiszeilen und 4 Current-Zeiger. Die Beobachtungsdaten dieser Zeilen wurden in diesem Abgleich nicht erfasst; zuletzt dokumentierte Beobachtungsbasis der vier Current-Preise ist der 07.10.2026 (am 18.12. read-only bestätigt). Das ist kein Nachweis einer Betriebsschließung, Preisänderung oder aktiven Website; status pruefung und website_status unbekannt bleiben unverändert. Keine Ersatz-URL, kein TLS-Bypass und keine Produktionsänderung durch diesen Vermerk. Quelle: http://www.amr-schrottplatz.de ; read-only Produktionsabgleich 19.12.2026 um 01:20 UTC.]

### Technische Gegenprobe 19.12.2026, 06:18 UTC

- [Prüfung 19.12.2026: Je ein getrennter anonymer Abruf der HTTP-Startseite und des HTTP-Impressums lieferte um 06:18 UTC 502 mit nginx-Fehlerseite; HTTPS-Startseite scheiterte bei normaler TLS-Prüfung mit abgelaufenem Zertifikat ohne HTTP-Antwort. Die drei Stichproben belegen weder einen Dauerausfall noch die Fehlerursache oder die Antwortbytes des älteren produktiven Schritts 46257. Keine aktuelle AMR-Preis- oder Kontaktquelle, keine Ersatzdomain und keine Schließung abgeleitet. Die frühere Register- und ASB-Gegenprüfung wurde bei diesen Abrufen nicht wiederholt; ASB ist nicht als Rechtsnachfolge belegt. Bei wieder erreichbarer AMR-Seite zuerst Rechtsträger und Annahmestelle erneut zuordnen, danach Preise prüfen. Quellen: http://www.amr-schrottplatz.de/ ; http://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; https://www.amr-schrottplatz.de/ (Abrufe 19.12.2026, 06:18 UTC).]

### Technische Nachprüfung 19.12.2026, 07:17 UTC

- [Prüfung 19.12.2026: Der produktive Schritt 46417 in Lauf 7989 meldete am 19.12. um 06:41:58 UTC erneut HTTP 502 mit 0 Upserts und wortgleicher gespeicherter Meldung wie die Schritte 46098 und 46257 (69 Zeichen, gleicher SHA-256). Der lesende Abgleich um 07:20 UTC bestätigt weiterhin 8 AMR-Preiszeilen und 4 Current-Zeiger; die Beobachtungen der Current-Zeilen stammen weiterhin vom 07.10.2026. Das ist kein Nachweis einer Betriebsschließung, Preisänderung oder aktiven Website; status pruefung und website_status unbekannt bleiben unverändert. Keine Ersatz-URL, kein TLS-Bypass und keine Produktionsänderung durch diesen Vermerk. Quelle: http://www.amr-schrottplatz.de ; read-only Produktionsabgleich 19.12.2026 um 07:20 UTC.]

### Technische Nachprüfung 19.12.2026, 17:17 UTC

- [Prüfung 19.12.2026: Schritt 46578/8013 meldete um 12:46 UTC HTTP 502 und 0 Upserts; bis einschließlich Lauf 8032 kein Folgeschritt. Getrennte GETs um 17:24 und 17:28 UTC lieferten für HTTP-Startseite und HTTP-Impressum erneut jeweils 502 mit 150-Byte-nginx-Fehlerseite; HTTPS scheiterte bei normaler TLS-Prüfung mit abgelaufenem Zertifikat ohne HTTP-Antwort. Das ist kein Nachweis der früheren Antwortbytes, der Ausfallursache, einer Schließung oder eines Angebotsrückzugs. Keine aktuelle AMR-Preis- oder Identitätsquelle gewonnen, die frühere Register-/ASB-Gegenprüfung nicht wiederholt und ASB nicht als Rechtsnachfolge übernommen. Der lesende Abgleich um 17:24 bestätigt acht Preiszeilen und vier Current-Zeiger, ohne Preis-, Zeiger- oder Annahmezeitstempel ab Beginn des Fehlschritts. Dossierstatus pruefung und Dossier-Website-Status unbekannt unverändert; produktiv um 17:18 noch aktiv/aktiv und um 17:24 weiterhin Website-Status aktiv gespeichert. Die Übernahme der Dossierkorrektur bleibt offen. Keine Ersatzdomain oder TLS-Ausnahme. Quellen: http://www.amr-schrottplatz.de/ ; http://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; https://www.amr-schrottplatz.de/ (separate Abrufversuche 19.12.2026); read-only Schritt-/Fetch-/Journal-/Public-Abgleich.]

### Technische Nachprüfung 19.12.2026, 19:20 UTC

- [Prüfung 19.12.2026: Schritt 46738/8037 meldete um 18:49 UTC HTTP 502 und 0 Upserts; Fetch 46733 ist ein 0/0-Platzhalter. Spätere HTTP-GETs um 19:20 UTC auf Startseite und Impressum liefern erneut 502/150 Bytes nginx; HTTPS scheitert mit abgelaufenem Zertifikat ohne HTTP-Antwort. Erneut gelesene ASB-Leistungsseite und ASB-Impressum nennen die historische Annahmestelle Schnellerstraße 20 E mit gleicher Festnetznummer, aber HRB 22295 FF statt AMR-HRB 162848 B. Das ist eine ASB-Eigenquelle, keine unabhängig belegte Rechtsnachfolge; amtlicher Registerabgleich nicht wiederholt. Keine aktuelle AMR-Preis- oder Kontaktquelle, keine Ersatzdomain und keine Schließung abgeleitet. Produktiv um 19:18 weiter acht Preiszeilen, vier Zeiger und aktiv/aktiv; die Übernahme der bestehenden Dossierkorrektur pruefung/unbekannt bleibt offen. Quellen: http://www.amr-schrottplatz.de/ ; http://www.amr-schrottplatz.de/impressum-und-datenschutz/ ; https://www.amr-schrottplatz.de/ ; https://asb-metall.de/ ; https://asb-metall.de/impressum/ (separate Abrufe 19.12.2026); read-only Schritt-/Fetch-/Journal-/Public-Abgleich.]

### Seed-Übergang 19.12.2026, 20:17 UTC

- [Prüfung 19.12.2026: Die bestehende AMR-Zeile 413 war um 20:18 UTC produktiv weiterhin aktiv/aktiv. In einer getrennten synthetischen Datenbank überführte der veröffentlichte Rust-Seed eine bestehende Zeile für denselben Slug mit altem Payload-Hash (ID 413) auf pruefung/unbekannt (ein Händler geschrieben, bei Wiederholung keiner). ID und Erstsichtungszeit blieben erhalten. Gegenprobe: Bei nachträglich veränderten Statusspalten und bereits passendem Hash korrigierte die Wiederholung keine der Spalten. Fixture-Hashes sind wegen enthaltener Notizen und Anreicherungen keine Sollwerte für Produktion. Die anschließende echte Vollkopieprobe um 20:30–20:32 auf d8f029e5 stellte AMR ebenfalls auf pruefung/unbekannt und Goldschanzes Freitag richtig. Historischer v19-Abzug von 09:20 UTC, nicht der Abendbestand oder der neue Kandidat: 84 Händler geändert (zwei Zielhändler und 82 andere), Wiederholung ohne Deltas, Preis-/Zeiger-/Annahmebestände und 24 vorbestehende FK-Verletzungen unverändert; keine Releasefreigabe. Keine neue Identitätsquelle und keine Änderung der bisherigen fachlichen Einstufung. Grundlage: bestehende Recherche zu AMR/ASB vom 18. und 19.12.; lesender Produktionsabgleich und private Seed-/Store-Probe auf d8f029e5.]
