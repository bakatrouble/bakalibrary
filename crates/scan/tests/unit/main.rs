#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod classify;
mod corpus;
mod grouping;
mod ignore_globs;
mod release_path;
mod scan_release;
mod snapshot;
mod support;
