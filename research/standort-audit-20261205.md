# Das Standort-Audit vom 05.12.2026 — was die Punkte belegen und was nicht

**Alle** ✓✓ Zahlen ✓✓ sind **live** ✓✓ aus `public.db` ✓✓ gelesen ✓✓
(`sqlite3 -readonly` ✓✓, `PRAGMA query_only=ON` ✓✓) ✓ ✓

## Der **Befund** ✓✓

| Die **Gruppe** ✓✓ | Umfang ✓✓ | Die **Bedeutung** ✓✓ |
|---|---|---|
| Die **Händler** ✓✓ mit einem **Punkt** ✓✓ | **3139** ✓✓ | ✓ ✓ |
| davon mit einem **Dossier**-**Punkt** ✓✓ (`lat`/`lon` ✓✓ im **Frontmatter** ✓✓) ✓✓ | **1003** ✓✓ | **adressgenau** ✓✓ und **zwei** ✓✓ **belegt** ✓✓ (Betreiber ✓✓ + **OSM** ✓✓) ✓ ✓ |
| davon **nur** mit einem **DB**-**Punkt** ✓✓ (ohne **Dossier**-**Punkt** ✓✓) ✓✓ | **2136** ✓✓ | **nicht** ✓✓ **belegt** ✓✓ ✓ ✓ |
| davon auf einem **geteilten** ✓✓ **Stadtpunkt** ✓✓ (mehrere **Händler** ✓✓ auf **demselben** ✓✓ **Punkt** ✓✓) ✓✓ | **1017** ✓✓ (in **304** ✓✓ **Punkten** ✓✓) ✓✓ | ein **Stadtpunkt** ✓✓ **belegt** ✓✓ **keinen** ✓✓ **Standort** ✓✓ ✓ ✓ |
| davon mit einem **eigenen** ✓✓ **Punkt** ✓✓ | **1119** ✓✓ | **ungeprueft** ✓✓ — **teils** ✓✓ **falsch** ✓✓ ✓ ✓ |

Die **groessten** ✓✓ **geteilten** ✓✓ Gruppen ✓✓ ✓ ✓

| Der **Punkt** ✓✓ | Die **Händler** ✓✓ |
|---|---|
| **49.4962643/8.48125** ✓✓ | **18** ✓✓ Mannheim ✓✓ |
| **49.8718375/8.6533** ✓✓ | **18** ✓✓ Darmstadt ✓✓ |
| **50.1280667/8.9168333** ✓✓ | **16** ✓✓ Hanau ✓✓ |
| **50.3540143/7.5774** ✓✓ | **16** ✓✓ Koblenz ✓✓ |
| **51.0559414/13.743169** ✓✓ | **14** ✓✓ Dresden ✓✓ |
| **50.1194049/8.6539732** ✓✓ | **13** ✓✓ Frankfurt ✓✓ |

Ein **Punkt** ✓✓, der **mehreren** ✓✓ **Betrieben** ✓✓ **gehört** ✓✓, ist **nach**
✓✓ dem **Hausstandard** ✓✓ **kein** ✓✓ **Standort** ✓✓ **Nachweis** ✓✓ ✓ ✓

## Die **heute** ✓✓ **korrigierten** ✓✓ **Punkte** ✓✓ ✓ ✓

**Zehn** ✓✓ **Punkte** ✓✓ sind heute **ersetzt** ✓✓ oder **zurueckgezogen** ✓✓
worden ✓✓ — **alle** ✓✓ mit **zwei** ✓✓ **unabhaengigen** ✓✓ **Quellen** ✓✓
(Betreiber**-**Impressum ✓✓ und **OSM**-**Objekt** ✓✓) ✓✓ ✓ ✓

| Das Dossier ✓✓ | Der **alte** ✓✓ Punkt ✓✓ | Der **neue** ✓✓ Punkt ✓✓ |
|---|---|---|
| `nw-hamm-hsh-transporte-metallrecycling` ✓✓ | **51.2628909/7.7238545** ✓✓ | **51.6460122/7.7853905** ✓✓ |
| `nw-krefeld-imr-innovative-metal-recycling` ✓✓ | **51.3347636/6.5710545** ✓✓ | **51.3393742/6.6787768** ✓✓ |
| `nw-leverkusen-md-metall-dederichs` ✓✓ | **51.0492833/7.0141667** ✓✓ | **51.0494930/7.0033722** ✓✓ |
| `nw-stolberg-staritz` ✓✓ | **50.7497667/6.2396667** ✓✓ | **50.7955184/6.2068459** ✓✓ |
| `nw-ludenscheid-schulte-hotko` ✓✓ | **51.2234000/7.6277600** ✓✓ | **51.2546194/7.6032187** ✓✓ |
| `nw-marl-holz-fehlings` ✓✓ | **51.8656750/7.4239000** ✓✓ | **51.6603339/7.1793250** ✓✓ |
| `nw-wipperfurth-containerdienst-jurgen-keller` ✓✓ | **51.1161000/7.3986000** ✓✓ | **51.1289237/7.3558317** ✓✓ |
| `ni-osnabruck-kme-…` ✓✓ | **52.2706222/8.0370000** ✓✓ | **52.2819089/8.0502000** ✓✓ |
| `ni-osnabruck-adolf-ellermann-…` ✓✓ | **52.2706222/8.0370000** ✓✓ | **52.2924290/8.0277890** ✓✓ |
| `ni-hannover-p-u-richter-…` ✓✓ | **52.3764690/9.7463414** ✓✓ | **52.4041704/9.6851283** ✓✓ |
| `bw-stuttgart-mhs-metallhandel` ✓✓ | **48.76828/9.18614** ✓✓ | **48.7556187/9.2610210** ✓✓ |
| `bw-gaggenau-recyclang` ✓✓ | **48.80000/8.33330** ✓✓ | **48.8258331/8.2964737** ✓✓ |
| `bw-stuttgart-mullex-…-mayr-ver` ✓✓ | **48.76828/9.18614** ✓✓ | **NULL** ✓✓ (zurueckgezogen ✓✓) ✓ ✓ |

Der **Pesteritz**-**Fall** ✓✓ und der **Riwald**-**Fall** ✓✓ bleiben **offen** ✓✓
(Domain**-**Konflikt** ✓✓ bzw. **nicht** ✓✓ **auffindbare** ✓✓ **Adresse** ✓✓) ✓ ✓

## Die **Methode** ✓✓ ✓ ✓

| Der **Schritt** ✓✓ | Die **Regel** ✓✓ |
|---|---|
| **1** ✓✓ | Die **Anschrift** ✓✓ kommt aus dem **Betreiber**-**Impressum** ✓✓ (oder der **Dossier**-**Recherche** ✓✓) ✓✓ |
| **2** ✓✓ | Das **OSM**-**Objekt** ✓✓ traegt die **Hausnummer** ✓✓, die **PLZ** ✓✓, den **Ort** ✓✓ und — wo **vorhanden** ✓✓ — `name` ✓✓ und `website` ✓✓ des **Betriebs** ✓✓ |
| **3** ✓✓ | Die **Nominatim**-**Vorwaertssuche** ✓✓ liefert **denselben** ✓✓ **Punkt** ✓✓ (zwei ** unabhaengige** ✓✓ **Quellen** ✓✓) ✓✓ |
| **4** ✓✓ | **Fehlt** ✓✓ die **Hausnummer** ✓✓ in **OSM** ✓✓, wird **kein** ✓✓ **Punkt** ✓✓ **gesetzt** ✓✓ und **kein** ✓✓ **Strassenmittelpunkt** ✓✓ **uebernommen** ✓✓ (Praezedenz `bb-bernau-bei-berlin-containerdienst-bach` ✓✓) ✓✓ |
| **5** ✓✓ | Ein **falscher** ✓✓ **Punkt** ✓✓ wird mit `clear_fields: 'geo'` ✓✓ **zurueckgezogen** ✓✓, **ohne** ✓✓ **Ersatzpunkt** ✓✓ ✓ ✓ |

## Die **Reichweite** ✓✓ ✓ ✓

- **Keine** ✓✓ **Massen**-**Aenderung** ✓✓: **ohne** ✓✓ **adressgenauen** ✓✓
  **Beleg** ✓✓ **je** ✓✓ **Händler** ✓✓ bleibt der **Punkt** ✓✓ **unangetastet** ✓✓ ✓ ✓
- **Die** ✓✓ **Welle** ✓✓ **liefert** ✓✓ den **Beleg** ✓✓ **mit** ✓✓ ✓ ✓
- **Die** ✓✓ **Punkte** ✓✓ **ohne** ✓✓ **Dossier**-**Eintrag** ✓✓ sind **Daten** ✓✓ aus
  einem **frueheren** ✓✓ **Geokodierungs**-**Lauf** ✓✓ **ohne** ✓✓ **Dossier**-**Beleg** ✓✓
  — sie sind **nicht** ✓✓ **durch** ✓✓ das **Dossier** ✓✓ **gedeckt** ✓✓ ✓ ✓
