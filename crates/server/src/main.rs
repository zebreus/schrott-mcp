//! One process: website + OAuth server + MCP server + ingestion scheduler.

mod mcp;
mod oauth;
mod plugin;
mod respond;
mod state;
mod web;

use std::sync::Arc;
use std::time::Duration;

use axum::{
    routing::{get, post},
    Router,
};
use schrott_mcp_core::AppConfig;
use schrott_mcp_ingestion::seed_metadata;
use schrott_mcp_store::{InternalDb, PublicDb};
use tracing_subscriber::{fmt, EnvFilter};

use state::AppState;

fn usage() -> String {
    "usage: schrott-mcp-server [--bind ADDR] [--data-dir DIR] [--base-url URL]".to_owned()
}

/// Parsed `--key value` flags: (bind, data_dir, base_url).
type CliArgs = (Option<String>, Option<String>, Option<String>);

/// Parse `--key value` CLI flags (env vars fill the gaps inside AppConfig).
fn parse_args() -> Result<CliArgs, String> {
    let mut bind = None;
    let mut data_dir = None;
    let mut base_url = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => bind = args.next(),
            "--data-dir" => data_dir = args.next(),
            "--base-url" => base_url = args.next(),
            "--help" | "-h" => return Err(usage()),
            other => return Err(format!("unknown argument: {other}\n{}", usage())),
        }
    }
    if bind.is_none() && data_dir.is_none() && base_url.is_none() {
        // No flags at all is fine — defaults + env apply.
    }
    Ok((bind, data_dir, base_url))
}

#[tokio::main]
async fn main() {
    fmt()
        // Dependency debug traces can contain URLs, headers or credentials.
        // RUST_LOG cannot re-enable them.
        .with_env_filter(EnvFilter::new(
            "off,schrott_mcp_server=info,schrott_mcp_ingestion=info,schrott_mcp_store=info",
        ))
        // JSON lines into stderr: systemd journals them as structured
        // records (queryable via `journalctl -o json-pretty`), and they
        // stay greppable as text with plain `journalctl -u`.
        .json()
        .init();

    let (bind, data_dir, base_url) = parse_args().unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(2);
    });
    let config = AppConfig::from_parts(bind, data_dir, base_url).unwrap_or_else(|e| {
        eprintln!("configuration error: {e}");
        std::process::exit(2);
    });

    let internal = Arc::new(InternalDb::open(&config.data_dir).unwrap_or_else(|e| {
        eprintln!("cannot open internal.db: {e}");
        std::process::exit(1);
    }));
    let public = Arc::new(PublicDb::open(&config.data_dir).unwrap_or_else(|e| {
        eprintln!("cannot open public.db: {e}");
        std::process::exit(1);
    }));
    if let Err(e) = seed_metadata(&public) {
        eprintln!("cannot seed catalog: {e}");
        std::process::exit(1);
    }

    let http = reqwest::Client::builder()
        .user_agent("schrott-mcp-server/0.1")
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_else(|e| {
            eprintln!("cannot build http client: {e}");
            std::process::exit(1);
        });

    let plugin_bundle = plugin::bundle(&public, &config.base_url).unwrap_or_else(|_| {
        eprintln!("cannot build plugin bundle");
        std::process::exit(1);
    });
    let legal = web::legal::LegalInfo::from_env();
    if !legal.ready() {
        tracing::warn!(
            "legal pages are drafts: operator/hosting/retention/logging configuration incomplete"
        );
    }
    let state = AppState {
        internal: Arc::clone(&internal),
        public: Arc::clone(&public),
        http,
        base_url: config.base_url.clone(),
        legal: Arc::new(legal),
        plugin_bundle: Arc::new(plugin_bundle),
        data_dir: config.data_dir.clone(),
        flash: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        csrf: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        cimd_cache: crate::oauth::cimd::new_cache(),
    };

    // Ingestion lives in this same process.
    let _scheduler = schrott_mcp_ingestion::spawn_scheduler(Arc::clone(&internal), public, 15 * 60);
    let cleanup = Arc::clone(&internal);
    tokio::spawn(async move {
        loop {
            let db = Arc::clone(&cleanup);
            match tokio::task::spawn_blocking(move || db.prune_private_data(&AppState::now())).await
            {
                Ok(Ok(())) => {}
                _ => tracing::warn!("private data retention cleanup failed"),
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });

    let app = router(state);
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .unwrap_or_else(|e| {
            eprintln!("cannot bind {}: {e}", config.bind);
            std::process::exit(1);
        });
    tracing::info!(
        listener_bound = true,
        "schrott-mcp listening on {}",
        config.bind
    );
    axum::serve(listener, app).await.unwrap_or_else(|e| {
        eprintln!("server error: {e}");
        std::process::exit(1);
    });
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(web::site::health))
        .route("/", get(web::site::index))
        .route("/plugin", get(web::site::plugin_page))
        .route(
            "/downloads/schrottindex-plugin.zip",
            get(web::site::plugin_download),
        )
        .route("/privacy", get(web::legal::privacy))
        .route("/terms", get(web::legal::terms))
        .route("/support", get(web::legal::support))
        .route(
            "/signup",
            get(web::auth::signup_form).post(web::auth::signup_submit),
        )
        .route(
            "/login",
            get(web::auth::login_form).post(web::auth::login_submit),
        )
        .route("/logout", post(web::auth::logout))
        .route("/dashboard", get(web::dashboard::dashboard))
        .route("/tokens/create", post(web::dashboard::create_token))
        .route("/tokens/delete", post(web::dashboard::delete_token))
        .route("/account/delete", post(web::auth::delete_account))
        .route("/api/ingest/run", post(web::dashboard::ingest_run))
        .route(
            "/.well-known/oauth-authorization-server",
            get(oauth::discovery::server_metadata),
        )
        // Some strict clients probe the resource-scoped metadata path.
        .route(
            "/.well-known/oauth-authorization-server/mcp",
            get(oauth::discovery::server_metadata),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            get(oauth::discovery::protected_resource),
        )
        .route("/oauth/register", post(oauth::register::register))
        .route(
            "/oauth/authorize",
            get(oauth::authorize::authorize_get).post(oauth::authorize::authorize_post),
        )
        .route("/oauth/token", post(oauth::token::token))
        .route("/mcp", get(mcp::mcp_get).post(mcp::mcp_post))
        .route("/d/{secret}/result.json", get(web::site::download_result))
        .fallback(web::site::fallback_404)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use std::sync::atomic::{AtomicU64, Ordering};
    use tower::ServiceExt as _;

    static NEXT_DIR: AtomicU64 = AtomicU64::new(0);

    struct TestSite {
        state: AppState,
        dir: std::path::PathBuf,
    }

    impl TestSite {
        fn new() -> Self {
            let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("schrott-site-test-{}-{id}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let internal = Arc::new(InternalDb::open(&dir).unwrap());
            let public = Arc::new(PublicDb::open(&dir).unwrap());
            let state = AppState {
                plugin_bundle: Arc::new(plugin::bundle(&public, "https://test.example").unwrap()),
                internal,
                public,
                http: reqwest::Client::new(),
                base_url: "https://test.example".into(),
                legal: Arc::new(web::legal::LegalInfo::default()),
                data_dir: dir.clone(),
                flash: Default::default(),
                csrf: Default::default(),
                cimd_cache: oauth::cimd::new_cache(),
            };
            Self { state, dir }
        }

        async fn request(
            &self,
            method: &str,
            path: &str,
            cookie: Option<&str>,
            body: &str,
        ) -> axum::response::Response {
            let mut request = Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/x-www-form-urlencoded");
            if let Some(cookie) = cookie {
                request = request.header("cookie", cookie);
            }
            router(self.state.clone())
                .oneshot(request.body(Body::from(body.to_owned())).unwrap())
                .await
                .unwrap()
        }
    }

    impl Drop for TestSite {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.dir).unwrap();
        }
    }

    #[tokio::test]
    async fn bundle_and_legal_routes_are_public_and_linked() {
        let site = TestSite::new();
        for path in ["/", "/plugin", "/privacy", "/terms", "/support", "/signup"] {
            let response = site.request("GET", path, None, "").await;
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(response.headers()["cache-control"], "no-store");
            assert_eq!(response.headers()["referrer-policy"], "no-referrer");
            let html = String::from_utf8(
                to_bytes(response.into_body(), 1_000_000)
                    .await
                    .unwrap()
                    .to_vec(),
            )
            .unwrap();
            for link in ["/plugin", "/privacy", "/terms", "/support"] {
                assert!(
                    html.contains(&format!("href=\"{link}\"")),
                    "{path}: missing {link}"
                );
            }
        }
        let response = site
            .request("GET", "/downloads/schrottindex-plugin.zip", None, "")
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "application/zip");
        let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
        let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 7);
    }

    #[tokio::test]
    async fn oauth_code_exchange_and_refresh_use_hashed_credentials() {
        let site = TestSite::new();
        let response = site.request("POST", "/signup", None,
            "username=oauth-private-user&password=correct-horse&confirm=correct-horse&professional=yes").await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let session = cookie.strip_prefix("sm_session=").unwrap();
        site.state
            .internal
            .upsert_oauth_client(
                "cli_test",
                &["https://app.test/cb".to_owned()],
                &AppState::now(),
            )
            .unwrap();
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let fields = format!(
            "response_type=code&client_id=cli_test&redirect_uri=https%3A%2F%2Fapp.test%2Fcb&code_challenge={challenge}&code_challenge_method=S256&scope=read&state=opaque"
        );
        let response = site
            .request(
                "GET",
                &format!("/oauth/authorize?{fields}"),
                Some(&cookie),
                "",
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        let html = String::from_utf8(
            to_bytes(response.into_body(), 1_000_000)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(!html.contains("oauth-private-user"));
        let csrf = site.state.issue_csrf(session);
        let response = site
            .request(
                "POST",
                "/oauth/authorize",
                Some(&cookie),
                &format!("{fields}&decision=approve&csrf={csrf}"),
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let callback =
            reqwest::Url::parse(response.headers()["location"].to_str().unwrap()).unwrap();
        let code = callback
            .query_pairs()
            .find(|(key, _)| key == "code")
            .unwrap()
            .1
            .into_owned();
        let response = site.request("POST", "/oauth/token", None,
            &format!("grant_type=authorization_code&client_id=cli_test&redirect_uri=https%3A%2F%2Fapp.test%2Fcb&code={code}&code_verifier={verifier}")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let token: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap())
                .unwrap();
        let access = token["access_token"].as_str().unwrap();
        let refresh = token["refresh_token"].as_str().unwrap();
        assert!(site
            .state
            .internal
            .find_access_token(access)
            .unwrap()
            .is_some());
        assert!(site
            .state
            .internal
            .take_oauth_code(&code)
            .unwrap()
            .is_none());
        let request = Request::builder()
            .method("POST")
            .uri("/mcp")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {access}"))
            .body(Body::from(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            ))
            .unwrap();
        let response = router(site.state.clone()).oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let catalog: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap())
                .unwrap();
        assert_eq!(catalog["result"]["tools"][0]["name"], "schrott_query_sql");
        let response = site
            .request(
                "POST",
                "/oauth/token",
                None,
                &format!("grant_type=refresh_token&client_id=cli_test&refresh_token={refresh}"),
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(site
            .state
            .internal
            .find_refresh_token(refresh)
            .unwrap()
            .is_none());
        let rotated: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 1_000_000).await.unwrap())
                .unwrap();
        assert!(site
            .state
            .internal
            .find_access_token(rotated["access_token"].as_str().unwrap())
            .unwrap()
            .is_some());
    }

    #[tokio::test]
    async fn signup_login_and_password_confirmed_deletion_work_without_storing_a_display_name() {
        let site = TestSite::new();
        let response = site.request("POST", "/signup", None,
            "username=private-test-alice&password=correct-horse&confirm=correct-horse&professional=yes").await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let session = cookie.strip_prefix("sm_session=").unwrap();
        let user = site
            .state
            .internal
            .find_user_by_username("private-test-alice")
            .unwrap()
            .unwrap();
        let response = site.request("GET", "/dashboard", Some(&cookie), "").await;
        let html = String::from_utf8(
            to_bytes(response.into_body(), 1_000_000)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(html.contains(&user.account_label()));
        assert!(!html.contains("private-test-alice"));
        assert!(!html.contains("name=\"name\""));

        let response = site
            .request(
                "POST",
                "/login",
                None,
                "username=private-test-alice&password=correct-horse",
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        let login_cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let csrf = site.state.issue_csrf(session);
        let response = site
            .request(
                "POST",
                "/account/delete",
                Some(&cookie),
                "csrf=wrong&password=correct-horse",
            )
            .await;
        assert_ne!(response.status(), StatusCode::SEE_OTHER);
        assert!(site
            .state
            .internal
            .find_user_by_id(user.id)
            .unwrap()
            .is_some());
        site.request(
            "POST",
            "/account/delete",
            Some(&cookie),
            &format!("csrf={csrf}&password=wrong"),
        )
        .await;
        assert!(site
            .state
            .internal
            .find_user_by_id(user.id)
            .unwrap()
            .is_some());
        let response = site
            .request(
                "POST",
                "/account/delete",
                Some(&cookie),
                &format!("csrf={csrf}&password=correct-horse"),
            )
            .await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert!(site
            .state
            .internal
            .find_user_by_id(user.id)
            .unwrap()
            .is_none());
        let headers = {
            let mut headers = axum::http::HeaderMap::new();
            headers.insert("cookie", login_cookie.parse().unwrap());
            headers
        };
        assert!(state::session_user(&site.state, &headers).is_none());
    }
}
