//! Public site surface: marketing page, health, downloads, 404.

use axum::{
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};

use super::pages;
use crate::respond;
use crate::state::{session_user, AppState};

/// Download a full query result blob: `/d/{secret}/result.json`.
/// The 128-bit base62 secret *is* the authorization — unguessable links,
/// valid for 7 days, served without login so agents can fetch them.
pub async fn download_result(
    State(state): State<AppState>,
    Path(secret): Path<String>,
) -> Response {
    let not_found = || {
        respond::json(
            StatusCode::NOT_FOUND,
            serde_json::json!({"error": "not_found"}),
        )
    };
    if secret.is_empty() || secret.len() > 64 || !secret.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return not_found();
    }
    match state.internal.find_result_blob(&secret) {
        Ok(Some((payload, expires_at))) => {
            if crate::state::is_expired(&expires_at) {
                let _ = state.internal.delete_result_blob(&secret);
                return not_found();
            }
            Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .header("cache-control", "private, no-store")
                .header("referrer-policy", "no-referrer")
                .header("x-content-type-options", "nosniff")
                .body(Body::from(payload))
                .expect("blob response builds")
        }
        _ => not_found(),
    }
}

// -- public pages ---------------------------------------------------------

/// Site health for nginx/systemd checks.
pub async fn health() -> Response {
    respond::json(
        StatusCode::OK,
        serde_json::json!({"ok": true, "service": "schrott-mcp"}),
    )
}

/// Marketing front page.
pub async fn index(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let user = session_user(&state, &headers).map(|u| u.account_label());
    respond::html(pages::marketing(&state.base_url, user.as_deref()))
}

/// Public package page; no authentication or account data in the download.
pub async fn plugin_page(State(state): State<AppState>) -> Response {
    let mcp = pages::esc(&format!("{}/mcp", state.base_url));
    let body = format!(
        "<h1>Schrottindex für deinen Assistenten</h1>\
         <p>Ein leistungsfähiges SQL-Werkzeug plus ein Skill, der Schema, Preissemantik \
         und Rechercheablauf erklärt. Keine künstliche Beschränkung auf wenige Suchmasken.</p>\
         <p><a class=\"btn\" href=\"/downloads/schrottindex-plugin.zip\">Plugin-Bundle herunterladen (.zip)</a></p>\
         <div class=\"card\"><h2>Im Bundle</h2><ul>\
         <li>Portable Plugin- und MCP-Manifeste mit OAuth-Konfiguration.</li>\
         <li>Ein SQL-Recherche-Skill für Händler, Materialien und Preishistorie.</li>\
         <li>Das beim Serverstart aus der öffentlichen Datenbank generierte Schema und ausführbare Abfragebeispiele.</li>\
         </ul><p>Das Archiv enthält keine Konto-, Händler- oder Preisdaten und keine Zugangsdaten.</p></div>\
         <h2>Mit ChatGPT verbinden</h2><ol class=\"howto\">\
         <li><a href=\"/signup\">Konto registrieren</a>. Der Zugang richtet sich derzeit an professionelle Datennutzer.</li>\
         <li>In einem berechtigten ChatGPT-Konto unter Plugins einen eigenen MCP-Server hinzufügen: <code>{mcp}</code>.</li>\
         <li>OAuth wählen und die Anmeldung auf unserer Website abschließen.</li>\
         <li>Das Bundle über den vom jeweiligen Host unterstützten Plugin-/Workspace-Workflow installieren. \
         Für reine MCP-Nutzung ist der Skill optional; ein ZIP-Download allein installiert kein ChatGPT-Plugin.</li>\
         </ol><p>Beispiel: „Welche Händler in Berlin veröffentlichen Kupferpreise? \
         Zeige Sorte, Einheit, Quelle und Preisstand.“</p>\
         <p>Der Download ist ein Integrationspaket, keine Behauptung einer Zulassung im öffentlichen \
         OpenAI-Plugin-Verzeichnis. Verfügbarkeit und Installation hängen vom Konto und MCP-Host ab.</p>\
         <h2>Transparente Daten</h2><p>Preise sind unverbindliche Beobachtungen. Der Skill trennt \
         exakte Listenpreise, Obergrenzen und Richtwerte und erklärt fehlende oder veraltete Daten. \
         Rückmeldungen über <code>schrott_feedback</code> werden nur auf deinen ausdrücklichen Auftrag gespeichert.</p>\
         <p><a href=\"/privacy\">Datenschutz</a> · <a href=\"/terms\">Nutzungsbedingungen</a> · <a href=\"/support\">Support</a></p>"
    );
    respond::html(pages::layout(
        "Plugin & SQL-Skill",
        "Schrottindex als SQL-first MCP-Plugin mit Schema und Recherche-Skill.",
        &format!("{}/plugin", state.base_url),
        None,
        None,
        &body,
    ))
}

pub async fn plugin_download(State(state): State<AppState>) -> Response {
    Response::builder()
        .header("content-type", "application/zip")
        .header(
            "content-disposition",
            "attachment; filename=\"schrottindex-plugin.zip\"",
        )
        .header("cache-control", "public, max-age=3600")
        .header("x-content-type-options", "nosniff")
        .header("referrer-policy", "no-referrer")
        .body(Body::from(state.plugin_bundle.as_ref().clone()))
        .expect("static download headers build")
}

/// Styled 404 for everything unmapped.
pub async fn fallback_404(State(state): State<AppState>) -> Response {
    let mut res = respond::html(pages::error_page(
        &state.base_url,
        "/not-found",
        "Nicht gefunden",
        "Unter dieser Adresse gibt es nichts.",
        None,
        None,
    ));
    *res.status_mut() = StatusCode::NOT_FOUND;
    res
}
