# Exact-binary public/ZIP/confined-worker smoke preparation — 2026-12-09

**Later execution:** see `research/predeploy-f7ebbb9e-private-review.md` for the
authorized exact f7 run, including the preserved first helper failure and fresh
successful retry. The preparation state/digests below remain historical; the
final helper was additively adjusted for evidence preservation and explicit
binary-directory permissions. No overall deployment approval is implied.

## Disposition: READY HELPER / PENDING FINAL ARTIFACTS AND AUTHORIZATION

**No exact final binary has been executed or approved.** The parent supplied
candidate commit `f7ebbb9e851e77e013e1dde32374da728826bb9c`, tree
`9377db583fb9c5a9f8a93652fcec5df061eca4c9`, but not its completed manifest or
server/worker hashes. Those build artifacts were not polled or searched for.
The pending config is incomplete and both execution flags remain false.

The earlier `target/predeploy-316f7396/site-policy/binary-http-smoke.json`
was read only as the requested historical coverage reference. Its successful
booleans are **not** fresh f7 evidence or approval of blocked 316.

## Additive prepared files

Under `target/private-artifact-review-next-20261209/`:

- `public_http_smoke.py`: separate exact-binary public/UI/ZIP/PAT-to-worker
  helper; imports the existing read-only binding verifier without editing it.
- `configs/public-smoke-profile.json`: fixed non-secret synthetic environment:
  Schrottindex-Team, confirmed Hetzner/Deutschland, blank address/contact,
  intended 30-day backups **unverified**, proxy policy **unverified**.
- `configs/public-f7ebbb9e.pending.json`: known commit/tree, unknown final
  artifact pins, no execution authorization.
- `test_public_http_smoke_guards.py`: preparation-only tests.
- `PUBLIC-SMOKE.md`: final configuration, execution, permissions and scope.

The ready private-auth harness and binding verifier remain byte-identical:

```text
d47dab9e3e72812b995b31a18642784f235a8448c8f61b9a665dbcfd6a3660d4  synthetic_release_audit.py
664cd8d77a5a84764e15d97a9e2dce05444bfed9de1661d3bfa26d152b1d194b  verify_binding.py
```

## Execution plan after explicit authorization

The helper requires all final pins, normal final execution authorization,
separate `public_execution_authorized=true`, and explicit
`--execute-public-final`. It independently recomputes the complete artifact
binding before any fixture/runtime or executable is created.

1. Copy the hash-checked exact server and sibling exact worker to one newly
   created, marker-owned `/tmp/opencode/schrott-public-smoke-*` child. Copies
   are checked before boot and again before success. There is no `/root`
   execution fallback: nobody must be able to traverse and execute the worker.
2. Start the server as root with a fresh controlled HOME, minimal fixed
   environment, local bind/base URL, no inherited proxies/loader/profile/service
   variables and no external OAuth calls. Create fresh databases from compiled
   public seed data; all account/session/PAT/result state is synthetic.
3. Use a separate process session, an independent **9 s kill-process-group
   watchdog**, group termination/reaping, and an **under-10 s** completion
   assertion. Require the candidate source still to contain its 15 s initial
   scheduler delay. No ingestion is requested.
4. Require `/plugin`, `/privacy`, `/terms`, `/support` to return **200,
   `Cache-Control: no-store`**. Check Schrottindex-Team, confirmed
   Hetzner/Deutschland, retained draft/missing-contact language, unverified
   30-day backup target rather than enforced-retention promises, and unverified
   proxy logging. These settings are synthetic rendering inputs, not assertions
   that production policy/configuration is active.
5. Perform real HTTP signup, obtain the fresh CSRF/session, mint a PAT and
   call actual MCP **`schrott_query_sql`**, requiring
   `SELECT COUNT(*) AS n FROM traders` to return **3945**. No direct-worker/CLI
   substitute result is accepted. The proof combines a root-started pinned
   server's actual HTTP path and pinned compiled `pre_exec` confinement/worker
   source; it does not pretend to be an independent `/proc` credential trace.
6. Require the downloaded ZIP's seven exact entries; compare its static
   files/manifests with the pinned export and configured-origin rewriting;
   compare its schema fence with **exact live public DDL**, excluding private
   and FTS shadow schema. Scan every payload for the actual synthetic
   username/password/session/PAT/key markers, emitting none of them.
   The ZIP itself is intentionally publicly cacheable in source; `no-store`
   is required for the four HTML routes, **not invented as a ZIP requirement**.
7. Record only executable/config/profile/harness/verifier hashes, page/ZIP
   digests, aggregate results/counts and bounds. Stop the entire process group
   before validating the ownership marker and removing only that disposable
   runtime. Keep protected aggregate evidence/logs in the fresh target run.

### Permissions

Current prepared harness/config/evidence files are 0600 beneath 0700 owned
directories; `runs/` is empty. No outside-root runtime has yet been created.
The future disposable runtime deliberately permits only the access needed by
nobody: root/data directories 0711, binary directory/binaries 0755, and public
DB/WAL/SHM 0644. Internal DB/WAL/SHM and username key remain root-owned **0600**;
HOME/scratch directories remain 0700. No production private DB or key is copied.

## Fresh preparation verification

**23 preparation guard/unit/syntax tests passed**, with **zero server/worker
candidate boots and zero fixture runs**. Coverage includes:

- Independent public authorization, pending/obsolete/preparation refusal and
  binding-before-runtime ordering.
- Controlled environment despite injected proxy/loader/operator variables;
  refusing nonlocal HTTP targets before opening a connection.
- Only public files becoming nobody-readable; private/symlink refusal.
- Minified HTML CSRF parsing; seven-entry ZIP/source/origin/live-DDL checks;
  rejection of private schema, nonlive schema and synthetic-secret leakage.
- MCP worker-error refusal without a CLI fallback; ownership-scoped cleanup;
  nine-second process-group watchdog; unchanged private harness hashes.

These are synthetic preparation tests, **not** actual final HTTP/ZIP/UID-drop
worker evidence. No Cargo build, workspace test rebuild or build polling ran.
The parent's supplied PUR source-probe result and in-progress MKM public-copy
review are separate source gates and were not repeated or converted into
binary approval here.

## Prepared evidence hashes

Paths are relative to the new harness directory:

```text
e5c802f2d3e364de2ac03071302277bd0bedcd4cf66fb1396950e2d1782e954d  public_http_smoke.py
84ad063007952f9250729fd604b441592592a673d8c401906cacb3d143876242  test_public_http_smoke_guards.py
30df2d17b112bb5cfad12051e92a0c1d97c9214a116521e32f51d247276290bf  configs/public-smoke-profile.json
70eb40c5d0f577db8e67b907ed8904aa11547139181cef737923ad722b2c99e9  configs/public-f7ebbb9e.pending.json
b62c2afd46669c4616fe7d7e41515f281212b6543f23b75822cebc74787f5d24  evidence/public-preparation-guard-tests-v2.log
```

The earlier unsuffixed guard log is retained from before correcting the helper's
ZIP-cache expectation to match the requested page-only `no-store` requirement.
The v2 log verifies the current helper. No production private account rows or
key bytes were inspected; no production write, service/configuration operation,
deployment, commit or implementation change occurred.
