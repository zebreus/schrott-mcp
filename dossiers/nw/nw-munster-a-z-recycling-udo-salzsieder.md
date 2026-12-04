---
slug: nw-munster-a-z-recycling-udo-salzsieder
name: A-Z Recycling (Udo Salzsieder)
trader_type: schrotthaendler
state: NW
city: Münster
street: Coermühle 4a
postcode: '48157'
phone: 0251 277098 / 0172 5219649
email: ''
opening_hours: ''
website: https://schrottplatz-münster.de/
website_status: aktiv
status: pruefung
description: ''
dropoff_json: ''
pickup_json: ''
provenance_section: Münsterland / OWL (Münster, Bielefeld, Nottuln)
provenance_ankauf_raw: unklar
provenance_origin: table
---

# A-Z Recycling (Udo Salzsieder)

## Überblick

A-Z Recycling, Udo Salzsieder, Coermühle 4a, 48157 Münster: Schrott- und Metallankauf
mit Abholung und Demontage als Einzelbetrieb. Das Impressum auf der Betreiberdomain nennt den
Inhaber, die Anschrift sowie Festnetz- und Mobilnummer; ein zweiter unabhängiger Beleg für
Name und Anschrift ist im Dossier nicht dokumentiert, daher bleibt der Status auf Prüfung.
Die veröffentlichten Ankaufspreise je Kilogramm bilden über alle Sorten hinweg eine
fortlaufende Staffel in Schritten von 0,01 Euro, was die Preisleiter-Prüfung auslöst und
dazu führt, dass für den Betrieb keine Preiszeile geführt wird; ein Stand oder eine
Begründung der Staffel fehlt. Offen bleiben damit die Preisgrundlage, die Öffnungszeiten
und die Standortkoordinate.

## Timeline

### Importiert (Seed-Stand 2026-09-30)

- Schrott/Metallankauf, Abholung, Demontage (Salzmannstr. 61)
- Adressbeleg: schrottplatz-münster.de/impressum

### Korrektur 30.09.2026 (Feedback-Triage)

- [Korrektur 30.09.2026 (Feedback-Triage): Feedback 1869 bestaetigt — kaputte Doppel-URL (https://https://…de.de) auf Domain-Root bereinigt; Impressum live: A-Z Recycling, Udo Salzsieder, Coermuehle 4a, 48157 Muenster, Tel. 0251/277098, Mobil 0172/5219649 (Name+Ort matchen, Adresse/Telefon im Dossier bestaetigt) → website aktiv. Quelle: schrottplatz-muenster.de/impressum (live).]

### Recherche 05.10.2026

- [Recherche 05.10.2026: Preisqualität beim Owner-Check geprüft: Die live gelesene Startseite enthält als Ankaufspreis €/kg eine materialübergreifend gleichmäßige Zahlenfolge: Mischschrott 1,23/1,24/1,25, Zink 1,26/1,27/1,28, Blei 1,29/1,30/1,31, Kupfer 1,32/1,33/1,34, Messing 1,35/1,36/1,37, Haushaltskabel 38% 1,38/1,39/1,40 und Edelstahl V2A 1,41/1,42/1,43, jeweils für die angezeigten Mengenstufen ab 5/100/500 kg. Diese auffällige Folge ist ohne zusätzliche Bestätigung kein belastbarer Nachweis aktueller sortenspezifischer Ankaufpreise. Der Handler lehnt sie deshalb mit der bestehenden Preisleiter-Schutzprüfung ab; der fehlgeschlagene Import vom 05.10.2026 ist kein Beleg einer Betriebsschließung oder einer toten Website. Keine Preise oder Frontmatter-Felder ergänzt; die Zahlen bleiben ausschließlich als beobachteter, ungeklärter Quelleninhalt in dieser Notiz. Klärfall: Betreiberbestätigung einer aktuellen Preisübersicht mit Gültigkeitsdatum und eindeutigen Material-/Mengenbedingungen; Quelle(n): https://xn--schrottplatz-mnster-jbc.de/ (live abgerufen 05.10.2026)]

### Owner-Prüfung 06.10.2026

- [Prüfung 06.10.2026: Der erneute Live-Abruf der Betreiber-Startseite zeigt bei den sichtbaren Karten eine fortlaufende 0,01-Preisfolge: Mischschrott 1,23/1,24/1,25, Zink 1,26/1,27/1,28 und Blei 1,29/1,30/1,31 €/kg (je ab 5/100/500 kg). Die Aluminium-gemischt-Karte zeigt separat 1,55/1,78/2,22 €/kg. Der Handler-Livecheck erkennt im vollständigen Seiteninhalt weiterhin eine verdächtige materialübergreifende Leiter und verweigert den Import; Produktionslauf 951 protokollierte denselben Guard-Fehler. Für diesen Slug stehen aktuell keine Preiszeilen in `current_prices`. Die Website ist erreichbar und bewirbt weiterhin Ankauf, daher folgt aus dem Preisfehler keine Schließung; `website_status: aktiv` und `status: pruefung` bleiben unverändert. Keine fragwürdigen Zahlen als Händlerpreise übernommen. Quelle(n): https://xn--schrottplatz-mnster-jbc.de/ (Betreiberseite, Live-Abruf 06.10.2026); Händlerlauf 951 und Owner-Livecheck 06.10.2026.]

### Owner-Prüfung 22.10.2026

- Live-Abruf der Betreiber-Startseite um 05:30 UTC: HTTP 200. Die Preis-Karten zeigen weiterhin dieselbe auffällige Folge: Mischschrott 1,23/1,24/1,25; Zink 1,26/1,27/1,28; Blei 1,29/1,30/1,31; Kupfer 1,32/1,33/1,34; Messing 1,35/1,36/1,37; Haushaltskabel 38% 1,38/1,39/1,40; Edelstahl V2A 1,41/1,42/1,43 €/kg (jeweils ab 5/100/500 kg). Aluminium gemischt steht separat bei 1,55/1,78/2,22 €/kg. Der Produktionslauf #2403 hat die Preisleiter-Schutzprüfung ausgelöst; der gezielte Regressionstest `regular_material_price_ladder_fails_closed` besteht. Read-only geprüft: für diesen Slug stehen weiterhin 0 aktuelle Preiszeilen. Keine Lockerung des Guards oder Änderung von Produktionsdaten; Betreiberbestätigung mit nachvollziehbarer Preisgrundlage bleibt offen. Quelle: https://xn--schrottplatz-mnster-jbc.de/ (Live-Abruf 22.10.2026 05:30 UTC), Lauf #2403, Regressionstest und read-only Produktionsabfrage.

### Owner-Prüfung 23.10.2026

- Live-Abruf der Betreiber-Startseite gegen 05:31 UTC: HTTP 200. Erneut erscheinen dieselben acht Karten mit Staffeln ab 5/100/500 kg: Mischschrott 1,23/1,24/1,25; Zink 1,26/1,27/1,28; Blei 1,29/1,30/1,31; Kupfer 1,32/1,33/1,34; Messing 1,35/1,36/1,37; Haushaltskabel 38% 1,38/1,39/1,40; Edelstahl V2A 1,41/1,42/1,43 €/kg. Aluminium gemischt bleibt separat bei 1,55/1,78/2,22 €/kg. Die Betreiberseite nennt allgemein Tagesmarkt und regelmäßige Anpassung, zeigt aber kein Preisstand-/Gültigkeitsdatum oder eine nachvollziehbare Begründung der materialübergreifenden 0,01-Staffel. Das Impressum auf derselben Betreiber-Domain bestätigt weiterhin A-Z Recycling, Udo Salzsieder, Coermühle 4a, 48157 Münster; keine Identitäts- oder Frontmatter-Änderung abgeleitet. Produktionslauf #2499 (05:25 UTC) hat die bestehende Preisleiter-Prüfung erneut fail-closed ausgelöst; die read-only Abfrage ergibt 0 aktuelle Preiszeilen für diesen Slug. Website bleibt aktiv, Preise bleiben ungeklärt, Status `pruefung`; keine Produktionsänderung und keine Lockerung des Guards. Quellen: https://xn--schrottplatz-mnster-jbc.de/ und https://xn--schrottplatz-mnster-jbc.de/impressum/ (Live-Abrufe 23.10.2026 gegen 05:31 UTC), Lauf #2499 und read-only Produktionsabfrage.

### Korrektur 08.11.2026

- [Korrektur 08.11.2026: **Der Zustand vom 08.11.2026 ist unverändert: die Seite veröffentlicht weiterhin nur eine gleichmäßige Zahlenfolge, der Handler verweigert die Annahme, und der Händler hat keinen aktuellen Preis.** Live-Abruf der Betreiber-Startseite am 08.11.2026, 15:15 UTC: HTTP 200 ✓; die Preisüberschriften der Materialkarten tragen **24** Zahlenangaben in **12** Stufen — **1,23** bis **1,34** —, materialübergreifend **fortlaufend in Schritten von 0,01 €** (Mischschrott 1,23/1,24/1,25; Zink 1,26/1,27/1,28; Blei 1,29/1,30/1,31; Kupfer 1,32/1,33/1,34) — dieselbe Folge wie in den Prüfungen vom 06., 22. und 23.10.2026 ✓. Der Handler weist die Folge deshalb **laut** ab: „verdächtige gleichmäßige Preisleiter über mehrere Materialkarten; Preise nicht veröffentlicht" ✓ (letzter Lauf 08.11.2026 10:19 UTC ✓, Status `failed` ✓) ✓ — das ist die **richtige** Reaktion ✓, keine Störung ✓: eine Veröffentlichung der Folge als Ankaufspreise wäre eine Erfindung ✓. Read-only-Abgleich der Produktionsdatenbank am 08.11.2026: für diesen Händler existiert **kein** `current_prices`-Zeiger ✓ (0 ✓) — die Preise vom 04.10.2026 (1,43/1,40/1,37/1,34/1,31/1,28 €/kg und 1.250 €/t ✓) stehen **nur noch in der Historie** ✓ ✓ und werden **nicht** als aktueller Preis geführt ✓. Der Händler führt damit **keine** Preise ✓; das ist ein **Quellen**-, kein Datenbefund ✓. Quelle(n): https://xn--schrottplatz-mnster-jbc.de/ (Abruf 08.11.2026); read-only `public.db` (`current_prices`, `prices` ✓, Abruf 08.11.2026).]

### Recherche 04.12.2026

- [Recherche 04.12.2026: **Die Preisliste des Betriebs ist eine Platzhalterliste; nur die Aluminiumkarte trägt echte Preise, und nur sie wird veröffentlicht.** Live-Abruf der Betreiberseite am 04.12.2026, 23:30 UTC: HTTP 200 ✓✓. Sieben Karten (Mischschrott ✓✓, Zink ✓✓, Blei ✓✓, Kupfer ✓✓, Messing ✓✓, Haushaltskabel 38 % (Ohne Stecker) ✓✓, Edelstahl V2A ✓✓) tragen eine **fortlaufende** ✓✓ **0,01**-**Euro**-**Leiter** ✓✓ (1,23/1,24/1,25 € bis 1,41/1,42/1,43 € je kg ✓✓) ✓✓ - für Mischschrott nennt der Betrieb damit rund **zehnmal** ✓✓ **zu viel** ✓✓ (derselbe Betrieb setzt für gemischten Eisenschrott **0,09 €/kg** ✓✓ an ✓✓) ✓✓. Die **Aluminium**-**Karte** ✓✓ trägt **1,55/1,78/2,22 €/kg** ✓✓ und damit **echte** ✓✓ Preise ✓✓ ✓ ✓ **Ergebnis:** Der Handler veröffentlicht **eine** ✓✓ Preiskarte ✓✓ (aluminium-gemischt ✓✓, **2,22 €/kg** ✓✓, Spanne **1,55 bis 2,22 €/kg** ✓✓) und überspringt die **sieben** ✓✓ Leiterkarten ✓✓ **laut** ✓✓ ✓✓ Quelle(n): https://xn--schrottplatz-mnster-jbc.de/ (Live-Abruf 04.12.2026); research/muenster-live-proof-20261204-2330.log ✓✓]
