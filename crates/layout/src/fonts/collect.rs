//! Reading one release's font files and the families its subtitles use.
//!
//! This is the only part of the layout crate that opens source files: the
//! family name and content hash live inside the font bytes, and the
//! `only_referenced` filter needs the `.ass`/`.ssa` text. The read happens
//! once per release pass; everything downstream works on the values here.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use bakalibrary_schema::FileRole;

use super::face::FontFace;
use super::{FontIssue, FontProblem};
use crate::tree::ReleaseFiles;

/// One font file with everything its link needs.
pub(super) struct CollectedFont {
    pub target: String,
    pub extension: String,
    pub size: u64,
    pub face: FontFace,
}

/// The font-role files of a release, and the files that could not be read.
pub(super) fn fonts(files: &ReleaseFiles<'_>) -> (Vec<CollectedFont>, Vec<FontIssue>) {
    let mut fonts = Vec::new();
    let mut issues = Vec::new();
    for file in files
        .release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Font)
    {
        let Some(extension) = extension(&file.rel_path) else {
            continue;
        };
        let target = files.target(&file.rel_path);
        let bytes = match fs::read(&target) {
            Ok(bytes) => bytes,
            Err(error) => {
                issues.push(FontIssue {
                    path: target,
                    problem: FontProblem::Unreadable(error.to_string()),
                });
                continue;
            }
        };
        match FontFace::parse(&bytes) {
            Ok(face) => fonts.push(CollectedFont {
                target,
                extension,
                size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                face,
            }),
            Err(error) => issues.push(FontIssue {
                path: target,
                problem: FontProblem::Malformed(error.to_string()),
            }),
        }
    }
    (fonts, issues)
}

/// The families the release's `.ass` and `.ssa` files reference.
pub(super) fn referenced(files: &ReleaseFiles<'_>) -> (BTreeSet<String>, Vec<FontIssue>) {
    let mut families = BTreeSet::new();
    let mut issues = Vec::new();
    for file in files
        .release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Subtitle)
    {
        if !matches!(extension(&file.rel_path).as_deref(), Some("ass" | "ssa")) {
            continue;
        }
        let target = files.target(&file.rel_path);
        match fs::read(&target) {
            Ok(bytes) => families.extend(super::ass::referenced_families(
                &String::from_utf8_lossy(&bytes),
            )),
            Err(error) => issues.push(FontIssue {
                path: target,
                problem: FontProblem::Unreadable(error.to_string()),
            }),
        }
    }
    (families, issues)
}

fn extension(rel_path: &str) -> Option<String> {
    Path::new(rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|value| !value.is_empty())
}
