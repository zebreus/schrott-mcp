# Suitner / TraveAntik Travemünde, Rose 12 – Öffnungszeiten und Standortzuordnung | 23.12.2026

**Ergebnis:** Die Filiale Travemünde liegt nach Betreiberangaben in der Rose 12, 23570 Lübeck-Travemünde. Der Betreiber nennt jetzt ausdrücklich Montag, Dienstag, Donnerstag und Freitag 10:00–12:30 Uhr, Mittwoch und Samstag geschlossen, zusätzlich „ggfs. nach Vereinbarung". Der Verweis für Mittwoch und Samstag auf das Lübecker Geschäft ist keine Zeitangabe für die Innenstadt.

Im [Dossier Travemünde](../dossiers/sh/sh-lubeck-travemunde-23570-edelmetallhandel-und-goldankauf.md) ist `opening_hours` auf den belegten Betreiberwert umgestellt und die überholte Zeitunsicherheit im Überblick ersetzt; eine neue Timeline-Sektion vom 23.12.2026 hält Quellen, Abrufzeiten und die abgelösten Fremdangaben fest. Die Timeline bis einschließlich 31.10.2026 ist unverändert. Im anschließenden Kontaktabgleich wurde die reine Verzeichnisnummer als aktuelle Angabe zurückgenommen. Anschrift, Name, E-Mail, Website, Status, Leistungsfelder und GEO sind unverändert; keine Live-Preise übernommen.

## Feldentscheidungen

| Feld | Vorher | Nachher |
| --- | --- | --- |
| `opening_hours` | `Mo-Fr 10:00-17:00, Sa 10:00-14:00` | `Mo, Di, Do, Fr 10:00-12:30; Mi und Sa geschlossen; ggf. nach Vereinbarung` |
| `phone` | `04502 999799` | leer, keine bestätigte aktuelle Filialnummer |
| `clear_fields` | nicht gesetzt | `phone` |

Regelzeiten, Vereinbarung und nicht geprüfte Tage bleiben getrennt: Die vier Öffnungstage mit 10:00–12:30 Uhr sind die Regelzeit, „Mi und Sa geschlossen" ist die ausdrückliche Betreiberangabe, „ggf. nach Vereinbarung" die zusätzliche, nicht terminierte Möglichkeit. Sonntage, Feiertage, Betriebsferien und die tatsächliche Öffnung am Abrufdatum bleiben offen. Die alten OSM- und Verzeichniszeiten werden weder in das Feld hineingemischt noch in der Historie überschrieben.

## Primärquellen (Abruf 23.12.2026, Zeiten UTC)

| Abruf | Quelle | Befund und Reichweite |
| --- | --- | --- |
| 16:28:15 | [Filialseite Travemünde](https://www.traveantik.de/filialen/travemuende/) | HTTP 200. Ladengeschäft im Erdgeschoss „in der Rose 12 - direkt im Kreuzungsbereich der Vogteistraße / Paul-Brümmer-Straße, am Bahnübergang Rose". Wortlaut: „Öffnungszeiten: Montag, Dienstag + Donnerstag und Freitag von 10:00 bis 12:30 Uhr und ggfs. nach Vereinbarung. Mittwoch und Samstag hat das Travemünder Geschäft geschlossen - bitte besuchen Sie dann unser Geschäft in Lübeck." |
| 16:28:16 / 16:28:35 | [Shop-Startseite](https://www.goldankauf-luebeck.de/) → [nachgeladener Filialblock](https://www.goldankauf-luebeck.de/widgets/emotion/index/emotionId/1/secret//controllerName/index) | Der Block ist über `data-controllerUrl` der Startseite öffentlich erreichbar. „Filiale Travemünde: Rose 12 23570 Travemünde Mo.+Di. und Do.+Fr. 10 bis 12:30 Uhr"; getrennt davon „Filiale Lübeck: TraveAntik und Edelmetallhandel Lübeck Mühlenbrücke 1 23552 Lübeck 0451 / 73993 Mo-Fr. 9:30 -17:30 Uhr". |
| 16:28:16 | [Anfahrt](https://www.goldankauf-luebeck.de/anfahrt) | Trennt ausdrücklich „Niederlassung Travemünde" (Rose 12) und „Niederlassung Lübeck Innenstadt" (Mühlenbrücke 1). |
| 16:28:15 | [Filialübersicht](https://www.traveantik.de/filialen/) | Verweist für die Zeiten auf die einzelnen Filialseiten; kein eigener Zeitwert. |
| 16:28:35 | [Lübecker Wochenspiegel, Titelseite 12.12.2026](https://epaper.wochenspiegel-online.de/epaper/download_page_pdf/8/36608/) | Anzeigenstreifen „SUITNER TraveAntik": Travemünde „Rose 12 - Mo+Di & Do+Fr 10-12:30 Uhr". Im gerenderten PDF-Ausschnitt geprüft; der Anzeigentext fehlt in der reinen Textausgabe. Datierte Eigenanzeige, kein unabhängiger Redaktionsbericht. |
| 16:28:15 | [Innenstadtseite](https://www.traveantik.de/filialen/luebeck-innenstadt/) · [Kundeninformation](https://www.traveantik.de/qr) | Nur zur Begrenzung des Verweises: „Samstags - aktuell geschlossen"; Mo–Fr 09:30–17:30 sind ausdrücklich der Mühlenbrücke 1 zugeordnet. |

## Abgelöste Angaben

| Herkunft | Alter Wert | Stand | Status |
| --- | --- | --- | --- |
| Verzeichnisse (Dossierfeld) | Mo-Fr 10:00-17:00, Sa 10:00-14:00 | 02.10./31.10.2026 | überholt, bleibt in der Timeline |
| OSM node/908801348 | Mo-Fr 10:00-18:00; Sa 10:00-14:00 | 31.10.2026 | überholt, bleibt in der Timeline |
| Notiz im Dossier | „die Betreiber-Seiten nennen keine Oeffnungszeiten" | 31.10.2026 | überholt |

## Quellengewicht

Nach dem [Quellenmaßstab](../README.md#feedback-triage-schrott_feedback) sind Betreiberseiten, weiterer Betreiberauftritt und Eigenanzeige keine voneinander unabhängigen Stimmen. Die regulären Öffnungstage und Uhrzeiten stehen auf der Filialdetailseite, im Filialblock und in der Eigenanzeige vom 12.12.2026. Nur die Detailseite nennt zusätzlich die Vereinbarungsmöglichkeit und ausdrücklich die Schließtage Mittwoch und Samstag. Ein unabhängiger zweiter Stundenbeleg liegt nicht vor.

Die [Registeraufbereitung](https://www.online-handelsregister.de/handelsregisterauszug/sh/Luebeck/HRA/7917HL/TraveAntik-Travemuende-Dennis-Suitner-eK) (16:28:35 UTC) gibt die Bekanntmachung zu HRA 7917 HL „TraveAntik Travemünde - Dennis Suitner e.K." mit Geschäftsanschrift Rose 12, 23570 Lübeck wieder. Sie stützt Standort- und Anbieterzuordnung, ist kein amtlicher aktueller Registerauszug und kein Stundenbeleg. Die Impressen ([TraveAntik](https://www.traveantik.de/impressum) 16:28:15 UTC, [Shop](https://www.goldankauf-luebeck.de/impressum) 16:28:16 UTC, [Trave-Militaria](https://www.trave-militaria.de/impressum) 16:28:35 UTC) nennen Dennis Suitner und USt-IdNr. DE263028761; die Registernummer AG Lübeck HRA 7917 steht nur im dritten Auftritt. Die [Betreiberzuordnung über Verlinkungen, HRA und Aktivstatus](suitner-non-live-review-20261223.md#registerabgleich-und-quellengewicht) wurde für beide Filialen geprüft. Die Detailseiten und die datierte Anzeige belegen standortbezogene Angaben desselben Betreibers.

## Kontaktabgleich im Anschluss an die Stundenprüfung

- **Zwei Verzeichniswerte, keine aktuelle Zuordnung durch den Betreiber.** Die Gelben Seiten führen [Edelmetallhandel und Goldankauf, Rose 10–12](https://www.gelbeseiten.de/gsbiz/b1905299-da63-493d-97f8-7bf7119ba929) mit `04502 999799` und [TraveAntik Antiquariat, Rose 12](https://www.gelbeseiten.de/gsbiz/5f975461-f449-4475-a3b8-bb4e38991a0f) mit `04502 997092` (Owner-Abruf 16:45:52 UTC). Das sind zwei Recherchehinweise mit unterschiedlichen Bezeichnungen und Adressangaben, keine Belege für eine aktuelle Durchwahl und kein Beweis, dass eine der Nummern falsch oder abgeschaltet ist.
- **Keine Ersatznummer.** Die [Kontaktübersicht der Suitner-Gruppe](https://www.suitner-gruppe.de/qr) und der [weitere Betreiberkontakt](https://www.vintage-juwelier.de/kontaktformular) nennen die Innenstadt (16:45:52 UTC). Das [Lübeck-Magazin](https://www.luebeck-magazin.de/artikel/goldankauf-in-luebeck) nennt beide Standorte, ordnet aber 0451/73993 der Mühlenbrücke 1 zu (16:46:10 UTC). Der [historische Anzeigenhinweis](https://www.ln-online.de/themenwelten/weihnachtszauber-71040/lauenburg/nachhaltig-edel-beschenken-luebeck-travemuende-weihnachtsgeschenke-trave-antik-schmuck-uhren-222505) zur zweiten Nummer war nur im Suchindex sichtbar (Direktabruf 16:45:52 UTC: HTTP 403). In Bildanzeigen kann die reine Textsuche Nummern übersehen; die Anzeige vom 12.12. wurde im Seitenbild geprüft.
- **Owner-Entscheidung:** Im ersten Durchgang blieb `phone` unverändert. Nach dem Kontaktabgleich wird die unbelegte Nummer als aktuelle Angabe zurückgenommen. Ein leeres Feld allein würde die gespeicherte Nummer behalten. Deshalb ist [die ausdrückliche Rücknahme](../docs/trader-seed.md#explicit-enrichment-clears-opt-in) auf `phone` beschränkt; sie bleibt bis zu einer belegten Neuzuordnung und bewussten Änderung der Direktive wirksam. Die historische Notiz vom 02.10. bleibt lesbar, ist aber keine Verifikation nach heutigem Quellenmaßstab. Kein Eingriff in die laufende Anwendung.

## Offene Grenzen

- Der Verweis „bitte besuchen Sie dann unser Geschäft in Lübeck“ nennt keine Öffnungszeiten der Innenstadt. Für das [Dossier Innenstadt](../dossiers/sh/sh-lubeck-23552-edelmetallhandel-lubeck-dennis-suitner.md) gilt der [eigene Filialabgleich](suitner-non-live-review-20261223.md): Mittwoch ist vom dortigen Wochenplan erfasst, der Samstagshinweis bleibt widersprüchlich.
- Sonntage, Feiertage, Betriebsferien und die tatsächliche Öffnung am Abrufdatum sind nicht geprüft; keine Aussage dazu.
- Keine Telefon- oder E-Mail-Auskunft, keine Live-Preise, keine GEO-Änderung.

Der [getrennte Nur-Lese-Vorabgleich](checkin-20261223-1617-owner.md#nicht-live-dossiers-konkret-nachgezogen) ist keine Quelle für Filialfakten. Nach [Seed-Dokumentation](../docs/trader-seed.md#source-of-truth-for-non-live-trader-facts) ist die Dossierpflege kein Nachweis einer Produktionsänderung.
