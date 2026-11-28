#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod limits;
mod logs;
mod proxy;
mod retry;
mod settings;
mod support;
