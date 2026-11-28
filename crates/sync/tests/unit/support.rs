//! A temporary output root, a store on a real SQLite file, and fixed artwork.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use async_trait::async_trait;
use bakalibrary_store::records::{ReleaseRecord, ReleaseState};
use bakalibrary_store::{Store, test_helpers};
use bakalibrary_sync::{ArtworkSource, SyncError};
use tempfile::TempDir;

/// A scratch output root and the store with two releases.
pub struct Scratch {
    /// The output root; it does not exist until an apply creates it.
    pub root: PathBuf,
    /// The store holding the manifest.
    pub store: Store,
    _dir: TempDir,
}

/// Open a fresh root and store, with releases 10 and 11 under one source root.
pub async fn scratch() -> Scratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let root = dir.path().join("library");
    let store = test_helpers::connect_db_file(&dir.path().join("bakalibrary.db"))
        .await
        .expect("open scratch store");
    let source = bakalibrary_store::records::SourceRootRecord {
        id: 1,
        path: dir.path().join("torrents").display().to_string(),
        kind_hint: "auto".to_owned(),
    };
    test_helpers::seed_source_root(&store, &source)
        .await
        .expect("seed source root");
    for (id, rel_path) in [(10, "Anime/Frieren"), (11, "Anime/Kaguya-sama")] {
        test_helpers::seed_release(
            &store,
            &ReleaseRecord {
                id,
                root_id: 1,
                rel_path: rel_path.to_owned(),
                state: ReleaseState::Matched,
                parsed: serde_json::json!({}),
                last_scan_at: test_helpers::instant(0),
            },
        )
        .await
        .expect("seed release");
    }
    Scratch {
        root,
        store,
        _dir: dir,
    }
}

/// The release ids a run may remove.
pub fn planned(ids: &[i64]) -> BTreeSet<i64> {
    ids.iter().copied().collect()
}

/// Fixed image bytes per URL.
pub struct Artwork(pub BTreeMap<String, Vec<u8>>);

impl Artwork {
    /// A source with one image.
    pub fn one(url: &str, bytes: &[u8]) -> Self {
        Self(BTreeMap::from([(url.to_owned(), bytes.to_vec())]))
    }

    /// A source with no images: any fetch fails.
    pub fn empty() -> Self {
        Self(BTreeMap::new())
    }
}

#[async_trait]
impl ArtworkSource for Artwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SyncError> {
        self.0.get(url).cloned().ok_or_else(|| SyncError::Artwork {
            url: url.to_owned(),
            reason: "no fixture for this URL".to_owned(),
        })
    }
}
