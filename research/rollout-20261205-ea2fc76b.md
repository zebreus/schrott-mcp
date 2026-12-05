# Rollout 05.12.2026 — Kandidat `ea2fc76b` (die vierte Preiswelle und die AUDUNA-Korrektur)

**Kandidat:** `ea2fc76be6389b0640b80a76574f04c3e6598163`
**Tree:** `4ddbafecfa9217417e076f2d50b67eedbb39bba7`
**Basis:** `c26551bb` (die Welle), `3eec349f` (die AUDUNA-Korrektur) und `1a5f5e87` (der Hartmetall-Handler)
**Rollout:** **05.12.2026 15:38:37 UTC**
**Backup:** `/root/Documents/schrott-mcp-rollout-backups/rollout-ea2fc76b-20261205T153837Z`

| Feld | Wert |
|---|---|
| `release_source_commit` | `ea2fc76be6389b0640b80a76574f04c3e6598163` ✓ ✓ |
| `release_source_tree` | `4ddbafecfa9217417e076f2d50b67eedbb39bba7` ✓ ✓ |
| Workspace-Tests | **13** Suiten · grün · **0** rot ✓ ✓ |
| `production_write` | **False** ✓ ✓ |
| Der **Scheduler**-**Lauf** ✓✓ nach dem Neustart ✓✓ | **2026-12-05T15:38:54** ✓✓ · `ok` ✓✓ ✓ ✓ |
| Die **Zielzeilen** ✓✓ | **61** ✓✓ |
| Die **geänderten** ✓✓ Dossiers ✓✓ | **61** ✓✓ ✓ ✓ |
| Die **Zählwerte** ✓✓ | traders **3945** ✓ · current_prices **4196 → 4194** ✓ · `user_version` **18 → 19** ✓ ✓ |

## Was ausgerollt wurde ✓ ✓

| Der Teil ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| Die **vierte** ✓✓ **Preiswelle** ✓✓ | **60** ✓✓ Dossiers ✓✓ mit **je** ✓✓ einer datierten **Sektion** ✓✓ und **92** ✓✓ Notizen ✓✓ ✓ ✓ |
| Die **Migration 19** ✓✓ | zieht **genau** ✓✓ die **zwei** ✓✓ **falschen** ✓✓ **Zeiger** ✓✓ des **AUDUNA**-**Handlers** ✓✓ (current_prices **4196 → 4194** ✓✓, die **Historie** ✓✓ bleibt **unveraendert** ✓✓) ✓ ✓ |

## Die **Migration 19** ✓✓ ✓ ✓

Der **erste** ✓✓ **Produktionslauf** ✓✓ des **AUDUNA**-**Handlers** ✓✓
(**15.12.2026 15:05:57 UTC** ✓✓) hat die **beiden** ✓✓ **Eisen**-**Klassen** ✓✓
**unter** ✓✓ einer **Tonne** ✓✓ **ohne** ✓✓ **Umrechnung** ✓✓ geschrieben ✓✓:
**0,08** ✓✓ und **0,06 EUR/t** ✓✓ statt **80,00** ✓✓ und **60,00 EUR/t** ✓✓ ✓ ✓
Die **Migration** ✓✓ ist **fail**-**closed** ✓✓ (die **Population** ✓✓ muss
**genau** ✓✓ treffen ✓✓) ✓✓ und die **Probe** ✓✓ gegen die **Kopie** ✓✓ der
**Produktionsdatenbank** ✓✓ hat **genau** ✓✓ **zwei** ✓✓ **Zeiger** ✓✓
zurueckgezogen ✓✓ ✓ ✓ Der **Handler** ✓✓ ist **korrigiert** ✓✓ (die
**Einheit** ✓✓ der **Preisliste** ✓✓ und die **Katalogeinheit** ✓✓ laufen ✓✓
**getrennt** ✓✓) ✓✓ und **schreibt** ✓✓ die **korrigierten** ✓✓ **Preise** ✓✓
beim **naechsten** ✓✓ **Lauf** ✓✓ (~**21:05 UTC** ✓✓) ✓✓ ✓ ✓

## Die Nachprüfungen ✓ ✓

| Der Verifier ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| `verify-wave-e-postrollout-ea2fc76b.py` ✓✓ | **grün** ✓✓ ✓ ✓ |
| `verify-release-delta-ea2fc76b.py` ✓✓ | **grün** ✓✓ ✓ ✓ |

Die **sechs** ✓✓ **Wellen**-**Gates** ✓✓ **grün** ✓✓ ✓ ✓
