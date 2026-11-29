//! The season resolver: the SEQUEL chain walk and the crosswalk group.
//!
//! A release usually names a season (`S2`, `2nd Season`, `III`) while the
//! search hit that matched it is often the franchise root. PLAN section 5.4
//! resolves that by walking the AniList `SEQUEL` edges over TV and ONA entries
//! to the named season. The walk runs backwards over `PREQUEL` first, so a
//! hit on season 3 knows its own position, and forwards over `SEQUEL` when the
//! hint names an entry beyond it.
//!
//! The crosswalk turns the chain into a library season: entries that share one
//! TMDB show become seasons of it, numbered with the dataset's TMDB season
//! (`docs/architecture/rust/matcher.md` records the rule). When the crosswalk
//! has a season for the hint, that entry is the target; split-cour entries
//! that share a TMDB season contribute their episode counts to the season's
//! offset and capacity, so a later part continues the same TMDB season
//! numbering instead of starting at one again.
//!
//! The resolver is pure logic over provider answers: it reads entries through
//! [`MediaSource`] and never builds a client. The engine adapts the AniList
//! client to the trait. [`graph`] holds the relation and group helpers.

mod graph;

use std::collections::HashSet;

use async_trait::async_trait;
use bakalibrary_providers::anilist::{Media, MediaRelation};
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_schema::{ProviderKind, ProviderRef};

use crate::MatcherError;
use crate::candidate::{Candidate, Format, Provider};

/// The longest chain a walk follows before it stops.
pub const MAX_CHAIN: usize = 64;

/// Reads one AniList entry for the chain walk.
///
/// An adapter maps the provider's own error into [`MatcherError`] and returns
/// `Ok(None)` for an id AniList does not know.
#[async_trait]
pub trait MediaSource: Send + Sync {
    /// One entry with its relations, or `None` when the id does not exist.
    async fn media(&self, id: i32) -> Result<Option<Media>, MatcherError>;
}

/// The TMDB show and season a release groups into.
///
/// `base` is the number of episodes the same-show, same-season chain entries
/// before this one already occupy, so a split-cour part continues the TMDB
/// season numbering. `capacity` is the whole season group's episode count,
/// which is what an overflow is measured against. Both are `None` when a
/// contributing entry has no known episode count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonGroup {
    /// The show the seasons belong to: a TMDB show, or the AniList entry when
    /// the crosswalk has no TMDB id for it.
    pub show: ProviderRef,
    /// The season inside the show; 0 is Jellyfin's specials season.
    pub season: u32,
    /// Episodes of the same season before this entry.
    pub base: Option<u32>,
    /// Episodes of every chain entry in this season.
    pub capacity: Option<u32>,
}

/// The entry a matched release resolves to, with everything the episode map
/// needs.
#[derive(Debug)]
pub struct ResolvedSeason {
    /// The entry the release's episodes are relative to.
    pub media: Media,
    /// One-based position in the TV/ONA sequel chain.
    pub position: u32,
    /// The show and season the entry groups into.
    pub group: SeasonGroup,
    /// Episodes of every chain entry before this one, for absolute numbering.
    pub prequel_episodes: Option<u32>,
    /// True when the hint names a season neither the chain nor the crosswalk
    /// has; the target then stays the entry the search matched.
    pub hint_unmet: bool,
}

impl ResolvedSeason {
    /// The target as a candidate, with its library season set.
    ///
    /// The season is set only when the group is a TMDB season. An AniList
    /// entry without a crosswalk show is its own show, and its season 1 is a
    /// placeholder: stored as the match's season, it would come back as the
    /// release's season hint and pull the episodes onto the chain's first entry.
    #[must_use]
    pub fn candidate(&self) -> Candidate {
        let season =
            (self.group.show.provider == ProviderKind::TmdbTv).then_some(self.group.season);
        Candidate::anilist_entry(&self.media).with_season(season)
    }
}

/// Walks the sequel chain over TV and ONA entries.
pub struct SeasonResolver<'a> {
    source: &'a dyn MediaSource,
}

impl<'a> SeasonResolver<'a> {
    /// A resolver over one entry source.
    #[must_use]
    pub const fn new(source: &'a dyn MediaSource) -> Self {
        Self { source }
    }

    /// Give every candidate its season: the crosswalk's TMDB season when the
    /// dataset has one, else its position in the sequel chain.
    ///
    /// Only AniList TV and ONA candidates are annotated; a film, an OVA or a
    /// standalone entry keeps `None`, so the score's season bonus stays off.
    ///
    /// # Errors
    ///
    /// The entry source fails, or a candidate id is not an AniList id.
    pub async fn annotate(
        &self,
        candidates: &[Candidate],
        crosswalk: Option<&Crosswalk>,
    ) -> Result<Vec<Candidate>, MatcherError> {
        let mut annotated = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            let seasonal = candidate.provider == Provider::Anilist
                && matches!(candidate.format, Format::Tv | Format::Ona);
            let season = if seasonal {
                self.season_of(candidate, crosswalk).await?
            } else {
                None
            };
            annotated.push(candidate.clone().with_season(season));
        }
        Ok(annotated)
    }

    /// Resolve the entry a release with `hint` maps to.
    ///
    /// `hint` is the season the release names, when it names one. The returned
    /// entry is the chain entry that matches the crosswalk's TMDB season for
    /// the hint, or the hint's position in the chain, or the input entry when
    /// neither reaches it.
    ///
    /// # Errors
    ///
    /// The entry source fails.
    pub async fn resolve(
        &self,
        id: i32,
        hint: Option<u32>,
        crosswalk: Option<&Crosswalk>,
    ) -> Result<Option<ResolvedSeason>, MatcherError> {
        let Some(media) = self.source.media(id).await? else {
            return Ok(None);
        };
        let mut chain = self.backward(media).await?;
        let anchor = chain.len() - 1;
        let hint = hint.filter(|hint| *hint > 0);
        let (target, hint_unmet) = match hint {
            Some(hint) => self.choose(&mut chain, anchor, hint, crosswalk).await?,
            None => (anchor, false),
        };
        let preliminary = graph::group_of(&chain, target, crosswalk);
        if let Some(show) = graph::show_of(&preliminary) {
            self.extend_group(&mut chain, show, preliminary.season, crosswalk)
                .await?;
        }
        let group = graph::group_of(&chain, target, crosswalk);
        let prequels = graph::prequel_episodes(&chain, target, graph::show_of(&group), crosswalk);
        let position = u32::try_from(target + 1).map_err(|_| MatcherError::ChainTooLong)?;
        Ok(Some(ResolvedSeason {
            media: chain.swap_remove(target),
            position,
            group,
            prequel_episodes: prequels,
            hint_unmet,
        }))
    }

    /// A candidate's library season: its crosswalk season, else the season its
    /// own title names, else its chain position. The title comes before the
    /// position because a split-cour part takes a chain slot without starting
    /// a season.
    async fn season_of(
        &self,
        candidate: &Candidate,
        crosswalk: Option<&Crosswalk>,
    ) -> Result<Option<u32>, MatcherError> {
        let id: i32 = candidate
            .provider_id
            .parse()
            .map_err(|_| MatcherError::InvalidId(candidate.provider_id.clone()))?;
        if let Some(season) = graph::crosswalk_season(id, crosswalk) {
            return Ok(Some(season));
        }
        if let Some(season) = candidate
            .titles
            .iter()
            .find_map(|title| crate::score::title_season(title))
        {
            return Ok(Some(season));
        }
        self.position(id, crosswalk).await
    }

    /// The chain position of one entry, or its crosswalk season when the
    /// dataset has one.
    async fn position(
        &self,
        id: i32,
        crosswalk: Option<&Crosswalk>,
    ) -> Result<Option<u32>, MatcherError> {
        let Some(media) = self.source.media(id).await? else {
            return Ok(None);
        };
        if let Some(season) = graph::crosswalk_season(id, crosswalk) {
            return Ok(Some(season));
        }
        let chain = self.backward(media).await?;
        let sequel = chain
            .last()
            .and_then(|media| graph::step(media, MediaRelation::Sequel))
            .is_some();
        if chain.len() == 1 && !sequel {
            return Ok(None);
        }
        Ok(u32::try_from(chain.len()).ok())
    }

    /// The chain from its root to `media`, following TV/ONA prequels.
    async fn backward(&self, media: Media) -> Result<Vec<Media>, MatcherError> {
        let mut chain = vec![media];
        let mut seen: HashSet<i32> = chain.iter().map(|media| media.id).collect();
        while let Some(id) = chain
            .last()
            .and_then(|media| graph::step(media, MediaRelation::Prequel))
        {
            if chain.len() >= MAX_CHAIN || !seen.insert(id) {
                tracing::warn!(entry = id, "the sequel chain repeats or is too long");
                break;
            }
            let Some(previous) = self.source.media(id).await? else {
                break;
            };
            chain.push(previous);
        }
        chain.reverse();
        Ok(chain)
    }

    /// Pick the target for a season hint and extend the chain as far as the
    /// hint needs.
    async fn choose(
        &self,
        chain: &mut Vec<Media>,
        anchor: usize,
        hint: u32,
        crosswalk: Option<&Crosswalk>,
    ) -> Result<(usize, bool), MatcherError> {
        let Some(show) = graph::show_of_entry(chain[anchor].id, crosswalk) else {
            if let Some(index) = self.grow_to_title(chain, hint).await? {
                return Ok((index, false));
            }
            self.grow(chain, hint).await?;
            return Ok(graph::by_index(chain, hint, anchor));
        };
        if graph::season_of(chain[anchor].id, show, crosswalk) == Some(hint) {
            return Ok((anchor, false));
        }
        if let Some(index) = (0..chain.len())
            .find(|index| graph::season_of(chain[*index].id, show, crosswalk) == Some(hint))
        {
            return Ok((index, false));
        }
        loop {
            if chain.len() >= MAX_CHAIN {
                break;
            }
            let Some(next) = chain
                .last()
                .and_then(|media| graph::step(media, MediaRelation::Sequel))
            else {
                break;
            };
            let Some(media) = self.source.media(next).await? else {
                break;
            };
            if graph::other_show(next, show, crosswalk) {
                break;
            }
            chain.push(media);
            let season = graph::season_of(next, show, crosswalk);
            if season == Some(hint) {
                return Ok((chain.len() - 1, false));
            }
            if season.is_some_and(|season| season > hint) {
                break;
            }
        }
        Ok(graph::by_index(chain, hint, anchor))
    }

    /// Follow sequels until an entry's own title names the hint's season, and
    /// return that entry's index. A split-cour part (`2nd Season Part 2`) takes
    /// a chain slot of its own, so the hint is matched by title, not by slot.
    /// `None` when no entry in the chain names it.
    async fn grow_to_title(
        &self,
        chain: &mut Vec<Media>,
        hint: u32,
    ) -> Result<Option<usize>, MatcherError> {
        loop {
            if let Some(index) = chain
                .iter()
                .position(|media| graph::title_season_of(media) == Some(hint))
            {
                return Ok(Some(index));
            }
            if chain.len() >= MAX_CHAIN {
                return Ok(None);
            }
            let Some(next) = chain
                .last()
                .and_then(|media| graph::step(media, MediaRelation::Sequel))
            else {
                return Ok(None);
            };
            let Some(media) = self.source.media(next).await? else {
                return Ok(None);
            };
            chain.push(media);
        }
    }

    /// Follow sequels until the chain is long enough for the hint.
    async fn grow(&self, chain: &mut Vec<Media>, hint: u32) -> Result<(), MatcherError> {
        let wanted = usize::try_from(hint).unwrap_or(MAX_CHAIN).min(MAX_CHAIN);
        while chain.len() < wanted {
            let Some(next) = chain
                .last()
                .and_then(|media| graph::step(media, MediaRelation::Sequel))
            else {
                break;
            };
            let Some(media) = self.source.media(next).await? else {
                break;
            };
            chain.push(media);
        }
        Ok(())
    }

    /// Extend the chain forward over the rest of the target's TMDB season, so
    /// a split-cour season's capacity includes every part.
    async fn extend_group(
        &self,
        chain: &mut Vec<Media>,
        show: ProviderRef,
        season: u32,
        crosswalk: Option<&Crosswalk>,
    ) -> Result<(), MatcherError> {
        loop {
            if chain.len() >= MAX_CHAIN {
                break;
            }
            let Some(next) = chain
                .last()
                .and_then(|media| graph::step(media, MediaRelation::Sequel))
            else {
                break;
            };
            let Some(media) = self.source.media(next).await? else {
                break;
            };
            if graph::other_show(next, show, crosswalk) {
                break;
            }
            match graph::season_of(next, show, crosswalk) {
                Some(member) if member != season => break,
                _ => chain.push(media),
            }
        }
        Ok(())
    }
}
