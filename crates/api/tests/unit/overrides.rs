//! The overrides export and import routes: a portable rule set for the
//! Settings page.

use std::collections::BTreeMap;

use bakalibrary_schema::EpisodeKey;
use bakalibrary_store::records::OverridePayload;
use serde_json::json;

use crate::support::{body_json, events_of, get, json_request, scratch, send};

#[tokio::test]
async fn an_import_merges_rules_and_the_export_carries_text_keys() {
    let scratch = scratch().await;
    let mut files = BTreeMap::new();
    files.insert("Anime/B/B - 01.mkv".to_owned(), EpisodeKey::new(2, 5));
    scratch
        .store
        .overrides
        .put(
            "Anime/B",
            &OverridePayload {
                files,
                ..OverridePayload::default()
            },
            bakalibrary_store::test_helpers::instant(2),
        )
        .await
        .expect("stored rule");

    let body = json!({
        "rules": [{
            "key": "Anime/A",
            "payload": {
                "ref": "anilist:1",
                "kind": "anime",
                "files": {"Anime/A/A - 01.mkv": "s01e02"}
            }
        }]
    });
    let (status, _, answer) = send(
        scratch.router.clone(),
        json_request("PUT", "/api/overrides", Some("alice"), body),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&answer)["imported"], 1);

    let events = events_of(&scratch.store, "override.written").await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].payload["imported"], 1);
    assert_eq!(events[0].payload["actor"], "alice");

    let (status, _, answer) = send(scratch.router, get("/api/overrides")).await;
    assert_eq!(status, 200);
    let rules = body_json(&answer);
    let rules = rules.as_array().expect("rules");
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0]["key"], "Anime/A");
    assert_eq!(rules[0]["payload"]["files"]["Anime/A/A - 01.mkv"], "s01e02");
    assert_eq!(rules[1]["key"], "Anime/B");
    assert_eq!(rules[1]["payload"]["files"]["Anime/B/B - 01.mkv"], "s02e05");
}

#[tokio::test]
async fn an_import_rejects_a_duplicate_key() {
    let scratch = scratch().await;
    let body = json!({
        "rules": [
            {"key": "Anime/A", "payload": {"prefer": true}},
            {"key": "Anime/A", "payload": {"ignore": true}}
        ]
    });
    let (status, _, answer) = send(
        scratch.router,
        json_request("PUT", "/api/overrides", None, body),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        body_json(&answer)["detail"]
            .as_str()
            .expect("detail")
            .contains("more than once")
    );
}

#[tokio::test]
async fn an_import_rejects_a_rule_the_store_will_not_take() {
    let scratch = scratch().await;
    let body = json!({
        "rules": [{"key": "Anime/A", "payload": {"ignore": true, "keep": true}}]
    });
    let (status, _, _) = send(
        scratch.router.clone(),
        json_request("PUT", "/api/overrides", None, body),
    )
    .await;
    assert_eq!(status, 400);

    let body = json!({
        "rules": [{"key": "Anime/A", "payload": {"files": {"Anime/A/A.mkv": "not-a-key"}}}]
    });
    let (status, _, _) = send(
        scratch.router,
        json_request("PUT", "/api/overrides", None, body),
    )
    .await;
    assert_eq!(status, 400);
}
