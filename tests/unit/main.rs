#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod artwork;
mod cli;
mod config;
mod explain;
mod inspect;
mod openapi;
mod overrides;
mod support;
