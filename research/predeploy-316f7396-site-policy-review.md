# Independent staged site-policy audit

**Date:** 2026-12-09

**Candidate:** `316f73968e196532d437a7f9fc89463d69f03b30`
**Artifacts:** `target/predeploy-316f7396/site-policy/`

## Disposition

**APPROVED: the five staged configuration files, subject to the activation conditions below. No blocking defect found in their current bytes.**

**PARTIAL: effective production logging, maintenance and service-policy activation are not verified because these files have not been applied.** In particular, installing/loading the staged `SITE_PRIVACY_LOGGING_VERIFIED=true` before effective proxy validation is **BLOCKED**. This report is neither deployment authorization nor approval of `scripts/release/rollout.py`; that script's separate follow-up audit remains independent.

| Component | Config disposition | Reason |
| --- | --- | --- |
| Three `schrottindex.de` servers and two legacy servers | Approved | Every existing HTTP/HTTPS/www/legacy entry point gets the server-scope include. Existing listen/TLS/proxy/ACME/redirect behavior is preserved outside maintenance. |
| Privacy/maintenance snippet | Approved | Explicit server-level logging overrides and an early 503 guard cover normal, redirect and ACME paths. Exact match to the updated `ops/nginx/schrottindex-privacy.conf`. |
| `site.env` | Approved as a **gated desired profile**, not an already-verified state | Operator/hosting/backup values match the owner's decisions. Logging `true` becomes truthful only after effective deployment validation. |
| `30-site-policy.conf` | Approved | Required environment-file path and `LimitCORE=0`; no global `UMask=0077` or public-database permission change. |

## Preservation, inheritance and maintenance

I independently hashed the two currently enabled, non-secret vhost sources. Both still match `prepared-manifest.json`; enabled symlinks resolve to the expected `sites-available` files. The complete diffs consist only of five policy includes and removal of the two per-site `access_log ... timed` directives. TLS certificate references, proxy headers/timeouts/buffering, both address families, ACME roots and canonical redirects are unchanged.

`/etc/nginx/nginx.conf` currently supplies global `/var/log/nginx/access.log` and `/var/log/nginx/error.log`. Thus protecting only the two formerly explicit access logs would have missed HTTP, www and redirect paths. The proposal correctly supplies `access_log off` and `error_log /dev/null crit` in **all five servers**, overriding those inherited destinations. No location-level logging override, error-page remapping or file-existence cache was found in the relevant configuration/include closure. The TLS-options include adds no logging override; the shared `proxy-map.conf` only defines the existing connection-upgrade map. No duplicate Schrottindex/legacy server-name declaration was found among the enabled configurations.

The guard precedes both server-level canonical returns and location selection. With the marker present, redirects and ACME challenges also return 503; that is intentional full-site freezing, not an ACME exception. Without it, original 301 destinations retain `$request_uri`. The nginx guard checks **existence**, not candidate contents; the rollout/owner must independently validate the root-controlled marker and approved full commit.

Limits to this freeze must remain explicit:

- It does not abort requests already executing. Drain old nginx workers and stop/wait for the application before the frozen backup/migration boundary.
- `/run` is volatile. **Do not reboot during the frozen window** without a separately verified procedure that restores maintenance before public listeners/application access resume. The marker alone does not promise reboot-persistent fail-closed behavior.
- Unknown-host/pre-vhost TLS failures and unrelated websites remain outside these selected-vhost overrides. Do not claim server-wide zero logging or alter/delete shared logs for this change.

## Truthful flags and service behavior

The profile sets `Schrottindex-Team` directly, leaves address/contact empty, and records confirmed Hetzner/Germany hosting. Backup retention remains **30 days intended, verification false**. The exact candidate's legal-page logic therefore keeps the general draft banner and target-only backup wording even after logging is verified; it does not invent contact details or a fictional-name disclaimer.

The staged environment file is required by the drop-in, so install it at `/etc/schrott-mcp/site.env` before the gated service start. The current effective service has only `20-schrottindex.conf`, `UMask=0022`, and `LimitCORE=infinity`; the proposed `30-` profile has not taken effect. The current kernel `core_pattern` is `core`, so a verified effective core limit of zero meaningfully prevents ordinary file core dumps here. An isolated `systemd-analyze verify` accepted the new directives; only unrelated existing XFS `CPUAccounting` warnings appeared.

Preserving the current public-file creation policy is correct for the nobody-confined worker. Apply the planned `0600` restriction **only** to `internal.db` and its present WAL/SHM companions, and verify private-file modes after startup. Do not apply a recursive chmod, global restrictive umask, or permission change to the public DB/WAL/SHM. The exact release-binary smoke summary reports successful confined SQL and private modes, but this is not a substitute for post-install verification.

## Independently reproduced evidence

- All five prepared file hashes match the manifest; both live vhost source hashes also match its preconditions. Rechecked at the end of this audit.
- Fresh isolated nginx syntax/routing/logging fixture: **90 requests passed** across all five original server blocks and six host/port entry points, covering normal, maintenance and resumed phases for `/`, OAuth-shaped URLs, result-shaped URLs, unknown paths and ACME paths. An additional synthetic upstream failure returned **502**. Inherited global access/error test logs remained **0 bytes**.
- The fixture removed TLS/certificate directives, used separate loopback ports, and replaced upstream, ACME root, marker and log paths with synthetic equivalents under ignored `target/review-temp/site-policy-owner/`. It used a root worker because `/root` is `0700`. It proves rewrite/redirect/log inheritance semantics, **not** live TLS or www-data access to the actual `/run` marker. The separate supplied guard result records a real www-data worker with **200 → 503 → 200**.
- The supplied full-vhost `nginx -t` pass is parent evidence; I did not repeat a check that would load production TLS keys. The supplied exact-binary smoke records public pages, seven ZIP entries, synthetic PAT, confined SQL, 3,945 traders and completion before the scheduler delay. I did not rerun account/data operations in this config audit.
- Independently matched both release-binary hashes and the recorded build/test/format log hashes to the predeploy probe manifest. Its recorded workspace result is **936 passed, 0 failed, 24 ignored**; these tests were not rerun here.

### SHA-256 bindings

| Artifact | SHA-256 |
| --- | --- |
| Prepared `schrottindex.de` | `5d9b66c43ef4d82a187dec65776c3ff959aded893e6544d6a7a358394d6825f9` |
| Prepared `schrott.offsite.lol` | `e8f004f42770590f3ebacaf9bfc5c674832c7013b65693cc583fe95ecdbfed2e` |
| Prepared/current ops snippet | `996fa56361163eb5fbf200ead178830f99bae967dfaf478daad789dd3c2f854c` |
| Prepared `site.env` | `01d242d18c9680292c76e205ea1a59b15d001cfa8b9f904303181aa3eabf1fad` |
| Prepared `30-site-policy.conf` | `953ad93cd3e5861b75053f23aad9218f7d65126397a6a04b66727ad190dd7213` |
| `prepared-manifest.json` | `64e1a0474ee509bf7eb6c4470c13ab5d9a616f24f3c5d6df07a964f5e84c31e4` |
| Supplied `guard-test-result.json` | `a5dd516f0ef6e0cf466238cd8b4ec5be9459e0a4112377952dc8a4424ae2950b` |
| Supplied `binary-http-smoke.json` | `bda7889b33c992d52d1f84020dfc55b697a6ff827bb3afb034bffaae5deab407` |
| Release server | `ac63f692e50bdd166f09cc37e9ee74331f3c0e08637bfc43702fba673e234b99` |
| Release query worker | `543550e02fef13d1734896f58cef4b926d28c77ecdb98016521a2c3b775d115a` |
| Fresh fixture `config-_i35vura/result.json` | `22aaa2bc55f8d31f4fd52394a6877dfe1c0f7706e41ca80c30297dd6cd58e134` |
| Fresh fixture `audit.py` | `96ef942bea8a55b728676171e0f9e8fbdd9de95302001b9cf84adec33e30cc8f` |

The fresh fixture paths are relative to `target/review-temp/site-policy-owner/`. Source-vhost SHA-256 preconditions: `schrottindex.de` = `2aea115da20fd3ab2361aca7f0055c3c789027131abc98029a6885f1f673a1f0`; legacy = `c14352dee9ee6174f91512085a7fc5753c916b9a0d78346f7a35ede7277ec56b`.

## Remaining activation conditions

1. Recheck source/prepared hashes immediately before any separately authorized installation; preserve scoped rollback copies and leave unrelated vhosts untouched.
2. Install the exact snippet/vhosts, validate the complete effective configuration and reload through the normal gate. Confirm old nginx workers have drained and the intended HTTP/HTTPS/www/legacy paths no longer emit identifying access/error records, including inherited destinations. Use synthetic requests and metadata/config evidence, not account credentials or printed historical logs.
3. **Only after that evidence** install/load the desired logging-verified profile. Verify effective `EnvironmentFiles`, `LimitCORE=0` and the rendered legal-page state after the gated start. Keep backup verification false and legal pages in draft.
4. Before stop/backup/cutover, require the root-controlled marker for the full approved commit and effective public 503 on every entry point. Keep it through success/failure and final checks; only the owner may unfreeze. Observe the no-reboot/drain constraints above.
5. Complete the independent rollout-script approval, stopped-service backup/key pairing, scoped internal-file permissions and post-install artifact/health/confined-SQL checks. This audit neither inspected nor approved the in-progress rollout implementation.

**Safety:** no production configuration, service, marker, database, key or user record was modified; no production key or account data was inspected. Only non-secret production configuration/selected service properties were read. New test files and processes were isolated under `target/`; the isolated nginx instance was stopped.

## Subsequent operational-module disposition

See the separate [hardened-rollout review](predeploy-316f7396-rollout-review.md): **BLOCKED** for a reproduced P2 backup-directory namespace durability gap in the reviewed script. Its 20 supplied synthetic tests pass; additional independent checks document both containment controls and the missing durability barrier.

The original `316f7396` candidate also remains **source-BLOCKED** by the [two seed findings](predeploy-316f7396-seed-review.md). Working-tree corrections reported by the parent are not a newly built candidate. The configuration-only approval above does not approve the script, the original candidate, deployment or unfreezing traffic.
