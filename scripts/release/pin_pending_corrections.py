#!/usr/bin/env python3
"""Pinnt das Gate `verify-pending-corrections.py` auf einen Release.

Das Gate prüft sieben Händlerzeilen (MSG-Tiers, Nordwest-Korrekturen, Gotha,
Schrott24) gegen den **Seed-Stand eines konkreten Releases**: Es erwartet für
jede Zeile den `seed_hash` und den Hash der gesetzten Notizen. Nach einem
Release, der Dossiers dieser Zeilen verändert hat, ist der alte Pin rot,
obwohl die Korrekturen selbst in der Produktion stehen.

Dieses Werkzeug erzeugt die release-spezifische Variante:

1. `scripts/pending-corrections-<short>-seed-expectations.json` - die erwarteten
   `seed_hash`/`notes_sha256` aus der **privaten Probe** des Releases (nie aus
   der Produktion).
2. `scripts/verify-pending-corrections-<short>.py` - eine Kopie des Gates mit
   den neuen Datei- und Digest-Konstanten.

Keine bestehenden Pins werden ueberschrieben. Die Selbstpruefung ist nur eine
Syntax-/Pinpruefung und fuehrt das Gate nicht aus; sie ersetzt keine externe
Freigabe der erzeugten Dateien und des zugehoerigen Bundles.

Beispiel:
    python3 scripts/release/pin_pending_corrections.py \\
        --release <commit> --tree <tree> \\
        --rehearsal target/predeploy-<short>/data/public.db \\
        --manifest target/predeploy-<short>/predeploy-probe-manifest.json \\
        --short <short>
"""
import argparse
import ast
import hashlib
import json
import os
import re
import sqlite3
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE = ROOT / "scripts" / "verify-pending-corrections.py"


def gate_slugs(text) -> list:
    """Die vom Gate geprueften Slugs aus genau dem einmal gelesenen Quelltext."""
    clears = re.search(r"^CLEARS = \{(.*?)^\}", text, re.S | re.M)
    gotha = re.search(r'^GOTHA = "([^"]+)"', text, re.M)
    portal = re.search(r'^PORTAL = "([^"]+)"', text, re.M)
    if not clears or not gotha or not portal:
        raise SystemExit("CLEARS/GOTHA/PORTAL im Gate nicht gefunden")
    slugs = re.findall(r'"([a-z0-9-]+)"\s*:', clears.group(1))
    slugs.append(gotha.group(1))
    slugs.append(portal.group(1))
    return slugs


def unique_json_object(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError("duplicate JSON member")
        obj[key] = value
    return obj


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", required=True)
    parser.add_argument("--tree", required=True)
    parser.add_argument("--rehearsal", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--short", required=True)
    args = parser.parse_args()
    if re.fullmatch(r"[0-9a-f]{40}", args.release) is None \
            or re.fullmatch(r"[0-9a-f]{40}", args.tree) is None \
            or re.fullmatch(r"[0-9a-f]{7,40}", args.short) is None \
            or not args.release.startswith(args.short):
        raise SystemExit("Release/tree must be full lowercase SHA-1 pins; short must be a release prefix")
    if args.release == "f7ebbb9e851e77e013e1dde32374da728826bb9c":
        raise SystemExit("Historical f7 artifacts are frozen and must not be generated")
    exp_path = ROOT / "scripts" / f"pending-corrections-{args.short}-seed-expectations.json"
    gate_path = ROOT / "scripts" / f"verify-pending-corrections-{args.short}.py"
    for path in (exp_path, gate_path):
        if path.exists() or path.is_symlink():
            raise SystemExit(f"Refusing to overwrite an existing pinned artifact: {path.name}")
    manifest_bytes = args.manifest.read_bytes()
    try:
        manifest = json.loads(manifest_bytes, object_pairs_hook=unique_json_object)
    except (ValueError, UnicodeDecodeError):
        raise SystemExit("Probe manifest must be valid JSON") from None
    if not isinstance(manifest, dict) or manifest.get("repository_head") != args.release \
            or manifest.get("repository_tree") != args.tree:
        raise SystemExit("Probe manifest release/tree do not match the candidate pins")

    template_text = GATE.read_text(encoding="utf-8")
    slugs = gate_slugs(template_text)
    traders = {}
    # URI-encode the literal filename and keep all seed reads in one snapshot.
    with closing(sqlite3.connect(args.rehearsal.resolve().as_uri() + "?mode=ro", uri=True)) as conn:
        conn.row_factory = sqlite3.Row
        conn.execute("PRAGMA query_only=ON")
        conn.execute("BEGIN")
        for slug in slugs:
            row = conn.execute("SELECT notes, extra_json FROM traders WHERE slug=?", (slug,)).fetchone()
            if row is None:
                raise SystemExit(f"Probe ohne Zeile {slug}")
            extra = json.loads(row["extra_json"])
            if not isinstance(extra, dict) or not isinstance(row["notes"], str) \
                    or not isinstance(extra.get("seed_hash"), str) \
                    or re.fullmatch(r"[0-9a-f]{16}", extra["seed_hash"]) is None:
                raise SystemExit(f"Probe has invalid seed fingerprint or notes for {slug}")
            traders[slug] = {
                "seed_hash": extra["seed_hash"],
                "notes_sha256": hashlib.sha256(row["notes"].encode()).hexdigest(),
            }

    manifest_sha = hashlib.sha256(manifest_bytes).hexdigest()
    expectations = {
        "release_commit": args.release,
        "release_tree": args.tree,
        "rehearsal_manifest_sha256": manifest_sha,
        "traders": traders,
    }
    payload = (json.dumps(expectations, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    expectations_sha = hashlib.sha256(payload).hexdigest()

    text = template_text
    text, count = re.subn(r'(?m)^SEED_EXPECTATIONS_SHA256 = "[0-9a-f]{64}"$',
                          f'SEED_EXPECTATIONS_SHA256 = "{expectations_sha}"', text)
    if count != 1:
        raise SystemExit("Exactly one SEED_EXPECTATIONS_SHA256 pin required")
    replacements = (
        (r'SEED_EXPECTATIONS = Path\(__file__\)\.with_name\(\s*"[^"]+"\s*\)',
         f'SEED_EXPECTATIONS = Path(__file__).with_name(\n    "pending-corrections-{args.short}-seed-expectations.json"\n)'),
        (r'SEED_RELEASE_COMMIT = "[^"]*"', f'SEED_RELEASE_COMMIT = "{args.release}"'),
        (r'SEED_RELEASE_TREE = "[^"]*"', f'SEED_RELEASE_TREE = "{args.tree}"'),
        (r'SEED_REHEARSAL_MANIFEST_SHA256 = "[^"]*"',
         f'SEED_REHEARSAL_MANIFEST_SHA256 = "{manifest_sha}"'),
    )
    for pattern, replacement in replacements:
        text, count = re.subn(pattern, replacement, text)
        if count != 1:
            raise SystemExit("Exactly one of each template pin is required")
    # A generation-time syntax check is not an approval to execute arbitrary
    # template code. Runtime behavior is separately exercised by synthetic CLI
    # integration tests; production must use an independently reviewed bundle.
    ast.parse(text, filename=str(gate_path))
    created = []
    try:
        for path, data in ((exp_path, payload), (gate_path, text.encode("utf-8"))):
            fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o644)
            info = os.fstat(fd)
            created.append((path, info.st_dev, info.st_ino))
            with os.fdopen(fd, "wb") as out:
                out.write(data)
    except BaseException:
        # Clean up only the exact inodes created by this invocation.
        for path, dev, ino in reversed(created):
            try:
                info = path.lstat()
                if (info.st_dev, info.st_ino) == (dev, ino):
                    path.unlink()
            except FileNotFoundError:
                pass
        raise
    print(json.dumps({
        "expectations": str(exp_path.relative_to(ROOT)),
        "gate": str(gate_path.relative_to(ROOT)),
        "rows": len(traders),
        "selfcheck": "syntax_and_pin_substitutions_only",
    }, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
