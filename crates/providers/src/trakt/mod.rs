//! The Trakt search client: the fallback for titles TMDB's own search misses.
//!
//! Trakt's search is typo-tolerant where TMDB's is not, and each hit carries
//! the TMDB id of the same title. [`TraktClient::search`] returns the hits;
//! [`TraktClient::aliases`] returns the other titles an entry is known by, in
//! other languages and spellings (`Adams Æbler` for `Adam's Apples`). Both go
//! through the shared middleware client, so the proxy, timeout, user agent and
//! retry policy from `[http]` apply.
//!
//! The client sends the client ID as `trakt-api-key` and the API version as
//! `trakt-api-version: 2`, as the Trakt API requires for every call.

mod client;
mod payload;

pub use client::{TraktClient, TraktError};
pub use payload::{Alias, Ids, SearchHit, TraktItem};
