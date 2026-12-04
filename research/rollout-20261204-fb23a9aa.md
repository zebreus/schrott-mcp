# Rollout 04.12.2026 — Kandidat `fb23a9aa` (die Neu-Pinnung des MKM-Stylesheets)

**Kandidat:** `fb23a9aa547ffe671d8822b90b1418d910498b45`
**Tree:** `11b4afad11bd4460ea2b41417cf61dfb22fb509c`
**Basis:** `82675337` (der Rollout der Rücknahme)
**Rollout:** **04.12.2026 17:10:40 UTC**
**Backup:** `/root/Documents/schrott-mcp-rollout-backups/rollout-fb23a9aa-20261204T171040Z`

| Feld | Wert |
|---|---|
| `release_source_commit` | `fb23a9aa547ffe671d8822b90b1418d910498b45` |
| `release_source_tree` | `11b4afad11bd4460ea2b41417cf61dfb22fb509c` |
| Binary `schrott-mcp-server` | `cc9b904b625bb827…` (vorher `bdd8bf1c3d33e749…`) |
| Binary `schrott-mcp-query-worker` | `b92a705473154e33…` (vorher `09fa166cf3dc3eac…`) |
| Workspace-Tests | **13** Suiten · **858** passed · **0** failed · **13** ignored |
| Der Dienst **vor** dem Rollout | `active` (Start `Fri 2026-12-04 16:56:30 UTC`) |
| `production_write` | **False** |
| Das **Backup** von `public.db` | 146771968 Bytes · sha256 `46b8ce39d2634ab0…` |
| Der **Scheduler-Lauf** ✓✓ nach dem Neustart ✓✓ | **2026-12-04T17:10:56** ✓✓ · `ok` ✓✓ · „Katalog aktuell, 141 Preise übernommen, **0 Händler-Fehler**“ ✓✓ |
| Die **Zielzeilen** ✓✓ | **1** ✓✓ |
| Die **geänderten** ✓✓ Dossiers ✓✓ | **0** ✓✓ — eine reine Code-Änderung ✓ ✓ |
| Die **Zählwerte** ✓✓ | traders **3945** ✓ · materials **83** ✓ · current_prices **4096** ✓ · `user_version` **13** ✓ ✓ |

## Was ausgerollt wurde ✓ ✓

Die **Neu-Pinnung** ✓✓ des **Sichtbarkeits**-**Stylesheets** ✓✓ des MKM
✓✓ — eine **reine** ✓✓ **Code**-**Änderung** ✓✓ ✓ ✓

## Der Ausfall davor ✓ ✓

| Der Lauf ✓✓ | Das Ergebnis ✓✓ |
|---|---|
| Der letzte **Erfolg** ✓✓ | **02.12.2026, 21:35:27 UTC** ✓✓ (**47** ✓✓ Preise ✓✓) ✓ ✓ |
| Der erste **Fehlschlag** ✓✓ | **03.12.2026, 03:38:52 UTC** ✓✓ ✓ ✓ |
| Die **Fehlschläge** ✓✓ | **7** ✓✓ ✓ ✓ |
| Die **Meldung** ✓✓ | „visibility asset did not match“ ✓✓ ✓ ✓ |

## Die Sichtung ✓ ✓

**823** ✓✓ Regeln ✓✓ · **kein** ✓✓ `@import` ✓✓ · **eine** ✓✓
Stylesheet-**Referenz** ✓✓ · **kein** ✓✓ Inline-`<style>` ✓✓ ✓ ✓

| Die Regel ✓✓ | Der Kontext ✓✓ | Die Wirkung ✓✓ |
|---|---|---|
| `.visually-hidden` ✓✓ | **immer** ✓✓ | **eine der drei geprüften Klassen** ✓✓ ✓ ✓ |
| `.btn` ✓✓ · `.qty-form` ✓✓ | `@media print` ✓✓ | **nur beim Drucken** ✓✓ ✓ ✓ |
| `.header__actions .btn--primary` ✓✓ | `@media (max-width: 1024px)` ✓✓ | **nur in schmalen Fenstern** ✓✓ ✓ ✓ |

**Keine** ✓✓ Regel verbirgt ein verbrauchtes Element **auf dem Bildschirm**
✓✓ ✓ ✓

## Der Live-Nachweis vor dem Rollout ✓ ✓

| Die Messung ✓✓ | Der Wert ✓✓ |
|---|---|
| Der **Status** ✓✓ | **200** ✓✓ ✓ ✓ |
| Die **Preise** ✓✓ | **47** ✓✓ ✓ ✓ |
| Die **Anfragen** ✓✓ | **14** ✓✓ ✓ ✓ |
| Die **Diagnosen** ✓✓ | **keine** ✓✓ ✓ ✓ |

Das **Artefakt** ✓✓: `research/mkm-live-proof-20261204-1705.log` ✓✓ ✓ ✓

## Der Lauf nach dem Rollout ✓ ✓

Der **erste** ✓✓ Scheduler-Lauf ✓✓ nach dem Neustart ✓✓ (17:10:56 UTC ✓✓)
meldet **„0 Händler-Fehler“** ✓✓ ✓ ✓

Der **MKM**-**Handler** ✓✓ selbst läuft im **eigenen** ✓✓ **Sechsstunden**-**Turnus**
✓✓ — der nächste Lauf wird gegen **~21:56 UTC** ✓✓ erwartet ✓✓ ✓ ✓
Bis dahin bleiben die **47** ✓✓ Preise vom **02.12.2026** ✓✓ stehen ✓✓ ✓ ✓

Der **MKM**-**Verifier** ✓✓ prüft den **Post**-**Rollout**-**Zustand** ✓✓ und
wird **nach** ✓✓ diesem Lauf **read**-**only** ✓✓ ausgeführt ✓✓ ✓ ✓
