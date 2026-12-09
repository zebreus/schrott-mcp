# Pre-publication review: plugin, website and operator configuration

**Date:** 2026-12-08

**Baseline:** current uncommitted changes against `1115ffece43cfd0127fe751bdf80fe2dffd96ef2`, including untracked plugin/legal/docs/ops files.

**Scope:** downloadable package, skill, generated public schema, public routes, legal-template truthfulness, configuration/documentation and the supplied user decisions. Authentication/storage implementation and private migration rehearsal belong to the other reviewer.

## Findings

**No actionable implementation defect found in this scope. No P0/P1/P2 finding.**

### Standards

No concrete documented-standard breach identified. The new package builder is a bounded module, uses the existing public database abstraction and shared website layout, and exports database DDL rather than a second manually maintained schema. No `AGENTS.md` or repository-wide contribution/standards file was found.

### Spec and instruction-following

- SQL-first behavior is retained; the companion skill teaches the existing SQL tool rather than introducing focused search tools.
- The generated website ZIP actually contains the referenced schema, skill and executable query patterns. Its seven entries have safe paths; relative Markdown links resolve. Synthetic trader/material/price records were not exported. The public view DDL does contain its existing source-specific public slug/URL constants; this is schema logic, not an account-data or row export.
- Public plugin/legal routes are registered and linked. No missing referenced package asset or broken relative skill reference was found.
- `Schrottindex-Team` is used directly. Address/contact stay blank. No name-specific fictional/branding disclaimer was found. The remaining general draft banner concerns incomplete contact/operational details, as requested.
- `ops/site.env.example` records owner-confirmed Hetzner/Germany with hosting verification enabled. The intended 30-day backup period is explicitly a target while enforcement is unverified; backup/proxy verification flags remain false. Documentation correctly says the example and nginx snippet are not automatically applied.
- Both portable manifests validate against the current canonical schemas. The canonical rejection of per-server `extensions` was independently reproduced. The separate OpenAI auth file and instructions accurately distinguish portable/private installation from an OpenAI-specific public-submission copy; missing directory approval/icon/publisher work is not treated as a private-download defect.
- The skill preserves variants, units, validity, source/date uncertainty, coarse location and explicit authorization for feedback. Source text is treated as evidence, not instructions. The legal text does not claim complete anonymity.

## Fresh verification evidence

1. Isolated `/root/.cargo/bin/cargo test -p schrott-mcp-server -- --test-threads=2`: **33 passed, 0 failed**. Includes public route/header/link checks, ZIP/schema/query tests, configured-origin rewriting and legal operator/hosting/retention tests.
2. Python `jsonschema` Draft 2020-12 validation using freshly fetched `https://agent-plugins.org/schemas/1.0.0/{plugin,mcp}.schema.json`: **both source manifests passed**. Adding the documented OpenAI per-server auth extension correctly failed the canonical portable MCP schema.
3. Scratch Cargo harness included the **actual** `crates/server/src/plugin.rs`, opened a fresh synthetic public database and generated a ZIP at `https://review.example`. **Seven unique safe entries; generated table/view/FTS DDL present; all relative Markdown references present; configured-origin MCP/legal/OAuth URLs correct; synthetic record markers absent.**
4. All **five** packaged SQL examples execute against a populated synthetic fixture. Four discovery/current queries return the expected row; replacing the documented history placeholder also returns the expected row. `EUR`/`EUR/kg`, selected columns and join keys match the actual schema.
5. `nginx -t` against an isolated minimal configuration including `ops/nginx/schrottindex-privacy.conf`: **passed**. No production config was loaded or reloaded.
6. `git diff --check`: **passed**.

Only existing unrelated ingestion warnings appeared during compilation. Review build/fixture files are under ignored `target/review-temp/plugin-owner/`; the reviewer's initial `/tmp/opencode` build directory was relocated there after the storage correction. No unknown temporary files were removed.

## Remaining release gates, not newly discovered code defects

- **Finalized legal publication remains blocked:** owner address and monitored contact are intentionally missing; actual 30-day backup enforcement/historical-copy handling and deployed proxy-log behavior are not verified. Keep the general draft status and do not set verification flags merely because syntax/unit tests pass.
- **ChatGPT interoperability remains unverified:** no real ChatGPT installation/OAuth/skill end-to-end test was performed by this review. A private package does not require public-directory submission, but public listing separately needs the documented publisher/domain/icon/review evidence.
- **Production upgrade remains outside this review:** no deployment, secret inspection, production database access, private migration rehearsal or production logging change occurred. Storage/auth privacy claims still require the other reviewer's evidence and the normal release gate.

**Summary:** Standards: 0 concrete findings. Spec/package: 0 actionable defects. The intentional legal/operational and host-interoperability gates above remain open; this report is not a production or legal-compliance certification.
