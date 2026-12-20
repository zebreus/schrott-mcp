---
slug: th-zella-mehlis-wahl-co-inh-thomas-madeiski
name: Wahl & Co. Inh. Thomas Madeiski e.K.
trader_type: metallhaendler
state: TH
city: Zella-Mehlis
street: Heinrich-Ehrhardt-Str. 47b
postcode: '98544'
lat: 50.6593321
lon: 10.6787827
phone: '03682 483449'
email: wahl-@t-online.de
opening_hours: Mo-Fr 8:00-14:30, Wochenende geschlossen
website: https://wahlundco.de/
website_status: aktiv
status: aktiv
description: Altmetallankauf und Schrotthandel für Privat- und Gewerbekunden ab 0,5 kg; Container nach Vereinbarung.
dropoff_json: ''
pickup_json: ''
provenance_section: Schrottankauf Thüringen (TH) — Recherche
provenance_ankauf_raw: ja (ab 0,5 kg, Bargeld sofort)
provenance_origin: table
---

# Wahl & Co. Inh. Thomas Madeiski e.K.

## Überblick

Der aktuelle Betreiberauftritt bestätigt Wahl & Co. Inhaber Thomas Madeiski e.K., HRA 503773, den Standort Heinrich-Ehrhardt-Straße 47b und den Kontakt. Es werden Metallankauf, Sortierung und Container nach Vereinbarung für Privat- und Gewerbekunden angeboten. Die Homepage zeigte am 21.10.2026 um 16:44 Uhr einen Preisstand; ausgewiesen sind jedoch unverbindliche, tagesabhängige Richtwerte und Preisbereiche, keine garantierten Ankaufskurse. Der Handler-Fix für die neue CMS-Sortenpreisliste und Preisübersicht ist in `main` enthalten, aber noch nicht in Produktion ausgerollt. Die 32 Produktionsbeobachtungen stammen aus 03:30 UTC und liegen vor dem Seitenpreisstand; sie sind nicht als aktuelles Angebot zu behandeln. Keine Produktionsdaten geändert.

## Timeline

### Quellen- und Scrape-Prüfung 21.10.2026

- [Owner-Prüfung 21.10.2026: Der hinterlegte Abruf `https://wahlundco.de/` leitet auf `https://www.wahlundco.de/` um; die aktuelle Homepage und das Impressum nennen weiterhin Wahl & Co. Inh. Thomas Madeiski e.K. Der Beispielpreis-Abschnitt ist ausdrücklich mit Preisstand 04.11.2025 versehen. Eine getrennte, undatierte FAQ-Sortenübersicht ist als unverbindlicher, tagesabhängiger Richtwert markiert; verbindliche Tagespreise sollen telefonisch erfragt werden. Im aktuellen HTML fehlt der vom Handler benötigte Abschnitt `Tagesaktuelle Sortenpreise`; der reguläre Lauf #2326 übernahm deshalb null Preise und fail-closed mit „Sortenpreisliste fehlt“. Der erfolgreiche Step #2302 mit 32 Preisen ist nur ein früherer Abruf, kein aktueller Preisnachweis. Keine Listenwerte als heutige Kurse übernommen; weder Handler noch Produktionsdaten wurden geändert. Quellen: [aktuelle Homepage](https://www.wahlundco.de/), [Impressum](https://www.wahlundco.de/impressum.html).]

### Owner-Nachprüfung 21.10.2026 (Preisstand und Handler)

- [Owner-Nachprüfung 21.10.2026: Die aktuelle Betreiberhomepage und das Impressum wurden erneut direkt abgerufen. Das Impressum nennt Wahl & Co. Inhaber Thomas Madeiski e.K., HRA 503773, Heinrich-Ehrhardt-Straße 47b, 98544 Zella-Mehlis, Telefon 03682 483449 und E-Mail wahl-@t-online.de; die Homepage nennt Annahme ab 0,5 kg für Privat und Gewerbe sowie Container nach Vereinbarung. Der sichtbare Preisstand der Richtpreis-Übersicht lautet 21.10.2026, 16:44 Uhr. Sie kennzeichnet ihre Materialpreise als unverbindliche Richtwerte/Bereiche; verbindliche Tagespreise sind telefonisch oder vor Ort zu klären. Beispielsweise zeigt die aktuelle FAQ für Kupfer-Draht Millberry 10,50 €/kg als Richtwert, nicht als garantierten Kurs. Die frühere Einordnung zum Preisstand 04.11.2025 beschreibt somit einen vorherigen Seitenstand. Der Handler sucht weiterhin nach dem alten Marker `Tagesaktuelle Sortenpreise`; im Lauf #2374 scheiterte er mit `Sortenpreisliste fehlt`. Die 32 bestehenden Produktionszeilen haben alle `observed_at=2026-10-21T03:30:55Z`; davon sind 30 als `exact` und 2 als `upto` markiert. Insbesondere steht Millberry dort als exakter Wert mit 10,10 €/kg, gegenüber dem aktuellen Seitenrichtwert 10,50 €/kg. Die Beobachtungen stammen vor dem sichtbaren Seitenpreisstand und sollten nicht als aktuelle Angebote behandelt werden. Der Handler muss die neue Seitenstruktur, Richtwert-/Bereichssemantik und Datumsbasis erst korrekt abbilden und testen; keine Preise manuell in die Produktionsdatenbank geschrieben. Quellen: https://wahlundco.de/ ; https://wahlundco.de/impressum.html .]

### Owner-Nachprüfung und lokaler Handler-Fix 22.10.2026, 04:14 UTC

- [Die Live-Homepage und das Impressum wurden erneut direkt abgerufen. Der Auftritt nennt weiterhin Wahl & Co. Inhaber Thomas Madeiski e.K.; das Impressum bestätigt HRA 503773, Heinrich-Ehrhardt-Straße 47b, 98544 Zella-Mehlis, Telefon 03682 483449 und wahl-@t-online.de. Die Homepage enthält jetzt eine CMS-Sortenpreistabelle mit 31 €/kg-Richtwerten, eine separate Übersichtstabelle mit 14 Preisbereichen und den maschinenlesbaren Preisstand `2026-10-21T14:44:01Z`. Die 31 Sortenpreise sind ausdrücklich unverbindlich und tagesabhängig; sie werden im lokalen Handler deshalb als `approx` mit Konfidenz 0,5 abgebildet. Elf eindeutig zuordenbare Kategorien werden als `range` mit beiden Bounds und Konfidenz 0,5 erfasst. Der einzelne Übersichts-Einzelpreis wird durch die detailliertere Sortenzeile ersetzt; Rotguss (Kollision mit der separat bepreisten Rotguss-Schrott-Sorte), Blei-Akkus und Kabel & E-Schrott bleiben als generische Bereiche unzugeordnet. Der zusammengesetzte Kabelposten wird nicht fälschlich `kabel-kupfer` zugeschlagen. Die Tests des Ingestion-Pakets bestehen (681 bestanden, 7 ignoriert), aber die Änderung ist nicht deployed. Die 32 vorhandenen Produktionspreise sind weiterhin Beobachtungen vom 21.10.2026, 03:30:55 UTC. Der normale Handler-Pfad schreibt Preise per Upsert und entfernt nicht automatisch fehlende Varianten; daher bleiben die frühere `kabel-kupfer`-`upto`-Zeile und andere nicht mehr belegte Schlüssel eine separate, noch zu lösende Datenabgleichsfrage. Keine Produktionsdaten verändert. Quellen: [Homepage](https://wahlundco.de/), [Impressum](https://wahlundco.de/impressum.html).]

### Owner-Nachprüfung 26.10.2026, 11:00 UTC

- [Homepage und Impressum heute direkt erneut abgerufen. Der Betreiberauftritt
  zeigt weiterhin die CMS-Sortenpreistabelle, die Materialpreis-Übersicht,
  Annahme ab 0,5 kg und unverbindliche, tagesabhängige Richtwerte. Der
  maschinenlesbare Preisstand ist unverändert `2026-10-21T14:44:01Z`, also fünf
  Tage alt. Die Werte wurden nicht als aktuelle Tageskurse übernommen. Quellen:
  https://wahlundco.de/ ; https://wahlundco.de/impressum.html.]
- [Read-only-Live-Test des aktuellen Handlers
  `live_handler_parses_the_complete_current_snapshot` bestanden: 40 Preise
  einschließlich der Sorten- und Preisbereichssemantik; der Test liest Quelle
  und Impressum und schreibt keine Daten. Die deterministischen Tests des
  Handler-Moduls bestanden ebenfalls: 16 bestanden, 1 absichtlich ignorierter
  Live-Test.]
- [Produktionslauf **#2806** (10:51 UTC) war `partial`: 75 Preise,
  1 Händlerfehler. Das Produktionsjournal meldet weiterhin den alten Parsertext
  `Sortenpreisliste fehlt`. Der von `schrott-mcp.service` gestartete Pfad ist
  `/usr/local/bin/schrott-mcp-server`; dessen Änderungszeit ist 17.10.2026,
  vor dem aktuellen Handlerstand und dessen Live-Snapshot-Guard
  (`a7ecccdd`, 23.10.2026). Zusammen mit dem erfolgreichen aktuellen Live-Test
  ist die Ursache damit ein nicht ausgerolltes Produktionsbinary, kein
  reproduzierbarer Fehler im aktuellen Handler.]
- [Der read-only-Abgleich der aktuellen Wahl-Preise bestätigt weiterhin 32
  Current-Zeilen ohne `published_at`, beobachtet am 21.10.2026 03:30:55 UTC:
  30 `exact` und 2 `upto` (Edelstahl und Kabel). Millberry steht weiter als
  exakter Wert 10,10 EUR/kg. Das ist älter als der Betreiberseitenstand von
  10,50 EUR/kg und darf nicht als aktuelles Betreiberangebot ausgegeben werden.
  Keine Produktionsdaten geändert.
  Die Pre-Deploy-Freigabe ist laut [Owner-Check-in 10:42](../../research/checkin-20261026-1042-owner.md)
  weiter offen; daher kein Deployment, Force-Ingest oder direkter
  Datenbank-Write.]

### Owner-Nachprüfung 26.10.2026, 23:15 UTC

- [Die Betreiberhomepage wurde erneut direkt abgerufen. Der maschinenlesbare
  Preisstand ist weiterhin `2026-10-21T14:44:01Z`; die Seite bezeichnet die
  Werte als tagesabhängige Richtwerte. Der Handler verwirft solche Werte jetzt,
  sobald der Quellenzeitstempel älter als 24 Stunden ist oder in der Zukunft
  liegt. Die 24 Stunden sind eine konservative Ingestion-Regel, keine vom
  Betreiber zugesicherte Gültigkeitsfrist. Der Produktionsdienst läuft noch
  mit dem älteren Binary und meldete im Lauf #2854 `Sortenpreisliste fehlt`.
  Die neue Version-9-Migration entfernt beim freigegebenen regulären Rollout
  exakt die 32 belegten alten `current_prices`-Zeiger (30 `exact`, 2 `upto`)
  aus der Vor-Update-Beobachtung vom 21.10.2026, 03:30:55Z; historische
  Beobachtungen bleiben erhalten. Der private v6→v9-Übergang ließ die
  Wahl-Current-Zeilen von 32 auf 0 und die Historie bei 32. Quellen:
  https://wahlundco.de/ ; https://wahlundco.de/impressum.html.]
- [Der Handler-/Seed-Fix ist lokal geprüft, aber die notwendige Pre-Deploy-
  Freigabe für den vollständigen Seed und die exakten Release-Binaries liegt
  weiterhin nicht vor. Kein Deployment und keine Produktionsdatenänderung.]

### Importiert (Seed-Stand 2026-09-30)

- Buntmetall-Spezialist (Cu, Messing, Rotguss, Alu, V2A/V4A, Zinn, HSS, Hartmetall, Wolfram), Kabel, Container
- Adressbeleg: https://wahlundco.de/

### Recherche 05.11.2026

- [Recherche 05.11.2026: **Kein amtlicher Fachbetriebsregister-Eintrag für den Dossierstandort Wahl & Co. Inh. Thomas
  Madeiski e.K., Heinrich-Ehrhardt-Straße 47b, 98544 Zella-Mehlis.** Die Namenssuche
  `…/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Wahl & Co` und `n=Madeiski` liefern jeweils **0**
  Treffer, die Namenssuche `n=Wahl` **3** Treffer – **sämtlich Namensvetter**: `Silke Wahl` mit
  `ZZGT00200083 / 1` und `/ 2`, Adresse `In den Fahrgärten 3, 67165 Waldsee`, und `Wahl Logistik GmbH`
  mit `ZZHT00400098 / 1`, Adresse `Dornierstraße 2, 53424 Remagen` – andere Personen bzw.
  Gesellschaften an anderen Orten. In der Route „Altfahrzeugverwertung“ liefern `Wahl & Co`, `Wahl`
  und `Madeiski` jeweils **0** Treffer. **Abgrenzung.** Die Standortabfragen um
  Heinrich-Ehrhardt-Straße 47b, 98544 Zella-Mehlis mit den Radien 3, 5 und 10 km (validiertes `adr=`)
  liefern in der Route „Entsorgungsfachbetriebe“ 6, 11 und 18 Treffer – darunter ist **kein** Eintrag
  für die Adresse Heinrich-Ehrhardt-Straße 47b; in der Route „Altfahrzeugverwertung“ liefern die
  Abfragen mit 3, 5 und 10 km jeweils 1 Treffer, nämlich `Zella-Mehlis` mit `ZZEE00300267 / 4` bzw.
  `ZZEE00300266 / 4`, Adresse `Schöne Aussicht 22, 98544 Zella-Mehlis` – **Fremdbetrieb am selben Ort
  mit anderer Straße und ohne Bezug zum Dossierbetrieb**, daher nicht übernommen.
  **Reichweitenklausel.** Geprüft wurden die Namensvarianten `Wahl & Co`, `Wahl` und `Madeiski` sowie
  die Standortabfragen mit den Radien 3, 5 und 10 km um die Dossier-Adresse (validiertes `adr=` mit
  PLZ-Abgleich 98544), jeweils mit den Filtern `is=1` und `e=1` (Art des Betriebs: Egal), in den
  Routen „Entsorgungsfachbetriebe“ und „Altfahrzeugverwertung“; Trefferzahlen der Namenssuchen: Route
  Entsorgungsfachbetriebe: `Wahl & Co` = 0 Treffer, `Wahl` = 3 Treffer, `Madeiski` = 0 Treffer; Route
  Altfahrzeugverwertung: `Wahl & Co` = 0 Treffer, `Wahl` = 0 Treffer, `Madeiski` = 0 Treffer;
  Trefferzahlen der Standortabfragen: Route Entsorgungsfachbetriebe: 3 km = 6 Treffer, 5 km = 11
  Treffer, 10 km = 18 Treffer; Route Altfahrzeugverwertung: 3 km = 1 Treffer, 5 km = 1 Treffer, 10 km
  = 1 Treffer; Abruf am 05.11.2026. Ein Register-Nichteintrag ist **kein** Nachweis, dass ein Betrieb
  keine Anerkennung nach § 56 KrWG oder nach der Altfahrzeugverwertungsverordnung besitzt – beide
  Anerkennungen sind freiwillig; der Befund belegt allein, dass zum Abrufdatum **kein**
  Registereintrag unter den geprüften Varianten, Radien und Filtern dem Dossierstandort zugeordnet
  war. Quelle(n):
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Wahl%20%26%20Co;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Wahl;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/dst=10&is=1&e=1&n=Madeiski;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=3&is=1&e=1;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=5&is=1&e=1;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Entsorgungsfachbetriebe/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=10&is=1&e=1;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=Wahl%20%26%20Co;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=Wahl;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/dst=10&is=1&e=1&n=Madeiski;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=3&is=1&e=1;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=5&is=1&e=1;
  https://fachbetrieberegister.gadsys.de/fachbetrieberegister/Altfahrzeugverwertung/adr=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis%2C%20Deutschland%3B10.6787827%3B50.6593321%3B10.690783%3B50.671332%3B10.666783%3B50.647332&dst=10&is=1&e=1
  (Abruf 05.11.2026).]

### Korrektur 07.11.2026 (Preispflege)

- [Korrektur 07.11.2026 (Preispflege): **Vierzig veraltete Current-Preise geprüft — der Handler läuft nicht; das ist eine korrekte Ablehnung und kein Rückzug.** Der Handler ist zum letzten Mal am 28.10.2026 14:52 UTC erfolgreich gelaufen (40 Preise übernommen, 14 Annahmen, 7 übersprungen, Status `ok`); seither enden 38 Läufe mit „response from https://wahlundco.de/ was not usable: Preisstand ist älter als 24 Stunden; tagesabhängige Richtwerte werden nicht übernommen“ (Status `failed`), zuletzt am 07.11.2026 08:52 UTC. Der Handler rechnet einen Preisstand, der älter als 24 Stunden ist, bewusst nicht ein (`MAX_PRICE_AGE_HOURS` = 24), weil die Seite tagesabhängige Richtwerte nennt.
  Die Seite https://wahlundco.de/ (Abruf 07.11.2026 13:02 UTC; die Handler-URL https://wahlundco.de/ leitet per 301 auf die www-Form um) trägt deshalb denselben Stand wie am 28.10.2026: `<time id="price-update-date" datetime="2026-10-27T20:06:38Z">27.10.2026, 21:06 Uhr</time>` unter der Überschrift „Beispielpreise“ mit dem Text „Preisstand:“. Die Preistabelle „Material | Richtpreis / kg | Auswahl“ führt die Zeilen „Kupfer (Cu) | 10,10–11,05 €/kg“, „Kupfer Kanal | 10,05 €/kg“, „Armaturenmessing | 6,30–7,30 €/kg“, „Rotguss (RG) | 8,45–12,00 €/kg“, „Aluminium (Al) | 0,85–2,25 €/kg“, „Edelstahl (V2A/V4A) | 0,78–1,50 €/kg“, „Zinkblech | 2,12–2,27 €/kg“, „Zinn (Sn) | 15,00–21,00 €/kg“, „Blei-Akkus | 0,20–0,30 €/kg“, „Elektro-Motoren | 0,40–0,65 €/kg“, „Hochleistungsstahl (HSS) | 1,55–2,00 €/kg“, „Hartmetall (VHM) | 30,00–41,00 €/kg“, „Wolfram (W) | 30,00–40,00 €/kg“, „Kabel & E-Schrott | 3,00–4,75 €/kg“ und „Mischschrott & Eisen | 0,07–0,21 €/kg“.
  Die 40 alten Paare (`aluminium-blech` / „almg“ — 1,85 EUR/kg, `aluminium-blech` / „offset“ — 2,00, `aluminium-gemischt` / „“ — 1,55, `aluminium-gemischt` / „geschirr-mit-fe“ — 0,95, `aluminium-gemischt` / „geschirr-ohne-fe“ — 1,40, `aluminium-gemischt` / „ral-draht“ — 2,01, `aluminium-guss` / „felgen“ — 1,80, `aluminium-guss` / „mit-fe“ — 0,85, `aluminium-guss` / „ohne-fe“ — 1,32, `aluminium-profile` / „“ — 2,25, `aluminium-profile` / „gestegt“ — 1,40, `aluminium-profile` / „lackiert“ — 2,02, `blei` / „“ — 0,83, `bronze-rotguss` / „“ — 9,75, `bronze-rotguss` / „spaene“ — 8,45, `bronze-rotguss` / „walzbronze“ — 12,00, `edelstahl-gemischt` / „“ — 1,14, `elektromotoren` / „“ — 0,525, `hartmetall` / „“ — 35,50, `hss-werkzeuge` / „“ — 1,775, `kupfer-berry` / „“ — 10,80, `kupfer-gemischt` / „“ — 10,575, `kupfer-gemischt` / „kanal“ — 10,05, `kupfer-gemischt` / „leichtkupfer“ — 10,10, `kupfer-gemischt` / „neublech“ — 11,00, `kupfer-gemischt` / „schwerkupfer-lotfrei“ — 10,55, `kupfer-millberry` / „“ — 11,05, `messing` / „“ — 6,80, `messing` / „erodierdraht“ — 7,30, `messing` / „huelsen“ — 7,25, `messing` / „ms58-schrott“ — 7,00, `messing` / „ms58-spaene“ — 6,60, `messing` / „ms63-blech“ — 7,20, `messing` / „ohne-huelsen“ — 6,30, `messing` / „spaene-gemischt“ — 6,55, `mischschrott` / „“ — 140,00 EUR/t, `wolfram` / „“ — 35,00, `zink` / „“ — 2,195, `zink` / „alt“ — 2,27 und `zink` / „neu“ — 2,12; alle Stand 28.10.2026 14:52 UTC mit `published_at` 2026-10-27T20:06:38) sind deshalb **kein Rückzug**: der Betrieb bietet die Sorten weiterhin an, der Handler verweigert aber die Annahme, weil der Preisstand der Seite älter als 24 Stunden ist — das ist die vorgesehene Schutzregel gegen veraltete Tagesrichtwerte. **Keine Migration, kein Eingriff in die Produktionsdaten.**
  Im Dossier ist keine OSM-/Objekt-ID hinterlegt; die Dossier-Adresse Heinrich-Ehrhardt-Str. 47b, 98544 Zella-Mehlis ist in OSM als node/3399301328 geführt (`addr:housenumber`=47b, `addr:street`=Heinrich-Ehrhardt-Straße, `addr:postcode`=98544, `addr:city`=Zella-Mehlis; live abgerufen 07.11.2026). An den Dossierdaten ändert sich nichts, `street`/`postcode`/`lat`/`lon`/`certifications`/`status` bleiben unverändert. Quelle(n): https://wahlundco.de/ (Abruf 07.11.2026 13:02 UTC).]

### Geokodierung 08.11.2026

- [Geokodierung 08.11.2026: **Anschrift hausnummergenau belegt, Adressmittelpunkt gesetzt: 50.6593321/10.6787827.** Das OSM-Objekt node/3399301328 trägt `addr:housenumber`=47b, `addr:street`=Heinrich-Ehrhardt-Straße, `addr:postcode`=98544, `addr:city`=Zella-Mehlis. Der Punkt ist der geometrische Mittelpunkt des Objekts, kein gesicherter Betriebseingang. Quelle(n): https://api.openstreetmap.org/api/0.6/node/3399301328.json ; https://nominatim.openstreetmap.org/search?q=Heinrich-Ehrhardt-Str.%2047b%2C%2098544%20Zella-Mehlis&format=jsonv2&addressdetails=1&extratags=1&namedetails=1 (Abruf 08.11.2026).]

### Prüfung 19.12.2026, 05:21 UTC: Alter der Richtwerte

- [Prüfung 19.12.2026: Schritt `46379/7983` meldete um 05:11 UTC erneut einen über 24 Stunden alten Preisstand und 0 Upserts. Beim separaten Abruf um 05:21 UTC stand auf der Betreiberseite genau ein `time#price-update-date` mit `2026-12-03T13:24:31Z`. Beim Händler `2226` haben alle 39 aktuellen Preiszeiger (30 Näherungswerte, 9 Spannen) denselben nichtleeren Quellzeitpunkt; letzte Beobachtung jeweils am 04.12.2026 um 07:37 UTC. Die 40 Zeiger im Novembervermerk sind ein früherer Bestand. Die tagesabhängigen Richtwerte sind keine heutigen Preise. Die Altersgrenze bleibt bestehen; weder eine neue Preisübernahme noch ein Rückzug ist durch den Fehler belegt. Quelle: https://www.wahlundco.de/ (Abruf 19.12.2026, nicht die Antwort des Fehlschritts); separater read-only Produktionsabgleich vom 19.12.2026.]

### Prüfung 19.12.2026, 11:19 UTC: Abgleich der Richtwerte

- [Prüfung 19.12.2026: Schritt `46541/8007` (11:15 UTC) lehnte den über 24 Stunden alten Preisstand erneut ab, 0 Upserts. Beim separaten Abruf der Betreiberseite um 11:19 UTC stand dort weiterhin `2026-12-03T13:24:31Z`. Für Händler `2226` stimmten alle 30 gespeicherten Einzelrichtwerte und beide Grenzen aller neun Spannen mit diesem Abruf überein. Die 39 verknüpften Preiszeilen wurden zuletzt am 04.12.2026 um 07:37 UTC beobachtet (`36964/6553`). Das sind keine bestätigten Tagespreise für den 19.12.; die Ablehnung belegt keinen Rückzug. Quelle: https://www.wahlundco.de/ (Abruf 19.12.2026, nicht die Antwort des Fehlschritts); separater lesender Produktionsabgleich vom 19.12.2026.]

### Prüfung 19.12.2026, 18:29 UTC: Preisstand erneut veraltet

- [Prüfung 19.12.2026: Schritt 46701/8031 scheiterte um 17:18 UTC erneut an der 24-Stunden-Grenze, 0 Upserts; Fetch 46696 ist ein 0/0-Platzhalter. Die davon getrennte Betreiberantwort um 18:29 UTC ist bytegleich mit dem 11:19-Abruf und nennt weiter `2026-12-03T13:24:31Z`, beim Abruf rund 16 Tage und 5 Stunden alt. Die geprüften 39 gespeicherten Zeiger- und Preisprojektionen für Händler 2226 sind gegenüber dem Vormittagsabgleich unverändert; die 30 Richtwerte und neun Spannen werden dadurch nicht zu Tagespreisen. Altersgrenze, Historie und Annahmen bleiben erhalten; kein Rückzug und keine neue Preisübernahme belegt. Quellen: https://www.wahlundco.de/ ; https://www.wahlundco.de/impressum.html ; getrennter read-only Produktionsabgleich um 18:31 UTC.]

### Vertiefung 20.12.2026: CMS-Preisstand und fehlende Preisgarantie

- [Recherche 20.12.2026: Zusätzlich zum Homepage-HTML um 00:19:10 UTC wurde um 00:21:28 UTC der vom öffentlichen Seitenskript verwendete CMS-Inhaltsabruf gesichert. Er nennt Revision 14 und denselben Preiszeitpunkt 2026-12-03T13:24:31Z; alle 31 Sorten- und 15 Materialeinträge stimmen mit dem HTML überein. Das ist keine neue Betreiberänderung und kein neuerer Preisstand hinter dem HTML-Fallback. Die zusätzlich geprüften AGB, Abschnitt „2. Metallankauf“, schließen eine Preisgarantie für angezeigte Websitepreise ausdrücklich aus; der konkrete Preis wird vor Annahme vereinbart. Die exakte 24h-Grenze bleibt interne Schutzregel, keine Betreiberzusage. Der getrennte lesende Produktionsabgleich um 00:28:23 UTC findet weiterhin 39 gespeicherte Current-Zeiger, aber 0 sichtbare Zeilen in v_current_prices: Die Quellzeit vom 03.12. ist abgelaufen. Kein Rückzug, keine Aufweichung der Altersgrenze, keine Preisübernahme und keine Rekonstruktion der fehlenden Antwortbytes von Schritt 46860/8055. Quellen: https://www.wahlundco.de/ ; https://www.wahlundco.de/assets/js/content.min.js?v=1.4.6 ; https://www.wahlundco.de/backend/content.php ; https://www.wahlundco.de/agb.html ; https://www.wahlundco.de/impressum.html (getrennte GETs 20.12.2026); read-only public.db; research/checkin-20261220-0017-owner.md.]
