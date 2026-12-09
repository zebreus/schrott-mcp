#!/usr/bin/env python3
"""Guarded PRIVATE public-data rehearsal; never deploy or app-open production.

Requires an explicit --source (repo or exported source). Freezes content before
building a tiny external harness, then backs up ONLY production public.db through
raw read-only SQLite. All application writes are confined to a new marked 0700
target/pur-public-upgrade-* directory. No retries, cleanup or recursive deletion.
"""

import argparse
import datetime
import fcntl
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import sqlite3
import stat
import subprocess
import sys
import time
import tomllib
import uuid


ROOT = Path(__file__).resolve().parents[2]
PRODUCTION_PUBLIC = Path("/var/lib/schrott-mcp/public.db")
VERIFIER = ROOT / "scripts/verify-pur-bonn-cutover.py"
MARKER = "PUR-PUBLIC-PRIVATE-REHEARSAL-v1\n"
PUR_URL = "https://pur-umwelt.com/metallankauf"

HARNESS = r'''
use chrono::{SecondsFormat, Utc};
use schrott_mcp_ingestion::traders::{self, handlers};
use schrott_mcp_store::{InternalDb, PublicDb};
use serde_json::{json, Value};
use std::{fs, path::Path, os::unix::fs::PermissionsExt};

const SCOPE: &str = __SCOPE__;
const MARKER: &str = "PUR-PUBLIC-PRIVATE-REHEARSAL-v1\n";
fn at() -> String { Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true) }
fn check(ok: bool, code: &'static str) -> Result<(), &'static str> {
    if ok { Ok(()) } else { Err(code) }
}
async fn run(report: &mut Value) -> Result<(), &'static str> {
    let arg = std::env::args_os().nth(1).ok_or("missing_private_scope")?;
    let root = fs::canonicalize(arg).map_err(|_| "invalid_private_scope")?;
    check(root == Path::new(SCOPE), "scope_not_bound_to_harness")?;
    check(fs::symlink_metadata(&root).map_err(|_| "scope_metadata")?
        .permissions().mode() & 0o777 == 0o700, "scope_not_private")?;
    check(fs::read_to_string(root.join("OWNER")).map_err(|_| "owner_marker_missing")? == MARKER,
        "owner_marker_mismatch")?;
    let data = root.join("data");
    check(!fs::symlink_metadata(&data).map_err(|_| "data_missing")?.file_type().is_symlink(),
        "data_is_symlink")?;
    check(fs::canonicalize(&data).map_err(|_| "data_missing")? == root.join("data"),
        "data_escaped_scope")?;
    check(!fs::symlink_metadata(data.join("public.db")).map_err(|_| "clone_missing")?
        .file_type().is_symlink(), "clone_is_symlink")?;
    check(!data.join("internal.db").exists() && !data.join("username-hmac.key").exists(),
        "synthetic_internal_not_fresh")?;
    fs::OpenOptions::new().write(true).create_new(true).open(root.join("harness-once"))
        .map_err(|_| "harness_already_attempted")?;
    let registry = handlers::all();
    let matching: Vec<_> = registry.iter().filter(|h| h.url == __URL__).collect();
    check(matching.len() == 1, "pur_registry_not_unique")?;
    let handler = matching[0];
    check(handler.slug == "nw-bonn-pur-umwelt-p-u-richter", "pur_registry_not_bonn")?;
    check(!registry.iter().any(|h| h.slug ==
        "ni-hannover-p-u-richter-umweltdienste-rheinland"), "hannover_handler_registered")?;
    report["registered_handlers_for_url"] = json!(matching.len());
    // Both openers receive ONLY the bound private data directory. No seeds.
    let public = PublicDb::open(&data).map_err(|_| "private_public_open_rejected")?;
    let internal = InternalDb::open(&data).map_err(|_| "fresh_synthetic_internal_open_rejected")?;
    let client = reqwest::Client::builder().no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(60))
        .user_agent("schrott-mcp-PUR-private-rehearsal/1")
        .build().map_err(|_| "http_client_build_rejected")?;
    report["fetch_started_at"] = json!(at());
    report["handler_scrape_calls"] = json!(1);
    // One registered live handler call. No retry, fixture substitution or other URL.
    let outcome = (handler.scrape)(&client).await.map_err(|_| "live_handler_rejected")?;
    report["fetch_finished_at"] = json!(at());
    report["http_status"] = json!(outcome.status_code);
    report["source_bytes"] = json!(outcome.byte_len);
    report["parsed_prices"] = json!(outcome.prices.len());
    report["skipped_labels"] = json!(outcome.skipped_labels.len());
    check(outcome.fetch_url == __URL__ && outcome.status_code == 200
        && outcome.prices.len() == 25, "live_outcome_not_complete_pur")?;
    let cutoff = Utc::now();
    let observed = Utc::now();
    check(observed > cutoff, "clock_did_not_advance")?;
    report["record_cutoff_at"] = json!(cutoff.to_rfc3339_opts(SecondsFormat::Nanos, true));
    report["record_observed_at"] = json!(observed.to_rfc3339_opts(SecondsFormat::Nanos, true));
    report["record_calls"] = json!(1);
    // The real normal recording seam, not a bespoke SQL repair or direct store call.
    let summary = traders::record(&public, &internal, handler.slug, &outcome, &observed)
        .await.map_err(|_| "normal_record_rejected")?;
    report["record_finished_at"] = json!(at());
    report["recorded_prices"] = json!(summary.recorded);
    report["canaries"] = json!(summary.canaries.len());
    check(summary.recorded == 25 && summary.canaries.is_empty(), "record_summary_not_clean")?;
    Ok(())
}
#[tokio::main]
async fn main() {
    let mut report = json!({"started_at":at(),"purpose":"private_public_data_rehearsal"});
    let code = match run(&mut report).await {
        Ok(()) => { report["status"] = json!("pass"); 0 },
        Err(code) => { report["status"] = json!("blocked"); report["error"] = json!(code); 1 }
    };
    report["finished_at"] = json!(at());
    println!("{}", report);
    std::process::exit(code);
}
'''


class Blocked(Exception):
    pass


def need(condition, code):
    if not condition:
        raise Blocked(code)


def utc_now():
    seconds, nanos = divmod(time.time_ns(), 1_000_000_000)
    return datetime.datetime.fromtimestamp(seconds, datetime.timezone.utc).strftime(
        "%Y-%m-%dT%H:%M:%S") + f".{nanos:09}Z"


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def exclusive(path, contents):
    with path.open("xb") as stream:
        stream.write(contents)
    path.chmod(0o600)


def write_json(path, value):
    exclusive(path, (json.dumps(value, sort_keys=True, indent=2) + "\n").encode())


def owned_scope(target):
    need(target.is_dir() and not target.is_symlink(), "existing_real_target_required")
    name = "pur-public-upgrade-" + datetime.datetime.now(datetime.timezone.utc).strftime(
        "%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:12]
    scope = target / name
    scope.mkdir(mode=0o700)  # Exclusive; NEVER reuse or delete another run.
    exclusive(scope / "OWNER", MARKER.encode())
    return scope


def check_scope(scope):
    metadata = scope.lstat()
    need(stat.S_ISDIR(metadata.st_mode) and not scope.is_symlink() and
         metadata.st_uid == os.getuid() and stat.S_IMODE(metadata.st_mode) == 0o700,
         "scope_not_owned_private_directory")
    marker = scope / "OWNER"
    need(marker.is_file() and not marker.is_symlink() and marker.read_text() == MARKER,
         "scope_owner_marker_mismatch")
    need(scope.parent == ROOT / "target" and scope.name.startswith("pur-public-upgrade-"),
         "scope_outside_owned_target")


def source_manifest(source):
    need(source.is_dir(), "source_directory_missing")
    files = [source / name for name in ("Cargo.toml", "Cargo.lock")]
    for name in ("rust-toolchain.toml", "rust-toolchain"):
        if (source / name).exists():
            files.append(source / name)
    for folder in ("crates", "dossiers", ".cargo"):
        base = source / folder
        if folder != ".cargo":
            need(base.is_dir(), "source_tree_incomplete")
        if base.exists():
            need(not base.is_symlink(), "source_symlink_refused")
            for path in base.rglob("*"):
                need(not path.is_symlink(), "source_symlink_refused")
                if path.is_file():
                    files.append(path)
    manifest = {}
    for path in sorted(files):
        need(path.is_file() and not path.is_symlink(), "source_file_missing_or_symlink")
        manifest[path.relative_to(source).as_posix()] = digest(path)
    raw = json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode()
    return manifest, hashlib.sha256(raw).hexdigest()


def verify_export(source, commit, expected_tree):
    """Compare every exported file with Git object bytes; never run from the export."""
    need(not (source / ".git").exists() and not (source / "target").exists(),
         "exact_export_must_not_be_working_tree")
    need(len(commit) == 40 and all(c in "0123456789abcdef" for c in commit),
         "full_commit_hash_required")
    def git(*args):
        process = subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, timeout=60)
        need(process.returncode == 0, "source_git_object_unavailable")
        return process.stdout
    actual_commit = git("rev-parse", "--verify", commit + "^{commit}").decode().strip()
    tree = git("rev-parse", "--verify", commit + "^{tree}").decode().strip()
    need(actual_commit == commit and (expected_tree is None or expected_tree == tree),
         "source_commit_or_tree_mismatch")
    expected = {}
    for record in git("ls-tree", "-r", "-z", "--full-tree", commit).split(b"\0"):
        if not record:
            continue
        meta, raw_name = record.split(b"\t", 1)
        mode, kind, object_hash = meta.decode().split()
        need(kind == "blob" and mode in {"100644", "100755"}, "unsupported_export_object")
        name = raw_name.decode()
        need(not Path(name).is_absolute() and ".." not in Path(name).parts,
             "unsafe_export_object_path")
        expected[name] = object_hash
    found = {}
    for path in source.rglob("*"):
        need(not path.is_symlink(), "export_symlink_refused")
        if path.is_file():
            body = path.read_bytes()
            found[path.relative_to(source).as_posix()] = hashlib.sha1(
                b"blob " + str(len(body)).encode() + b"\0" + body).hexdigest()
    need(found == expected, "export_bytes_not_exact_commit")
    return {"source_commit": commit, "source_tree": tree, "export_verified_files": len(found),
            "export_byte_verified_at": utc_now()}


def freeze_source(source, scope, expected):
    manifest, hashed = source_manifest(source)
    need(expected is None or expected == hashed, "source_hash_not_expected")
    frozen = scope / "source"
    frozen.mkdir(mode=0o700)
    for name in manifest:
        destination = frozen / name
        destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        exclusive(destination, (source / name).read_bytes())
    need(source_manifest(source) == (manifest, hashed) and
         source_manifest(frozen) == (manifest, hashed), "source_changed_during_freeze")
    write_json(scope / "source-files.json", manifest)
    return frozen, hashed, len(manifest)


def public_backup(source, destination):
    """The ONLY production connection. Never use an application opener here."""
    need(source.is_file(), "production_public_missing")
    need(source.name != "internal.db", "internal_input_refused")
    exclusive(destination, b"")
    conn = sqlite3.connect(source.resolve().as_uri() + "?mode=ro", uri=True, isolation_level=None)
    try:
        conn.execute("PRAGMA query_only=ON")
        need(conn.execute("PRAGMA query_only").fetchone()[0] == 1, "backup_read_only_not_verified")
        conn.execute("BEGIN")
        names = {r[0] for r in conn.execute(
            "SELECT name FROM sqlite_master WHERE type='table' AND name IN "
            "('traders','materials','prices','current_prices','trader_materials')")}
        need(len(names) == 5 and conn.in_transaction, "input_not_public_schema")
        output = sqlite3.connect(destination.resolve().as_uri() + "?mode=rw", uri=True)
        try:
            conn.backup(output)
        finally:
            output.close()
    finally:
        if conn.in_transaction:
            conn.rollback()
        conn.close()
    destination.chmod(0o400)


def load_verifier(path):
    spec = importlib.util.spec_from_file_location("frozen_pur_postrollout_verifier", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def pinned_baseline(verifier, conn):
    try:
        before, history = verifier.baseline_snapshot(conn)
        matches = [name for name in verifier.LEGACY_TIMES
                   if verifier.same(before, verifier.expected_legacy(name))]
    except verifier.Rejected:
        raise Blocked("production_baseline_guard_rejected") from None
    need(len(matches) == 1 and len(history) == 116, "production_preimage_not_pinned")
    return matches[0], len(history)


def child_environment(target, cargo=None):
    allowed = ("PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME")
    env = {key: os.environ[key] for key in allowed if key in os.environ}
    env.update(CARGO_TARGET_DIR=str(target), CARGO_BUILD_JOBS="1", PYTHONDONTWRITEBYTECODE="1",
               RUSTUP_AUTO_INSTALL="0")
    if cargo is not None:
        env["PATH"] = str(cargo.parent) + os.pathsep + env.get("PATH", "/usr/bin:/bin")
    return env


def run_build(command, cwd, env, log):
    with log.open("xb") as output:
        result = subprocess.run(command, cwd=cwd, env=env, stdout=output,
                                stderr=subprocess.STDOUT, timeout=1200)
    need(result.returncode == 0, "external_harness_build_blocked")


def external_lock_matches_source(source_lock, harness_lock):
    def packages(path):
        return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in tomllib.loads(path.read_text())["package"] if "source" in p}
    need(packages(harness_lock) <= packages(source_lock), "harness_dependency_lock_drift")


def validate_aggregate(payload, verifier=False):
    need(type(payload) is dict, "child_output_not_aggregate_json")
    if verifier:
        need(set(payload) <= {"purpose", "predeploy_approval", "status", "error", "read_only",
                             "single_snapshot_per_database", "counts"},
             "verifier_output_not_aggregate")
        need(type(payload.get("counts", {})) is dict and
             all(type(n) is int for n in payload.get("counts", {}).values()),
             "verifier_counts_not_aggregate")
    else:
        integers = {"registered_handlers_for_url", "handler_scrape_calls", "http_status",
                    "source_bytes", "parsed_prices", "skipped_labels", "record_calls",
                    "recorded_prices", "canaries"}
        timestamps = {"started_at", "finished_at", "fetch_started_at", "fetch_finished_at",
                      "record_cutoff_at", "record_observed_at", "record_finished_at"}
        need(set(payload) <= integers | timestamps | {"purpose", "status", "error"},
             "harness_output_not_aggregate")
        need(all(type(payload[k]) is int for k in integers & payload.keys()),
             "harness_counts_not_aggregate")
        need(all(type(payload[k]) is str and len(payload[k]) <= 40
                 for k in timestamps & payload.keys()), "harness_times_not_aggregate")
    return payload


def rehearse(args, result, scope):
    check_scope(scope)
    if args.expect_commit:
        result.update(verify_export(args.source.resolve(), args.expect_commit, args.expect_tree))
    else:
        need(args.expect_tree is None, "expected_tree_requires_commit")
    source, source_hash, file_count = freeze_source(args.source.resolve(), scope, args.expect_source_sha256)
    result.update(source_sha256=source_hash, source_files=file_count,
                  source_binding="frozen_content_snapshot_not_release_binary",
                  source_input=str(args.source.resolve()), helper_sha256=digest(Path(__file__)))
    # An exported-source rehearsal must not silently borrow a working-tree checker.
    verifier_source = args.source.resolve() / "scripts/verify-pur-bonn-cutover.py"
    need(verifier_source.is_file() and not verifier_source.is_symlink(),
         "source_verifier_missing_or_symlink")
    verifier_bytes = verifier_source.read_bytes()
    exclusive(scope / "verifier.py", verifier_bytes)
    result["verifier_sha256"] = digest(scope / "verifier.py")
    need(result["verifier_sha256"] == digest(verifier_source), "verifier_changed_during_freeze")
    verifier = load_verifier(scope / "verifier.py")
    harness = scope / "harness"
    harness.mkdir(mode=0o700)
    code = HARNESS.replace("__SCOPE__", json.dumps(str(scope))).replace("__URL__", json.dumps(PUR_URL))
    exclusive(harness / "main.rs", code.encode())
    manifest = f'''[package]
name = "pur-bonn-public-probe"
version = "0.0.0"
edition = "2021"
[workspace]
[[bin]]
name = "pur-bonn-public-probe"
path = "main.rs"
[dependencies]
schrott-mcp-ingestion = {{ path = {json.dumps(str(source / "crates/ingestion"))} }}
schrott-mcp-store = {{ path = {json.dumps(str(source / "crates/store"))} }}
chrono = "0.4"
reqwest = {{ version = "0.12", default-features = false, features = ["json", "rustls-tls-webpki-roots"] }}
serde_json = "1"
tokio = {{ version = "1", features = ["full"] }}
'''
    exclusive(harness / "Cargo.toml", manifest.encode())
    exclusive(harness / "Cargo.lock", (source / "Cargo.lock").read_bytes())
    for name in ("rust-toolchain.toml", "rust-toolchain"):
        if (source / name).is_file():
            exclusive(harness / name, (source / name).read_bytes())
    result["harness_source_sha256"] = digest(harness / "main.rs")
    result["harness_manifest_sha256"] = digest(harness / "Cargo.toml")
    result["build_started_at"] = utc_now()
    cargo = args.cargo or Path(shutil.which("cargo") or Path.home() / ".cargo/bin/cargo")
    cargo = cargo.absolute()  # Preserve the rustup proxy's argv[0], not its symlink target.
    need(cargo.is_file() and os.access(cargo, os.X_OK), "cargo_not_available")
    env = child_environment(ROOT / "target", cargo)
    for label, command in (("cargo_version", [str(cargo), "--version"]),
                           ("rustc_version", ["rustc", "--version"])):
        version = subprocess.run(command, cwd=harness, env=env, capture_output=True,
                                 text=True, timeout=30)
        need(version.returncode == 0, "toolchain_not_available")
        result[label] = version.stdout.strip()
    run_build([str(cargo), "build", "--offline", "--manifest-path", str(harness / "Cargo.toml"), "-j1"],
              harness, env, scope / "build.log")
    result["build_finished_at"] = utc_now()
    external_lock_matches_source(source / "Cargo.lock", harness / "Cargo.lock")
    result["source_cargo_lock_sha256"] = digest(source / "Cargo.lock")
    result["harness_cargo_lock_sha256"] = digest(harness / "Cargo.lock")
    built = ROOT / "target/debug/pur-bonn-public-probe"
    exclusive(scope / "probe", built.read_bytes())
    (scope / "probe").chmod(0o700)
    result["harness_binary_sha256"] = digest(scope / "probe")
    result["backup_started_at"] = utc_now()
    public_backup(PRODUCTION_PUBLIC, scope / "before.db")
    result["backup_finished_at"] = utc_now()
    before_hash = digest(scope / "before.db")
    result["frozen_before_sha256"] = before_hash
    before_conn = verifier.open_read_only(scope / "before.db")
    try:
        result["baseline_manifest"], result["original_price_rows"] = pinned_baseline(
            verifier, before_conn)
    finally:
        before_conn.rollback()
        before_conn.close()
    data = scope / "data"
    data.mkdir(mode=0o700)
    exclusive(data / "public.db", b"")
    shutil.copyfile(scope / "before.db", data / "public.db")
    check_scope(scope)
    process = subprocess.run([str(scope / "probe"), str(scope)], cwd=scope, env=env,
                             capture_output=True, text=True, timeout=120)
    evidence = validate_aggregate(json.loads(process.stdout))
    result["handler"] = evidence
    write_json(scope / "handler.json", evidence)
    need(process.returncode == 0 and evidence.get("status") == "pass", "live_handler_or_record_blocked")
    try:
        verifier.utc_key(evidence["record_cutoff_at"])
    except verifier.Rejected:
        raise Blocked("invalid_record_cutoff") from None
    process = subprocess.run(
        [sys.executable, "-B", str(scope / "verifier.py"), "--db", str(data / "public.db"),
         "--before-db", str(scope / "before.db"), "--rollout-at", evidence["record_cutoff_at"]],
        cwd=scope, env=env, capture_output=True, text=True, timeout=60)
    checked = validate_aggregate(json.loads(process.stdout), verifier=True)
    result["verification"] = checked
    write_json(scope / "verification.json", checked)
    need(process.returncode == 0 and checked.get("status") == "pass", "post_transition_verifier_blocked")
    counts = checked["counts"]
    need(counts["bonn_current_prices"] == 27 and counts["hannover_current_prices"] == 0
         and counts["hannover_acceptances"] == 0
         and counts["misattributed_branch_corrections"] == 25
         and counts["superseded_mapping_corrections"] == 10
         and counts["unchanged_original_price_rows"] == 116, "required_rehearsal_counts_not_met")
    need(digest(scope / "before.db") == before_hash, "frozen_before_changed")
    need(source_manifest(source)[1] == source_hash, "frozen_source_changed")
    need(digest(scope / "verifier.py") == result["verifier_sha256"] and
         digest(scope / "probe") == result["harness_binary_sha256"], "frozen_tool_changed")
    result["working_public_sha256"] = digest(data / "public.db")
    result["status"] = "pass"


def self_test(scope):
    """Limited guard tests, no network/production/Rust; retain tiny owned artifacts."""
    check_scope(scope)
    tests = 0
    fixture = scope / "fixture-public.db"
    conn = sqlite3.connect(fixture)
    for table in ("traders", "materials", "prices", "current_prices", "trader_materials"):
        conn.execute(f'CREATE TABLE "{table}"(id INTEGER PRIMARY KEY)')
        conn.execute(f'INSERT INTO "{table}" VALUES(116)')
    conn.commit()
    conn.close()
    old_hash = digest(fixture)
    public_backup(fixture, scope / "fixture-before.db")
    need(digest(fixture) == old_hash, "self_test_backup_changed_source")
    copied = sqlite3.connect((scope / "fixture-before.db").as_uri() + "?mode=ro", uri=True)
    try:
        need(all(copied.execute(f'SELECT id FROM "{table}"').fetchall() == [(116,)]
                 for table in ("traders", "materials", "prices", "current_prices", "trader_materials")),
             "self_test_backup_changed_values")
    finally:
        copied.close()
    tests += 1
    for operation in (
        lambda: exclusive(fixture, b"overwrite"),
        lambda: public_backup(scope / "missing.db", scope / "uncreated.db"),
        lambda: validate_aggregate({"status": "pass", "raw_rows": ["forbidden"]}),
        lambda: validate_aggregate({"counts": {"private": "forbidden"}}, verifier=True),
    ):
        try:
            operation()
        except (Blocked, FileExistsError):
            tests += 1
        else:
            raise Blocked("self_test_guard_did_not_reject")
    need(not (scope / "uncreated.db").exists(), "self_test_missing_created_file")
    tests += 1
    old = (scope / "OWNER").read_text()
    (scope / "OWNER").write_text("wrong marker")
    try:
        check_scope(scope)
    except Blocked:
        tests += 1
    else:
        raise Blocked("self_test_wrong_marker_accepted")
    finally:
        (scope / "OWNER").write_text(old)
    verifier = load_verifier(VERIFIER)
    conn = verifier.open_read_only(scope / "fixture-before.db")
    try:
        try:
            pinned_baseline(verifier, conn)
        except Blocked as error:
            need(str(error) == "production_baseline_guard_rejected",
                 "self_test_baseline_guard_wrong_error")
            tests += 1
        else:
            raise Blocked("self_test_partial_baseline_accepted")
    finally:
        conn.rollback()
        conn.close()
    return tests


def main(argv=None):
    os.umask(0o077)
    sys.dont_write_bytecode = True
    result = {"purpose": "private_public_data_rehearsal", "release_approval": False,
              "production_app_opened": False, "started_at": utc_now(), "status": "blocked"}
    scope = None
    try:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--source", "--source-root", dest="source", type=Path,
                            help="explicit repo/exported source; privately frozen before build")
        parser.add_argument("--expect-commit", help="byte-verify an exact export against this full Git commit")
        parser.add_argument("--expect-tree", help="also require the supplied exact Git tree hash")
        parser.add_argument("--cargo", type=Path, help="optional cargo/rustup proxy path")
        parser.add_argument("--expect-source-sha256", help="optional prior content-manifest hash; fail on mismatch")
        parser.add_argument("--self-test", action="store_true", help="only limited local guard tests, no production or HTTP")
        args = parser.parse_args(argv)
        need(args.self_test or args.source is not None, "explicit_source_required")
        scope = owned_scope(ROOT / "target")
        result["evidence_scope"] = str(scope.relative_to(ROOT))
        if args.self_test:
            result.update(status="pass", limited_guard_tests=self_test(scope))
        else:
            # Serializes this helper's shared target binary copy, not workspace tests.
            with (ROOT / "target/.pur-public-probe.lock").open("a") as lock:
                try:
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                except BlockingIOError:
                    raise Blocked("another_public_rehearsal_running") from None
                need(shutil.disk_usage(ROOT / "target").free >= 2 * 1024**3, "insufficient_disk_headroom")
                rehearse(args, result, scope)
    except Blocked as error:
        result["error"] = str(error)
    except (OSError, sqlite3.Error, subprocess.SubprocessError, ValueError, KeyError, TypeError,
            AttributeError):
        result["error"] = "rehearsal_step_failed"
    result["finished_at"] = utc_now()
    if scope is not None:
        write_json(scope / "result.json", result)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["status"] == "pass" else 1


if __name__ == "__main__":
    sys.exit(main())
