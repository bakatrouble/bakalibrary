//! The `serve` command: open the store, wire the engine, start the watcher
//! and the engine worker, and serve the API plus the embedded web bundle.
//!
//! The binary owns all configuration and all HTTP clients; the API crate only
//! sees the engine, the store and the small seams it needs. That keeps the
//! proxy settings and the provider clients in one place (PLAN section 5.10).

mod images;
mod worker;

use std::sync::Arc;

use axum::Router;
use bakalibrary_api::ApiState;
use bakalibrary_api::state::parse_actor_header;
use bakalibrary_engine::{CleanupSettings, Engine, PipelineConfig, ProviderCatalog};
use bakalibrary_providers::anilist::AnilistClient;
use bakalibrary_providers::http::{HttpClientFactory, Provider};
use bakalibrary_providers::tmdb::TmdbClient;
use bakalibrary_store::Store;
use bakalibrary_store::records::SourceRootRecord;
use bakalibrary_watch::{Daemon, Settings, SourceRoot};
use time::OffsetDateTime;

use crate::config::{Config, Secrets, SourceKind};
use crate::error::Error;
use crate::library;
use crate::serve::images::HttpImages;

/// Run the daemon until the process is asked to stop.
///
/// # Errors
///
/// The state folder, the store, a client or a source root cannot be used, the
/// API router cannot be built, or the listener cannot bind.
pub async fn run(config: &Config, secrets: &Secrets) -> Result<(), Error> {
    let state_dir = absolute(&config.state_dir)?;
    let output = absolute(&config.output)?;
    let database_url = format!("sqlite://{}", state_dir.join("bakalibrary.db").display());
    let store = Store::connect(&database_url).await?;
    let roots = register_roots(&store, config).await?;
    let cleanup = cleanup_settings(config, &roots);
    let factory = HttpClientFactory::new(config.http.settings())?;
    let catalog = provider_catalog(&factory, &store, config, secrets);
    let artwork = Arc::new(library::ImageArtwork::new(
        factory.client(Provider::Images)?,
        &state_dir,
    ));
    let engine = Arc::new(
        Engine::new(
            store.clone(),
            catalog,
            artwork,
            pipeline_config(config, &output),
        )
        .with_cleanup(cleanup),
    );
    let actor_header = parse_actor_header(&config.web.user_header).map_err(Error::Serve)?;
    let image_fetch = Arc::new(HttpImages::new(
        factory.client_without_redirects(Provider::Images)?,
    ));
    let api_state = ApiState::new(
        engine.clone(),
        store.clone(),
        output,
        config.public_view(),
        actor_header,
        state_dir.join("cache").join("images"),
        image_fetch,
        OffsetDateTime::now_utc(),
    );
    let app = app(api_state);
    let watcher = Daemon::new(
        store,
        engine.queue().clone(),
        engine.events().clone(),
        watch_roots(&roots),
        Settings {
            rescan_every: Some(std::time::Duration::from_secs(
                config.rescan_hours.saturating_mul(3600),
            )),
            ..Settings::default()
        },
    )?;
    worker::spawn(engine.clone());
    tokio::spawn(async move {
        if let Err(error) = watcher.run().await {
            tracing::error!(%error, "the watcher stopped");
        }
    });

    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .map_err(|error| Error::Serve(format!("cannot listen on {}: {error}", config.listen)))?;
    tracing::info!(listen = %config.listen, "serving the API and the web UI");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
        .map_err(|error| Error::Serve(format!("the HTTP server stopped: {error}")))?;
    Ok(())
}

/// The served router: the API, its document and the web bundle.
///
/// The SPA is merged last, so an unknown `/api` path keeps its JSON 404.
pub fn app(api_state: ApiState) -> Router {
    bakalibrary_api::router(api_state)
        .merge(crate::openapi::router())
        .merge(crate::web::spa_router())
}

/// Register every configured source root and return the stored rows.
async fn register_roots(store: &Store, config: &Config) -> Result<Vec<SourceRootRecord>, Error> {
    let mut roots = Vec::with_capacity(config.source.len());
    for source in &config.source {
        let path = absolute(&source.path)?;
        if !path.is_dir() {
            return Err(Error::Serve(format!(
                "source root {} is not a folder",
                path.display()
            )));
        }
        let hint = match source.kind {
            SourceKind::Anime => "anime",
            SourceKind::Auto => "auto",
        };
        roots.push(
            store
                .sources
                .ensure(&path.display().to_string(), hint)
                .await?,
        );
    }
    Ok(roots)
}

/// Build the provider catalog from whichever clients this process can build.
///
/// A missing TMDB token is not an error: the TMDB routes then answer
/// "not configured" instead of taking the service down.
pub(crate) fn provider_catalog(
    factory: &HttpClientFactory,
    store: &Store,
    config: &Config,
    secrets: &Secrets,
) -> Arc<dyn bakalibrary_engine::Catalog> {
    let anilist = match AnilistClient::new(factory, store.meta.clone()) {
        Ok(client) => Some(client),
        Err(error) => {
            tracing::warn!(%error, "AniList is not configured");
            None
        }
    };
    let tmdb = secrets.tmdb_token.as_deref().and_then(|token| {
        match TmdbClient::new(
            factory,
            token,
            &config.naming.metadata_language,
            store.meta.clone(),
        ) {
            Ok(client) => Some(client),
            Err(error) => {
                tracing::warn!(%error, "TMDB is not configured");
                None
            }
        }
    });
    let trakt = secrets.trakt_client_id.as_deref().and_then(|key| {
        match bakalibrary_providers::trakt::TraktClient::new(factory, key) {
            Ok(client) => Some(client),
            Err(error) => {
                tracing::warn!(%error, "Trakt is not configured");
                None
            }
        }
    });
    Arc::new(ProviderCatalog::new(anilist, tmdb, trakt))
}

/// The cleanup settings, with the startup rename probe applied.
///
/// A configured trash folder that cannot be reached by `rename` from every
/// source root turns the actions off: the list still works, but the daemon
/// never proposes a move it cannot make. The probe is one folder renamed into
/// the trash and back, because a matching `st_dev` does not prove it inside a
/// container (PLAN section 5.11).
fn cleanup_settings(config: &Config, roots: &[SourceRootRecord]) -> CleanupSettings {
    let Some(trash_dir) = absolute_trash(config) else {
        return CleanupSettings::disabled();
    };
    let mut settings = CleanupSettings::new(
        config.cleanup.enabled,
        trash_dir,
        time::Duration::hours(i64::try_from(config.cleanup.min_age_hours).unwrap_or(i64::MAX)),
        time::Duration::days(i64::try_from(config.cleanup.purge_after_days).unwrap_or(i64::MAX)),
    );
    if settings.enabled && !probe_roots(roots, &settings.trash_dir) {
        settings.enabled = false;
    }
    settings
}

/// Resolve the configured trash folder, or report why cleanup cannot run.
fn absolute_trash(config: &Config) -> Option<std::path::PathBuf> {
    match std::path::absolute(&config.cleanup.trash_dir) {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::error!(
                path = %config.cleanup.trash_dir.display(),
                %error,
                "cleanup is off: the trash folder cannot be resolved"
            );
            None
        }
    }
}

/// Rename a probe folder from every root into the trash and back.
fn probe_roots(roots: &[SourceRootRecord], trash: &std::path::Path) -> bool {
    for root in roots {
        let path = std::path::Path::new(&root.path);
        if let Err(error) = bakalibrary_engine::cleanup::probe::probe(path, trash) {
            tracing::error!(%error, "cleanup is off: the startup rename probe failed");
            return false;
        }
    }
    true
}

/// The engine settings the config describes.
fn pipeline_config(config: &Config, output: &std::path::Path) -> PipelineConfig {
    PipelineConfig {
        output: output.to_path_buf(),
        settle: time::Duration::seconds(i64::try_from(config.settle_secs).unwrap_or(i64::MAX)),
        thresholds: config.matching.thresholds(),
        naming: config.naming.names(),
        release_rank: config.naming.release_rank.clone(),
        default_sub_langs: config.naming.default_sub_langs.clone(),
        fonts_only_referenced: config.fonts.only_referenced,
        crosswalk: library::load_crosswalk(config),
    }
}

/// The watched roots, as the watcher takes them.
fn watch_roots(records: &[SourceRootRecord]) -> Vec<SourceRoot> {
    records
        .iter()
        .map(|record| SourceRoot::new(record.id, record.path.clone()))
        .collect()
}

/// Make a configured path absolute.
fn absolute(path: &std::path::Path) -> Result<std::path::PathBuf, Error> {
    std::path::absolute(path).map_err(|source| Error::StateDir {
        path: path.to_path_buf(),
        source,
    })
}

/// Wait for Ctrl-C or SIGTERM.
async fn shutdown() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "cannot listen for Ctrl-C");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::error!(%error, "cannot listen for SIGTERM"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
