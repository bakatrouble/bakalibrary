//! Conversions from the `tmdb-rs` types into the cached payloads.
//!
//! `tmdb-rs` types are deserialization-only, so a details response cannot be
//! serialized back into `meta_record` as the crate decoded it. This module
//! copies the fields the pipeline uses into [`super::payload`]'s types, which
//! round-trip, and computes the artwork URLs with the crate's size helpers
//! while the typed image values are still at hand.

use super::payload::{
    Artwork, EpisodePayload, Images, MoviePayload, SeasonPayload, SeasonSummary, ShowPayload,
};

/// A movie's details and images.
pub(super) fn movie(details: &tmdb_rs::MovieDetails, images: &tmdb_rs::Images) -> MoviePayload {
    MoviePayload {
        id: details.id,
        title: details.name.clone(),
        original_title: details.original_name.clone(),
        overview: details.overview.clone(),
        tagline: details.tagline.clone(),
        release_date: details.release_date,
        status: details.status.clone(),
        runtime: details.runtime,
        original_language: code(details.original_language),
        vote_average: details.vote_average,
        vote_count: details.vote_count,
        genres: genres(&details.genres),
        imdb_id: details.imdb_id.clone(),
        website: details.website.clone(),
        images: artwork(images, details.poster.as_ref(), details.backdrop.as_ref()),
    }
}

/// A show's details, images and external ids.
pub(super) fn show(
    details: &tmdb_rs::TvDetails,
    images: &tmdb_rs::Images,
    external: Option<&tmdb_rs::ExternalIds>,
) -> ShowPayload {
    ShowPayload {
        id: details.id,
        name: details.name.clone(),
        original_name: details.original_name.clone(),
        overview: details.overview.clone(),
        tagline: details.tagline.clone(),
        first_air_date: details.release_date,
        last_air_date: details.last_air_date,
        status: details.status.clone(),
        in_production: details.in_production,
        number_of_seasons: details.number_of_seasons,
        number_of_episodes: details.number_of_episodes,
        original_language: code(details.original_language),
        vote_average: details.vote_average,
        vote_count: details.vote_count,
        genres: genres(&details.genres),
        imdb_id: external.and_then(|ids| ids.imdb_id.clone()),
        tvdb_id: external.and_then(|ids| ids.tvdb_id),
        website: details.website.clone(),
        seasons: details.seasons.iter().map(season_summary).collect(),
        images: artwork(images, details.poster.as_ref(), details.backdrop.as_ref()),
    }
}

/// A season's details, images and episodes.
pub(super) fn season(details: &tmdb_rs::SeasonDetails, images: &tmdb_rs::Images) -> SeasonPayload {
    SeasonPayload {
        id: details.id,
        season_number: details.season_number,
        name: details.name.clone(),
        overview: details.overview.clone(),
        air_date: details.air_date,
        images: artwork(images, details.poster.as_ref(), None),
        episodes: details
            .episodes
            .iter()
            .map(EpisodePayload::from_episode)
            .collect(),
    }
}

/// One episode's own details.
pub(super) fn episode(details: &tmdb_rs::EpisodeDetails) -> EpisodePayload {
    EpisodePayload {
        id: details.id,
        name: details.name.clone(),
        overview: details.overview.clone(),
        episode_number: details.episode_number,
        season_number: details.season_number,
        runtime: details.runtime,
        still: details.still.as_ref().map(still),
        air_date: details.air_date,
        vote_average: details.vote_average,
        vote_count: details.vote_count,
    }
}

impl EpisodePayload {
    /// The episode fields a season's episode list carries.
    fn from_episode(episode: &tmdb_rs::Episode) -> Self {
        Self {
            id: episode.id,
            name: episode.name.clone(),
            overview: episode.overview.clone(),
            episode_number: episode.episode_number,
            season_number: episode.season_number,
            runtime: episode.runtime,
            still: episode.still.as_ref().map(still),
            air_date: episode.air_date,
            vote_average: episode.vote_average,
            vote_count: episode.vote_count,
        }
    }
}

/// The season stub inside a show's details.
fn season_summary(season: &tmdb_rs::SeasonShort) -> SeasonSummary {
    SeasonSummary {
        season_number: season.season_number,
        name: season.name.clone(),
        episode_count: season.episode_count,
        overview: season.overview.clone().unwrap_or_default(),
        air_date: season.air_date,
        poster: season.poster.as_ref().map(poster_path_art),
    }
}

/// The image lists, with the entry's own poster and backdrop as a fallback
/// when the images endpoint returned none.
fn artwork(
    images: &tmdb_rs::Images,
    poster: Option<&tmdb_rs::Poster>,
    backdrop: Option<&tmdb_rs::Backdrop>,
) -> Images {
    let mut posters: Vec<Artwork> = images.posters.iter().map(poster_art).collect();
    if posters.is_empty()
        && let Some(fallback) = poster
    {
        posters.push(poster_path_art(fallback));
    }
    let mut backdrops: Vec<Artwork> = images.backdrops.iter().map(backdrop_art).collect();
    if backdrops.is_empty()
        && let Some(fallback) = backdrop
    {
        backdrops.push(backdrop_path_art(fallback));
    }
    Images { posters, backdrops }
}

/// A poster from the images endpoint, at `Poster::w185`.
fn poster_art(image: &tmdb_rs::Image<tmdb_rs::Poster>) -> Artwork {
    Artwork {
        path: image.file.path().to_owned(),
        url: image.file.w185(),
        language: code(image.language),
        width: image.width,
        height: image.height,
        vote_average: image.vote_average,
        vote_count: image.vote_count,
    }
}

/// A backdrop from the images endpoint, at `Backdrop::original`.
fn backdrop_art(image: &tmdb_rs::Image<tmdb_rs::Backdrop>) -> Artwork {
    Artwork {
        path: image.file.path().to_owned(),
        url: image.file.original(),
        language: code(image.language),
        width: image.width,
        height: image.height,
        vote_average: image.vote_average,
        vote_count: image.vote_count,
    }
}

/// A bare `poster_path`, at `Poster::w185`; TMDB gave no size or votes.
fn poster_path_art(poster: &tmdb_rs::Poster) -> Artwork {
    Artwork {
        path: poster.path().to_owned(),
        url: poster.w185(),
        language: None,
        width: 0,
        height: 0,
        vote_average: 0.0,
        vote_count: 0,
    }
}

/// A bare `backdrop_path`, at `Backdrop::original`.
fn backdrop_path_art(backdrop: &tmdb_rs::Backdrop) -> Artwork {
    Artwork {
        path: backdrop.path().to_owned(),
        url: backdrop.original(),
        language: None,
        width: 0,
        height: 0,
        vote_average: 0.0,
        vote_count: 0,
    }
}

/// An episode still, at `Still::w300`; a still has no language.
fn still(still: &tmdb_rs::Still) -> Artwork {
    Artwork {
        path: still.path().to_owned(),
        url: still.w300(),
        language: None,
        width: 0,
        height: 0,
        vote_average: 0.0,
        vote_count: 0,
    }
}

/// Genre names, in TMDB's order.
fn genres(genres: &[tmdb_rs::Genre]) -> Vec<String> {
    genres.iter().map(|genre| genre.name.clone()).collect()
}

/// A TMDB language as its code; a language without 639-1 falls back to 639-3.
fn code(language: Option<tmdb_rs::Language>) -> Option<String> {
    language.map(|language| {
        language
            .to_639_1()
            .unwrap_or_else(|| language.to_639_3())
            .to_owned()
    })
}
