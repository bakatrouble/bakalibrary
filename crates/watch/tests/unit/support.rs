//! A temporary source root, a SQLite store and the watcher handles.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bakalibrary_engine::events::Events;
use bakalibrary_engine::queue::{Queue, ReleaseKey};
use bakalibrary_store::records::SourceRootRecord;
use bakalibrary_store::{Store, test_helpers};
use notify::Event;
use tempfile::TempDir;

use bakalibrary_watch::Settings;

/// A scratch source root with store root id 1.
pub struct Scratch {
    /// The source root on disk.
    pub root: PathBuf,
    /// The store, with root 1 seeded.
    pub store: Store,
    /// The shared dirty queue.
    pub queue: Queue,
    /// The event bus.
    pub events: Events,
    _dir: TempDir,
}

impl Scratch {
    /// Create the tree and the store.
    pub async fn new() -> Self {
        let dir = tempfile::tempdir().expect("temporary folder");
        let root = dir.path().join("torrents");
        std::fs::create_dir_all(&root).expect("source root");
        let store = test_helpers::connect_db_file(&dir.path().join("bakalibrary.db"))
            .await
            .expect("open store");
        test_helpers::seed_source_root(
            &store,
            &SourceRootRecord {
                id: 1,
                path: root.display().to_string(),
                kind_hint: "auto".to_owned(),
            },
        )
        .await
        .expect("seed root");
        let events = Events::new(store.clone(), 32);
        Self {
            root,
            store,
            queue: Queue::new(),
            events,
            _dir: dir,
        }
    }

    /// Create a file under the root, with its parents.
    pub fn touch(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parents");
        }
        std::fs::write(&path, b"video").expect("file");
        path
    }

    /// Create an empty folder under the root.
    pub fn folder(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        std::fs::create_dir_all(&path).expect("folder");
        path
    }

    /// The release key for `rel_path` under root 1.
    pub fn key(rel_path: &str) -> ReleaseKey {
        ReleaseKey::new(1, rel_path)
    }

    /// The settings fast enough for a test: short debounce, no timer.
    pub fn settings() -> Settings {
        Settings {
            debounce: Duration::from_millis(120),
            rescan_every: None,
        }
    }
}

/// A notify event over one path.
pub fn event(kind: notify::EventKind, path: &Path) -> Event {
    Event::new(kind).add_path(path.to_path_buf())
}
