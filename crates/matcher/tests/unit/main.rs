#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod candidate;
mod corpus;
mod decision;
mod score;
mod similarity;
mod support;
