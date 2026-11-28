//! The Fribb `anime-lists` crosswalk (PLAN section 5.3).
//!
//! [`CrosswalkLoader`] downloads `anime-list-full.json` through the shared
//! HTTP stack, revalidating the copy on disk with its `ETag`, and
//! [`Crosswalk`] indexes the result by AniList id. Each [`CrosswalkEntry`]
//! carries the TMDB tv or movie ids, the TMDB season, and the TVDB, AniDB, MAL
//! and IMDb ids the matcher and the layout need.
//!
//! Searches and provider entries are cached elsewhere; this crosswalk is one
//! file and is validated by its ETag, so it never touches `meta_record`.

mod entry;
mod error;
mod index;
mod loader;

pub use entry::CrosswalkEntry;
pub use error::CrosswalkError;
pub use index::Crosswalk;
pub use loader::{CrosswalkLoader, FILE_NAME, SOURCE_URL};
