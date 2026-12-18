#!/usr/bin/env python3
"""Frozen-window cutover of the already-built, pinned candidate f7ebbb9e.

Requires RELEASE_SHORT, RELEASE_COMMIT, RELEASE_TREE, RELEASE_TARGET_SLUGS
(the effective 72-slug JSON array), and RELEASE_APPROVAL (a root-owned 0600
JSON file). Approval schema v1: approved=true, candidate_commit,
candidate_tree, probe_manifest_sha256, binary_sha256={server,query_worker},
rollout_script_sha256, workspace_tests_log_sha256, target_slugs_sha256.
All digests describe the exact reviewed files, not a rebuild of today's tree.

Maintenance must be prepared externally. This script NEVER removes its flag,
restores a production database, or issues SQL writes against production.
Success means technically verified but STILL FROZEN for coordinated review.
"""

import fcntl
import hashlib
import hmac
import io
import json
import os
import re
import shutil
import signal
import sqlite3
import stat
import subprocess
import sys
import time
import urllib.error
import urllib.request
import zipfile
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ROOT_UID = 0
COMMIT = "f7ebbb9e851e77e013e1dde32374da728826bb9c"
TREE = "9377db583fb9c5a9f8a93652fcec5df061eca4c9"
SHORT = "f7ebbb9e"
PUBLIC_ORIGIN = "https://schrottindex.de"
LOCAL_ORIGIN = "http://127.0.0.1:4001"
SERVICE = "schrott-mcp.service"
BINARIES = {"server": "schrott-mcp-server", "query_worker": "schrott-mcp-query-worker"}
DATABASES = ("public.db", "internal.db")
KEY = "username-hmac.key"


class RolloutError(Exception):
    """Only fixed, non-secret diagnostic messages belong in this exception."""


def require(condition, message):
    if not condition:
        raise RolloutError(message)


@dataclass(frozen=True)
class Config:
    root: Path
    probe: Path
    approval: Path
    targets_file: Path
    prod: Path = Path("/var/lib/schrott-mcp")
    bin_dir: Path = Path("/usr/local/bin")
    backup_root: Path = Path("/root/Documents/schrott-mcp-rollout-backups")
    maintenance: Path = Path("/run/schrott-mcp-maintenance")
    lock: Path = Path("/run/schrott-mcp-release.lock")
    script: Path = Path(__file__).resolve()

    @property
    def probe_manifest(self):
        return self.probe / "predeploy-probe-manifest.json"

    @property
    def tests_log(self):
        return self.probe / "workspace-tests.log"

    def binary(self, label):
        return self.probe / "build/release" / BINARIES[label]


def config_from_env():
    require(os.environ.get("RELEASE_SHORT") == SHORT, "RELEASE_SHORT must match the pinned candidate")
    require(os.environ.get("RELEASE_COMMIT") == COMMIT, "RELEASE_COMMIT must be the full pinned commit")
    require(os.environ.get("RELEASE_TREE") == TREE, "RELEASE_TREE must be the full pinned tree")
    require(bool(os.environ.get("RELEASE_APPROVAL")), "RELEASE_APPROVAL is required")
    require(bool(os.environ.get("RELEASE_TARGET_SLUGS")), "RELEASE_TARGET_SLUGS is required")
    return Config(ROOT, ROOT / f"target/predeploy-{SHORT}",
                  Path(os.environ["RELEASE_APPROVAL"]), Path(os.environ["RELEASE_TARGET_SLUGS"]))


def now():
    return datetime.now(timezone.utc).isoformat()


def sha256(path):
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def protected_read(path, label, mode=None):
    """Read a root-owned regular file without following its final symlink."""
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except FileNotFoundError:
        raise RolloutError(f"{label} is missing") from None
    except OSError:
        raise RolloutError(f"{label} could not be opened safely") from None
    with os.fdopen(fd, "rb") as fh:
        info = os.fstat(fh.fileno())
        require(stat.S_ISREG(info.st_mode) and info.st_uid == ROOT_UID,
                f"{label} must be a root-owned regular file")
        require(not info.st_mode & 0o022, f"{label} must not be group/world writable")
        if mode is not None:
            require(stat.S_IMODE(info.st_mode) == mode, f"{label} has unsafe permissions")
        return fh.read()


def test_summary(log):
    pattern = re.compile(r"^test result: .*?(\d+) passed; (\d+) failed; (\d+) ignored;")
    summary = {"suites": 0, "passed": 0, "failed": 0, "ignored": 0}
    for line in log.read_text().splitlines():
        match = pattern.match(line.strip())
        if match:
            summary["suites"] += 1
            for name, value in zip(("passed", "failed", "ignored"), match.groups()):
                summary[name] += int(value)
    return summary


def gate_check(cfg):
    approval = json.loads(protected_read(cfg.approval, "approval", 0o600))
    require(approval.get("schema_version") == 1 and approval.get("approved") is True,
            "explicit schema-v1 approval is required")
    manifest = json.loads(cfg.probe_manifest.read_text())
    binary_hashes = {label: sha256(cfg.binary(label)) for label in BINARIES}
    binding = {
        "candidate_commit": COMMIT,
        "candidate_tree": TREE,
        "probe_manifest_sha256": sha256(cfg.probe_manifest),
        "binary_sha256": binary_hashes,
        "rollout_script_sha256": sha256(cfg.script),
        "workspace_tests_log_sha256": sha256(cfg.tests_log),
        "target_slugs_sha256": sha256(cfg.targets_file),
    }
    for name, value in binding.items():
        require(approval.get(name) == value, f"approval binding mismatch: {name}")
    require(manifest.get("repository_head") == COMMIT, "probe manifest candidate commit mismatch")
    require(manifest.get("repository_tree") == TREE, "probe manifest candidate tree mismatch")
    build = manifest.get("build_binding", {})
    require(build.get("binary_sha256") == binary_hashes, "binary digests differ from probe manifest")
    tree = build.get("tree_binding", {})
    require(tree.get("identical_to_commit") is True and tree.get("commit") == COMMIT
            and tree.get("mismatched_or_missing") == [], "exported source tree binding is invalid")
    fmt = build.get("format_check", {})
    require(fmt.get("exit_code") == 0 and fmt.get("passed") is True, "format gate failed")
    fmt_log = cfg.probe / "fmt-check.log"
    require(fmt.get("log") == str(fmt_log.relative_to(cfg.root))
            and fmt.get("log_sha256") == sha256(fmt_log), "format log binding mismatch")
    tests = build.get("workspace_tests", {})
    summary = test_summary(cfg.tests_log)
    require(tests.get("log") == str(cfg.tests_log.relative_to(cfg.root))
            and tests.get("log_sha256") == binding["workspace_tests_log_sha256"],
            "workspace test log binding mismatch")
    require(tests.get("summary") == summary and summary["passed"] == 975
            and summary["failed"] == 0 and summary["suites"] > 0,
            "workspace test log must certify 975 passed and zero failed")
    log = cfg.tests_log.read_text()
    require(re.findall(r"^exit_code: (.*)$", log, re.M) == ["0"]
            and f"cwd: {cfg.probe / 'src'}\n" in log
            and f"target_dir: {cfg.probe / 'build'}\n" in log
            and log.startswith("command: cargo test --workspace --locked --offline\n"),
            "workspace test command/source/exit binding is invalid")
    first = manifest.get("first_boot", {}).get("seed_rows_written")
    require(type(first) is int and first >= 0, "missing first-boot seed measurement")
    require(manifest.get("second_boot", {}).get("seed_rows_written") == 0,
            "second boot seed gate is not idempotent")
    delta = manifest.get("effective_delta", {})
    require(delta.get("all_changes_explained_by_seed") is True, "unexplained seed changes")
    require(manifest.get("clear_directive_check", {}).get("all_clears_applied") is True,
            "clear-directive gate failed")
    require(manifest.get("query_worker", {}).get("all_targets_read") is True,
            "query worker did not read every target")
    require(manifest.get("production_integrity", {}).get("production_untouched") is True,
            "probe does not certify untouched production")
    targets = json.loads(cfg.targets_file.read_text())
    require(isinstance(targets, list) and len(targets) == 72
            and all(isinstance(s, str) and re.fullmatch(r"[a-z0-9-]+", s) for s in targets)
            and len(set(targets)) == 72, "target scope must contain 72 unique effective slugs")
    expected = [r["slug"] for r in delta.get("changed_rows", [])]
    require(delta.get("changed_trader_count") == 72 and len(expected) == 72
            and set(targets) == set(expected), "target scope differs from the effective seed delta")
    return {"approval_binding": binding, "workspace_tests": summary, "targets": targets}


@contextmanager
def release_lock(path):
    fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
    try:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and info.st_uid == ROOT_UID
                and stat.S_IMODE(info.st_mode) == 0o600, "release lock has unsafe ownership or mode")
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RolloutError("another release holds the exclusive lock") from None
        yield
    finally:
        os.close(fd)  # Do not unlink the lock inode.


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def http_get(url):
    """Bounded GET, verified TLS, no proxy/redirect bypass, never log bodies."""
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    request = urllib.request.Request(url, headers={"User-Agent": "schrott-release-smoke/1"})
    try:
        response = opener.open(request, timeout=5)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        body = response.read((4 << 20) + 1)
        require(len(body) <= 4 << 20, "HTTP smoke response exceeded size limit")
        return response.code, dict(response.headers.items()), body


def verify_freeze(cfg):
    flag = protected_read(cfg.maintenance, "maintenance flag")
    require(flag in (COMMIT.encode(), (COMMIT + "\n").encode()),
            "maintenance flag must contain the exact full candidate commit")
    statuses = {}
    for path in ("/", "/mcp"):
        code, _, _ = http_get(PUBLIC_ORIGIN + path)
        require(code == 503, f"public freeze check failed: {path} must return 503")
        statuses[path] = code
    return statuses


def systemctl(*args, allowed=(0,)):
    result = subprocess.run(["systemctl", *args, SERVICE], capture_output=True, text=True, timeout=45)
    require(result.returncode in allowed, f"systemctl {args[0]} failed")
    return result.stdout.strip()


def service_state():
    state = systemctl("is-active", allowed=(0, 3))
    require(state in ("active", "inactive", "failed"), "service state is not stable")
    return state


def stop_service():
    require(systemctl("show", "-p", "KillMode", "--value") == "control-group",
            "service must use KillMode=control-group to stop all private writers")
    systemctl("stop")
    require(service_state() == "inactive", "service did not stop")
    for prop in ("MainPID", "ControlPID"):
        require(systemctl("show", "-p", prop, "--value") == "0",
                "service still has a private writer process")


def secure_dir(path):
    path.mkdir(mode=0o700, exist_ok=True)
    info = path.lstat()
    require(stat.S_ISDIR(info.st_mode) and info.st_uid == ROOT_UID
            and stat.S_IMODE(info.st_mode) == 0o700, "backup directory must be root-owned mode 0700")


def write_json(path, value):
    tmp = path.with_suffix(".json.new")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w") as fh:
        json.dump(value, fh, indent=2)
        fh.write("\n")
        fh.flush()
        os.fsync(fh.fileno())
    os.replace(tmp, path)
    sync_directory(path.parent)


def sync_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def file_metadata(path):
    return {"sha256": sha256(path), "size_bytes": path.stat().st_size,
            "mode": oct(stat.S_IMODE(path.stat().st_mode))}


def protected_copy(source, dest, mode):
    require(stat.S_ISREG(source.lstat().st_mode), "backup source must be a regular file")
    fd = os.open(dest, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, mode)
    with os.fdopen(fd, "wb") as target, source.open("rb") as src:
        os.fchmod(target.fileno(), mode)
        shutil.copyfileobj(src, target)
        target.flush()
        os.fsync(target.fileno())
    return file_metadata(dest)


def readonly_db(path):
    require(stat.S_ISREG(path.lstat().st_mode), "database source must be a regular file")
    conn = sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True, timeout=5)
    conn.execute("PRAGMA query_only=ON")
    return conn


def db_counts(path):
    conn = readonly_db(path)
    try:
        counts = {}
        for table in ("traders", "materials", "prices", "current_prices", "trader_materials"):
            try:
                counts[table] = conn.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0]
            except sqlite3.Error:
                counts[table] = None
        counts["user_version"] = conn.execute("PRAGMA user_version").fetchone()[0]
        counts["foreign_key_violations"] = sum(1 for _ in conn.execute("PRAGMA foreign_key_check"))
        require(conn.execute("PRAGMA quick_check").fetchall() == [("ok",)], "database quick_check failed")
        return counts
    finally:
        conn.close()


def backup_database(source, dest):
    """SQLite backup includes committed WAL frames; never checkpoint/write source."""
    fd = os.open(dest, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    os.close(fd)
    src = readonly_db(source)
    dst = sqlite3.connect(dest)
    deadline = time.monotonic() + 120

    def progress(status, remaining, total):
        require(time.monotonic() < deadline, "read-only SQLite backup timed out")

    try:
        src.backup(dst, pages=256, progress=progress, sleep=0.1)
    finally:
        dst.close()
        src.close()
    with dest.open("rb") as fh:
        os.fsync(fh.fileno())
    return {**file_metadata(dest), "counts": db_counts(dest),
            "source": "SQLite backup API; mode=ro; query_only=ON; service stopped"}


def snapshot_pair(cfg, directory, post_upgrade=False, previous_key=None):
    secure_dir(directory)
    require(service_state() == "inactive", "snapshots require a stopped service")
    key_path = cfg.prod / KEY
    present = key_path.exists() or key_path.is_symlink()
    key = protected_read(key_path, "username key", 0o600) if present else None
    require(key is None or len(key) == 32, "username key must contain exactly 32 bytes")
    require(not post_upgrade or key is not None, "post-upgrade username key is missing")
    result = {"captured_utc": now(), "service_state": "inactive", "database_backups": {},
              "username_key": {"present": present}}
    if key is not None:
        result["username_key"].update(protected_copy(key_path, directory / KEY, 0o600))
        require(result["username_key"]["sha256"] == hashlib.sha256(key).hexdigest(),
                "username key changed while being backed up")
    for name in DATABASES:
        result["database_backups"][name] = backup_database(cfg.prod / name, directory / name)
    if post_upgrade:
        digest = result["username_key"]["sha256"]
        require(previous_key is None or previous_key == digest, "existing username key changed during upgrade")
        # Candidate's domain-separated key sentinel, not any original user value.
        check = "u1_" + hmac.new(key, b"schrottindex.username.v1\0\0installation-key-check",
                                  hashlib.sha256).hexdigest()
        conn = readonly_db(directory / "internal.db")
        try:
            row = conn.execute("SELECT key_check FROM account_privacy_state WHERE id = 1").fetchone()
            require(row is not None and hmac.compare_digest(row[0], check),
                    "post-upgrade internal DB/key pairing check failed")
        finally:
            conn.close()
        result["pairing"] = {
            "verified": True, "method": "candidate username HMAC installation sentinel",
            "internal_db_sha256": result["database_backups"]["internal.db"]["sha256"],
            "username_key_sha256": digest,
            "restore_together_only": True,
        }
    write_json(directory / "snapshot.json", result)
    sync_directory(directory)
    return result


def restrict_private_modes(cfg):
    """Authorized metadata hardening only; public DB/WAL and umask stay unchanged."""
    modes = {}
    for name in ("internal.db", "internal.db-wal", "internal.db-shm"):
        path = cfg.prod / name
        try:
            info = path.lstat()
        except FileNotFoundError:
            require(name != "internal.db", "internal database is missing")
            continue
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1,
                "private DB files must not be links or nonregular files")
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        try:
            opened = os.fstat(fd)
            require(stat.S_ISREG(opened.st_mode) and opened.st_nlink == 1 and opened.st_ino == info.st_ino
                    and opened.st_dev == info.st_dev, "private DB file changed during mode hardening")
            os.fchmod(fd, 0o600)
            os.fsync(fd)
            modes[name] = "0o600"
        finally:
            os.close(fd)
    return modes


def install_binaries(cfg, hashes):
    for label, name in BINARIES.items():
        source, target = cfg.binary(label), cfg.bin_dir / name
        require(sha256(source) == hashes[label], "approved binary changed before installation")
        mode = stat.S_IMODE(target.stat().st_mode)
        require(mode in (0o755, 0o700), "installed binary has unexpected permissions")
        tmp = cfg.bin_dir / f".{name}.{os.getpid()}.new"
        protected_copy(source, tmp, mode)
        require(sha256(tmp) == hashes[label], "staged binary digest mismatch")
        os.replace(tmp, target)
        sync_directory(cfg.bin_dir)
        require(sha256(target) == hashes[label], "installed binary digest mismatch")


def wait_health():
    for _ in range(60):
        try:
            code, _, body = http_get(LOCAL_ORIGIN + "/health")
            health = json.loads(body)
            if code == 200 and health.get("ok") is True and health.get("service") == "schrott-mcp":
                require(service_state() == "active", "health answered but service is not active")
                return {"http_status": 200, "ok": True, "service": "schrott-mcp"}
        except (OSError, ValueError, urllib.error.URLError):
            pass
        time.sleep(1)
    raise RolloutError("service health did not become valid within 60 attempts")


def http_smoke():
    result = {}
    # Content/owner-readiness flags are not transport/server failures.
    for path in ("/", "/plugin", "/privacy", "/terms", "/support"):
        code, headers, body = http_get(LOCAL_ORIGIN + path)
        content_type = next((v for k, v in headers.items() if k.lower() == "content-type"), "")
        require(code == 200 and "text/html" in content_type and body,
                f"local HTTP page smoke failed: {path}")
        result[path] = {"http_status": code, "size_bytes": len(body)}
    code, headers, body = http_get(LOCAL_ORIGIN + "/downloads/schrottindex-plugin.zip")
    content_type = next((v for k, v in headers.items() if k.lower() == "content-type"), "")
    require(code == 200 and "application/zip" in content_type, "plugin ZIP HTTP smoke failed")
    with zipfile.ZipFile(io.BytesIO(body)) as archive:
        expected = {"plugin.json", "mcp.json", "openai-auth.json", "README.md",
                    "skills/schrottindex/SKILL.md",
                    "skills/schrottindex/references/schema.md",
                    "skills/schrottindex/references/queries.sql"}
        require(len(archive.infolist()) == 7 and set(archive.namelist()) == expected
                and sum(info.file_size for info in archive.infolist()) <= 4 << 20,
                "plugin ZIP contents smoke failed")
        require(archive.testzip() is None, "plugin ZIP CRC smoke failed")
        for name in ("plugin.json", "mcp.json", "openai-auth.json"):
            json.loads(archive.read(name))
        schema = archive.read("skills/schrottindex/references/schema.md")
        require(b"CREATE TABLE traders" in schema and b"username_hash" not in schema,
                "plugin ZIP public schema smoke failed")
    result["plugin_zip"] = {"http_status": code, "entries": 7,
                            "sha256": hashlib.sha256(body).hexdigest()}
    return result


def latest_run_id(cfg):
    conn = readonly_db(cfg.prod / "internal.db")
    try:
        return conn.execute("SELECT COALESCE(MAX(id), 0) FROM ingestion_runs").fetchone()[0]
    finally:
        conn.close()


def wait_natural_run(cfg, baseline, started):
    for _ in range(120):
        conn = readonly_db(cfg.prod / "internal.db")
        try:
            row = conn.execute(
                "SELECT id, started_at, finished_at, status FROM ingestion_runs "
                "WHERE id > ? AND julianday(started_at) >= julianday(?) "
                "AND julianday(finished_at) >= julianday(started_at) "
                "AND status IN ('ok', 'partial', 'warning') ORDER BY id DESC LIMIT 1",
                (baseline, started)).fetchone()
        finally:
            conn.close()
        if row:
            return dict(zip(("id", "started_at", "finished_at", "status"), row))
        time.sleep(5)
    raise RolloutError("no valid completed natural scheduler run within 120 attempts")


def verify_targets(cfg, targets):
    conn = readonly_db(cfg.prod / "public.db")
    try:
        conn.row_factory = sqlite3.Row
        rows = conn.execute(
            "SELECT slug, lat, lon, dropoff_json FROM traders WHERE slug IN ("
            + ",".join("?" for _ in targets) + ") ORDER BY slug", targets).fetchall()
    finally:
        conn.close()
    require({row["slug"] for row in rows} == set(targets), "post-upgrade target rows are missing")
    # The effective delta is not a blanket geo/dropoff-clear directive.
    return {"checked_utc": now(), "target_count": len(rows),
            "geo_cleared": [r["slug"] for r in rows if r["lat"] is None and r["lon"] is None],
            "geo_present_count": sum(r["lat"] is not None or r["lon"] is not None for r in rows),
            "dropoff_nonempty_count": sum(r["dropoff_json"] != "{}" for r in rows),
            "counts": db_counts(cfg.prod / "public.db")}


def cutover(cfg):
    phase, disrupted, out_dir = "approval gate", False, None
    manifest = {"captured_utc": now(), "release_source_commit": COMMIT,
                "release_source_tree": TREE, "direct_production_sql_write": False,
                "automatic_restore": False, "maintenance_removed": False}
    try:
        gate = gate_check(cfg)
        manifest.update(gate)
        phase = "public maintenance freeze"
        manifest["freeze_checks"] = verify_freeze(cfg)
        phase = "publish backup root"
        secure_dir(cfg.backup_root)
        # Publish even an existing root: a prior attempt may have failed this barrier.
        sync_directory(cfg.backup_root.parent)
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
        out_dir = cfg.backup_root / f"rollout-{SHORT}-{stamp}"
        phase = "publish rollout backup directory"
        out_dir.mkdir(mode=0o700)  # Refuse reuse of an earlier backup directory.
        sync_directory(cfg.backup_root)  # Persist the new release-directory entry.
        phase = "record initial state"
        manifest["pre_rollout_service_state"] = service_state()
        manifest["pre_rollout_service_start"] = systemctl("show", "-p", "ExecMainStartTimestamp", "--value")
        manifest["pre_rollout_service_kill_mode"] = systemctl("show", "-p", "KillMode", "--value")
        manifest["pre_rollout_installed_binary_sha256"] = {
            label: sha256(cfg.bin_dir / name) for label, name in BINARIES.items()}
        manifest["pre_rollout_username_key_present"] = (cfg.prod / KEY).exists()
        manifest["status"] = "initial_state_recorded"
        write_json(out_dir / "manifest.json", manifest)
        phase = "stop before pre-upgrade backups"
        disrupted = True  # A partially failed stop still requires containment.
        stop_service()
        phase = "restrict stopped private DB file permissions"
        manifest["private_file_mode_hardening"] = restrict_private_modes(cfg)
        phase = "pre-upgrade DB/key/binary backups"
        manifest["pre_upgrade"] = snapshot_pair(cfg, out_dir / "pre-upgrade")
        manifest["installed_binary_backups"] = {
            label: protected_copy(cfg.bin_dir / name, out_dir / name, 0o700)
            for label, name in BINARIES.items()}
        manifest["status"] = "pre_upgrade_backups_complete"
        write_json(out_dir / "manifest.json", manifest)
        phase = "recheck approval and freeze before install"
        require(gate_check(cfg) == gate, "approved artifacts changed during backup")
        verify_freeze(cfg)
        phase = "install exact approved binaries"
        install_binaries(cfg, gate["approval_binding"]["binary_sha256"])
        baseline = latest_run_id(cfg)
        started = now()
        phase = "restrict private DB file permissions"
        manifest["private_file_mode_hardening"] = restrict_private_modes(cfg)
        phase = "start candidate migrations and health"
        systemctl("start")
        manifest["candidate_started_utc"] = started
        manifest["health"] = wait_health()
        phase = "plugin and legal HTTP smoke"
        manifest["http_smoke"] = http_smoke()
        phase = "natural scheduler run"
        manifest["natural_run"] = wait_natural_run(cfg, baseline, started)
        phase = "read-only effective target verification"
        manifest["verification"] = verify_targets(cfg, gate["targets"])
        write_json(out_dir / "post-rollout-verification.json", manifest["verification"])
        phase = "stop for post-upgrade DB/key pairing snapshot"
        verify_freeze(cfg)
        stop_service()
        phase = "post-upgrade DB/key pairing snapshot"
        old_key = manifest["pre_upgrade"]["username_key"].get("sha256")
        manifest["post_upgrade"] = snapshot_pair(cfg, out_dir / "post-upgrade", True, old_key)
        manifest["status"] = "post_upgrade_pair_verified"
        write_json(out_dir / "manifest.json", manifest)
        phase = "final frozen start and health"
        verify_freeze(cfg)
        manifest["final_private_file_modes"] = restrict_private_modes(cfg)
        systemctl("start")
        manifest["final_health"] = wait_health()
        final_key = protected_read(cfg.prod / KEY, "final username key", 0o600)
        require(hashlib.sha256(final_key).hexdigest()
                == manifest["post_upgrade"]["pairing"]["username_key_sha256"],
                "username key changed after the paired post-upgrade snapshot")
        manifest["final_freeze_checks"] = verify_freeze(cfg)
        manifest["status"] = "verified_maintenance_retained"
        write_json(out_dir / "manifest.json", manifest)
        print(json.dumps({"status": manifest["status"], "backup_dir": str(out_dir),
                          "target_count": len(gate["targets"]),
                          "maintenance": "retained; coordinated review required before unblocking"}))
        return 0
    except (Exception, KeyboardInterrupt) as error:
        # Never print arbitrary exception text, process output, DB rows or HTTP bodies.
        failure = str(error) if isinstance(error, RolloutError) else type(error).__name__
        containment = "not disrupted"
        if disrupted:
            try:
                stop_service()
                containment = "service stopped"
            except (Exception, KeyboardInterrupt):
                containment = "STOP FAILED; operator must stop service and preserve freeze immediately"
        manifest.update(status="failed_maintenance_retained", failed_phase=phase,
                        failure=failure, containment=containment)
        if out_dir is not None:
            try:
                write_json(out_dir / "manifest.json", manifest)
            except Exception:
                containment += "; failure manifest write failed"
        print(json.dumps({"status": "BLOCKED", "phase": phase, "failure": failure,
                          "containment": containment, "maintenance": "never removed by rollout",
                          "recovery": "coordinated frozen-window recovery; NO automatic DB restore"}))
        return 2


def main(cfg=None):
    try:
        require(os.geteuid() == ROOT_UID, "rollout requires root")
        cfg = cfg or config_from_env()
        with release_lock(cfg.lock):
            return cutover(cfg)
    except Exception as error:
        failure = str(error) if isinstance(error, RolloutError) else type(error).__name__
        print(json.dumps({"status": "BLOCKED", "phase": "configuration or release lock",
                          "failure": failure, "maintenance": "never removed by rollout"}))
        return 2


if __name__ == "__main__":
    def interrupted(signum, frame):
        raise RolloutError("rollout interrupted by operator signal")

    signal.signal(signal.SIGTERM, interrupted)
    signal.signal(signal.SIGHUP, interrupted)
    sys.exit(main())
