//! The AniList GraphQL client.
//!
//! Two documents cover matching (PLAN section 5.3):
//!
//! * [`AnilistClient::search`] sends `Page(media(search, type: ANIME))` and
//!   returns the romaji, english and native titles, the synonyms, format,
//!   episode count, season year, status, cover and banner.
//! * [`AnilistClient::media`] sends `Media(id: ...)` with the relation edges
//!   (`SEQUEL`, `PREQUEL`, `SIDE_STORY`, `SPECIAL`, `PARENT`, ...) the season
//!   resolver walks.
//!
//! Both go through the shared `reqwest` client from [`crate::http`], paced by
//! one governor limiter that the `x-ratelimit-limit` header corrects at
//! runtime. A `429` waits `Retry-After`, then `x-ratelimit-reset`, then a
//! minute, and is tried at most three times.
//!
//! `Media` responses are cached in `meta_record`; the policy (one day while
//! airing, fourteen days when finished) is [`refresh_after`]. Searches are
//! not cached in the table.

mod cache;
mod client;
mod error;
mod graphql;
mod rate_limit;

pub use cache::{AIRING_REFRESH, FINISHED_REFRESH, KIND, PROVIDER, refresh_after};
pub use client::{AnilistClient, DEFAULT_PAGE_SIZE, ENDPOINT};
pub use error::AnilistError;
pub use graphql::fragments::{
    FuzzyDate, Media, MediaConnection, MediaCoverImage, MediaEdge, MediaFormat, MediaQuery,
    MediaRelation, MediaStatus, MediaTitle, RelationMedia, SearchHit, SearchQuery,
};
pub use rate_limit::{DEFAULT_LIMIT_PER_MINUTE, RateLimitHeaders};
