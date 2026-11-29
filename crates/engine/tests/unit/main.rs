#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a panic is the failure report"
)]

mod actions;
mod catalog;
mod cleanup;
mod engine_decisions;
mod engine_pipeline;
mod events_bus;
mod link;
mod offset;
mod pipeline_helpers;
mod prefer;
mod preview_cache;
mod queue;
mod rematch;
mod send;
mod support;
