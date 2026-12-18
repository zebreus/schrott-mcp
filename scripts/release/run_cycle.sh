#!/usr/bin/env bash
# Release cycle for a candidate commit: export -> build -> test -> probe -> pin.
# Usage: run_cycle.sh <commit> <short-sha> <target-slugs.json>
set -euo pipefail

ROOT=/root/Documents/schrott-mcp
COMMIT=${1:?commit required}
SHORT=${2:?short sha required}
SLUGS=${3:?target slug file required}

# SHORT is used in artifact paths later; reject malformed input before use.
if [[ ! $SHORT =~ ^[0123456789abcdef]{7,40}$ ]]; then
  echo "SHORT: expected 7-40 lowercase ASCII hexadecimal digits" >&2
  exit 1
fi

export PATH=/root/.cargo/bin:$PATH
export HOME=/root CARGO_HOME=/root/.cargo RUSTUP_HOME=/root/.rustup

cd "$ROOT"

# Die **volle** ✓✓ Commit-Hash ✓✓ - `pin_digests.py` ✓✓ vergleicht ✓✓ den
# **vollen** ✓✓ Hash ✓✓ und schlaegt sonst **fehl** ✓✓ (Befund vom
# 24.11.2026 ✓✓) ✓✓
if ! COMMIT=$(git rev-parse --verify --end-of-options "$COMMIT^{commit}"); then
  echo "COMMIT: could not resolve the candidate as a commit" >&2
  exit 1
fi
if [[ ! $COMMIT =~ ^[0123456789abcdef]{40}$ ]]; then
  echo "COMMIT: resolution must be a full lowercase 40-hex hash" >&2
  exit 1
fi
if [[ ${COMMIT:0:${#SHORT}} != "$SHORT" ]]; then
  echo "SHORT: must be a prefix of the resolved commit" >&2
  exit 1
fi
PROBE_DIR="$ROOT/target/predeploy-$SHORT"

# Cycle lock: all candidates share this checkout, disk reserves and output paths.
# Keep the directory descriptor open for the entire cycle. No lockfile to unlink.
if ! exec {cycle_lock_fd}<"$ROOT" || ! command flock --exclusive --nonblock "$cycle_lock_fd"; then
  echo "CYCLE-LOCK: Release-Zyklus laeuft bereits oder Sperre nicht verfuegbar" >&2
  exit 1
fi

# Der **Plattenplatz** ✓✓ - ein Release-Zyklus braucht **viel** Platz ✓✓
# (der Build ✓✓, die Workspace-Tests ✓✓ und die **Probe** ✓✓ mit ihren
# Datenbankkopien ✓✓) ✓✓ Bei **voller** ✓✓ Partition ✓✓ bricht der Build
# **ab** ✓✓ und der Kandidat **nicht** ✓✓ (Befund vom 24.11.2026 ✓✓) ✓✓
available_bytes() {
  LC_ALL=C df --output=avail -B1 -- "$1" | (
    local output
    # Bis EOF lesen; ein NUL darf nicht durch Command-Substitution verschwinden.
    if IFS= read -r -d '' output; then
      exit 1
    fi
    # Genau Header + eine Bytezahl + Zeilenende; Einheiten/Junk nie entfernen.
    [[ "$output" =~ ^[[:blank:]]*Avail$'\n'[[:blank:]]*([0-9]+)[[:blank:]]*$'\n'$ ]] || exit 1
    printf '%s\n' "${BASH_REMATCH[1]}"
  )
}

if ! FREI_BYTES=$(available_bytes "$ROOT"); then
  echo "PLATTE: verfuegbarer Speicher konnte nicht bytegenau ermittelt werden"
  exit 1
fi
if ! [ "$FREI_BYTES" -ge 8589934592 ]; then
  echo "PLATTE: nur ${FREI_BYTES} Bytes frei - der Release-Zyklus braucht mindestens 8 GiB (8589934592 Bytes)"
  echo "PLATTE: alte Probeordner und alte Rollout-Backups bitte raeumen"
  exit 1
fi
echo "PLATTE OK: ${FREI_BYTES} Bytes frei"

# Das **Temporaerverzeichnis** ✓✓ - die Seed-Tests ✓✓ schreiben ihre
# SQLite-Datenbanken ✓✓ in das Temporaerverzeichnis ✓✓ des Systems ✓✓
# (tmpfs ✓✓, **kein** ✓✓ regulaer Plattenplatz ✓✓) ✓✓ Ein volles
# tmpfs ✓✓ laesst die Tests ✓✓ mit "database or disk is full" ✓✓
# **scheitern** ✓✓ - das ist **kein** ✓✓ Befund des Kandidaten ✓✓
# (Befund vom 24.11.2026 ✓✓) ✓✓
TEMP_DIR=$(python3 -c "import tempfile; print(tempfile.gettempdir())")
if ! TEMP_BYTES=$(available_bytes "$TEMP_DIR"); then
  echo "TEMPFILES: verfuegbarer Speicher in ${TEMP_DIR} konnte nicht bytegenau ermittelt werden"
  exit 1
fi
if ! [ "$TEMP_BYTES" -ge 2147483648 ]; then
  echo "TEMPFILES: nur ${TEMP_BYTES} Bytes frei in ${TEMP_DIR} - die Workspace-Tests brauchen mindestens 2 GiB (2147483648 Bytes)"
  echo "TEMPFILES: alte Testverzeichnisse und alte Review-Sandboxes bitte raeumen"
  exit 1
fi
echo "TEMPFILES OK: ${TEMP_BYTES} Bytes frei in ${TEMP_DIR}"

echo "== candidate $COMMIT =="
git cat-file -e "$COMMIT^{commit}"
TREE=$(git rev-parse "$COMMIT^{tree}")

mkdir -p "$PROBE_DIR/src" "$PROBE_DIR/build"
git archive "$COMMIT" | tar -x -C "$PROBE_DIR/src"

# tree binding: every exported file must hash to the commit's blob hash
git ls-tree -r "$COMMIT" | awk '{print $3" "$4}' | LC_ALL=C sort > "/tmp/opencode/tree-expected-$SHORT.txt"
( cd "$PROBE_DIR/src" && find . -type f -print0 | sort -z | \
  while IFS= read -r -d '' f; do printf '%s %s\n' "$(git hash-object "$f")" "${f#./}"; done | \
  LC_ALL=C sort > "/tmp/opencode/tree-actual-$SHORT.txt" )
diff -q "/tmp/opencode/tree-expected-$SHORT.txt" "/tmp/opencode/tree-actual-$SHORT.txt"
echo "TREE_MATCH_OK $TREE"

echo "== release build =="
BUILD_CMD="cargo build --release --locked --offline -p schrott-mcp-server -p schrott-mcp-query-worker"
{
  echo "command: $BUILD_CMD"
  echo "cwd: $PROBE_DIR/src"
  echo "target_dir: $PROBE_DIR/build"
  echo "started_utc: $(date -u '+%Y-%m-%dT%H:%M:%S.%NZ')"
  echo "---"
} > "$PROBE_DIR/build.log"
( cd "$PROBE_DIR/src" && CARGO_TARGET_DIR="$PROBE_DIR/build" \
  /root/.cargo/bin/cargo build --release --locked --offline \
  -p schrott-mcp-server -p schrott-mcp-query-worker ) 2>&1 | tee -a "$PROBE_DIR/build.log" | tail -2
{
  echo "exit_code: ${PIPESTATUS[0]}"
  echo "finished_utc: $(date -u '+%Y-%m-%dT%H:%M:%S.%NZ')"
} >> "$PROBE_DIR/build.log"
sha256sum "$PROBE_DIR/build/release/schrott-mcp-server" \
          "$PROBE_DIR/build/release/schrott-mcp-query-worker" | tee "$PROBE_DIR/binary-sha256.txt"

echo "== workspace tests =="
TEST_CMD="cargo test --workspace --locked --offline"
{
  echo "command: $TEST_CMD"
  echo "cwd: $PROBE_DIR/src"
  echo "target_dir: $PROBE_DIR/build"
  echo "started_utc: $(date -u '+%Y-%m-%dT%H:%M:%S.%NZ')"
  echo "---"
} > "$PROBE_DIR/workspace-tests.log"
( cd "$PROBE_DIR/src" && CARGO_TARGET_DIR="$PROBE_DIR/build" CARGO_BUILD_JOBS=1 \
  /root/.cargo/bin/cargo test --workspace --locked --offline ) 2>&1 | tee -a "$PROBE_DIR/workspace-tests.log" | tail -3
{
  echo "exit_code: ${PIPESTATUS[0]}"
  echo "finished_utc: $(date -u '+%Y-%m-%dT%H:%M:%S.%NZ')"
} >> "$PROBE_DIR/workspace-tests.log"

echo "== private probe =="
cp "$ROOT/scripts/probe_release.py" "$PROBE_DIR/probe_release.py"
PROBE_DIR="$PROBE_DIR" RELEASE_COMMIT="$COMMIT" PROBE_TARGET_SLUGS_FILE="$SLUGS" \
  python3 "$PROBE_DIR/probe_release.py" | tail -20

echo "== format gate =="
# Ein fehlgeschlagenes Format-Gate darf **kein** Bundle erzeugen: der Zyklus
# bricht hier ab, damit kein Kandidat weitergeht, der das Format-Gate nicht
# besteht. (Befund aus der Pre-Deploy-Pruefung vom 04.11.2026.)
python3 - "$PROBE_DIR/predeploy-probe-manifest.json" <<'PY'
import json
import sys
from decimal import Decimal

# Preserve nonzero JSON numbers that binary floats could round down to zero.
manifest = json.load(open(sys.argv[1]), parse_float=Decimal)
fmt = (manifest.get("build_binding") or {}).get("format_check") or {}
exit_code = fmt.get("exit_code")
if not (fmt.get("passed") is True
        and isinstance(exit_code, (int, Decimal))
        and not isinstance(exit_code, bool)
        and exit_code == 0):
    print("FORMAT-GATE FEHLGESCHLAGEN - der Release-Zyklus bricht ab.")
    print("command: {}".format(fmt.get("command")))
    print("exit_code: {}".format(fmt.get("exit_code")))
    print("log: {}".format(fmt.get("log")))
    sys.exit(1)
print("FORMAT-GATE OK (exit_code {})".format(fmt.get("exit_code")))
PY

echo "== release-pinned wave E expectations =="
python3 "$ROOT/scripts/release/make_wave_e_expectations.py" \
  --rehearsal "$PROBE_DIR/data/public.db" \
  --probe-manifest "$PROBE_DIR/predeploy-probe-manifest.json" \
  --release "$COMMIT" --tree "$TREE" \
  --base "$ROOT/scripts/wave-e-20261028-0600-expectations.json" \
  --out "$ROOT/scripts/wave-e-$SHORT-seed-expectations.json"

echo "== install wave E verifier =="
python3 "$ROOT/scripts/release/install_wave_e_verifier.py" --short "$SHORT"

echo "== pin wave E verifier =="
python3 "$ROOT/scripts/release/pin_digests.py" \
  --release "$COMMIT" --tree "$TREE" \
  --verifier "$ROOT/scripts/verify-wave-e-postrollout-$SHORT.py" \
  --expectations "$ROOT/scripts/wave-e-$SHORT-seed-expectations.json" \
  --historical "$ROOT/scripts/wave-e-20261011-expectations.json" \
  --rehearsal "$PROBE_DIR/predeploy-probe-manifest.json"

echo "== release delta expectations + verifier =="
DELTA_ROWS=$(python3 -c '
import json, sys
count = json.load(open(sys.argv[1]))["effective_delta"]["changed_trader_count"]
if type(count) is not int or count < 0:
    sys.exit("DELTA_ROWS: changed_trader_count must be a nonnegative integer")
print(count)
' "$PROBE_DIR/predeploy-probe-manifest.json")
if [ "$DELTA_ROWS" = "0" ]; then
  echo "kein Seed-Delta in diesem Release (reine Code-Änderung) - kein release-delta-Verifier"
else
python3 "$ROOT/scripts/make_release_delta_expectations.py" \
  --rehearsal "$PROBE_DIR/data/public.db" \
  --probe-manifest "$PROBE_DIR/predeploy-probe-manifest.json" \
  --release "$COMMIT" --tree "$TREE" \
  --out "$ROOT/scripts/release-delta-$SHORT-seed-expectations.json"
python3 "$ROOT/scripts/install_release_delta_verifier.py" \
  --short "$SHORT" --release "$COMMIT" --tree "$TREE" \
  --expectations "$ROOT/scripts/release-delta-$SHORT-seed-expectations.json" \
  --rehearsal "$PROBE_DIR/predeploy-probe-manifest.json"
fi

echo "== pin pending corrections gate =="
python3 "$ROOT/scripts/release/pin_pending_corrections.py" \
  --release "$COMMIT" --tree "$TREE" \
  --rehearsal "$PROBE_DIR/data/public.db" \
  --manifest "$PROBE_DIR/predeploy-probe-manifest.json" \
  --short "$SHORT"

echo "== contract tests =="
python3 "$ROOT/scripts/test_verify_wave_e_postrollout_$SHORT.py" | tail -3
if [ "$DELTA_ROWS" != "0" ]; then
  python3 "$ROOT/scripts/test_verify_release_delta_$SHORT.py" | tail -3
fi
echo "== cycle artifacts ready under $PROBE_DIR =="
