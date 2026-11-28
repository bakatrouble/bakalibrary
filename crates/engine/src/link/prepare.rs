//! Re-read one matched release from its source tree.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bakalibrary_layout::ReleaseFiles;
use bakalibrary_layout::fonts::{FontFolder, FontScan};
use bakalibrary_parse::parse_release;
use bakalibrary_scan::{Release, ReleaseKind, Scanner};
use bakalibrary_schema::FileRole;
use bakalibrary_sidecar::{Options, associate};
use bakalibrary_store::Store;
use bakalibrary_store::records::ReleaseRecord;

use super::item;
use super::{BuiltRelease, LinkError, LinkOptions, Prepared};

pub(super) async fn prepare(
    store: &Store,
    release: &ReleaseRecord,
    roots: &BTreeMap<i64, PathBuf>,
    options: &LinkOptions<'_>,
    fonts: &mut FontFolder,
    font_summary: &mut FontScan,
) -> Result<Prepared, LinkError> {
    let Some(root) = roots.get(&release.root_id).cloned() else {
        return Ok(Prepared::Skip(format!(
            "source root {} is not in the store",
            release.root_id
        )));
    };
    let walk = Scanner::new(&root);
    let scanned = match walk.scan_release(Path::new(&release.rel_path)) {
        Ok(scanned) => scanned,
        Err(error) => return Ok(Prepared::Skip(error.to_string())),
    };
    let parsed = parse(&scanned);
    let association = associate(
        &root,
        &scanned,
        &Options {
            default_sub_langs: options.default_sub_langs.clone(),
        },
    );
    let scan = fonts.register(
        &release.rel_path,
        &ReleaseFiles {
            root: &root,
            release: &scanned,
            sidecars: &association,
        },
    );
    font_summary.linked += scan.linked;
    font_summary.skipped += scan.skipped;
    font_summary.issues.extend(scan.issues);
    let Some(matched) = store.matches.get(release.id).await? else {
        return Ok(Prepared::Skip("the release has no match row".to_owned()));
    };
    let built = item::build(
        store,
        &release.rel_path,
        &matched,
        &parsed,
        options.naming,
        options.crosswalk,
    )
    .await?;
    match built {
        Ok(built) => Ok(Prepared::Ready(Box::new(BuiltRelease {
            release_id: release.id,
            rel_path: release.rel_path.clone(),
            root,
            scanned,
            association,
            built,
        }))),
        Err(reason) => Ok(Prepared::Skip(reason)),
    }
}

/// Parse a scanned release: main videos together, extras on their own.
fn parse(release: &Release) -> bakalibrary_parse::ParsedRelease {
    let videos: Vec<&str> = release
        .files
        .iter()
        .filter(|file| file.role == FileRole::Video)
        .map(|file| release_relative(release, &file.rel_path))
        .collect::<Vec<_>>();
    parse_release(&release.rel_path, &videos)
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
