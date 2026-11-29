//! The REST routes over a real scratch store and engine.

use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{MatchMethod, ReleaseState};
use serde_json::json;

use crate::support::{
    Answers, Scratch, actor_request, body_json, cache, events_of, file, get, json_request, matched,
    movie_payload, release, scratch, scratch_with, send, source_file,
};

#[tokio::test]
async fn releases_list_and_detail_show_match_and_files() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "16498",
        MediaKind::Anime,
        MatchMethod::Auto,
    )
    .await;
    file(
        &scratch.store,
        10,
        "Anime/Show/Show - 01.mkv",
        bakalibrary_schema::FileRole::Video,
        None,
    )
    .await;

    let (status, _, body) = send(scratch.router.clone(), get("/api/releases")).await;
    assert_eq!(status, 200);
    let list = body_json(&body);
    assert_eq!(list.as_array().expect("array").len(), 1);
    assert_eq!(list[0]["rel_path"], "Anime/Show");
    assert_eq!(list[0]["state"], "matched");
    assert_eq!(list[0]["match"]["kind"], "anime");

    let (status, _, body) = send(scratch.router, get("/api/releases/10")).await;
    assert_eq!(status, 200);
    let detail = body_json(&body);
    assert_eq!(detail["release"]["id"], 10);
    assert_eq!(detail["files"].as_array().expect("files").len(), 1);
    assert_eq!(detail["files"][0]["role"], "video");
    assert!(detail["overrides"].is_null() || detail.get("overrides").is_none());
}

#[tokio::test]
async fn the_release_list_filters_by_state_and_kind() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Review).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "1",
        MediaKind::Anime,
        MatchMethod::Review,
    )
    .await;
    release(&scratch.store, 11, "Movies/Film", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        11,
        "tmdb",
        "2",
        MediaKind::Movie,
        MatchMethod::Auto,
    )
    .await;

    let (_, _, body) = send(scratch.router.clone(), get("/api/releases?kind=movie")).await;
    let list = body_json(&body);
    assert_eq!(list.as_array().expect("array").len(), 1);
    assert_eq!(list[0]["id"], 11);

    let (_, _, body) = send(scratch.router.clone(), get("/api/releases?state=review")).await;
    let list = body_json(&body);
    assert_eq!(list.as_array().expect("array").len(), 1);
    assert_eq!(list[0]["id"], 10);

    let (status, _, _) = send(scratch.router, get("/api/releases?state=bogus")).await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn sources_list_the_configured_roots() {
    let scratch = scratch().await;
    let torrents = scratch.torrents.display().to_string();

    let (status, _, body) = send(scratch.router, get("/api/sources")).await;
    assert_eq!(status, 200);
    let roots = body_json(&body);
    let roots = roots.as_array().expect("roots");
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["id"], 1);
    assert_eq!(roots[0]["kind_hint"], "anime");
    assert_eq!(roots[0]["path"].as_str().expect("path"), torrents);
}

#[tokio::test]
async fn the_review_queue_keeps_suggestions() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/A", ReleaseState::Review).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "1",
        MediaKind::Anime,
        MatchMethod::Review,
    )
    .await;
    release(&scratch.store, 11, "Anime/B", ReleaseState::Review).await;

    let (status, _, body) = send(scratch.router, get("/api/review")).await;
    assert_eq!(status, 200);
    let queue = body_json(&body);
    let items = queue["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    assert!(items[0]["suggestion"].is_object());
    assert!(items[1].get("suggestion").is_none());
}

#[tokio::test]
async fn pinning_a_release_records_the_actor() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)", ReleaseState::Review).await;

    let (status, _, body) = send(
        scratch.router,
        json_request(
            "POST",
            "/api/releases/10/match",
            Some("alice"),
            json!({"ref": "tmdb-movie:9362", "season": 1, "offset": 2}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    let detail = body_json(&body);
    assert_eq!(detail["release"]["state"], "matched");
    let stored = scratch.store.matches.get(10).await.expect("match");
    assert!(stored.is_some(), "the pin wrote no match row");
    assert_eq!(detail["release"]["match"]["provider_id"], "9362");
    assert_eq!(detail["release"]["match"]["method"], "override");
    assert_eq!(detail["release"]["match"]["season"], 1);
    assert_eq!(detail["release"]["match"]["episode_offset"], 2);

    let rule = scratch
        .store
        .overrides
        .get("Tremors (1990)")
        .await
        .expect("rule")
        .expect("stored");
    assert_eq!(rule.payload["ref"], "tmdb-movie:9362");
    let events = events_of(&scratch.store, "release.matched").await;
    assert_eq!(events[0].payload["actor"], "alice");
}

#[tokio::test]
async fn a_pin_with_a_disagreeing_kind_is_refused() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)", ReleaseState::Review).await;
    let (status, _, body) = send(
        scratch.router,
        json_request(
            "POST",
            "/api/releases/10/match",
            None,
            json!({"ref": "tmdb-movie:9362", "kind": "anime"}),
        ),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body_json(&body)["error"], "invalid_request");
}

#[tokio::test]
async fn an_override_marks_the_release_ignored() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;

    let (status, _, body) = send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/10/overrides",
            Some("bob"),
            json!({"ignore": true}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["payload"]["ignore"], true);
    assert_eq!(
        scratch
            .store
            .releases
            .get(10)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Ignored
    );
    let events = events_of(&scratch.store, "override.written").await;
    assert_eq!(events[0].payload["actor"], "bob");
    assert_eq!(events[0].payload["payload"]["ignore"], true);
}

#[tokio::test]
async fn an_invalid_override_payload_is_a_bad_request() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Tremors (1990)", ReleaseState::Review).await;
    for body in [
        json!({}),
        json!({"ignore": true, "keep": true}),
        json!({"ref": "tmdb-movie:9362", "kind": "anime"}),
    ] {
        let (status, _, problem) = send(
            scratch.router.clone(),
            json_request("PUT", "/api/releases/10/overrides", None, body.clone()),
        )
        .await;
        assert_eq!(status, 400, "{body}");
        assert_eq!(body_json(&problem)["error"], "invalid_request", "{body}");
    }
    assert!(
        scratch
            .store
            .overrides
            .get("Tremors (1990)")
            .await
            .expect("rule")
            .is_none()
    );
}

#[tokio::test]
async fn a_rescan_runs_the_pipeline_and_records_the_actor() {
    let scratch = scratch_with(
        Answers {
            anilist: vec![crate::support::anime_candidate()],
            ..Answers::default()
        },
        Ok(bakalibrary_api::FetchedImage {
            bytes: b"\x89PNG\r\n\x1a\nimage".to_vec(),
            content_type: Some("image/png".to_owned()),
        }),
    )
    .await;
    source_file(
        &scratch.torrents,
        "Attack on Titan/Attack on Titan - 01.mkv",
    );
    release(&scratch.store, 10, "Attack on Titan", ReleaseState::Pending).await;

    let (status, _, body) = send(
        scratch.router,
        json_request("POST", "/api/releases/10/rescan", Some("carol"), json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let report = body_json(&body);
    assert_eq!(report["releases"][0]["state"], "matched");
    assert_eq!(report["releases"][0]["files"], 1);
    let events = events_of(&scratch.store, "release.rescan").await;
    assert_eq!(events[0].payload["actor"], "carol");
    let queries = scratch
        .catalog
        .queries
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert!(queries.iter().any(|query| query.contains("Attack")));
}

#[tokio::test]
async fn a_rematch_clears_the_stored_match_and_records_the_actor() {
    let scratch = scratch_with(
        Answers {
            anilist: vec![crate::support::anime_candidate()],
            ..Answers::default()
        },
        Ok(bakalibrary_api::FetchedImage {
            bytes: b"\x89PNG\r\n\x1a\nimage".to_vec(),
            content_type: Some("image/png".to_owned()),
        }),
    )
    .await;
    source_file(
        &scratch.torrents,
        "Attack on Titan/Attack on Titan - 01.mkv",
    );
    release(&scratch.store, 10, "Attack on Titan", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "999",
        MediaKind::Anime,
        MatchMethod::Auto,
    )
    .await;

    let (status, _, body) = send(
        scratch.router.clone(),
        json_request(
            "POST",
            "/api/releases/rematch",
            Some("carol"),
            json!({"ids": [10]}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    let report = body_json(&body);
    assert_eq!(report["releases"][0]["release_id"], 10);
    assert_eq!(report["releases"][0]["state"], "matched");
    let events = events_of(&scratch.store, "release.rematch").await;
    assert_eq!(events[0].payload["actor"], "carol");
    let row = scratch
        .store
        .matches
        .get(10)
        .await
        .expect("read")
        .expect("row");
    assert_eq!(row.provider_id, "16498", "the search answer replaces 999");
}

#[tokio::test]
async fn a_rematch_with_an_unknown_id_is_refused_and_changes_nothing() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Attack on Titan", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "999",
        MediaKind::Anime,
        MatchMethod::Auto,
    )
    .await;

    let (status, _, body) = send(
        scratch.router.clone(),
        json_request(
            "POST",
            "/api/releases/rematch",
            Some("carol"),
            json!({"ids": [10, 77]}),
        ),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body_json(&body)["error"], "not_found");
    let row = scratch
        .store
        .matches
        .get(10)
        .await
        .expect("read")
        .expect("row");
    assert_eq!(row.provider_id, "999");
}

#[tokio::test]
async fn manual_search_returns_provider_hits() {
    let scratch = scratch_with(
        Answers {
            anilist: vec![crate::support::anime_candidate()],
            ..Answers::default()
        },
        Ok(bakalibrary_api::FetchedImage {
            bytes: b"\x89PNG\r\n\x1a\nimage".to_vec(),
            content_type: Some("image/png".to_owned()),
        }),
    )
    .await;
    let (status, _, body) = send(
        scratch.router,
        get("/api/search/anilist?q=Attack%20on%20Titan"),
    )
    .await;
    assert_eq!(status, 200);
    let search = body_json(&body);
    assert_eq!(search["hits"][0]["reference"], "anilist:16498");
    assert_eq!(search["provider"], "anilist");
}

#[tokio::test]
async fn a_plan_previews_and_apply_writes() {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990)/Tremors (1990).mkv");
    release(&scratch.store, 10, "Tremors (1990)", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        10,
        "tmdb",
        "9362",
        MediaKind::Movie,
        MatchMethod::Auto,
    )
    .await;
    cache(
        &scratch.store,
        "tmdb",
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;

    let (status, _, body) = send(scratch.router.clone(), get("/api/plan")).await;
    assert_eq!(status, 200);
    let plan = body_json(&body);
    assert_eq!(plan["summary"]["releases"], 1);
    assert!(
        plan["operations"]
            .as_array()
            .expect("operations")
            .iter()
            .any(|operation| operation["path"]
                .as_str()
                .is_some_and(|path| path.ends_with("Tremors (1990).mkv")))
    );

    let (status, _, body) = send(
        scratch.router,
        json_request("POST", "/api/apply", Some("dave"), json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let applied = body_json(&body);
    assert!(applied["sync"]["written"].as_u64().expect("written") >= 3);
    assert!(
        !scratch
            .store
            .manifest
            .list()
            .await
            .expect("manifest")
            .is_empty()
    );
    let events = events_of(&scratch.store, "sync.applied").await;
    assert_eq!(events[0].payload["actor"], "dave");
}

#[tokio::test]
async fn problems_list_orphan_sidecars() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;
    file(
        &scratch.store,
        10,
        "Anime/Show/Show - 01.mkv",
        bakalibrary_schema::FileRole::Video,
        None,
    )
    .await;
    file(
        &scratch.store,
        10,
        "Anime/Show/RUS Subs/Show - 01.ass",
        bakalibrary_schema::FileRole::Subtitle,
        None,
    )
    .await;

    let (status, _, body) = send(scratch.router, get("/api/problems")).await;
    assert_eq!(status, 200);
    let problems = body_json(&body);
    assert_eq!(problems["orphans"].as_array().expect("orphans").len(), 1);
    assert_eq!(problems["orphans"][0]["release"], "Anime/Show");
}

#[tokio::test]
async fn stats_and_config_answer() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;
    release(&scratch.store, 11, "Anime/Other", ReleaseState::Review).await;

    let (status, _, body) = send(scratch.router.clone(), get("/api/stats")).await;
    assert_eq!(status, 200);
    let dashboard = body_json(&body);
    assert_eq!(dashboard["releases"], 2);
    assert_eq!(dashboard["budgets"][0]["limit_per_minute"], 30);
    assert!(dashboard["store_healthy"].as_bool().expect("healthy"));
    let scanned = dashboard["last_scan_at"].as_str().expect("timestamp");
    assert!(!scanned.contains(' '), "{scanned:?} is not RFC 3339");

    let (status, _, body) = send(scratch.router, get("/api/config")).await;
    assert_eq!(status, 200);
    assert_eq!(
        body_json(&body)["web"]["user_header"],
        "x-auth-request-user"
    );
}

#[tokio::test]
async fn an_unknown_api_path_is_a_json_404() {
    let scratch = scratch().await;
    let (status, headers, body) = send(scratch.router, get("/api/nope")).await;
    assert_eq!(status, 404);
    assert_eq!(
        headers.get("content-type").expect("content type"),
        "application/problem+json"
    );
    assert_eq!(body_json(&body)["error"], "not_found");
}

#[tokio::test]
async fn a_prefer_only_override_keeps_the_release_matched() {
    let scratch = scratch().await;
    release(
        &scratch.store,
        11,
        "Tremors (1990) WEB",
        ReleaseState::Matched,
    )
    .await;
    matched(
        &scratch.store,
        11,
        "tmdb",
        "9362",
        MediaKind::Movie,
        MatchMethod::Auto,
    )
    .await;

    let (status, _, body) = send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/11/overrides",
            Some("alice"),
            json!({"prefer": true}),
        ),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["payload"]["prefer"], true);
    assert_eq!(
        scratch
            .store
            .releases
            .get(11)
            .await
            .expect("release")
            .expect("row")
            .state,
        ReleaseState::Matched
    );
}

/// Two releases of the same film, so `/api/problems` lists one a duplicate
/// of the other. Shared by the switch-in tests below.
async fn tremors_duplicate() -> Scratch {
    let scratch = scratch().await;
    source_file(&scratch.torrents, "Tremors (1990) BDRip/Tremors (1990).mkv");
    source_file(&scratch.torrents, "Tremors (1990) WEB/Tremors (1990).mkv");
    release(
        &scratch.store,
        10,
        "Tremors (1990) BDRip",
        ReleaseState::Matched,
    )
    .await;
    release(
        &scratch.store,
        11,
        "Tremors (1990) WEB",
        ReleaseState::Matched,
    )
    .await;
    matched(
        &scratch.store,
        10,
        "tmdb",
        "9362",
        MediaKind::Movie,
        MatchMethod::Auto,
    )
    .await;
    matched(
        &scratch.store,
        11,
        "tmdb",
        "9362",
        MediaKind::Movie,
        MatchMethod::Auto,
    )
    .await;
    cache(
        &scratch.store,
        "tmdb",
        "movie/9362",
        MediaKind::Movie,
        movie_payload(),
    )
    .await;
    scratch
}

#[tokio::test]
async fn switching_a_duplicate_in_flips_the_problems_report() {
    let scratch = tremors_duplicate().await;

    let (status, _, body) = send(scratch.router.clone(), get("/api/problems")).await;
    assert_eq!(status, 200);
    let before = body_json(&body);
    let duplicates = before["duplicates"].as_array().expect("duplicates");
    assert_eq!(duplicates.len(), 1);
    assert_eq!(duplicates[0]["winner"], "Tremors (1990) BDRip");
    assert_eq!(duplicates[0]["duplicate"], "Tremors (1990) WEB");

    // The Problems page's switch-in: the release carries no rule, so this is
    // the smallest possible prefer write.
    let (status, _, _) = send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/11/overrides",
            Some("alice"),
            json!({"prefer": true}),
        ),
    )
    .await;
    assert_eq!(status, 200);

    let (status, _, body) = send(scratch.router.clone(), get("/api/problems")).await;
    assert_eq!(status, 200);
    let after = body_json(&body);
    let duplicates = after["duplicates"].as_array().expect("duplicates");
    assert_eq!(duplicates.len(), 1);
    assert_eq!(duplicates[0]["winner"], "Tremors (1990) WEB");
    assert_eq!(duplicates[0]["duplicate"], "Tremors (1990) BDRip");
}

/// Regression: the first switch above left release 11 with a rule that sets
/// nothing but `prefer`. Switching back used to leave it there, so release
/// 10's own `prefer: true` tied with it and the ranking fell back to the
/// source order underneath the flag, leaving BDRip the winner no matter which
/// release a person asked for. The fixed web UI call
/// (`web/src/api/actions.ts::switchInRelease`) clears a winner's `prefer`
/// first, and removes the rule outright with `DELETE` when `prefer` was its
/// only field, since the store rejects a rule that would be left empty.
#[tokio::test]
async fn switching_a_duplicate_in_repeatedly_keeps_following_the_switch() {
    let scratch = tremors_duplicate().await;
    send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/11/overrides",
            Some("alice"),
            json!({"prefer": true}),
        ),
    )
    .await;

    // Switch back to BDRip: clear release 11's now-empty rule, then prefer 10.
    let (status, _, body) = send(
        scratch.router.clone(),
        actor_request("DELETE", "/api/releases/11/overrides", Some("alice")),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["removed"], true);
    let (status, _, _) = send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/10/overrides",
            Some("alice"),
            json!({"prefer": true}),
        ),
    )
    .await;
    assert_eq!(status, 200);

    let (status, _, body) = send(scratch.router.clone(), get("/api/problems")).await;
    assert_eq!(status, 200);
    let switched_back = body_json(&body);
    let duplicates = switched_back["duplicates"].as_array().expect("duplicates");
    assert_eq!(duplicates[0]["winner"], "Tremors (1990) BDRip");
    assert_eq!(duplicates[0]["duplicate"], "Tremors (1990) WEB");

    // Switch to WEB a second time: without clearing release 10 first, both
    // releases would carry `prefer: true` and BDRip would win on source
    // order, not WEB. This is the exact repeated-switch bug.
    let (status, _, body) = send(
        scratch.router.clone(),
        actor_request("DELETE", "/api/releases/10/overrides", Some("alice")),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["removed"], true);
    let (status, _, _) = send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/11/overrides",
            Some("alice"),
            json!({"prefer": true}),
        ),
    )
    .await;
    assert_eq!(status, 200);

    let (status, _, body) = send(scratch.router, get("/api/problems")).await;
    assert_eq!(status, 200);
    let switched_again = body_json(&body);
    let duplicates = switched_again["duplicates"].as_array().expect("duplicates");
    assert_eq!(duplicates[0]["winner"], "Tremors (1990) WEB");
    assert_eq!(duplicates[0]["duplicate"], "Tremors (1990) BDRip");
}

/// Deleting a rule that sets more than `prefer`/`keep` must still let the
/// next pass reconsider the release, same as writing a non-reference rule.
#[tokio::test]
async fn clearing_a_pinned_override_returns_the_release_to_pending() {
    let scratch = scratch().await;
    release(&scratch.store, 10, "Anime/Show", ReleaseState::Matched).await;
    matched(
        &scratch.store,
        10,
        "anilist",
        "16498",
        MediaKind::Anime,
        MatchMethod::Override,
    )
    .await;
    send(
        scratch.router.clone(),
        json_request(
            "PUT",
            "/api/releases/10/overrides",
            Some("alice"),
            json!({"ref": "anilist:16498"}),
        ),
    )
    .await;

    let (status, _, body) = send(
        scratch.router.clone(),
        actor_request("DELETE", "/api/releases/10/overrides", Some("alice")),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["removed"], true);

    let (status, _, body) = send(scratch.router.clone(), get("/api/releases/10")).await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["release"]["state"], "pending");

    let (status, _, body) = send(
        scratch.router,
        actor_request("DELETE", "/api/releases/10/overrides", Some("alice")),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body_json(&body)["removed"], false);
}
