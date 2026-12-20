---
slug: rp-florsheim-dalsheim-schrott-metallhandel-doring
name: Schrott- & Metallhandel Döring GmbH
trader_type: metallhaendler
state: RP
city: Flörsheim-Dalsheim
street: 'Am Trappenberg 7'
postcode: '67592'
phone: '06243 9002042'
email: 'info@schrott-metallhandel-doering.de'
opening_hours: 'Mo-Fr 08:00-16:00, Sa 07:00-12:00'
website: https://schrott-metallhandel-doering.de/
website_status: 'aktiv'
status: aktiv
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: Schrottankauf Rheinland-Pfalz (RP) — Recherche
provenance_ankauf_raw: Ankauf Ja
provenance_origin: table
---

# Schrott- & Metallhandel Döring GmbH

## Überblick

_Noch kein Überblick — bei nächster Welle aus description/notes kuratieren._

## Timeline

### Importiert (Seed-Stand 2026-09-30)

- Kupfer, Messing, Alu, VA, Kabel, Hartmetall, Katalysatoren (Preisliste)

### Recherche 01.10.2026

- [Recherche 01.10.2026: Feedback 2581 berechtigt (mit Restunsicherheit) — Betreiber-Impressum (Schrott und Metallhandel Döring GmbH, Am Trappenberg 7, 67592 Flörsheim-Dalsheim, GF Daniel Döring) + Kontakt (selbe Adresse, Tel. 06243 9002042, Fax ...-2043, info@schrott-metallhandel-doering.de, Büro-Zeiten Mo-Fr 08:00-16:00, Sa 07:00-12:00) konsistent → street/postcode/phone/hours/Zweit-Mail gefüllt; KEIN HRB im Impressum (nur Steuernummer 44/031/3252/0), kein HR-Spiegel-Treffer → keine Owner-Ausnahme, keine HR-Kongruenz; Impressum-Mail kat-guru@gmx.de (DB-Bestand) nur hier vermerkt, Frontmatter folgt Kontakt-Klartext; Hinweis „Montag & Dienstag geschlossen" ist im HTML auskommentiert → ignoriert; Koordinaten neu zu geocodieren; Quelle(n): https://schrott-metallhandel-doering.de/impressum.php, https://schrott-metallhandel-doering.de/kontakt.php (eine Website = formal EIN Beleg, Restunsicherheit offengelegt)]

### Technische Prüfung 19.12.2026, 17:17 UTC

- [Prüfung 19.12.2026: Schritt 46586/8014 scheiterte um 13:01 UTC mit Preisliste leer und 0 Upserts; Fetch 46581 ist ein 0/0-Fehlerplatzhalter ohne Antwortkörper, kein nachgewiesener HTTP-Fehler. Bis einschließlich Lauf 8032 kein Folgeschritt. Der getrennte Betreiberabruf um 17:20 UTC zeigt statt Sortenpreisen eine Betriebsferienzeile; die Tabelle nennt 20.12.26 - 10.01.27, das Karussell abweichend 20.11.26 -10.01.27. Beginn nicht geraten, kein dauerhafter Rückzug oder Ende der Annahme abgeleitet. Der unveränderte Handler liest diese späteren Bytes im Offline-Harness als null Preise, null Annahmen und einen Skip, nicht als den historischen Fehler; 8/8 Tests grün. Das ist nur eine Parser-/Transportprobe, kein Recorder-, Scheduler- oder Schreibsperrennachweis. Lesend um 17:24 weiter 44 Preiszeilen, 15 Current-Zeiger und 16 Annahmen ohne Preis-, Zeiger- oder Annahmezeitstempel ab Beginn des Fehlers. Die Ferienmeldung widerlegt deren historische Beträge nicht numerisch; kein Ausblenden oder Löschen von Historie. Der getrennte North-Data-Abruf um 17:26 UTC nennt nun Schrott- & Metallhandel Döring GmbH, Am Trappenberg 7, 67592 Flörsheim-Dalsheim und AG Mainz HRB 43973: positiver Spiegelbefund als datierte Ergänzung zum erfolglosen Spiegelabgleich vom 01.10., kein aktueller amtlicher Registerauszug. Keine Identitäts- oder Stammdatenkorrektur. Quellen: https://schrott-metallhandel-doering.de/ankauf.php ; https://schrott-metallhandel-doering.de/impressum.php ; https://schrott-metallhandel-doering.de/kontakt.php ; https://schrott-metallhandel-doering.de/ ; https://www.northdata.de/Schrott-%20%26%20Metallhandel%20D%C3%B6ring%20GmbH,%20Fl%C3%B6rsheim-Dalsheim/Amtsgericht%20Mainz%20HRB%2043973 (separate Abrufe 19.12.2026); read-only Schritt-/Fetch-/Journal-/Public-Abgleich.]

### Technische Nachprüfung 19.12.2026, 19:21 UTC

- [Prüfung 19.12.2026: Schritt 46746/8038 endete um 19:04 UTC mit warning und 0 Upserts: keine Preise oder Annahmen, eine Betriebsferienzeile übersprungen; passender canary-WARN und wortgleiche INFO-Schrittzusammenfassung belegt. Fetch 46741 (200, 35.250 Bytes) ist anders als der ältere 0/0-Platzhalter kein Scrape-Fehler. Separate Betreiber-GETs um 19:21 UTC bleiben bytegleich mit 17:20: Tabelle 20.12.26 - 10.01.27, Karussell abweichend 20.11.26 -10.01.27. Ferienbeginn weiter offen; die Tabellenangabe im Skip löst den Widerspruch nicht. Read-only um 19:23 weiter 44 Preiszeilen, 15 schlüsselrichtige Current-Zeiger und 16 positive Annahmen, ohne neue Preis-, Zeiger- oder Annahmezeitstempel seit beiden Schritten. Der Warnschritt hat dagegen Website-Prüf- und Händler-Änderungszeitstempel aktualisiert; keine allgemeine Schreibsperre behauptet. Kein aktueller Sortenpreis, Rückzug oder Löschauftrag abgeleitet. Spätere Antwortbytes und Längen rekonstruieren weder Produktionsbody noch Build. Quellen: https://schrott-metallhandel-doering.de/ankauf.php ; https://schrott-metallhandel-doering.de/ ; https://schrott-metallhandel-doering.de/kontakt.php ; https://schrott-metallhandel-doering.de/impressum.php (separate GETs 19.12.2026); read-only internal.db/public.db und Journal; research/checkin-20261219-1917-owner.md.]

### Prüfung 19.12.2026, 21:21 UTC: zwei veröffentlichte Kontaktadressen

- [Prüfung 19.12.2026: Die Kontaktseite der Schrott- & Metallhandel Döring GmbH in Flörsheim-Dalsheim nennt weiterhin die im Dossier gewählte Mailadresse, das Impressum die abweichende Adresse aus dem gespeicherten Bestand. Für den Kundenkontakt bleibt die Kontaktseitenangabe maßgeblich im Dossier. Die Impressumsangabe ist damit nicht widerlegt. Beide Seiten gehören zu einem Betreiber, keine unabhängigen Bestätigungen oder Zustelltests. Auf der privaten Diagnosekopie mit c9943633 wechselte Händler 1691 durch den Seed zur Kontaktseiten-Mail. Der Handler liest dagegen die Impressums-Mail und kann sie wieder eintragen. Das ist keine bloße Schreibvariante. Keine Änderung von Öffnungszeiten oder Preisen abgeleitet. Quellen: https://schrott-metallhandel-doering.de/kontakt.php ; https://schrott-metallhandel-doering.de/impressum.php (Abrufe 19.12.2026, 21:21 UTC); getrennte private Seed- und Kontaktprüfung vom 19.12.2026.]

### Handler-Korrektur 19.12.2026, 22:18 UTC: Impressums-Mail überschreibt Kundenkontakt nicht mehr

- [Korrektur 19.12.2026: Unabhängige Betreiberabrufe um 22:18 UTC bestätigen die Zuordnung: Die Kontaktseite nennt info@schrott-metallhandel-doering.de als Klartext im Anschriftenblock (#sidebar, Zeile mit E-Mail-Symbol); der einzige mailto-Link der Kontaktseite steht im Widerrufshinweis des Kontaktformulars und führt zur Impressumsadresse. Beide Seiten nennen Am Trappenberg 7, 67592 Flörsheim-Dalsheim und denselben Betreiber; zur Zustellbarkeit wird nichts behauptet. Der Döring-Handler gibt die Impressums-Mail daher künftig nicht mehr als schreibbares Kundenkontaktfeld zurück (nur Anwesenheitsprüfung, leeres E-Mail-Feld wird von der Anreicherung übersprungen); Anschrift und Telefon aus dem Impressum bleiben Anreicherung. Neuer Regressionstest (Seed mit Kontaktseiten-Mail, echter Refresh mit Impressums-Fixture, erneuter Seed mit 0 Writes) war vor der Änderung rot mit der Impressumsadresse statt der Seed-Adresse und danach grün. Lesend um 22:17 UTC stand produktiv noch die Impressumsadresse (zuletzt geändert 19:04 UTC); keine Produktionsänderung in diesem Check-in. Die Korrektur gilt erst nach autorisiertem Rollout und lesendem Produktionsabgleich als übernommen; ein leerer Refresh allein repariert einen bereits gespeicherten Impressumsbestand nicht. Keine Änderung der allgemeinen Seed- oder Recorder-Regeln, keine Öffnungszeit- oder Preisänderung. Quellen: https://schrott-metallhandel-doering.de/kontakt.php ; https://schrott-metallhandel-doering.de/impressum.php (Abrufe 19.12.2026, 22:18 UTC); read-only Produktionsabgleich 22:17 UTC; Handler-Regressionstest im privaten Offline-Lauf.]

### Technische Nachprüfung 20.12.2026, 01:21 UTC: Betriebsferien statt Preisliste

- [Prüfung 20.12.2026: Schritt 46905/8062 endete um 01:07 UTC mit warning und 0 Upserts: 0 Preise übernommen, 1 übersprungene Zeile (Betriebsferien 20.12.26 - 10.01.27 (kein Preis)), CANARY 0 Parses; Fetch 46900 verzeichnet HTTP 200 und 35.250 Bytes, anders als der ältere 0/0-Platzhalter kein Abruffehler. Der getrennte Betreiberabruf um 01:21 UTC (HTTP 200, 35.250 Bytes; SHA-256 a92594f370a6659b85d690899a6a251730e17dc38c30af900e585183339c256a) zeigt in der Preisliste nur diese eine Datenzeile mit der Preisangabe "Keine Email keine TEL ?? € / Geschlossen" statt Sortenpreisen; Startseite und Karussell nennen abweichend 20.11.26 -10.01.27, beide Angaben enden am 10.01.27. Der Ferienbeginn bleibt widersprüchlich und wird nicht geraten; eine weitere Preisseite oder ein Preis-PDF wurde nicht gefunden, die genannte Auszahlungsschwelle ist kein Ankaufspreis. Read-only um 01:20 UTC weiter 44 Preiszeilen, 15 Current-Zeiger und 16 Annahmen ohne neue Zeitstempel; die vorhandenen Preise bleiben Bestand und werden durch die Ferienliste weder bestätigt noch zurückgenommen. Kontaktlage unverändert erneut geprüft: Kontaktseite nennt info@schrott-metallhandel-doering.de als Klartext im Anschriftenblock, Impressum und Datenschutz die andere veröffentlichte Adresse, der einzige mailto-Link führt zum Formularwiderruf; Rollen und Handler-Verhalten (Impressums-Mail wird nicht zurückgegeben) unverändert, keine Zustellbarkeitsbehauptung. Kein Handler- oder Frontmatter-Eingriff: Die Warnung ist die erwartete CANARY-Reaktion auf die reale Ferienliste. Quellen: https://schrott-metallhandel-doering.de/ankauf.php ; https://schrott-metallhandel-doering.de/impressum.php ; https://schrott-metallhandel-doering.de/kontakt.php ; https://schrott-metallhandel-doering.de/datenschutz.php ; https://schrott-metallhandel-doering.de/ (separate GETs 20.12.2026, 01:21 UTC); read-only internal.db/public.db und Journal.]
