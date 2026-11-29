//! A temp source tree, a store on SQLite, and payloads shaped like the
//! provider responses the matcher caches.

use std::path::{Path, PathBuf};

use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::{
    MatchMethod, MatchRecord, MetaRecord, ReleaseRecord, ReleaseState, SourceRootRecord,
};
use bakalibrary_store::{Store, test_helpers};
use serde_json::{Value, json};
use tempfile::TempDir;

/// A scratch source tree and store.
pub struct Scratch {
    /// Where the source roots live.
    pub torrents: PathBuf,
    /// Where the sync stage writes the library.
    pub output: PathBuf,
    /// The store with the roots, releases and matches.
    pub store: Store,
    _dir: TempDir,
}

/// An empty scratch store with source root 1 at `<dir>/torrents`.
pub async fn scratch() -> Scratch {
    scratch_with_hint("auto").await
}

/// A scratch store whose source root has this kind hint (`anime` or `auto`).
pub async fn scratch_with_hint(kind_hint: &str) -> Scratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let torrents = dir.path().join("torrents");
    let output = dir.path().join("library");
    std::fs::create_dir_all(&torrents).expect("source root");
    std::fs::create_dir_all(&output).expect("output root");
    let store = test_helpers::connect_db_file(&dir.path().join("bakalibrary.db"))
        .await
        .expect("open scratch store");
    test_helpers::seed_source_root(
        &store,
        &SourceRootRecord {
            id: 1,
            path: torrents.display().to_string(),
            kind_hint: kind_hint.to_owned(),
        },
    )
    .await
    .expect("seed source root");
    Scratch {
        torrents,
        output,
        store,
        _dir: dir,
    }
}

/// Create an empty source file and return its absolute path.
pub fn source_file(root: &Path, rel_path: &str) -> PathBuf {
    let path = root.join(rel_path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"video").unwrap();
    path
}

/// Register one source root at `path` with the given id.
pub async fn root(store: &Store, id: i64, path: &Path) {
    test_helpers::seed_source_root(
        store,
        &SourceRootRecord {
            id,
            path: path.display().to_string(),
            kind_hint: "auto".to_owned(),
        },
    )
    .await
    .expect("seed source root");
}

/// Seed a matched release under root 1.
pub async fn release(store: &Store, id: i64, rel_path: &str) {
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

/// Seed the accepted match of a release.
pub async fn matched(
    store: &Store,
    release_id: i64,
    provider: &str,
    provider_id: &str,
    kind: MediaKind,
) {
    matched_in_season(store, release_id, provider, provider_id, kind, None).await;
}

/// Seed the accepted match of a release with a resolved library season.
pub async fn matched_in_season(
    store: &Store,
    release_id: i64,
    provider: &str,
    provider_id: &str,
    kind: MediaKind,
    season: Option<i32>,
) {
    test_helpers::seed_match(
        store,
        &MatchRecord {
            release_id,
            provider: provider.to_owned(),
            provider_id: provider_id.to_owned(),
            kind,
            season,
            episode_offset: 0,
            score: Some(1.0),
            method: MatchMethod::Auto,
            candidates: json!([]),
            decided_at: test_helpers::instant(1),
        },
    )
    .await
    .unwrap();
}

/// Seed one cached provider payload.
pub async fn cache(
    store: &Store,
    provider: &str,
    provider_id: &str,
    kind: MediaKind,
    payload: Value,
) {
    // The store's own upsert, as the providers write it: a second warm of the
    // same entry replaces the row instead of violating the key.
    store
        .meta
        .put(&MetaRecord {
            provider: provider.to_owned(),
            provider_id: provider_id.to_owned(),
            kind,
            payload,
            fetched_at: test_helpers::instant(2),
            refresh_after: test_helpers::instant(2 + 30 * 24 * 3600),
        })
        .await
        .unwrap();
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

/// A TMDB show payload for Westworld (2016) with one season.
pub fn show_payload() -> Value {
    json!({
        "id": 1396,
        "name": "Westworld",
        "original_name": "Westworld",
        "overview": "Hosts wake up.",
        "tagline": "",
        "first_air_date": "2016-10-02",
        "last_air_date": "2016-12-04",
        "status": "Ended",
        "in_production": false,
        "number_of_seasons": 1,
        "number_of_episodes": 2,
        "original_language": "en",
        "vote_average": 8.1,
        "vote_count": 100,
        "genres": ["Drama"],
        "imdb_id": "tt0475784",
        "tvdb_id": 295_311,
        "website": "",
        "seasons": [{
            "season_number": 1,
            "name": "Season 1",
            "episode_count": 2,
            "overview": "",
            "air_date": "2016-10-02",
            "poster": null
        }],
        "images": {"posters": [], "backdrops": []}
    })
}

/// A TMDB season payload with two episodes.
pub fn season_payload() -> Value {
    json!({
        "id": 1,
        "season_number": 1,
        "name": "Season 1",
        "overview": "",
        "air_date": "2016-10-02",
        "images": {"posters": [], "backdrops": []},
        "episodes": [
            {
                "id": 11, "name": "The Original", "overview": "", "episode_number": 1,
                "season_number": 1, "runtime": 60, "still": null, "air_date": "2016-10-02",
                "vote_average": 8.0, "vote_count": 10
            },
            {
                "id": 12, "name": "Chestnut", "overview": "", "episode_number": 2,
                "season_number": 1, "runtime": 60, "still": null, "air_date": "2016-10-09",
                "vote_average": 8.0, "vote_count": 10
            }
        ]
    })
}

/// The cached AniList entry fixture.
pub fn anilist_payload() -> Value {
    serde_json::from_str(include_str!("../fixtures/anilist-media.json"))
        .expect("the AniList fixture is valid JSON")
}

/// The provider name of the TMDB cache.
pub const TMDB: &str = "tmdb";

/// The provider name of the AniList cache.
pub const ANILIST: &str = "anilist";

/// An artwork source with no images: a payload in these tests has none.
pub struct NoArtwork;

#[async_trait::async_trait]
impl bakalibrary_sync::ArtworkSource for NoArtwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, bakalibrary_sync::SyncError> {
        Err(bakalibrary_sync::SyncError::Artwork {
            url: url.to_owned(),
            reason: "these tests have no artwork".to_owned(),
        })
    }
}

/// The pipeline settings these tests run with.
pub fn config(output: &Path) -> bakalibrary_engine::PipelineConfig {
    bakalibrary_engine::PipelineConfig {
        output: output.to_path_buf(),
        settle: time::Duration::seconds(60),
        thresholds: bakalibrary_matcher::Thresholds::default(),
        naming: bakalibrary_layout::Naming::default(),
        release_rank: ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"]
            .map(str::to_owned)
            .to_vec(),
        default_sub_langs: ["rus", "eng"].map(str::to_owned).to_vec(),
        fonts_only_referenced: false,
        crosswalk: None,
    }
}

/// An artwork source that answers every URL with the same few bytes.
pub struct StubArtwork;

#[async_trait::async_trait]
impl bakalibrary_sync::ArtworkSource for StubArtwork {
    async fn fetch(&self, _url: &str) -> Result<Vec<u8>, bakalibrary_sync::SyncError> {
        Ok(b"image".to_vec())
    }
}
