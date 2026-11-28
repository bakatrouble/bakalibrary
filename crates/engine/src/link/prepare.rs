//! Re-read one matched release from its source tree.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bakalibrary_layout::ReleaseFiles;
use bakalibrary_layout::fonts::{FontFolder, FontScan};
use bakalibrary_matcher::duplicates::ReleaseClaim;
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
    let parsed = with_offset(parsed, matched.episode_offset);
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
        Ok(mut built) => {
            if prefers(store, &release.rel_path).await? {
                built.claims = std::mem::take(&mut built.claims)
                    .into_iter()
                    .map(ReleaseClaim::preferred)
                    .collect();
            }
            Ok(Prepared::Ready(Box::new(BuiltRelease {
                release_id: release.id,
                rel_path: release.rel_path.clone(),
                root,
                scanned,
                association,
                built,
            })))
        }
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

/// Whether the override that applies to this release sets `prefer`.
///
/// The duplicate ranking reads the flag on every claim; it beats the source,
/// resolution and version order, so a person can switch a slot to another
/// release without editing its quality.
async fn prefers(store: &Store, rel_path: &str) -> Result<bool, LinkError> {
    let Some(record) = store.overrides.resolve(rel_path).await? else {
        return Ok(false);
    };
    let payload = record
        .decoded_payload()
        .map_err(|source| LinkError::Override {
            release: rel_path.to_owned(),
            source,
        })?;
    Ok(payload.prefer)
}

/// Apply an override's episode offset to every parsed episode number.
///
/// The offset shifts releases that number episodes absolutely (a season two
/// pack starting at 13) onto the entry's own numbering. A number that would
/// become negative loses its episode, and the release's span is recomputed
/// from the files, so the matcher's signals and the layout agree.
fn with_offset(
    mut parsed: bakalibrary_parse::ParsedRelease,
    offset: i32,
) -> bakalibrary_parse::ParsedRelease {
    if offset == 0 {
        return parsed;
    }
    for file in &mut parsed.files {
        file.name.episode = file.name.episode.and_then(|episode| shift(episode, offset));
    }
    parsed.episodes = span(&parsed.files);
    parsed
}

/// One episode number moved by `offset`, or `None` when it would go below 1.
fn shift(
    episode: bakalibrary_parse::EpisodeNumber,
    offset: i32,
) -> Option<bakalibrary_parse::EpisodeNumber> {
    let whole = i64::from(episode.whole) + i64::from(offset);
    let whole = u32::try_from(whole).ok().filter(|whole| *whole > 0)?;
    Some(bakalibrary_parse::EpisodeNumber {
        whole,
        hundredths: episode.hundredths,
    })
}

/// The episode span of the files, extras excluded.
fn span(files: &[bakalibrary_parse::ParsedFile]) -> Option<bakalibrary_parse::EpisodeRange> {
    let mut numbers: Vec<bakalibrary_parse::EpisodeNumber> = files
        .iter()
        .filter(|file| file.name.kind != Some(bakalibrary_parse::KindHint::Extra))
        .filter_map(|file| file.name.episode)
        .collect();
    numbers.sort_by_key(bakalibrary_parse::EpisodeNumber::key);
    let first = numbers.first().copied()?;
    let last = numbers.last().copied()?;
    Some(bakalibrary_parse::EpisodeRange { first, last })
}
