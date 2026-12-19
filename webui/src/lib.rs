pub mod api;
pub mod db;
pub mod ingest;

use std::sync::{Arc, Mutex};

use axum::Router;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub token: String,
}

pub fn ingest_router(state: AppState) -> Router {
    Router::new()
        .route("/ingest/round", axum::routing::post(ingest::handle_round))
        .with_state(state)
}

pub fn site_router(state: AppState) -> Router {
    Router::new()
        .route("/", axum::routing::get(api::items_page))
        .route("/items", axum::routing::get(api::items_page))
        .route("/items/{key}", axum::routing::get(api::item_detail_page))
        .route("/api/items", axum::routing::get(api::items_json))
        .route("/api/items/{key}", axum::routing::get(api::item_json))
        .with_state(state)
}
