# Schrottindex plugin

A remote MCP connection plus a domain skill. The backend remains SQL-first:
`schrott_query_sql` reads the shared trader/material/price database.
`schrott_feedback` submits a data-issue report only when the user asks.

## Connect

1. Register at the website and keep your credentials in your password manager.
   The service currently requires professional data use.
2. In an eligible ChatGPT workspace, open Plugins, choose “Add custom MCP
   server”, enter the URL from `mcp.json`, select OAuth and complete login.
   Account/workspace permissions and the available UI can vary.
3. Use a host supporting portable Agent Plugins to install this extracted
   package and its skill. A ZIP download alone does not install a plugin in
   ChatGPT; use the host's supported local/workspace installation workflow.
   Plain MCP hosts can connect without installing the skill.
4. Ask a question, for example: “Welche Händler in Berlin veröffentlichen
   Ankaufspreise für Kupfer? Zeige Sorte, Einheit, Quelle und Preisstand.”

No API key, fixed bearer token or private credential is included in this bundle.
OAuth is completed against the actual website. The SQL tool has its own schema
summary, so it remains usable without the skill.

`mcp.json` follows the strict portable Agent Plugins schema; OAuth is discovered
through the endpoint's protected-resource/authorization-server metadata.
`openai-auth.json` separately supplies the OpenAI connection/submission settings.
It is a reference file, not an automatically loaded second MCP configuration.

As checked on 2026-12-08, OpenAI's packaging guide documents per-server
`extensions.com.openai.auth`, but the canonical portable MCP JSON Schema rejects
per-server `extensions`. For a public OpenAI submission, prepare a separate
submission copy and insert the contents of `openai-auth.json` under
`mcpServers.schrottindex.extensions.com.openai.auth`, following the current
OpenAI portal's requirements. That submission-specific copy is not strictly
portable-schema-valid. The downloadable default does not silently mix the two.

## Schema and versioning

The website generates `skills/schrottindex/references/schema.md` from the
running public database's schema, including the current-price view. It contains
DDL, not account data or trader records. Download a fresh bundle after schema
changes. The committed plugin sources deliberately do not cache generated DDL.
Install the generated download, not the unbuilt source directory, so the
referenced schema file is present.

## Status

This is a downloadable integration package, not a claim of approval or listing
in OpenAI's public directory. Public submission additionally needs verified
publisher/domain, a listing icon, completed operator/legal information,
ChatGPT/OAuth interoperability checks and the required review evidence.

Prices are observations, not binding offers or a comprehensive market ranking.
Consult the website's privacy policy and terms before use. Send only the
question's necessary location/material context, not whole conversations or
unnecessary personal information.
