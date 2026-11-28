//! Temporary corpus trees and the release list the corpus tests parse.
//!
//! The path list lives with the scan crate, which owns the corpus fixture.
//! This helper rebuilds the empty tree from it and runs the scanner, so the
//! parse tests use exactly the releases and video roles the pipeline will see.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use bakalibrary_scan::{ReleaseKind, Scanner};
use tempfile::TempDir;

/// One release from the corpus, with paths relative to the release folder.
pub struct CorpusRelease {
    /// Release path relative to the corpus root.
    pub rel_path: String,
    /// Folder release or loose video.
    pub kind: ReleaseKind,
    /// Main video names, relative to the release folder.
    pub videos: Vec<String>,
    /// Extra video names, relative to the release folder.
    pub extras: Vec<String>,
}

/// The rebuilt corpus, kept for the whole test process.
pub struct Corpus {
    /// Every release of every root, sorted by root and path.
    pub releases: Vec<CorpusRelease>,
    _dir: TempDir,
}

/// The shared corpus.
pub fn corpus() -> &'static Corpus {
    static CORPUS: LazyLock<Corpus> = LazyLock::new(build);
    &CORPUS
}

fn build() -> Corpus {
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
        columns.next().expect("size column");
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
    let mut releases = Vec::new();
    for root in ["Anime", "Movies", "Series"] {
        let scan = Scanner::new(path.join(root))
            .scan()
            .expect("scan corpus root");
        for release in scan.releases {
            let prefix = format!("{}/", release.rel_path);
            let (mut videos, mut extras) = (Vec::new(), Vec::new());
            for file in &release.files {
                let name = match release.kind {
                    ReleaseKind::Directory => file
                        .rel_path
                        .strip_prefix(&prefix)
                        .unwrap_or(&file.rel_path)
                        .to_owned(),
                    ReleaseKind::Loose => Path::new(&file.rel_path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or(&file.rel_path)
                        .to_owned(),
                };
                match file.role {
                    bakalibrary_schema::FileRole::Video => videos.push(name),
                    bakalibrary_schema::FileRole::Extra => extras.push(name),
                    _ => {}
                }
            }
            videos.sort();
            extras.sort();
            releases.push(CorpusRelease {
                rel_path: format!("{root}/{}", release.rel_path),
                kind: release.kind,
                videos,
                extras,
            });
        }
    }
    Corpus {
        releases,
        _dir: dir,
    }
}

/// A fixture path under `crates/parse/tests/fixtures`.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}
