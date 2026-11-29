//! A scratch source tree, store, engine and API router for the route tests.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bakalibrary_api::{ApiState, FetchedImage, ImageFetch};
use bakalibrary_engine::pipeline::CatalogError;
use bakalibrary_engine::{Catalog, CleanupSettings, Engine, PipelineConfig, ProviderBudget};
use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::SourceRootRecord;
use bakalibrary_store::{Store, test_helpers};
use bakalibrary_sync::{ArtworkSource, SyncError};
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt as _;

use bakalibrary_api::state::parse_actor_header;

/// A scratch tree and the wired API.
pub struct Scratch {
    /// Source root.
    pub torrents: PathBuf,
    /// The trash folder the engine's cleanup settings name.
    pub trash: PathBuf,
    /// The output root the library routes read.
    pub output: PathBuf,
    /// The store.
    pub store: Store,
    /// The engine the routes call.
    pub engine: Arc<Engine>,
    /// The API router.
    pub router: Router,
    /// The fake image source, for assertions.
    pub images: Arc<FakeImages>,
    /// The fake catalog, for assertions.
    pub catalog: Arc<FakeCatalog>,
    _dir: TempDir,
}

/// One provider answer the fake catalog returns.
#[derive(Clone, Debug, Default)]
pub struct Answers {
    /// AniList search hits.
    pub anilist: Vec<Candidate>,
    /// TMDB movie hits.
    pub movies: Vec<Candidate>,
    /// TMDB show hits.
    pub shows: Vec<Candidate>,
}

/// A catalog with fixed answers.
pub struct FakeCatalog {
    answers: Answers,
    /// Every query the engine sent, in order.
    pub queries: Mutex<Vec<String>>,
}

#[async_trait]
impl Catalog for FakeCatalog {
    async fn budgets(&self) -> Vec<ProviderBudget> {
        vec![ProviderBudget {
            provider: "anilist".to_owned(),
            limit_per_minute: Some(30),
        }]
    }

    async fn search_anilist(&self, query: &str) -> Result<Vec<Candidate>, CatalogError> {
        self.queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(query.to_owned());
        Ok(self.answers.anilist.clone())
    }

    async fn anilist_media(
        &self,
        _id: i32,
    ) -> Result<Option<bakalibrary_providers::anilist::Media>, CatalogError> {
        Ok(None)
    }

    async fn search_tmdb(
        &self,
        kind: MediaKind,
        query: &str,
        _year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        self.queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(query.to_owned());
        Ok(match kind {
            MediaKind::Movie => self.answers.movies.clone(),
            MediaKind::Show => self.answers.shows.clone(),
            MediaKind::Anime => Vec::new(),
        })
    }

    async fn warm(&self, _candidate: &Candidate) -> Result<(), CatalogError> {
        Ok(())
    }
}

/// Artwork with no images.
pub struct NoArtwork;

#[async_trait]
impl ArtworkSource for NoArtwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SyncError> {
        Err(SyncError::Artwork {
            url: url.to_owned(),
            reason: "these tests have no artwork".to_owned(),
        })
    }
}

/// An image source that counts calls.
pub struct FakeImages {
    calls: AtomicUsize,
    answer: Result<FetchedImage, String>,
}

#[async_trait]
impl ImageFetch for FakeImages {
    async fn fetch(&self, _url: &str) -> Result<FetchedImage, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer.clone()
    }
}

impl FakeImages {
    /// How many downloads were attempted.
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

/// Build a scratch store with source root 1 at `<dir>/torrents`.
pub async fn scratch() -> Scratch {
    scratch_with(
        Answers::default(),
        Ok(FetchedImage {
            bytes: b"\x89PNG\r\n\x1a\nimage".to_vec(),
            content_type: Some("image/png".to_owned()),
        }),
    )
    .await
}

/// Build a scratch store with fixed provider and image answers.
pub async fn scratch_with(answers: Answers, image: Result<FetchedImage, String>) -> Scratch {
    build(answers, image, false).await
}

/// Build a scratch store with cleanup allowed and a `Zero` quiet period, so
/// freshly written folders are listed.
pub async fn scratch_with_cleanup() -> Scratch {
    build(
        Answers::default(),
        Ok(FetchedImage {
            bytes: b"\x89PNG\r\n\x1a\nimage".to_vec(),
            content_type: Some("image/png".to_owned()),
        }),
        true,
    )
    .await
}

async fn build(
    answers: Answers,
    image: Result<FetchedImage, String>,
    cleanup_enabled: bool,
) -> Scratch {
    let dir = tempfile::tempdir().expect("temporary folder");
    let torrents = dir.path().join("torrents");
    let output = dir.path().join("library");
    let trash = dir.path().join("trash");
    std::fs::create_dir_all(&torrents).expect("source root");
    std::fs::create_dir_all(&output).expect("output root");
    let store = test_helpers::connect_db_file(&dir.path().join("bakalibrary.db"))
        .await
        .expect("open scratch store");
    test_helpers::seed_source_root(
        &store,
        &SourceRootRecord {
            id: 1,
            path: torrents.display().to_string(),
            kind_hint: "anime".to_owned(),
        },
    )
    .await
    .expect("seed source root");
    let catalog = Arc::new(FakeCatalog {
        answers,
        queries: Mutex::new(Vec::new()),
    });
    let cleanup = CleanupSettings::new(
        cleanup_enabled,
        trash.clone(),
        time::Duration::ZERO,
        time::Duration::days(30),
    );
    let engine = Arc::new(
        Engine::new(
            store.clone(),
            catalog.clone(),
            Arc::new(NoArtwork),
            config(&output),
        )
        .with_cleanup(cleanup),
    );
    let images = Arc::new(FakeImages {
        calls: AtomicUsize::new(0),
        answer: image,
    });
    let state = ApiState::new(
        engine.clone(),
        store.clone(),
        output.clone(),
        json!({"output": output.display().to_string(), "web": {"user_header": "x-auth-request-user"}}),
        parse_actor_header("x-auth-request-user").expect("header"),
        dir.path().join("cache/images"),
        images.clone(),
        test_helpers::instant(0),
    );
    let router = bakalibrary_api::router(state);
    Scratch {
        torrents,
        trash,
        output,
        store,
        engine,
        router,
        images,
        catalog,
        _dir: dir,
    }
}

/// The engine settings these tests run with.
fn config(output: &Path) -> PipelineConfig {
    PipelineConfig {
        output: output.to_path_buf(),
        settle: time::Duration::seconds(60),
        thresholds: bakalibrary_matcher::Thresholds::default(),
        naming: bakalibrary_layout::Naming::default(),
        release_rank: ["bdrip", "web-dl", "webrip", "hdtv", "dvdrip"]
            .map(str::to_owned)
            .to_vec(),
        default_sub_langs: ["rus", "eng"].map(str::to_owned).to_vec(),
        fonts_only_referenced: false,
        crosswalk: None,
    }
}

/// Send a request and return status, headers and body bytes.
pub async fn send(
    router: Router,
    request: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let response = router.oneshot(request).await.expect("router answers");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .expect("body")
        .to_vec();
    (status, headers, bytes)
}

/// A GET request.
pub fn get(path: &str) -> Request<Body> {
    Request::builder()
        .uri(path)
        .body(Body::empty())
        .expect("request")
}

/// A request with a JSON body and an optional actor header.
#[allow(
    clippy::needless_pass_by_value,
    reason = "test helper: the caller writes the body inline"
)]
pub fn json_request(method: &str, path: &str, actor: Option<&str>, body: Value) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(actor) = actor {
        builder = builder.header("x-auth-request-user", actor);
    }
    builder
        .body(Body::from(serde_json::to_vec(&body).expect("json")))
        .expect("request")
}

/// A bodyless request with an optional actor header.
pub fn actor_request(method: &str, path: &str, actor: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(actor) = actor {
        builder = builder.header("x-auth-request-user", actor);
    }
    builder.body(Body::empty()).expect("request")
}

/// The JSON body of a response.
pub fn body_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("a JSON body")
}

mod fixtures;
pub use fixtures::*;
