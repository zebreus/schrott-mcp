---
slug: by-regensburg-kernschrott-recycling
name: Kernschrott Recycling
trader_type: schrotthaendler
state: BY
city: Regensburg
street: Dieselstr. 7
postcode: '93053'
phone: 0941 4639390
email: info@kernschrott-recycling.de
opening_hours: Mo-Fr 08:00-12:00+13:00-17:00
website: http://www.kernschrott-recycling.de
website_status: aktiv
status: aktiv
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: 'Neu: Website-verifiziert, Ankauf ja (11)'
provenance_ankauf_raw: ja
provenance_origin: table
---

# Kernschrott Recycling

## Überblick

Kernschrott Recycling UG (haftungsbeschränkt), Dieselstr. 7, 93053 Regensburg, ist ein Schrott-
und Sondermetallhändler mit Schwerpunkt Elektroelektronikschrott, Kabel und Containern; das
Impressum weist HRB 12051 Regensburg und Michael Bitterbier als Geschäftsführer aus. Für die
Elektrofraktion führt die Betreiberseite eine Preisseite mit 42 Positionen je Kilogramm, Stand
06.10.2026, überwiegend mit Zahlenwerten und drei Positionen nur auf Anfrage; die Preise sind
als unverbindlich gekennzeichnet und setzen eine Rücksprache vor dem Verkauf voraus. Die
interne Annahmeliste hält 19 Materialannahmen mit ihren jeweiligen Variantenbedingungen und
einem globalen Gefahrstoffausschluss fest; Leiterplatten der Klasse 3 bleiben wegen des
Widerspruchs zwischen Sortenbeschreibung und Ankaufsausschluss in Quarantäne und gelten nicht
als bestätigte Annahme. Offen bleibt, welche Preise für die übrigen Schrottfraktionen gelten.

## Timeline

### Importiert (Seed-Stand 2026-09-30)

- Schrott-/Sondermetallankauf, Kats, E-Schrott, Container

### Recherche 01.10.2026

- [Recherche 01.10.2026: berechtigt eingearbeitet — PLZ 93053, Tel. 0941 4639390, E-Mail info@kernschrott-recycling.de, Zeiten Mo-Fr 08:00-12:00+13:00-17:00, website_status aktiv; Beleglage: Betreiber-Footer + Oeffnungszeiten-Seite + Impressum (HRB 12051 Regensburg, HR-kongruent, Owner-Ausnahme greift); Quelle(n): http://www.kernschrott-recycling.de + /oeffnungszeiten.html + /impressum.html (Abruf 01.10.2026)]

### Handler-Recherche 08.10.2026

- [Recherche 08.10.2026: Elektronikankauf derselben Kernschrott-Recycling UG (haftungsbeschränkt), Dieselstr. 7, 93053 Regensburg, HRB 12051, Geschäftsführer Michael Bitterbier; Impressum und Preisliste bestätigen die bestehende Betreiber-/Standortzuordnung. Legacy-URL ?seite=elektro leitet auf https://www.kernschrott-recycling.de/elektro weiter. Dort 42 Positionen, alle Preis / kg, Seitenstand 06.10.2026. 38 numerische Preise einschließlich Lüfter 0,00 EUR/kg, 3 Preise auf Anfrage nur als Annahmen. Leiterplatten Kl. 3 wird wegen Widerspruch zwischen gefährlichen Stoffen in der Sortenbeschreibung und dem seitenweiten ausdrücklichen Ankaufsausschluss laut quarantänisiert, nicht als unbedingter Ankauf übernommen. Preise unverbindlich, Rücksprache vor Verkauf; Sortierbedingungen bleiben in Rohlabels/Preisnotizen. Quelle(n): https://www.kernschrott-recycling.de/elektro + https://www.kernschrott-recycling.de/impressum (Abruf 08.10.2026)]

### Handler-Review-Korrektur 10.10.2026

- [Korrektur 10.10.2026: Die 3 Anfragefraktionen sind nicht die gesamte Annahmematrix: der Handler speichert nun 19 explizite Materialannahmen mit allen jeweiligen Variantenbedingungen, validierter Unverbindlichkeit/Rücksprache und globalem Gefahrstoffausschluss. Class 3 bleibt ausdrücklich keine bestätigte Annahme; ihre Quarantänebegründung wird nur bei unverändert validiertem Quellenzustand ausgegeben. Listenverlust, verlorene Pflichtbeschreibung, geänderte globale Vorbehalte und numerisch→Anfrage blockieren den gesamten Snapshot bis Neubewertung. Vorhandene Current-Preise verbleiben dann mit alter Beobachtung; kein automatischer Withdrawal. Gleichbleibende Beträge dedupliziert der bestehende Store und aktualisiert Beobachtung/Notizen, nicht immutable Bedingungshistorie. `exact` heißt exakt gelesener Listenbetrag, keine Verbindlichkeitsgarantie. Query-Joins, Tests und offene Produktionsgates: research/handler-owner-kernschrott-20261008.md. Quellen: https://www.kernschrott-recycling.de/elektro ; https://www.kernschrott-recycling.de/impressum .]
### Preispflege 05.12.2026

- [Korrektur 05.12.2026 (Preispflege): **Ein 0,00-Stand ist kein Angebot, sondern ein Nullwert.** Der Handler las die beiden Positionen `CDs` und `Lüfter` der Preisliste als Preise und veroeffentlichte sie mit 0,00 EUR/kg: der Current-Pointer der optischen Datentraeger fiel am 04.12.2026 22:34 UTC von 0,100 auf 0,000 EUR/kg (der Canary meldete den Preissprung), der Pointer des Luefters stand schon seit dem 17.10.2026 17:50 UTC auf 0,000 EUR/kg (die Beobachtung wurde am 04.12.2026 22:34 UTC in derselben Zeile erneuert). Nach der Hausregel (vgl. `altmetalle_kraft`, `boehner_altmetalle`, `cederbaum`, `allgaeu_zinn`, `agh_altgoldhandel`, `beller`) ist ein 0,00-Stand kein Angebot: der Handler ueberspringt die beiden Zeilen laut (`Preis 0,00, kein Angebot`) und schreibt keinen Preis; die Annahmen der Materialien `optische-datentraeger` und `luefter` bleiben erhalten, weil der Betreiber die Positionen weiterhin in der Preisliste fuehrt; Migration 17 zieht genau die beiden Current-Pointer zurueck (Population 2 von 2 gegen eine Kopie der Produktionsdatenbank geprueft, Historie unveraendert, `user_version` 16 auf 17). Quellen: https://www.kernschrott-recycling.de/elektro (Abruf 05.12.2026, 42 Positionen, alle Preis / kg, die Zeilen `CDs` und `Lüfter` mit 0,00 €) ; https://www.kernschrott-recycling.de/impressum .]
