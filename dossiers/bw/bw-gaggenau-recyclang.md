---
slug: bw-gaggenau-recyclang
name: recycLANG
trader_type: schrotthaendler
state: BW
city: Gaggenau
street: Im Holderwäldele 1
postcode: '76571'
lat: 48.8258331
lon: 8.2964737
phone: 07225 76599
email: containerservice@recyclang.de
opening_hours: ''
website: https://recyclang.de/
website_status: aktiv
status: pruefung
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: Neueinträge ohne Website (Register/Verzeichnis, Handeln-Flag)
provenance_ankauf_raw: unklar
provenance_origin: table
---

# recycLANG

## Überblick

_Noch kein Überblick — bei nächster Welle aus description/notes kuratieren._

## Timeline

### Recherche 01.10.2026

- [Recherche 01.10.2026 (Feedback-Triage ID 2817): Feedback sachlich zutreffend, aber NICHT eingearbeitet (nur Note) — Betreiber-Platzhalter (einzeln abgerufen 01.10.2026): 'recycLANG GmbH & Co. KG, Umwelt- und Containerservice, Im Holderwäldele 1, 76571 Gaggenau, Tel. 07225-76599 / 07225-91669-0, containerservice@recyclang.de, GF Martin Lang; Entsorgungspartner für Industrie-/Gewerbe-/Privatkunden; Webseite in Überarbeitung'. Zweittelefon 07225-91669-0 hier dokumentiert, KEIN Fill (Platzhalter-Site fails aktuell-Kriterium → keine Owner-Ausnahme; Zweitbeleg fehlt). trader_type-Klärfall (Umwelt-/Containerservice, kein Schrotthandel prominent) — keine Typ-Änderung ohne Zweitbeleg. Adresse/Telefon/E-Mail im Dossier bereits korrekt. Status bleibt pruefung. Quelle(n): recyclang.de/ (Betreiber-Platzhalter; Zweitbeleg ausstehend).]

### Importiert (Seed-Stand 2026-09-30)

- Recycling/Schrott
- Adresse: Gaggenau (mglw. Lang-Gruppe, Klärung offen) [Website-Recherche website: services: Umwelt- und Containerservice; customer_types: Industrie-, Gewerbe-, Privatkunden; notes: Einseitige Baustellen-Website (in Überarbeitung); GF Martin Lang.]

### Preisliste 05.12.2026

- [Recherche 05.12.2026: **Keine Ankaufspreisliste gefunden; der Auftritt ist eine reine Platzhalterseite ohne jeden Leistungs-, Sorten- oder Preisinhalt.** Der Live-Abruf von `https://recyclang.de/` am 05.12.2026 liefert eine Seite mit HTTP 200 und dem Text `Webseite in Überarbeitung`; enthalten sind ausschließlich Firmierung und Kontakt (`recycLANG GmbH & Co. KG, Umwelt- und Containerservice, Im Holderwäldele 1, 76571 Gaggenau`, `Tel.: 07225-76599 / 07225-91669-0`, `Geschäftsführer: Martin Lang`, `Ust-Ident-Nr.: DE 236062312`, `Steuer-Nr.: 39464/56905`) sowie der Link auf die Anfahrskizze. Die generischen Preispfade `/preise`, `/preisliste`, `/ankauf`, `/ankaufspreise`, `/downloads`, `/download`, `/sorten`, `/service`, `/leistungen`, `/schrott`, `/metall` und `/rohstoff` liefern dort HTTP 404. **ANKAUF:** es wird **kein** Material, **keine** Sorte, **kein** Betrag, **keine** Einheit und **kein** Stand genannt; eine Preisliste existiert auf diesem Auftritt nicht. **VERKAUF:** kein Verkaufssortiment. **GEBÜHREN:** keine Gebühren- oder Tariftabelle. **Anschrift (abweichend, prüfbedürftig):** die einzige weitere Quelldatei des Auftritts, die PDF `Anfahrskizze Lang-Recycling Gaggenau`, nennt als Adresse `Gerhard Lang GmbH & Co. KG` mit `Metall-Recycling` und `Wilhelm-Lang-Strasse 1-3` in `76571 Gaggenau` und `www.lang-recycling.de`, während die Website `recycLANG GmbH & Co. KG` mit `Im Holderwäldele 1` führt; der Lageskizze ist zu entnehmen, dass `Werk 1;Zentrale` an der `Im Holderwäldele` liegt, die Anschrift der `Gerhard Lang GmbH` aber als `Wilhelm-Lang-Strasse 1-3` angegeben ist. Die im Frontmatter geführte Anschrift `Im Holderwäldele 1, 76571 Gaggenau` ist damit weiterhin durch die Betreiberseite belegt; die abweichende Firmen- und Straßenangabe der PDF ist ein offener Zuordnungs- und Geocodierungspunkt. Quelle(n): https://recyclang.de/ ; https://recyclang.de/doku/anfahrt.pdf (Abruf 05.12.2026).]
### Geokodierung 05.12.2026

- [Owner-Korrektur 05.12.2026: **Der gespeicherte Standortpunkt war eine runde Platzhalter-Zahl und wird durch den adresskonformen Punkt ersetzt.** Die read-only Produktionszeile zeigte fuer diesen Slug **48.80000/8.33330** (`public.db`, 05.12.2026); die Koordinate liegt rund **3,9 km** von der belegten Betreiberanschrift entfernt und ist mit gerundeten Werten **48.8/8.3333** eingetragen - ein Platzhalter, kein gemessener Punkt. Die **Anschrift** ist betreiberseitig belegt: die Betreiberseite nennt live `recycLANG GmbH & Co. KG, Umwelt- und Containerservice`, `Im Holderwaeldele 1`, `76571 Gaggenau` (Abruf 05.12.2026, HTTP 200). Die **Koordinate** ist zweifach belegt: die Nominatim-Vorwaertssuche nach `Im Holderwaeldele 1, 76571 Gaggenau` liefert **48.8258331/8.2964737** und das OSM-Objekt **way 325388067** traegt `name` **recycLANG**, `addr:street` **Im Holderwaeldele**, `addr:housenumber` **1** und `addr:postcode` **76571** mit dem Zentrum **48.825810/8.296446** - die beiden Angaben liegen rund **4 m** auseinander und bezeichnen denselben Gebaeudekomplex. Der Dossier-Punkt ist ein **Adresspunkt** und traegt **keine** Praezisionsbehauptung. Das Dossier fuehrt jetzt `lat: 48.8258331` und `lon: 8.2964737`; beim naechsten regulaeren Seed ersetzt das Paar den gespeicherten Platzhalter. **Offen** bleibt die **Firmenzuordnung** (die Anfahrskizze des Betriebs nennt `Gerhard Lang GmbH & Co. KG` und `lang-recycling.de`, die Website dagegen `recycLANG GmbH & Co. KG`): die Anschrift ist belegt, die Rechtsform des Betreibers an dieser Adresse bleibt offen und wird hier **nicht** behauptet. Quellen: https://recyclang.de/ ; https://nominatim.openstreetmap.org/search?q=Im%20Holderw%C3%A4ldele%201%2C%2076571%20Gaggenau&format=jsonv2&addressdetails=1 (Abruf 05.12.2026) ; OSM-Objekt way 325388067 (https://api.openstreetmap.org/api/0.6/map?bbox=8.2900000,48.8200000,8.3050000,48.8300000, Abruf 05.12.2026) .]
