# Schrott- & Metallhandel Döring (Flörsheim-Dalsheim): Nicht-Live-Prüfung zum Betriebsferien-Hinweis

**Abruf der Betreiberquellen:** 23.12.2026, **15:34–15:35 UTC** (16:34–16:35 Uhr MEZ). **Registerabgleich:** North Data ca. 15:36 UTC, online-handelsregister.de 15:39:27 UTC. UTC gilt für die genannten Abruf- und Prüfzeitpunkte. Büro-/Geschäftszeiten werden unverändert als Betreiberangaben wiedergegeben, nicht als UTC-Zeiten. Gegenstand ist ausschließlich [`rp-florsheim-dalsheim-schrott-metallhandel-doring`](../dossiers/rp/rp-florsheim-dalsheim-schrott-metallhandel-doring.md). Maßstab sind [README.md](../README.md#feedback-triage-schrott_feedback) (Quellenstandard) und [docs/trader-seed.md](../docs/trader-seed.md#source-of-truth-for-non-live-trader-facts) (Dossiers sind der maßgebliche Repo-Bestand für recherchierte Nicht-Live-Fakten; Altbestand bleibt erhalten).

**Einordnung:** gezielte Dossierpflege zu einem bereits nachverfolgten Warnfall, **keine neue Pool-Welle**. Der heutige öffentliche Abruf ist **kein Replay des Warnschritts**: Er zeigt den heute veröffentlichten Seiteninhalt, nicht die Antwortbytes der Produktionsläufe, nicht den Hash des laufenden Binaries und nicht den Datenbankzustand.

## Ergebnis und Dossierentscheidung

Es gibt verifizierte neue Nicht-Live-Befunde, deshalb wurde **genau eine neue datierte Timeline-Sektion** am Ende des Dossiers angehängt. **Kein Frontmatter-Feld wurde geändert**; alle bisherigen Notizen stehen unverändert und in unveränderter Reihenfolge. Neu und belegt sind:

1. **Zuordnung der beiden Ferienangaben präzisiert:** Beide Angaben stehen auf **beiden** Preisseiten (Ankaufseite *und* Startseite), jeweils im Angebots-Karussell und in der Preisliste. Die frühere Formulierung „Startseite und Karussell nennen abweichend 20.11.26“ ist zu eng; sie wurde **nicht in place geändert**, sondern datiert nachgetragen.
2. **Büro-/Geschäftszeiten, Preisliste und Schließhinweis sind verschiedene Aussagen:** Die wiederkehrenden Zeiten heißen „Büro-Zeiten“ (Kontaktseite) bzw. „Geschäftszeiten“ (Startseite); daraus wird keine Annahmeschluss-Uhrzeit abgeleitet. Der Ferienhinweis steht bei Angebot/Preisliste, nicht bei den Zeiten.
3. **Registerabgleich ergänzt** EUID, Gegenstand, Stammkapital und die letzte in der Registeraufbereitung angezeigte Änderung (Ausgliederung 2016) — als Registerauswertung, nicht als amtlicher Auszug.

Die Owner-Prüfung hat den zusätzlichen technischen Hash-/Datumsvermerk aus der
neuen Dossiersektion entfernt; diese enthält nur drei Bullets mit sachlichen
Ergänzungen. Der öffentliche Bodyvergleich bleibt mit seinen Grenzen in dieser
Recherche, nicht als weitere technische Dossiernotiz. Unverändert geprüfte
Kontaktrollen, Impressum ohne Registernummer und auskommentierter Schließhinweis
erhalten keine zusätzliche eigene Dossiernotiz. Kein Ferienbeginn geraten,
keine Status- oder Frontmatter-Änderung.

## 1. Betriebsferien: Widerspruch besteht unverändert, jetzt präziser zugeordnet

Auf der **Ankaufseite** steht über dem Karussell die Überschrift `Angebote - 23.12.2026`; das einzige Karussell-Element trägt `alt="Betriebsferien "`, den Titel `Betriebsferien ` und die Schaltfläche `20.11.26 -10.01.27`. Die Preisliste derselben Seite enthält **genau eine** Datenzeile:

```html
<td>Betriebsferien</td>
<td><small><i>20.12.26 - 10.01.27</i></small></td>
<td class="text-right">Keine Email keine TEL ?? € / Geschlossen </td>
```

Die **Startseite** enthält **beide** Elemente wortgleich (Karussell `20.11.26 -10.01.27`, Preisliste `20.12.26 - 10.01.27` mit `Keine Email keine TEL ?? € / Geschlossen`). Der Widerspruch besteht damit **innerhalb einer Seite** und auf beiden Preisseiten; er ist **nicht** zwischen „Tabelle auf der einen“ und „Startseite auf der anderen“ Seite verteilt.

Beide Angaben enden am `10.01.27`. Ein Beginn wird **nicht geraten** — weder aus der Reihenfolge der Elemente noch aus dem Abrufdatum. Es gibt keine dritte Quelle, keine telefonische Auskunft und keine Beobachtung der tatsächlichen Schließung. Aus dem Hinweis werden weder Preisrückzug noch Schließung des Eintrags noch eine Änderung der wiederkehrenden Zeiten abgeleitet.

## 2. Tagesdatum in der Überschrift: Vergleich zweier öffentlicher Fassungen

- Heutiger Body der Ankaufseite: HTTP 200, **35.250 Bytes**, SHA-256 `eb033d3fa3df4995ee0be89cc9d4634d4a08b51fbcca25708912da9f9caf8ca8`. Die Datumsangabe `23.12.2026` kommt im Body **genau einmal** vor (in der Überschrift).
- Ersetzt man in diesem Body `23.12.2026` durch `20.12.2026`, ergibt sich **exakt** der im Dossier zum Abruf 20.12.2026, 01:21 UTC dokumentierte SHA-256 `a92594f370a6659b85d690899a6a251730e17dc38c30af900e585183339c256a` (gleiche Bytezahl 35.250).
- In diesen beiden aufgenommenen Fassungen unterscheidet sich damit nur das Datum der Angebotsüberschrift. Das belegt keine durchgängige Unverändertheit zwischen den Abrufen. Die im Check-in vom 21.12.2026, 02:17 UTC vermerkte „eigene SHA weicht ab“ wäre allein durch einen anderen Datumswert erklärbar; ein Hash des 21.12.-Bodys wurde dort nicht veröffentlicht. Das bleibt eine mögliche Erklärung, kein Nachweis über den damaligen Body.
- Die Überschrift entspricht in beiden dokumentierten Fassungen dem jeweiligen Tagesdatum. Sie belegt **kein Veröffentlichungs- oder Änderungsdatum des Ferienhinweises**. Ob das Datum automatisch erzeugt oder redaktionell gesetzt wird, wurde nicht nachgewiesen.
- Owner-Kontrolle am 23.12.2026 um 15:46 UTC: Ein weiterer öffentlicher GET bestätigte Bytezahl, heutigen Digest, genau ein Vorkommen von `23.12.2026` und die oben dokumentierte Prüfsumme nach der Datumsersetzung. Auch dieser zusätzliche Abruf beweist keine durchgängige Unverändertheit.

**Grenze:** Das ist ein Vergleich zweier getrennter öffentlicher Abrufe anhand der dokumentierten Prüfsumme, kein Beweis über den Zwischenzeitraum. Es ist kein Replay des Warnschritts, kein Nachweis über die Antwortbytes der Produktionsläufe, kein Nachweis über den Hash des laufenden Binaries und keine Aussage über Preis- oder Zeigerbestände.

## 3. Büro-/Geschäftszeiten, Preise und Schließhinweis sind getrennte Aussagen

| Aussage | Fundstelle (heute) | Wortlaut |
| --- | --- | --- |
| Wiederkehrende Zeiten, Kontaktseite | `kontakt.php`, Sidebar | `Büro-Zeiten` · `Montag - Freitag` · `08.00 - 16.00 Uhr` · `Samstag` · `07.00 - 12.00 Uhr` |
| Wiederkehrende Zeiten, Startseite | `index.php`, Pane `Geschäftszeiten` | „Wir sind zu den unten genannten Zeiten gerne für Sie da!“ · `Montag - Freitag` `08.00 - 16.00 Uhr` · `Samstag` `07.00 - 12.00 Uhr` |
| Hotline-Zusatz (alle Seiten) | Hotline-Widget | „nur an genannten Öffnungszeiten“ (daneben „Für Gewerbebetriebe“, „zum Ortstarif“) |
| Schließhinweis | `ankauf.php` **und** `index.php`, Karussell + Preisliste | `Betriebsferien`, `20.11.26 -10.01.27` bzw. `20.12.26 - 10.01.27`, `Geschlossen` |
| Preise | `ankauf.php` / `index.php`, Preisliste | derzeit **keine** Sortenpreise, nur die Ferienzeile |

- „Annahmezeiten“, „Annahme“, „Anlieferung“ oder eine Annahmeschluss-Uhrzeit nennt der Auftritt **nicht**. Die einzige Mengenangabe („deutschlandweiter Abholservice … ab einer Menge von 20 Katalysatoren“) steht im **auskommentierten** Block der Ankaufseite und ist nicht sichtbar.
- Der Schließhinweis steht **nicht** bei den Zeiten: Die Kontaktseite enthält keine Ferienangabe; ihr einziger Treffer zu „geschlossen“ ist der weiterhin auskommentierte Hinweis `<!--<li>Montag &amp; Dienstag geschlossen!</li>-->` (unverändert seit 01.10.2026, deshalb keine neue Notiz).
- Der Frontmatter-Wert `opening_hours` beschreibt den **wiederkehrenden Wochenplan** und bleibt unverändert; die Ferienangabe bleibt eine **datierte Ausnahme in der Timeline**, keine wiederkehrende Stundenänderung. Aus der preislosen Zeile wird weder ein Preis noch eine Preisbestätigung oder ein Preisrückzug abgeleitet.

## 4. Kundenkontakt-Rollen: erneut geprüft, unverändert, nicht neu vermischt

| Seite | Befund heute |
| --- | --- |
| `kontakt.php` | Anschriftenblock `Schrott- & Metallhandel Döring GmbH`, `Am Trappenberg 7`, `67592 Flörsheim-Dalsheim`; Telefon `+49 (0) 62 43 - 900 204 2`, Fax `+49 (0) 62 43 - 900 204 3`, **Klartext** `info@schrott-metallhandel-doering.de`, Web `www.schrott-metallhandel-doering.de` |
| `kontakt.php` und `index.php`, Formular | der **einzige** `mailto:`-Link steht im Widerrufshinweis und führt auf `kat-guru@gmx.de` |
| `impressum.php` | `Telefon: 06243 900 204 2` / `Telefax: 06243 900 204 3` / `E-Mail: kat-guru@gmx.de`; `Umsatzsteuer-Identifikationsnummer gemäß §27 a Umsatzsteuergesetz: 44/031/3252/0`; **keine Registernummer** |
| `datenschutz.php` | nennt `kat-guru@gmx.de` |
| `index.php` | enthält **keine** `info@`-Angabe; nur den Formular-Widerrufslink |

Die Zuordnung bleibt wie im Dossier: **Kundenkontakt = Angabe der Kontaktseite** (Frontmatter `email` unverändert), die Impressumsadresse bleibt eine weitere veröffentlichte Adresse desselben Betreibers. Beide Seiten nennen denselben Betreiber und dieselbe Anschrift; das sind keine unabhängigen Bestätigungen und kein Zustelltest. Es wurde **keine** Rolle neu vermischt und nichts an Handler, Seed oder Produktion abgeleitet.

## 5. Registerabgleich: Ergänzung, keine amtliche Einsicht

- **North Data** (Abruf ca. 15:36 UTC): unverändert `Schrott- & Metallhandel Döring GmbH`, `Am Trappenberg 7, D-67592 Flörsheim-Dalsheim`, `Amtsgericht Mainz HRB 43973`; **neu gegenüber dem Spiegelbefund vom 19.12.2026**: `EUID DET2304V.HRB43973`, Gegenstand „Der Handel mit Schrott und Metall.“, sichtbare Publikationen bis 24.04.2026 (Jahresabschluss zum 31.12.2024). Ein Kontrollabruf per curl um **15:39:26 UTC** wurde mit **HTTP 429** beantwortet und wird nicht als Beleg verwendet.
- **online-handelsregister.de** (Abruf 15:39:27 UTC, HTTP 200, 471.217 Bytes, SHA-256 `8b831593545cd2de406b736f0d2a86e914d9185628654bc74ddebdcacbad0219`): „Ihr Status wird als aktiv geführt.“, „Ersteintragung 24.04.2012“, „Stammkapital 30.000,00 EUR“, „Letzte Änderung: 16.11.2016“. Die Bekanntmachung vom **07.05.2012** nennt „Gegenstand: Der Handel mit Schrott und Metall.“, Stammkapital 25.000,00 EUR und Geschäftsführer Daniel Döring (einzelvertretungsberechtigt); die Bekanntmachung vom **16.11.2016** beschreibt die Kapitalerhöhung auf 30.000,00 EUR „zum Zwecke der Ausgliederung“ des von Daniel Döring unter „Daniel Döring Handel mit Katalysatoren e.K.“ (Amtsgericht Mainz HRA 42867, Ober-Flörsheim) betriebenen Unternehmens. Die Seite weist selbst darauf hin: „Seit August 2022 werden von den Handelsregistern keine Bekanntmachungen mehr veröffentlicht.“
- **Grenzen:** Beides sind Registerauswertungen, **kein amtlicher aktueller Registerauszug**; sie belegen weder Öffnungszeiten noch Preise, Ferienbeginn oder Kontaktrollen. Das Impressum nennt weiterhin **keine** Registernummer; daraus wird keine rechtliche Bewertung abgeleitet. Keine Änderung von Name, Anschrift, Status oder Frontmatter. Persönliche Daten aus den Bekanntmachungen (z. B. Geburtsdatum) wurden **nicht** übernommen.

## 6. Geprüft und unverändert (deshalb keine weitere Dossiernotiz)

- Impressum: Betreiber, GF Daniel Döring, Kontaktblock und Umsatzsteuer-Angabe 44/031/3252/0 unverändert; keine Registernummer.
- Kontaktseite: auskommentierter Hinweis „Montag & Dienstag geschlossen!“ weiterhin nicht sichtbar.
- Keine weitere Preisseite und kein Preis-PDF: Pfadproben (ca. 15:37 UTC) `robots.txt`, `sitemap.xml`, `preise.php`, `preisliste.php`, `aktuelles.php`, `news.php`, `anfahrt.php` → **HTTP 404** (je 1.271 Bytes); `impressum.html` → **HTTP 300 Multiple Choices** mit Verweis auf `/impressum.php` (Apache MultiViews, keine eigene Inhaltsseite).
- Sechs abgerufene Seiten (`index.php`, `ankauf.php`, `kontakt.php`, `impressum.php`, `datenschutz.php`, `unternehmen.php`) enthalten **keine** numerische Auszahlungsschwelle und **keine** Sortenpreise.
- Unternehmensseite: Materialliste „Katalysatoren, PC-Platinen der Klasse 1, Kupfer / Kabel, Messing / Alu, Metall / V2A, elekt. Motoren / Zink“, „Weitere Materialien auf Anfrage“; keine Zeiten, keine Ferienangabe.

## Offene Fragen

1. **Ferienbeginn 20.11.26 vs. 20.12.26:** beide veröffentlicht, beide auf beiden Preisseiten, beide mit Ende 10.01.27. Keine unabhängige Quelle, keine Auskunft des Betreibers, keine Beobachtung der tatsächlichen Schließung. Ein Beginn wird nicht geraten; Auflösung nur durch eine spätere eindeutige Betreiberangabe.
2. **Geltungsbereich der Ferienangabe:** Der Auftritt trennt nicht zwischen Büro, Annahme und Preisliste. Ob während der Ferien Büro, Annahme oder beides ruhen, ist offen; die veröffentlichten Zeiten bleiben unverändert stehen.
3. **„Auszahlungsschwelle“:** Die Notiz vom 20.12.2026 verweist auf eine genannte Auszahlungsschwelle; auf den sechs heute abgerufenen Seiten steht **keine** numerische Schwelle. Welche Quelle gemeint war, ist offen — die bestehende Notiz wurde nicht geändert.
4. **Wiederkehrende Preise:** Ob und wann die Preisliste wieder Sortenpreise enthält, ist offen; die heutige Zeile ist keine Preisangabe.
5. **Registerstand:** Kein amtlicher aktueller Auszug. Die sichtbaren Bekanntmachungen enden 2016; der Status „aktiv“ ist die Angabe der Registeraufbereitung. Ein Abruf des amtlichen Portals `handelsregister.de` (Suchmaske) lieferte heute nur HTTP 400 ohne auswertbaren Eintrag und wurde nicht als Beleg verwendet.
6. **`description` / `## Überblick`:** weiterhin leer. Die Materialliste der Unternehmensseite wäre eine belegte Grundlage für eine spätere Kuratierung; sie wurde hier bewusst **nicht** als Frontmatter-Text übernommen (keine neue Welle, keine Marketingübernahme).

## Grenzen dieses Nachlaufs

- Nur lesende öffentliche Abrufe und lokale Markdown-Änderungen (Dossier-Timeline und diese Notiz). **Keine Produktions-, Dienst-, Credential- oder Git-Schreibzugriffe, keine Tests, Builds oder Deployments.**
- Keine Aussage über Preise, Preisrückzug, Schließung des Eintrags, Handler-, Seed- oder Rollout-Status. Der Dossierpatch beweist keinen geänderten Produktionsstand; Prüfung und Veröffentlichung bleiben beim Owner.
- Die Betreiber-Unterseiten sind **keine voneinander unabhängigen Quellen**; sie sind die eigenen Angaben desselben Auftritts.

## Quellen und Abrufzeiten

| Quelle | Abruf (23.12.2026, UTC) | Ergebnis |
| --- | --- | --- |
| <https://schrott-metallhandel-doering.de/ankauf.php> | 15:35:03 (Server-`Date`), HTTP 200, 35.250 Bytes, SHA-256 `eb033d3fa3df4995ee0be89cc9d4634d4a08b51fbcca25708912da9f9caf8ca8` | Karussell `20.11.26 -10.01.27`, Preisliste `20.12.26 - 10.01.27` / `Geschlossen`, keine Sortenpreise |
| <https://schrott-metallhandel-doering.de/> | 15:35:03, HTTP 200, 31.913 Bytes, SHA-256 `b7dcd3c94e7027956fcf4f8c104ac29315b9d42f8a90febb443112833459252c` | dieselben beiden Ferienangaben, Pane „Geschäftszeiten“ |
| <https://schrott-metallhandel-doering.de/kontakt.php> | 15:35:03, HTTP 200, 22.797 Bytes, SHA-256 `eceaf3181a232f0ae4de54243fbe319d68f877e5746852de2ea5e8a6b0f5ca09` | Anschrift, Kundenkontakt-Mail, „Büro-Zeiten“ |
| <https://schrott-metallhandel-doering.de/impressum.php> | 15:35:04, HTTP 200, 21.660 Bytes, SHA-256 `121eb40367dead62d85f4c6394aab38271c8f1d06d7675f07c8c3a7ef64dfa07` | Betreiber, Kontaktblock, keine Registernummer |
| <https://schrott-metallhandel-doering.de/datenschutz.php> | 15:35:04, HTTP 200, 28.980 Bytes, SHA-256 `400ede83f962cd1803466c7b6b640ffa7bd2e4aa687ca0b83a527d8bc526a983` | keine Zeit- oder Ferienangabe |
| <https://schrott-metallhandel-doering.de/unternehmen.php> | 15:35:04, HTTP 200, 31.081 Bytes, SHA-256 `873d51c6bc244c9c3b64a7d8614f2d59b3258c6e91ba0f2622ff4be72853c891` | Materialliste, keine Zeiten |
| <https://www.northdata.de/Schrott-%20%26%20Metallhandel%20D%C3%B6ring%20GmbH,%20Fl%C3%B6rsheim-Dalsheim/Amtsgericht%20Mainz%20HRB%2043973> | ca. 15:36 (Abrufwerkzeug); Kontrollabruf 15:39:26 → HTTP 429 | HRB 43973, EUID `DET2304V.HRB43973`, Gegenstand |
| <https://www.online-handelsregister.de/handelsregisterauszug/rp/Mainz/HRB/43973/Schrott-Metallhandel-Doering-GmbH> | 15:39:27, HTTP 200, 471.217 Bytes, SHA-256 `8b831593545cd2de406b736f0d2a86e914d9185628654bc74ddebdcacbad0219` | Status „aktiv“, Stammdaten, zwei Bekanntmachungen (2012, 2016) |
| Pfadproben (`robots.txt`, `sitemap.xml`, `preise.php`, `preisliste.php`, `aktuelles.php`, `news.php`, `anfahrt.php`, `impressum.html`) | ca. 15:37 (`impressum.html` 15:40:58) | 404 bzw. 300 ohne eigene Inhaltsseite |
| <https://www.handelsregister.de/rp_web/mask.do?Typ=n> | ca. 15:39 | HTTP 400, kein auswertbarer Eintrag; **kein** Beleg |
