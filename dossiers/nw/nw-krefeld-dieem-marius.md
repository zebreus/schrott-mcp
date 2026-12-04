---
slug: nw-krefeld-dieem-marius
name: MARIUS
trader_type: schrotthaendler
state: NW
city: Krefeld-Dießem
street: 'Seyffardtstr. 87'
postcode: '47805'
phone: ''
email: ''
opening_hours: ''
website: ''
website_status: ''
status: pruefung
description: 'Klärfall mit belegter Anschrift: Der Seedname "MARIUS" lässt sich in Krefeld einem Schrotthandel zuordnen, der als "MARIUS SCHROTTHANDEL", Seyffardtstr. 87, 47805 Krefeld (Dießem/Lehmheide), geführt wird; zwei unabhaengige Verzeichnisse (11880 und cylex, Abruf 04.12.2026) nennen dieselbe Anschrift und dieselbe Mobilnummer, das OSM-Adressobjekt node/2031994216 fuehrt addr:suburb=Dießem. Die im amtlichen Fachbetrieberegister fehlende Eintragung (Namenssuche 09.11.2026) ist kein Nichtexistenzbeweis, die Efb-Anerkennung ist freiwillig; die von 11880 angegebene Website mariusschrott.de hat am 04.12.2026 keinen DNS-Eintrag und ist nicht erreichbar. Die frühere Abgrenzung zu "Josef Hendrichs Metallhandels GmbH" (Neue Ritterstr. 27, 47805 Krefeld) bleibt bestehen. ANKAUF: nicht belegt. VERKAUF: nicht belegt. GEBÜHREN: nicht belegt. Offen bleibt, ob der Betrieb heute noch an der Seyffardtstraße arbeitet.'
clear_fields: 'geo'
dropoff_json: ''
pickup_json: ''
provenance_section: (1) Behaltene Neueinträge
provenance_ankauf_raw: unklar
provenance_origin: table
---

# MARIUS

## Überblick




**Stand 28.10.2026:** Die amtliche Namenssuche bleibt negativ, das Fachbetrieberegister kennt für Krefeld
elf Betriebe, keinen namens Marius und keinen in Dießem (Negativbefund ohne Beweiswert). Der Produktionspunkt lag
in der Krefelder Innenstadt und wird zurückgenommen. `status` bleibt `pruefung`.

## Timeline
- [Recherche 28.10.2026: **NEGATIVBEFUND IM FACHBETRIEBEREGISTER ERWEITERT, GEO-PUNKT ZURÜCKGENOMMEN, STATUS UNVERÄNDERT.** Die **amtliche Namenssuche** online-handelsregister.de nach "Marius Krefeld" (live am 28.10.2026) bleibt ohne Treffer. Das **amtliche Fachbetrieberegister** (Auszug 11.08.2026) führt für Krefeld elf Betriebe: Blue Phoenix Deutschland GmbH (Bataverstraße 25), GSAK Gesellschaft für Stadtreinigung (Bruchfeld 33), Grafenberg-Metall GmbH (Sterkenhofweg 27), IK Umwelt Krefeld Hafen GmbH (Hentrichstraße 31), Jean Berends Altmetalle & Containerservice (Duisburger Straße 34), Josef Hendrichs Metallhandels GmbH & Co. KG (Neue Ritter Straße 27), MAV Krefeld GmbH (Bataverstraße 9), MKVA (Parkstr. 234), PRO SCHROTT 100 GmbH (Hafenstr. 71) und Umfüllung (Bataverstraße 47); ein Betrieb namens **Marius** und ein Betrieb im Ortsteil **Dießem** sind **nicht** verzeichnet. Das ist ein **Negativbefund ohne Beweiswert** (die Efb-Anerkennung ist freiwillig, ein Mobilschrott-Sammler ohne Efb-Anerkennung wäre dort nie sichtbar) und beweist **keine** Nichtexistenz; die frühere Abgrenzung zu "Josef Hendrichs Metallhandels GmbH" (Neue Ritterstr. 27, 47805 Krefeld) bleibt bestehen. **GEO: `clear_fields: 'geo'`** - die gespeicherten 51.3347636363636/6.57105454545454 lösen auf "4, Rheinstraße, Kronprinzenviertel, Cracau, Krefeld-Mitte, 47799" auf, also weder auf die Seed-Angabe Dießem noch auf eine erkennbare Schrott-Annahme; der Punkt wird zurückgenommen, es wird kein Ersatz geraten. Der Seedtyp "mobil" ist nicht korrigiert, weil kein Beleg für eine andere Tätigkeit vorliegt. `status` bleibt **pruefung**, `name` bleibt "MARIUS" (Slug unverändert). **ANKAUF:** nicht belegt. **VERKAUF:** nicht belegt. **GEBÜHREN:** nicht belegt. Quelle(n): https://schrottregister.pages.dev/ort-krefeld ; https://www.online-handelsregister.de/suche/Marius+Krefeld ; https://nominatim.openstreetmap.org/reverse?format=jsonv2&lat=51.3347636363636&lon=6.57105454545454&zoom=18&addressdetails=1 ; read-only public.db (28.10.2026).]

### Importiert (Seed-Stand 2026-09-30)

- Schrott (GS)
- Adresse: Krefeld-Dießem

### Recherche 02.10.2026

- [Recherche 02.10.2026: Klärfall — kein Schrottbetrieb Marius in Krefeld-Dießem auffindbar; namensähnlicher Treffer Josef Hendrichs Metallhandels GmbH (Neue Ritterstr. 27, 47805 Krefeld) ist andere Firma ohne Marius-Bezug; kein Frontmatter-Fill; Quelle(n): keine belegfähige Quelle]

### Geokodierung 04.11.2026

- [Geokodierung 04.11.2026: **Klärfall - keine Koordinate gesetzt.** Für **MARIUS** (Krefeld-Dießem) lässt sich der
  Seedname **keinem** Schrotthandel zuordnen; eine belastbare Händleradresse existiert **nicht**, und im live
  abgerufenen OSM-Raster von Krefeld-Dießem findet sich **kein** Objekt mit Bezug zu diesem Namen. **Was live geprüft
  wurde (04.11.2026):** Das Kachelraster über Krefeld-Dießem/Krefeld-Mitte (6.5400/51.3000 bis 6.5900/51.3500, **25
  Kacheln von je 0,01 Grad, 0 Kachel-Fehler**, live abgerufen) wurde vollständig ausgewertet: eine Suche über `name`,
  `operator`, `brand`, `website`, `contact:website`, `description`, `note`, `short_name`, `official_name` und
  `addr:housename` nach **„Marius“** liefert **keinen** Treffer mit Betriebsbezug (der einzige Namensfund betrifft ein
  Versicherungsunternehmen); eine Suche nach `addr:street`-Objekten mit einer dem Seed zugeordneten Hausnummer ist
  mangels Adresse gegenstandslos. Das Dossier dokumentiert darüber hinaus die **amtliche Namenssuche** im
  online-handelsregister.de nach „Marius Krefeld“ (live, ohne Treffer) und das **amtliche Fachbetrieberegister** (Auszug
  11.08.2026) mit **elf** anerkannten Betrieben für Krefeld (Blue Phoenix Deutschland GmbH, GSAK, Grafenberg-Metall
  GmbH, IK Umwelt Krefeld Hafen GmbH, Jean Berends Altmetalle & Containerservice, Josef Hendrichs Metallhandels GmbH &
  Co. KG, MAV Krefeld GmbH, MKVA, PRO SCHROTT 100 GmbH, Umfüllung) - **kein** Betrieb namens Marius und **keiner** im
  Ortsteil Dießem. Quelle 1 (Betreiber/Register): die im Dossier zitierten amtlichen Negativbefunde
  (online-handelsregister.de-Namenssuche und Fachbetrieberegister-Auszug vom 11.08.2026) - ein Negativbefund **ohne**
  Beweiswert, weil die Efb-Erkennung **freiwillig** ist und ein Mobilschrott-Sammler ohne Efb-Anerkennung dort nie
  sichtbar würde. Quelle 2 (OSM): das live abgerufene Kachelraster 6.5400/51.3000–6.5900/51.3500 **ohne** jeden
  Objektbezug zu „Marius“. **Warum keine Koordinate:** Für den Seed existiert **keine** belegte Betriebsanschrift; ohne
  Adresse ist **kein** adressgenauer Punkt zuordenbar, und jeder Punkt müsste geraten werden - die frühere Abgrenzung zu
  „Josef Hendrichs Metallhandels GmbH“ (Neue Ritterstr. 27, 47805 Krefeld) wird **nicht** aufgehoben. **Was zur
  Auflösung fehlt:** jede belastbare Händleradresse (z. B. eine Gewerbeauskunft oder ein lesbarer Betreiberauftritt) -
  erst dann ist eine Geokodierung möglich; der Produktionspunkt 51.3347636/6.5710545 (Krefelder Innenstadt, laut
  read-only-Abgleich vom 28.10.2026) bleibt zurückgenommen. `clear_fields: 'geo'` **bleibt** bestehen, `status:
  pruefung` bleibt unverändert, `name` bleibt „MARIUS“ und der Seedtyp bleibt unverändert; es wird weder Fortbestand
  noch Schließung behauptet. Quelle(n):
  https://api.openstreetmap.org/api/0.6/map.json?bbox=6.5400,51.3000,6.5900,51.3500 ;
  https://schrottregister.pages.dev/ort-krefeld ; https://www.online-handelsregister.de/suche/Marius+Krefeld (Abruf
  04.11.2026).]

### Geokodierung 05.11.2026

- [**Klärfall - keine Koordinate gesetzt; die Nachprüfung bestätigt den Vermerk vom 04.11.2026 und prüft den Namensraum
  live nach.** Für **MARIUS** (Krefeld-Dießem) lässt sich der Seedname **keinem** Schrotthandel zuordnen; eine
  belastbare Händleradresse existiert **nicht**, und im live abgerufenen OSM-Raster von Krefeld-Mitte/Dießem findet sich
  **kein** Objekt mit Bezug zu diesem Namen. **Quelle 1 (OSM, live geladen am 05.11.2026, HTTP 200):** das Kachelraster
  **6.5500/51.3100 bis 6.5900/51.3400**, **12 Kacheln von je 0,01 Grad**, **0 Kachel-Fehler**
  (https://api.openstreetmap.org/api/0.6/map.json?bbox=6.5500,51.3100,6.5900,51.3400) wurde vollständig ausgewertet: es
  umfasst **10.484** Adressobjekte auf **280** verschiedenen Straßen des Krefelder Stadtgebiets; eine Suche über `name`,
  `operator`, `brand`, `website`, `contact:website`, `contact:phone`, `description`, `note`, `short_name`,
  `official_name` und `addr:housename` nach **„Marius“** liefert **einen** Treffer, der **keinen** Bezug zum
  Schrotthandel hat: **node/537847604** am **Dionysiusplatz 12, 47798 Krefeld** mit `name`=**Alianz**,
  `office`=insurance und `brand`=**„Marius Bee“** (ein Versicherungsagentenname) - ein **Namensvetter**, der **nicht**
  übernommen wird. Suchen nach **„Schrott“** und **„Altmetall“** liefern **0** Treffer, die Suche nach **„Recycling“**
  **5** Treffer mit **anderen** Betreibern (Textilrecycling Nord, Grotex Recycling GmbH); Aussage zum OSM-Bestand,
  **kein** Negativbeleg über den Betrieb. **Quelle 2 (Register, live am 05.11.2026 nachgelesen, HTTP 200):** die
  **amtsliche Namenssuche** https://www.online-handelsregister.de/suche/Marius+Krefeld liefert **HTTP 200** und
  ausdrücklich **„Ihr Suchergebnis für 'Marius Krefeld' - Unternehmen: Keine Suchergebnisse! Personen: Keine
  Suchergebnisse!“** - der im Dossier dokumentierte Negativbefund besteht unverändert; das **amtliche
  Fachbetrieberegister** (Auszug 11.08.2026) führt für Krefeld **elf** anerkannte Betriebe (Blue Phoenix Deutschland
  GmbH, GSAK, Grafenberg-Metall GmbH, IK Umwelt Krefeld Hafen GmbH, Jean Berends Altmetalle & Containerservice, Josef
  Hendrichs Metallhandels GmbH & Co. KG, MAV Krefeld GmbH, MKVA, PRO SCHROTT 100 GmbH, Umfüllung) - **kein** Betrieb
  namens Marius und **keiner** im Ortsteil Dießem; die Efb-Erkennung ist **freiwillig**, ein Mobilschrott-Sammler ohne
  Efb-Anerkennung wäre dort ohnehin nie sichtbar, der Negativbefund hat daher **keinen** Beweiswert. **Warum keine
  Koordinate:** Für den Seed existiert **keine** belegte Betriebsanschrift; ohne Adresse ist **kein** adressgenauer
  Punkt zuordenbar, und jeder Punkt müsste geraten werden - die frühere Abgrenzung zu **„Josef Hendrichs Metallhandels
  GmbH“** (Neue Ritterstr. 27, 47805 Krefeld) wird **nicht** aufgehoben. **Was zur Auflösung fehlt:** jede belastbare
  Händleradresse (z. B. eine Gewerbeauskunft oder ein lesbarer Betreiberauftritt) - erst dann ist eine Geokodierung
  möglich; der Produktionspunkt 51.3347636/6.5710545 (Krefelder Innenstadt, laut read-only-Abgleich vom 28.10.2026)
  bleibt zurückgenommen. `clear_fields: 'geo'` **bleibt** bestehen, `status: pruefung` bleibt unverändert, `name` bleibt
  „MARIUS“ und der Seedtyp bleibt unverändert; es wird weder Fortbestand noch Schließung behauptet.
  **Reichweitenklausel:** das Fehlen eines OSM-Betriebsobjekts und das Fehlen eines Registertreffers sind **kein**
  Existenz- oder Schließungsbeweis. Quelle(n):
  https://api.openstreetmap.org/api/0.6/map.json?bbox=6.5500,51.3100,6.5900,51.3400 ;
  https://www.online-handelsregister.de/suche/Marius+Krefeld ; https://schrottregister.pages.dev/ort-krefeld (im Dossier
  zitiert, Abruf 05.11.2026).]

### Recherche 09.11.2026

- [Recherche 09.11.2026: **Auch am 09.11.2026 lässt sich der Seedname „MARIUS“ in Krefeld-Dießem keinem Schrottbetrieb zuordnen — die Namenssuche liefert nur einen Maschinenring in Niedersachsen, die Standortsuche nur fremde Betriebe in Krefeld.** Geprüft wurde das amtliche Fachbetrieberegister der Gemeinsamen Stelle Altfahrzeuge (https://fachbetrieberegister.gadsys.de/fachbetrieberegister/, clientseitig gerenderte Vaadin-App, beide Routen, Filter „Art des Betriebs = Egal“ is=1&e=1, Abruf 09.11.2026). **Namenssuche Route „Entsorgungsfachbetriebe“:** „Marius“ liefert **1** Treffer — **MARIUS Maschinenring Umweltservice GmbH Hauptsitz, Bültepad 2, 31535 Neustadt am Rübenberge** (ZZFT01100112 / 1, Handeln, Makeln), also ein **Namensvetter in Niedersachsen, rund 130 km entfernt**; die Suche nach „Marius Recycling“ liefert **0** Treffer. **Route „Altfahrzeugverwertung“:** „Marius“ **0** Treffer, „Marius Recycling“ **0** Treffer. **Standortsuche** mit validiertem adr-Parameter (Dießem, 47799 Krefeld; PLZ-Abgleich 47799, Punkt 51.3227518/6.5842211) im **3-km-Radius** liefert in der Route „Entsorgungsfachbetriebe“ **8** Anlagen — Josef Hendrichs Metallhandels GmbH & Co. KG (Neue Ritter Straße 27, 47805 Krefeld, 0,6 km, ZZET02000047 / 1-3), Joachim Middeldorf Rohstoffhandel GmbH & Co. KG (Herbertzstraße 14-16, 47809 Krefeld-Oppum, 1,1 km, ZZEE00300099 / 1), Uhle GbR (Ennsstraße 1, 47809 Krefeld, 1,2 km, ZZFT01100117 / 1), Drekopf Entsorgung und Kanalservice GmbH (Ennsstraße 19, 47809 Krefeld, 1,3 km, ZZEE00100201 / 1) und Grafenberg-Metall GmbH (Sterkenhofweg 27, 47807 Krefeld, 2,9 km, ZZEE00300218 / 1 und / 2) — sämtlich fremde Rechtsträger; die Route „Altfahrzeugverwertung“ liefert **0** Treffer. **Amtliches Handelsregisterportal** (online-handelsregister.de, Abruf 09.11.2026): die Suche nach „Marius Krefeld“ liefert **keine** Rechtseinheit und **keine** Person — der im Dossier dokumentierte Negativbefund besteht unverändert. **Abgrenzung:** die Abfrage bestätigt die bereits im Dossier festgehaltene Unterscheidung zu „Josef Hendrichs Metallhandels GmbH & Co. KG“ (Neue Ritterstr. 27, 47805 Krefeld) — dieser Betrieb ist registriert, trägt aber **keinen** Marius-Bezug und wird **nicht** übernommen. **Preise (getrennt geführt):** **Ankauf** — nicht belegt; **Verkauf** — nicht belegt; **Gebühren** — nicht belegt. **GEO:** nicht gesetzt; `clear_fields: 'geo'` **bleibt** unverändert bestehen, der Produktionspunkt 51.3347636/6.5710545 (Krefelder Innenstadt) bleibt zurückgenommen, und es wird **kein** Ersatz geraten — der Seedname bleibt ohne Zuordnung zu einer belegten Betriebsanschrift. **Reichweite der Aussage:** geprüft wurden die Namensvarianten Marius und Marius Recycling in beiden Registerrouten, die Standortsuche im 3-km-Radius in beiden Routen und das amtliche Handelsregisterportal; die Trefferzahlen sind oben wörtlich genannt. Ein Register-Nichteintrag ist **kein** Beweis dafür, dass ein Betrieb keine Anerkennung besitzt: die Efb-Anerkennung nach § 56 KrWG und die AltfahrzeugV-Anerkennung sind freiwillig, ein Mobilschrott-Sammler ohne Efb-Anerkennung wäre dort ohnehin nie sichtbar. Quelle(n): https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Marius ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Marius%20Recycling ; https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=Die%C3%9Fem%2C%2047799%20Krefeld%2C%20Deutschland;6.5842211;51.3227518;6.6077919;51.3463226;6.5606503;51.299181&dst=3&is=1&e=1 ; https://www.online-handelsregister.de/suche/Marius+Krefeld (Abruf 09.11.2026).]

### Recherche 04.12.2026 (Welle 0545 NW)

- [Recherche 04.12.2026: **Der Seedname MARIUS laesst sich erstmals einem konkreten Krefelder Betrieb zuordnen: zwei unabhaengige Verzeichnisse nennen dieselbe Anschrift und dieselbe Mobilnummer, und OSM fuehrt die Strasse mit dem Ortsteil Dießem.** (1) Die 11880-Einzelseite `MARIUS SCHROTTHANDEL` (live abgerufen 04.12.2026) liefert im strukturierten Datenblock `Seyffardtstr. 87`, `47805 Krefeld`, `Nordrhein-Westfalen`, `(01516) 6940145`, Kategorie `Altmetallrecycling`, Koordinate 51.318352/6.561147, dazu die **Website-Angabe `https://mariusschrott.de/`**; die Seite ist mit `Dezember 2026 aktualisiert` ueberschrieben, eine E-Mail-Adresse und Oeffnungszeiten sind nicht hinterlegt, eine Preisspanne wird nicht angezeigt. Die 11880-Ortsangabe lautet `Krefeld (Dießem/Lehmheide)`, deckt sich also mit dem Seedort `Krefeld-Dießem`. (2) Das Portal cylex fuehrt unabhaengig `MARIUS SCHROTTHANDEL, Seyffardtstraße 87, 47805 Krefeld` mit `01516 6940145` und den Oeffnungszeiten `Mittwoch 09:00 - 17:00`, `Donnerstag 09:00 - 17:00`, `Freitag 09:00 - 17:00`; die Seite selbst war am 04.12.2026 nur ueber den Suchindex lesbar (Direktabruf HTTP 403 mit Bot-Challenge), die Angaben sind daher als zweite Verzeichnisnennung, nicht als Direktabruf zu fuehren. (3) Die Domain `mariusschrott.de` hat am 04.12.2026 **keinen** DNS-Eintrag (Aufloesung schlaegt fehl, dieselbe Pruefung trifft `schrottabholung-hl.de`), es existiert kein Webarchiv-Snapshot; die Website-Angabe im Verzeichnis ist damit **nicht** erreichbar, das Feld `website` bleibt leer. (4) Das OSM-Objekt **node/2031994216** traegt `addr:housenumber`=87, `addr:street`=Seyffardtstraße, `addr:postcode`=47805, `addr:city`=Krefeld, `addr:suburb`=**Dießem** sowie `place`=`house`, aber weder `name` noch `operator`. Die Adresse ist damit in zwei Verzeichnissen und im Katasterbestand belegt und wird in `street` und `postcode` uebernommen; die Mobilnummer `(01516) 6940145` wird **nicht** in das Feld `phone` uebernommen, weil sie nur aus Verzeichnissen stammt, sie bleibt als Spur dokumentiert. `status: pruefung` bleibt, weil das amtliche Fachbetrieberegister keinen Betrieb `Marius` in Krefeld fuehrt (Namenssuche 09.11.2026: 1 Treffer `MARIUS Maschinenring Umweltservice GmbH` in Neustadt am Rübenberge, Ortsabfrage 3 km ohne Marius-Treffer) und weil kein Betreiberauftritt existiert. **ANKAUF:** kein Kurs und keine Preisliste belegt; **VERKAUF:** keine Liste; **GEBUEHREN:** keine Angaben. Offen bleibt, ob der Betrieb heute noch an der Seyffardtstraße arbeitet und ob es sich um eine oeffentliche Annahmestelle handelt. Quelle(n): https://www.11880.com/branchenbuch/krefeld/060440092B113511538/marius-schrotthandel.html ; https://web2.cylex.de/firma-home/marius-schrotthandel-14974174.html ; https://api.openstreetmap.org/api/0.6/node/2031994216.json (Abruf 04.12.2026).]
