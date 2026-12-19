use std::io::Cursor;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::Utc;
use image::ImageFormat;
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;

use crate::AppState;

const FACE_MAX_AGE_SECONDS: i64 = 24 * 3600;

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    properties: Vec<ProfileProperty>,
}

#[derive(Deserialize)]
struct ProfileProperty {
    name: String,
    value: String,
}

pub fn crop_face(png_bytes: &[u8]) -> Result<Vec<u8>, String> {
    let image = image::load_from_memory(png_bytes).map_err(|err| format!("bad skin png: {err}"))?;
    if image.width() < 16 || image.height() < 16 {
        return Err("skin image too small".to_string());
    }
    let face = image.crop_imm(8, 8, 8, 8);
    let mut output = Cursor::new(Vec::new());
    face.write_to(&mut output, ImageFormat::Png)
        .map_err(|err| format!("could not encode face: {err}"))?;
    Ok(output.into_inner())
}

pub async fn face_png(State(state): State<AppState>, Path(file): Path<String>) -> Response {
    let uuid = file.strip_suffix(".png").unwrap_or(&file).trim();
    if uuid.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let now = Utc::now().timestamp();
    let cached: Option<(Vec<u8>, i64)> = {
        let conn = state.db.lock().unwrap();
        conn.query_row(
            "SELECT png, fetched_at FROM faces WHERE uuid = ?1",
            params![uuid],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .unwrap_or(None)
    };
    let mut stale = None;
    if let Some((png, fetched_at)) = cached {
        if now - fetched_at < FACE_MAX_AGE_SECONDS {
            return png_response(png);
        }
        stale = Some(png);
    }

    match fetch_face(&state, uuid).await {
        Ok(png) => {
            let conn = state.db.lock().unwrap();
            let _ = conn.execute(
                "INSERT INTO faces (uuid, png, fetched_at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(uuid) DO UPDATE SET png = excluded.png, fetched_at = excluded.fetched_at",
                params![uuid, png, Utc::now().timestamp()],
            );
            png_response(png)
        }
        Err(_) => match stale {
            Some(png) => png_response(png),
            None => StatusCode::NOT_FOUND.into_response(),
        },
    }
}

async fn fetch_face(state: &AppState, uuid: &str) -> Result<Vec<u8>, String> {
    let profile_uuid = uuid.replace('-', "");
    let profile_url = format!(
        "{}/session/minecraft/profile/{}",
        state.mojang_profile_base.trim_end_matches('/'),
        profile_uuid
    );
    let profile: Profile = state
        .http
        .get(&profile_url)
        .send()
        .await
        .map_err(|err| format!("moderator profile failed: {err}"))?
        .error_for_status()
        .map_err(|err| format!("moderator profile failed: {err}"))?
        .json()
        .await
        .map_err(|err| format!("moderator profile json failed: {err}"))?;
    let textures = profile
        .properties
        .iter()
        .find(|property| property.name == "textures")
        .ok_or_else(|| "profile has no textures".to_string())?;
    let decoded = STANDARD
        .decode(textures.value.as_bytes())
        .map_err(|err| format!("bad texture payload: {err}"))?;
    let value: serde_json::Value =
        serde_json::from_slice(&decoded).map_err(|err| format!("bad texture json: {err}"))?;
    let skin_url = value["textures"]["SKIN"]["url"]
        .as_str()
        .ok_or_else(|| "profile has no skin url".to_string())?;
    let skin = state
        .http
        .get(skin_url)
        .send()
        .await
        .map_err(|err| format!("skin download failed: {err}"))?
        .error_for_status()
        .map_err(|err| format!("skin download failed: {err}"))?
        .bytes()
        .await
        .map_err(|err| format!("skin body failed: {err}"))?;
    crop_face(&skin)
}

fn png_response(body: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::crop_face;
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

    #[test]
    fn crops_eight_by_eight_face_at_8_8() {
        let mut image = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                image.put_pixel(x, y, Rgba([x as u8, y as u8, 0, 255]));
            }
        }
        let mut png = Vec::new();
        DynamicImage::ImageRgba8(image)
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let face_bytes = crop_face(&png).unwrap();
        let face = image::load_from_memory(&face_bytes)
            .unwrap()
            .to_rgba8();
        assert_eq!(face.dimensions(), (8, 8));
        assert_eq!(*face.get_pixel(0, 0), Rgba([8, 8, 0, 255]));
        assert_eq!(*face.get_pixel(7, 7), Rgba([15, 15, 0, 255]));
    }
}
