//! Temporary trees and the fixture-based corpus.

use std::fs;
use std::path::{Path, PathBuf};

use bakalibrary_scan::{IgnoreGlobs, Scanner, SourceScan};
use tempfile::TempDir;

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

    /// Create a folder at `rel`.
    pub fn folder(&self, rel: &str) -> PathBuf {
        let path = self.path.join(rel);
        fs::create_dir_all(&path).expect("folder");
        path
    }

    /// Scan the whole scratch root with the default globs.
    pub fn scan(&self) -> SourceScan {
        Scanner::new(&self.path).scan().expect("scan scratch root")
    }

    /// Scan with a custom ignore set.
    pub fn scan_with_ignore(&self, ignore: IgnoreGlobs) -> SourceScan {
        Scanner::new(&self.path)
            .with_ignore(ignore)
            .scan()
            .expect("scan scratch root")
    }
}

/// The media host corpus, rebuilt in a temporary folder as empty files.
pub struct Corpus {
    /// The corpus root, holding `Anime`, `Movies` and `Series`.
    pub path: PathBuf,
    /// Number of entries the fixture lists.
    pub entries: usize,
    /// Number of files the fixture lists.
    pub files: usize,
    _dir: TempDir,
}

/// Rebuild the corpus from `tests/fixtures/sample-tree.txt`.
pub fn corpus() -> Corpus {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample-tree.txt");
    let text = fs::read_to_string(&fixture).expect("corpus fixture");
    let dir = tempfile::tempdir().expect("temporary folder");
    let path = dir.path().to_path_buf();
    let mut entries = 0;
    let mut files = 0;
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
            files += 1;
        }
        entries += 1;
    }
    Corpus {
        path,
        entries,
        files,
        _dir: dir,
    }
}

impl Corpus {
    /// Scan one of the three source roots.
    pub fn scan(&self, root: &str) -> SourceScan {
        Scanner::new(self.path.join(root))
            .scan()
            .expect("scan corpus root")
    }

    /// Scan a folder inside the corpus directly.
    pub fn scan_release(&self, root: &str, rel: &str) -> bakalibrary_scan::Release {
        Scanner::new(self.path.join(root))
            .scan_release(Path::new(rel))
            .expect("scan corpus release")
    }
}

/// True when a root-relative path has `extension`, case-insensitively.
pub fn has_extension(rel_path: &str, extension: &str) -> bool {
    Path::new(rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
}
