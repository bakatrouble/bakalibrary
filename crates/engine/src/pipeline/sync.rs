//! Relink the library, preview the reconcile, or apply it.
//!
//! The linking stage works on every matched release at once, so duplicate
//! ranking and shared show documents see the whole library. The sync stage
//! then diffs the desired entries against the manifest and writes the
//! difference (PLAN sections 5.7 and 9.3).
//!
//! Releases in `review`, `ignored` and `pending` are not planned: their
//! manifest rows are kept until a person or a later run decides, as PLAN
//! section 5.7 says. Only matched, empty and duplicate-losing releases are in
//! the planned set, so a pass in flight never disturbs a release awaiting a
//! decision.

use std::collections::BTreeSet;

use bakalibrary_sync::{Contribution, Plan, apply};
use serde_json::json;

use super::Pipeline;
use crate::error::EngineError;
use crate::events::{Event, EventKind};
use crate::link::{LinkOptions, LinkedLibrary, link_library};

/// What one reconcile wrote and left alone.
#[derive(Clone, Debug, Default)]
pub struct SyncReport {
    /// Paths created or retargeted.
    pub written: usize,
    /// Paths removed.
    pub removed: usize,
    /// Paths the plan left alone.
    pub conflicts: usize,
    /// Releases the plan owns.
    pub planned: usize,
    /// Releases that lost a duplicate slot.
    pub duplicates: usize,
    /// Matched releases the layout could not plan.
    pub skipped: Vec<crate::link::SkippedRelease>,
}

/// The linked library and the operations its reconcile would perform.
///
/// The plan still downloads artwork, because an image hash decides between
/// "unchanged" and "retarget" (PLAN section 5.7); nothing is written.
pub struct Preview {
    /// The linked releases, skipped releases and duplicate report.
    pub linked: LinkedLibrary,
    /// The operations a reconcile would perform and the conflicts it found.
    pub plan: Plan,
}

/// The linking options the pipeline config describes.
fn link_options(config: &super::PipelineConfig) -> LinkOptions<'_> {
    LinkOptions {
        naming: config.naming,
        release_rank: config.release_rank.clone(),
        default_sub_langs: config.default_sub_langs.clone(),
        fonts_only_referenced: config.fonts_only_referenced,
        crosswalk: config.crosswalk.as_ref(),
    }
}

/// Link the library and diff it against the manifest without writing.
pub(crate) async fn preview(pipeline: &Pipeline<'_>) -> Result<Preview, EngineError> {
    if !pipeline.config.output.is_absolute() {
        return Err(EngineError::Output {
            path: pipeline.config.output.clone(),
        });
    }
    let linked = link_library(pipeline.store, &link_options(pipeline.config)).await?;
    let contributions: Vec<Contribution> = linked
        .releases
        .iter()
        .map(|release| Contribution::release(release.release_id, release.entries.clone()))
        .chain(std::iter::once(Contribution::global(linked.global.clone())))
        .collect();
    let planned: BTreeSet<i64> = linked
        .releases
        .iter()
        .map(|release| release.release_id)
        .collect();
    let manifest = pipeline.store.manifest.list().await?;
    let plan = Plan::build(
        &pipeline.config.output,
        &contributions,
        &manifest,
        &planned,
        pipeline.artwork,
    )
    .await?;
    Ok(Preview { linked, plan })
}

/// Link the library and apply the plan.
pub(crate) async fn reconcile(
    pipeline: &Pipeline<'_>,
    now: time::OffsetDateTime,
    actor: Option<&str>,
) -> Result<SyncReport, EngineError> {
    let Preview { linked, plan } = preview(pipeline).await?;
    let applied = apply(&plan, &pipeline.config.output, &pipeline.store.manifest).await?;

    for release in &linked.releases {
        if release.entries.is_empty() {
            continue;
        }
        pipeline
            .events
            .publish(Event::new(
                EventKind::ReleaseLinked,
                now,
                Some(release.release_id),
                json!({"entries": release.entries.len()}),
            ))
            .await?;
    }
    for skipped in &linked.skipped {
        pipeline
            .events
            .publish(Event::new(
                EventKind::ReleaseSkipped,
                now,
                Some(skipped.release_id),
                json!({"rel_path": skipped.rel_path, "reason": skipped.reason}),
            ))
            .await?;
    }
    pipeline
        .events
        .publish(Event::new(
            EventKind::SyncApplied,
            now,
            None,
            crate::actions::payload(
                json!({
                    "written": applied.written,
                    "removed": applied.removed,
                    "conflicts": applied.conflicts.len(),
                    "planned": linked.releases.len(),
                    "duplicates": linked.duplicate_count,
                }),
                actor,
            ),
        ))
        .await?;
    Ok(SyncReport {
        written: applied.written,
        removed: applied.removed,
        conflicts: applied.conflicts.len(),
        planned: linked.releases.len(),
        duplicates: linked.duplicate_count,
        skipped: linked.skipped,
    })
}
