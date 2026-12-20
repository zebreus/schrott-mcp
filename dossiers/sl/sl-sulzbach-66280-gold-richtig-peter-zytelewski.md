---
slug: sl-sulzbach-66280-gold-richtig-peter-zytelewski
name: GOLD richtig (Peter Zytelewski)
trader_type: sonstige
state: SL
city: Sulzbach/Saar
street: Bahnhofstr. 9
postcode: '66280'
phone: ''
email: ''
opening_hours: ''
website: http://www.goldpit.de
website_status: ''
status: aktiv
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: Nachtrag Audit-Runde 4 (27.09.2026) — Kandidatenaudit R1+R2 (21)
  + Seed-Website-Sweep
provenance_ankauf_raw: ja
provenance_origin: table
---

# GOLD richtig (Peter Zytelewski)

## Überblick

_Noch kein Überblick — bei nächster Welle aus description/notes kuratieren._

## Timeline

### Recherche 01.10.2026 (Feedback-Triage ID 3002)

- [Recherche 01.10.2026 (Feedback-Triage ID 3002): Feedback teilweise berechtigt — city 'Sulzbach 66280' → 'Sulzbach/Saar', postcode '66280' (Format, aus city-Feld übernommen) eingearbeitet. Festnetz 06897-9388920, Mobil 0177-2604991, E-Mail mail@sulzbach-goldankauf.de, Adresse Bahnhofstr. 9 nur Timeline: Betreiber-Impressum (Einzelunternehmen Peter Zytelewski) als Einzelbeleg, kein Zweitbeleg/HRB, Homepage-Fetch liefert nur Startseiten-Content → kein Frontmatter-Fill für phone/e-mail. Versandankauf (Privatkunden Gold/Silber per Versand, Ankauf ohne Termin während Öffnungszeiten) nur Timeline: kein strukturierter dropoff_json-Fill (keine Kundentypen-Belege). Öffnungszeiten auf Startseite nicht gefunden. Quelle(n): sulzbach-goldankauf.de/impressum.html + / (Betreiber-Primärquelle, abgerufen 01.10.2026).]

### Importiert (Seed-Stand 2026-09-30)

- Gold/Silber/Zahngold/Münzen, Tagespreise, Versandankauf PREISLISTE: http://www.goldpit.de/gold-ankaufrechner.html
- Adresse: Sulzbach 66280, Bahnhofstr. 9

### Korrektur 18.12.2026 — Goldpit und Sulzbacher Versandankauf

- [Korrektur 18.12.2026: Goldpit beschreibt im Impressum einen Marktplatz auch für fremde Inserate. Die Versandseite von GOLD richtig nennt Peter Zytelewski als Empfänger für den Goldankauf in Sulzbach. Um 14:18:34 UTC leitete die gespeicherte HTTP-Startseite per 301 nur auf HTTPS desselben Hosts weiter. Dort lieferten Startseite und alter Ankaufrechner jeweils HTTP 503 mit Wartungshinweis, keine Weiterleitung zur Sulzbach-Domain und keinen Beleg für eine Geschäftsschließung. Für denselben Laden nennt Gelbe Seiten goldpit.de, Vestonaut dagegen sulzbach-goldankauf.de. Beide Verzeichnisse sind Hinweise; weder sie noch die gemeinsame Betreiberangabe belegen einen Domainwechsel. Die Nachfolge bleibt offen. Quellen (GET, 14:18–14:21 UTC): http://www.goldpit.de/ ; https://www.goldpit.de/ ; https://www.goldpit.de/gold-ankaufrechner.html ; https://www.goldpit.de/impressum.html ; https://www.sulzbach-goldankauf.de/impressum.html ; https://www.sulzbach-goldankauf.de/gold-einsenden.html ; https://www.gelbeseiten.de/gsbiz/bd0da742-2f03-4d00-96df-93ec31041c24 ; https://vestonaut.com/edelmetallhaendler/sulzbach-goldankauf-de .]

### Technische Nachprüfung 19.12.2026, 12:18 UTC

- [Prüfung 19.12.2026: Schritt 46544 in Lauf 8008 meldete um 11:30 UTC erneut „Adress-Block fehlt“ und 0 Upserts. Der spätere Impressumsabruf (200, 8.953 Bytes) ist bytegleich mit dem Abruf vom 18.12. um 11:56 UTC: Die Anbieteradresse steht im Absatz nach der DDG-Überschrift, nicht im früher markierten Span. Das ist mit der alten Parserbedingung vereinbar; die Antwortbytes des Fehlschritts und sein Build sind nicht belegt. Im statischen HTML der getrennten Sulzbacher Startseite standen bei den Ankaufspreisen je Gramm für 750er, 585er und 333er Gold nur Platzhalter; eine Währungsangabe und der Inhalt des getrennt verlinkten Rechners sind damit nicht belegt. Händler 10810 weiterhin ohne Preise oder Current-Zeiger, mit drei Annahmezeilen. Goldpit lieferte auf Startseite und altem Rechner weiter 503; das Impressum nennt denselben Betreiber im Marktplatz-Kontext. Kein belegter Domainwechsel oder Schließungsnachweis. Quellen: read-only internal.db und public.db; https://www.sulzbach-goldankauf.de/impressum.html ; https://www.sulzbach-goldankauf.de/ ; https://www.goldpit.de/ ; https://www.goldpit.de/gold-ankaufrechner.html ; https://www.goldpit.de/impressum.html (19.12.2026, 12:18 UTC).]

### Technische Nachprüfung 19.12.2026, 18:29 UTC

- [Prüfung 19.12.2026: Schritt 46704/8032 meldete um 17:33 UTC erneut „Adress-Block fehlt“ und 0 Upserts; Fetch 46699 (0/0) enthält keine Antwortbytes. Das spätere Impressum um 18:29 UTC enthält den Anbieterabsatz und ist bytegleich mit dem Abruf um 12:18. Der frühere Offline-Test vom 18.12. deckte ein Impressum mit demselben SHA-256 ab; er beweist keinen heute ausgeführten Produktionsbuild. Keine neue Änderung am veröffentlichten Handler. Die spätere Startseite liefert weiter nur Platzhalter, Goldpit-Startseite und alter Rechner HTTP 503; daraus folgen weder Preis noch Domainwechsel oder Schließung. Bestand Händler 10810: 0 Preise, 0 Current-Zeiger, 3 Annahmen. Quellen: read-only internal.db/public.db; https://www.sulzbach-goldankauf.de/impressum.html ; https://www.sulzbach-goldankauf.de/ ; https://www.goldpit.de/ ; https://www.goldpit.de/gold-ankaufrechner.html ; research/checkin-20261218-1222-owner.md.]

### Vertiefung 20.12.2026: Annahmebedingungen und Versandgrenze

- [Recherche 20.12.2026: Die zusätzlich um 00:20 UTC gesicherten Sulzbacher Rechner- und Konditionen-HTMLs belegen €/g und die Kategorien „Barren & Münzen“, „Tragbar / nutzbar“ und „Defekt / nicht nutzbar“, aber keine befüllten aktuellen Preisbeträge oder Kursstände. Die 0,00-€-Summen des leeren Rechners sind keine Nullpreise. Der reguläre Versandablauf gilt für Privatkunden mit Goldgegenständen; Silber darf nur nach vorheriger ausdrücklicher Zustimmung eingesendet werden und wird individuell geprüft. Das präzisiert die alte pauschale Gold/Silber-Versandnotiz, ohne einen Annahmerückzug zu behaupten. Die separate Homepage um 00:19:56 UTC nennt 750/585/333 Gold und „Barren & Münzen“; die beiden anderen Kategorien allein belegen dort kein Katalogmaterial. Die Offline-Probe des echten Recorders wies einen zusätzlichen Schlüsselkonflikt nach: Mehrere Goldbedingungen überschrieben sich. Der Handler bündelt nun belegte Bedingungen je Material; aus diesem Homepage-Capture ergibt sich eine Goldannahme mit 333, 585, 750 und Münzen/Barren. Die unqualifizierten Kategorien bleiben laute Skips; bestehende Silber-/Zahngoldzeilen werden nicht zurückgezogen. Keine Preise, neuen Kontakte oder Website-Markierung aus dieser Probe; die Goldpit-Nachfolge bleibt offen. Das ist keine Erklärung der unbekannten Antwortbytes von Schritt 46863/8056 und kein produktiver Korrekturbeleg. Quellen: https://www.sulzbach-goldankauf.de/ ; https://www.sulzbach-goldankauf.de/impressum.html ; https://www.sulzbach-goldankauf.de/gold-ankaufrechner.html ; https://www.sulzbach-goldankauf.de/gold-ankaufskonditionen.html ; https://www.sulzbach-goldankauf.de/gold-einsenden.html (getrennte GETs 20.12.2026); research/checkin-20261220-0017-owner.md.]
