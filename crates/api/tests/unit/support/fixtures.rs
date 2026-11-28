//! Source files, store rows and provider payloads the route tests seed.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_schema::{FileRole, MediaKind};
use bakalibrary_store::records::{
    FileRecord, MatchMethod, MatchRecord, MetaRecord, ReleaseRecord, ReleaseState,
};
use bakalibrary_store::{Store, test_helpers};
use serde_json::{Value, json};

/// Create an empty source file.
pub fn source_file(root: &Path, rel_path: &str) -> PathBuf {
    let path = root.join(rel_path);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("parent");
    std::fs::write(&path, b"video").expect("file");
    path
}

/// Seed a release under root 1.
pub async fn release(store: &Store, id: i64, rel_path: &str, state: ReleaseState) {
    test_helpers::seed_release(
        store,
        &ReleaseRecord {
            id,
            root_id: 1,
            rel_path: rel_path.to_owned(),
            state,
            parsed: json!({}),
            last_scan_at: test_helpers::instant(0),
        },
    )
    .await
    .expect("seed release");
}

/// Seed an accepted match.
pub async fn matched(
    store: &Store,
    release_id: i64,
    provider: &str,
    provider_id: &str,
    kind: MediaKind,
    method: MatchMethod,
) {
    test_helpers::seed_match(
        store,
        &MatchRecord {
            release_id,
            provider: provider.to_owned(),
            provider_id: provider_id.to_owned(),
            kind,
            season: None,
            episode_offset: 0,
            score: Some(1.0),
            method,
            candidates: json!([]),
            decided_at: test_helpers::instant(1),
        },
    )
    .await
    .expect("seed match");
}

/// Seed one file row.
pub async fn file(
    store: &Store,
    release_id: i64,
    rel_path: &str,
    role: FileRole,
    video_id: Option<i64>,
) {
    static NEXT_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
    test_helpers::seed_file(
        store,
        &FileRecord {
            id: NEXT_ID.fetch_add(1, Ordering::SeqCst),
            release_id,
            rel_path: rel_path.to_owned(),
            inode: 7,
            size: 100,
            mtime: test_helpers::instant(1),
            role,
            parsed: json!({}),
            video_id,
            episode_key: None,
            sidecar_name: None,
        },
    )
    .await
    .expect("seed file");
}

/// A TMDB film payload with no artwork.
pub fn movie_payload() -> Value {
    json!({
        "id": 9362,
        "title": "Tremors",
        "original_title": "Tremors",
        "overview": "Valley residents fight giant worms.",
        "tagline": "",
        "release_date": "1990-01-19",
        "status": "Released",
        "runtime": 96,
        "original_language": "en",
        "vote_average": 6.9,
        "vote_count": 100,
        "genres": ["Action"],
        "imdb_id": "tt0100814",
        "website": "",
        "images": {"posters": [], "backdrops": []}
    })
}

/// Cache one provider payload.
pub async fn cache(store: &Store, provider: &str, id: &str, kind: MediaKind, payload: Value) {
    test_helpers::seed_meta_record(
        store,
        &MetaRecord {
            provider: provider.to_owned(),
            provider_id: id.to_owned(),
            kind,
            payload,
            fetched_at: test_helpers::instant(2),
            refresh_after: test_helpers::instant(2 + 30 * 24 * 3600),
        },
    )
    .await
    .expect("seed meta");
}

/// An AniList candidate for a show.
pub fn anime_candidate() -> Candidate {
    Candidate {
        provider: Provider::Anilist,
        provider_id: "16498".to_owned(),
        kind: MediaKind::Anime,
        format: Format::Tv,
        titles: vec![
            "Shingeki no Kyojin".to_owned(),
            "Attack on Titan".to_owned(),
        ],
        episodes: Some(25),
        year: Some(2013),
        airing: false,
        season: None,
    }
}

/// The event rows of one kind, newest first.
pub async fn events_of(store: &Store, kind: &str) -> Vec<bakalibrary_store::records::EventRecord> {
    store
        .events
        .recent(100)
        .await
        .expect("events")
        .into_iter()
        .filter(|event| event.kind == kind)
        .collect()
}
