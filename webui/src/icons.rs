use std::path::Path;

use axum::extract::{Path as AxumPath, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::AppState;

pub async fn icon_png(State(state): State<AppState>, AxumPath(file): AxumPath<String>) -> Response {
    let key = match file.strip_suffix(".png") {
        Some(key) => key,
        None => return StatusCode::NOT_FOUND.into_response(),
    };
    if key.is_empty()
        || key.contains('/')
        || key.contains('\\')
        || key.contains("..")
        || Path::new(key).components().count() != 1
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = Path::new(&state.icons_dir).join(format!("{}.png", safe_name(key)));
    match std::fs::read(path) {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=86400"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn safe_name(key: &str) -> String {
    let mut out = String::new();
    for byte in key.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
