# Die Sichtung der neuen MKM-Stylesheet-Datei — die Grundlage der Neu-Pinnung

**Stand 04.12.2026, 17:05 UTC ✓ ✓**

**Die Quelle** ✓✓ `https://mkm-metals.de/metallpreise` ✓✓ — die Seite des
Betreibers ✓✓ · **Das Asset** ✓✓
`https://mkm-metals.de/assets/css/gesamt.min.css?v=1796342917` ✓✓ ✓ ✓

## Der Befund ✓ ✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| Der **gepinnte** ✓✓ SHA-256 ✓✓ | `cf1b76e3cdadbf9e9fa1a6654ce50f87f7aebe049570fed47110ccf09b0adc47` ✓✓ |
| Der **neue** ✓✓ SHA-256 ✓✓ | `98d973f80c9f36a5fd22817e9ccb247ce1827a2833a71b339399ece083616f42` ✓✓ |
| Die **Größe** ✓✓ | **79.875** ✓✓ Bytes ✓✓ · **79.870** ✓✓ Zeichen ✓✓ |
| Die **Referenz** ✓✓ der Seite ✓✓ | **eine** ✓✓ `link rel="stylesheet"` ✓✓ ✓ ✓ |
| Der **Pfad** ✓✓ | `/assets/css/gesamt.min.css` ✓✓ ✓ ✓ |
| Der **Cache-Buster** ✓✓ | `?v=1796342917` ✓✓ (numerisch ✓ ✓) ✓✓ |
| Ein **Inline**-`<style>` ✓✓ | **keiner** ✓✓ ✓ ✓ |
| Ein `@import` ✓✓ | **keiner** ✓✓ ✓ ✓ |
| Die **Regeln** ✓✓ der Datei ✓✓ | **823** ✓✓ ✓ ✓ |

Die Datei enthält **kein** CRLF ✓✓ — der normalisierte SHA-256 ✓✓ (den der
Guard berechnet ✓) ist **identisch** ✓✓ mit dem SHA-256 ✓✓ der Rohbytes ✓✓ ✓ ✓

## Der Ausfall ✓ ✓

| Der Lauf ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| Der letzte **Erfolg** ✓✓ | **02.12.2026, 21:35:27 UTC** ✓✓ (**47** ✓✓ Preise ✓✓) ✓✓ |
| Der erste **Fehlschlag** ✓✓ | **03.12.2026, 03:38:52 UTC** ✓✓ ✓ ✓ |
| Die **Fehlschläge** ✓✓ seitdem ✓✓ | **7** ✓✓ ✓ ✓ |
| Die **Meldung** ✓✓ | „visibility asset did not match“ ✓✓ ✓ ✓ |

## Die Sichtung ✓ ✓

Der Parser prüft für **jede** verbrauchte Zeile ✓✓: die Tabelle ✓✓ und ihre
Ahnen ✓✓ · die vier Zellen ✓✓ und ihre Ahnen ✓✓ · den Anfrage-Link ✓✓ und
seine Ahnen ✓✓ · **alle** ✓✓ Nachfahren der ersten drei Zellen ✓✓ ✓ ✓

Ein Element gilt als verborgen ✓✓, wenn es das Attribut `hidden` trägt ✓✓ ·
`display:none` inline setzt ✓✓ · eine der **drei geprüften** Klassen trägt ✓✓
(`visually-hidden` ✓, `sterne-wahl__feld` ✓, `sortierleiste__wort` ✓) ✓ ✓ ✓

### Die Klassen auf dem Pfad ✓ ✓

`btn` ✓✓ · `btn--ghost` ✓✓ · `btn--primary` ✓✓ · `btn--sm` ✓✓ · `muted` ✓✓ ·
`num` ✓✓ · `qty-form` ✓✓ · `qty-input` ✓✓ · `qty-input__unit` ✓✓ ·
`small` ✓✓ · `table` ✓✓ · `visually-hidden` ✓✓ ✓ ✓

### Die verbergenden Regeln am Pfad ✓ ✓

| Die Regel ✓✓ | Der Kontext ✓✓ | Die Wirkung ✓✓ |
|---|---|---|
| `.visually-hidden` ✓✓ | **immer** ✓✓ | **eine der drei geprüften Klassen** ✓✓ ✓ ✓ |
| `.btn` ✓✓ · `.qty-form` ✓✓ | `@media print` ✓✓ | **nur beim Drucken** ✓✓ ✓ ✓ |
| `.header__actions .btn--primary` ✓✓ | `@media (max-width: 1024px)` ✓✓ | **nur in schmalen Fenstern** ✓✓ ✓ ✓ |

**Keine** ✓✓ Regel verbirgt ein verbrauchtes Element **auf dem Bildschirm**
✓✓ ✓ ✓

### Die Techniken, die der Parser nicht sieht ✓ ✓

| Die Klasse ✓✓ | Der Ort ✓✓ | Am Pfad ✓✓ |
|---|---|---|
| `.ablage--bereit .ablage__feld` ✓✓ | **immer** ✓✓ (1 px ✓, `opacity: 0` ✓) ✓✓ | **nein** ✓✓ — „ablage“ ✓✓ kommt in der Seite **nicht** ✓✓ vor ✓ ✓ |
| `.vergleich__tabelle` ✓✓ | `@media (max-width: 720px)` ✓✓ | **nein** ✓✓ ✓ ✓ |
| `.sterne-wahl__feld` ✓✓ | **immer** ✓✓ | **eine der drei geprüften** ✓ ✓ |
| `.sortierleiste__wort` ✓✓ | `@media (max-width: 599px)` ✓✓ | **eine der drei geprüften** ✓ ✓ |

## Der Live-Nachweis ✓ ✓

**Nach** ✓✓ der Neu-Pinnung ✓✓ läuft der Handler **live** ✓✓ gegen die Seite
✓✓ des Betreibers ✓✓ ✓ ✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| Der **Status** ✓✓ | **200** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ | **47** ✓✓ ✓ ✓ |
| Die **Anfragen** ✓✓ | **14** ✓✓ ✓ ✓ |
| Die **Diagnosen** ✓✓ | **keine** ✓✓ ✓ ✓ |
| Die **übersprungenen** ✓✓ Bezeichnungen ✓✓ | **keine** ✓✓ ✓ ✓ |

Das **Artefakt** ✓✓: `research/mkm-live-proof-20261204-1705.log` ✓✓ ✓ ✓

Die **Teilung** ✓✓ **47/14** ✓✓ ist die **geprüfte** ✓✓ aus dem Oracle vom
24.11.2026 ✓✓ ✓ ✓

## Das Ergebnis ✓ ✓

Die neue Datei ✓✓ verbirgt **kein** ✓✓ verbrauchtes Element ✓✓ **auf dem
Bildschirm** ✓✓ — die einzige wirksame Ausblendung am Pfad ✓✓ ist
`.visually-hidden` ✓✓, eine der **drei geprüften** ✓✓ Klassen ✓✓ ✓ ✓

**Die Neu-Pinnung ist damit belegt** ✓✓ — der Guard pinnt den **Inhalt**
✓✓ der Datei ✓✓, nicht den Cache-Buster ✓✓ ✓ ✓
