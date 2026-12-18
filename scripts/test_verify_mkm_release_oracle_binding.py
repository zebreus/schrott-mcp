"""Pin regression tests for the MKM verifier's reviewed oracle selection."""

import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
SCRIPT = Path(__file__).with_name("verify-mkm-release.py")
ROOT = SCRIPT.parent.parent
FIXTURES = ROOT / "crates/ingestion/src/traders/handlers/fixtures"
NEW_ORACLE = FIXTURES / "mkm-reviewed-mapping-oracle-20261218.json"
HISTORICAL_ORACLE = FIXTURES / "mkm-reviewed-mapping-oracle-20261124.json"


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class MkmOracleBindingTests(unittest.TestCase):
    def test_default_and_historical_oracles_have_distinct_partitions(self):
        verifier = load_module("mkm_oracle_binding_actual", SCRIPT)

        current = verifier.load_oracle()
        historical = verifier.load_oracle(HISTORICAL_ORACLE)

        self.assertEqual(current["partition"]["numeric"], [])
        self.assertEqual(len(current["partition"]["request"]), 61)
        self.assertEqual(current["flat_quote_articles"], [])
        self.assertEqual(len(historical["partition"]["numeric"]), 47)
        self.assertEqual(len(historical["partition"]["request"]), 14)
        self.assertEqual(current["expected"], historical["expected"])

    def test_substituted_default_oracle_bytes_are_rejected(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as tmp:
            root = Path(tmp)
            cloned_script = root / "scripts" / SCRIPT.name
            cloned_fixtures = root / "crates/ingestion/src/traders/handlers/fixtures"
            cloned_script.parent.mkdir(parents=True)
            cloned_fixtures.mkdir(parents=True)
            cloned_script.write_bytes(SCRIPT.read_bytes())
            (cloned_fixtures / NEW_ORACLE.name).write_bytes(NEW_ORACLE.read_bytes())
            (cloned_fixtures / HISTORICAL_ORACLE.name).write_bytes(HISTORICAL_ORACLE.read_bytes())
            verifier = load_module("mkm_oracle_binding_cloned", cloned_script)

            self.assertEqual(verifier.load_oracle()["partition"]["numeric"], [])
            # The previous oracle's bytes at the new default path are still a
            # different reviewed observation. They must not pass as 0/61.
            (cloned_fixtures / NEW_ORACLE.name).write_bytes(HISTORICAL_ORACLE.read_bytes())
            with self.assertRaisesRegex(ValueError, "pinned reviewed version"):
                verifier.load_oracle()

    def test_pinned_bytes_at_an_unpinned_path_are_rejected(self):
        verifier = load_module("mkm_oracle_binding_actual_again", SCRIPT)
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as tmp:
            copied = Path(tmp) / NEW_ORACLE.name
            copied.write_bytes(NEW_ORACLE.read_bytes())
            with self.assertRaisesRegex(ValueError, "pinned reviewed version"):
                verifier.load_oracle(copied)


if __name__ == "__main__":
    unittest.main()
