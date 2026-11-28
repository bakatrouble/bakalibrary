//! A real source tree for the font-folder tests.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use bakalibrary_layout::ReleaseFiles;
use bakalibrary_scan::{FolderClass, Release, ReleaseKind, ScannedFile, Snapshot};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::Association;
use tempfile::TempDir;
use time::OffsetDateTime;

pub const CENTURY: &[u8] = include_bytes!("../../fixtures/fonts/CenturyGothic-Regular.ttf");
pub const LUCIDA: &[u8] = include_bytes!("../../fixtures/fonts/LucidaSans-Bold.ttf");
pub const COLLECTION: &[u8] = include_bytes!("../../fixtures/fonts/Fallback.ttc");

/// One release written under a temporary source root, with an empty sidecar
/// association (fonts do not depend on one).
pub struct ReleaseTree {
    dir: TempDir,
    release: Release,
    sidecars: Association,
}

impl ReleaseTree {
    /// Write `files` as `<rel_path>/<rel_path>`, role from the extension.
    pub fn new(rel_path: &str, files: &[(&str, &[u8])]) -> Self {
        let dir = tempfile::tempdir().expect("a temporary source root");
        let release = Release {
            rel_path: rel_path.to_owned(),
            kind: ReleaseKind::Directory,
            files: files
                .iter()
                .map(|(rel, bytes)| {
                    let path = dir.path().join(rel_path).join(rel);
                    fs::create_dir_all(path.parent().expect("a parent")).expect("folders");
                    fs::write(&path, bytes).expect("the file");
                    ScannedFile {
                        rel_path: format!("{rel_path}/{rel}"),
                        role: role(rel),
                        folder: FolderClass::Main,
                        snapshot: Snapshot {
                            size: u64::try_from(bytes.len()).expect("a small fixture"),
                            mtime: OffsetDateTime::UNIX_EPOCH,
                            inode: 1,
                        },
                    }
                })
                .collect(),
        };
        Self {
            dir,
            release,
            sidecars: Association {
                links: Vec::new(),
                orphans: Vec::new(),
            },
        }
    }

    pub fn files(&self) -> ReleaseFiles<'_> {
        ReleaseFiles {
            root: self.dir.path(),
            release: &self.release,
            sidecars: &self.sidecars,
        }
    }

    pub fn path(&self, release_relative: &str) -> PathBuf {
        self.dir
            .path()
            .join(&self.release.rel_path)
            .join(release_relative)
    }

    pub fn remove(&self, release_relative: &str) {
        fs::remove_file(self.path(release_relative)).expect("the file");
    }
}

/// An ASS file whose style lines name `families`.
pub fn ass(families: &[&str]) -> String {
    let mut styles = String::new();
    for (index, family) in families.iter().enumerate() {
        writeln!(
            styles,
            "Style: Face{index},{family},20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,0"
        )
        .expect("a String write never fails");
    }
    format!(
        "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, \
         Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, \
         Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, \
         Alignment, MarginL, MarginR, MarginV, Encoding\n{styles}\n[Events]\nFormat: Layer, \
         Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,\
         0:00:02.00,Face0,,0,0,0,,Hello\n"
    )
}

fn role(rel_path: &str) -> FileRole {
    match Path::new(rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("ttf" | "otf" | "ttc") => FileRole::Font,
        Some("ass" | "ssa") => FileRole::Subtitle,
        _ => FileRole::Video,
    }
}
