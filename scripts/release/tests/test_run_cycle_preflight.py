"""Synthetic disk preflight checks; never invoke a release cycle.

Only the section before the candidate/export boundary is submitted to Bash.
Restricted Bash, an empty executable search path, and builtin-only fixtures also
prevent that section from launching external commands or writing files.
"""

import subprocess
import unittest
from pathlib import Path


CYCLE = Path(__file__).resolve().parents[1] / "run_cycle.sh"
START = "# Der **Plattenplatz**"
STOP = 'echo "== candidate $COMMIT =="'
ACCEPTED = "SYNTHETIC_PREFLIGHT_ACCEPTED"

# These functions use shell builtins only. The legacy -BG fixtures deliberately
# round up, reproducing the misleading display without consulting a filesystem.
FIXTURE = r'''
set -euo pipefail
ROOT=/synthetic/root

df() {
  local bytes rounded status
  case "${@: -1}" in
    "$ROOT")
      bytes=$ROOT_DF_OUTPUT rounded=$ROOT_DF_ROUNDED status=$ROOT_DF_STATUS ;;
    /synthetic/temp)
      bytes=$TEMP_DF_OUTPUT rounded=$TEMP_DF_ROUNDED status=$TEMP_DF_STATUS ;;
    *) printf 'unexpected df path\n' >&2; exit 97 ;;
  esac
  if [[ $# == 3 && $1 == --output=avail && $2 == -BG ]]; then
    printf 'Avail\n%s\n' "$rounded"
  elif [[ $# == 4 && $1 == --output=avail && $2 == -B1 && $3 == -- ]]; then
    printf '%b' "$bytes"
  else
    printf 'unexpected df arguments\n' >&2
    exit 97
  fi
  return "$status"
}

python3() {
  if [[ $# != 2 || $1 != -c || $2 != 'import tempfile; print(tempfile.gettempdir())' ]]; then
    printf 'unexpected Python invocation\n' >&2
    exit 97
  fi
  printf '/synthetic/temp\n'
}

# Support the old display-parsing pipeline for the red regression demonstration.
tail() {
  [[ $# == 1 && $1 == -1 ]] || exit 97
  local line last=''
  while IFS= read -r line || [[ -n "$line" ]]; do last=$line; done
  printf '%s\n' "$last"
}
tr() {
  [[ $# == 2 && $1 == -dc && $2 == 0-9 ]] || exit 97
  local line
  while IFS= read -r line || [[ -n "$line" ]]; do
    printf '%s' "${line//[!0-9]/}"
  done
}
'''


class RunCyclePreflightTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = CYCLE.read_text(encoding="utf-8")
        if source.count(START) != 1 or source.count(STOP) != 1:
            raise AssertionError("preflight fixture boundaries must be unique")
        start = source.index(START)
        stop = source.index(STOP)
        if start >= stop:
            raise AssertionError("preflight must precede the candidate/export boundary")
        cls.preflight = source[start:stop]

    def run_preflight(self, *, root_output="Avail\n 8589934592\n",
                      temp_output="Avail\n 2147483648\n",
                      root_rounded="8G", temp_rounded="2G",
                      root_status=0, temp_status=0):
        env = {
            "PATH": "/nonexistent-synthetic-preflight-path",
            "LC_ALL": "C",
            # Environment values cannot contain NUL; printf %b restores it in df.
            "ROOT_DF_OUTPUT": root_output.replace("\\", "\\\\").replace("\0", r"\0"),
            "TEMP_DF_OUTPUT": temp_output.replace("\\", "\\\\").replace("\0", r"\0"),
            "ROOT_DF_ROUNDED": root_rounded,
            "TEMP_DF_ROUNDED": temp_rounded,
            "ROOT_DF_STATUS": str(root_status),
            "TEMP_DF_STATUS": str(temp_status),
        }
        return subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "--restricted", "-c",
             FIXTURE + self.preflight + f"\nprintf '%s\\n' {ACCEPTED}\n"],
            env=env, capture_output=True, text=True, timeout=5,
        )

    def assert_rejected(self, result, label):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertNotIn(ACCEPTED, result.stdout)
        self.assertIn(label + ":", result.stdout + result.stderr)

    def assert_accepted(self, result):
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("PLATTE OK:", result.stdout)
        self.assertIn("TEMPFILES OK:", result.stdout)
        self.assertTrue(result.stdout.endswith(ACCEPTED + "\n"))

    def test_complete_script_has_valid_bash_syntax(self):
        result = subprocess.run(
            ["/bin/bash", "--noprofile", "--norc", "-n", str(CYCLE)],
            env={"PATH": "/nonexistent-synthetic-preflight-path", "LC_ALL": "C"},
            capture_output=True, text=True, timeout=5,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_owner_measurement_is_rejected_despite_rounded_8g_display(self):
        result = self.run_preflight(root_output="Avail\n 7990800384\n")
        self.assert_rejected(result, "PLATTE")

    def test_root_one_byte_below_8gib_is_rejected(self):
        result = self.run_preflight(root_output="Avail\n 8589934591\n")
        self.assert_rejected(result, "PLATTE")

    def test_temp_one_byte_below_2gib_is_rejected_despite_rounded_2g_display(self):
        result = self.run_preflight(temp_output="Avail\n 2147483647\n")
        self.assert_rejected(result, "TEMPFILES")

    def test_exact_8gib_root_and_2gib_temp_are_accepted(self):
        result = self.run_preflight()
        self.assert_accepted(result)
        self.assertIn("PLATTE OK: 8589934592 Bytes frei", result.stdout)
        self.assertIn("TEMPFILES OK: 2147483648 Bytes frei", result.stdout)

    def test_root_one_byte_above_8gib_is_accepted(self):
        self.assert_accepted(self.run_preflight(root_output="Avail\n 8589934593\n"))

    def test_temp_one_byte_above_2gib_is_accepted(self):
        self.assert_accepted(self.run_preflight(temp_output="Avail\n 2147483649\n"))

    def test_zero_available_bytes_is_rejected_on_either_filesystem(self):
        for field, label in (("root_output", "PLATTE"), ("temp_output", "TEMPFILES")):
            with self.subTest(filesystem=label):
                self.assert_rejected(self.run_preflight(**{field: "Avail\n 0\n"}), label)

    def test_column_padding_is_accepted_without_stripping_other_characters(self):
        self.assert_accepted(self.run_preflight(
            root_output="    Avail\n \t8589934592 \t\n",
            temp_output="\tAvail\n\t2147483648\t\n",
        ))

    def test_failed_df_is_rejected_even_when_stdout_looks_valid(self):
        for field, label in (("root_status", "PLATTE"), ("temp_status", "TEMPFILES")):
            for status in (1, 7):
                with self.subTest(filesystem=label, status=status):
                    self.assert_rejected(self.run_preflight(**{field: status}), label)

    def test_malformed_df_output_fails_closed_on_either_filesystem(self):
        malformed = [
            "", "Avail\n", "Avail\n \t\n", "8589934592\n",
            "Available\n8589934592\n", "Avail\n-8589934592\n",
            "Avail\n+8589934592\n", "Avail\n8589934592G\n",
            "Avail\n8.589934592e9\n", "Avail\n8589 934592\n",
            "Avail\n8589934592 junk\n", "Avail\n8589934592 8589934592\n",
            "Avail\n9999999999\n8589934592\n", "Avail\n8589934592\njunk\n",
            "Avail\n8589934592\n\n", "Avail\n8589934592",
            "Avail\n8589934592\0\n", "Avail\n8589934592\r\n",
            "Avail\n9223372036854775808\n",
            "Avail\n99999999999999999999999999999999999999\n",
        ]
        for field, label in (("root_output", "PLATTE"), ("temp_output", "TEMPFILES")):
            for output in malformed:
                with self.subTest(filesystem=label, output=repr(output)):
                    self.assert_rejected(self.run_preflight(**{field: output}), label)


if __name__ == "__main__":
    unittest.main()
