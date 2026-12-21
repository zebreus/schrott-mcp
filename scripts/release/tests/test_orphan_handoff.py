"""Synthetic v19 handoff: a pre-boot receipt is not a seed or price-relation check."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

from test_probe_orphan_acceptances import images, pin


PHASES = ("source", "first boot", "second boot")


class OrphanHandoffTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
        try:
            from scripts import probe_release
            from scripts.release import execute_orphan_acceptances, rehearse_orphan_acceptances
        finally:
            sys.path.pop(0)
        cls.probe = probe_release
        cls.files = execute_orphan_acceptances
        cls.rehearsal = rehearse_orphan_acceptances

    def setUp(self):
        scratch = TemporaryDirectory(dir="/tmp/opencode")
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def migrate_and_replay(self, before):
        original_pin = pin(before)
        archive_pin = pin(self.rehearsal.prepare_private_archive(before, before_sha256=original_pin))
        store = self.files.prepare_private_store(self.root)
        result = self.files.run_private_file_migration(store, before=before, before_sha256=original_pin)
        self.assertEqual(result["removed_this_run"], 24)
        self.assertEqual(result["transition"]["foreign_key_violations_after"], 0)
        self.assertIs(result["release_authorized"], False)
        self.assertEqual(pin((store / "receipts/receipt.json").read_bytes()), result["receipt_sha256"])
        after = (store / "work/public.db").read_bytes()
        replayed, replay = self.rehearsal.rehearse_private_migration(
            (store / "backup/source.db").read_bytes(), after, before_sha256=original_pin,
            archive=(store / "backup/orphan-rows.json").read_bytes(), archive_sha256=archive_pin,
            completed_receipt_sha256=result["receipt_sha256"])
        self.assertEqual(replay["removed_this_run"], 0)
        self.assertIs(replay["release_authorized"], False)
        self.assertEqual(replayed, after)
        return after

    def snapshots(self, raw):
        # Distinct files stand in for the three roles. No server boot or seed here.
        paths = []
        for phase in PHASES:
            path = self.root / (phase + ".db")
            path.write_bytes(raw)
            paths.append(path)
        return paths

    def test_original_cannot_replace_the_pre_boot_after_image(self):
        before, _ = images()
        after = self.migrate_and_replay(before)
        paths = self.snapshots(after)
        self.assertEqual(self.probe.verify_price_references(*paths),
                         {"current_prices": 1, "trader_materials": 26})
        self.assertEqual(self.probe.verify_price_relations(*paths), {
            phase: {"prices": 1, "current_prices": 1, "trader_materials": 26} for phase in PHASES})

        original = self.root / "original.db"
        original.write_bytes(before)
        with self.assertRaisesRegex(ValueError, "^first boot: trader_materials changed$"):
            self.probe.verify_price_references(original, paths[1], paths[2])
        for i, phase in enumerate(PHASES):
            mixed = paths.copy()
            mixed[i] = original
            with self.subTest(phase=phase), self.assertRaisesRegex(
                    ValueError, f"^{phase}: trader_materials has 24 rows with invalid parent links$"):
                self.probe.verify_price_relations(*mixed)

    def test_replayed_receipt_does_not_validate_a_mismatched_variant(self):
        # The price still exists. Its key already disagrees with the pointer
        # before the migration, so preserving all unrelated rows preserves the error.
        before, _ = images(before_sql="UPDATE current_prices SET variant='other' WHERE price_id=101")
        after = self.migrate_and_replay(before)
        paths = self.snapshots(after)
        self.assertEqual(self.probe.verify_price_history(*paths), 1)
        self.assertEqual(self.probe.verify_price_references(*paths),
                         {"current_prices": 1, "trader_materials": 26})
        with self.assertRaisesRegex(ValueError, "^source: current_prices has 1 missing or mismatched price links$"):
            self.probe.verify_price_relations(*paths)
