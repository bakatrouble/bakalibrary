//! Shared harness for the engine pipeline tests.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bakalibrary_engine::Engine;
use bakalibrary_engine::queue::ReleaseKey;
use bakalibrary_store::Store;

use crate::catalog::{Answer, FakeCatalog};
use crate::support::{StubArtwork, config};

/// An engine over the scratch store, answering with `answer`.
pub fn engine(scratch: &crate::support::Scratch, answer: Answer) -> (Engine, Arc<FakeCatalog>) {
    let catalog = Arc::new(FakeCatalog::new(&scratch.store, answer));
    let engine = Engine::new(
        scratch.store.clone(),
        catalog.clone(),
        Arc::new(StubArtwork),
        config(&scratch.output),
    );
    (engine, catalog)
}

/// The stored event kinds, oldest first.
pub async fn update_kinds(store: &Store) -> Vec<String> {
    let mut events = store.events.recent(100).await.unwrap();
    events.reverse();
    events.into_iter().map(|event| event.kind).collect()
}

/// The queue key of a release under root 1.
pub fn key(path: &str) -> ReleaseKey {
    ReleaseKey::new(1, path)
}

/// Every `.mkv` the sync wrote under `root`.
pub fn walk_for_mkv(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|extension| extension == "mkv") {
                found.push(path);
            }
        }
    }
    found
}
