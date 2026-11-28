//! `/api/cleanup` and `/api/trash`: the list, the trash, restore and the
//! per-item delete.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    actor_request, body_json, get, json_request, scratch, scratch_with_cleanup, send,
};

fn touch(root: &std::path::Path, rel: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"data").unwrap();
}

/// GET /api/cleanup and return the first row.
async fn first_row(router: axum::Router) -> Value {
    let (status, _, bytes) = send(router, get("/api/cleanup")).await;
    assert_eq!(status, StatusCode::OK);
    let body = body_json(&bytes);
    body["rows"]
        .as_array()
        .expect("rows")
        .first()
        .expect("one row")
        .clone()
}

#[tokio::test]
async fn the_list_names_the_folder_and_its_fingerprint() {
    let scratch = scratch_with_cleanup().await;
    touch(&scratch.torrents, "Show/Episode.srt");

    let (status, _, bytes) = send(scratch.router.clone(), get("/api/cleanup")).await;

    assert_eq!(status, StatusCode::OK);
    let body = body_json(&bytes);
    assert_eq!(body["enabled"], json!(true));
    assert_eq!(body["min_age_hours"], json!(0));
    let row = &body["rows"][0];
    assert_eq!(row["root_id"], json!(1));
    assert_eq!(row["rel_path"], json!("Show"));
    assert_eq!(row["kind"], json!("folder"));
    assert_eq!(row["reason"], json!("sidecars_only"));
    assert_eq!(row["selectable"], json!(true));
    assert_eq!(row["file_count"], json!(1));
    assert_eq!(row["roles"], json!({"subtitle": 1}));
    assert!(
        row["fingerprint"]
            .as_str()
            .is_some_and(|value| value.starts_with("blake3:")),
        "{}",
        row["fingerprint"]
    );
    assert_eq!(row["files"][0]["rel_path"], json!("Show/Episode.srt"));
    assert_eq!(row["files"][0]["role"], json!("subtitle"));
}

#[tokio::test]
async fn a_loose_sidecar_is_selectable_but_an_unknown_file_is_not() {
    let scratch = scratch_with_cleanup().await;
    touch(&scratch.torrents, "orphan.srt");
    touch(&scratch.torrents, "cert.pem");

    let (status, _, bytes) = send(scratch.router.clone(), get("/api/cleanup")).await;

    assert_eq!(status, StatusCode::OK);
    let rows = body_json(&bytes)["rows"].as_array().cloned().unwrap();
    let orphan = rows
        .iter()
        .find(|row| row["rel_path"] == json!("orphan.srt"))
        .expect("the orphan is offered");
    assert_eq!(orphan["kind"], json!("loose"));
    assert_eq!(orphan["reason"], json!("loose_sidecar"));
    assert_eq!(orphan["selectable"], json!(true));
    let cert = rows
        .iter()
        .find(|row| row["rel_path"] == json!("cert.pem"))
        .expect("the key is shown");
    assert_eq!(cert["selectable"], json!(false));
}

#[tokio::test]
async fn trash_restore_and_delete_now_round_trip() {
    let scratch = scratch_with_cleanup().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let row = first_row(scratch.router.clone()).await;
    let selector = || {
        json!([{
            "root_id": row["root_id"],
            "rel_path": row["rel_path"],
            "fingerprint": row["fingerprint"],
        }])
    };

    let request = json_request(
        "POST",
        "/api/cleanup/trash",
        Some("alice"),
        json!({"items": selector()}),
    );
    let (status, _, bytes) = send(scratch.router.clone(), request).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let body = body_json(&bytes);
    assert_eq!(body["refused"], json!([]));
    let item = &body["items"][0];
    assert_eq!(item["state"], json!("trashed"));
    assert_eq!(item["original_rel_path"], json!("Show"));
    assert_eq!(item["reason"], json!("sidecars_only"));
    let id = item["id"].as_i64().expect("id");
    assert!(!scratch.torrents.join("Show").exists());
    assert!(
        scratch
            .trash
            .read_dir()
            .expect("trash folder")
            .next()
            .is_some()
    );

    let (status, _, bytes) = send(scratch.router.clone(), get("/api/trash")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body_json(&bytes).as_array().unwrap().len(), 1);

    let (status, _, bytes) = send(
        scratch.router.clone(),
        actor_request("POST", &format!("/api/trash/{id}/restore"), Some("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body_json(&bytes)["state"], json!("restored"));
    assert!(scratch.torrents.join("Show/Episode.srt").is_file());

    let row = first_row(scratch.router.clone()).await;
    let request = json_request(
        "POST",
        "/api/cleanup/trash",
        None,
        json!({"items": [{
            "root_id": row["root_id"],
            "rel_path": row["rel_path"],
            "fingerprint": row["fingerprint"],
        }]}),
    );
    let (status, _, bytes) = send(scratch.router.clone(), request).await;
    assert_eq!(status, StatusCode::OK);
    let id = body_json(&bytes)["items"][0]["id"]
        .as_i64()
        .expect("the second trash has an id");

    let (status, _, bytes) = send(
        scratch.router.clone(),
        actor_request("DELETE", &format!("/api/trash/{id}"), Some("alice")),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body_json(&bytes)["state"], json!("purged"));
    assert!(!scratch.torrents.join("Show").exists());
}

#[tokio::test]
async fn a_changed_folder_is_refused_without_stopping_the_batch() {
    let scratch = scratch_with_cleanup().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    touch(&scratch.torrents, "Other/Notes.srt");
    let (_, _, bytes) = send(scratch.router.clone(), get("/api/cleanup")).await;
    let rows = body_json(&bytes)["rows"].as_array().cloned().unwrap();
    let changed = rows
        .iter()
        .find(|row| row["rel_path"] == json!("Show"))
        .unwrap();
    let other = rows
        .iter()
        .find(|row| row["rel_path"] == json!("Other"))
        .unwrap();
    touch(&scratch.torrents, "Show/Episode.mkv");

    let request = json_request(
        "POST",
        "/api/cleanup/trash",
        None,
        json!({"items": [
            {"root_id": changed["root_id"], "rel_path": changed["rel_path"], "fingerprint": changed["fingerprint"]},
            {"root_id": other["root_id"], "rel_path": other["rel_path"], "fingerprint": other["fingerprint"]},
        ]}),
    );
    let (status, _, bytes) = send(scratch.router.clone(), request).await;

    assert_eq!(status, StatusCode::OK);
    let body = body_json(&bytes);
    assert_eq!(body["items"].as_array().unwrap().len(), 1);
    assert_eq!(body["refused"].as_array().unwrap().len(), 1);
    assert_eq!(body["refused"][0]["rel_path"], json!("Show"));
    assert!(
        body["refused"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("video")
    );
    assert!(
        !scratch.torrents.join("Other").exists(),
        "the other row still moved"
    );
    assert!(scratch.torrents.join("Show/Episode.mkv").is_file());
}

#[tokio::test]
async fn cleanup_off_lists_rows_and_refuses_actions() {
    let scratch = scratch().await;
    touch(&scratch.torrents, "Show/Episode.srt");

    let (status, _, bytes) = send(scratch.router.clone(), get("/api/cleanup")).await;
    assert_eq!(status, StatusCode::OK);
    let body = body_json(&bytes);
    assert_eq!(body["enabled"], json!(false));
    let row = &body["rows"][0];

    let request = json_request(
        "POST",
        "/api/cleanup/trash",
        None,
        json!({"items": [{
            "root_id": row["root_id"],
            "rel_path": row["rel_path"],
            "fingerprint": row["fingerprint"],
        }]}),
    );
    let (status, _, bytes) = send(scratch.router.clone(), request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body_json(&bytes)["detail"]
            .as_str()
            .unwrap()
            .contains("not enabled")
    );
    assert!(scratch.torrents.join("Show").exists());
}

#[tokio::test]
async fn an_unknown_trash_id_is_a_404() {
    let scratch = scratch_with_cleanup().await;

    for request in [
        actor_request("POST", "/api/trash/999/restore", None),
        actor_request("DELETE", "/api/trash/999", None),
    ] {
        let (status, _, bytes) = send(scratch.router.clone(), request).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body_json(&bytes)["error"], json!("not_found"));
    }
}

#[tokio::test]
async fn the_actor_reaches_the_activity_log() {
    let scratch = scratch_with_cleanup().await;
    touch(&scratch.torrents, "Show/Episode.srt");
    let row = first_row(scratch.router.clone()).await;
    let request = json_request(
        "POST",
        "/api/cleanup/trash",
        Some("alice"),
        json!({"items": [{
            "root_id": row["root_id"],
            "rel_path": row["rel_path"],
            "fingerprint": row["fingerprint"],
        }]}),
    );

    let (status, _, _) = send(scratch.router.clone(), request).await;
    assert_eq!(status, StatusCode::OK);

    let events = scratch.store.events.recent(20).await.expect("events");
    let event = events
        .iter()
        .find(|event| event.kind == "cleanup.trashed")
        .expect("the action is logged");
    assert_eq!(event.payload["actor"], json!("alice"));
    assert_eq!(
        event.payload["trashed"][0]["original_rel_path"],
        json!("Show")
    );
}
