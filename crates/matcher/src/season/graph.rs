//! Relation and group helpers for the season resolver.
//!
//! The chain walks only `SEQUEL` and `PREQUEL` edges whose node is a TV or ONA
//! entry; everything else (films, OVAs, specials, side stories) sits outside
//! the season chain. The group helpers then read the crosswalk to name the
//! TMDB show and season, and to total the episode counts of a split-cour
//! season.

use bakalibrary_providers::anilist::{Media, MediaEdge, MediaFormat, MediaRelation, RelationMedia};
use bakalibrary_providers::crosswalk::{Crosswalk, CrosswalkEntry};
use bakalibrary_schema::{ProviderKind, ProviderRef};

use super::SeasonGroup;

/// The target for a hint when the crosswalk cannot name a season: the hint's
/// chain position, or the anchor when the chain cannot reach it.
pub(super) fn by_index(chain: &[Media], hint: u32, anchor: usize) -> (usize, bool) {
    match usize::try_from(hint) {
        Ok(index) if index <= chain.len() => (index - 1, false),
        _ => (anchor, true),
    }
}

/// The season an entry's own romaji or English title names (`3rd Season`,
/// `Season 2`), read the same way the score reads a provider title.
pub(super) fn title_season_of(media: &Media) -> Option<u32> {
    let title = media.title.as_ref()?;
    [title.romaji.as_deref(), title.english.as_deref()]
        .into_iter()
        .flatten()
        .find_map(crate::score::title_season)
}

/// The show of a crosswalked entry, when the dataset names one.
pub(super) fn show_of_entry(id: i32, crosswalk: Option<&Crosswalk>) -> Option<ProviderRef> {
    crosswalk
        .and_then(|crosswalk| crosswalk.get(id))
        .and_then(tmdb_show)
        .and_then(|id| i64::try_from(id).ok())
        .map(|id| ProviderRef::new(ProviderKind::TmdbTv, id))
}

/// The show a group belongs to, when it is a TMDB show.
pub(super) fn show_of(group: &SeasonGroup) -> Option<ProviderRef> {
    (group.show.provider == ProviderKind::TmdbTv).then_some(group.show)
}

/// The TMDB show id of a crosswalk entry, when it names one.
fn tmdb_show(entry: &CrosswalkEntry) -> Option<u64> {
    entry.tmdb_tv
}

/// The TMDB season of an entry inside `show`, when the crosswalk has both.
pub(super) fn season_of(id: i32, show: ProviderRef, crosswalk: Option<&Crosswalk>) -> Option<u32> {
    let entry = crosswalk?.get(id)?;
    let tv = i64::try_from(entry.tmdb_tv?).ok()?;
    if tv != show.id {
        return None;
    }
    entry.tmdb_season
}

/// True when the crosswalk places an entry in a different TMDB show, which
/// ends the chain of this one.
pub(super) fn other_show(id: i32, show: ProviderRef, crosswalk: Option<&Crosswalk>) -> bool {
    crosswalk
        .and_then(|crosswalk| crosswalk.get(id))
        .and_then(|entry| entry.tmdb_tv)
        .and_then(|tv| i64::try_from(tv).ok())
        .is_some_and(|tv| tv != show.id)
}

/// The crosswalk's season for an entry, ignoring which show it belongs to.
pub(super) fn crosswalk_season(id: i32, crosswalk: Option<&Crosswalk>) -> Option<u32> {
    crosswalk?.get(id)?.tmdb_season
}

/// The season group of the target entry.
pub(super) fn group_of(
    chain: &[Media],
    target: usize,
    crosswalk: Option<&Crosswalk>,
) -> SeasonGroup {
    let media = &chain[target];
    let position = u32::try_from(target + 1).unwrap_or(u32::MAX);
    let Some(show) = show_of_entry(media.id, crosswalk) else {
        return SeasonGroup {
            show: ProviderRef::new(ProviderKind::Anilist, i64::from(media.id)),
            season: 1,
            base: Some(0),
            capacity: episodes(media),
        };
    };
    let Some(season) = season_of(media.id, show, crosswalk) else {
        // The crosswalk names a show for this entry but no season: there is
        // no season number to group split-cour siblings by, so the entry is
        // its own group, keyed by its chain position like the no-show case.
        return SeasonGroup {
            show,
            season: position,
            base: Some(0),
            capacity: episodes(media),
        };
    };
    let mut base = Some(0);
    let mut capacity = Some(0);
    for (index, member) in chain.iter().enumerate() {
        if season_of(member.id, show, crosswalk) != Some(season) {
            continue;
        }
        let count = episodes(member);
        if index < target {
            base = add(base, count);
        }
        capacity = add(capacity, count);
    }
    SeasonGroup {
        show,
        season,
        base,
        capacity,
    }
}

/// Add an entry's episode count to a running sum, keeping `None` when either
/// side is unknown.
fn add(sum: Option<u32>, count: Option<u32>) -> Option<u32> {
    sum?.checked_add(count?)
}

/// The episode counts of the chain entries before `target` that belong to the
/// same show, for shifting absolute numbering across seasons.
pub(super) fn prequel_episodes(
    chain: &[Media],
    target: usize,
    show: Option<ProviderRef>,
    crosswalk: Option<&Crosswalk>,
) -> Option<u32> {
    let mut total = 0_u32;
    for member in &chain[..target] {
        if let Some(show) = show
            && season_of(member.id, show, crosswalk).is_none()
        {
            continue;
        }
        total = total.checked_add(episodes(member)?)?;
    }
    Some(total)
}

/// The id of the entry a relation step names, when it is TV or ONA.
pub(super) fn step(media: &Media, relation: MediaRelation) -> Option<i32> {
    relations(media)
        .filter(|(kind, node)| *kind == relation && episodic_node(node))
        .map(|(_, node)| node)
        .min_by_key(|node| (node.season_year.unwrap_or(i32::MAX), node.id))
        .map(|node| node.id)
}

/// Every relation edge with its type, skipping edges without a node.
fn relations(media: &Media) -> impl Iterator<Item = (MediaRelation, &RelationMedia)> {
    media
        .relations
        .as_ref()
        .and_then(|connection| connection.edges.as_ref())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|edge: &MediaEdge| Some((edge.relation_type?, edge.node.as_ref()?)))
}

/// True for the TV and ONA formats the chain walks over.
fn episodic_node(node: &RelationMedia) -> bool {
    matches!(node.format, Some(MediaFormat::Tv | MediaFormat::Ona))
}

/// An entry's episode count, when the provider gives a positive one.
fn episodes(media: &Media) -> Option<u32> {
    media
        .episodes
        .and_then(|episodes| u32::try_from(episodes).ok())
        .filter(|episodes| *episodes > 0)
}
