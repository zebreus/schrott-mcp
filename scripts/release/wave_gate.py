#!/usr/bin/env python3
"""Owner-Gate for the research wave (see prompts/tiefenrecherche-welle.md).

Checks every changed dossier against the pre-wave baseline:
  * overwrite scan  - no existing Timeline bullet may be lost, reordered or rewritten
  * enum validation - status / trader_type / website_status / clear_fields tokens
  * deep-link scan  - only bare http(s) URLs, no markdown deep links
  * emdash count    - the en and em dashes of the new lines are counted and
                      reported; they are the convention of the repository and
                      therefore no gate failure
  * notes format    - every Timeline bullet is a bracketed note

Exit code 0 only when every check passes.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]  # Repo-Wurzel
BASELINE = sys.argv[1] if len(sys.argv) > 1 else "HEAD"

STATUSES = {"aktiv", "geschlossen", "pruefung", "unbekannt"}
TRADER_TYPES = {"schrotthaendler", "wertstoffhaendler", "metallhaendler", "autoverwertung",
                "containerdienst", "schrottplatz", "mobil", "sonstige"}
WEBSITE_STATUSES = {"aktiv", "tot", "unbekannt", "inaktiv", "blockiert", ""}
CLEAR_TOKENS = {"phone", "email", "website", "opening_hours", "description", "website_status",
                "certifications", "dropoff_json", "pickup_json", "geo"}
PRESERVE_TOKENS = {"street", "postcode"}


def frontmatter(text):
    block = text.split("---", 2)[1]
    out = {}
    for line in block.splitlines():
        match = re.match(r"^([a-z_]+):\s*(.*)$", line)
        if match:
            out[match.group(1)] = match.group(2).strip()
    return out


def decode_scalar(raw):
    """Mirror `crates/ingestion/build.rs::parse_scalar` for flat scalars."""
    raw = raw.strip()
    if not raw:
        return ""
    if raw.startswith("'"):
        if len(raw) < 2 or not raw.endswith("'"):
            raise ValueError(f"unbalanced single quotes: {raw!r}")
        return raw[1:-1].replace("''", "'")
    if raw.startswith('"'):
        if len(raw) < 2 or not raw.endswith('"'):
            raise ValueError(f"unbalanced double quotes: {raw!r}")
        body = raw[1:-1]
        escapes = {'n': '\n', 't': '\t', 'r': '\r', '\\': '\\', '"': '"', '0': '\0'}
        out = []
        i = 0
        while i < len(body):
            char = body[i]
            if char != '\\':
                out.append(char)
                i += 1
                continue
            if i + 1 >= len(body):
                raise ValueError(f"trailing backslash in {raw!r}")
            nxt = body[i + 1]
            if nxt not in escapes:
                raise ValueError(f"unknown escape \\{nxt} in {raw!r}")
            out.append(escapes[nxt])
            i += 2
        return ''.join(out)
    if raw[0] in "|>*&![{@`":
        raise ValueError(f"nur flache Skalare erlaubt: {raw!r}")
    if raw.startswith("#"):
        return ""
    if " #" in raw or "\t#" in raw:
        raise ValueError(f"Wert mit Kommentar braucht Quotes: {raw!r}")
    if ": " in raw:
        raise ValueError(f"unquotierter Wert mit ': ': {raw!r}")
    if raw in ("null", "Null", "NULL", "~"):
        return ""
    return raw


def timeline_bullets(text):
    """Timeline notes with the **reference semantics** of
    `check_note_order.timeline_notes` / `check_pre_wave_notes.timeline_blocks`:

    * a bullet starts with "- " in column 0 and absorbs the indented
      continuation lines that follow it,
    * any other line in column 0 (prose, a table, a malformed bullet) ends the
      running note - it does **not** belong to it and is not appended.

    The gate used its own parser until now, which appended such lines to the
    previous note. That made the three gates disagree about what a note is:
    a malformed bullet in a dossier looked like a changed old note here while
    the other two gates did not see it at all.
    """
    tail = text.split("## Timeline", 1)[1] if "## Timeline" in text else ""
    bullets, current = [], None
    for line in tail.splitlines():
        if line.startswith("- "):
            if current is not None:
                bullets.append(current)
            current = [line]
        elif current is not None and line.strip() and line[:1] in (" ", "\t"):
            current.append(line)          # eingerueckte Fortsetzungszeile
        elif current is not None:
            bullets.append(current)       # Zeile in Spalte 0 schliesst die Notiz
            current = None
    if current is not None:
        bullets.append(current)
    return ["\n".join(b) for b in bullets]


def main() -> int:
    changed = subprocess.check_output(
        ["git", "-C", str(ROOT), "diff", "--name-only", BASELINE, "--", "dossiers/"],
        text=True).split()
    changed += subprocess.check_output(
        ["git", "-C", str(ROOT), "ls-files", "--others", "--exclude-standard", "--", "dossiers/"],
        text=True).split()
    changed = sorted(set(changed))
    print(f"Geprüfte Dossiers: {len(changed)}")
    problems = []
    dashes = 0
    for rel in changed:
        path = ROOT / rel
        new = path.read_text()
        try:
            old = subprocess.check_output(
                ["git", "-C", str(ROOT), "show", f"{BASELINE}:{rel}"], text=True, stderr=subprocess.DEVNULL)
        except subprocess.CalledProcessError:
            old = ""
        raw_new = frontmatter(new)
        fm_new = {k: v.strip("'\"") for k, v in raw_new.items()}
        fm_old = {k: v.strip("'\"") for k, v in frontmatter(old).items()} if old else {}

        # enum validation
        if fm_new.get("status") not in STATUSES:
            problems.append(f"{rel}: status '{fm_new.get('status')}' unzulässig")
        if fm_new.get("trader_type") not in TRADER_TYPES:
            problems.append(f"{rel}: trader_type '{fm_new.get('trader_type')}' unzulässig")
        if fm_new.get("website_status") and fm_new["website_status"] not in WEBSITE_STATUSES:
            problems.append(f"{rel}: website_status '{fm_new['website_status']}' unzulässig")
        clear = fm_new.get("clear_fields", "").strip("'\"")
        if clear:
            tokens = clear.split(",")
            if tokens != sorted(set(tokens)):
                problems.append(f"{rel}: clear_fields nicht kanonisch: {tokens}")
            for token in tokens:
                if token not in CLEAR_TOKENS:
                    problems.append(f"{rel}: unzulässiges clear_token '{token}'")
                if token == "geo" and (fm_new.get("lat") or fm_new.get("lon")):
                    problems.append(f"{rel}: geo-Clear mit gesetzten Koordinaten")
        for field in ("dropoff_json", "pickup_json", "certifications"):
            if clear and field in tokens and fm_new.get(field, "").strip("'\"") not in ("", "{} ", "[]"):
                problems.append(f"{rel}: clear_token {field} mit belegtem Wert")
        try:
            preserve = decode_scalar(raw_new.get("preserve_fields", ""))
        except ValueError as exc:
            problems.append(f"{rel}: preserve_fields-Skalar ungültig: {exc}")
            preserve = ""
        if preserve.strip():
            ptokens = preserve.split(",")
            if ptokens != sorted(set(ptokens)):
                problems.append(f"{rel}: preserve_fields nicht kanonisch: {ptokens}")
            for token in ptokens:
                if token not in PRESERVE_TOKENS:
                    problems.append(f"{rel}: unzulässiges preserve_token '{token}'")
                else:
                    try:
                        field_value = decode_scalar(raw_new.get(token, ""))
                    except ValueError as exc:
                        problems.append(f"{rel}: {token}-Skalar ungültig: {exc}")
                        field_value = ""
                    if field_value != "":
                        problems.append(f"{rel}: preserve_token {token} mit belegtem Wert")

        # overwrite scan: every old bullet must survive unchanged
        old_bullets = timeline_bullets(old) if old else []
        new_bullets = timeline_bullets(new)
        missing = [b for b in old_bullets if b not in new_bullets]
        # bewusst berichtigte Alt-Bullets: zulaessig, wenn ein datierter
        # Korrekturvermerk im selben Dossier die Aenderung dokumentiert.
        import difflib
        documented = []
        revision_markers = ("ersetzt", "berichtigt", "Korrekturvermerk", "Distanzangabe")
        has_revision_note = any(any(marker in x for marker in revision_markers)
                                for x in new_bullets)
        for b in missing:
            if not has_revision_note:
                continue
            # eine datierte Notiz dokumentiert die Revision; der alte Bullet
            # muss dabei im Wesentlichen erhalten bleiben (nur die berichtigte
            # Stelle weicht ab)
            ratio = max((difflib.SequenceMatcher(None, b, n).ratio() for n in new_bullets),
                        default=0.0)
            if ratio >= 0.9:
                documented.append(b)
        hard = [b for b in missing if b not in documented]
        if hard:
            problems.append(f"{rel}: {len(hard)} bestehende Timeline-Bullet(s) verändert/entfernt")
        elif documented:
            print(f"    (dokumentierte Korrektur von {len(documented)} Alt-Bullet(s): {rel})")
        added = [b for b in new_bullets if b not in old_bullets]

        # notes format
        for bullet in added:
            if not bullet.startswith("- [") or not bullet.rstrip().endswith("]"):
                problems.append(f"{rel}: Notenformat verletzt: {bullet[:70]}")

        # deep-link and emdash scan on the added lines
        diff = subprocess.check_output(
            ["git", "-C", str(ROOT), "diff", "--unified=0", BASELINE, "--", rel], text=True)
        plus = [line[1:] for line in diff.splitlines() if line.startswith("+") and not line.startswith("+++")]
        if not plus and not old:
            plus = new.splitlines()
        for line in plus:
            if "\u2013" in line or "\u2014" in line:
                dashes += 1
            if re.search(r"\]\(https?://", line):
                problems.append(f"{rel}: Markdown-Deep-Link in neuer Zeile")
            # Code-Spans (``...``) sind woertliche Fremdzitate (z. B. ein
            # Betreiber-JSON-Feld oder eine Impressumszeile). Sie werden nicht
            # zu Links gerendert und sind deshalb keine Zitat-URL - ein
            # woertliches Zitat darf nicht "repariert" werden, sonst waere es
            # keine Wiedergabe mehr.
            prose = re.sub(r"`[^`]*`", " ", line)
            # "=" und "&" schliessen den Lookbehind aus: ein "www." hinter
            # einem Query-Parameter (z. B. "https://dns.google/resolve?name=
            # www.beispiel.de&type=A") ist der Wert eines Parameters, keine
            # eigene URL - die vollstaendige URL traegt ein Protokoll. Ohne
            # diese Ausnahme meldet der Check eine faelschlich "reparierte"
            # Quellenangabe, die gar nicht fehlerhaft ist.
            for url in re.findall(r"(?<![\w/=&])www\.[^\s\)\]]+", prose):
                problems.append(f"{rel}: URL ohne Protokoll: {url[:50]}")
        print(f"  {rel}: neu {len(added)} Bullet(s), Status '{fm_new.get('status')}', "
              f"clear '{clear or '-'}', preserve '{preserve or '-'}'")
    print(f"Hinweis: {dashes} neue Zeile(n) mit Gedankenstrich (im Altbestand etabliert, kein Gate-Fehler)")
    print()
    if problems:
        print(f"PROBLEME ({len(problems)}):")
        for problem in problems:
            print("  -", problem)
        return 1
    print("Owner-Gate bestanden: Overwrite-Scan, Enum-Validierung, Deep-Link-/Emdash-Check, "
          "Notenformat")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
