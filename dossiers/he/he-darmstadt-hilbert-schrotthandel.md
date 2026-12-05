---
slug: he-darmstadt-hilbert-schrotthandel
name: Hilbert Schrotthandel
trader_type: metallhaendler
state: HE
city: Darmstadt
street: Kirschenallee 176
postcode: '64293'
phone: ''
email: ''
opening_hours: ''
website: https://schrotthandel-hilbert.de/
website_status: aktiv
status: pruefung
description: 'Schrotthandel und Metallservice aus Darmstadt mit Buntmetall-Ankauf zu Tageshöchstpreisen, Ladekran-LKW und kostenfreiem Container fuer die Abholung; ausserdem Demontage- und Abbrucharbeiten sowie Entruempelung und Haushaltsauflösung. Zwei Anschriften im Betreiberauftritt: Kirschenallee 176 (Fusszeile) und Akazienweg 7 (Anfahrt-Link), beide 64293 Darmstadt - die Strasse bleibt deshalb offen.'
dropoff_json: ''
pickup_json: '{"allowed": true, "conditions": "Abholung mit Ladekran-LKW; fuer die Abholung stellt der Betrieb einen kostenfreien Container bereit; Demontage- und Abbrucharbeiten sowie Entruempelung und Haushaltsauflösung werden angeboten (schrotthandel-hilbert.de, Abruf 30.10.2026)."}'
provenance_section: Nachtrag Audit-Runde 2 (27.09.2026)
provenance_ankauf_raw: ja
provenance_origin: table
---

# Hilbert Schrotthandel

## Überblick

Schrotthandel und Metallservice aus Darmstadt, betrieben von **Damiano Hilbert** und **Horst Hilbert**
(Einzelunternehmen ohne HRB). Der Betreiberauftritt `schrotthandel-hilbert.de` ist am 30.10.2026 auf
**eine einzige Seite reduziert**: alle Unterpfade (`/schrott`, `/demontage`, `/entruempelung`,
`/uber-uns`, `/contact`, `/impressum`) liefern **HTTP 404**, es gibt also **kein Impressum** und keine
Rechtsform prüfbar.

**Adresslage weiter ungeklärt:** Die Fußzeile nennt **Kirschenallee 176, 64293 Darmstadt**, der
"Anfahrt"-Link im Menü und in der Fußzeile führt dagegen per Google-Maps-Kurzlink auf die Suche
**"Akazienweg 7, 64293 Darmstadt"** (302 auf `https://www.google.com/search?q=Akazienweg+7,+64293+Darmstadt`).
Beide Hausnummern existieren in OSM. Die Dossier-Straße bleibt deshalb unverändert, `postcode` 64293
ist dagegen belegt, weil beide Betreiberanschriften dieselbe PLZ tragen.

**Ankauf:** Ankauf von Buntmetallen im Raum Darmstadt "zu Tageshöchstpreisen", Abholung per
Ladekran-LKW, für die Abholung wird ein **kostenfreier Container** gestellt. **Keine Zahlenpreise.**
**Verkauf/Dienstleistung:** Demontage und Abbruch, Entrümpelung und Haushaltsauflösung "zu fairen
Preisen", ebenfalls ohne Zahlen. **Gebühren:** keine Gebührentafel; "kostenfreier Container" und die
Übernahme des Abtransports sind Leistungszusagen, kein Tarif.

**Offen:** Straße, Kontaktdaten und eine belastbare Rechtsform bleiben Klärfall; die Seite enthält
zusätzlich ungepflegte englische Demo-Blöcke einer Webflow-Vorlage ("Cagoworks", "Lorem ipsum",
`hello@cagoworx.com`, `+1 (555) 000-0000`), was die Pflegequalität der Auftritt betrifft.

## Timeline

### Recherche 01.10.2026

- [Recherche 01.10.2026: Feedback-Triage 2261 KLAERFALL — Adress-Widerspruch Betreiber-Site (Footer Kirschenallee 176 vs. Kontaktseite Akazienweg 7, beide 64293 Darmstadt) + Impressum 404 (keine Rechtsform/HRB pruefbar, vermutl. Einzel Damiano/Horst Hilbert) → keine Owner-Ausnahme, nur Einzelbeleg → PLZ/Telefon/E-Mail nicht in Frontmatter (publiziert: 64293, Mobil 01590-1232867 / 0160-97744177 mit Link-Ziel-Widerspruch, info@schrotthandel-hilbert.de); Dossier-Strasse Kirschenallee 176 bleibt (ungeklaert); website aktiv; Quelle(n): https://schrotthandel-hilbert.de/ + https://schrotthandel-hilbert.de/contact]

### Importiert (Seed-Stand 2026-09-30)

- Buntmetall-Ankauf Tageshöchstpreise, Ladekran-Abholung, Container, Demontage

### Recherche 30.10.2026

- [Recherche 30.10.2026: **Der Adress-Widerspruch ist nicht aufgelöst, sondern hat eine neue Form bekommen.** Der Betreiberauftritt `https://schrotthandel-hilbert.de/` (HTTP 200) ist auf **eine Seite reduziert**: die Unterpfade `/schrott`, `/demontage`, `/entruempelung`, `/uber-uns`, `/contact` und `/impressum` liefern am 30.10.2026 alle **HTTP 404** (je 1.154 Bytes Fehlerseite). Damit gibt es **kein Impressum** und keine prüfbare Rechtsform/Registerangabe; es bleibt ein Einzelunternehmen (Damiano Hilbert und Horst Hilbert), die Owner-Ausnahme greift nicht. Die früher als Akazienweg-7-Quelle zitierte Kontaktseite ist nicht mehr erreichbar, **aber der Adresswiderspruch besteht fort**: Die Fußzeile schreibt "Adresse: Kirschenallee 176, 64293 Darmstadt", während der Menü- und Fußzeilen-Link **"Anfahrt"** über den Google-Maps-Kurzlink `https://g.co/kgs/m3HUvva` per HTTP 302 auf die Suche **"Akazienweg 7, 64293 Darmstadt"** führt. **Beide Hausnummern existieren in OSM**, live gemessen: Kirschenallee, Raster 8.6298,49.8737,8.6434,49.8882 (4 Kacheln, 0 Fehler) - **46 Adressobjekte / 44 verschiedene Hausnummern**, darunter **node/2911775037** mit `addr:housenumber=176`, `addr:street=Kirschenallee`, `addr:city=Darmstadt`, `addr:postcode=64293`, `addr:country=DE` (ohne `name`- und ohne `operator`-Tag); Akazienweg, Raster 8.6167,49.8777,8.6302,49.8917 (4 Kacheln, 0 Fehler) - **30 Adressobjekte / 30 verschiedene Hausnummern**, darunter **node/2940158790** mit `addr:housenumber=7`, `addr:street=Akazienweg`, `addr:city=Darmstadt`, `addr:postcode=64293`, `addr:suburb=Darmstadt-Nord` und `fixme=place node at building entry`. Kein der beiden Objekte trägt einen Betreiber- oder Namens-Tag; eine Zuordnung ist aus OSM nicht möglich. Frontmatter: `postcode` 64293 gefüllt (beide Betreiberanschriften tragen dieselbe PLZ), `description` und `pickup_json` neu gesetzt; **Telefon und E-Mail bleiben leer** (Einzelbeleg ohne Impressum/HRB nach der Entscheidung vom 01.10.2026), publiziert sind weiterhin die beiden Mobilnummern 01590 1232 867 und 0160 977 44 177 sowie info@schrotthandel-hilbert.de. **Pflegemangel am Auftritt:** der Link der zweiten Mobilnummer zeigt auf `tel:+4915901232867`, also auf die Nummer von Damiano Hilbert und nicht auf 0160 977 44 177; außerdem stehen ungepflegte englische Demo-Blöcke einer Webflow-Vorlage auf der Seite ("Cagoworks", "Reliable delivery network", "Lorem ipsum", `hello@cagoworx.com`, `+1 (555) 000-0000`, "123 Sample St, 74RK, London UK"). **ANKAUF:** "Wir kaufen Buntmetalle im gesamten Raum Darmstadt zu Tageshöchstpreisen an", Abholung per Ladekran-LKW, "für die Abholung stellen wir einen kostenfreien Container bereit" - **keine Zahlenpreise**, keine Sortenliste mit Kursen. **VERKAUF/Dienstleistung:** Demontage und Abbrucharbeiten, Entrümpelung und Haushaltsauflösung "zu fairen Preisen" - ohne Zahlen; "ungekompliziertes Angebot" für Demontageprojekte. **GEBÜHREN:** keine Gebührentafel und kein Tarif; "kostenfreier Container" und die Übernahme des Abtransports sind Leistungszusagen, keine Preisposition. **Amtliches Fachbetrieberegister (Auszug 11.08.2026):** Darmstadt führt 8 Betriebe (Darmstädter Recycling Zentrum GmbH, ENTEGA AG, Eigenbetrieb für kommunale Aufgaben und Dienstleistungen, Merck KGaA (zweimal), NL Büdingen/BS Darmstadt Landwehrstraße 88, Niederlassung Rhein-Main Dolivostraße 11, uniroh Betriebsstätte Darmstadt Pallaswiesenstraße 206) - **kein Eintrag zu Hilbert**; das ist ein Negativbefund zum Registerstand und kein Beleg gegen eine nicht zertifizierungspflichtige Annahme. Quelle(n): https://schrotthandel-hilbert.de/ ; https://schrotthandel-hilbert.de/contact ; https://schrotthandel-hilbert.de/impressum ; https://g.co/kgs/m3HUvva ; https://api.openstreetmap.org/api/0.6/map.json ; https://schrottregister.pages.dev/ort-darmstadt]

### Recherche 04.11.2026

- [Recherche 04.11.2026: **Amtliches Fachbetriebsregister geprüfkt — kein dem Dossierstandort zugeordneter Nachweis (Negativaussage mit Reichweite).** „Entsorgungsfachbetriebe“ des amtlichen Fachbetriebsregisters, live abgefragt am 04.11.2026, durchgängig mit dem Filter „Art des Betriebs = Egal“ (is=1&e=1), Suchradius der Namenssuche dst=10. **Namenssuche (Namensvarianten, Inhaber-Namensvetter und Rechtsform-Pool):** „Hilbert“ → 0 Treffer; „Hilbert Schrotthandel“ → 0 Treffer; „Hilbert GmbH“ → 0 Treffer. **Standortsuche** mit validiertem adr-Parameter (PLZ-Abgleich: 64293 Darmstadt) und Radius 3 km → 31 Treffer; Radius 10 km um dieselbe Adresse → 60 Treffer. Alle Trefferzeilen dieser Abfragen wurden über die Grid-Paginierung vollständig gelesen. **Gegenprobe Route „Altfahrzeugverwertung“** mit dem Namensbegriff „Hilbert“ → 0 Treffer. Abgrenzung: Die Ortssuche um Kirschenallee 176 (PLZ 64293) ergibt in 3 km 31, in 10 km 60 Anlagenzeilen; die nächstgelegenen sind FFR GmbH NL Darmstadt, Mainzer Str. 80-82 (0,5 km, ZZCT00300059 / 4), uniroh GmbH Betriebsstätte Darmstadt, Pallaswiesenstraße 206 (0,5 km, ZZEE00100266 / 3-7), RESO GmbH Niederlassung Darmstadt, Fabrikstraße 2 (0,5 km, ZZET01700391 / 4) und REMONDIS GmbH & Co. KG NL Büdingen/BS Darmstadt, Landwehrstraße 88 (0,6 km, ZZET01700269 / 1-4) — andere Rechtsträger, keine Übernahme. Die Dossier-Adresse Kirschenallee 176 kommt im Register nicht vor. **Ergebnis:** Für Hilbert Schrotthandel, Kirschenallee 176, 64293 Darmstadt weist das amtliche Fachbetriebsregister zum Abrufdatum 04.11.2026 keinen Eintrag aus, der dem Dossierstandort zugeordnet ist; Zertifikatsnummer, Vorgangsnummer, Zertifizierungsorganisation, Ausstellungsdatum, Gültigkeitsdatum, Anlagenanzahl und zertifizierte Tätigkeit sind daher **nicht ausgewiesen**. Das Feld `certifications` bleibt deshalb leer; der Dossierstatus bleibt unberührt. Das Fehlen einer Eintragung ist **kein** Beleg für die Nichtexistenz des Betriebs, da die Efb-Anerkennung nach § 56 KrWG freiwillig ist und reine Metallhändler ohne gefährliche Abfälle keine Efb-Anzeige benötigen. Quelle(n): Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Hilbert; Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Hilbert%20Schrotthandel; Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Hilbert%20GmbH; Entsorgungsfachbetriebe/adr=Kirschenallee%20176%2C%2064293%20Darmstadt%2C%20Deutschland;8.637344;49.883166;8.673344;49.919166;8.601344;49.847166&dst=3&is=1&e=1; Entsorgungsfachbetriebe/adr=Kirschenallee%20176%2C%2064293%20Darmstadt%2C%20Deutschland;8.637344;49.883166;8.757344;50.003166;8.517344;49.763166&dst=10&is=1&e=1; Altfahrzeugverwertung/dst=10&is=1&e=1&n=Hilbert (Abruf 04.11.2026)]

### Preisliste 05.12.2026

- [Recherche 05.12.2026: **Keine Ankaufspreisliste gefunden; der Auftritt ist gegenüber der Recherche vom 30.10.2026 inzwischen mehrseitig und führt jetzt eine explizite Preisspalte, die aber nur `Auf Anfrage` trägt.** Live gelesen wurden am 05.12.2026 die Seiten Startseite, `/schrott`, `/demontage`, `/contact`, `/impressum`; `/ueber-uns`, `/anfahrt`, `/leistungen` und `/schrotthandel` liefern HTTP 404, `sitemap.xml` liefert HTTP 404, `robots.txt` ist lesbar. Das korrigiert den Befund vom 30.10.2026, wonach die Seite auf eine einzige Seite reduziert gewesen sei und alle Unterseiten 404 geliefert hätten: **`/schrott`, `/demontage` und `/impressum` sind am 05.12.2026 erreichbar und inhaltlich gefüllt.** **ANKAUF:** Die Seite `/schrott` trägt die Struktur `Verfügbarkeit Jederzeit verfügbar`, `Umkreis Kreis Darmstadt-Dieburg`, `Preis Auf Anfrage`, `Vorlaufzeit Mindestens drei Werktage`; die Preisspalte ist damit **nicht** beziffert. Die Sorten werden genannt (`Wir kaufen Ihre Buntmetalle zu Tageshöchstpreisen an, darunter Kupfer, Messing, Aluminium und andere Wertstoffe. Unsere Vergütung basiert auf den aktuellen Marktpreisen`), aber **ohne** Betrag, Einheit, Stand und Staffel. Die Seite `/demontage` führt dieselbe Preisspalte `Preis Auf Anfrage` und dieselbe Vorlaufzeit `Mindestens drei Werktage`. **VERKAUF:** kein Verkaufssortiment mit Preisen belegt. **GEBÜHREN:** `Kostenlose Containerstellung für Ihre Schrottentsorgung` und `Kostenloser Containerservice` sind Leistungszusagen, kein Tarif; eine Gebührentafel oder ein Preisrechner existiert nicht. **Adresshinweis:** Das jetzt erreichbare Impressum nennt `Hilbert Schrotthandel, Damiano Hilbert, Kirschenallee 176, 64293 Darmstadt`, `Geschäftsform: Einzelunternehmen`; der Adress-Widerspruch aus der Recherche vom 30.10.2026 (Fußzeile `Kirschenallee 176` gegen den Anfahrt-Link auf `Akazienweg 7`) bleibt damit bestehen, das Impressum stützt aber die Dossier-Straße. Quelle(n): https://www.schrotthandel-hilbert.de/schrott ; https://www.schrotthandel-hilbert.de/demontage ; https://www.schrotthandel-hilbert.de/impressum ; https://www.schrotthandel-hilbert.de/sitemap.xml (Abruf 05.12.2026).]
