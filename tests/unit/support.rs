//! Temporary trees for the root-crate tests.

use std::fs;
use std::path::{Path, PathBuf};

use bakalibrary_store::{Store, test_helpers};
use tempfile::TempDir;

/// An open store on a database in a temporary folder.
pub struct StoreScratch {
    /// The open store, migrated and ready.
    pub store: Store,
    _dir: TempDir,
}

/// Open a fresh store on a new temporary database file.
pub async fn store() -> StoreScratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let store = test_helpers::connect_db_file(&dir.path().join("bakalibrary.db"))
        .await
        .expect("open scratch store");
    StoreScratch { store, _dir: dir }
}

/// A temporary folder removed when the value drops.
pub struct Scratch {
    /// The folder itself.
    pub path: PathBuf,
    _dir: TempDir,
}

/// A new empty scratch folder.
pub fn scratch() -> Scratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let path = dir.path().to_path_buf();
    Scratch { path, _dir: dir }
}

impl Scratch {
    /// Create an empty file at `rel`, with its parents.
    pub fn touch(&self, rel: &str) -> PathBuf {
        let path = self.path.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent folders");
        }
        fs::File::create(&path).expect("empty file");
        path
    }
}

/// The media host corpus, rebuilt in a temporary folder as empty files.
pub struct Corpus {
    /// The corpus root, holding `Anime`, `Movies` and `Series`.
    pub path: PathBuf,
    _dir: TempDir,
}

/// Rebuild the corpus from the scan crate's path fixture.
pub fn corpus() -> Corpus {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/scan/tests/fixtures/sample-tree.txt");
    let text = fs::read_to_string(&fixture).expect("corpus fixture");
    let dir = tempfile::tempdir().expect("temporary folder");
    let path = dir.path().to_path_buf();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut columns = line.split('\t');
        let kind = columns.next().expect("kind column");
        let size = columns.next().expect("size column");
        size.parse::<u64>().expect("size is a number");
        let rel = columns.next().expect("path column");
        assert!(columns.next().is_none(), "extra column in {line:?}");
        let target = path.join(rel);
        if kind == "d" {
            fs::create_dir_all(&target).expect("corpus folder");
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).expect("corpus parent folder");
            }
            fs::File::create(&target).expect("corpus file");
        }
    }
    Corpus { path, _dir: dir }
}
