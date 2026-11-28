//! The in-memory index built from the Fribb `anime-lists` dataset.
//!
//! The dataset is a JSON array with one object per tracker entry. The loader
//! keeps the fields the matcher and the layout need (PLAN section 5.3):
//! `anilist_id`, the `themoviedb_id` object (`tv` or a `movie` list), the
//! `season.tmdb` number, and the `tvdb_id`, `anidb_id`, `mal_id` and `imdb_id`
//! values. Entries without an `anilist_id` cannot be looked up and are skipped;
//! every other field is optional.
//!
//! The index is keyed by AniList id only. The dataset has no duplicate AniList
//! ids at the time of writing; if one appears, the last entry wins and the
//! build logs the count.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::crosswalk::entry::CrosswalkEntry;
use crate::crosswalk::error::CrosswalkError;

/// The crosswalk, keyed by AniList id.
#[derive(Debug, Clone, Default)]
pub struct Crosswalk {
    entries: BTreeMap<i32, CrosswalkEntry>,
}

impl Crosswalk {
    /// Decode a dataset body and build the index.
    ///
    /// # Errors
    ///
    /// [`CrosswalkError::Decode`] when the body is not the dataset's JSON
    /// array, or when a value has a type the dataset never uses.
    pub fn from_json(bytes: &[u8]) -> Result<Self, CrosswalkError> {
        let raw: Vec<RawEntry> = serde_json::from_slice(bytes)?;
        Ok(Self::from_entries(raw))
    }

    /// The entry for one AniList id, when the dataset has it.
    #[must_use]
    pub fn get(&self, anilist_id: i32) -> Option<&CrosswalkEntry> {
        self.entries.get(&anilist_id)
    }

    /// How many AniList entries the index holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the dataset has no entry with an AniList id.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Every indexed entry, in AniList id order.
    pub fn iter(&self) -> impl Iterator<Item = &CrosswalkEntry> {
        self.entries.values()
    }

    fn from_entries(raw: Vec<RawEntry>) -> Self {
        let mut entries = BTreeMap::new();
        let mut duplicates = 0;
        for raw in raw {
            let Some(entry) = raw.into_entry() else {
                continue;
            };
            if entries.insert(entry.anilist_id, entry).is_some() {
                duplicates += 1;
            }
        }
        Self::indexed(entries, duplicates)
    }

    fn indexed(entries: BTreeMap<i32, CrosswalkEntry>, duplicates: usize) -> Self {
        Self::warn_duplicates(duplicates);
        tracing::debug!(entries = entries.len(), "indexed the anime-lists crosswalk");
        Self { entries }
    }

    fn warn_duplicates(duplicates: usize) {
        if duplicates > 0 {
            tracing::warn!(
                duplicates,
                "the anime-lists dataset repeats an AniList id; the last entry wins"
            );
        }
    }
}

/// One dataset object, with only the fields the index keeps.
#[derive(Debug, Deserialize)]
struct RawEntry {
    anilist_id: Option<i32>,
    anidb_id: Option<u64>,
    mal_id: Option<u64>,
    tvdb_id: Option<u64>,
    imdb_id: Option<Vec<String>>,
    themoviedb_id: Option<RawTmdb>,
    season: Option<RawSeason>,
}

impl RawEntry {
    fn into_entry(self) -> Option<CrosswalkEntry> {
        let anilist_id = self.anilist_id.filter(|id| *id > 0)?;
        let (tmdb_tv, tmdb_movies) = match self.themoviedb_id {
            Some(tmdb) => (tmdb.tv, tmdb.movie.unwrap_or_default()),
            None => (None, Vec::new()),
        };
        Some(CrosswalkEntry {
            anilist_id,
            tmdb_tv,
            tmdb_movies,
            tmdb_season: self.season.and_then(|season| season.tmdb),
            tvdb_id: self.tvdb_id,
            anidb_id: self.anidb_id,
            mal_id: self.mal_id,
            imdb_ids: self.imdb_id.unwrap_or_default(),
        })
    }
}

/// The `themoviedb_id` object: `tv` is one id, `movie` is a list.
#[derive(Debug, Deserialize)]
struct RawTmdb {
    tv: Option<u64>,
    movie: Option<Vec<u64>>,
}

/// The `season` object. Only the TMDB season is indexed.
#[derive(Debug, Deserialize)]
struct RawSeason {
    tmdb: Option<u32>,
}
