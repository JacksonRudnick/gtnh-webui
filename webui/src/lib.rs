pub mod api;
pub mod auth;
pub mod db;
pub mod faces;
pub mod forms;
pub mod icons;
pub mod ingest;
pub mod limits;
pub mod players;
pub mod tasks;

use std::sync::{Arc, Mutex};

use axum::extract::DefaultBodyLimit;
use axum::Router;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub token: String,
    pub auth: auth::AuthConfig,
    pub http: reqwest::Client,
    pub mojang_profile_base: String,
    pub icons_dir: String,
    pub limits: limits::RateLimits,
}

pub fn ingest_router(state: AppState) -> Router {
    Router::new()
        .route("/ingest/round", axum::routing::post(ingest::handle_round))
        .route("/ingest/link", axum::routing::post(ingest::handle_link))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .with_state(state)
}

pub fn site_router(state: AppState) -> Router {
    Router::new()
        .route("/", axum::routing::get(api::items_page))
        .route("/items", axum::routing::get(api::items_page))
        .route("/items/{key}", axum::routing::get(api::item_detail_page))
        .route("/storage", axum::routing::get(api::storage_page))
        .route("/players", axum::routing::get(players::players_page))
        .route("/tasks", axum::routing::get(tasks::tasks_page))
        .route("/faces/{file}", axum::routing::get(faces::face_png))
        .route("/icons/{file}", axum::routing::get(icons::icon_png))
        .route("/assets/style.css", axum::routing::get(style_css))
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
        .route(
            "/api/tasks",
            axum::routing::get(tasks::tasks_json).post(tasks::create_task),
        )
        .route(
            "/api/tasks/{id}",
            axum::routing::put(tasks::update_task)
                .post(tasks::update_task)
                .delete(tasks::delete_task),
        )
        .route(
            "/api/tasks/{id}/people",
            axum::routing::post(tasks::task_people).delete(tasks::leave_task_handler),
        )
        .with_state(state)
}


async fn style_css() -> axum::response::Response {
    use axum::http::header;
    use axum::response::IntoResponse;
    const CSS: &str = include_str!("../templates/style.css");
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS).into_response()
}
