"""Private migration rehearsal on synthetic, serialized v19 images only."""

from contextlib import contextmanager
import json
from pathlib import Path
import sqlite3
import sys
import unittest
from unittest.mock import patch

from test_probe_orphan_acceptances import MATERIALS, OLD, images, pin


DML = r"(?i)\b(?:DELETE|UPDATE|INSERT|REPLACE)\b"


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def receipt(before, archive, after):
    return pin(canonical({"format": "schrott-mcp/orphan-acceptances/receipt/v1",
                          "before_sha256": pin(before), "archive_sha256": pin(archive),
                          "after_sha256": pin(after)}))


class RehearsalTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
        try:
            from scripts.release import probe_orphan_acceptances, rehearse_orphan_acceptances
        finally:
            sys.path.pop(0)
        cls.probe = probe_orphan_acceptances
        cls.migration = rehearse_orphan_acceptances
        cls.before, cls.cleaned = images()
        cls.archive = cls.migration.prepare_private_archive(cls.before, before_sha256=pin(cls.before))

    def rehearse(self, **overrides):
        inputs = dict(before=self.before, current=self.before, before_sha256=pin(self.before),
                      archive=self.archive, archive_sha256=pin(self.archive))
        return self.migration.rehearse_private_migration(**{**inputs, **overrides})

    @contextmanager
    def trace_sql(self):
        connect = sqlite3.connect
        statements = []

        def traced(database, *args, **kwargs):
            self.assertEqual(database, ":memory:")
            db = connect(database, *args, **kwargs)
            db.set_trace_callback(statements.append)
            return db

        with patch.object(sqlite3, "connect", traced):
            yield statements

    def test_archive_contains_exact_ordered_full_rows_and_source_pin(self):
        self.assertIs(type(self.archive), bytes)
        self.assertEqual(self.archive, canonical({
            "format": "schrott-mcp/orphan-acceptances/rows/v1",
            "before_sha256": pin(self.before),
            "columns": ["rowid", "trader_id", "material_id", "accepts", "conditions", "valid_from",
                        "valid_to", "observed_at", "updated_at"],
            "rows": [[rowid, 15757, mid, 1, "", None, None, OLD, OLD]
                     for rowid, (mid, _) in enumerate(MATERIALS, 1070)],
        }))

    def test_archive_requires_pinned_eligible_source_not_just_historical_rows(self):
        uncovered, _ = images(before_sql="DELETE FROM trader_materials WHERE trader_id=434 AND material_id=13")
        with self.assertRaises(ValueError):
            self.migration.prepare_private_archive(self.before, before_sha256=pin(self.cleaned))
        for raw in (self.cleaned, uncovered):
            with self.subTest(digest=pin(raw)), self.assertRaises(ValueError):
                self.migration.prepare_private_archive(raw, before_sha256=pin(raw))

    def test_unrelated_change_invalidates_current_and_previously_saved_archive(self):
        other, _ = images(before_sql="UPDATE prices SET price=12 WHERE id=101")
        archive = self.migration.prepare_private_archive(other, before_sha256=pin(other))
        self.assertEqual(json.loads(archive)["rows"], json.loads(self.archive)["rows"])
        self.assertNotEqual(archive, self.archive)
        with self.assertRaises(ValueError):
            self.rehearse(current=other)
        with self.assertRaises(ValueError):
            self.rehearse(before=other, current=other, before_sha256=pin(other))

    def test_repinned_reformatted_or_edited_archive_is_not_the_original(self):
        doc = json.loads(self.archive)
        pretty = json.dumps(doc, indent=2).encode()
        doc["rows"][0][3] = True  # Equal to 1 in Python, not the archived integer.
        changed_type = canonical(doc)
        doc["rows"][0][3] = 1
        doc["rows"][-1][4] = "changed"
        for raw in (pretty, changed_type, canonical(doc)):
            with self.subTest(digest=pin(raw)), self.assertRaises(ValueError):
                self.rehearse(archive=raw, archive_sha256=pin(raw))

    def test_rollback_then_only_expected_delta_and_read_only_repeat(self):
        with self.trace_sql() as first_sql:
            after, first = self.rehearse()
        self.assertRegex("\n".join(first_sql), r"(?is)\bDELETE\b.*\bROLLBACK\b.*\bDELETE\b.*\bCOMMIT\b")
        self.assertIs(type(after), bytes)
        # Recheck preservation of all other rows, including rowids and storage classes.
        transition = self.probe.verify_private_transition(
            self.before, after, before_sha256=pin(self.before), after_sha256=pin(after))
        self.assertEqual(first["transition"], transition)
        self.assertEqual(transition["rows_after"]["trader_materials"], 26)
        self.assertEqual(first["removed_this_run"], 24)
        self.assertIs(first["rollback_verified_this_run"], True)
        self.assertEqual(first["receipt_sha256"], receipt(self.before, self.archive, after))
        self.assertIs(first["release_authorized"], False)

        with self.trace_sql() as repeat_sql:
            same, repeat = self.rehearse(current=after, completed_receipt_sha256=first["receipt_sha256"])
        self.assertTrue(repeat_sql)
        self.assertNotRegex("\n".join(repeat_sql), DML)
        self.assertEqual(same, after)
        self.assertEqual(repeat["receipt_sha256"], first["receipt_sha256"])
        self.assertEqual(repeat["removed_this_run"], 0)
        self.assertIs(repeat["rollback_verified_this_run"], False)
        self.assertIs(repeat["release_authorized"], False)

    def test_incomplete_removal_rolls_back_without_commit_or_retry(self):
        # Simulate one missing match despite a valid archive and initial image.
        partial = self.migration._DELETE + " AND rowid<>1070"
        with patch.object(self.migration, "_DELETE", partial), self.trace_sql() as statements:
            with self.assertRaisesRegex(ValueError, "unexpected_removal"):
                self.rehearse()
        self.assertIn("ROLLBACK", statements)
        self.assertNotIn("COMMIT", statements)
        self.assertEqual(statements.count("BEGIN IMMEDIATE"), 1)

    def test_pins_and_immutable_inputs_required_on_both_paths(self):
        after, result = self.rehearse()
        for current, completed in ((self.before, None), (after, result["receipt_sha256"])):
            inputs = dict(current=current, completed_receipt_sha256=completed)
            for field, invalid in (
                ("before", memoryview(self.before)), ("current", bytearray(current)),
                ("archive", bytearray(self.archive)), ("before_sha256", pin(after)),
                ("archive_sha256", pin(self.before)), ("archive_sha256", pin(self.archive).encode()),
            ):
                with self.subTest(repeat=completed is not None, field=field), self.assertRaises(ValueError):
                    self.rehearse(**{**inputs, field: invalid})

    def test_no_inferred_completion_or_fallback_to_first_run(self):
        after, result = self.rehearse()
        completed = result["receipt_sha256"]
        with self.trace_sql() as statements:
            for current, proof in ((after, None), (after, completed.encode()), (after, "0" * 64),
                                   (self.before, completed), (self.before, "")):
                with self.subTest(proof=proof), self.assertRaises(ValueError):
                    self.rehearse(current=current, completed_receipt_sha256=proof)
        self.assertNotRegex("\n".join(statements), DML)

    def test_stale_receipt_rejected_even_for_logically_equivalent_after_image(self):
        after, result = self.rehearse()
        _, other = images(after_sql="PRAGMA schema_version=12345")
        self.assertNotEqual(other, after)
        self.probe.verify_private_transition(
            self.before, other, before_sha256=pin(self.before), after_sha256=pin(other))
        with self.assertRaises(ValueError):
            self.rehearse(current=other, completed_receipt_sha256=result["receipt_sha256"])

    def test_matching_receipt_does_not_excuse_collateral_change(self):
        _, drifted = images(after_sql="UPDATE prices SET price=12 WHERE id=101")
        with self.assertRaises(ValueError):
            self.rehearse(current=drifted, completed_receipt_sha256=receipt(self.before, self.archive, drifted))


if __name__ == "__main__":
    unittest.main()
