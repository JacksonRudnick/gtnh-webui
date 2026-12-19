pub mod api;
pub mod auth;
pub mod db;
pub mod faces;
pub mod ingest;
pub mod players;

use std::sync::{Arc, Mutex};

use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::Router;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub token: String,
    pub auth: auth::AuthConfig,
    pub http: reqwest::Client,
    pub mojang_profile_base: String,
}

pub fn ingest_router(state: AppState) -> Router {
    Router::new()
        .route("/ingest/round", axum::routing::post(ingest::handle_round))
        .route("/ingest/link", axum::routing::post(ingest::handle_link))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .with_state(state)
}

pub fn site_router(state: AppState) -> Router {
    let protected = Router::new()
        .route("/", axum::routing::get(api::items_page))
        .route("/items", axum::routing::get(api::items_page))
        .route("/items/{key}", axum::routing::get(api::item_detail_page))
        .route("/storage", axum::routing::get(api::storage_page))
        .route("/players", axum::routing::get(players::players_page))
        .route("/faces/{file}", axum::routing::get(faces::face_png))
        .route("/api/items", axum::routing::get(api::items_json))
        .route("/api/items/{key}", axum::routing::get(api::item_json))
        .route("/api/unsupported", axum::routing::get(api::unsupported_json))
        .route("/api/players", axum::routing::get(players::players_json))
        .route("/api/link/start", axum::routing::post(players::start_link))
        .route(
            "/api/me/status",
            axum::routing::put(players::update_my_status).post(players::update_my_status),
        )
        .route("/api/admin/unlock", axum::routing::post(players::admin_unlock))
        .route(
            "/api/players/{uuid}/unlink",
            axum::routing::post(players::admin_unlink),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_access,
        ));
    protected.with_state(state)
}
