//! Association rules: link each sidecar to at most one video.
//!
//! The rules run in the plan's order and the first one that names exactly one
//! video wins: stem prefix, the same stem with a known suffix taken off,
//! episode key, and finally the release's single main video. Everything left
//! is an orphan, listed for the UI and never linked.
//!
//! Association is pure except for one read: when neither the name nor the
//! folders give a subtitle's language, the first few kilobytes of its dialogue
//! are sniffed. A missing or unreadable file leaves the language out.

use std::collections::BTreeMap;
use std::path::Path;

use bakalibrary_parse::ParsedName;
use bakalibrary_scan::{FolderClass, Release, ReleaseKind, ScannedFile};
use bakalibrary_schema::FileRole;

use crate::finalize;
use crate::name::{Flags, TitleScope};

/// Subtitle defaults: the language order that picks one `default` subtitle
/// per video, best first (`rus`, `eng`). Codes may be 639-1 or 639-2/B.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Preferred subtitle languages, best first.
    pub default_sub_langs: Vec<String>,
}

/// A sidecar linked to a video, with the name it gets in the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidecarLink {
    /// Path relative to the source root.
    pub sidecar: String,
    /// Path of the video it belongs to, relative to the source root.
    pub video: String,
    /// Which rule made the link.
    pub rule: Rule,
    /// Subtitle or audio.
    pub role: FileRole,
    /// ISO 639-2/B language, when one was found.
    pub language: Option<String>,
    /// The effective track title, without language or flag words.
    pub title: Option<String>,
    /// Jellyfin flags.
    pub flags: Flags,
    /// Jellyfin file name, without a folder.
    pub name: String,
}

impl SidecarLink {
    /// The Jellyfin name this link gets when its video is linked under a
    /// different stem, such as `Show S01E01`.
    ///
    /// Association names a link after the source video's stem, because that is
    /// the only stem it knows. The layout replaces it with the stem the video
    /// gets in the library, and Jellyfin still finds the sidecar because both
    /// names share that stem. Title, language and flags are kept, so the
    /// collision suffix (`#2`) and the one `default` flag survive.
    #[must_use]
    pub fn name_for_stem(&self, video_stem: &str) -> String {
        let extension = Path::new(&self.sidecar)
            .extension()
            .and_then(|value| value.to_str())
            .map_or_default(str::to_ascii_lowercase);
        crate::name::jellyfin_name(
            video_stem,
            self.title.as_deref(),
            self.language.as_deref(),
            self.flags,
            &extension,
        )
    }
}

/// A sidecar no rule could link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orphan {
    /// Path relative to the source root.
    pub sidecar: String,
    /// Subtitle or audio.
    pub role: FileRole,
    /// Why it stayed unmatched.
    pub reason: OrphanReason,
}

/// Why a sidecar is an orphan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrphanReason {
    /// The release has no main video at all.
    NoVideo,
    /// The release has one video, but the sidecar sits in an extra folder.
    ExtraFolder,
    /// No rule gave exactly one video.
    Unmatched,
}

/// The association of one release.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Association {
    /// Linked sidecars, in sidecar path order.
    pub links: Vec<SidecarLink>,
    /// Unlinked sidecars, in sidecar path order.
    pub orphans: Vec<Orphan>,
}

/// Which rule linked a sidecar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The file name starts with the video stem.
    StemPrefix,
    /// The stem with a known suffix taken off equals the video stem.
    SameStem,
    /// Both parse to the same season and episode.
    EpisodeKey,
    /// The release has exactly one main video.
    SingleVideo,
}

/// One main video and its parsed name.
struct Video<'a> {
    file: &'a ScannedFile,
    stem: &'a str,
    parsed: ParsedName,
}

/// Associate every subtitle and audio sidecar of `release`.
///
/// `root` is the source root the release paths are relative to; it is only
/// read for language sniffing.
#[must_use]
pub fn associate(root: &Path, release: &Release, options: &Options) -> Association {
    let videos = videos(release);
    let release_season = release_season(release, &videos);
    let mut planned = Vec::new();
    let mut orphans = Vec::new();
    for file in &release.files {
        if !matches!(file.role, FileRole::Subtitle | FileRole::Audio) {
            continue;
        }
        let Some(stem) = file_stem(&file.rel_path) else {
            continue;
        };
        let folders = folders(release, &file.rel_path);
        let folder_season = folders
            .iter()
            .find_map(|folder| bakalibrary_parse::parse_name(folder).season);
        let hit = match_video(stem, &videos, folder_season, release_season).or_else(|| {
            (videos.len() == 1 && file.folder != FolderClass::Extra)
                .then(|| (&videos[0], Rule::SingleVideo))
        });
        if let Some((video, rule)) = hit {
            let (suffix, scope) = match rule {
                Rule::StemPrefix | Rule::SameStem => (
                    rest_after(stem, video.stem).unwrap_or_default(),
                    TitleScope::Suffix,
                ),
                Rule::EpisodeKey => ("", TitleScope::Folders),
                Rule::SingleVideo => ("", TitleScope::Name),
            };
            let mut entry = finalize::plan(root, file, video.stem, rule, suffix, scope, &folders);
            entry.set_video(&video.file.rel_path);
            planned.push(entry);
            continue;
        }
        let reason = if videos.is_empty() {
            OrphanReason::NoVideo
        } else if videos.len() == 1 && file.folder == FolderClass::Extra {
            OrphanReason::ExtraFolder
        } else {
            OrphanReason::Unmatched
        };
        orphans.push(Orphan {
            sidecar: file.rel_path.clone(),
            role: file.role,
            reason,
        });
    }
    Association {
        links: finalize::finish(planned, options),
        orphans,
    }
}

/// Find the one video a sidecar belongs to.
fn match_video<'a>(
    stem: &str,
    videos: &'a [Video<'a>],
    folder_season: Option<u32>,
    release_season: Option<u32>,
) -> Option<(&'a Video<'a>, Rule)> {
    if let Some(video) = stem_prefix(stem, videos) {
        return Some((video, Rule::StemPrefix));
    }
    if let Some(video) = same_stem(stem, videos) {
        return Some((video, Rule::SameStem));
    }
    episode_key(stem, videos, folder_season, release_season).map(|video| (video, Rule::EpisodeKey))
}

/// Rule 1: the longest video stem that prefixes the sidecar name.
fn stem_prefix<'a>(stem: &str, videos: &'a [Video<'a>]) -> Option<&'a Video<'a>> {
    let mut hits: Vec<&Video> = videos
        .iter()
        .filter(|video| {
            rest_after(stem, video.stem).is_some_and(|rest| rest.is_empty() || boundary(rest))
        })
        .collect();
    hits.sort_by_key(|video| std::cmp::Reverse(video.stem.len()));
    let (first, rest) = hits.split_first()?;
    rest.first()
        .is_none_or(|other| other.stem.len() < first.stem.len())
        .then_some(*first)
}

/// Rule 2: the stem, with a known suffix taken off, equals a video stem.
fn same_stem<'a>(stem: &str, videos: &'a [Video<'a>]) -> Option<&'a Video<'a>> {
    let hits: Vec<&Video> = videos
        .iter()
        .filter(|video| {
            rest_after(stem, video.stem).is_some_and(|rest| {
                if rest.is_empty() {
                    return true;
                }
                let words = crate::words::split(rest);
                !words.is_empty() && words.iter().all(|word| crate::words::is_known(word))
            })
        })
        .collect();
    (hits.len() == 1).then(|| hits[0])
}

/// Rule 3: the sidecar parses to the episode of exactly one video.
fn episode_key<'a>(
    stem: &str,
    videos: &'a [Video<'a>],
    folder_season: Option<u32>,
    release_season: Option<u32>,
) -> Option<&'a Video<'a>> {
    let parsed = bakalibrary_parse::parse_name(stem);
    let episode = parsed.episode?;
    let season = parsed.season.or(folder_season).or(release_season);
    let hits: Vec<&Video> = videos
        .iter()
        .filter(|video| video.parsed.episode == Some(episode))
        .filter(|video| video.parsed.season.or(release_season) == season)
        .collect();
    (hits.len() == 1).then(|| hits[0])
}

fn videos(release: &Release) -> Vec<Video<'_>> {
    release
        .main_videos()
        .filter_map(|file| {
            let stem = file_stem(&file.rel_path)?;
            Some(Video {
                file,
                stem,
                parsed: bakalibrary_parse::parse_name(stem),
            })
        })
        .collect()
}

/// The season most videos carry, else the season in the release folder name.
fn release_season(release: &Release, videos: &[Video<'_>]) -> Option<u32> {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for video in videos {
        if let Some(season) = video.parsed.season {
            *counts.entry(season).or_default() += 1;
        }
    }
    let best = counts
        .iter()
        .max_by_key(|(season, count)| (**count, std::cmp::Reverse(**season)));
    if let Some((season, count)) = best
        && counts.values().filter(|value| *value == count).count() == 1
    {
        return Some(*season);
    }
    let name = release
        .rel_path
        .rsplit('/')
        .next()
        .unwrap_or(&release.rel_path);
    bakalibrary_parse::parse_name(name).season
}

/// Folder components between the release root and the file, nearest first.
fn folders(release: &Release, rel_path: &str) -> Vec<String> {
    if release.kind == ReleaseKind::Loose {
        return Vec::new();
    }
    let Some((directory, _)) = rel_path.rsplit_once('/') else {
        return Vec::new();
    };
    let relative = directory
        .strip_prefix(release.rel_path.as_str())
        .unwrap_or_default()
        .trim_start_matches('/');
    relative
        .split('/')
        .filter(|component| !component.is_empty())
        .rev()
        .map(str::to_owned)
        .collect()
}

/// The part of `name` after `prefix`, matching ASCII case-insensitively.
fn rest_after<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    if let Some(rest) = name.strip_prefix(prefix) {
        return Some(rest);
    }
    (name.len() >= prefix.len()
        && name.is_char_boundary(prefix.len())
        && name[..prefix.len()].eq_ignore_ascii_case(prefix))
    .then(|| &name[prefix.len()..])
}

/// A filename boundary after a stem: `Movie.rus`, `Movie RUS`, `Movie[RU]`.
fn boundary(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|character| matches!(character, '.' | ' ' | '_' | '-' | '[' | '('))
}

fn file_stem(rel_path: &str) -> Option<&str> {
    Path::new(rel_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
}
