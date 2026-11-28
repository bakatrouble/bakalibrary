//! The engine worker: every tick, run the releases whose settle window ended.
//!
//! The watcher only marks releases dirty; the engine owns the settle window
//! and the pipeline. One task drains it so the HTTP server never blocks on a
//! scan, and a failed batch is logged and retried on the next tick because the
//! queue keeps an entry until a pass takes it.

use std::sync::Arc;

use bakalibrary_engine::Engine;
use time::OffsetDateTime;

/// How often the worker looks for due releases.
const TICK: std::time::Duration = std::time::Duration::from_secs(1);

/// How often the cleanup trash is swept for items past their purge date.
const PURGE_TICK: std::time::Duration = std::time::Duration::from_secs(3600);

/// Start the worker and the trash purge; the tasks run for the life of the
/// process.
pub fn spawn(engine: Arc<Engine>) {
    spawn_worker(engine.clone());
    spawn_purge(engine);
}

fn spawn_worker(engine: Arc<Engine>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(TICK);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            run_once(&engine).await;
        }
    });
}

/// Purge at startup and every [`PURGE_TICK`].
///
/// The first interval tick is immediate, so a restart sweeps a trash whose
/// items became due while the daemon was down. Cleanup being off makes the
/// purge a no-op.
fn spawn_purge(engine: Arc<Engine>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(PURGE_TICK);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            purge_once(&engine).await;
        }
    });
}

async fn purge_once(engine: &Engine) {
    match engine.purge_trash(OffsetDateTime::now_utc()).await {
        Ok(purged) => report_purged(purged),
        Err(error) => report_purge_failure(&error),
    }
}

fn report_purged(purged: usize) {
    if purged > 0 {
        tracing::info!(purged, "cleanup trash purged");
    }
}

fn report_purge_failure(error: &bakalibrary_engine::EngineError) {
    tracing::error!(%error, "cleanup trash purge failed");
}

/// Drain the due releases once.
async fn run_once(engine: &Engine) {
    match engine.run_due(OffsetDateTime::now_utc()).await {
        Ok(report) => report_pass(report.releases.len(), &report.failures),
        Err(error) => tracing::error!(%error, "engine pass failed"),
    }
}

/// Log one completed pass and its per-release failures.
fn report_pass(releases: usize, failures: &[bakalibrary_engine::ReleaseFailure]) {
    if releases == 0 && failures.is_empty() {
        return;
    }
    tracing::info!(releases, failures = failures.len(), "engine pass");
    for failure in failures {
        log_failure(failure);
    }
}

/// Log one release failure.
fn log_failure(failure: &bakalibrary_engine::ReleaseFailure) {
    tracing::warn!(
        root_id = failure.key.root_id,
        rel_path = %failure.key.rel_path,
        reason = %failure.reason,
        "release failed"
    );
}
