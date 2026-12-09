# Schrottindex: current ChatGPT plugin requirements

**Sources accessed:** 2026-12-08. **Scope:** planning/research only; no implementation, deployment, submission, secret access, or production write-tool calls.

## Bottom line

Reuse the existing Rust MCP backend. Current OpenAI documentation calls these **Plugins**: a plugin may contain an MCP server, skills, or both; **custom UI and skills are optional** for an MCP-backed plugin. The former `/apps-sdk/` entry point currently serves the Plugins documentation. Nothing in the documented transport contract requires replacing Rust with the example SDK languages. [1][2][3]

There are two distinct deliverables:

- **Personal/workspace use:** connect the existing MCP endpoint as a custom plugin and test it. Public-directory submission is not required.
- **Public distribution:** prepare a plugin ZIP, listing/legal materials, verified publisher and domain, review evidence, then obtain approval and explicitly publish. The universal directory serves supported ChatGPT and Codex surfaces. [3][4][5][6]

## Existing project evidence

The following observations were supplied by the parent session's repository inspection and read-only HTTP checks; they were not independently retested in this research task:

| Area | Observed state | Implication |
| --- | --- | --- |
| Hosting | `https://schrottindex.de` is reachable; OAuth metadata advertises `https://schrottindex.de/mcp`. | Existing public HTTPS foundation; this alone does not prove ChatGPT interoperability. |
| OAuth | Metadata advertises S256, public-client token exchange, DCR, CIMD, and a read scope. Every MCP POST, including initialization and tool listing, requires Bearer authentication. | Configure **OAuth**, not anonymous/mixed access, unless backend behavior is deliberately changed. |
| Tools | `crates/server/src/mcp/tools.rs`: `schrott_query_sql` has `readOnlyHint: true`; `schrott_feedback` has `readOnlyHint: false`; neither declares `destructiveHint` or `openWorldHint`. | Complete explicit safety annotations and inspect actual tool security metadata. |
| Results/UI | Results are JSON serialized into text; no `structuredContent`, `outputSchema`, resources, or UI. | No UI blocker. Structured results are an improvement; a schema becomes required when returning `structuredContent`. |
| Protocol | `protocol.rs` supports MCP `2025-06-18`, `2025-03-26`, and `2024-11-05`. | Test version negotiation; do not assume rejection or compatibility from version numbers alone. |
| Public pages | `main.rs` routes and `web/pages.rs` layout have no privacy/legal/support pages; footer is a tagline. | Public MCP review requires accessible website, support, privacy-policy, and terms URLs. |
| Audience | `pages.rs:198–199` signup requires declaring “professioneller Datennutzer”. | Decide whether launch remains professional-only or supports consumers; this is a product decision, not an instruction to remove the restriction. |
| Validation | No ChatGPT end-to-end testing performed. | Inspector/OAuth checks and real ChatGPT testing remain unverified work. |

Requirement interpretations below come from the cited official sources, not from assumptions about implementation readiness.

## 1. Minimum personal/workspace test

1. Use ChatGPT on the web with an account/workspace permitted to add custom MCP servers. Current instructions say **Plugins → plus → Add custom MCP server**; enter the endpoint and OAuth settings, accept the risk warning, and choose **Create as a plugin**. Install it from personal plugins; the quickstart then uses a new **Work** chat and `@` invocation. Do not assume an old “Developer mode” toggle or a particular subscription tier is mandatory: the current guide states workspace/security restrictions apply without giving a complete entitlement matrix. [3][4]
2. Verify initialization, tool discovery, schema validation, annotations, errors, and OAuth with MCP Inspector. In ChatGPT, evaluate direct/indirect requests, follow-ups, no-results/invalid inputs, unsupported requests, and write confirmation behavior. Record selected tools, arguments, results, errors, and confirmations; refresh the custom connection after metadata/auth changes and retest in a new conversation. These are development validation steps, not evidence already obtained. [5]
3. Use only a development/test environment and sample data for feedback-write tests. Write tools default to confirmation in custom connections; annotations do not replace server-side authorization or confirmation for consequential/irreversible operations. [4][10][12]

**Not prerequisites for this minimal custom connection:** a plugin ZIP, directory review, public listing, custom widget, or bundled skill. Private testing can alternatively use Secure MCP Tunnel; a tunnel alone does **not** satisfy public remote-MCP submission requirements. Workspace sharing additionally requires the appropriate admin/policy permissions and is not public publication. [3][5][6][7]

## 2. Server/tool requirements and likely gaps

- **Transport:** stable MCP Streamable HTTP over publicly reachable HTTPS for public submission; working initialization, discovery, auth and tools; production reliability, meaningful errors, limits and failure monitoring. Existing HTTPS/Rust infrastructure is reusable. [5][10]
- **Tool contracts:** stable descriptive names, human-readable titles, nonempty intent-based descriptions, explicit input schemas/limits, accurately disclosed side effects and errors. Keep reads and writes distinct. If a tool returns `structuredContent`, declare an `outputSchema` describing the exact returned object. Text-only results are supported; structured JSON is not a blanket prerequisite for an MCP-only plugin. [9][10][11]
- **Safety metadata:** publish explicit booleans for **all three** of `readOnlyHint`, `destructiveHint`, and `openWorldHint` on every tool. SQL retrieval can be read-only only if the sandbox genuinely prevents writes/other side effects. Feedback creation is a write. Its destructive/open-world values require inspection of destinations, visibility, irreversible sends, and retry behavior—not guessing from “feedback”. An externally hosted bounded catalog does not automatically make a tool open-world. [8, §6.3][9]
- **Authentication metadata:** declare each tool's actual `securitySchemes` (`oauth2` with appropriate scopes, and `noauth` only if genuinely supported). The reference also documents `_meta.securitySchemes` as a compatibility mirror. Enforce authorization in the server regardless of advertised hints. For tool-level linking challenges, OpenAI documents both metadata and runtime `_meta["mcp/www_authenticate"]`; verify the applicable challenge flow rather than assuming a generic error message triggers account linking. [7][11]
- **OAuth interoperability:** audit the existing OAuth implementation against OpenAI's OAuth **2.1/MCP** requirements: protected-resource and authorization-server discovery, S256 PKCE, `resource`/audience binding, token validity and scope enforcement, correct redirects, refresh/revocation, and accepted token-endpoint auth methods. CIMD is preferred when supported; DCR remains supported, and implementing both is not mandatory. Public-client `none` is supported for CIMD. Copy the actual connection's callback URI rather than assuming one global callback; stable callbacks depend on issuer-identification support. [7]
- **Standard `search`/`fetch` tools:** not required for a normal custom MCP plugin. They matter for the separate **company knowledge** compatibility contract. [4][10]

**Raw SQL review caveat:** the guidelines do not expressly prohibit SQL tools. They do prohibit generic execution/discovery patterns that enable operations not individually exposed for review (§6.2). Clearly constrain and document the SQL tool's read-only data scope; focused task tools are a recommendation, not a proven mandatory rewrite or a guarantee of acceptance. [8]

## 3. Additional requirements for public-directory distribution

### Package

Use the recommended portable Agent Plugins layout and upload its ZIP:

```text
schrottindex/
├── plugin.json                  # Agent Plugins schema; stable identity/version
├── mcp.json                     # One remote Streamable HTTP server + auth
├── assets/                      # Referenced listing icon(s)
└── skills/<workflow>/SKILL.md    # Optional; omit if unnecessary
```

Declare `$schema` in both portable manifests. Root `plugin.json` carries identity; OpenAI listing/review settings go under `extensions.com.openai`, with presentation under `interface`. Root `mcp.json` has `mcpServers.<name>.type: "streamable-http"` and `url: "https://schrottindex.de/mcp"`. Codex's `.codex-plugin/plugin.json` plus `.mcp.json` layout remains supported, but is not necessary for a new portable package. [6]

For the currently protected server, its MCP entry needs `extensions["com.openai"].auth` with:

- `type: "oauth"`;
- actual HTTPS `authorizationUrl` and `tokenUrl`, **even though discovery exists**;
- `client: { "mode": "cimd" }`, or `{ "mode": "dcr" }` plus `registrationUrl`.

Choose a supported mode and test it. Public submissions do not support fixed API keys/bearer tokens or nonempty server `headers`. Never place secrets, private keys or reviewer credentials in the ZIP. Only **one connected MCP server per public plugin** is currently supported. Include the server in the initial submission: adding MCP later to an existing skills-only listing is currently unsupported. Public ZIPs cannot contain `.app.json`/`apps` references or lifecycle hooks, even though some local-authoring examples use them. [6]

### Publisher, listing and legal materials

- Select an owning OpenAI Platform organization/project and verified individual or business publishing identity. Owners can submit; other members need Apps Management Write (`api.apps.write`; read access uses `api.apps.read`). Current remote-MCP review docs exclude **OpenAI projects with EU data residency** and require a global-data-residency project; this is not a requirement to move the Schrottindex server out of Europe. [6][13]
- Provide accurate name, short/long description, publisher and category, plus a primary square listing icon. The current submission reference limits display name and subtitle to **30 characters each**, long description to 4,000. A primary icon is required for submission; dark variants are optional. [6]
- Supply all four listing HTTPS URLs: **website, support, privacy policy, terms of service**. A homepage field alone does not fill them. Provide maintained customer support contact details. Explain functionality and limitations without implying OpenAI endorsement. [6][8]
- Complete domain verification using the exact portal challenge token, served as plain text at the prescribed HTTPS `/.well-known/openai-apps-challenge` location. This is future setup work, not authorization to alter production in this research task. [6]

### Safety and privacy

Publish a privacy policy covering collected personal-data categories, purposes, recipient categories, retention and user controls. Audit actual OAuth/account data, query/HTTP logging and feedback storage—not only the public scrap-price database. Minimize inputs/results, redact secrets and unnecessary PII, disclose narrowly scoped logging, respect deletion, and do not request entire conversations. Any third-party source collection/integration needs appropriate authorization and terms compliance; “public website” alone is not proof of permission. [8, §§3–4][12]

For “near me” workflows, current security guidance says to use controlled coarse-location context rather than requesting precise user addresses/GPS or adding raw location fields by default. Distinguish public dealer addresses from the user's personal location. [8, §6.4][12]

### Review evidence and publication

Before initial MCP review, prepare:

- **Five positive test cases:** scenario, prompt, expected tools and expected result.
- **Three negative cases:** unsupported/unsafe request, rationale and expected refusal, clarification or safe fallback.
- **Accessible video walkthrough**, release notes, and required policy attestations.
- **Dedicated immediately usable demo credentials if sign-in is required**, with sample data, sufficient permissions and no MFA/OTP/email-link/private-network dependency. Credentials are entered separately, outside the package. Run the cases with that account first.

Resolve required validation/setup failures, connect/authenticate and scan the server in the portal, then submit. Approval does **not** publish automatically: explicitly publish the approved version. Test the supported surfaces; guidelines require reliable desktop/mobile ChatGPT behavior. Optional UI must also be tested and have a narrow CSP; new UI should use MCP Apps, not assume a `window.openai`-first implementation is required. [5][6][8][13][14]

After publication, hosted MCP tool updates undergo continuous automated review/scanning; metadata/assets/skills changes require a new ZIP/review/publication. Preserve compatibility with currently approved tool definitions while changes are held. [6][13]

## Recommendations, not additional OpenAI mandates

1. **Start with a headless, read-only experience.** Add a small number of focused dealer/material/price-comparison tools over existing Rust data/query logic if they improve routing. Do not build charts/maps or skills just to satisfy an assumed requirement.
2. **Choose the audience and auth experience.** Keep professional-only access explicit, or deliberately design consumer onboarding. Anonymous reads plus authenticated feedback are possible as a future mixed-auth design, but the current every-POST-Bearer backend is not already mixed-auth.
3. **Treat feedback as a separate user-authorized action.** Consider excluding it from the first exposed tool set, or add clear disclosure/consent, authenticated scope enforcement, abuse controls and duplicate-safe retry behavior. It must not be submitted automatically because a query failed.
4. **Design trustworthy price answers.** Preserve material/grade, unit, source and observation dates; explain stale/missing prices and quantity-dependent terms. Relevant price timestamps are business data, not the unrelated diagnostic timestamps the privacy guidance warns against returning.

## Uncertainties and next validation

- This note does not certify production auth, protocol negotiation, annotations, SQL sandboxing, reviewer account access, or ChatGPT/Codex/mobile behavior. Run end-to-end tests before claiming readiness.
- Account/region/workspace access and portal eligibility need checking with the intended publishing/testing accounts; the fetched docs do not establish a universal plan-entitlement matrix.
- SQL acceptance and the correct feedback `destructiveHint`/`openWorldHint` depend on actual semantics and review. Public availability alone does not determine open-world status.
- Official pages contain some transitional inconsistencies: the guidelines say annotation justifications are no longer required, while the review page still discusses them; follow the current guidelines/submission flow and portal findings. The submission page also says MCP URL changes require support, while the review page describes path-change versioning; choose a stable endpoint and confirm any future URL change with the portal/support. [6][8][13]
- No timeline, pricing or approval guarantees are inferred.
- Implementation validation found a further upstream mismatch: the canonical [Agent Plugins MCP JSON Schema](https://agent-plugins.org/schemas/1.0.0/mcp.schema.json) currently rejects per-server `extensions`, whereas OpenAI's packaging/submission docs require `extensions.com.openai.auth` for public upload. The downloadable default uses strict portable `mcp.json` plus standard OAuth discovery and ships the OpenAI auth object separately as reference; public submission needs a deliberately OpenAI-specific copy and portal validation.

## Official sources

All accessed 2026-12-08:

1. [Plugins entry point, reached through `/apps-sdk/`](https://developers.openai.com/apps-sdk/).
2. [Plugin architecture](https://developers.openai.com/plugins/concepts/plugins.md).
3. [Quickstart](https://developers.openai.com/plugins/quickstart.md).
4. [Add custom MCP server](https://developers.openai.com/api/docs/guides/custom-mcp-server.md).
5. [Connect and test your plugin](https://developers.openai.com/plugins/deploy/connect-chatgpt.md).
6. [Upload and submit your plugin](https://developers.openai.com/plugins/deploy/submission.md); [Package your plugin](https://developers.openai.com/plugins/build/plugins.md).
7. [Authentication](https://developers.openai.com/plugins/build/auth.md).
8. [Plugin guidelines](https://developers.openai.com/plugins/plugin-guidelines.md).
9. [Define tools](https://developers.openai.com/plugins/plan/tools.md).
10. [Build an MCP server](https://developers.openai.com/plugins/build/mcp-server.md).
11. [Reference: tool descriptors, results and annotations](https://developers.openai.com/plugins/reference.md).
12. [Security & Privacy](https://developers.openai.com/plugins/guides/security-privacy.md).
13. [Remote MCP server review requirements](https://developers.openai.com/plugins/deploy/app-review.md).
14. [Add UI to your MCP server](https://developers.openai.com/plugins/build/chatgpt-ui.md).
