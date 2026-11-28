//! Library items: a film or a show with its folder, NFO document and artwork.
//!
//! The builders take decoded provider payloads and the configured title
//! choices, and produce everything that depends on metadata alone. The release
//! files (videos, sidecars, episodes) are added in [`crate::tree`], which
//! needs the scanned release and the matcher's episode map.
//!
//! An anime release whose crosswalk entry names a TMDB show is built as that
//! show (`from_grouped_anime`): the folder, `tvshow.nfo` and episodes come
//! from TMDB so every season of the franchise lands in one folder, while the
//! AniList poster, banner and tracker ids are merged in. An anime entry
//! without a TMDB show stays its own show with `[anilistid-N]`.

use std::collections::BTreeMap;

use bakalibrary_providers::anilist::Media;
use bakalibrary_providers::crosswalk::CrosswalkEntry;
use bakalibrary_providers::tmdb::{MoviePayload, SeasonPayload, ShowPayload};
use bakalibrary_schema::{EpisodeKey, ProviderKind, ProviderRef};

use crate::LayoutError;
use crate::artwork::{self, Artwork};
use crate::media;
use crate::naming::{self, FolderTag, Library};
use crate::nfo::{self, EpisodeInfo, Info, SeasonInfo, UniqueIds};
use crate::titles::Naming;

/// One film in the desired tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Movie {
    /// The provider entry the film was matched to.
    pub reference: ProviderRef,
    /// The library the folder sits in.
    pub library: Library,
    /// `Library/Title (Year) [tag]`.
    pub folder: String,
    /// `Title (Year)`, the stem of the film file.
    pub stem: String,
    /// The complete `movie.nfo`.
    pub nfo: String,
    /// Poster and fanart URLs.
    pub artwork: Artwork,
}

impl Movie {
    /// A TMDB film in the `Movies` library.
    ///
    /// # Errors
    ///
    /// The NFO cannot be serialised.
    pub fn from_tmdb(payload: &MoviePayload, naming: Naming) -> Result<Self, LayoutError> {
        let id = id(payload.id)?;
        Self::build(
            ProviderRef::new(ProviderKind::TmdbMovie, id),
            Library::Movies,
            &media::movie_info(payload, naming),
            &media::movie_ids(payload),
            artwork::movie(payload),
        )
    }

    /// An AniList film in the `Anime Movies` library.
    ///
    /// `tmdb` is the crosswalk's TMDB film, when the caller fetched it; only
    /// its backdrop is used, because `fanart.jpg` has no AniList source.
    ///
    /// # Errors
    ///
    /// The NFO cannot be serialised.
    pub fn from_anilist(
        entry: &Media,
        crosswalk: Option<&CrosswalkEntry>,
        tmdb: Option<&MoviePayload>,
        naming: Naming,
    ) -> Result<Self, LayoutError> {
        Self::build(
            ProviderRef::new(ProviderKind::Anilist, i64::from(entry.id)),
            Library::AnimeMovies,
            &media::anime_info(entry, naming),
            &media::anime_ids(entry, crosswalk),
            media::anime_movie_artwork(entry, tmdb),
        )
    }

    fn build(
        reference: ProviderRef,
        library: Library,
        info: &Info,
        ids: &UniqueIds,
        artwork: Artwork,
    ) -> Result<Self, LayoutError> {
        let folder = naming::join(
            library.folder(),
            &naming::item_folder(&info.titles.title, info.year, tag(reference)),
        );
        let stem = naming::movie_stem(&info.titles.title, info.year);
        let nfo = nfo::movie(info, ids)?;
        Ok(Self {
            reference,
            library,
            folder,
            stem,
            nfo,
            artwork,
        })
    }
}

/// One show in the desired tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Show {
    /// The show the release's assignments point at.
    pub reference: ProviderRef,
    /// The library the folder sits in.
    pub library: Library,
    /// `Library/Title (Year) [tag]`.
    pub folder: String,
    /// The display title, used for every episode stem.
    pub title: String,
    /// The complete `tvshow.nfo`.
    pub nfo: String,
    /// Poster, fanart and banner URLs.
    pub artwork: Artwork,
    /// The seasons TMDB described, keyed by season number.
    pub seasons: BTreeMap<u32, Season>,
}

impl Show {
    /// A TMDB show in the `Shows` library.
    ///
    /// # Errors
    ///
    /// An NFO cannot be serialised.
    pub fn from_tmdb(
        payload: &ShowPayload,
        seasons: &[SeasonPayload],
        naming: Naming,
    ) -> Result<Self, LayoutError> {
        let id = id(payload.id)?;
        Self::build(
            ProviderRef::new(ProviderKind::TmdbTv, id),
            Library::Shows,
            &media::show_info(payload, naming),
            &media::show_ids(payload),
            artwork::show(payload),
            seasons,
        )
    }

    /// An AniList show without a TMDB counterpart.
    ///
    /// # Errors
    ///
    /// The NFO cannot be serialised.
    pub fn from_anilist(
        entry: &Media,
        crosswalk: Option<&CrosswalkEntry>,
        naming: Naming,
    ) -> Result<Self, LayoutError> {
        Self::build(
            ProviderRef::new(ProviderKind::Anilist, i64::from(entry.id)),
            Library::Anime,
            &media::anime_info(entry, naming),
            &media::anime_ids(entry, crosswalk),
            artwork::anime(entry),
            &[],
        )
    }

    /// The TMDB show a crosswalk-grouped anime entry belongs to.
    ///
    /// Titles and episodes come from TMDB, because the folder spans several
    /// AniList entries; the AniList poster, banner and tracker ids are merged
    /// in, and the entry's other titles become `<tag>`s.
    ///
    /// # Errors
    ///
    /// An NFO cannot be serialised.
    pub fn from_grouped_anime(
        entry: &Media,
        crosswalk: &CrosswalkEntry,
        payload: &ShowPayload,
        seasons: &[SeasonPayload],
        naming: Naming,
    ) -> Result<Self, LayoutError> {
        let id = id(payload.id)?;
        let mut info = media::show_info(payload, naming);
        let anime = media::anime_titles(entry, naming);
        let original = info.titles.original.clone();
        for title in [anime.title, anime.original.unwrap_or_default()]
            .into_iter()
            .chain(anime.tags)
        {
            // Only the third title becomes a tag: the display name is the
            // title and the other title is `<originaltitle>`, so neither is
            // repeated here.
            let repeated = title.trim().is_empty()
                || title.eq_ignore_ascii_case(info.titles.title.trim())
                || original
                    .as_deref()
                    .is_some_and(|original| title.eq_ignore_ascii_case(original.trim()));
            if !repeated {
                info.tags.push(title);
            }
        }
        let mut ids = media::show_ids(payload);
        let anime_ids = media::anime_ids(entry, Some(crosswalk));
        ids.tvdb = ids.tvdb.or(anime_ids.tvdb);
        ids.imdb = ids.imdb.or(anime_ids.imdb);
        ids.anidb = anime_ids.anidb;
        ids.mal = anime_ids.mal;
        ids.anilist = anime_ids.anilist;
        Self::build(
            ProviderRef::new(ProviderKind::TmdbTv, id),
            Library::Anime,
            &info,
            &ids,
            media::grouped_anime_artwork(entry, payload),
            seasons,
        )
    }

    fn build(
        reference: ProviderRef,
        library: Library,
        info: &Info,
        ids: &UniqueIds,
        artwork: Artwork,
        seasons: &[SeasonPayload],
    ) -> Result<Self, LayoutError> {
        let folder = naming::join(
            library.folder(),
            &naming::item_folder(&info.titles.title, info.year, tag(reference)),
        );
        let title = info.titles.title.clone();
        let nfo = nfo::show(info, ids)?;
        let seasons = build_seasons(&title, seasons)?;
        Ok(Self {
            reference,
            library,
            folder,
            title,
            nfo,
            artwork,
            seasons,
        })
    }
}

/// One season inside a show.
#[derive(Clone, Debug, PartialEq)]
pub struct Season {
    /// Season number, 0 for specials.
    pub number: u32,
    /// The complete `season.nfo`.
    pub nfo: String,
    /// `poster.jpg` URL inside the season folder.
    pub poster: Option<String>,
    /// Episodes TMDB described, keyed by episode number.
    pub episodes: BTreeMap<u32, Episode>,
}

/// One episode with metadata.
#[derive(Clone, Debug, PartialEq)]
pub struct Episode {
    /// The season and episode number.
    pub key: EpisodeKey,
    /// The complete episode NFO, or nothing when TMDB had no fields to write.
    pub nfo: Option<String>,
    /// The `<video stem>-thumb.jpg` URL.
    pub still: Option<String>,
}

fn build_seasons(
    show_title: &str,
    payloads: &[SeasonPayload],
) -> Result<BTreeMap<u32, Season>, LayoutError> {
    let mut seasons = BTreeMap::new();
    for payload in payloads {
        let number = payload.season_number;
        let nfo = nfo::season(&SeasonInfo {
            number,
            name: Some(payload.name.trim().to_owned()).filter(|name| !name.is_empty()),
            plot: Some(payload.overview.trim().to_owned()).filter(|plot| !plot.is_empty()),
            premiered: payload.air_date,
        })?;
        let mut episodes = BTreeMap::new();
        for payload in &payload.episodes {
            let key = EpisodeKey::new(payload.season_number, payload.episode_number);
            let stem = naming::episode_stem(show_title, key);
            let still = artwork::episode(payload);
            let info = EpisodeInfo {
                title: Some(payload.name.trim().to_owned()).filter(|name| !name.is_empty()),
                plot: Some(payload.overview.trim().to_owned()).filter(|plot| !plot.is_empty()),
                aired: payload.air_date,
                season: key.season,
                episode: key.episode,
                thumb: still.as_ref().map(|_| format!("{stem}-thumb.jpg")),
            };
            let described = info.title.is_some() || info.plot.is_some() || info.aired.is_some();
            let nfo = described.then(|| nfo::episode(&info)).transpose()?;
            episodes.insert(key.episode, Episode { key, nfo, still });
        }
        seasons.insert(
            number,
            Season {
                number,
                nfo,
                poster: artwork::season(payload),
                episodes,
            },
        );
    }
    Ok(seasons)
}

/// The folder tag for a provider ref.
fn tag(reference: ProviderRef) -> FolderTag {
    match reference.provider {
        ProviderKind::TmdbTv | ProviderKind::TmdbMovie => FolderTag::Tmdb(reference.id),
        ProviderKind::Anilist => FolderTag::AniList(reference.id),
    }
}

/// A TMDB id as the signed id the schema uses.
fn id(value: u64) -> Result<i64, LayoutError> {
    i64::try_from(value).map_err(|_| LayoutError::Id(value))
}
