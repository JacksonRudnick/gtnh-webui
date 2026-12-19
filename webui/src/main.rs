use std::env;
use std::future::IntoFuture;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtnh_webui::auth::AuthConfig;
use gtnh_webui::limits::RateLimits;
use gtnh_webui::{db, ingest_router, site_router, AppState};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    let token = env::var("INGEST_TOKEN").unwrap_or_default().trim().to_string();
    if token.is_empty() {
        eprintln!("INGEST_TOKEN is required and must not be blank");
        return ExitCode::FAILURE;
    }
    let db_path = env::var("WEBUI_DB").unwrap_or_else(|_| "/data/webui.sqlite".to_string());
    let conn = match db::open(&db_path) {
        Ok(conn) => conn,
        Err(err) => {
            eprintln!("Failed to open database {db_path}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let auth = match AuthConfig::from_env() {
        Ok(auth) => auth,
        Err(err) => {
            eprintln!("Auth config error: {err}");
            return ExitCode::FAILURE;
        }
    };
    let http = match reqwest::Client::builder().timeout(Duration::from_secs(5)).build() {
        Ok(http) => http,
        Err(err) => {
            eprintln!("HTTP client error: {err}");
            return ExitCode::FAILURE;
        }
    };
    let mojang_profile_base = env::var("MOJANG_PROFILE_BASE")
        .unwrap_or_else(|_| "https://sessionserver.mojang.com".to_string());
    let icons_dir = env::var("ICONS_DIR").unwrap_or_else(|_| "/data/icons".to_string());
    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        token,
        auth,
        http,
        mojang_profile_base,
        icons_dir,
        limits: RateLimits::new(),
    };
    let ingest_addr = env::var("INGEST_ADDR").unwrap_or_else(|_| "0.0.0.0:8787".to_string());
    let site_addr = env::var("SITE_ADDR").unwrap_or_else(|_| "0.0.0.0:8686".to_string());
    let ingest_listener = match TcpListener::bind(&ingest_addr).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("Failed to bind ingest {ingest_addr}: {err}");
            return ExitCode::FAILURE;
        }
    };
    let site_listener = match TcpListener::bind(&site_addr).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("Failed to bind site {site_addr}: {err}");
            return ExitCode::FAILURE;
        }
    };
    println!("ingest http://{ingest_addr}/ingest/round, site http://{site_addr}/, db {db_path}");
    let ingest = axum::serve(ingest_listener, ingest_router(state.clone())).into_future();
    let site = axum::serve(site_listener, site_router(state)).into_future();
    if let Err(err) = tokio::try_join!(ingest, site) {
        eprintln!("Server error: {err}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
