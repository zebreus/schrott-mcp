#!/usr/bin/env python3
"""Read-only MKM gate; requires the post-check RELEASE_* rollout binding.

--diagnostic-only checks persisted data without proving scheduler provenance.
Release mode is blocked until the shared verified-observation API is integrated.
Pair with source audit/deployment journal. The observed price/request
partition is not hard coded here: it is read from the byte-pinned reviewed
oracle of 18.12.2026 (`mkm-reviewed-mapping-oracle-20261218.json`), whose
documented observation is 0 numeric / 61 request-only articles. The
historical oracle of 24.11.2026 remains available as a pinned predecessor
for explicit regression checks. A further request transition or returned
quote turns the gate red until it is reviewed again, and never silently
green; request-only articles are never interpreted as zero-Euro quotes.
Databases are independently sampled. No ingestion or production DB mutations.

The freshness of the observation is carried by the **current pointer**
(`current_prices.updated_at`), not by the price row's `observed_at`: the MKM
contract makes the price metadata immutable ("Semantic price metadata is
immutable"), so a price row keeps the timestamp of the FIRST observation of
that value. Requiring that stamp to be fresh would make the gate
unsatisfiable for every unchanged commodity price - the ledger (the article
snapshot) and the current pointer carry the re-observation.
"""
import argparse
import hashlib
import importlib.util
import json
import math
from functools import cache
from pathlib import Path

SLUG = "rp-ludwigshafen-mkm-metals"
URL = "https://mkm-metals.de/metallpreise"
OWNER = "mkm-article-v1"
FIXTURES = Path(__file__).resolve().parent.parent / "crates/ingestion/src/traders/handlers/fixtures"
ORACLE = FIXTURES / "mkm-reviewed-mapping-oracle-20261218.json"
ORACLE_SHA256 = "d91d4716b1288f7e5ee78cb3c9d12bd36fd8eda013e79a7a64bc4c9d10c6ecd5"
HISTORICAL_ORACLE = FIXTURES / "mkm-reviewed-mapping-oracle-20261124.json"
HISTORICAL_ORACLE_SHA256 = "0e940a84f57566f0975a2990472dff4614ae109549346944586d9041eed5bff6"
PINNED_ORACLES = {
    ORACLE.resolve(): ORACLE_SHA256,
    HISTORICAL_ORACLE.resolve(): HISTORICAL_ORACLE_SHA256,
}


def load_oracle(path=None):
    chosen = Path(ORACLE if path is None else path).resolve()
    expected_sha256 = PINNED_ORACLES.get(chosen)
    if expected_sha256 is None:
        raise ValueError("MKM oracle path is not a pinned reviewed version")
    raw = chosen.read_bytes()
    if hashlib.sha256(raw).hexdigest() != expected_sha256:
        raise ValueError("MKM oracle bytes are not a pinned reviewed version")
    oracle = json.loads(raw)
    if not isinstance(oracle, dict):
        raise ValueError("MKM oracle must be a JSON object")
    return oracle


@cache
def _gate():
    # Oracle-only consumers can still load a copied verifier without invoking
    # any release acquisition code or opening a database.
    spec = importlib.util.spec_from_file_location(
        "scheduler_gate_context", Path(__file__).resolve().with_name("scheduler_gate_context.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def connect(path):
    return _gate().connect(path)


def object_json(raw):
    value = json.loads(raw)
    if not isinstance(value, dict):
        raise ValueError("expected JSON object")
    return value


def _check_data(public, internal, since, steps, oracle_path=None):
    gate = _gate()
    failures = []

    def fresh(at):
        return gate.within(at, since)

    def same_instant(left, right):
        # within parses both UTC values to exact nanoseconds, rejecting malformed input.
        return gate.within(left, right, right)

    oracle = load_oracle(oracle_path)
    expected = oracle["expected"]
    numeric_ids = set(oracle["partition"]["numeric"])
    request_ids = set(oracle["partition"]["request"])
    flat_ids = set(oracle["flat_quote_articles"])
    expected_numeric = len(numeric_ids)
    expected_requests = len(request_ids)

    tables = {r[0] for r in public.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    if not {"source_article_snapshots", "article_acceptance_owners"} <= tables:
        return {"ok": False, "failures": ["typed MKM schema missing; deployment not proven"]}
    step = steps[SLUG]
    if (step is None or step["status"] != "ok" or step["items_upserted"] != expected_numeric
            or not gate.within(step["finished_at"], step["started_at"])
            or "CANARY" in (step["message"] or "")):
        failures.append(f"successful completed post-rollout {expected_numeric}-price step missing")
    if step is not None:
        fetch = internal.execute("SELECT * FROM raw_fetches WHERE run_id=? AND scraper=? AND url=? ORDER BY id DESC LIMIT 1", (step["run_id"], SLUG, URL)).fetchone()
        if fetch is None or fetch["status_code"] != 200 or fetch["byte_len"] <= 0:
            failures.append("canonical HTTP-200 source fetch missing")
    ledger = public.execute("SELECT s.* FROM source_article_snapshots s JOIN traders t ON t.id=s.trader_id WHERE t.slug=? AND s.source_url=? AND s.owner=? ORDER BY s.id DESC LIMIT 1", (SLUG, URL, OWNER)).fetchone()
    if ledger is None:
        return {"ok": False, "failures": sorted(set(failures + ["complete article ledger missing"]))}
    try:
        manifest = object_json(ledger["manifest_json"])
        articles = manifest["articles"]
        if not isinstance(articles, list) or any(not isinstance(a, dict) for a in articles):
            raise ValueError("invalid articles")
        by_id = {a["article"]: a for a in articles}
    except (TypeError, ValueError, KeyError):
        return {"ok": False, "failures": ["invalid article manifest"]}
    if (not fresh(ledger["observed_at"]) or not same_instant(manifest.get("observed_at"), ledger["observed_at"])
            or manifest.get("trader_id") != ledger["trader_id"] or manifest.get("owner") != OWNER
            or manifest.get("source_url") != URL):
        failures.append("manifest scope/freshness mismatch")
    if step is not None and not gate.within(ledger["observed_at"], step["started_at"], step["finished_at"]):
        failures.append("manifest is not from latest completed step window")
    if len(articles) != 61 or len(by_id) != 61 or set(by_id) != set(expected):
        failures.append("reviewed 61-article partition mismatch")
    if numeric_ids | request_ids != set(expected) or numeric_ids & request_ids:
        failures.append("reviewed partition does not cover the 61 identities once")
    prices = public.execute("SELECT p.*,m.slug AS material,m.unit AS catalog_unit,c.updated_at AS pointer_updated_at FROM current_prices c JOIN prices p ON p.id=c.price_id JOIN materials m ON m.id=p.material_id WHERE c.trader_id=? AND p.source_url=?", (ledger["trader_id"], URL)).fetchall()
    indexed = {(p["material"], p["variant"]): p for p in prices}
    wanted_keys = set()
    grouped = {}
    numeric = requests = 0
    for ident, article in by_id.items():
        mapping = expected.get(ident)
        if mapping is None or (article.get("material"), article.get("variant")) != tuple(mapping):
            failures.append("article mapping differs from reviewed oracle")
            continue
        material, variant = mapping
        semantic = dict(article)
        semantic.pop("product_change_text", None)
        grouped.setdefault(material, []).append(semantic)
        is_request = article.get("request_only")
        if is_request is True:
            requests += 1
            if ident not in request_ids:
                failures.append("article partition differs from the reviewed partition")
            if article.get("price_eur_per_kg") is not None or article.get("tiers") != [] or article.get("minimum_for_upper_bound_kg") is not None or article.get("price_cell") != "auf Anfrage" or article.get("flat_quote", False):
                failures.append("request article contains numeric contract")
            if (material, variant) in indexed:
                failures.append("request article still has Current quote")
            continue
        if is_request is not False:
            failures.append("invalid request/numeric partition")
            continue
        numeric += 1
        if ident not in numeric_ids:
            failures.append("article partition differs from the reviewed partition")
        wanted_keys.add((material, variant))
        row = indexed.get((material, variant))
        if row is None:
            failures.append("numeric article Current missing")
            continue
        try:
            extra = object_json(row["extra_json"])
            source_price = article["price_eur_per_kg"]
            minimum = article["minimum_for_upper_bound_kg"]
            tiers = article["tiers"]
            if isinstance(tiers, list) and not tiers:
                # The reviewed flat price form: the page shows an upper price
                # and a minimum and no quantity ladder at all. The visible
                # upper bound and the visible minimum are the whole contract.
                valid_source = (ident in flat_ids
                                and isinstance(source_price, (int, float)) and not isinstance(source_price, bool)
                                and math.isfinite(source_price) and source_price > 0
                                and isinstance(minimum, (int, float)) and not isinstance(minimum, bool)
                                and math.isfinite(minimum) and minimum >= 0
                                and article.get("flat_quote") is True)
            else:
                valid_source = (isinstance(source_price, (int, float)) and not isinstance(source_price, bool)
                                and math.isfinite(source_price) and source_price > 0
                                and isinstance(minimum, (int, float)) and not isinstance(minimum, bool)
                                and math.isfinite(minimum) and minimum >= 0 and isinstance(tiers, list) and bool(tiers)
                                and tiers[0]["ab"] == 0 and tiers[-1]["ab"] == minimum
                                and tiers[-1]["preis"] == source_price
                                and not article.get("flat_quote", False))
                if valid_source:
                    valid_source = all(
                        isinstance(t, dict) and set(t) == {"ab", "preis"}
                        and isinstance(t["ab"], (int, float)) and not isinstance(t["ab"], bool)
                        and math.isfinite(t["ab"]) and t["ab"] >= 0
                        and isinstance(t["preis"], (int, float)) and not isinstance(t["preis"], bool)
                        and math.isfinite(t["preis"]) and t["preis"] > 0 for t in tiers)
                if valid_source:
                    valid_source = all(a["ab"] < b["ab"] and a["preis"] <= b["preis"] for a, b in zip(tiers, tiers[1:]))
            if not valid_source:
                raise ValueError("bad source terms")
            unit = row["catalog_unit"]
            if unit not in ("EUR/kg", "EUR/t"):
                raise ValueError("unproven catalog unit")
            amount = source_price * (1000 if unit == "EUR/t" else 1)
            if (not math.isfinite(amount) or row["price"] != amount or row["price_max"] != amount
                    or row["price_min"] is not None or row["unit"] != unit
                    or row["currency"] != "EUR" or row["price_kind"] != "upto" or row["confidence"] != 0.5):
                failures.append("normalized quote contract mismatch")
            if extra.get("snapshot_owner") != OWNER or extra.get("article") != semantic or extra.get("page_change_date") != manifest.get("page_change_date"):
                failures.append("Current article metadata differs from latest manifest")
        except (TypeError, ValueError, KeyError, IndexError):
            failures.append("invalid numeric metadata/tier contract")
        if (
            row["published_at"] is not None
            or row["valid_from"] is not None
            or row["valid_to"] is not None
            or row["source_type"] != "haendler_angabe"
            or row["published"] != 1
            # Die Frische der Beobachtung traegt der Current-Zeiger: der
            # MKM-Vertrag macht die Preis-Historie unveraenderlich, der
            # Zeitstempel der Zeile ist die ERSTE Beobachtung des Wertes.
            or not fresh(row["pointer_updated_at"])
            # Die Zeile darf nicht juenger sein als der Ledger ...
            or not gate.within(ledger["observed_at"], row["observed_at"])
            # ... und der Zeiger nicht aelter als die Beobachtung der Zeile.
            or not gate.within(row["pointer_updated_at"], row["observed_at"])
        ):
            failures.append("quote provenance/date/freshness mismatch")
    if (numeric, requests) != (expected_numeric, expected_requests):
        failures.append(f"article quote/request partition {numeric}/{requests} != {expected_numeric}/{expected_requests}")
    if set(indexed) != wanted_keys or len(prices) != numeric:
        failures.append("unexpected same-source Current keys; legacy alias or unproven leftovers require review")
    acceptances = public.execute("SELECT tm.*,m.slug AS material,o.source_url AS owner_source,o.owner,o.conditions AS owner_conditions,o.observed_at AS owner_at FROM trader_materials tm JOIN materials m ON m.id=tm.material_id LEFT JOIN article_acceptance_owners o ON o.trader_id=tm.trader_id AND o.material_id=tm.material_id WHERE tm.trader_id=?", (ledger["trader_id"],)).fetchall()
    acc_by_material = {a["material"]: a for a in acceptances}
    for material, members in grouped.items():
        row = acc_by_material.get(material)
        if row is None:
            failures.append("article-aware material acceptance missing")
            continue
        try:
            conditions = json.loads(row["conditions"])
        except (TypeError, ValueError):
            conditions = None
        if (conditions != sorted(members, key=lambda a: a["article"]) or row["accepts"] != 1
                or row["valid_from"] is not None or row["valid_to"] is not None
                or row["owner"] != OWNER or row["owner_source"] != URL
                or row["owner_conditions"] != row["conditions"]
                or not same_instant(row["observed_at"], ledger["observed_at"])
                or not same_instant(row["owner_at"], ledger["observed_at"])):
            failures.append("acceptance contract/ownership differs from latest manifest")
    return {"ok": not failures, "articles": len(articles), "numeric": numeric, "requests": requests,
            "current_count": len(prices), "failures": sorted(set(failures))}


def verify(public, internal, since, oracle_path=None):
    """Unbound API calls are data diagnostics only, never release evidence."""
    return _gate().diagnose(public, internal, since, (SLUG,), _check_data,
                            oracle_path=oracle_path)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--since", required=True, help="exact candidate_started_utc in release mode")
    parser.add_argument("--data-dir", type=Path, default=Path("/var/lib/schrott-mcp"))
    parser.add_argument("--diagnostic-only", action="store_true",
                        help="only check recorded data; no scheduler claim or release OK")
    parser.add_argument("--oracle", type=Path, default=ORACLE,
                        help="byte-pinned reviewed oracle (default: 18.12.2026)")
    args = parser.parse_args()
    if not args.diagnostic_only:
        failure = {"ok": False, "scheduler_verified": False, "mode": "release",
                   "failures": ["scheduler provenance unverified: protected rollout binding and verified "
                                "read-only observation required; shared observation API not integrated"]}
        print(json.dumps(failure, indent=2))
        return 2
    return _gate().run_cli(args, (SLUG,), _check_data, oracle_path=args.oracle)


if __name__ == "__main__":
    raise SystemExit(main())
