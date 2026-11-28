//! Episode mapping for anime releases (PLAN section 5.4).
//!
//! The parsed episode is relative to the matched AniList entry. The mapping
//! turns it into the place it takes in the library:
//!
//! * the TMDB season of the entry's crosswalk group, or season 1 of the
//!   AniList entry when the crosswalk names no show;
//! * a split-cour part continues the group's numbering: the entries before it
//!   in the same TMDB season contribute their episode counts as an offset;
//! * a release that numbers episodes absolutely across seasons is shifted by
//!   the chain's prequel episode counts, and a number already relative to the
//!   whole TMDB season is used as it is;
//! * an episode above the season's capacity tries the entry's `SIDE_STORY`
//!   and OVA relations and lands in that entry's own show and season, and
//!   otherwise goes to season 0 in order;
//! * episode 0, half-numbered episodes, `SP` files and files in a `Special`
//!   folder go to season 0 in order, filling the numbers the regular episodes
//!   leave free; an `SP` file or a special-folder video without an episode
//!   number still goes there, sorting last by path;
//! * when two versions of an episode exist, the higher version is linked and
//!   the other is kept as superseded.
//!
//! Extras are not mapped: the layout links them under `extras/`. [`numbering`]
//! holds the season 0 numbering and the version dedupe.

mod numbering;

use std::path::Path;

use bakalibrary_parse::{KindHint, ParsedFile, ParsedName, ParsedRelease};
use bakalibrary_providers::anilist::{
    Media, MediaFormat, MediaRelation, MediaStatus, RelationMedia,
};
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_scan::classify::{FolderClass, folder_class};
use bakalibrary_schema::{EpisodeKey, ProviderKind, ProviderRef};
use serde::{Deserialize, Serialize};

use crate::season::ResolvedSeason;
use numbering::{Draft, Placement, assign_regular, assign_specials, keep_higher_versions};

/// Where one file's episode came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeOrigin {
    /// An episode of the matched entry itself.
    Entry,
    /// An overflow episode placed through a related entry.
    Relation {
        /// The related AniList entry.
        entry: i32,
    },
    /// Season 00: an explicit special, or an episode with no place of its own.
    Special,
}

/// One video's place in the library.
///
/// A release normally maps into one show, but an overflow episode that a
/// relation holds is linked under the related entry's show, so the assignment
/// carries the show it belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeAssignment {
    /// Path relative to the release folder, as the parser reported it.
    pub rel_path: String,
    /// The show this video is linked under.
    pub show: ProviderRef,
    /// The season and episode the video is linked as.
    pub key: EpisodeKey,
    /// Which rule placed it.
    pub origin: EpisodeOrigin,
    /// The release version (`v2` in `01v2`), when the name has one.
    pub version: Option<u32>,
    /// True when a higher version of the same episode exists; the layout links
    /// only the winner.
    pub superseded: bool,
}

/// The show one release maps into, and every video's place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeMap {
    /// The show the matched entry groups into; most episodes land here.
    pub show: ProviderRef,
    /// One entry per episode video, ordered by show, season and episode.
    pub episodes: Vec<EpisodeAssignment>,
}

/// Map an anime release's videos onto the library.
///
/// Returns `None` for a film or a music video; the layout treats those as a
/// movie or skips them. Only episodic entries are mapped.
#[must_use]
pub fn map_episodes(
    release: &ParsedRelease,
    season: &ResolvedSeason,
    crosswalk: Option<&Crosswalk>,
) -> Option<EpisodeMap> {
    if matches!(
        season.media.format,
        Some(MediaFormat::Movie | MediaFormat::Music)
    ) {
        return None;
    }
    let mut regular: Vec<Draft> = Vec::new();
    let mut specials: Vec<Draft> = Vec::new();
    for file in &release.files {
        let Some(placement) = placement(file, season, crosswalk) else {
            continue;
        };
        let show = placement.show(season.group.show);
        let draft = Draft::new(file, show, placement);
        if matches!(draft.placement, Placement::Regular { .. }) {
            regular.push(draft);
        } else {
            specials.push(draft);
        }
    }
    keep_higher_versions(&mut regular, |draft| match draft.placement {
        Placement::Regular { key, .. } => format!("{} {key}", draft.show),
        Placement::Special(order) => format!("special:{order:?}"),
    });
    let mut used = numbering::used_specials(&regular, season.group.show);
    let mut episodes = assign_regular(&regular);
    episodes.extend(assign_specials(&mut specials, &mut used));
    numbering::sort_assignments(&mut episodes);
    Some(EpisodeMap {
        show: season.group.show,
        episodes,
    })
}

/// Map a TMDB show release onto its show.
///
/// PLAN section 5.4's first rule: the parsed (season, episode) is used as it
/// is, and a file whose name has no season takes the release folder's
/// (`Hannibal.S03`).
#[must_use]
pub fn map_show(release: &ParsedRelease, show: ProviderRef) -> EpisodeMap {
    let mut drafts: Vec<Draft> = Vec::new();
    for file in &release.files {
        if file.name.kind == Some(KindHint::Extra) {
            continue;
        }
        let Some(number) = file.name.episode else {
            continue;
        };
        if number.is_fractional() {
            continue;
        }
        let season = file.name.season.or(release.season).unwrap_or(1);
        let placement = Placement::Regular {
            key: EpisodeKey::new(season, number.whole),
            origin: EpisodeOrigin::Entry,
            show,
        };
        drafts.push(Draft::new(file, show, placement));
    }
    keep_higher_versions(&mut drafts, |draft| match draft.placement {
        Placement::Regular { key, .. } => format!("{} {key}", draft.show),
        Placement::Special(order) => format!("special:{order:?}"),
    });
    let mut episodes = assign_regular(&drafts);
    numbering::sort_assignments(&mut episodes);
    EpisodeMap { show, episodes }
}

/// The place one video takes, or `None` for an extra or a video without an
/// episode number.
fn placement(
    file: &ParsedFile,
    season: &ResolvedSeason,
    crosswalk: Option<&Crosswalk>,
) -> Option<Placement> {
    let parsed = &file.name;
    if parsed.kind == Some(KindHint::Extra) {
        return None;
    }
    let marked = special_marker(parsed, &file.rel_path);
    let Some(number) = parsed.episode else {
        // A special video can carry no number at all (`Show - SP.mkv`); it
        // still belongs to Season 00.
        return marked.then_some(Placement::Special(None));
    };
    if marked || number.whole == 0 || number.is_fractional() {
        return Some(Placement::Special(Some(number.key())));
    }
    match map_number(number.whole, season) {
        Numbered::Episode(episode) => Some(Placement::Regular {
            key: EpisodeKey::new(season.group.season, episode),
            origin: EpisodeOrigin::Entry,
            show: season.group.show,
        }),
        Numbered::Overflow { offset } => Some(overflow(offset, number.key(), season, crosswalk)),
    }
}

/// True for the videos whose name or folder marks them a special, with or
/// without an episode number (PLAN sections 5.1 and 5.4).
fn special_marker(parsed: &ParsedName, rel_path: &str) -> bool {
    is_special_type(parsed.media_type.as_deref()) || in_special_folder(rel_path)
}

/// `SP` and `Special` in the anitomy type token.
fn is_special_type(media_type: Option<&str>) -> bool {
    media_type.is_some_and(|value| {
        value.eq_ignore_ascii_case("sp") || value.eq_ignore_ascii_case("special")
    })
}

/// A video inside a `Special`, `Specials`, `SP` or `OVA` folder.
fn in_special_folder(rel_path: &str) -> bool {
    let parent = Path::new(rel_path)
        .parent()
        .unwrap_or_else(|| Path::new(""));
    folder_class(parent) == FolderClass::Special
}

/// An episode number relative to the release, or the overflow it produces.
enum Numbered {
    /// The number inside the target season.
    Episode(u32),
    /// A number the season cannot hold, counted from its capacity.
    Overflow { offset: u32 },
}

/// Turn the parsed number into a number inside the target season.
fn map_number(number: u32, season: &ResolvedSeason) -> Numbered {
    let base = season.group.base.unwrap_or(0);
    // An entry that is still airing has a count that may be stale; a number
    // above it is a new episode, not an overflow to specials.
    if season.media.status == Some(MediaStatus::Releasing) {
        return Numbered::Episode(number.saturating_add(base));
    }
    let target = episode_count(&season.media);
    let capacity = season.group.capacity.or(target);
    let Some(capacity) = capacity else {
        return Numbered::Episode(number.saturating_add(base));
    };
    if number > capacity {
        return shifted_across_seasons(number, capacity, base, season.prequel_episodes).map_or(
            Numbered::Overflow {
                offset: number - capacity,
            },
            Numbered::Episode,
        );
    }
    // A number above the entry's own count but inside the season's capacity is
    // already relative to the whole TMDB season, as a later part's release is.
    if target.is_some_and(|target| number > target) {
        return Numbered::Episode(number);
    }
    Numbered::Episode(number + base)
}

/// Shift an absolute number from the chain's start into the target season.
fn shifted_across_seasons(
    number: u32,
    capacity: u32,
    base: u32,
    prequel_episodes: Option<u32>,
) -> Option<u32> {
    let prequel = prequel_episodes.filter(|prequel| *prequel > 0)?;
    if number > prequel && number - prequel <= capacity {
        Some(number - prequel + base)
    } else {
        None
    }
}

/// Place an overflow episode through a related entry, or in season 0.
///
/// A relation whose crosswalk keeps it inside the release's show is linked in
/// that show's season for the related entry. A relation outside the show is
/// its own show (PLAN decision 1), with the overflow counted from the entry's
/// first episode. Either way, the episode belongs to the related entry, which
/// is what the layout names the file from.
fn overflow(
    offset: u32,
    order: u64,
    season: &ResolvedSeason,
    crosswalk: Option<&Crosswalk>,
) -> Placement {
    let Some(entry) = overflow_relation(&season.media, offset) else {
        return Placement::Special(Some(order));
    };
    let relation = EpisodeOrigin::Relation { entry };
    if let Some(member) = shared_season(season.group.show, entry, crosswalk)
        && member != season.group.season
    {
        return Placement::Regular {
            key: EpisodeKey::new(member, offset),
            origin: relation,
            show: season.group.show,
        };
    }
    let (show, member) = related_show(entry, crosswalk);
    Placement::Regular {
        key: EpisodeKey::new(member, offset),
        origin: relation,
        show,
    }
}

/// The show a related entry is linked under: its TMDB show when the crosswalk
/// names one, else the AniList entry itself.
fn related_show(entry: i32, crosswalk: Option<&Crosswalk>) -> (ProviderRef, u32) {
    let data = crosswalk.and_then(|crosswalk| crosswalk.get(entry));
    if let Some(show) = data
        .and_then(|data| data.tmdb_tv)
        .and_then(|id| i64::try_from(id).ok())
    {
        return (
            ProviderRef::new(ProviderKind::TmdbTv, show),
            data.and_then(|data| data.tmdb_season).unwrap_or(0),
        );
    }
    (ProviderRef::new(ProviderKind::Anilist, i64::from(entry)), 1)
}

/// The related entry that holds an overflow episode, when one exists.
///
/// PLAN section 5.4 names `SPECIAL`, OVA and `SIDE_STORY` relations: the
/// relation type decides, and an OVA or special format qualifies even when
/// the edge is a sequel (the Wolf's Rain OVA is one).
fn overflow_relation(media: &Media, offset: u32) -> Option<i32> {
    media
        .relations
        .as_ref()
        .and_then(|connection| connection.edges.as_ref())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|edge| Some((edge.relation_type?, edge.node.as_ref()?)))
        .filter(|(_, node)| node.id != media.id)
        .filter(|(relation, node)| *relation == MediaRelation::SideStory || extra_entry(node))
        .filter(|(_, node)| holds(node, offset))
        .min_by_key(|(_, node)| (node.episodes.unwrap_or(i32::MAX), node.id))
        .map(|(_, node)| node.id)
}

/// True when a related entry is long enough to hold the overflow episode.
fn holds(node: &RelationMedia, offset: u32) -> bool {
    node.episodes
        .and_then(|count| u32::try_from(count).ok())
        .is_some_and(|count| count >= offset)
}

/// An OVA or special entry.
fn extra_entry(node: &RelationMedia) -> bool {
    matches!(node.format, Some(MediaFormat::Ova | MediaFormat::Special))
}

/// The TMDB season of a related entry that belongs to the group's show.
fn shared_season(show: ProviderRef, id: i32, crosswalk: Option<&Crosswalk>) -> Option<u32> {
    if show.provider != ProviderKind::TmdbTv {
        return None;
    }
    let entry = crosswalk?.get(id)?;
    if i64::try_from(entry.tmdb_tv?).ok()? != show.id {
        return None;
    }
    Some(entry.tmdb_season.unwrap_or(0))
}

/// An entry's episode count, when the provider gives a positive one.
fn episode_count(media: &Media) -> Option<u32> {
    media
        .episodes
        .and_then(|episodes| u32::try_from(episodes).ok())
        .filter(|episodes| *episodes > 0)
}
