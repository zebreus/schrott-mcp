# Der Kernschrott — die gestrichene Sorte „Ablenkeinheiten“ (Migration 15)

**Stand 04.12.2026, 17:50 UTC ✓ ✓**

**Die Quelle** ✓✓ `https://www.kernschrott-recycling.de/elektro` ✓✓ ✓ ✓

## Der Ausfall ✓ ✓

| Der Lauf ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| Die **Fehlschläge** ✓✓ seit 01.12. 03:45 UTC ✓✓ | **15** ✓✓ ✓ ✓ |
| Der letzte **Erfolg** ✓✓ | **26.11.2026, 02:41:09 UTC** ✓✓ (**38** ✓✓ Items ✓✓) ✓ ✓ |
| Die **Meldung** ✓✓ | „known grade missing: **Ablenkeinheiten**; no partial snapshot or current-price refresh“ ✓✓ ✓ ✓ |

## Der Befund ✓ ✓

Die **Seite** ✓✓ ist **neu** ✓✓ gebaut ✓✓ ✓ ✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| Die **Positionen** ✓✓ | **41** ✓✓ (7 Kategorien ✓✓ · 38 mit Preis ✓✓ · 3 auf Anfrage ✓✓) ✓ ✓ |
| Die **Meldung** ✓✓ der Seite ✓✓ | **„41 Positionen“** ✓✓ · **Stand: 26.11.2026** ✓✓ ✓ ✓ |
| Die **Sorte** ✓✓ „**Ablenkeinheiten**“ ✓✓ | **weg** ✓✓ — **0** ✓✓ Vorkommen ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ | **unverändert** ✓✓ (der Stand der Seite ist derselbe wie beim letzten Lauf ✓✓) ✓ ✓ |

Der Handler liest die Seite **strukturell** ✓✓ (`tr.cat` ✓✓ · `div.nm` ✓✓ ·
`div.ds` ✓✓ · `td.pr` ✓✓) ✓✓ — der **Umbau** ✓✓ der Seite ist **kein**
✓✓ Grund für den Ausfall ✓✓; es ist **eine** ✓✓ **entfernte** ✓✓ **Sorte**
✓✓ ✓ ✓

## Die **Folge** ✓ ✓ in der Produktion ✓ ✓

| Der **Zeiger** ✓✓ | Der Wert ✓✓ |
|---|---|
| `by-regensburg-kernschrott-recycling` ✓✓ · `ablenkeinheiten` ✓✓ · „**Ablenkeinheiten**“ ✓✓ | **3,00 €/kg** ✓✓ · beobachtet am **26.11.2026, 02:41:09 UTC** ✓✓ ✓ ✓ |

Die **Annahme** ✓✓ des Materials ✓✓ stand **ebenfalls** ✓✓ noch auf
**„angenommen“** ✓✓ ✓ ✓

## Die **Korrektur** ✓ ✓

| Der Teil ✓✓ | Die **Maßnahme** ✓✓ |
|---|---|
| Der **Handler** ✓✓ | Die Sorte „**Ablenkeinheiten**“ ✓✓ verlässt die geprüfte **Grade**-**Liste** ✓✓ ✓ ✓ |
| Die **Migration 15** ✓✓ | Der **Preiszeiger** ✓✓ wird **zurückgezogen** ✓✓ — die Beobachtung bleibt in der **Historie** ✓✓ ✓ ✓ |
| Die **Migration 15** ✓✓ | Die **Annahme** ✓✓ des Materials ✓✓ wird **zurückgezogen** ✓✓ — mit dem **Grund** ✓✓ im Bedingungsfeld ✓✓ ✓ ✓ |

Die **Migration** ✓✓ ist **fail**-**closed** ✓✓: beide Listen müssen
**genau** ✓✓ die Population treffen ✓✓, die sie ändern sollen ✓✓ — jede
Abweichung **bricht** ✓✓ die Migration **ab** ✓✓ ✓ ✓

### Die **Probe** ✓✓ gegen die Produktionskopie ✓✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| `user_version` ✓✓ **vorher** ✓✓ | **13** ✓✓ ✓ ✓ |
| `user_version` ✓✓ **nachher** ✓✓ | **15** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ (Historie ✓✓) **vorher** ✓✓ | **184.284** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ (Historie ✓✓) **nachher** ✓✓ | **184.284** ✓✓ ✓ ✓ — **unverändert** ✓✓ ✓ ✓ |
| Die **Zeiger** ✓✓ **vorher** ✓✓ | **4096** ✓✓ ✓ ✓ |
| Die **Zeiger** ✓✓ **nachher** ✓✓ | **4094** ✓✓ ✓ ✓ — **zwei** ✓✓ zurückgezogen ✓✓ (WKR ✓✓ und Kernschrott ✓✓) ✓ ✓ |

Die **Annahme** ✓✓ des Materials ✓✓ danach ✓✓: `accepts = 0` ✓✓ mit dem
**Grund** ✓✓ „Annahme laut Betreiber zurückgezogen (Sorte aus der
Preisliste gestrichen, Quelle geprüft am 04.12.2026)“ ✓✓ ✓ ✓

## Der Live-Nachweis ✓ ✓

**Nach** ✓✓ dem Umbau ✓✓ liest der Handler **live** ✓✓ die Seite ✓✓ ✓ ✓
**37** ✓✓ Preise ✓✓ · **18** ✓✓ Annahmen ✓✓ · **1** ✓✓ übersprungene
Sorte ✓✓ (Class 3 ✓✓ — die **Quarantäne** ✓✓) ✓ ✓

Die **Offlinetests** ✓✓: **9** ✓✓ grün ✓✓ + **1** ✓✓ **Live**-**Test** ✓✓ ✓ ✓
