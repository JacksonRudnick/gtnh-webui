use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use gtnh_webui::auth::AuthConfig;
use gtnh_webui::db;
use gtnh_webui::limits::RateLimits;
use gtnh_webui::{ingest_router, site_router, AppState};
use http_body_util::BodyExt;
use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

const TOKEN: &str = "secret-token";
const ADMIN_PASSWORD: &str = "admin-secret";

fn test_state() -> AppState {
    let mut conn = Connection::open_in_memory().unwrap();
    db::migrate(&mut conn).unwrap();
    AppState {
        db: Arc::new(Mutex::new(conn)),
        token: TOKEN.to_string(),
        auth: AuthConfig::for_tests(ADMIN_PASSWORD),
        http: reqwest::Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap(),
        mojang_profile_base: "http://[IP_ADDRESS]:1".to_string(),
        icons_dir: "/tmp/gtnh-webui-test-icons".to_string(),
        limits: RateLimits::new(),
    }
}

async fn post_round(state: &AppState, token: Option<&str>, body: &str) -> (StatusCode, String) {
    post_ingest_at(state, token, "/ingest/round", body).await
}

async fn post_ingest_at(
    state: &AppState,
    token: Option<&str>,
    uri: &str,
    body: &str,
) -> (StatusCode, String) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let response = ingest_router(state.clone())
        .oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

async fn site_request_extra(
    state: &AppState,
    method: Method,
    uri: &str,
    content_type: Option<&str>,
    body: &str,
    extra: &[(&str, &str)],
) -> (StatusCode, HeaderMap, String) {
    let has_host = extra
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("host"));
    let has_origin = extra
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("origin"));
    let mut builder = Request::builder().method(method).uri(uri);
    if !has_host {
        builder = builder.header("host", "example.test");
    }
    if !has_origin {
        builder = builder.header("origin", "https://example.test");
    }
    if let Some(content_type) = content_type {
        builder = builder.header("content-type", content_type);
    }
    for (name, value) in extra {
        builder = builder.header(*name, *value);
    }
    let response = site_router(state.clone())
        .oneshot(builder.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, String::from_utf8_lossy(&bytes).to_string())
}

async fn site_request(
    state: &AppState,
    method: Method,
    uri: &str,
    content_type: Option<&str>,
    body: &str,
) -> (StatusCode, HeaderMap, String) {
    site_request_extra(state, method, uri, content_type, body, &[]).await
}

async fn site_raw_get(state: &AppState, uri: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = site_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes.to_vec())
}

async fn get(state: &AppState, uri: &str) -> (StatusCode, String) {
    let (status, _, body) = site_request(state, Method::GET, uri, None, "").await;
    (status, body)
}

fn full_round() -> String {
    serde_json::json!({
        "session": "b7c1",
        "round": 1,
        "full": true,
        "time": "2026-12-27T02:14:00Z",
        "players_online": 1,
        "containers": [
            {
                "id": "0:118:64:-233",
                "type": "jabba_barrel",
                "items": [{ "key": "minecraft:iron_ingot:0", "count": 1472 }]
            }
        ],
        "removed": [],
        "carried": [],
        "rebase": false,
        "new_items": [
            { "key": "minecraft:iron_ingot:0", "name": "Iron Ingot", "ore": ["ingotIron"] }
        ],
        "complete": true
    })
    .to_string()
}

#[tokio::test]
async fn ingest_requires_bearer_token() {
    let state = test_state();
    let (status, _) = post_round(&state, None, &full_round()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = post_round(&state, Some("wrong"), &full_round()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = post_round(&state, Some(TOKEN), &full_round()).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn full_round_is_saved_and_listed() {
    let state = test_state();
    let (status, _) = post_round(&state, Some(TOKEN), &full_round()).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = get(&state, "/api/items?q=iron").await;
    assert_eq!(status, StatusCode::OK);
    let items: serde_json::Value = serde_json::from_str(&body).unwrap();
    let list = items.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["key"], "minecraft:iron_ingot:0");
    assert_eq!(list[0]["name"], "Iron Ingot");
    assert_eq!(list[0]["total"], 1472);
    assert_eq!(list[0]["stored"], 1472);
    assert_eq!(list[0]["carried"], 0);

    let (status, body) = get(&state, "/api/items/minecraft%3Airon_ingot%3A0").await;
    assert_eq!(status, StatusCode::OK);
    let detail: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(detail["total"], 1472);
    let containers = detail["containers"].as_array().unwrap();
    assert_eq!(containers.len(), 1);
    assert_eq!(containers[0]["id"], "0:118:64:-233");
    assert_eq!(containers[0]["type"], "jabba_barrel");
    assert_eq!(containers[0]["dimension"], 0);
    assert_eq!(containers[0]["x"], 118);
    assert_eq!(containers[0]["y"], 64);
    assert_eq!(containers[0]["z"], -233);
    assert_eq!(containers[0]["count"], 1472);

    let (status, page) = get(&state, "/items?q=iron").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Iron Ingot"));
    assert!(page.contains("1472"));
}

fn delta_round(session: &str, round: i64, iron_in_chest: i64, iron_carried: i64) -> String {
    serde_json::json!({
        "session": session,
        "round": round,
        "full": false,
        "time": "2026-12-27T02:15:00Z",
        "players_online": 1,
        "containers": [{
            "id": "0:118:64:-233",
            "type": "jabba_barrel",
            "items": [{ "key": "minecraft:iron_ingot:0", "count": iron_in_chest }]
        }],
        "removed": [],
        "carried": [{ "key": "minecraft:iron_ingot:0", "count": iron_carried }],
        "rebase": false,
        "new_items": [],
        "complete": true
    })
    .to_string()
}

#[tokio::test]
async fn delta_rounds_need_sequence_but_full_rounds_skip_gaps() {
    let state = test_state();

    let (status, _) = post_round(&state, Some(TOKEN), &delta_round("b7c1", 1, 100, 0)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = post_round(&state, Some(TOKEN), &full_round()).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = post_round(&state, Some(TOKEN), &delta_round("b7c1", 2, 90, 0)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = post_round(&state, Some(TOKEN), &delta_round("b7c1", 4, 80, 0)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, body) = get(&state, "/api/items/minecraft%3Airon_ingot%3A0").await;
    let detail: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(detail["total"], 90);

    let mut full_recovery: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    full_recovery["round"] = serde_json::json!(5);
    full_recovery["containers"][0]["items"][0]["count"] = serde_json::json!(70);
    let (status, _) = post_round(&state, Some(TOKEN), &full_recovery.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/items/minecraft%3Airon_ingot%3A0").await;
    let detail: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(detail["total"], 70);
}

#[tokio::test]
async fn incomplete_round_is_rejected_without_state_change() {
    let state = test_state();
    let mut body: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    body["complete"] = serde_json::json!(false);
    let (status, _) = post_round(&state, Some(TOKEN), &body.to_string()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, body) = get(&state, "/api/items").await;
    let items: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(items.as_array().unwrap().is_empty());
}

fn round_at(
    session: &str,
    round: i64,
    time: &str,
    full: bool,
    rebase: bool,
    players_online: i64,
    iron_in_chest: i64,
    iron_carried: i64,
) -> String {
    serde_json::json!({
        "session": session,
        "round": round,
        "full": full,
        "time": time,
        "players_online": players_online,
        "containers": [{
            "id": "0:118:64:-233",
            "type": "jabba_barrel",
            "items": [{ "key": "minecraft:iron_ingot:0", "count": iron_in_chest }]
        }],
        "removed": [],
        "carried": [{ "key": "minecraft:iron_ingot:0", "count": iron_carried }],
        "rebase": rebase,
        "new_items": [{ "key": "minecraft:iron_ingot:0", "name": "Iron Ingot", "ore": ["ingotIron"] }],
        "complete": true
    })
    .to_string()
}

async fn detail(state: &AppState) -> serde_json::Value {
    let (status, body) = get(state, "/api/items/minecraft%3Airon_ingot%3A0").await;
    assert_eq!(status, StatusCode::OK);
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn taking_iron_into_a_pocket_logs_no_use_and_crafting_logs_it_two_rounds_later() {
    let state = test_state();
    let s = "b7c1";
    let steps = [
        ("2026-12-27T02:14:00Z", true, 1, 64, 0),
        ("2026-12-27T02:15:00Z", false, 2, 0, 64),
        ("2026-12-27T02:16:00Z", false, 3, 0, 0),
        ("2026-12-27T02:17:00Z", false, 4, 0, 0),
    ];
    for (time, full, round, chest, carried) in steps {
        let body = round_at(s, round, time, full, false, 1, chest, carried);
        let (status, _) = post_round(&state, Some(TOKEN), &body).await;
        assert_eq!(status, StatusCode::OK);
    }
    let d = detail(&state).await;
    assert_eq!(d["total"], 0);
    let usage = d["usage"].as_array().unwrap();
    assert_eq!(usage.len(), 1);
    assert_eq!(usage[0]["hour"], "2026-12-27 02:00 UTC");
    assert_eq!(usage[0]["used"], 64);
    assert_eq!(usage[0]["gained"], 0);
}

#[tokio::test]
async fn rebase_and_full_rounds_reset_baseline_without_logging_use() {
    let state = test_state();
    let s = "b7c1";
    let bodies = [
        round_at(s, 1, "2026-12-27T03:00:00Z", true, false, 1, 64, 0),
        round_at(s, 2, "2026-12-27T03:01:00Z", false, true, 1, 0, 0),
        round_at(s, 3, "2026-12-27T03:02:00Z", false, false, 1, 0, 0),
    ];
    for (index, body) in bodies.iter().enumerate() {
        let (status, _) = post_round(&state, Some(TOKEN), body).await;
        assert_eq!(status, StatusCode::OK, "step {}", index + 1);
    }
    let d = detail(&state).await;
    for row in d["usage"].as_array().unwrap() {
        assert_eq!(row["used"], 0);
    }

    let mut next: serde_json::Value =
        serde_json::from_str(&round_at(s, 4, "2026-12-27T03:03:00Z", true, false, 1, 64, 0)).unwrap();
    next["full"] = serde_json::json!(true);
    let (status, _) = post_round(&state, Some(TOKEN), &next.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let full_zero = round_at(s, 5, "2026-12-27T03:04:00Z", true, false, 1, 0, 0);
    let (status, _) = post_round(&state, Some(TOKEN), &full_zero).await;
    assert_eq!(status, StatusCode::OK);
    let delta_zero = round_at(s, 6, "2026-12-27T03:05:00Z", false, false, 1, 0, 0);
    let (status, _) = post_round(&state, Some(TOKEN), &delta_zero).await;
    assert_eq!(status, StatusCode::OK);
    for row in detail(&state).await["usage"].as_array().unwrap() {
        assert_eq!(row["used"], 0);
    }
}

#[tokio::test]
async fn active_hours_only_record_when_players_online_or_items_change() {
    let state = test_state();
    let s = "b7c1";
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_at(s, 1, "2026-12-27T04:00:00Z", true, false, 1, 64, 0),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_at(s, 2, "2026-12-27T05:00:00Z", false, false, 0, 64, 0),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_at(s, 3, "2026-12-27T06:00:00Z", false, false, 0, 64, 0),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let d = detail(&state).await;
    let usage = d["usage"].as_array().unwrap();
    let hours: Vec<&str> = usage.iter().map(|r| r["hour"].as_str().unwrap()).collect();
    assert!(hours.contains(&"2026-12-27 04:00 UTC"));
    assert!(!hours.contains(&"2026-12-27 05:00 UTC"));
    assert!(!hours.contains(&"2026-12-27 06:00 UTC"));
    let row = usage
        .iter()
        .find(|r| r["hour"] == "2026-12-27 04:00 UTC")
        .unwrap();
    assert_eq!(row["was_in_stock"], true);
}

#[tokio::test]
async fn removed_containers_and_new_session_full_reset_contents() {
    let state = test_state();
    let s = "b7c1";
    let (status, _) = post_round(&state, Some(TOKEN), &full_round()).await;
    assert_eq!(status, StatusCode::OK);

    let removal = serde_json::json!({
        "session": s,
        "round": 2,
        "full": false,
        "time": "2026-12-27T02:15:00Z",
        "players_online": 0,
        "containers": [],
        "removed": [{ "id": "0:118:64:-233", "reason": "broken" }],
        "carried": [],
        "rebase": true,
        "new_items": [],
        "complete": true
    })
    .to_string();
    let (status, _) = post_round(&state, Some(TOKEN), &removal).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/items/minecraft%3Airon_ingot%3A0").await;
    let detail: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(detail["total"], 0);
    assert_eq!(detail["containers"].as_array().unwrap().len(), 0);

    let mut new_session: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    new_session["session"] = serde_json::json!("c0de");
    new_session["containers"] = serde_json::json!([]);
    new_session["carried"] = serde_json::json!([
        { "key": "minecraft:diamond:0", "count": 5 }
    ]);
    new_session["new_items"] = serde_json::json!([
        { "key": "minecraft:diamond:0", "name": "Diamond", "ore": ["gemDiamond"] }
    ]);
    let new_session = new_session.to_string();
    let (status, _) = post_round(&state, Some(TOKEN), &new_session).await;
    assert_eq!(status, StatusCode::OK);

    let (_, body) = get(&state, "/api/items?q=iron").await;
    let items: serde_json::Value = serde_json::from_str(&body).unwrap();
    let list = items.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["total"], 0);

    let (_, body) = get(&state, "/api/items?q=diamond").await;
    let items: serde_json::Value = serde_json::from_str(&body).unwrap();
    let list = items.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], "Diamond");
    assert_eq!(list[0]["stored"], 0);
    assert_eq!(list[0]["carried"], 5);
    assert_eq!(list[0]["total"], 5);
}

#[tokio::test]
async fn pages_render_detail_and_missing_items_return_404() {
    let state = test_state();
    let (status, _) = post_round(&state, Some(TOKEN), &full_round()).await;
    assert_eq!(status, StatusCode::OK);

    let (status, page) = get(&state, "/items/minecraft%3Airon_ingot%3A0").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Iron Ingot"));
    assert!(page.contains("jabba_barrel"));
    assert!(page.contains("dim 0 at 118, 64, -233"));
    assert!(page.contains("2026-12-27 02:00 UTC"));

    let (status, body) = get(&state, "/api/items?q=missing").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.trim(), "[]");
    let (status, _) = get(&state, "/api/items/minecraft%3Amissing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(&state, "/items/minecraft%3Amissing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn arrival_time_not_round_time_drives_stale_banner() {
    let state = test_state();
    let mut body: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    body["time"] = serde_json::json!("2020-01-01T00:00:00Z");
    let (status, _) = post_round(&state, Some(TOKEN), &body.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, page) = get(&state, "/items").await;
    assert!(!page.contains("Data is old."));

    {
        let conn = state.db.lock().unwrap();
        gtnh_webui::db::set_meta(&conn, "last_received_at", "1").unwrap();
    }
    let (_, page) = get(&state, "/items").await;
    assert!(page.contains("Data is old."));
}

#[tokio::test]
async fn session_id_collision_with_round_restart_is_accepted() {
    let state = test_state();
    let s = "b7c1";
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_at(s, 1, "2026-12-27T02:14:00Z", true, false, 1, 64, 0),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_at(s, 2, "2026-12-27T02:15:00Z", false, false, 1, 60, 0),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let restarted = round_at(s, 1, "2026-12-27T02:16:00Z", true, false, 1, 10, 0);
    let (status, _) = post_round(&state, Some(TOKEN), &restarted).await;
    assert_eq!(status, StatusCode::OK);
    let d = detail(&state).await;
    assert_eq!(d["total"], 10);
}

#[tokio::test]
async fn out_of_stock_within_an_hour_keeps_in_stock_flag() {
    let state = test_state();
    let s = "b7c1";
    for (round, time, total) in [
        (1, "2026-12-27T07:00:00Z", 64),
        (2, "2026-12-27T07:10:00Z", 0),
        (3, "2026-12-27T07:11:00Z", 0),
    ] {
        let body = round_at(s, round, time, round == 1, false, 1, total, 0);
        let (status, _) = post_round(&state, Some(TOKEN), &body).await;
        assert_eq!(status, StatusCode::OK);
    }
    let d = detail(&state).await;
    let usage = d["usage"].as_array().unwrap();
    let row = usage
        .iter()
        .find(|r| r["hour"] == "2026-12-27 07:00 UTC")
        .unwrap();
    assert_eq!(row["used"], 64);
    assert_eq!(row["was_in_stock"], true);
}

#[tokio::test]
async fn confirmed_use_across_hour_boundary_is_recorded_with_nobody_online() {
    let state = test_state();
    let s = "b7c1";
    for (round, time, total) in [
        (1, "2026-12-27T01:00:00Z", 64),
        (2, "2026-12-27T01:59:00Z", 0),
        (3, "2026-12-27T02:00:00Z", 0),
    ] {
        let body = round_at(s, round, time, round == 1, false, 0, total, 0);
        let (status, _) = post_round(&state, Some(TOKEN), &body).await;
        assert_eq!(status, StatusCode::OK);
    }
    let d = detail(&state).await;
    let usage = d["usage"].as_array().unwrap();
    let row = usage
        .iter()
        .find(|r| r["hour"] == "2026-12-27 02:00 UTC")
        .unwrap();
    assert_eq!(row["used"], 64);
    assert_eq!(row["was_in_stock"], false);
}

#[tokio::test]
async fn unsupported_report_is_saved_listed_and_replaced() {
    let state = test_state();
    let mut first: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    first["unsupported"] = serde_json::json!([
        { "id": "0:10:64:-20", "class": "example.UnsupportedBarrel" }
    ]);
    let (status, _) = post_round(&state, Some(TOKEN), &first.to_string()).await;
    assert_eq!(status, StatusCode::OK);

    let (status, body) = get(&state, "/api/unsupported").await;
    assert_eq!(status, StatusCode::OK);
    let rows: serde_json::Value = serde_json::from_str(&body).unwrap();
    let list = rows.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "0:10:64:-20");
    assert_eq!(list[0]["class"], "example.UnsupportedBarrel");
    assert_eq!(list[0]["dimension"], 0);
    assert_eq!(list[0]["x"], 10);
    assert_eq!(list[0]["y"], 64);
    assert_eq!(list[0]["z"], -20);

    let (status, page) = get(&state, "/storage").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("example.UnsupportedBarrel"));
    assert!(page.contains("dim 0 at 10, 64, -20"));
    assert!(page.contains("jabba_barrel"));

    let mut second: serde_json::Value = serde_json::from_str(&round_at(
        "b7c1",
        2,
        "2026-12-27T02:15:00Z",
        false,
        false,
        1,
        1472,
        0,
    ))
    .unwrap();
    second["unsupported"] = serde_json::json!([]);
    let (status, _) = post_round(&state, Some(TOKEN), &second.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/unsupported").await;
    let rows: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(rows.as_array().unwrap().is_empty());
    let (_, page) = get(&state, "/storage").await;
    assert!(page.contains("None found."));
    assert!(page.contains("http-equiv=\"refresh\" content=\"30\""));
}

#[tokio::test]
async fn shared_container_uses_separate_location() {
    let state = test_state();
    let mut body: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    body["containers"][0]["id"] = serde_json::json!("enderstorage:Steve:42");
    body["containers"][0]["type"] = serde_json::json!("ender_chest");
    body["containers"][0]["location"] = serde_json::json!("0:10:64:-20");
    let (status, _) = post_round(&state, Some(TOKEN), &body.to_string()).await;
    assert_eq!(status, StatusCode::OK);

    let detail = detail(&state).await;
    let containers = detail["containers"].as_array().unwrap();
    assert_eq!(containers[0]["id"], "enderstorage:Steve:42");
    assert_eq!(containers[0]["dimension"], 0);
    assert_eq!(containers[0]["x"], 10);
    assert_eq!(containers[0]["y"], 64);
    assert_eq!(containers[0]["z"], -20);
    let (_, page) = get(&state, "/items/minecraft%3Airon_ingot%3A0").await;
    assert!(page.contains("dim 0 at 10, 64, -20"));
}

#[tokio::test]
async fn ingest_accepts_unsupported_report_over_default_two_megabyte_limit() {
    let state = test_state();
    let mut body: serde_json::Value = serde_json::from_str(&full_round()).unwrap();
    let long_class = "example.UnsupportedStorageClassNameThatIsLongEnoughForTheBodyLimitTest";
    let unsupported: Vec<serde_json::Value> = (0..25_000)
        .map(|i| {
            serde_json::json!({
                "id": format!("0:{i}:64:-1"),
                "class": long_class
            })
        })
        .collect();
    body["unsupported"] = serde_json::json!(unsupported);
    let json = body.to_string();
    assert!(json.len() > 2 * 1024 * 1024);
    let (status, _) = post_round(&state, Some(TOKEN), &json).await;
    assert_eq!(status, StatusCode::OK);
}

async fn start_link_code(
    state: &AppState,
    cookie: Option<&str>,
) -> (String, String) {
    let extra: Vec<(&str, &str)> = cookie
        .map(|value| vec![("cookie", value)])
        .unwrap_or_default();
    let (status, headers, body) = site_request_extra(
        state,
        Method::POST,
        "/api/link/start",
        Some("application/json"),
        "{}",
        &extra,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "start link body: {body}");
    let value: serde_json::Value = serde_json::from_str(&body).unwrap();
    let code = value["code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 6);
    let session = headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(session.starts_with("__Host-stock_session="));
    (code, session)
}

async fn link_ingest(state: &AppState, code: &str, uuid: &str, name: &str) -> (StatusCode, String) {
    let body = serde_json::json!({ "code": code, "uuid": uuid, "name": name }).to_string();
    post_ingest_at(state, Some(TOKEN), "/ingest/link", &body).await
}

fn round_with_players(round: i64, full: bool, players: serde_json::Value) -> String {
    let mut body: serde_json::Value = serde_json::from_str(&round_at(
        "b7c1",
        round,
        if round == 1 {
            "2026-12-27T02:14:00Z"
        } else {
            "2026-12-27T02:15:00Z"
        },
        full,
        false,
        1,
        1472,
        0,
    ))
    .unwrap();
    body["players"] = players;
    body.to_string()
}

async fn seed_alice(state: &AppState) -> String {
    let (status, _) = post_round(
        state,
        Some(TOKEN),
        &round_with_players(
            1,
            true,
            serde_json::json!([
                { "uuid": "u1", "name": "Alice", "online": true }
            ]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (code, session) = start_link_code(state, None).await;
    let (status, _) = link_ingest(state, &code, "u1", "Alice").await;
    assert_eq!(status, StatusCode::OK);
    session
}

#[tokio::test]
async fn site_is_public_without_access_login() {
    let state = test_state();
    let (status, body) = get(&state, "/api/items").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.trim(), "[]");
    let (status, page) = get(&state, "/players").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("This browser is not linked"));
    assert!(page.contains("Admin"));
}

#[tokio::test]
async fn linking_codes_expiry_players_status_and_replacement_work() {
    let state = test_state();
    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_with_players(
            1,
            true,
            serde_json::json!([
                { "uuid": "u1", "name": "Alice", "online": true }
            ]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (code, session) = start_link_code(&state, None).await;
    let (status, body) = link_ingest(&state, "NOPE00", "u1", "Alice").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("Wrong code"));

    let (status, body) = link_ingest(&state, &code, "u1", "Alice").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = get(&state, "/api/players").await;
    assert_eq!(status, StatusCode::OK);
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players.as_array().unwrap().len(), 1);
    assert_eq!(players[0]["uuid"], "u1");
    assert_eq!(players[0]["name"], "Alice");
    assert_eq!(players[0]["online"], true);
    assert_eq!(players[0]["status"], "");
    assert!(players[0].get("email").is_none());

    let (status, _, page) = site_request_extra(
        &state,
        Method::GET,
        "/players",
        None,
        "",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("Alice"));
    assert!(page.contains("Linked to"));
    assert!(page.contains("/faces/u1.png"));
    assert!(page.contains("http-equiv=\"refresh\" content=\"30\""));

    let (status, _, body) = site_request_extra(
        &state,
        Method::PUT,
        "/api/me/status",
        Some("application/json"),
        r#"{"status":"mining titanium"}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players[0]["status"], "mining titanium");

    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        "/api/me/status",
        Some("application/json"),
        r#"{"status":"nope"}"#,
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let too_long = "x".repeat(61);
    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        "/api/me/status",
        Some("application/json"),
        &serde_json::json!({ "status": too_long }).to_string(),
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    for malformed in ["{", "{}"] {
        let (status, _, _) = site_request_extra(
            &state,
            Method::PUT,
            "/api/me/status",
            Some("application/json"),
            malformed,
            &[("cookie", session.as_str())],
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players[0]["status"], "mining titanium");

    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_with_players(
            2,
            false,
            serde_json::json!([
                { "uuid": "u1", "name": "Alice", "online": false }
            ]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut round2: serde_json::Value =
        serde_json::from_str(&round_with_players(
            2,
            false,
            serde_json::json!([{ "uuid": "u1", "name": "Alice", "online": false }]),
        ))
        .unwrap();
    round2["round"] = serde_json::json!(3);
    round2["status_updates"] = serde_json::json!([{ "uuid": "u1", "status": "from game" }]);
    let (status, _) = post_round(&state, Some(TOKEN), &round2.to_string()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players[0]["online"], false);
    assert_eq!(players[0]["status"], "from game");
    assert!(players[0]["last_seen"].is_string());

    let (expired_code, _) = start_link_code(&state, None).await;
    {
        let conn = state.db.lock().unwrap();
        conn.execute(
            "UPDATE link_codes SET expires_at = ?1 WHERE code = ?2",
            rusqlite::params![chrono::Utc::now().timestamp() - 60, expired_code],
        )
        .unwrap();
    }
    let _other_code = start_link_code(&state, None).await;
    let (status, body) = link_ingest(&state, &expired_code, "u2", "Bob").await;
    assert_eq!(status, StatusCode::GONE);
    assert!(body.contains("Code expired"));

    let (replacement, session) = start_link_code(&state, Some(&session)).await;
    let (status, _) = link_ingest(&state, &replacement, "u2", "Bob").await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players.as_array().unwrap().len(), 1);
    assert_eq!(players[0]["uuid"], "u2");

    let (status, _) = post_round(
        &state,
        Some(TOKEN),
        &round_with_players(
            4,
            false,
            serde_json::json!([
                { "uuid": "u1", "name": "Alice", "online": true }
            ]),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(players.as_array().unwrap().is_empty());
    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        "/api/me/status",
        Some("application/json"),
        r#"{"status":"after revoke"}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn admin_unlink_requires_password_and_unlock_cookie() {
    let state = test_state();
    let _session = seed_alice(&state).await;

    let (status, _, _) = site_request(
        &state,
        Method::POST,
        "/api/players/u1/unlink",
        Some("application/json"),
        "{}",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = site_request(
        &state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/json"),
        r#"{"password":"wrong"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, headers, _) = site_request(
        &state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/json"),
        &serde_json::json!({ "password": ADMIN_PASSWORD }).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let cookie = headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(cookie.starts_with("__Host-admin_session="));

    let (status, _, _) = site_request(
        &state,
        Method::POST,
        "/api/players/u1/unlink",
        Some("application/json"),
        "{}",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, body) = site_request_extra(
        &state,
        Method::POST,
        "/api/players/u1/unlink",
        Some("application/json"),
        "{}",
        &[("cookie", cookie.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, body) = get(&state, "/api/players").await;
    assert_eq!(body.trim(), "[]");
}

#[tokio::test]
async fn faces_are_cached_and_missing_face_falls_back_to_placeholder() {
    let state = test_state();
    {
        let conn = state.db.lock().unwrap();
        conn.execute(
            "INSERT INTO faces (uuid, png, fetched_at) VALUES (?1, ?2, ?3)",
            rusqlite::params!["u1", vec![1u8, 2, 3, 4], chrono::Utc::now().timestamp()],
        )
        .unwrap();
    }
    let (status, headers, bytes) = site_raw_get(&state, "/faces/u1.png").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers.get("content-type").unwrap().to_str().unwrap(),
        "image/png"
    );
    assert_eq!(bytes, vec![1u8, 2, 3, 4]);

    let (status, _, _) = site_raw_get(&state, "/faces/missing.png").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn html_forms_redirect_and_set_cookies() {
    let state = test_state();
    let session = seed_alice(&state).await;

    let (status, headers, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/me/status",
        Some("application/x-www-form-urlencoded"),
        "status=mining+iron",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(
        headers.get("location").unwrap().to_str().unwrap(),
        "/players?message=status_saved"
    );
    let (_, body) = get(&state, "/api/players").await;
    let players: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(players[0]["status"], "mining iron");

    let (status, headers, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/link/start",
        Some("application/x-www-form-urlencoded"),
        "",
        &[],
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let location = headers.get("location").unwrap().to_str().unwrap();
    assert!(location.starts_with("/players?code="));
    assert!(headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("__Host-stock_session="));

    let (status, headers, _) = site_request(
        &state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/x-www-form-urlencoded"),
        &format!("password={ADMIN_PASSWORD}"),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("admin_session="));
}


#[tokio::test]
async fn csrf_rejects_cross_origin_link_start_and_admin_unlock_without_cookie() {
    let state = test_state();
    let response = site_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/link/start")
                .header("host", "example.test")
                .header("origin", "https://evil.test")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(response.headers().get("set-cookie").is_none());

    let response = site_router(state.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/admin/unlock")
                .header("host", "example.test")
                .header("origin", "https://evil.test")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"password":"admin-secret"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(response.headers().get("set-cookie").is_none());
}

#[tokio::test]
async fn admin_unlock_rate_limits_repeated_failures() {
    let state = test_state();
    for _ in 0..5 {
        let (status, _, _) = site_request(
            &state,
            Method::POST,
            "/api/admin/unlock",
            Some("application/json"),
            r#"{"password":"wrong"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, _, _) = site_request(
        &state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/json"),
        &serde_json::json!({ "password": ADMIN_PASSWORD }).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn expired_browser_session_loses_access_and_clients_cannot_choose_token() {
    let state = test_state();
    let session = seed_alice(&state).await;
    {
        let conn = state.db.lock().unwrap();
        conn.execute("UPDATE browser_sessions SET expires_at = 1", [])
            .unwrap();
    }
    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        "/api/me/status",
        Some("application/json"),
        r#"{"status":"expired"}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, body) = get(&state, "/api/players").await;
    assert_eq!(body.trim(), "[]");

    let forged_token = "A".repeat(32);
    let forged_cookie = format!("__Host-stock_session={forged_token}");
    let (status, headers, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/link/start",
        Some("application/json"),
        "{}",
        &[("cookie", forged_cookie.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_cookie = headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    assert!(new_cookie.starts_with("__Host-stock_session="));
    assert_ne!(new_cookie, forged_cookie);
}

#[tokio::test]
async fn link_start_caps_outstanding_codes() {
    let state = test_state();
    {
        let conn = state.db.lock().unwrap();
        for i in 0..500 {
            conn.execute(
                "INSERT INTO link_codes (code, browser_token, expires_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![
                    format!("C{i:05}"),
                    format!("token{i}"),
                    chrono::Utc::now().timestamp() + 600
                ],
            )
            .unwrap();
        }
    }
    let (status, headers, _) = site_request(
        &state,
        Method::POST,
        "/api/link/start",
        Some("application/json"),
        "{}",
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(headers.get("set-cookie").is_none());
}

async fn unlock_admin(state: &AppState) -> String {
    let (status, headers, _) = site_request(
        state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/json"),
        &serde_json::json!({ "password": ADMIN_PASSWORD }).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

async fn create_task_id(state: &AppState, cookie: &str, title: &str) -> i64 {
    let (status, _, body) = site_request_extra(
        state,
        Method::POST,
        "/api/tasks",
        Some("application/json"),
        &serde_json::json!({ "title": title, "note": "note" }).to_string(),
        &[("cookie", cookie)],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let value: serde_json::Value = serde_json::from_str(&body).unwrap();
    value["id"].as_i64().unwrap()
}

#[tokio::test]
async fn unlinked_browser_cannot_change_tasks() {
    let state = test_state();
    let session = seed_alice(&state).await;
    let id = create_task_id(&state, &session, "Protected task").await;

    let (status, _, _) = site_request(
        &state,
        Method::POST,
        "/api/tasks",
        Some("application/json"),
        r#"{"title":"Nope"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = site_request(
        &state,
        Method::PUT,
        &format!("/api/tasks/{id}"),
        Some("application/json"),
        r#"{"title":"Changed"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = site_request(
        &state,
        Method::DELETE,
        &format!("/api/tasks/{id}"),
        None,
        "",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = site_request(
        &state,
        Method::POST,
        &format!("/api/tasks/{id}/people"),
        Some("application/json"),
        "{}",
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn linked_player_task_lifecycle_logs_validation_and_search() {
    let state = test_state();
    let session = seed_alice(&state).await;

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/tasks",
        Some("application/json"),
        r#"{"title":"","note":""}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/tasks",
        Some("application/json"),
        &serde_json::json!({ "title": "x".repeat(101) }).to_string(),
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/tasks",
        Some("application/json"),
        &serde_json::json!({ "title": "Build base", "note": "y".repeat(2001) }).to_string(),
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let id = create_task_id(&state, &session, "Build base").await;
    let (status, body) = get(&state, "/api/tasks").await;
    assert_eq!(status, StatusCode::OK);
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 1);
    assert_eq!(tasks[0]["id"], id);
    assert_eq!(tasks[0]["state"], "Open");
    assert_eq!(tasks[0]["created_by_name"], "Alice");
    assert_eq!(tasks[0]["people"].as_array().unwrap().len(), 0);

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        &format!("/api/tasks/{id}/people"),
        Some("application/json"),
        "{}",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["state"], "Working");
    assert_eq!(tasks[0]["people"][0]["uuid"], "u1");
    assert_eq!(tasks[0]["people"][0]["name"], "Alice");

    let (status, _, _) = site_request_extra(
        &state,
        Method::DELETE,
        &format!("/api/tasks/{id}/people"),
        None,
        "",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["state"], "Working");
    assert_eq!(tasks[0]["people"].as_array().unwrap().len(), 0);

    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        &format!("/api/tasks/{id}"),
        Some("application/json"),
        r#"{"title":"Build base","note":"updated","state":"Done"}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["state"], "Done");
    assert!(tasks[0]["done_at"].is_string());

    let (_, page) = get(&state, "/tasks").await;
    assert!(page.contains("Build base"));
    assert!(page.contains("joined task (Open -&#62; Working)"));
    assert!(page.contains("left task"));
    assert!(page.contains("state Working -&#62; Done"));

    {
        let conn = state.db.lock().unwrap();
        conn.execute(
            "UPDATE tasks SET done_at = ?1 WHERE id = ?2",
            rusqlite::params![chrono::Utc::now().timestamp() - 8 * 24 * 3600, id],
        )
        .unwrap();
    }
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(tasks.as_array().unwrap().is_empty());
    let (_, body) = get(&state, "/api/tasks?q=build").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 1);

    let (status, _, _) = site_request_extra(
        &state,
        Method::DELETE,
        &format!("/api/tasks/{id}"),
        None,
        "",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks?q=build").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(tasks.as_array().unwrap().is_empty());
    let (_, page) = get(&state, "/tasks").await;
    assert!(page.contains("deleted task"));
}

#[tokio::test]
async fn admin_can_manage_tasks_without_linking_but_cannot_join() {
    let state = test_state();
    let admin = unlock_admin(&state).await;
    let id = create_task_id(&state, &admin, "Admin task").await;

    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["created_by_name"], "admin");

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        &format!("/api/tasks/{id}/people"),
        Some("application/json"),
        "{}",
        &[("cookie", admin.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        &format!("/api/tasks/{id}"),
        Some("application/json"),
        r#"{"state":"Working"}"#,
        &[("cookie", admin.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["state"], "Working");

    let (status, _, _) = site_request_extra(
        &state,
        Method::DELETE,
        &format!("/api/tasks/{id}"),
        None,
        "",
        &[("cookie", admin.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn task_forms_redirect_and_admin_unlock_returns_to_tasks() {
    let state = test_state();
    let session = seed_alice(&state).await;
    let (status, headers, _) = site_request_extra(
        &state,
        Method::POST,
        "/api/tasks",
        Some("application/x-www-form-urlencoded"),
        "title=Form+task&note=",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(
        headers.get("location").unwrap().to_str().unwrap(),
        "/tasks?message=created"
    );
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["title"], "Form task");

    let (status, headers, _) = site_request(
        &state,
        Method::POST,
        "/api/admin/unlock",
        Some("application/x-www-form-urlencoded"),
        &format!("password={ADMIN_PASSWORD}&next=%2Ftasks"),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(
        headers.get("location").unwrap().to_str().unwrap(),
        "/tasks?message=admin_unlocked"
    );
}

#[tokio::test]
async fn done_task_join_preserves_done_at_and_unicode_search_and_stale_edits_conflict() {
    let state = test_state();
    let session = seed_alice(&state).await;

    let unicode_id = create_task_id(&state, &session, "Énergie").await;
    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        &format!("/api/tasks/{unicode_id}"),
        Some("application/json"),
        r#"{"state":"Done"}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    let done_at = tasks[0]["done_at"].as_str().unwrap().to_string();

    let (status, _, _) = site_request_extra(
        &state,
        Method::POST,
        &format!("/api/tasks/{unicode_id}/people"),
        Some("application/json"),
        "{}",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks[0]["state"], "Done");
    assert_eq!(tasks[0]["done_at"], done_at);

    let (_, body) = get(&state, "/api/tasks?q=%C3%A9nergie").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 1);

    let id = create_task_id(&state, &session, "Stale task").await;
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    let stale = tasks
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["id"] == id)
        .unwrap();
    assert_eq!(stale["revision"], 0);

    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        &format!("/api/tasks/{id}"),
        Some("application/json"),
        r#"{"note":"new","revision":0}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _, _) = site_request_extra(
        &state,
        Method::PUT,
        &format!("/api/tasks/{id}"),
        Some("application/json"),
        r#"{"title":"Stale task","note":"note","state":"Working","revision":0}"#,
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, body) = get(&state, "/api/tasks").await;
    let tasks: serde_json::Value = serde_json::from_str(&body).unwrap();
    let task = tasks
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["id"] == id)
        .unwrap();
    assert_eq!(task["note"], "new");
    assert_eq!(task["state"], "Open");
    assert_eq!(task["revision"], 1);

    let (status, headers, _) = site_request_extra(
        &state,
        Method::POST,
        &format!("/api/tasks/{id}"),
        Some("application/x-www-form-urlencoded"),
        "title=Stale+task&note=new&state=Open&revision=1",
        &[("cookie", session.as_str())],
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert_eq!(headers.get("location").unwrap().to_str().unwrap(), "/tasks");
}
