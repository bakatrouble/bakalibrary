use std::path::PathBuf;

use bakalibrary_store::{Store, test_helpers};
use tempfile::TempDir;

/// A store on a real SQLite file in a temporary folder. The temporary folder
/// is removed when the value drops.
pub struct Scratch {
    /// The database file, for existence checks.
    pub db_file: PathBuf,
    /// The open store.
    pub store: Store,
    // Keeps the temporary folder alive for the whole test.
    _dir: TempDir,
}

/// Open a fresh store on a new temporary database file.
pub async fn scratch() -> Scratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let db_file = dir.path().join("bakalibrary.db");
    let store = test_helpers::connect_db_file(&db_file)
        .await
        .expect("open scratch store");
    Scratch {
        db_file,
        store,
        _dir: dir,
    }
}
