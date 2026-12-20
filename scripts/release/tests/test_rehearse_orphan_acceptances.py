"""Private migration rehearsal on synthetic, serialized v19 images only."""

from contextlib import closing, contextmanager
import json
from pathlib import Path
import sqlite3
import sys
import unittest
from unittest.mock import patch

from test_probe_orphan_acceptances import MATERIALS, OLD, REMOVE, images, pin
from test_vhm_private_fts import TRIGGERS


DML = r"(?i)\b(?:DELETE|UPDATE|INSERT|REPLACE)\b"


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def receipt(before, archive, after):
    return pin(canonical({"format": "schrott-mcp/orphan-acceptances/receipt/v1",
                          "before_sha256": pin(before), "archive_sha256": pin(archive),
                          "after_sha256": pin(after)}))


def changed_header(raw):
    other = bytearray(raw)
    # File change counter and version-valid-for number must agree.
    counter = int.from_bytes(raw[24:28], "big") ^ 1
    other[24:28] = other[92:96] = counter.to_bytes(4, "big")
    other[43] ^= 1  # Low byte of the schema cookie at offset 40.
    return bytes(other)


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

    def resume(self, **overrides):
        inputs = dict(before=self.before, current=self.cleaned, before_sha256=pin(self.before),
                      archive=self.archive, archive_sha256=pin(self.archive))
        return self.migration.resume_private_migration(**{**inputs, **overrides})

    def logical_digest(self, raw):
        return self.probe.logical_state_digest(raw, sha256=pin(raw))

    @contextmanager
    def trace_sql(self, *, require_query_only=False):
        connect = sqlite3.connect
        statements = []
        connections = []

        class CheckedConnection(sqlite3.Connection):
            query_only_at_close = None

            def close(self):
                try:
                    self.query_only_at_close = self.execute("PRAGMA query_only").fetchone()
                finally:
                    super().close()

        def traced(database, *args, **kwargs):
            self.assertEqual(database, ":memory:")
            if require_query_only:
                db = connect(database, *args, factory=CheckedConnection, **kwargs)
                connections.append(db)
            else:
                db = connect(database, *args, **kwargs)
            db.set_trace_callback(statements.append)
            return db

        with patch.object(sqlite3, "connect", traced):
            yield statements
        for db in connections:
            self.assertEqual(db.query_only_at_close, (1,))

    @contextmanager
    def read_only_recovery(self):
        with (patch.object(self.migration, "_simulate", side_effect=AssertionError("recovery simulated")) as simulate,
              self.trace_sql(require_query_only=True) as statements):
            yield statements
        simulate.assert_not_called()
        self.assertNotRegex("\n".join(statements), DML)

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

    def test_explicit_recovery_without_a_completed_receipt_is_read_only(self):
        # The fixture already reflects the migration, independently of rehearsal.
        expected = self.probe.verify_private_transition(
            self.before, self.cleaned, before_sha256=pin(self.before), after_sha256=pin(self.cleaned))
        with self.read_only_recovery() as statements:
            same, evidence = self.resume()
        self.assertTrue(statements)
        self.assertIs(type(same), bytes)
        self.assertEqual(same, self.cleaned)
        self.assertEqual(evidence["transition"], expected)
        self.assertEqual(evidence["archive_sha256"], pin(self.archive))
        recovery = {
            "format": "schrott-mcp/orphan-acceptances/recovery/v1",
            "before_sha256": pin(self.before),
            "archive_sha256": pin(self.archive),
            "after_logical_sha256": self.logical_digest(self.cleaned),
        }
        self.assertEqual(evidence["recovery_receipt"], recovery)
        self.assertEqual(evidence["recovery_receipt_sha256"], pin(canonical(recovery)))
        self.assertEqual(evidence["removed_this_run"], 0)
        self.assertIs(evidence["rollback_verified_this_run"], False)
        self.assertIs(evidence["release_authorized"], False)

    def test_recovery_receipt_ignores_header_bookkeeping_but_v1_does_not(self):
        after, first = self.rehearse()
        other = changed_header(after)
        self.assertNotEqual(other, after)
        with self.read_only_recovery():
            self.assertEqual(self.logical_digest(after), self.logical_digest(other))
            _, original = self.resume(current=after)
            same, recovered = self.resume(current=other)
        self.assertEqual(same, other)
        self.assertEqual(recovered["transition"]["after_sha256"], pin(other))
        self.assertEqual(recovered["recovery_receipt"], original["recovery_receipt"])
        self.assertEqual(recovered["recovery_receipt_sha256"], original["recovery_receipt_sha256"])

        with self.assertRaises(ValueError):
            self.rehearse(current=other, completed_receipt_sha256=first["receipt_sha256"])
        with self.assertRaises(ValueError):
            self.rehearse(current=after, completed_receipt_sha256=recovered["recovery_receipt_sha256"])

    def test_recovery_rechecks_the_whole_transition(self):
        candidates = {
            "untouched": self.before,
            "untouched logic in different bytes": changed_header(self.before),
            "partial deletion": images(remove=REMOVE + " AND rowid<>1093")[1],
            "wrong deletion with right count": images(
                remove="DELETE FROM trader_materials WHERE rowid BETWEEN 1071 AND 1094")[1],
            "schema drift": images(after_sql="DROP INDEX idx_traders_city")[1],
            "type-only drift": images(after_sql="UPDATE sqlite_sequence SET seq=CAST(seq AS REAL) "
                                              "WHERE name='prices'")[1],
            "rowid-only drift": images(after_sql="UPDATE current_prices SET rowid=rowid+1")[1],
            "row value drift": images(after_sql="UPDATE prices SET price=12 WHERE id=101")[1],
            "extra deletion": images(after_sql="DELETE FROM trader_materials WHERE trader_id=435")[1],
        }
        with self.read_only_recovery() as statements:
            for case, current in candidates.items():
                with self.subTest(case=case), self.assertRaises(ValueError):
                    self.resume(current=current)
        self.assertTrue(statements)

    def test_recovery_requires_the_original_canonical_archive_and_its_pin(self):
        other_before = changed_header(self.before)
        other_archive = self.migration.prepare_private_archive(other_before, before_sha256=pin(other_before))
        doc = json.loads(self.archive)
        self.assertEqual(doc["rows"], json.loads(other_archive)["rows"])
        self.assertNotEqual(self.archive, other_archive)
        pretty = json.dumps(doc, indent=2).encode()
        doc["rows"][0][3] = True  # Not the original storage class, even though True == 1.
        edited = canonical(doc)
        with self.read_only_recovery():
            for case, archive, archive_pin in (
                ("missing", None, pin(self.archive)),
                ("empty", b"", pin(b"")),
                ("mutable", bytearray(self.archive), pin(self.archive)),
                ("wrong pin", self.archive, pin(self.before)),
                ("missing pin", self.archive, None),
                ("repinned reformat", pretty, pin(pretty)),
                ("repinned edit", edited, pin(edited)),
                ("same rows from a different original", other_archive, pin(other_archive)),
            ):
                with self.subTest(case=case), self.assertRaises(ValueError):
                    self.resume(archive=archive, archive_sha256=archive_pin)

    def test_recovery_rejects_invalid_images_and_before_pin(self):
        with self.read_only_recovery():
            for case, overrides in (
                ("wrong before pin", dict(before_sha256=pin(self.cleaned))),
                ("mutable before", dict(before=memoryview(self.before))),
                ("mutable current", dict(current=bytearray(self.cleaned))),
                ("truncated current", dict(current=self.cleaned[:-1])),
            ):
                with self.subTest(case=case), self.assertRaises(ValueError):
                    self.resume(**overrides)
            with self.assertRaises(TypeError):
                self.migration.resume_private_migration(
                    self.before, self.cleaned, before_sha256=pin(self.before), archive_sha256=pin(self.archive))
            with self.assertRaises(TypeError):
                self.resume(completed_receipt_sha256=receipt(self.before, self.archive, self.cleaned))

    def test_logical_digest_and_recovery_ignore_connection_column_labels(self):
        connect = sqlite3.connect

        def check(setting):
            def with_column_names(database, *args, **kwargs):
                db = connect(database, *args, **kwargs)
                db.execute(f"PRAGMA short_column_names={setting}")
                return db

            with patch.object(sqlite3, "connect", with_column_names), self.read_only_recovery():
                digest = self.logical_digest(self.cleaned)
                same, recovery = self.resume()
            self.assertEqual(same, self.cleaned)
            return digest, recovery

        on_digest, on_recovery = check("ON")
        off_digest, off_recovery = check("OFF")
        self.assertEqual(on_digest, off_digest)
        self.assertEqual(on_recovery, off_recovery)

    def test_logical_digest_ignores_relocated_schema_rootpage(self):
        # Park a temporary index on the freed page so the real index is moved.
        _, relocated = images(after_sql="DROP INDEX idx_traders_city; "
                              "CREATE INDEX synthetic_layout ON materials(description); "
                              "CREATE INDEX idx_traders_city ON traders(city); DROP INDEX synthetic_layout")

        def rootpage(raw):
            with closing(sqlite3.connect(":memory:")) as db:
                db.deserialize(raw)
                return db.execute("SELECT rootpage FROM main.sqlite_schema WHERE name='idx_traders_city'").fetchone()

        self.assertNotEqual(rootpage(self.cleaned), rootpage(relocated))
        self.assertEqual(self.logical_digest(self.cleaned), self.logical_digest(relocated))

    def test_logical_digest_binds_each_of_the_fourteen_stored_tables(self):
        baseline = self.logical_digest(self.cleaned)
        self.assertRegex(baseline, r"\A[0-9a-f]{64}\Z")
        # Isolate each table so a change in a second table cannot mask an omission.
        changes = {
            # Swap the rows' order, preserving the rowid set and all column values.
            "article_acceptance_owners": "UPDATE article_acceptance_owners SET rowid=-rowid; "
                                         "UPDATE article_acceptance_owners SET rowid=3+rowid",
            "current_prices": "UPDATE current_prices SET rowid=rowid+1",
            "current_prices_new": "UPDATE current_prices_new SET variant='changed'",
            "hofmann_tin_cutovers": f"INSERT INTO hofmann_tin_cutovers VALUES (435,13,'test','{OLD}',101)",
            "source_article_snapshots": "INSERT INTO source_article_snapshots "
                                        f"VALUES (1,435,'test','owner','{OLD}','{{}}')",
            "materials": "UPDATE materials SET description=X'' WHERE id=8001",  # Empty BLOB, not text.
            "prices": "UPDATE prices SET price=11.000000000000002 WHERE id=101",
            "trader_materials": "UPDATE trader_materials SET valid_from='' WHERE trader_id=435",  # Was NULL.
            "traders": "DROP TRIGGER traders_ai; DROP TRIGGER traders_ad; DROP TRIGGER traders_au; "
                       "UPDATE traders SET notes='changed' WHERE id=435; " + TRIGGERS,
            "sqlite_sequence": "UPDATE sqlite_sequence SET seq=CAST(seq AS REAL) WHERE name='prices'",
            "traders_fts_data": "UPDATE traders_fts_data SET block=CAST(block AS TEXT) WHERE id=1",
            "traders_fts_docsize": "UPDATE traders_fts_docsize SET sz=CAST(sz AS TEXT) WHERE id=435",
            "traders_fts_config": "INSERT INTO traders_fts_config VALUES ('automerge',8)",
            "traders_fts_idx": "UPDATE traders_fts_idx SET pgno=CAST(pgno AS REAL)",
        }
        for table, sql in changes.items():
            with self.subTest(table=table):
                _, changed = images(after_sql=sql)
                self.assertNotEqual(baseline, self.logical_digest(changed))

    def test_logical_digest_preserves_full_blob_bytes_and_signed_zero(self):
        for row_change, left, right in (
            ("UPDATE materials SET description={} WHERE id=8001", "X'ff0001'", "X'ff0002'"),
            ("UPDATE sqlite_sequence SET seq={} WHERE name='prices'", "0.0", "-0.0"),
        ):
            with self.subTest(sql=row_change):
                _, a = images(after_sql=row_change.format(left))
                _, b = images(after_sql=row_change.format(right))
                self.assertNotEqual(self.logical_digest(a), self.logical_digest(b))

    def test_logical_digest_requires_a_pinned_supported_catalog(self):
        with self.assertRaises(ValueError):
            self.probe.logical_state_digest(self.cleaned, sha256=pin(self.before))
        for case, raw in (
            ("mutable", memoryview(self.cleaned)),
            ("truncated", self.cleaned[:-1]),
            ("user version", images(after_sql="PRAGMA user_version=20")[1]),
            ("application id", images(after_sql="PRAGMA application_id=42")[1]),
            ("encoding", images(encoding="UTF-16le")[1]),
            ("schema", images(after_sql="DROP INDEX idx_traders_city")[1]),
        ):
            with self.subTest(case=case), self.assertRaises(ValueError):
                self.logical_digest(raw)


if __name__ == "__main__":
    unittest.main()
