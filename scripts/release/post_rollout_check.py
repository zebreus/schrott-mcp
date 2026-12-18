#!/usr/bin/env python3
"""Read-only verification after a candidate's frozen rollout.

Set RELEASE_ROLLOUT_MANIFEST to rollout.py's final manifest.json and set
RELEASE_COMMIT, RELEASE_TREE and RELEASE_SHORT to that candidate's pins.
This check is not a public release or permission to remove maintenance.
RELEASE_TARGET_SLUGS and RELEASE_GEO_SLUGS name JSON arrays of geo-clear
slugs (not the rollout's effective delta). Every database connection is opened
with mode=ro and PRAGMA query_only=ON.
"""
import json
import os
import re
import sqlite3
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]  # Repo-Wurzel
PROD = Path("/var/lib/schrott-mcp")


class InputError(ValueError):
    """An invalid input blocked verification before any DB or gate access."""


def unique_json_object(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate JSON member")
    return obj


def read_json_input(name):
    value = os.environ.get(name)
    if not value:
        raise InputError(f"{name} is required")
    try:
        path = Path(value).resolve(strict=True)
        if path.is_file():
            return path, json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_json_object)
    except (OSError, ValueError, RuntimeError):
        pass
    raise InputError(f"{name} must name a readable JSON file")


def read_rollout_binding(checked_at):
    commit = os.environ.get("RELEASE_COMMIT", "")
    tree = os.environ.get("RELEASE_TREE", "")
    short = os.environ.get("RELEASE_SHORT", "")
    for name, value in (("RELEASE_COMMIT", commit), ("RELEASE_TREE", tree)):
        if not re.fullmatch(r"[0-9a-f]{40}", value):
            raise InputError(f"{name} must be a full lowercase Git SHA-1")
    if len(short) < 7 or not commit.startswith(short):
        raise InputError("RELEASE_SHORT must be a candidate commit prefix of at least 7 hex digits")

    path, manifest = read_json_input("RELEASE_ROLLOUT_MANIFEST")
    if not isinstance(manifest, dict):
        raise InputError("RELEASE_ROLLOUT_MANIFEST must contain a JSON object")
    if manifest.get("release_source_commit") != commit:
        raise InputError("release_source_commit does not match RELEASE_COMMIT")
    if manifest.get("release_source_tree") != tree:
        raise InputError("release_source_tree does not match RELEASE_TREE")
    status = manifest.get("status")
    if status != "verified_maintenance_retained":
        raise InputError("rollout manifest status must be verified_maintenance_retained")

    since = manifest.get("candidate_started_utc")
    if not isinstance(since, str) or not re.fullmatch(
            r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?(?:Z|\+00:00)",
            since):
        raise InputError("candidate_started_utc must be an ISO 8601 UTC instant (Z or +00:00)")
    try:
        started_at = datetime.fromisoformat(since.replace("Z", "+00:00"))
    except ValueError:
        raise InputError("candidate_started_utc is not a valid UTC instant") from None
    if started_at > checked_at:
        raise InputError("candidate_started_utc must not be in the future")

    return {
        "manifest_path": str(path),
        "status": status,
        "release_source_commit": commit,
        "release_source_tree": tree,
        "release_short": short,
        "candidate_started_utc": since,
    }


def read_slugs(name):
    _, slugs = read_json_input(name)
    if not isinstance(slugs, list) or not all(
            isinstance(slug, str) and re.fullmatch(r"[a-z0-9-]+", slug) for slug in slugs):
        raise InputError(f"{name} must contain a JSON array of slugs")
    return slugs


def connect(path):
    conn = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA query_only=ON")
    return conn


def main() -> int:
    checked_at = datetime.now(timezone.utc)
    result = {"checked_utc": checked_at.isoformat()}
    try:
        binding = read_rollout_binding(checked_at)
        short = binding["release_short"]
        pinned_pending = ROOT / f"scripts/verify-pending-corrections-{short}.py"
        pinned_wave = ROOT / f"scripts/verify-wave-e-postrollout-{short}.py"
        for verifier in (pinned_pending, pinned_wave):
            if verifier.is_symlink() or not verifier.is_file():
                raise InputError(f"missing regular candidate verifier: {verifier.name}")
        target_slugs = read_slugs("RELEASE_TARGET_SLUGS")
        essen_slugs = read_slugs("RELEASE_GEO_SLUGS")
    except InputError as error:
        print(json.dumps({**result, "ok": False, "error": str(error)}))
        return 2
    result["rollout_binding"] = binding
    since = binding["candidate_started_utc"]

    conn = connect(PROD / "public.db")
    slugs = target_slugs + essen_slugs
    placeholders = ",".join("?" for _ in slugs)
    rows = {r["slug"]: dict(r) for r in conn.execute(
        "SELECT slug, name, street, postcode, phone, website, website_status, status, "
        f"lat, lon, dropoff_json, updated_at FROM traders WHERE slug IN ({placeholders})", slugs)}
    counts = {
        t: conn.execute(f"SELECT COUNT(*) FROM {t}").fetchone()[0]
        for t in ("traders", "materials", "current_prices", "prices")
    }
    conn.close()
    result["counts"] = counts
    result["target_rows"] = {s: rows.get(s) for s in target_slugs}
    result["essen_rows"] = {s: rows.get(s) for s in essen_slugs}
    result["geo_cleared_ok"] = all(
        rows.get(s) and rows[s]["lat"] is None and rows[s]["lon"] is None for s in slugs)
    result["essen_cluster_remaining_with_point"] = [
        s for s in essen_slugs
        if rows.get(s) and rows[s]["lat"] is not None]

    def scoped(slug):
        return slug in slugs

    result["wismar_ok"] = None if not scoped("mv-wismar-alba-metall-nord") else bool(
        rows.get("mv-wismar-alba-metall-nord")
        and rows["mv-wismar-alba-metall-nord"]["name"] == "ALBA Metall Nord GmbH"
        and rows["mv-wismar-alba-metall-nord"]["status"] == "pruefung"
        and rows["mv-wismar-alba-metall-nord"]["dropoff_json"] == "{}"
        and rows["mv-wismar-alba-metall-nord"]["street"] == ""
        and rows["mv-wismar-alba-metall-nord"]["postcode"] == ""
        and rows["mv-wismar-alba-metall-nord"]["phone"] == ""
        and rows["mv-wismar-alba-metall-nord"]["website"] == ""
        and rows["mv-wismar-alba-metall-nord"]["website_status"] == "unbekannt")
    result["db_recycling_ok"] = None if not scoped("sn-rochlitz-db-recycling-denis-blum") else bool(
        rows.get("sn-rochlitz-db-recycling-denis-blum")
        and rows["sn-rochlitz-db-recycling-denis-blum"]["dropoff_json"] == "{}"
        and rows["sn-rochlitz-db-recycling-denis-blum"]["lat"] is None
        and rows["sn-rochlitz-db-recycling-denis-blum"]["status"] == "aktiv"
        # the DB Recycling handler must not re-publish the single-source
        # Impressum address after a natural scrape run
        and rows["sn-rochlitz-db-recycling-denis-blum"]["street"] == ""
        and rows["sn-rochlitz-db-recycling-denis-blum"]["postcode"] == "")
    result["rilei_ok"] = None if not scoped("st-kalbe-rilei") else bool(
        rows.get("st-kalbe-rilei")
        and rows["st-kalbe-rilei"]["lat"] is None
        and rows["st-kalbe-rilei"]["status"] == "pruefung")

    commands = {f"wave_e_{short}": [sys.executable, str(pinned_wave)]}
    # The historical Wave-E check is diagnostic; do not run it twice if it is the candidate.
    commands.setdefault("wave_e_6b3da663", [
        sys.executable, str(ROOT / "scripts/verify-wave-e-postrollout-6b3da663.py")])
    commands["pending_corrections"] = [sys.executable, str(pinned_pending), "--since", since]
    gates = {}
    for label, cmd in commands.items():
        proc = subprocess.run(cmd, capture_output=True, text=True, cwd=str(ROOT))
        try:
            payload = json.loads(proc.stdout)
            gates[label] = {"exit_code": proc.returncode,
                            "ok": proc.returncode == 0 and payload.get("ok") is True,
                            "failures": payload.get("failures", [])[:10],
                            "checked_count": payload.get("checked_count"),
                            "scalar_checks": payload.get("scalar_checks")}
        except json.JSONDecodeError:
            gates[label] = {"exit_code": proc.returncode, "ok": False,
                            "stdout": proc.stdout[-500:], "stderr": proc.stderr[-500:]}
    gates["pending_corrections"].update(
        since=since, since_source="RELEASE_ROLLOUT_MANIFEST.candidate_started_utc")
    result["gates"] = gates
    result["ok"] = (result["geo_cleared_ok"]
                    and result["wismar_ok"] in (True, None)
                    and result["db_recycling_ok"] in (True, None)
                    and result["rilei_ok"] in (True, None)
                    and gates[f"wave_e_{short}"].get("ok") is True
                    and gates["pending_corrections"].get("ok") is True)
    print(json.dumps(result, indent=2, ensure_ascii=False))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
