//! The TMDB client (PLAN sections 5.3 and 5.6).
//!
//! * search: `search/movie` and `search/tv`, with the release year when there
//!   is one, in Russian for a Cyrillic title and in the configured metadata
//!   language otherwise;
//! * details: a movie, a show with its seasons and external ids, a season
//!   with its episodes, and one episode, each with the artwork the layout
//!   downloads;
//! * the metadata cache: every payload is kept in `meta_record`, keyed as
//!   [`cache`] describes, and refreshed after a day while it airs and after a
//!   fortnight once it has finished.
//!
//! Everything is sent through the shared HTTP stack from [`crate::http`], so
//! the proxy settings apply (spike: tmdb-client). [`TmdbClient`] takes a token
//! from `BAKALIBRARY__TMDB_TOKEN`; nothing here reads configuration.

pub mod cache;
mod client;
mod convert;
mod error;
mod language;
mod payload;

pub use client::TmdbClient;
pub use error::TmdbError;
pub use language::{primary_language, search_language};
pub use payload::{
    Artwork, CachedPayload, EpisodePayload, Images, MoviePayload, SeasonPayload, SeasonSummary,
    ShowPayload,
};

// The crate's own types the matcher scores and the layout names files with.
pub use tmdb_rs::{Language, MovieShort, TvShort};
