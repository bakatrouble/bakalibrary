#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod constraints;
mod events;
mod files;
mod fixtures;
mod lifecycle;
mod manifest;
mod meta;
mod overrides;
mod release_move;
mod release_scan;
mod repos;
mod roundtrip;
mod schema;
mod sources;
mod support;
mod trash;
