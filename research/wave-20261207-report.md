# Recherchewelle 2026-12-07 — Hessen — 31 Dossiers

## Umfang und Ergebnis

Der vorgegebene Produktionspool umfasste 1.662 Händler ohne Website oder Straße. Nach Ausschluss der Dossiers aus dem vorherigen Release-Scope und den dokumentierten letzten Wellen blieben **31** unberührte Kandidaten übrig; alle 31 waren aus Hessen. Entsprechend der Regel gegen Dubletten und der bundesland-disjunkten Aufteilung wurde die Welle auf einen Shard mit 31 Dossiers reduziert, statt 60 Dossiers mit Überschneidungen oder mehrere Shards desselben Bundeslands zu ziehen. Die Auswahl ist in [`wave-20261207-scope.json`](wave-20261207-scope.json) dokumentiert.

Die Dossiers wurden von ihrer vorhandenen Timeline ausgehend geprüft. Drei erhielten eine datierte Ergänzung; bei den übrigen 28 ergab sich kein ausreichend neuer Beleg. Historische Timeline-Notizen und Frontmatter blieben unverändert. Es wurden keine Produktionsdaten gelesen oder geändert.

## Wesentliche Befunde

- **Götz Joachim, Pfungstadt:** Die Betreiberwebsite RecyclingFix bestätigt Joachim Götz und Eschollbrücker Straße 102 als Betreiber-/Adressbezug für den Containerdienst. Sie bewirbt Container von 5/7/10 m³ und 14 mietfreie Tage, danach 3 €/Tag zzgl. MwSt. Das sind Container-Mietkonditionen, keine Schrott-Ankaufpreise. Die Website belegt weder Schrottankauf noch öffentliche Selbstanlieferung; keine Adresse oder Koordinate für eine Schrottannahmestelle ergänzt.
- **GÜN, Homberg:** Die Betreiberwebsite bestätigt Homberg (Efze) als Serviceort für Pannenhilfe, Abschleppen und Bergen; das Impressum nennt Altes Feld 1, 34593 Knüllwald. Verzeichnisse führen Ludwig-Erhard-Straße 5 bzw. 5a in Homberg, ohne Betreiberbestätigung. Die Anschrift bleibt ein widersprüchlicher Kandidat; kein Nachweis für Metall-/Fahrzeugankauf oder Annahmestelle.
- **TM Metallhandel Company, Offenbach:** Das aktualisierte 11880-Profil führt Werkzeughandel, Großhandel und Maschinen, aber keinen Schrotthandel oder Ankauf. Die Angabe Sprendlinger Landstraße 115 bleibt ein Aggregator-Beleg und widerspricht den bestehenden Gegenbelegen, die dort AZB Autoteile GmbH verorten. Keine Adresse oder Kontaktdaten übernommen; kein Merge abgeleitet.

## Angebote und Geokodierung

Es wurden keine Schrott-Ankaufskurse und keine Material-Verkaufspreise belegt. Containermiete bei RecyclingFix wurde als Gebühr getrennt erfasst; sie ist kein Schrotttarif. Keine Koordinaten gesetzt oder geändert. Die Kandidaten Ludwig-Erhard-Straße 5/5a in Homberg sind nicht als Betriebs- oder Annahmestelle bestätigt; die widersprüchliche TM-Adresse bleibt ungeklärt.

## Geänderte Dossiers

- `dossiers/he/he-pfungstadt-64319-gotz-joachim.md`
- `dossiers/he/he-offenbach-63069-tm-metallhandel-company.md`
- `dossiers/he/he-homberg-34576-gun.md`

Owner-Nachprüfung: Betreiberseiten RecyclingFix und GÜN sowie das aktuelle 11880- und Gelbe-Seiten-Profil wurden direkt abgerufen. Die Quellen stützen die vorsichtige Abgrenzung von Betreiberidentität, Angebot, Gebühren und Kundenannahme; keine Frontmatter- oder Koordinatenänderung ist freigegeben.

## Owner-Gates

Für den Release-Scope seit `08afa877` bestanden `check_note_order.py`, `check_pre_wave_notes.py`, `wave_gate.py`, `check_cert_balance.py` und `check_address_claims.py`; `git diff --check` war ebenfalls sauber. `/root/.cargo/bin/cargo test -p schrott-mcp-ingestion seed` bestand mit **15 Tests, 0 Fehlern** (bestehende Rust-Warnungen). Keine Produktionsänderung und kein Deployment.
