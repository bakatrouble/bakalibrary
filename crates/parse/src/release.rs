//! Release-level parsing: title candidates, the season hint and the kind.
//!
//! A release is parsed from two inputs: its folder name (or, for a loose
//! video, the video's name) and its video names relative to the release. The
//! videos go through `anitomy_ng::parse_together` together, so sibling
//! context sharpens each title. The release name is parsed separately, because
//! it is often the only place a season or a bilingual title appears.
//!
//! The title candidates are chosen as follows: the title most files share, the
//! folder title, the folder title without its season suffix, and the `A - B`
//! bases. Candidates are deduplicated by their normalised form, keeping the
//! first source that produced one.

use std::collections::BTreeMap;
use std::path::Path;

use crate::filename::{parse_name, parse_names};
use crate::normalize::{normalize, split_base};
use crate::season::{self, SeasonSource};
use crate::types::{
    EpisodeNumber, EpisodeRange, KindHint, ParsedFile, ParsedName, ParsedRelease, TitleCandidate,
    TitleSource,
};

/// Parse one release.
///
/// `rel_path` is the release folder path relative to the source root, or the
/// loose video's path. `videos` holds the release's video names relative to
/// the release folder; for a loose release that is just the file name.
///
/// The files are returned in the order given, so the caller can zip them back
/// onto its own file list.
#[must_use]
pub fn parse_release(rel_path: &str, videos: &[&str]) -> ParsedRelease {
    let name = release_name(rel_path, videos);
    let folder = parse_name(&name);
    let names = parse_names(videos);
    let season = release_season(&name, &folder, &names);
    let titles = title_candidates(&name, &folder, &names, season);
    let year = release_year(&folder, &names);
    let source = release_source(&folder, &names);
    let resolution = release_resolution(&folder, &names);
    let files = videos
        .iter()
        .zip(names.iter())
        .map(|(rel_path, name)| ParsedFile {
            rel_path: (*rel_path).to_owned(),
            name: name.clone(),
        })
        .collect();
    ParsedRelease {
        rel_path: rel_path.to_owned(),
        folder_title: folder.title,
        titles,
        season,
        year,
        source,
        resolution,
        kind: release_kind(&names),
        episodes: episode_range(&names),
        files,
    }
}

/// The folder name, or the file stem for a loose video.
fn release_name(rel_path: &str, videos: &[&str]) -> String {
    let last = rel_path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(rel_path)
        .to_owned();
    let loose = videos.len() == 1 && videos.first() == Some(&last.as_str());
    if loose && let Some(stem) = Path::new(&last).file_stem().and_then(|stem| stem.to_str()) {
        return stem.to_owned();
    }
    last
}

/// The season from the files when they agree, else from the release name.
///
/// Files win because a folder can carry a wrong one (`The_Walking_Dead_(s10)`
/// reads as season 1 in anitomy while every file says 10). A bare roman
/// numeral only counts when some file has an episode number, so `Rocky III`
/// stays a film.
fn release_season(name: &str, folder: &ParsedName, files: &[ParsedName]) -> Option<u32> {
    let file_seasons = files
        .iter()
        .filter(|file| file.kind != Some(KindHint::Extra))
        .filter_map(|file| file.season)
        .collect::<std::collections::BTreeSet<_>>();
    if file_seasons.len() == 1 {
        return file_seasons.first().copied();
    }
    if folder.season.is_some() {
        return folder.season;
    }
    let hint = season::hint(name).or_else(|| folder.title.as_deref().and_then(season::hint))?;
    if hint.source == SeasonSource::Roman && !files.iter().any(|file| file.episode.is_some()) {
        return None;
    }
    Some(hint.season)
}

/// Build the ordered, deduplicated candidate list.
fn title_candidates(
    name: &str,
    folder: &ParsedName,
    files: &[ParsedName],
    season: Option<u32>,
) -> Vec<TitleCandidate> {
    let mut candidates = Vec::new();
    let invariant = invariant_title(files);
    push(
        &mut candidates,
        invariant.as_deref(),
        TitleSource::Invariant,
    );
    push(
        &mut candidates,
        folder.title.as_deref(),
        TitleSource::Folder,
    );
    if let Some(season) = season {
        let stripped = invariant
            .as_deref()
            .and_then(|title| season::strip_suffix(title, season));
        push(
            &mut candidates,
            stripped.as_deref(),
            TitleSource::InvariantWithoutSeason,
        );
        let stripped = folder
            .title
            .as_deref()
            .and_then(|title| season::strip_suffix(title, season));
        push(
            &mut candidates,
            stripped.as_deref(),
            TitleSource::FolderWithoutSeason,
        );
    }
    if let Some(base) = invariant.as_deref().and_then(split_base) {
        push(&mut candidates, Some(base), TitleSource::InvariantBase);
    }
    if let Some(base) = folder.title.as_deref().and_then(split_base) {
        push(&mut candidates, Some(base), TitleSource::FolderBase);
    }
    // The release name itself is the last resort when anitomy found no title
    // in it (`720p`, a hash, a lone year). Brackets and separators go, the
    // words stay.
    if candidates.is_empty() {
        let cleaned = crate::normalize::strip_brackets(name);
        push(&mut candidates, Some(cleaned.as_str()), TitleSource::Folder);
    }
    candidates
}

fn push(candidates: &mut Vec<TitleCandidate>, text: Option<&str>, source: TitleSource) {
    let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
        return;
    };
    let normalized = normalize(text);
    if normalized.is_empty()
        || candidates
            .iter()
            .any(|candidate| candidate.normalized == normalized)
    {
        return;
    }
    candidates.push(TitleCandidate {
        text: text.to_owned(),
        normalized,
        source,
    });
}

/// The title most files share: all of them, or a majority of at least two.
fn invariant_title(files: &[ParsedName]) -> Option<String> {
    let mut counts: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for title in files.iter().filter_map(|file| file.title.as_deref()) {
        let key = normalize(title);
        if key.is_empty() {
            continue;
        }
        counts
            .entry(key)
            .and_modify(|(count, _)| *count += 1)
            .or_insert_with(|| (1, title.to_owned()));
    }
    let total: usize = counts.values().map(|(count, _)| *count).sum();
    let (count, title) = counts.values().max_by_key(|(count, _)| *count)?;
    if *count == total || (*count >= 2 && *count * 2 >= total) {
        Some(title.clone())
    } else {
        None
    }
}

/// The year most files agree on, else the folder's year.
fn release_year(folder: &ParsedName, files: &[ParsedName]) -> Option<i32> {
    let mut counts = BTreeMap::new();
    for year in files.iter().filter_map(|file| file.year) {
        *counts.entry(year).or_insert(0_usize) += 1;
    }
    let total: usize = counts.values().sum();
    if let Some((year, count)) = counts.iter().max_by_key(|(_, count)| **count)
        && (*count == total || (*count >= 2 && *count * 2 >= total))
    {
        return Some(*year);
    }
    folder.year
}

/// The source most videos agree on, else the release name's.
///
/// A folder often carries the source in brackets (`[VCB-Studio] Show` does
/// not), and a release per file may repeat it; the file majority decides, as
/// the year does.
fn release_source(folder: &ParsedName, files: &[ParsedName]) -> Option<String> {
    popular(
        folder.source.as_deref(),
        files.iter().filter_map(|file| file.source.as_deref()),
    )
}

/// The resolution most videos agree on, else the release name's.
fn release_resolution(folder: &ParsedName, files: &[ParsedName]) -> Option<String> {
    popular(
        folder.resolution.as_deref(),
        files.iter().filter_map(|file| file.resolution.as_deref()),
    )
}

/// The value a majority of the files share, else the release name's value.
fn popular<'a>(folder: Option<&'a str>, values: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    let total: usize = counts.values().sum();
    if let Some((value, count)) = counts.iter().max_by_key(|(_, count)| **count)
        && (*count == total || (*count >= 2 && *count * 2 >= total))
    {
        return Some((*value).to_owned());
    }
    folder.map(str::to_owned)
}

/// An episode wins over a film, a film over a release of only extras.
fn release_kind(files: &[ParsedName]) -> Option<KindHint> {
    let kinds: Vec<KindHint> = files.iter().filter_map(|file| file.kind).collect();
    if kinds.contains(&KindHint::Episode) {
        return Some(KindHint::Episode);
    }
    if !kinds.is_empty() && kinds.iter().all(|kind| *kind == KindHint::Extra) {
        return Some(KindHint::Extra);
    }
    if kinds.contains(&KindHint::Movie) {
        return Some(KindHint::Movie);
    }
    None
}

/// The span of the release's episode numbers, extras excluded.
fn episode_range(files: &[ParsedName]) -> Option<EpisodeRange> {
    let mut numbers: Vec<_> = files
        .iter()
        .filter(|file| file.kind != Some(KindHint::Extra))
        .filter_map(|file| file.episode)
        .collect();
    numbers.sort_by_key(EpisodeNumber::key);
    let first = numbers.first().copied()?;
    let last = numbers.last().copied()?;
    Some(EpisodeRange { first, last })
}
