//! Scan one release and store what the later stages read.
//!
//! The scan stage stores the file rows, the release's parse and the sidecar
//! association. A folder that vanished is reported as gone, not as an error;
//! a folder with no main video is empty and plans no output. Both cases still
//! replace the file rows, so the UI stops showing files that are no longer
//! there.

use std::collections::BTreeMap;
use std::path::Path;

use bakalibrary_parse::{ParsedName, ParsedRelease, parse_release};
use bakalibrary_scan::{Release, ReleaseKind, ScanError, Scanner};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Options, associate};
use bakalibrary_store::records::{FileRecord, FileScan, ReleaseRecord};
use serde_json::json;
use time::OffsetDateTime;

use super::Pipeline;
use crate::error::EngineError;
use crate::queue::ReleaseKey;

/// What a scan found.
pub(super) enum Scanned {
    /// The folder no longer exists.
    Gone,
    /// There is no main video to link.
    Empty {
        /// Files stored for the UI.
        files: usize,
    },
    /// Videos, their parse and the stored file rows.
    Ready {
        /// The scanned release.
        scanned: Release,
        /// Its parse.
        parsed: Box<ParsedRelease>,
        /// The stored file rows.
        files: Vec<FileRecord>,
    },
}

/// Scan the release and store its files, parse and sidecar links.
pub(super) async fn scan_and_store(
    pipeline: &Pipeline<'_>,
    release: &ReleaseRecord,
    key: &ReleaseKey,
    now: OffsetDateTime,
) -> Result<Scanned, EngineError> {
    let root = pipeline
        .store
        .sources
        .get(key.root_id)
        .await?
        .ok_or(EngineError::MissingRoot { id: key.root_id })?;
    let scanned = match Scanner::new(&root.path).scan_release(Path::new(&key.rel_path)) {
        Ok(scanned) => scanned,
        Err(ScanError::NotARelease(_)) => return Ok(Scanned::Gone),
        Err(error) => return Err(error.into()),
    };
    let videos: Vec<String> = scanned
        .main_videos()
        .map(|file| release_relative(&scanned, &file.rel_path).to_owned())
        .collect();
    if videos.is_empty() {
        let stored = pipeline
            .store
            .files
            .replace(release.id, &plain_files(&scanned))
            .await?;
        return Ok(Scanned::Empty {
            files: stored.len(),
        });
    }
    let video_refs: Vec<&str> = videos.iter().map(String::as_str).collect();
    let parsed = parse_release(&key.rel_path, &video_refs);
    pipeline
        .store
        .releases
        .record_scan(release.id, &serde_json::to_value(&parsed)?, now)
        .await?;
    let files = pipeline
        .store
        .files
        .replace(release.id, &file_scans(&scanned, &parsed))
        .await?;
    link_sidecars(pipeline, Path::new(&root.path), &scanned, &files).await?;
    Ok(Scanned::Ready {
        scanned,
        parsed: Box::new(parsed),
        files,
    })
}

/// Parse output for every file row; videos come from the release's parse, the
/// rest from their own names.
fn file_scans(scanned: &Release, parsed: &ParsedRelease) -> Vec<FileScan> {
    let names: BTreeMap<&str, &ParsedName> = parsed
        .files
        .iter()
        .map(|file| (file.rel_path.as_str(), &file.name))
        .collect();
    scanned
        .files
        .iter()
        .map(|file| {
            let name = if file.role == FileRole::Video {
                names.get(release_relative(scanned, &file.rel_path))
            } else {
                None
            };
            let parsed = name.map_or_else(
                || json!({}),
                |name| serde_json::to_value(name).unwrap_or_else(|_| json!({})),
            );
            FileScan {
                rel_path: file.rel_path.clone(),
                inode: file.snapshot.inode,
                size: file.snapshot.size,
                mtime: file.snapshot.mtime,
                role: file.role,
                parsed,
            }
        })
        .collect()
}

/// File rows for a release with no video, where no names matter.
fn plain_files(scanned: &Release) -> Vec<FileScan> {
    scanned
        .files
        .iter()
        .map(|file| FileScan {
            rel_path: file.rel_path.clone(),
            inode: file.snapshot.inode,
            size: file.snapshot.size,
            mtime: file.snapshot.mtime,
            role: file.role,
            parsed: json!({}),
        })
        .collect()
}

/// Store the sidecar links and the Jellyfin name of each linked sidecar.
async fn link_sidecars(
    pipeline: &Pipeline<'_>,
    root: &Path,
    scanned: &Release,
    files: &[FileRecord],
) -> Result<(), EngineError> {
    let association = associate(
        root,
        scanned,
        &Options {
            default_sub_langs: pipeline.config.default_sub_langs.clone(),
        },
    );
    let ids: BTreeMap<&str, i64> = files
        .iter()
        .map(|file| (file.rel_path.as_str(), file.id))
        .collect();
    for link in &association.links {
        let Some(file_id) = ids.get(link.sidecar.as_str()) else {
            continue;
        };
        let video_id = ids.get(link.video.as_str()).copied();
        pipeline
            .store
            .files
            .link_sidecar(*file_id, video_id, Some(&link.name))
            .await?;
    }
    Ok(())
}

/// A file's path relative to its release folder.
fn release_relative<'a>(release: &'a Release, rel_path: &'a str) -> &'a str {
    if release.kind == ReleaseKind::Loose {
        return rel_path;
    }
    Path::new(rel_path)
        .strip_prefix(&release.rel_path)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or(rel_path)
}
