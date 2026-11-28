//! Test helpers: synthetic releases and the media host corpus.

use std::fs;
use std::path::{Path, PathBuf};

use bakalibrary_scan::{FolderClass, Release, ReleaseKind, ScannedFile, Scanner, Snapshot};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Association, Options, SidecarLink};
use tempfile::TempDir;
use time::OffsetDateTime;

/// A zero snapshot; association never reads it.
pub fn snapshot() -> Snapshot {
    Snapshot {
        size: 0,
        mtime: OffsetDateTime::UNIX_EPOCH,
        inode: 0,
    }
}

/// One file in a synthetic release.
pub fn file(rel_path: &str, role: FileRole, folder: FolderClass) -> ScannedFile {
    ScannedFile {
        rel_path: rel_path.to_owned(),
        role,
        folder,
        snapshot: snapshot(),
    }
}

/// A folder release holding `files`.
pub fn release(rel_path: &str, files: Vec<ScannedFile>) -> Release {
    Release {
        rel_path: rel_path.to_owned(),
        kind: ReleaseKind::Directory,
        files,
    }
}

/// The options the tests use: Russian full subs first, then English.
pub fn options() -> Options {
    Options {
        default_sub_langs: vec!["rus".to_owned(), "eng".to_owned()],
    }
}

/// No default subtitle preference; names carry no `default` flag.
pub fn plain() -> Options {
    Options::default()
}

/// The link for `sidecar`, or a panic naming what was found instead.
pub fn link<'a>(association: &'a Association, sidecar: &str) -> &'a SidecarLink {
    association
        .links
        .iter()
        .find(|link| link.sidecar == sidecar)
        .unwrap_or_else(|| {
            panic!(
                "no link for {sidecar:?}; links: {:?}, orphans: {:?}",
                association
                    .links
                    .iter()
                    .map(|link| &link.sidecar)
                    .collect::<Vec<_>>(),
                association
                    .orphans
                    .iter()
                    .map(|orphan| &orphan.sidecar)
                    .collect::<Vec<_>>()
            )
        })
}

/// A temporary source root holding media files with real bytes.
pub struct Scratch {
    /// The root folder.
    pub path: PathBuf,
    _dir: TempDir,
}

impl Scratch {
    /// Create an empty root.
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("temporary folder");
        let path = dir.path().to_path_buf();
        Self { path, _dir: dir }
    }

    /// Write `text` to `rel`, creating its parents.
    pub fn write(&self, rel: &str, text: &str) {
        let path = self.path.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent folders");
        }
        fs::write(path, text).expect("test file");
    }
}

/// The media host corpus rebuilt as empty files from the scan crate's fixture.
pub struct Corpus {
    /// The corpus root, holding `Anime`, `Movies` and `Series`.
    pub path: PathBuf,
    _dir: TempDir,
}

impl Corpus {
    /// Rebuild the fixture tree.
    pub fn new() -> Self {
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../scan/tests/fixtures/sample-tree.txt");
        let text = fs::read_to_string(&fixture).expect("corpus fixture");
        let dir = tempfile::tempdir().expect("temporary folder");
        let path = dir.path().to_path_buf();
        for line in text.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut columns = line.split('\t');
            let kind = columns.next().expect("kind column");
            let _size = columns.next().expect("size column");
            let rel = columns.next().expect("path column");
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
        Self { path, _dir: dir }
    }

    /// The source root for one of the corpus roots.
    pub fn root(&self, root: &str) -> PathBuf {
        self.path.join(root)
    }

    /// Scan one release under `root`.
    pub fn release(&self, root: &str, rel: &str) -> Release {
        Scanner::new(self.root(root))
            .scan_release(Path::new(rel))
            .expect("scan corpus release")
    }
}
