#!/usr/bin/env python3
"""Synthetic, stdlib-only tests. No production data, Rust build or repair runs."""

import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("verify-pur-bonn-cutover.py")
SPEC = importlib.util.spec_from_file_location("verify_pur_bonn_cutover", SCRIPT)
v = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(v)
ROLLOUT = "2026-12-09T07:59:59.999999999Z"
NOW = "2026-12-09T08:00:00.123456001Z"
PAGE = "2026-12-08T00:00:00+00:00"
SECRET = "SYNTHETIC_SECRET_MUST_NOT_BE_PRINTED"

PUBLIC_SCHEMA = """
CREATE TABLE traders(
    id INTEGER PRIMARY KEY, slug TEXT UNIQUE NOT NULL, name TEXT DEFAULT '',
    description TEXT DEFAULT '', phone TEXT DEFAULT '', dropoff_json TEXT DEFAULT '{}'
);
CREATE TABLE materials(id INTEGER PRIMARY KEY, slug TEXT UNIQUE NOT NULL);
CREATE TABLE prices(
    id INTEGER PRIMARY KEY AUTOINCREMENT, trader_id INTEGER NOT NULL,
    material_id INTEGER NOT NULL, variant TEXT NOT NULL DEFAULT '', price REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT 'EUR', unit TEXT NOT NULL DEFAULT 'EUR/kg',
    price_kind TEXT NOT NULL DEFAULT 'exact', price_min REAL, price_max REAL, confidence REAL,
    source_type TEXT NOT NULL DEFAULT 'unbekannt', published INTEGER NOT NULL DEFAULT 0,
    source_url TEXT NOT NULL DEFAULT '', observed_at TEXT NOT NULL, published_at TEXT,
    valid_from TEXT, valid_to TEXT, notes TEXT NOT NULL DEFAULT '',
    extra_json TEXT NOT NULL DEFAULT '{}', ingested_at TEXT NOT NULL
);
CREATE TABLE current_prices(
    trader_id INTEGER NOT NULL, material_id INTEGER NOT NULL, variant TEXT NOT NULL,
    price_id INTEGER NOT NULL, updated_at TEXT NOT NULL,
    PRIMARY KEY(trader_id, material_id, variant)
);
CREATE TABLE trader_materials(
    trader_id INTEGER NOT NULL, material_id INTEGER NOT NULL, accepts INTEGER NOT NULL,
    conditions TEXT NOT NULL, valid_from TEXT, valid_to TEXT, observed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL, PRIMARY KEY(trader_id, material_id)
);
CREATE TABLE article_acceptance_owners(trader_id INTEGER, material_id INTEGER);
CREATE TABLE source_article_snapshots(id INTEGER PRIMARY KEY, trader_id INTEGER);
CREATE TABLE accounts(secret TEXT);
CREATE TABLE keys(secret TEXT);
"""
LEDGER_SCHEMA = """
CREATE TABLE pur_bonn_cutovers(
    id INTEGER PRIMARY KEY CHECK(id=1), bonn_trader_id INTEGER NOT NULL,
    hannover_trader_id INTEGER, manifest_id TEXT NOT NULL, decided_at TEXT NOT NULL,
    disposition TEXT NOT NULL, preimage_json TEXT NOT NULL, latest_observed_at TEXT NOT NULL,
    latest_batch_json TEXT NOT NULL, current_state_json TEXT NOT NULL
);
CREATE TABLE pur_bonn_price_corrections(
    price_id INTEGER PRIMARY KEY, cutover_id INTEGER NOT NULL, correction_kind TEXT NOT NULL,
    reason TEXT NOT NULL, preimage_json TEXT NOT NULL
);
"""


def insert(conn, table, obj):
    keys = list(obj)
    conn.execute(
        f'INSERT INTO "{table}"(' + ",".join(f'"{key}"' for key in keys) + ") VALUES(" +
        ",".join("?" for _ in keys) + ")", [obj[key] for key in keys])


def connect(path):
    conn = sqlite3.connect(path)
    conn.row_factory = sqlite3.Row
    return conn


def state(conn):
    return {"bonn": v.branch(conn, 1438), "hannover": v.branch(conn, 1096)}


def fingerprint(conn, at):
    emitted = [p for p in v.branch(conn, 1438)["current"] if p["id"] not in v.RETAINED_IDS]
    return {
        "at": v.canonical_utc(at), "published": v.canonical_utc(PAGE),
        "prices": [[p["material_id"], p["price"], p["notes"]]
                   for p in sorted(emitted, key=lambda p: (p["material_slug"], p["variant"]))],
        "acceptances": [[mid, v.CONDITIONS.get(mid, "")] for mid in v.ACCEPTANCE_IDS],
    }


def sync_state(conn):
    conn.execute("UPDATE pur_bonn_cutovers SET current_state_json=?", (json.dumps(state(conn)),))


def make_before(path, manifest, *, preimage=None):
    conn = connect(path)
    with conn:
        conn.executescript(PUBLIC_SCHEMA)
        conn.executemany("INSERT INTO traders(id,slug) VALUES(?,?)",
                         [(1096, v.HANNOVER), (1438, v.BONN), (900000, "unrelated-canary")])
        conn.executemany("INSERT INTO materials(id,slug) VALUES(?,?)", sorted(v.SLUGS.items()))
        conn.execute("INSERT INTO accounts VALUES(?)", (SECRET,))
        conn.execute("INSERT INTO keys VALUES(?)", (SECRET,))
        if preimage is None:
            preimage = v.expected_legacy(manifest)
        for b in preimage.values():
            for image in b["current"]:
                insert(conn, "prices", v.price_only(image))
                insert(conn, "current_prices", dict(
                    trader_id=image["pointer_trader_id"], material_id=image["pointer_material_id"],
                    variant=image["pointer_variant"], price_id=image["price_id"],
                    updated_at=image["pointer_updated_at"]))
            for acceptance in b["acceptances"]:
                insert(conn, "trader_materials", acceptance)
        # These deliberately varied 65 older rows are SYNTHETIC, never claimed
        # as production history. Only the provided frozen baseline proves values.
        for i in range(65):
            p = v.price_only(preimage["bonn"]["current"][0])
            p.update(id=4000 + i, material_id=14, variant=f"synthetic-{i}", price=0.5 + i,
                     price_kind="range", price_min=0.1, price_max=100.0,
                     confidence=0.8, source_url=v.OLD_URL, currency="EUR",
                     observed_at="2026-09-29T00:00:00.000000001Z",
                     ingested_at="2026-09-29T00:00:00.000000002Z",
                     published_at=None, valid_from=None, valid_to=None,
                     notes=f"synthetic older history {i}; NOT production evidence",
                     extra_json='{"synthetic_history":true}')
            insert(conn, "prices", p)
        unrelated = v.price_only(preimage["bonn"]["current"][0])
        unrelated.update(id=200000, trader_id=900000, source_url="https://example.invalid/canary")
        insert(conn, "prices", unrelated)
    conn.close()


def apply_fixture(before_path, after_path, manifest, now=NOW, *, preimage=None):
    """Model the persisted contract; never invoke an application DB opener."""
    shutil.copyfile(before_path, after_path)
    conn = connect(after_path)
    with conn:
        conn.executescript(LEDGER_SCHEMA)
        if preimage is None:
            preimage = v.expected_legacy(manifest)
        mapped_keys = {(m[1], m[3]) for m in v.MAPPING}
        for branch in ("bonn", "hannover"):
            for p in preimage[branch]["current"]:
                retire = branch == "hannover" or (
                    (p["material_id"], p["variant"]) not in mapped_keys and p["id"] not in v.RETAINED_IDS)
                if retire:
                    kind = "misattributed_branch" if branch == "hannover" else "superseded_mapping"
                    insert(conn, "pur_bonn_price_corrections",
                           dict(price_id=p["id"], cutover_id=1, correction_kind=kind,
                                reason=v.REASONS[kind], preimage_json=json.dumps(p)))
                    conn.execute("DELETE FROM current_prices WHERE trader_id=? AND material_id=? AND variant=?",
                                 (p["trader_id"], p["material_id"], p["variant"]))
        conn.execute("DELETE FROM trader_materials WHERE trader_id=1096")
        for i, mapping in enumerate(v.MAPPING):
            old_id, mid, slug, variant, value, unit, label = mapping
            image = v.price_image(200001 + i, 1438, mid, variant, value, unit,
                                  v.source_note(label, value, unit, "08.12.2026"),
                                  now, PAGE, now)
            insert(conn, "prices", v.price_only(image))
            conn.execute("INSERT OR REPLACE INTO current_prices VALUES(?,?,?,?,?)",
                         (1438, mid, variant, image["id"], now))
        for mid in v.ACCEPTANCE_IDS:
            conn.execute("DELETE FROM trader_materials WHERE trader_id=1438 AND material_id=?", (mid,))
            insert(conn, "trader_materials", v.acceptance(1438, mid, v.CONDITIONS.get(mid, ""), now))
        insert(conn, "pur_bonn_cutovers", dict(
            id=1, bonn_trader_id=1438, hannover_trader_id=1096, manifest_id=manifest,
            decided_at=v.canonical_utc(now), disposition=v.DISPOSITION,
            preimage_json=json.dumps(preimage), latest_observed_at=v.canonical_utc(now),
            latest_batch_json=json.dumps(fingerprint(conn, now)),
            current_state_json=json.dumps(state(conn))))
    conn.close()


def refresh_fixture(path, at, changed_key=None):
    conn = connect(path)
    with conn:
        for mapping in v.MAPPING:
            old_id, mid, slug, variant, value, unit, label = mapping
            p = dict(conn.execute(
                "SELECT p.* FROM prices p JOIN current_prices c ON p.id=c.price_id "
                "WHERE c.trader_id=1438 AND c.material_id=? AND c.variant=?", (mid, variant)).fetchone())
            value = p["price"] + (0.1 if changed_key == (mid, variant) else 0)
            p.update(price=value, observed_at=at, ingested_at=at,
                     notes=v.source_note(label, value, unit, "08.12.2026"))
            if changed_key == (mid, variant):
                p["id"] = conn.execute("SELECT MAX(id)+1 FROM prices").fetchone()[0]
                insert(conn, "prices", p)
                conn.execute("UPDATE current_prices SET price_id=?,updated_at=? "
                             "WHERE trader_id=1438 AND material_id=? AND variant=?",
                             (p["id"], at, mid, variant))
            else:
                conn.execute("UPDATE prices SET observed_at=?,ingested_at=?,notes=? WHERE id=?",
                             (at, at, p["notes"], p["id"]))
        for mid in v.ACCEPTANCE_IDS:
            conn.execute("UPDATE trader_materials SET observed_at=?,updated_at=? "
                         "WHERE trader_id=1438 AND material_id=?", (at, at, mid))
        conn.execute("UPDATE pur_bonn_cutovers SET latest_observed_at=?,latest_batch_json=?",
                     (v.canonical_utc(at), json.dumps(fingerprint(conn, at))))
        sync_state(conn)
    conn.close()


class VerifierTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="pur-readonly-", dir="/tmp/opencode")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.before = self.root / "before public.db"
        # URI-sensitive characters must remain part of the filename, not options.
        self.after = self.root / "after?#mode=rw.db"
        self.manifest = "pur-bonn-20261209-v1"
        make_before(self.before, self.manifest)
        apply_fixture(self.before, self.after, self.manifest)

    def invoke(self, before=None, after=None, rollout=ROLLOUT, extra=()):
        args = ["--db", str(after or self.after), "--before-db", str(before or self.before),
                "--rollout-at", rollout, *extra]
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            code = v.main(args)
        self.assertEqual(stderr.getvalue(), "")
        self.assertEqual(len(stdout.getvalue().splitlines()), 1)
        self.assertNotIn(SECRET, stdout.getvalue())
        self.assertNotIn(str(self.root), stdout.getvalue())
        result = json.loads(stdout.getvalue())
        self.assertFalse(result["predeploy_approval"])
        self.assertEqual(result["purpose"], "postrollout_public_data_evidence_only")
        self.assertEqual(code, 0 if result["status"] == "pass" else 1)
        return result

    def assert_rejected(self, error=None, **kwargs):
        result = self.invoke(**kwargs)
        self.assertEqual(result["status"], "fail")
        self.assertNotIn("counts", result)
        if error is not None:
            self.assertEqual(result["error"], error)
        return result

    def edit(self, sql, args=(), sync=False, path=None):
        conn = connect(path or self.after)
        with conn:
            conn.execute(sql, args)
            if sync:
                sync_state(conn)
        conn.close()

    def test_valid_v1_and_all_116_originals(self):
        result = self.invoke()
        self.assertEqual(result["status"], "pass")
        c = result["counts"]
        self.assertEqual(c["unchanged_original_price_rows"], 116)
        self.assertEqual(c["unchanged_captured_price_rows"], 51)
        self.assertEqual(c["older_bonn_rows_verified_from_backup"], 65)
        self.assertEqual(c["bonn_current_prices"], 27)
        self.assertEqual(c["hannover_current_prices"], 0)
        self.assertEqual(c["bonn_typed_acceptances"], 24)
        self.assertEqual(c["bonn_retained_legacy_acceptances"], 3)
        self.assertEqual(c["misattributed_branch_corrections"], 25)
        self.assertEqual(c["superseded_mapping_corrections"], 10)
        self.assertEqual(c["bonn_history"], 116)
        self.assertEqual(c["hannover_history"], 25)
        self.assertTrue(result["read_only"])
        self.assertTrue(result["single_snapshot_per_database"])
        self.assertTrue(all(type(value) is int for value in c.values()))

    def test_valid_v2(self):
        manifest = "pur-bonn-20261209-v2"
        before, after = self.root / "v2-before.db", self.root / "v2-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest)
        self.assertEqual(self.invoke(before=before, after=after)["status"], "pass")

    def test_valid_v3_timestamp_only_reviewed_refresh(self):
        manifest = "pur-bonn-20261209-v3"
        before, after = self.root / "v3-before.db", self.root / "v3-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-09T12:00:00.123456001Z")
        result = self.invoke(before=before, after=after, rollout="2026-12-09T11:59:59.999999999Z")
        self.assertEqual(result["status"], "pass")
        self.assertEqual(result["counts"]["unchanged_original_price_rows"], 116)

    def test_later_refresh_and_changed_price_preserve_original_history(self):
        refresh_fixture(self.after, "2026-12-09T09:00:00.000000001+00:00")
        self.assertEqual(self.invoke()["counts"]["new_contract_observations"], 25)
        refresh_fixture(self.after, "2026-12-09T10:00:00Z", changed_key=(5, ""))
        result = self.invoke()
        self.assertEqual(result["status"], "pass")
        self.assertEqual(result["counts"]["new_contract_observations"], 26)
        self.assertEqual(result["counts"]["bonn_history"], 117)

    def test_valid_v4_timestamp_only_reviewed_refresh(self):
        manifest = "pur-bonn-20261209-v4"
        before, after = self.root / "v4-before.db", self.root / "v4-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-09T18:00:00.123456001Z")
        result = self.invoke(before=before, after=after, rollout="2026-12-09T17:59:59.999999999Z")
        self.assertEqual(result["status"], "pass")
        self.assertEqual(result["counts"]["unchanged_original_price_rows"], 116)

    def test_valid_v5_december9_timestamp_after_midnight_cutover(self):
        manifest = "pur-bonn-20261209-v5"
        self.assertEqual(v.LEGACY_TIMES[manifest], "2026-12-09T21:25:51.358612688+00:00")
        self.assertNotIn("pur-bonn-20261210-v5", v.LEGACY_TIMES)
        before, after = self.root / "v5-before.db", self.root / "v5-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-10T00:30:00.123456001Z")
        result = self.invoke(before=before, after=after, rollout="2026-12-10T00:29:59.999999999Z")
        self.assertEqual(result["status"], "pass")
        self.assertEqual(result["counts"]["unchanged_original_price_rows"], 116)

    def test_v5_rejects_mixed_and_unknown_neighbouring_preimages(self):
        manifest = "pur-bonn-20261209-v5"
        before, after = self.root / "v5-before.db", self.root / "v5-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-10T00:30:00.123456001Z")
        for case in ("mixed", "minus_1ns", "plus_1ns"):
            with self.subTest(case=case):
                preimage = v.expected_legacy(manifest)
                if case == "mixed":
                    preimage["hannover"]["acceptances"][0]["updated_at"] = v.LEGACY_TIMES["pur-bonn-20261209-v4"]
                else:
                    stamp = ("2026-12-09T21:25:51.358612687+00:00" if case == "minus_1ns"
                             else "2026-12-09T21:25:51.358612689+00:00")
                    for price in preimage["hannover"]["current"]:
                        price["observed_at"] = price["ingested_at"] = stamp
                    for acceptance in preimage["hannover"]["acceptances"]:
                        acceptance["observed_at"] = acceptance["updated_at"] = stamp
                self.edit("UPDATE pur_bonn_cutovers SET preimage_json=?",
                          (json.dumps(preimage),), path=after)
                self.assert_rejected("legacy_preimage_mismatch", before=before, after=after,
                                     rollout="2026-12-10T00:29:59.999999999Z")

    def test_valid_v6_reviewed_refresh_preserves_history(self):
        manifest = "pur-bonn-20261217-v6"
        self.assertEqual(v.LEGACY_TIMES[manifest], "2026-12-17T23:22:39.930298563+00:00")
        before, after = self.root / "v6-before.db", self.root / "v6-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-18T02:00:00.123456001Z")
        result = self.invoke(before=before, after=after, rollout="2026-12-18T01:59:59.999999999Z")
        self.assertEqual(result["status"], "pass")
        self.assertEqual(result["counts"]["unchanged_original_price_rows"], 116)

    def test_v6_rejects_mixed_unknown_and_adjacent_nanosecond_preimages(self):
        manifest = "pur-bonn-20261217-v6"
        before, after = self.root / "v6-before.db", self.root / "v6-after.db"
        make_before(before, manifest)
        apply_fixture(before, after, manifest, now="2026-12-18T02:00:00.123456001Z")
        for case in ("mixed", "minus_1ns", "plus_1ns", "unknown"):
            with self.subTest(case=case):
                preimage = v.expected_legacy(manifest)
                if case == "mixed":
                    preimage["hannover"]["acceptances"][0]["updated_at"] = v.LEGACY_TIMES["pur-bonn-20261209-v5"]
                else:
                    stamp = {
                        "minus_1ns": "2026-12-17T23:22:39.930298562+00:00",
                        "plus_1ns": "2026-12-17T23:22:39.930298564+00:00",
                        "unknown": "2026-12-17T23:22:40+00:00",
                    }[case]
                    for price in preimage["hannover"]["current"]:
                        price["observed_at"] = price["ingested_at"] = stamp
                    for acceptance in preimage["hannover"]["acceptances"]:
                        acceptance["observed_at"] = acceptance["updated_at"] = stamp
                self.edit("UPDATE pur_bonn_cutovers SET preimage_json=?",
                          (json.dumps(preimage),), path=after)
                self.assert_rejected("legacy_preimage_mismatch", before=before, after=after,
                                     rollout="2026-12-18T01:59:59.999999999Z")

    def v7_fixture(self, case, stamp, *, mixed=False):
        # Construct both databases from v6 plus the captured delta, independently
        # of the verifier's v7 entry. Even rejected pairs agree with each other.
        manifest = "pur-bonn-20261218-v7"
        preimage = v.expected_legacy("pur-bonn-20261217-v6")
        for price in preimage["hannover"]["current"]:
            price["observed_at"] = price["ingested_at"] = stamp
        for acceptance in preimage["hannover"]["acceptances"]:
            acceptance["observed_at"] = acceptance["updated_at"] = stamp
        if mixed:
            preimage["hannover"]["acceptances"][0]["updated_at"] = "2026-12-17T23:22:39.930298563+00:00"
        before, after = self.root / f"{case}-before.db", self.root / f"{case}-after.db"
        make_before(before, manifest, preimage=preimage)
        apply_fixture(before, after, manifest, now="2026-12-18T07:00:00Z", preimage=preimage)
        return dict(before=before, after=after, rollout="2026-12-18T06:59:59.999999999Z")

    def test_v7_requires_preservation_of_all_originals(self):
        pair = self.v7_fixture("exact", "2026-12-18T05:26:32.853012100+00:00")
        result = self.invoke(**pair)
        self.assertEqual(result["status"], "pass", result)
        self.assertEqual(result["counts"]["unchanged_original_price_rows"], 116)
        self.assertEqual(result["counts"]["older_bonn_rows_verified_from_backup"], 65)
        self.edit("UPDATE prices SET price=price+1 WHERE id=4000", path=pair["after"])
        self.assert_rejected("original_price_history_changed", **pair)

    def test_v7_rejects_mixed_unknown_and_adjacent_nanosecond_preimages(self):
        for case, stamp in (
            ("mixed", "2026-12-18T05:26:32.853012100+00:00"),
            ("minus_1ns", "2026-12-18T05:26:32.853012099+00:00"),
            ("plus_1ns", "2026-12-18T05:26:32.853012101+00:00"),
            ("unknown", "2026-12-18T05:26:33+00:00"),
        ):
            with self.subTest(case=case):
                pair = self.v7_fixture(case, stamp, mixed=case == "mixed")
                self.assert_rejected("legacy_preimage_mismatch", **pair)

    def test_manifest_full_rows_match_rust_contract(self):
        source = (SCRIPT.parent.parent / "crates/store/src/public/pur_bonn.rs").read_text()
        compact = json.loads(re.search(r'const LEGACY_ROWS: &str = r#"(.*?)"#;', source, re.S)[1])
        for manifest in v.LEGACY_TIMES:
            self.assertRegex(source, r'manifest_id\s*=\s*"' + re.escape(manifest) + r'"')
            self.assertIn('"' + v.LEGACY_TIMES[manifest] + '"', source)
            for branch, values in compact.items():
                images = v.expected_legacy(manifest)[branch]["current"]
                actual = [[p["id"], p["material_id"], p["material_slug"], p["variant"],
                           p["price"], p["unit"], p["notes"], p["pointer_updated_at"]] for p in images]
                expected = [[pid, mid, slug, variant, float(value), unit, note, at]
                            for pid, mid, slug, variant, value, unit, note, at in values]
                self.assertTrue(v.same(actual, expected))

    def test_utc_microsecond_vs_nanosecond_cutoff(self):
        # .123456001 is strictly after .123456, not equal after truncation.
        self.assertEqual(self.invoke(rollout="2026-12-09T08:00:00.123456+00:00")["status"], "pass")
        self.assert_rejected("postrollout_cutoff_not_met", rollout="2026-12-09T08:00:00.123456001+00:00")
        self.assert_rejected("postrollout_cutoff_not_met", rollout="2026-12-09T08:00:00.123456002Z")
        self.assertLess(v.utc_key("2026-12-09T08:00:00.999999999Z"),
                        v.utc_key("2026-12-09T08:00:01Z"))

    def test_invalid_non_utc_and_overprecision_cutoffs_never_echo_input(self):
        for timestamp in (
            "2026-12-09T08:00:00+01:00", "2026-12-09T08:00:00-00:00",
            "2026-12-09T08:00:00.1234567890Z", "2026-02-30T00:00:00Z",
            "2026-12-09T24:00:00Z", "2026-12-09T08:00:60Z", SECRET,
        ):
            with self.subTest(timestamp=timestamp):
                self.assert_rejected("invalid_rollout_at", rollout=timestamp)

    def test_stale_cutover_or_latest_before_decision(self):
        self.assert_rejected("postrollout_cutoff_not_met", rollout="2026-12-09T09:00:00Z")
        self.edit("UPDATE pur_bonn_cutovers SET latest_observed_at=?",
                  ("2026-12-09T08:00:00.123456000+00:00",))
        self.assert_rejected("postrollout_cutoff_not_met")

    def test_required_backup_and_rollout_arguments(self):
        for args in ([], ["--before-db", str(self.before)], ["--rollout-at", ROLLOUT]):
            with self.subTest(args=args):
                stdout = io.StringIO()
                with contextlib.redirect_stdout(stdout):
                    code = v.main(args)
                self.assertEqual(code, 1)
                self.assertEqual(json.loads(stdout.getvalue())["error"], "invalid_arguments")

    def test_no_database_creation_for_missing_paths(self):
        missing_after, missing_before = self.root / "missing-after.db", self.root / "missing-before.db"
        self.assert_rejected("public_database_missing", after=missing_after)
        self.assert_rejected("before_database_missing", before=missing_before)
        self.assertFalse(missing_after.exists())
        self.assertFalse(missing_before.exists())
        self.assert_rejected("public_database_missing", after=self.root)

    def test_same_file_and_symlink_and_hardlink_baselines_refused(self):
        self.assert_rejected("before_database_is_after_database", before=self.after)
        symlink, hardlink = self.root / "alias-sym.db", self.root / "alias-hard.db"
        symlink.symlink_to(self.after)
        hardlink.hardlink_to(self.after)
        self.assert_rejected("before_database_is_after_database", before=symlink)
        self.assert_rejected("before_database_is_after_database", before=hardlink)

    def test_completed_cutover_baseline_refused(self):
        completed = self.root / "already-cut-over.db"
        shutil.copyfile(self.after, completed)
        self.assert_rejected("before_database_already_cut_over", before=completed)

    def test_before_can_have_empty_ledger_schema_but_no_completed_cutover(self):
        conn = connect(self.before)
        conn.executescript(LEDGER_SCHEMA)
        conn.close()
        self.assertEqual(self.invoke()["status"], "pass")

    def test_baseline_must_have_exact_legacy_history_counts(self):
        self.edit("DELETE FROM prices WHERE id=4000", path=self.before)
        self.assert_rejected("unexpected_before_history_counts")

    def test_baseline_current_preimage_must_match_after_ledger(self):
        self.edit("UPDATE trader_materials SET conditions=? WHERE trader_id=1096 AND material_id=3",
                  ("independent earlier evidence",), path=self.before)
        self.assert_rejected("before_database_preimage_mismatch")

    def test_fresh_database_manifest_is_not_real_rollout_approval(self):
        self.edit("UPDATE pur_bonn_cutovers SET manifest_id='pur-bonn-fresh-v1'")
        self.assert_rejected("legacy_manifest_required")

    def test_wrong_current_counts_and_hannover_acceptance_resurrection(self):
        cases = [
            "DELETE FROM current_prices WHERE trader_id=1438 AND material_id=3 AND variant=''",
            "INSERT INTO current_prices VALUES(1096,3,'',188083,'2026-12-09T10:00:00Z')",
            "DELETE FROM trader_materials WHERE trader_id=1438 AND material_id=3",
            "INSERT INTO trader_materials VALUES(1096,3,1,'',NULL,NULL,'2026-12-09T10:00:00Z','2026-12-09T10:00:00Z')",
        ]
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for sql in cases:
            with self.subTest(sql=sql):
                shutil.copyfile(clean, self.after)
                self.edit(sql)
                self.assert_rejected()

    def test_every_original_price_column_is_verified_including_older_65(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        changes = {
            "id": 888888, "trader_id": 1096, "material_id": 3, "variant": "mutated",
            "price": 0.6, "currency": "USD", "unit": "EUR/kg", "price_kind": "exact",
            "price_min": None, "price_max": 99.0, "confidence": None,
            "source_type": "foreign", "published": 0, "source_url": "https://example.invalid/mutated",
            "observed_at": "2026-09-30T00:00:00Z", "published_at": "2026-09-28T00:00:00Z",
            "valid_from": "2026-09-28T00:00:00Z", "valid_to": "2026-09-30T00:00:00Z",
            "notes": SECRET, "extra_json": "{}", "ingested_at": "2026-09-30T00:00:00Z",
        }
        self.assertEqual(set(changes), v.PRICE_COLUMNS)
        for column, value in changes.items():
            with self.subTest(column=column):
                shutil.copyfile(clean, self.after)
                self.edit(f'UPDATE prices SET "{column}"=? WHERE id=4000', (value,), sync=True)
                self.assert_rejected("original_price_history_changed")

    def test_deleted_or_reassigned_originals_cannot_hide_behind_scope_filter(self):
        self.edit("UPDATE prices SET trader_id=900000,source_url='https://example.invalid/moved' WHERE id=4000",
                  sync=True)
        self.assert_rejected("original_price_history_changed")

    def test_new_history_cannot_be_backdated_into_uncaptured_65(self):
        self.edit("UPDATE prices SET observed_at='2026-09-30T00:00:00Z',"
                  "ingested_at='2026-09-30T00:00:00Z' WHERE id=200001", sync=True)
        self.assert_rejected("contract_observation_outside_ledger")

    def test_deleted_old_row_replaced_with_forged_old_row_is_not_count_proof(self):
        self.edit("UPDATE prices SET id=888888 WHERE id=4000", sync=True)
        self.assert_rejected("original_price_history_changed")

    def test_foreign_source_owner_in_current_or_noncurrent_history_refused(self):
        self.edit("UPDATE prices SET source_url=? WHERE id=200000", (v.URL,))
        self.assert_rejected("foreign_pur_source_owner")

    def test_newer_external_state_not_erased_or_accepted(self):
        self.edit("UPDATE prices SET observed_at='2026-12-09T10:00:00.000000001Z',"
                  "ingested_at='2026-12-09T10:00:00.000000001Z' WHERE id=200001")
        self.assert_rejected("external_public_state_change")
        conn = connect(self.after)
        with conn:
            sync_state(conn)
        conn.close()
        self.assert_rejected("contract_observation_outside_ledger")

    def test_foreign_pointers_to_emitted_and_retained_bonn_current_prices_fail(self):
        for price_id in (200001, 123554, 123563):
            with self.subTest(price_id=price_id):
                self.edit("INSERT OR REPLACE INTO current_prices VALUES(900000,3,'',?,?)",
                          (price_id, NOW))
                self.assert_rejected("shared_bonn_current_price")

    def test_unrelated_current_price_outside_bonn_remains_allowed(self):
        self.edit("INSERT INTO current_prices VALUES(900000,3,'',200000,?)", (NOW,))
        self.assertEqual(self.invoke()["status"], "pass")

    def test_retained_specific_pointers_cannot_be_replaced_even_with_synced_postimage(self):
        self.edit("UPDATE current_prices SET price_id=123553 WHERE trader_id=1438 AND material_id=3 "
                  "AND variant='Bremsscheiben'", sync=True)
        self.assert_rejected("retained_old_pointers_changed")

    def test_final_acceptance_conditions_and_three_legacy_keys_are_guarded(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for mid in (2, 532, 544, 3, 9, 14, 17):
            with self.subTest(material=mid):
                shutil.copyfile(clean, self.after)
                self.edit("UPDATE trader_materials SET conditions=? WHERE trader_id=1438 AND material_id=?",
                          ("mutated", mid), sync=True)
                self.assert_rejected("legacy_acceptance_keys_changed" if mid in (9, 14, 17)
                          else "typed_acceptance_payload_mismatch")

    def test_typed_acceptance_not_rejection_or_nonnull_validity(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for column, value in (("accepts", 0), ("valid_from", "2026-12-09T00:00:00Z"),
                              ("updated_at", "2026-12-09T10:00:00Z")):
            with self.subTest(column=column):
                shutil.copyfile(clean, self.after)
                self.edit(f"UPDATE trader_materials SET {column}=? WHERE trader_id=1438 AND material_id=3",
                          (value,), sync=True)
                self.assert_rejected("typed_acceptance_payload_mismatch")

    def test_price_metadata_mapping_source_amount_unit_and_note_date_are_guarded(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for column, value in (
            ("currency", "USD"), ("unit", "EUR/kg"), ("source_url", "https://example.invalid/foreign"),
            ("published", 0), ("confidence", 0.9), ("price_kind", "range"),
            ("price_min", 0.1), ("extra_json", "{}"), ("valid_to", "2026-12-10T00:00:00Z"),
            ("notes", "FE-Guss (170.000 EUR/t; Stand 23.11.2026)"), ("price", 171.0),
            ("published_at", "2026-12-08T01:00:00Z"),
        ):
            with self.subTest(column=column):
                shutil.copyfile(clean, self.after)
                self.edit(f"UPDATE prices SET {column}=? WHERE id=200001", (value,), sync=True)
                self.assert_rejected()

    def test_full_relational_corrections_preimages_reasons_owners_and_counts(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        mutations = [
            ("DELETE FROM pur_bonn_price_corrections WHERE price_id=188083", (), "unexpected_correction_count"),
            ("UPDATE pur_bonn_price_corrections SET cutover_id=2 WHERE price_id=188083", (), "relational_correction_mismatch"),
            ("UPDATE pur_bonn_price_corrections SET correction_kind='superseded_mapping' WHERE price_id=188083", (), "relational_correction_mismatch"),
            ("UPDATE pur_bonn_price_corrections SET reason=? WHERE price_id=188083", (SECRET,), "relational_correction_mismatch"),
            ("UPDATE pur_bonn_price_corrections SET preimage_json='{}' WHERE price_id=188083", (), "relational_correction_mismatch"),
            ("UPDATE pur_bonn_price_corrections SET price_id=200001 WHERE price_id=188083", (), "relational_correction_mismatch"),
        ]
        for sql, args, error in mutations:
            with self.subTest(sql=sql):
                shutil.copyfile(clean, self.after)
                self.edit(sql, args)
                self.assert_rejected(error)

    def test_ledger_preimage_postimage_and_latest_batch_fingerprint_are_guarded(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for column, error in (
            ("preimage_json", "legacy_preimage_mismatch"),
            ("current_state_json", "external_public_state_change"),
            ("latest_batch_json", "latest_batch_fingerprint_mismatch"),
        ):
            with self.subTest(column=column):
                shutil.copyfile(clean, self.after)
                self.edit(f"UPDATE pur_bonn_cutovers SET {column}='{{}}'")
                self.assert_rejected(error)

    def test_json_duplicate_keys_boolean_in_integer_payload_and_nonfinite_rejected(self):
        self.edit("UPDATE pur_bonn_cutovers SET latest_batch_json=?", ('{"at":1,"at":2}',))
        self.assert_rejected("invalid_ledger_json")
        for value in ('{"at":NaN}', SECRET):
            self.edit("UPDATE pur_bonn_cutovers SET latest_batch_json=?", (value,))
            self.assert_rejected("invalid_ledger_json")
        self.assertFalse(v.same({"accepts": True}, {"accepts": 1}))
        self.assertFalse(v.same(1.0, 1))
        self.assertFalse(v.same(1.4000000000000001, 1.4))

    def test_missing_tables_and_schema_extensions_fail_without_migration(self):
        clean = self.root / "clean.db"
        shutil.copyfile(self.after, clean)
        for sql in ("DROP TABLE pur_bonn_cutovers", "DROP TABLE prices",
                    "ALTER TABLE prices ADD COLUMN unreviewed_column TEXT"):
            with self.subTest(sql=sql):
                shutil.copyfile(clean, self.after)
                self.edit(sql)
                before_hash = hashlib.sha256(self.after.read_bytes()).digest()
                self.assert_rejected()
                self.assertEqual(hashlib.sha256(self.after.read_bytes()).digest(), before_hash)
        # An untouched old schema is expected RED; this is not a build gate.
        old_schema = self.root / "old-schema.db"
        shutil.copyfile(self.before, old_schema)
        self.assert_rejected("postrollout_schema_missing_or_not_table", after=old_schema)

    def test_seed_trader_description_phone_and_services_are_not_whole_row_compared(self):
        self.edit("UPDATE traders SET name='seed name',description='seed description',phone='123',"
                  "dropoff_json='{\"seed\":true}' WHERE id IN (1438,1096)")
        self.assertEqual(self.invoke()["status"], "pass")

    def test_read_only_file_hashes_and_no_added_files_on_success_or_failure(self):
        hashes = {p: hashlib.sha256(p.read_bytes()).digest() for p in (self.before, self.after)}
        files = set(self.root.iterdir())
        self.assertEqual(self.invoke()["status"], "pass")
        self.assert_rejected("postrollout_cutoff_not_met", rollout=NOW)
        self.assertEqual(set(self.root.iterdir()), files)
        for path, digest in hashes.items():
            self.assertEqual(hashlib.sha256(path.read_bytes()).digest(), digest)

    def test_uri_mode_ro_query_only_and_authorizer_block_writes_private_reads_and_attach(self):
        for path in (self.before, self.after):
            with self.subTest(path=path):
                conn = v.open_read_only(path)
                try:
                    self.assertTrue(conn.in_transaction)
                    self.assertEqual(conn.execute("PRAGMA query_only").fetchone()[0], 1)
                    for sql in ("UPDATE prices SET price=0", "CREATE TABLE bad(x)",
                                "DELETE FROM traders", "PRAGMA query_only=OFF",
                                "SELECT secret FROM accounts", "SELECT secret FROM keys",
                                "ATTACH DATABASE ':memory:' AS other"):
                        with self.assertRaises(sqlite3.DatabaseError, msg=sql):
                            conn.execute(sql)
                    conn.set_authorizer(None)
                    conn.execute("PRAGMA query_only=OFF")
                    # Disabling the connection-only guard still cannot defeat mode=ro.
                    with self.assertRaises(sqlite3.OperationalError):
                        conn.execute("UPDATE prices SET price=0")
                finally:
                    conn.rollback()
                    conn.close()

    def test_all_live_evidence_uses_one_read_snapshot_even_if_writer_advances(self):
        writer = connect(self.after)
        writer.execute("PRAGMA journal_mode=WAL")
        conn, before_conn = v.open_read_only(self.after), v.open_read_only(self.before)
        try:
            v.check_schema(conn)  # Pin the live snapshot before external mutation.
            with writer:
                insert(writer, "trader_materials",
                       v.acceptance(1096, 3, "new independent evidence", "2026-12-09T11:00:00Z"))
            counts = v.verify_snapshot(conn, before_conn, v.utc_key(ROLLOUT))
            self.assertEqual(counts["hannover_acceptances"], 0)
        finally:
            for db in (conn, before_conn):
                db.rollback()
                db.close()
            writer.close()
        self.assert_rejected("unexpected_acceptance_counts")  # A fresh snapshot sees the external write.

    def test_baseline_also_uses_one_read_snapshot_for_full_history(self):
        writer = connect(self.before)
        writer.execute("PRAGMA journal_mode=WAL")
        conn, before_conn = v.open_read_only(self.after), v.open_read_only(self.before)
        try:
            v.baseline_snapshot(before_conn)
            with writer:
                writer.execute("UPDATE prices SET notes=? WHERE id=4000", (SECRET,))
            self.assertEqual(v.verify_snapshot(conn, before_conn, v.utc_key(ROLLOUT))[
                "unchanged_original_price_rows"], 116)
        finally:
            for db in (conn, before_conn):
                db.rollback()
                db.close()
            writer.close()
        self.assert_rejected("original_price_history_changed")

    def test_cli_subprocess_emits_only_aggregate_json(self):
        result = subprocess.run(
            [sys.executable, "-B", str(SCRIPT), "--db", str(self.after),
             "--before-db", str(self.before), "--rollout-at", ROLLOUT],
            capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stderr, "")
        output = json.loads(result.stdout)
        self.assertEqual(output["status"], "pass")
        for forbidden in (SECRET, v.BONN, v.HANNOVER, "source_url", "notes", "preimage_json"):
            self.assertNotIn(forbidden, result.stdout)


if __name__ == "__main__":
    unittest.main()
