//! Records shared by the constraint and lifecycle tests.

use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    EventRecord, FileRecord, ManifestEntry, ManifestEntryKind, MatchMethod, MatchRecord,
    ReleaseRecord, ReleaseState, SourceRootRecord,
};
use bakalibrary_store::{Store, test_helpers};
use serde_json::json;

/// A source root with a unique path per id.
pub fn source_root(id: i64) -> SourceRootRecord {
    SourceRootRecord {
        id,
        path: format!("/data/media/source-{id}"),
        kind_hint: "auto".to_owned(),
    }
}

/// A release under root 1.
pub fn release(id: i64) -> ReleaseRecord {
    ReleaseRecord {
        id,
        root_id: 1,
        rel_path: "Westworld.S01.1080p".to_owned(),
        state: ReleaseState::Matched,
        parsed: json!({"title": "Westworld"}),
        last_scan_at: test_helpers::instant(0),
    }
}

/// A file in release 10, with a distinct relative path per id.
pub fn file(id: i64, role: FileRole, video_id: Option<i64>) -> FileRecord {
    FileRecord {
        id,
        release_id: 10,
        rel_path: format!("Westworld.S01E01.{id}"),
        inode: 9000 + id,
        size: 1000,
        mtime: test_helpers::instant(1),
        role,
        parsed: json!({}),
        video_id,
        episode_key: Some("1:1".to_owned()),
        sidecar_name: None,
    }
}

/// A cached provider record.
pub fn meta_record(kind: MediaKind) -> bakalibrary_store::records::MetaRecord {
    bakalibrary_store::records::MetaRecord {
        provider: "tmdb".to_owned(),
        provider_id: "1396".to_owned(),
        kind,
        payload: json!({"name": "Westworld"}),
        fetched_at: test_helpers::instant(2),
        refresh_after: test_helpers::instant(2 + 24 * 3600),
    }
}

/// Seed root 1 and one release with an arbitrary path.
pub async fn seed_root_and_release(store: &Store, id: i64, rel_path: &str) {
    test_helpers::seed_source_root(store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(
        store,
        &ReleaseRecord {
            id,
            root_id: 1,
            rel_path: rel_path.to_owned(),
            state: ReleaseState::Matched,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .unwrap();
}

/// Seed root 1, release 10, a video with a linked subtitle, a match, one
/// owned output path and one activity entry.
pub async fn matched(store: &Store) {
    test_helpers::seed_source_root(store, &source_root(1))
        .await
        .unwrap();
    test_helpers::seed_release(store, &release(10))
        .await
        .unwrap();
    test_helpers::seed_file(store, &file(100, FileRole::Video, None))
        .await
        .unwrap();
    test_helpers::seed_file(store, &file(101, FileRole::Subtitle, Some(100)))
        .await
        .unwrap();
    test_helpers::seed_match(
        store,
        &MatchRecord {
            release_id: 10,
            provider: "tmdb".to_owned(),
            provider_id: "1396".to_owned(),
            kind: MediaKind::Show,
            season: Some(1),
            episode_offset: 0,
            score: Some(0.97),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: test_helpers::instant(2),
        },
    )
    .await
    .unwrap();
    test_helpers::seed_manifest_entry(
        store,
        &ManifestEntry {
            path: "Shows/Westworld/Season 01/Westworld S01E01.mkv".to_owned(),
            entry_kind: ManifestEntryKind::Symlink,
            target_or_hash: Some("/src/Westworld.S01E01.mkv".to_owned()),
            release_id: Some(10),
        },
    )
    .await
    .unwrap();
    test_helpers::seed_event(
        store,
        &EventRecord {
            id: 70,
            at: test_helpers::instant(3),
            kind: "release.matched".to_owned(),
            release_id: Some(10),
            payload: json!({}),
        },
    )
    .await
    .unwrap();
}
