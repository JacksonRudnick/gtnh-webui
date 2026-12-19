use std::env;
use std::future::IntoFuture;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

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
    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        token,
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
