//! Wire timestamps are RFC 3339, the format the web client parses.

use bakalibrary_api::wire::{
    CleanupFileView, CleanupRowView, EventView, FileView, MatchView, OverrideView, ReleaseSummary,
    StatsView, TrashItemView,
};
use serde_json::json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const AT: &str = "2026-11-28T21:44:03.331953503Z";

fn at() -> OffsetDateTime {
    OffsetDateTime::parse(AT, &Rfc3339).expect("the fixture is RFC 3339")
}

fn assert_rfc3339(value: &serde_json::Value) {
    let text = value.as_str().expect("a timestamp string");
    assert!(!text.contains(' '), "{text:?} is not RFC 3339");
    assert_eq!(
        OffsetDateTime::parse(text, &Rfc3339).expect("RFC 3339"),
        at()
    );
}

#[test]
fn every_wire_timestamp_serializes_as_rfc3339() {
    let event = serde_json::to_value(EventView {
        id: 1,
        at: at(),
        kind: "release.matched".to_owned(),
        release_id: Some(1),
        payload: json!({}),
    })
    .expect("event");
    assert_rfc3339(&event["at"]);

    let release = serde_json::to_value(ReleaseSummary {
        id: 1,
        root_id: 1,
        rel_path: "Anime/Show".to_owned(),
        state: "matched".to_owned(),
        parsed: json!({}),
        last_scan_at: at(),
        matched: None,
    })
    .expect("release");
    assert_rfc3339(&release["last_scan_at"]);

    let file = serde_json::to_value(FileView {
        id: 1,
        rel_path: "Anime/Show/Show - 01.mkv".to_owned(),
        role: "video".to_owned(),
        inode: 1,
        size: 10,
        mtime: at(),
        parsed: json!({}),
        video_id: None,
        episode_key: None,
        sidecar_name: None,
    })
    .expect("file");
    assert_rfc3339(&file["mtime"]);

    let matched = serde_json::to_value(MatchView {
        release_id: 1,
        provider: "anilist".to_owned(),
        provider_id: "1".to_owned(),
        kind: "anime".to_owned(),
        season: Some(1),
        episode_offset: 0,
        score: Some(1.0),
        method: "auto".to_owned(),
        candidates: json!([]),
        decided_at: at(),
    })
    .expect("match");
    assert_rfc3339(&matched["decided_at"]);

    let rule = serde_json::to_value(OverrideView {
        key: "Anime/Show".to_owned(),
        payload: json!({}),
        updated_at: at(),
    })
    .expect("override");
    assert_rfc3339(&rule["updated_at"]);

    let stats = serde_json::to_value(StatsView {
        states: Vec::new(),
        releases: 0,
        files: 0,
        queue_depth: 0,
        last_scan_at: Some(at()),
        store_healthy: true,
        budgets: Vec::new(),
        recent_events: Vec::new(),
        last_rescan: None,
        last_sync: None,
    })
    .expect("stats");
    assert_rfc3339(&stats["last_scan_at"]);
}

#[test]
fn the_cleanup_timestamps_serialize_as_rfc3339() {
    let file_view = CleanupFileView {
        rel_path: "Anime/Show/Episode.srt".to_owned(),
        role: "subtitle".to_owned(),
        size: 10,
        mtime: at(),
    };
    let cleanup = serde_json::to_value(CleanupRowView {
        root_id: 1,
        root: "/torrents/Anime".to_owned(),
        rel_path: "Show".to_owned(),
        kind: "folder".to_owned(),
        reason: "sidecars_only".to_owned(),
        selectable: true,
        size: 10,
        file_count: 1,
        roles: [("subtitle".to_owned(), 1)].into_iter().collect(),
        last_changed: at(),
        fingerprint: "blake3:abc".to_owned(),
        files: vec![file_view],
    })
    .expect("cleanup row");
    assert_rfc3339(&cleanup["last_changed"]);
    assert_rfc3339(&cleanup["files"][0]["mtime"]);

    let trash = serde_json::to_value(TrashItemView {
        id: 1,
        root_id: 1,
        original_rel_path: "Show".to_owned(),
        size: 10,
        file_count: 1,
        reason: "sidecars_only".to_owned(),
        trashed_at: at(),
        purge_after: at(),
        state: "trashed".to_owned(),
    })
    .expect("trash item");
    assert_rfc3339(&trash["trashed_at"]);
    assert_rfc3339(&trash["purge_after"]);
}
