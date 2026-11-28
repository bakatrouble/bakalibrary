#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod constraints;
mod fixtures;
mod lifecycle;
mod manifest;
mod meta;
mod overrides;
mod repos;
mod roundtrip;
mod schema;
mod support;
