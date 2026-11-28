//! Every record survives a write and a read through the entity conversions:
//! text enums, JSON payloads, optional columns, composite keys and instants.

use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    CleanupReason, EventRecord, FileRecord, ManifestEntry, ManifestEntryKind, MatchMethod,
    MatchRecord, MetaRecord, OverrideRecord, ReleaseRecord, ReleaseState, SourceRootRecord,
    TrashItemRecord, TrashState,
};
use bakalibrary_store::test_helpers;
use serde_json::json;
use time::{OffsetDateTime, UtcOffset};

use crate::support::scratch;

fn at(offset_secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_700_000_000 + offset_secs)
        .unwrap()
        .to_offset(UtcOffset::from_hms(3, 0, 0).unwrap())
}

fn source_root() -> SourceRootRecord {
    SourceRootRecord {
        id: 1,
        path: "/data/media/Anime".to_owned(),
        kind_hint: "anime".to_owned(),
    }
}

fn release() -> ReleaseRecord {
    ReleaseRecord {
        id: 10,
        root_id: 1,
        rel_path: "[VCB-Studio] Kaguya-sama S2".to_owned(),
        state: ReleaseState::Matched,
        parsed: json!({
            "titles": ["Kaguya-sama wa Kokurasetai", "Kaguya-sama: Love Is War"],
            "seasonHint": 2,
        }),
        last_scan_at: at(0),
    }
}

fn video() -> FileRecord {
    FileRecord {
        id: 100,
        release_id: 10,
        rel_path: "Kaguya-sama S2 - 01 [BD 1080p].mkv".to_owned(),
        inode: 4242,
        size: 1_500_000_000,
        mtime: at(300),
        role: FileRole::Video,
        parsed: json!({"season": 2, "episode": 1}),
        video_id: None,
        episode_key: Some("2:1".to_owned()),
        sidecar_name: None,
    }
}

fn subtitle() -> FileRecord {
    FileRecord {
        id: 101,
        release_id: 10,
        rel_path: "RUS Subs/Kaguya-sama S2 - 01.rus.ass".to_owned(),
        inode: 4243,
        size: 48_000,
        mtime: at(360),
        role: FileRole::Subtitle,
        parsed: json!({"language": "rus"}),
        video_id: Some(100),
        episode_key: Some("2:1".to_owned()),
        sidecar_name: Some("Kaguya-sama S2 - 01.AniLibria.rus.ass".to_owned()),
    }
}

fn match_record() -> MatchRecord {
    MatchRecord {
        release_id: 10,
        provider: "anilist".to_owned(),
        provider_id: "112820".to_owned(),
        kind: MediaKind::Anime,
        season: Some(2),
        episode_offset: -1,
        score: Some(0.94),
        method: MatchMethod::Auto,
        candidates: json!([
            {"id": 112_820, "title": "Kaguya-sama wa Kokurasetai 2nd Season", "score": 0.94},
            {"id": 101_921, "title": "Kaguya-sama wa Kokurasetai", "score": 0.71},
        ]),
        decided_at: at(600),
    }
}

fn meta_record() -> MetaRecord {
    MetaRecord {
        provider: "tmdb".to_owned(),
        provider_id: "1396".to_owned(),
        kind: MediaKind::Show,
        payload: json!({"name": "Breaking Bad", "original_name": "Breaking Bad"}),
        fetched_at: at(900),
        refresh_after: at(900 + 24 * 3600),
    }
}

fn manifest_entry() -> ManifestEntry {
    ManifestEntry {
        path: "Anime/Kaguya-sama - Love Is War (2019)/Season 02/Kaguya-sama S02E01.mkv".to_owned(),
        entry_kind: ManifestEntryKind::Symlink,
        target_or_hash: Some(
            "/data/media/Anime/[VCB-Studio] Kaguya-sama S2/S2 - 01.mkv".to_owned(),
        ),
        release_id: Some(10),
    }
}

fn override_record() -> OverrideRecord {
    OverrideRecord {
        id: 5,
        key: "Anime/Kaguya-sama S2/*".to_owned(),
        payload: json!({"ref": "anilist:112820", "kind": "anime", "season": 2, "offset": 0}),
        updated_at: at(1200),
    }
}

fn event_record() -> EventRecord {
    EventRecord {
        id: 7,
        at: at(1500),
        kind: "release.matched".to_owned(),
        release_id: Some(10),
        payload: json!({"provider": "anilist", "providerId": "112820"}),
    }
}

fn trash_item() -> TrashItemRecord {
    TrashItemRecord {
        id: 9,
        source_root_id: 1,
        original_rel_path: "Bishounen Tanteidan".to_owned(),
        trash_path: ".bakalibrary-trash/Bishounen Tanteidan".to_owned(),
        size: 12_345_678,
        file_count: 12,
        reason: CleanupReason::SidecarsOnly,
        trashed_at: at(1800),
        purge_after: at(1800 + 30 * 24 * 3600),
        state: TrashState::Trashed,
    }
}

async fn seed_all(store: &bakalibrary_store::Store) {
    test_helpers::seed_source_root(store, &source_root())
        .await
        .unwrap();
    test_helpers::seed_release(store, &release()).await.unwrap();
    test_helpers::seed_file(store, &video()).await.unwrap();
    test_helpers::seed_file(store, &subtitle()).await.unwrap();
    test_helpers::seed_match(store, &match_record())
        .await
        .unwrap();
    test_helpers::seed_meta_record(store, &meta_record())
        .await
        .unwrap();
    test_helpers::seed_manifest_entry(store, &manifest_entry())
        .await
        .unwrap();
    test_helpers::seed_override(store, &override_record())
        .await
        .unwrap();
    test_helpers::seed_event(store, &event_record())
        .await
        .unwrap();
    test_helpers::seed_trash_item(store, &trash_item())
        .await
        .unwrap();
}

#[tokio::test]
async fn every_record_round_trips_through_its_entity() {
    let scratch = scratch().await;
    seed_all(&scratch.store).await;

    assert_eq!(
        test_helpers::load_source_root(&scratch.store, 1)
            .await
            .unwrap(),
        Some(source_root())
    );
    assert_eq!(
        test_helpers::load_release(&scratch.store, 10)
            .await
            .unwrap(),
        Some(release())
    );
    assert_eq!(
        test_helpers::load_file(&scratch.store, 100).await.unwrap(),
        Some(video())
    );
    assert_eq!(
        test_helpers::load_file(&scratch.store, 101).await.unwrap(),
        Some(subtitle())
    );
    assert_eq!(
        test_helpers::load_match(&scratch.store, 10).await.unwrap(),
        Some(match_record())
    );
    assert_eq!(
        test_helpers::load_meta_record(&scratch.store, "tmdb", "1396", MediaKind::Show)
            .await
            .unwrap(),
        Some(meta_record())
    );
    assert_eq!(
        test_helpers::load_manifest_entry(&scratch.store, &manifest_entry().path)
            .await
            .unwrap(),
        Some(manifest_entry())
    );
    assert_eq!(
        test_helpers::load_override(&scratch.store, 5)
            .await
            .unwrap(),
        Some(override_record())
    );
    assert_eq!(
        test_helpers::load_event(&scratch.store, 7).await.unwrap(),
        Some(event_record())
    );
    assert_eq!(
        test_helpers::load_trash_item(&scratch.store, 9)
            .await
            .unwrap(),
        Some(trash_item())
    );
}

#[tokio::test]
async fn optional_columns_stay_null() {
    let scratch = scratch().await;
    seed_all(&scratch.store).await;

    let video = test_helpers::load_file(&scratch.store, 100)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(video.video_id, None, "a video is not a sidecar");
    assert_eq!(video.sidecar_name, None, "a video has no sidecar name");

    let subtitle = test_helpers::load_file(&scratch.store, 101)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(subtitle.video_id, Some(100), "the sidecar's video");

    let folder = ManifestEntry {
        path: "Anime".to_owned(),
        entry_kind: ManifestEntryKind::Dir,
        target_or_hash: None,
        release_id: None,
    };
    test_helpers::seed_manifest_entry(&scratch.store, &folder)
        .await
        .unwrap();
    assert_eq!(
        test_helpers::load_manifest_entry(&scratch.store, "Anime")
            .await
            .unwrap(),
        Some(folder)
    );
}
