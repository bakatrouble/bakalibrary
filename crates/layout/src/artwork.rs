//! Choosing the artwork for a library item.
//!
//! PLAN section 5.6: AniList's `coverImage.extraLarge` is the poster and its
//! `bannerImage` the banner; TMDB supplies posters, backdrops, season posters
//! and episode stills at the sizes its payload already holds (posters at
//! `w185`, backdrops at `original`, stills at `w300`). A textless image is
//! preferred by the payload's own [`Images`] helper, so the layout takes the
//! URL it picked instead of guessing again.
//!
//! A grouped anime show mixes both sources: the AniList poster and banner
//! stay, and the TMDB backdrop becomes the fanart because AniList has none.
//! The fallback order is AniList first for anime.

use bakalibrary_providers::anilist::Media;
use bakalibrary_providers::tmdb::{EpisodePayload, MoviePayload, SeasonPayload, ShowPayload};

/// The folder-level artwork of one item, as provider URLs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Artwork {
    /// `poster.jpg`.
    pub poster: Option<String>,
    /// `fanart.jpg`.
    pub fanart: Option<String>,
    /// `banner.jpg`.
    pub banner: Option<String>,
}

impl Artwork {
    /// Fill every field this set lacks from `other`.
    #[must_use]
    pub fn fill_from(mut self, other: Self) -> Self {
        self.poster = self.poster.or(other.poster);
        self.fanart = self.fanart.or(other.fanart);
        self.banner = self.banner.or(other.banner);
        self
    }

    /// True when there is nothing to download.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.poster.is_none() && self.fanart.is_none() && self.banner.is_none()
    }
}

/// The poster and banner of an AniList entry.
///
/// AniList has no fanart: its banner is the wide image, and the TMDB backdrop
/// of a crosswalk-grouped show supplies `fanart.jpg`.
#[must_use]
pub fn anime(media: &Media) -> Artwork {
    let cover = media.cover_image.as_ref();
    Artwork {
        poster: cover
            .and_then(|cover| cover.extra_large.as_deref().or(cover.large.as_deref()))
            .and_then(url),
        fanart: None,
        banner: media.banner_image.as_deref().and_then(url),
    }
}

/// The poster and backdrop of a TMDB film.
#[must_use]
pub fn movie(payload: &MoviePayload) -> Artwork {
    Artwork {
        poster: payload.images.poster().map(|image| image.url.clone()),
        fanart: payload.images.backdrop().map(|image| image.url.clone()),
        banner: None,
    }
}

/// The poster and backdrop of a TMDB show.
#[must_use]
pub fn show(payload: &ShowPayload) -> Artwork {
    Artwork {
        poster: payload.images.poster().map(|image| image.url.clone()),
        fanart: payload.images.backdrop().map(|image| image.url.clone()),
        banner: None,
    }
}

/// The poster inside a season folder.
#[must_use]
pub fn season(payload: &SeasonPayload) -> Option<String> {
    payload.images.poster().map(|image| image.url.clone())
}

/// The still of one episode, named `<video stem>-thumb.jpg` by the tree.
#[must_use]
pub fn episode(payload: &EpisodePayload) -> Option<String> {
    payload.still.as_ref().map(|still| still.url.clone())
}

/// A non-empty URL, or nothing.
fn url(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.trim().to_owned())
}
