# Schrottindex privacy logging

`schrottindex-privacy.conf` disables access logs and discards identifying nginx
error records. Diagnostic visibility comes from fixed-label application events
and uptime monitoring, not IP/URL access histories.
It also returns HTTP 503 while the root-controlled
`/run/schrott-mcp-maintenance` flag exists. Apply it at server scope so every
HTTP/HTTPS/www/legacy entry point shares the frozen cutover window.

This snippet is **not yet installed in production** by its presence here.

During the gated deployment:

1. Preserve a restricted rollback copy of the exact current vhost files.
2. Install the snippet as `/etc/nginx/snippets/schrottindex-privacy.conf`.
3. In `/etc/nginx/sites-available/schrottindex.de` and the legacy
   `schrott.offsite.lol` vhost, replace explicit `access_log`/`error_log`
   directives with this include **inside each server block**, including HTTP,
   HTTPS, www and redirect-only blocks:

   ```nginx
   include /etc/nginx/snippets/schrottindex-privacy.conf;
   ```

4. Run `nginx -t`. Only if it passes, gracefully reload nginx; restore the
   scoped configuration if validation fails. Do not modify unrelated vhosts.
5. Confirm successful/invalid requests, OAuth paths and legacy redirects no
   longer append IPs, user agents, full URLs or download/authentication secrets
   to access/error logs. Check inherited log locations as well.
6. Only then set `SITE_PRIVACY_LOGGING_VERIFIED=true` for the application.

For a private-schema cutover, create the maintenance flag containing the full
approved candidate commit and confirm public HTTP 503 before stopping the
service and taking backups. Leave the flag set through health, schema/key,
artifact and read-only post-rollout checks. The rollout must not remove it on
success or failure; the owner unfreezes traffic only after the final gate.
Rollback to pre-upgrade data is restricted to that frozen window.

Previously written per-site logs and rotated archives do not disappear when
logging is disabled. Inventory their paths, access permissions and retention
without printing request contents. Purge only specifically authorized site
artifacts under the agreed retention policy. Never vacuum the shared system
journal or delete global nginx logs for this change.
