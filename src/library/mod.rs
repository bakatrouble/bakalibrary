//! Build the library plan behind `bakalibrary plan` and `bakalibrary apply`.
//!
//! The linking stage turns the matched releases and their cached metadata into
//! desired entries, the sync stage diffs them against the manifest, and
//! `apply` writes the difference. `plan` stops after printing it. Both open
//! the store at `state_dir`; the crosswalk is read from the state folder when
//! the daemon has downloaded it.

mod artwork;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use bakalibrary_engine::link::{LinkError, LinkOptions, link_library};
use bakalibrary_providers::crosswalk::{Crosswalk, FILE_NAME};
use bakalibrary_providers::http::HttpClientFactory;
use bakalibrary_providers::http::Provider;
use bakalibrary_store::Store;
use bakalibrary_sync::{Contribution, Plan, SyncError, apply};
use thiserror::Error;

pub use artwork::ImageArtwork;

use crate::config::Config;

/// A plan or apply run failed.
#[derive(Debug, Error)]
pub enum LibraryError {
    /// The HTTP client for artwork downloads could not be built.
    #[error(transparent)]
    Http(#[from] bakalibrary_providers::http::HttpError),
    /// The linking stage failed.
    #[error(transparent)]
    Link(#[from] LinkError),
    /// A store read failed.
    #[error(transparent)]
    Store(#[from] bakalibrary_store::StoreError),
    /// The reconcile failed.
    #[error(transparent)]
    Sync(#[from] SyncError),
    /// The output root could not be made absolute.
    #[error("cannot resolve the output root {}: {source}", path.display())]
    Output {
        /// The configured root.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
}

/// Build the plan; with `apply`, write it as well. Returns the text to print.
///
/// # Errors
///
/// The store cannot be opened, the linking or reconcile stage fails, the
/// artwork client cannot be built, or the output root cannot be resolved.
pub async fn run(
    database_url: &str,
    config: &Config,
    apply_changes: bool,
) -> Result<String, LibraryError> {
    let output = std::path::absolute(&config.output).map_err(|source| LibraryError::Output {
        path: config.output.clone(),
        source,
    })?;
    let store = Store::connect(database_url).await?;
    let crosswalk = load_crosswalk(config);
    let factory = HttpClientFactory::new(config.http.settings())?;
    let client = factory.client(Provider::Images)?;
    let artwork = ImageArtwork::new(client, &config.state_dir);

    let options = LinkOptions {
        naming: config.naming.names(),
        release_rank: config.naming.release_rank.clone(),
        default_sub_langs: config.naming.default_sub_langs.clone(),
        fonts_only_referenced: config.fonts.only_referenced,
        crosswalk: crosswalk.as_ref(),
    };
    let linked = link_library(&store, &options).await?;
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
    let manifest = store.manifest.list().await?;
    let plan = Plan::build(&output, &contributions, &manifest, &planned, &artwork).await?;

    let mut text = summary(&linked);
    text.push_str(&plan.render());
    if apply_changes {
        let applied = apply(&plan, &output, &store.manifest).await?;
        let _ = writeln!(
            text,
            "applied {} write{}, {} removal{}",
            applied.written,
            plural(applied.written),
            applied.removed,
            plural(applied.removed)
        );
        for conflict in &applied.conflicts {
            let _ = writeln!(text, "apply {conflict}");
        }
    }
    Ok(text)
}

/// The crosswalk copy in the state folder, when it exists and decodes.
pub(crate) fn load_crosswalk(config: &Config) -> Option<Crosswalk> {
    let path = config.state_dir.join(FILE_NAME);
    let bytes = std::fs::read(&path).ok()?;
    match Crosswalk::from_json(&bytes) {
        Ok(crosswalk) => Some(crosswalk),
        Err(error) => {
            tracing::warn!(path = %path.display(), %error, "ignoring an unreadable crosswalk");
            None
        }
    }
}

fn summary(linked: &bakalibrary_engine::link::LinkedLibrary) -> String {
    let mut text = format!(
        "{} planned release{}, {} skipped, {} duplicate{}\n",
        linked.releases.len(),
        plural(linked.releases.len()),
        linked.skipped.len(),
        linked.duplicate_count,
        plural(linked.duplicate_count)
    );
    for skipped in &linked.skipped {
        let _ = writeln!(text, "skipped {}: {}", skipped.rel_path, skipped.reason);
    }
    let _ = writeln!(
        text,
        "fonts: {} linked, {} skipped, {} unreadable, {} bytes",
        linked.fonts_linked, linked.fonts_skipped, linked.font_issues, linked.fonts_bytes
    );
    text
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}
