//! One AniList entry's ids in the other trackers.
//!
//! The Fribb `anime-lists` dataset is keyed by AniList id and carries the
//! matching TMDB tv or movie ids, TVDB, AniDB, MAL and IMDb ids, and the TMDB
//! season (PLAN section 5.3). Every field except [`CrosswalkEntry::anilist_id`]
//! is optional: the dataset has entries with no TMDB id at all, and the
//! `themoviedb_id` object may name a show, one or more movies, or both.

/// The crosswalk ids known for one AniList entry.
///
/// A movie entry has [`CrosswalkEntry::tmdb_movies`] filled; a show has
/// [`CrosswalkEntry::tmdb_tv`]. The dataset never names both for one entry,
/// but both are kept as fields so a future shape needs no new type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CrosswalkEntry {
    /// The AniList id this entry is indexed under.
    pub anilist_id: i32,
    /// TMDB's show id, when the dataset names one.
    pub tmdb_tv: Option<u64>,
    /// TMDB's movie ids, in dataset order. Most entries have none or one.
    pub tmdb_movies: Vec<u64>,
    /// TMDB's season number inside [`CrosswalkEntry::tmdb_tv`].
    pub tmdb_season: Option<u32>,
    /// TheTVDB's series id.
    pub tvdb_id: Option<u64>,
    /// AniDB's anime id.
    pub anidb_id: Option<u64>,
    /// MyAnimeList's anime id.
    pub mal_id: Option<u64>,
    /// IMDb's title ids, in dataset order. Most entries have one.
    pub imdb_ids: Vec<String>,
}
