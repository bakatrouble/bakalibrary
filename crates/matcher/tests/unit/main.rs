#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod candidate;
mod corpus;
mod decision;
mod duplicates;
mod duplicates_quality;
mod episode;
mod episode_recorded;
mod episode_show;
mod score;
mod season;
mod season_support;
mod similarity;
mod support;
