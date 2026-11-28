#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod cli;
mod config;
mod inspect;
mod overrides;
mod support;
