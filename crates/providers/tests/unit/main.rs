#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod anilist;
mod anilist_live;
mod anilist_policy;
mod crosswalk;
mod crosswalk_live;
mod limits;
mod logs;
mod proxy;
mod retry;
mod settings;
mod support;
mod tmdb;
mod tmdb_cache;
mod tmdb_live;
mod tmdb_policy;
mod trakt;
