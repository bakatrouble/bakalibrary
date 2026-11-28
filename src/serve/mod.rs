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
use bakalibrary_engine::{Engine, PipelineConfig, ProviderCatalog};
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
    let factory = HttpClientFactory::new(config.http.settings())?;
    let catalog = provider_catalog(&factory, &store, config, secrets);
    let artwork = Arc::new(library::ImageArtwork::new(
        factory.client(Provider::Images)?,
    ));
    let engine = Arc::new(Engine::new(
        store.clone(),
        catalog,
        artwork,
        pipeline_config(config, &output),
    ));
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
fn provider_catalog(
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
    Arc::new(ProviderCatalog::new(anilist, tmdb))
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
