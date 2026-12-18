#!/usr/bin/env python3
"""Read-only handler diagnostics; release verification is disabled.

--diagnostic-only checks persisted data without proving scheduler provenance.
Release mode is blocked until the shared verified-observation API is integrated.
"""
import argparse
import importlib.util
import json
from functools import cache
from pathlib import Path


@cache
def _gate():
    # Only explicit diagnostics may load the unverified sibling.
    spec = importlib.util.spec_from_file_location(
        "scheduler_gate_context", Path(__file__).resolve().with_name("scheduler_gate_context.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def connect(path):
    return _gate().connect(path)


HANDLERS = {
    "be-spandau-elno-container-und-dienstleistungs": (36, "exact", False, 3),
    "by-kulmbach-trapper": (21, "approx", True, 0),
    "he-erlensee-agh-altgoldhandel": (8, "exact", True, 0),
    "sn-halsbrucke-09633-saxonia-edelmetalle": (4, "approx", True, 6),
    "bw-rastatt-hofmann": (23, "exact", True, 0),
    "be-spandau-regold-edelmetallhandel": (20, "approx", False, 0),
}


def _check_data(public, internal, since, steps):
    gate = _gate()
    results = []
    for slug, (count, kind, dated, skips) in HANDLERS.items():
        failures = []
        step = steps[slug]
        if step is None:
            results.append({"slug": slug, "ok": False, "failures": ["no post-rollout step"]})
            continue
        if (step["status"] != "ok" or step["items_upserted"] != count
                or not gate.within(step["finished_at"], step["started_at"])):
            failures.append("step status/count/completion mismatch")
        if "CANARY" in (step["message"] or ""):
            failures.append("step contains canary")
        if skips and f"{skips} übersprungen" not in step["message"]:
            failures.append("expected explicit exclusions missing")
        if not skips and "übersprungen" in step["message"]:
            failures.append("unexpected skips")
        fetch = internal.execute(
            "SELECT * FROM raw_fetches WHERE run_id=? AND scraper=? ORDER BY id DESC LIMIT 1",
            (step["run_id"], slug),
        ).fetchone()
        if fetch is None or fetch["status_code"] != 200 or fetch["byte_len"] <= 0:
            failures.append("missing successful source fetch")
        rows = public.execute(
            "SELECT p.*, m.slug AS material, m.unit AS catalog_unit FROM traders t "
            "JOIN current_prices c ON c.trader_id=t.id JOIN prices p ON p.id=c.price_id "
            "JOIN materials m ON m.id=p.material_id WHERE t.slug=?",
            (slug,),
        ).fetchall()
        if len(rows) != count:
            failures.append(f"current price count {len(rows)} != {count}")
        for row in rows:
            if row["price_kind"] != kind or row["confidence"] != (0.8 if kind == "approx" else 1.0):
                failures.append("quote uncertainty mismatch")
            if row["unit"] != row["catalog_unit"] or row["currency"] != "EUR" or row["price"] <= 0:
                failures.append("invalid normalized quote")
            if row["source_type"] != "haendler_angabe" or not row["published"]:
                failures.append("source classification mismatch")
            if fetch and row["source_url"] != fetch["url"]:
                failures.append("price/fetch provenance mismatch")
            if dated:
                basis = "row_stated" if slug == "bw-rastatt-hofmann" else "page_stated"
                if not row["published_at"] or json.loads(row["extra_json"]).get("published_at_basis") != basis:
                    failures.append(f"{basis.replace('_', '-')} publication date missing")
            elif row["published_at"] is not None:
                # Later comparable price changes may legitimately infer a date.
                if json.loads(row["extra_json"]).get("published_at_basis") != "observed_price_change":
                    failures.append("undated source has unsupported publication date")
            if not gate.within(row["observed_at"], since):
                failures.append("stale pre-rollout observation")
        results.append({"slug": slug, "ok": not failures, "step": dict(step),
                        "fetch": dict(fetch) if fetch else None, "current_count": len(rows),
                        "failures": sorted(set(failures))})
    return results


def verify(public, internal, since):
    """Unbound API calls are data diagnostics only, never release evidence."""
    return _gate().diagnose(public, internal, since, tuple(HANDLERS), _check_data)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--since", required=True, help="exact candidate_started_utc in release mode")
    parser.add_argument("--data-dir", type=Path, default=Path("/var/lib/schrott-mcp"))
    parser.add_argument("--diagnostic-only", action="store_true",
                        help="only check recorded data; no scheduler claim or release OK")
    args = parser.parse_args()
    if not args.diagnostic_only:
        failure = {"ok": False, "scheduler_verified": False, "mode": "release",
                   "failures": ["scheduler provenance unverified: protected rollout binding and verified "
                                "read-only observation required; shared observation API not integrated"]}
        print(json.dumps([dict(failure, slug=slug) for slug in HANDLERS], indent=2))
        return 2
    return _gate().run_cli(args, tuple(HANDLERS), _check_data)


if __name__ == "__main__":
    raise SystemExit(main())
