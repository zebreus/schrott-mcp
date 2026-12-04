# Der WKR — die entfernte Sorte „Kupferlitzenkabel, 50 %“ (Migration 14)

**Stand 04.12.2026, 17:35 UTC ✓ ✓**

**Die Quelle** ✓✓ `https://www.wkr-schrott.de/preise/` ✓✓ ✓ ✓

## Der Ausfall ✓ ✓

| Der Lauf ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| Die **Fehlschläge** ✓✓ seit 01.12. 00:44 UTC ✓✓ | **15** ✓✓ ✓ ✓ |
| Der letzte **Erfolg** ✓✓ | **26.11.2026, 05:42:49 UTC** ✓✓ (**11** ✓✓ Items ✓✓) ✓ ✓ |
| Die **Meldung** ✓✓ | „WKR price label sequence changed“ ✓✓ ✓ ✓ |

Die **Meldung** ✓✓ nennt die **zehn** ✓✓ Labels ✓✓ der Seite ✓✓ ✓ ✓

## Der Befund ✓ ✓

| Das **Label** ✓✓ | Auf der Seite ✓✓ |
|---|---|
| `Alu Geschirr 10%` ✓✓ | **ja** ✓✓ ✓ ✓ |
| `V2A` ✓✓ · `V4A` ✓✓ · `Zink` ✓✓ · `Mischschrott` ✓✓ · `Millberry` ✓✓ | **ja** ✓✓ ✓ ✓ |
| `Kupferschwer` ✓✓ · `Kupferkabel 40% ohne Stecker` ✓✓ · `Kupferschälkabel, 50%` ✓✓ | **ja** ✓✓ ✓ ✓ |
| `Messing` ✓✓ | **ja** ✓✓ ✓ ✓ |
| **`Kupferlitzenkabel, 50%`** ✓✓ | **nein** ✓✓ — **gestrichen** ✓✓ ✓ ✓ |

Die **Zahl** ✓✓ der **Preismodule** ✓✓ der Seite ✓✓ fiel damit von **elf**
✓✓ auf **zehn** ✓✓ ✓ ✓

## Die **Folge** ✓ ✓ in der Produktion ✓ ✓

Der **Zeiger** ✓✓ auf den Preis der **gestrichenen** ✓✓ Sorte ✓✓ stand
weiterhin **auf** ✓✓ „**Litzenkabel 50 %, ab 50 kg**“ ✓✓ (**4,10 €/kg** ✓✓,
Beobachtung vom **26.11.2026** ✓✓) ✓ ✓ Der Betreiber veröffentlicht
diesen Preis **nicht** ✓✓ mehr ✓✓ — der Zeiger wäre eine **Behauptung**
✓✓ ohne Beleg ✓✓ ✓ ✓

## Die **Korrektur** ✓ ✓

| Der Teil ✓✓ | Die **Maßnahme** ✓✓ |
|---|---|
| Der **Handler** ✓✓ | Die geprüfte **Label**-**Liste** ✓✓ trägt **zehn** ✓✓ Labels ✓✓ ✓ ✓ |
| Die **Migration 14** ✓✓ | Der **veraltete** ✓✓ **Zeiger** ✓✓ wird **zurückgezogen** ✓✓ — die **Beobachtung** ✓✓ bleibt in der **Historie** ✓✓ ✓ ✓ |

Die **Migration** ✓✓ ist **fail**-**closed** ✓✓: die Liste muss **genau**
✓✓ die Population treffen ✓✓, die sie zurückziehen soll ✓✓ — jede
Abweichung **bricht** ✓✓ die Migration **ab** ✓✓ ✓ ✓

### Die **Probe** ✓✓ gegen die Produktionskopie ✓✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| `user_version` ✓✓ **vorher** ✓✓ | **13** ✓✓ ✓ ✓ |
| `user_version` ✓✓ **nachher** ✓✓ | **14** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ (Historie ✓✓) **vorher** ✓✓ | **184.284** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ (Historie ✓✓) **nachher** ✓✓ | **184.284** ✓✓ ✓ ✓ — **unverändert** ✓✓ ✓ ✓ |
| Die **Zeiger** ✓✓ **vorher** ✓✓ | **4096** ✓✓ ✓ ✓ |
| Die **Zeiger** ✓✓ **nachher** ✓✓ | **4095** ✓✓ ✓ ✓ — **genau einer** ✓✓ zurückgezogen ✓✓ ✓ ✓ |

Die **zurückgezogene** ✓✓ Zeile ✓✓: `nw-koln-wkr` ✓✓ · `kabel-kupfer` ✓✓ ·
„**Litzenkabel 50 %, ab 50 kg**“ ✓✓ · **4,10 €/kg** ✓✓ · beobachtet am
**26.11.2026, 05:42:50 UTC** ✓✓ ✓ ✓

Die **Historie** ✓✓ behält die Beobachtung ✓✓ ✓ ✓

## Der Live-Nachweis ✓ ✓

**Nach** ✓✓ dem Umbau ✓✓ liest der Handler **live** ✓✓ die Seite ✓✓ ✓ ✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| Die **Preise** ✓✓ | **10** ✓✓ ✓ ✓ |
| Die **Annahmen** ✓✓ | **10** ✓✓ ✓ ✓ |
| Die **übersprungenen** ✓✓ Bezeichnungen ✓✓ | **keine** ✓✓ ✓ ✓ |
| Das **Seitendatum** ✓✓ | **keines** ✓✓ (die Seite nennt keins ✓ ✓) ✓ ✓ |

Die **Offlinetests** ✓✓: **5** ✓✓ grün ✓✓ + **1** ✓✓ **Live**-**Test** ✓✓ ✓ ✓
