#!/usr/bin/env -S -i PATH=/usr/bin:/bin LC_ALL=C /bin/bash -p
# Release cycle for a candidate commit: export -> build -> test -> probe -> pin.
# Usage: ./scripts/release/run_cycle.sh <commit> <short-sha> <target-slugs.json>
# Execute directly: env -i clears the environment *before* Bash starts, and
# Bash -p ignores imported functions and startup files. A caller running
# `bash run_cycle.sh` controls the initial shell; re-enter in clean mode then
# as well. Never use a caller-supplied environment marker as proof of startup.
if [[ $- != *p* ]]; then
  exec /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C /bin/bash -p -- "$0" "$@"
  exit 1
fi
set -euo pipefail
umask 077

ROOT=/root/Documents/schrott-mcp
COMMIT=${1:?commit required}
SHORT=${2:?short sha required}
SLUGS=${3:?target slug file required}

# SHORT is used in artifact paths later; reject malformed input before use.
if [[ ! $SHORT =~ ^[0123456789abcdef]{7,40}$ ]]; then
  echo "SHORT: expected 7-40 lowercase ASCII hexadecimal digits" >&2
  exit 1
fi

export PATH=/root/.cargo/bin:/usr/bin:/bin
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
  /usr/bin/python3 -I "$PROBE_DIR/probe_release.py" | tail -20

echo "== format gate =="
# Ein fehlgeschlagenes Format-Gate darf **kein** Bundle erzeugen: der Zyklus
# bricht hier ab, damit kein Kandidat weitergeht, der das Format-Gate nicht
# besteht. (Befund aus der Pre-Deploy-Pruefung vom 04.11.2026.)
/usr/bin/python3 -I - "$PROBE_DIR/predeploy-probe-manifest.json" <<'PY'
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

echo "== effective delta assurance gate =="
# Fail closed before any expectation file is generated and before any pin is
# written.  The probe's projected check is partial by design (it does not audit
# notes, extra_json, updated_at or other tables), so it must never be treated
# as a full seed audit.  Missing, mistyped, false or contradictory delta
# evidence therefore aborts the cycle here; no opt-out flag is supported.
/usr/bin/python3 -I - "$PROBE_DIR/predeploy-probe-manifest.json" <<'PYDELTA'
import json
import re
import sys
from collections import Counter
from decimal import Decimal

def delta_fail(message):
    print("DELTA-GATE FEHLGESCHLAGEN - der Release-Zyklus bricht ab.")
    print(message)
    sys.exit(1)

def _no_duplicate_keys(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError("duplicate JSON key: {!r}".format(key))
        obj[key] = value
    return obj

def _reject_constant(value):
    raise ValueError("non-standard JSON constant: {}".format(value))

try:
    manifest = json.load(open(sys.argv[1]), parse_float=Decimal,
                         object_pairs_hook=_no_duplicate_keys,
                         parse_constant=_reject_constant)
except Exception as exc:
    delta_fail("DELTA-GATE: manifest could not be read as JSON: {}".format(exc))

if not isinstance(manifest, dict):
    delta_fail("DELTA-GATE: manifest must be a JSON object")
delta = manifest.get("effective_delta")
if not isinstance(delta, dict):
    delta_fail("DELTA-GATE: effective_delta is missing or not an object")

count = delta.get("changed_trader_count")
if type(count) is not int or count < 0:
    delta_fail("DELTA-GATE: changed_trader_count must be a nonnegative integer")

# A copied database can have the right IDs even if its boot failed.
for phase, port in (("first", 46971), ("second", 46972)):
    boot = manifest.get(phase + "_boot")
    if not isinstance(boot, dict) or boot.get("label") != phase:
        delta_fail("DELTA-GATE: missing boot evidence for " + phase)
    written = boot.get("seed_rows_written")
    if type(written) is not int or written < 0 or (phase == "second" and written != 0):
        delta_fail("DELTA-GATE: missing or non-idempotent seed measurement for " + phase)
    if (boot.get("listener_address") != f"127.0.0.1:{port}"
            or type(boot.get("health_http_status")) is not int or boot["health_http_status"] != 200
            or boot.get("health_ok") is not True or not isinstance(boot.get("health_response"), str)):
        delta_fail("DELTA-GATE: missing listener or health measurement for " + phase)
    try:
        if len(boot["health_response"].encode("utf-8")) > 1024:
            delta_fail("DELTA-GATE: oversized health response for " + phase)
        health = json.loads(boot["health_response"], object_pairs_hook=_no_duplicate_keys,
                            parse_constant=_reject_constant)
    except ValueError:
        delta_fail("DELTA-GATE: invalid health JSON for " + phase)
    if not isinstance(health, dict) or health.get("ok") is not True or health.get("service") != "schrott-mcp":
        delta_fail("DELTA-GATE: unexpected health response for " + phase)
    if (boot.get("terminated_by_probe_sigterm") is not True
            or type(boot.get("exit_code")) is not int or boot["exit_code"] != -15):
        delta_fail("DELTA-GATE: missing controlled SIGTERM exit for " + phase)

# The probe compares the actual slug/ID pairs in three separate snapshots.
# Require the reported coverage to agree with every independent table count.
verified = manifest.get("verified_trader_identities")
if type(verified) is not int or verified <= 0 or count > verified:
    delta_fail("DELTA-GATE: missing or inconsistent trader identity coverage")
# The price evidence is from a full row-by-row comparison, not a row count query.
price_rows = manifest.get("verified_price_history_rows")
if type(price_rows) is not int or price_rows <= 0:
    delta_fail("DELTA-GATE: missing price history coverage")
reference_rows = manifest.get("verified_price_reference_rows")
if (not isinstance(reference_rows, dict) or set(reference_rows) != {"current_prices", "trader_materials"}
        or any(type(n) is not int or n <= 0 for n in reference_rows.values())):
    delta_fail("DELTA-GATE: missing or invalid price reference coverage")
for phase in ("source_counts", "after_first_boot_counts", "after_second_boot_counts"):
    counts = manifest.get(phase)
    if not isinstance(counts, dict) or type(counts.get("traders")) is not int or counts["traders"] != verified:
        delta_fail("DELTA-GATE: trader identity count differs from " + phase)
    if type(counts.get("prices")) is not int or counts["prices"] != price_rows:
        delta_fail("DELTA-GATE: price history coverage differs from " + phase)
    for table, rows in reference_rows.items():
        if type(counts.get(table)) is not int or counts[table] != rows:
            delta_fail("DELTA-GATE: " + table + " coverage differs from " + phase)

seed_count = delta.get("seed_rows_total")
clear_count = delta.get("seed_rows_with_clear_fields")
if type(seed_count) is not int or seed_count <= 0 or count > seed_count:
    delta_fail("DELTA-GATE: missing or inconsistent seed row count")
if manifest["first_boot"]["seed_rows_written"] > seed_count:
    delta_fail("DELTA-GATE: first boot wrote more trader rows than the seed contains")
if type(clear_count) is not int or not 0 <= clear_count <= seed_count:
    delta_fail("DELTA-GATE: invalid clear row count")
clears = manifest.get("clear_directive_check")
if (not isinstance(clears, dict) or type(clears.get("cleared_rows_checked")) is not int
        or clears["cleared_rows_checked"] != clear_count
        or clears.get("all_clears_applied") is not True or clears.get("violations") != []):
    delta_fail("DELTA-GATE: missing, failed or contradictory clear check")

changed_rows = delta.get("changed_rows")
if not isinstance(changed_rows, list) or len(changed_rows) != count:
    delta_fail("DELTA-GATE: changed_rows must be a list with exactly changed_trader_count entries")
# Only in-place changes can be explained. Slug is the map key; a key
# change, insert or deletion cannot be a regular changed column.
ALLOWED_DELTA_FIELDS = {
    "name", "trader_type", "state", "city", "street", "postcode",
    "phone", "email", "opening_hours", "website", "website_status", "status",
    "description", "lat", "lon", "dropoff_json", "pickup_json",
    "certifications", "notes", "extra_json", "updated_at",
}
seen_slugs = set()
recomputed_counts = Counter()
for row in changed_rows:
    if not isinstance(row, dict):
        delta_fail("DELTA-GATE: every changed_rows entry must be an object")
    slug = row.get("slug")
    if (type(slug) is not str or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", slug)
            or slug in seen_slugs):
        delta_fail("DELTA-GATE: changed_rows slugs must be valid and unique")
    seen_slugs.add(slug)
    fields = row.get("fields")
    if (not isinstance(fields, list) or not fields
            or any(type(field) is not str or field not in ALLOWED_DELTA_FIELDS for field in fields)
            or len(set(fields)) != len(fields)):
        delta_fail("DELTA-GATE: every changed row must carry nonempty unique fields from the delta schema")
    recomputed_counts.update(fields)

field_counts = delta.get("changed_field_row_counts")
if (not isinstance(field_counts, dict) or any(type(n) is not int for n in field_counts.values())
        or field_counts != dict(recomputed_counts)):
    delta_fail("DELTA-GATE: changed_field_row_counts contradict changed_rows")
if delta.get("unexplained_changes") != []:
    delta_fail("DELTA-GATE: unexplained_changes must be an empty list")
for key in ("partial_projected_seed_check_ok", "full_audit_implemented", "all_changes_explained_by_seed"):
    if delta.get(key) is not True:
        delta_fail("DELTA-GATE: {} must be true".format(key))
scope = delta.get("partial_projected_seed_check_scope")
if type(scope) is not str or not scope.strip():
    delta_fail("DELTA-GATE: partial_projected_seed_check_scope must be a nonempty string")
print("DELTA-GATE OK (changed_trader_count {})".format(count))
PYDELTA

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
