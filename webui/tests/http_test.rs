use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtnh_webui::db;
use gtnh_webui::{ingest_router, site_router, AppState};
use http_body_util::BodyExt;
use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const TOKEN: &str = "secret-token";

fn test_state() -> AppState {
    let mut conn = Connection::open_in_memory().unwrap();
    db::migrate(&mut conn).unwrap();
    AppState {
        db: Arc::new(Mutex::new(conn)),
        token: TOKEN.to_string(),
    }
}

async fn post_round(state: &AppState, token: Option<&str>, body: &str) -> (StatusCode, String) {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/ingest/round")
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

async fn get(state: &AppState, uri: &str) -> (StatusCode, String) {
    let response = site_router(state.clone())
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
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
