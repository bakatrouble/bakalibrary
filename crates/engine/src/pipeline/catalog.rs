//! The provider answers the matching stage needs.
//!
//! [`Catalog`] is the seam between the pure matcher and the network: the
//! engine owns the decision (queries, scoring, season resolution), while the
//! catalog only searches and returns entries. [`ProviderCatalog`] implements
//! it over the AniList and TMDB clients; tests implement it with fixed
//! answers and a store that already holds the metadata the layout reads.
//!
//! `warm` caches everything the linking stage will ask for: one AniList entry,
//! one TMDB film, or a TMDB show together with every season the payload
//! lists. Matching a release therefore leaves a plan run with no provider
//! request to make.

use async_trait::async_trait;
use bakalibrary_matcher::candidate::Candidate;
use bakalibrary_providers::anilist::{AnilistClient, AnilistError, Media};
use bakalibrary_providers::tmdb::{TmdbClient, TmdbError};
use bakalibrary_schema::MediaKind;
use thiserror::Error;

/// Why a provider answer could not be fetched.
#[derive(Debug, Error)]
pub enum CatalogError {
    /// The AniList request failed.
    #[error("AniList: {0}")]
    Anilist(#[from] AnilistError),
    /// The TMDB request failed.
    #[error("TMDB: {0}")]
    Tmdb(#[from] TmdbError),
    /// The route asked for a provider this process has no client for (a
    /// missing TMDB token, for example).
    #[error("{0} is not configured")]
    NotConfigured(&'static str),
    /// A provider id in a candidate is not the shape the client takes.
    #[error("invalid provider id {0:?}")]
    InvalidId(String),
    /// An answer the pipeline needs was not found.
    #[error("{0}")]
    Missing(String),
}

/// One provider's rate-limit budget, for the Dashboard.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderBudget {
    /// Provider name (`anilist`, `tmdb`).
    pub provider: String,
    /// Requests allowed per minute, when the provider is paced.
    pub limit_per_minute: Option<u32>,
}

/// Search providers and fetch the entries the layout needs.
#[async_trait]
pub trait Catalog: Send + Sync {
    /// The provider rate-limit budgets this catalog knows about.
    ///
    /// The default is empty, so a test catalog or a provider without pacing
    /// needs no implementation.
    async fn budgets(&self) -> Vec<ProviderBudget> {
        Vec::new()
    }

    /// Search anime by title.
    ///
    /// # Errors
    ///
    /// The provider request failed, or no AniList client is configured.
    async fn search_anilist(&self, query: &str) -> Result<Vec<Candidate>, CatalogError>;

    /// One AniList entry with its relations.
    ///
    /// # Errors
    ///
    /// The provider request failed, or no AniList client is configured.
    async fn anilist_media(&self, id: i32) -> Result<Option<Media>, CatalogError>;

    /// Search a TMDB film (`Movie`) or show (`Show`) by title.
    ///
    /// # Errors
    ///
    /// The provider request failed, or no TMDB client is configured.
    async fn search_tmdb(
        &self,
        kind: MediaKind,
        query: &str,
        year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError>;

    /// Cache the details (and, for a show, the seasons) of a chosen entry.
    ///
    /// # Errors
    ///
    /// The provider request failed, the entry does not exist, or the provider
    /// is not configured.
    async fn warm(&self, candidate: &Candidate) -> Result<(), CatalogError>;
}

/// The production catalog over the shared provider clients.
///
/// Each client is optional because a deployment may have no TMDB token; the
/// route that needs the missing one then fails that release with
/// [`CatalogError::NotConfigured`] instead of taking down the pipeline.
pub struct ProviderCatalog {
    anilist: Option<AnilistClient>,
    tmdb: Option<TmdbClient>,
}

impl ProviderCatalog {
    /// Wrap the clients that this process could build.
    #[must_use]
    pub fn new(anilist: Option<AnilistClient>, tmdb: Option<TmdbClient>) -> Self {
        Self { anilist, tmdb }
    }

    fn anilist(&self) -> Result<&AnilistClient, CatalogError> {
        self.anilist
            .as_ref()
            .ok_or(CatalogError::NotConfigured("AniList"))
    }

    fn tmdb(&self) -> Result<&TmdbClient, CatalogError> {
        self.tmdb
            .as_ref()
            .ok_or(CatalogError::NotConfigured("TMDB"))
    }
}

#[async_trait]
impl Catalog for ProviderCatalog {
    async fn budgets(&self) -> Vec<ProviderBudget> {
        match &self.anilist {
            Some(client) => vec![ProviderBudget {
                provider: "anilist".to_owned(),
                limit_per_minute: Some(client.limit_per_minute().await),
            }],
            None => Vec::new(),
        }
    }

    async fn search_anilist(&self, query: &str) -> Result<Vec<Candidate>, CatalogError> {
        let hits = self
            .anilist()?
            .search(query, bakalibrary_providers::anilist::DEFAULT_PAGE_SIZE)
            .await?;
        Ok(hits.iter().map(Candidate::anilist).collect())
    }

    async fn anilist_media(&self, id: i32) -> Result<Option<Media>, CatalogError> {
        Ok(self.anilist()?.media(id).await?)
    }

    async fn search_tmdb(
        &self,
        kind: MediaKind,
        query: &str,
        year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        let client = self.tmdb()?;
        Ok(match kind {
            MediaKind::Movie => client
                .search_movies(query, year)
                .await?
                .iter()
                .map(Candidate::tmdb_movie)
                .collect(),
            MediaKind::Show => client
                .search_tv(query, year)
                .await?
                .iter()
                .map(Candidate::tmdb_show)
                .collect(),
            MediaKind::Anime => {
                return Err(CatalogError::Missing(
                    "the TMDB route does not search anime".to_owned(),
                ));
            }
        })
    }

    async fn warm(&self, candidate: &Candidate) -> Result<(), CatalogError> {
        match candidate.kind {
            MediaKind::Anime => {
                let id: i32 = candidate
                    .provider_id
                    .parse()
                    .map_err(|_| CatalogError::InvalidId(candidate.provider_id.clone()))?;
                self.anilist()?
                    .media(id)
                    .await?
                    .ok_or_else(|| CatalogError::Missing(format!("AniList entry {id} is gone")))?;
            }
            MediaKind::Movie => {
                let id = tmdb_id(&candidate.provider_id)?;
                self.tmdb()?
                    .movie(id)
                    .await?
                    .ok_or_else(|| CatalogError::Missing(format!("TMDB film {id} is gone")))?;
            }
            MediaKind::Show => {
                let id = tmdb_id(&candidate.provider_id)?;
                let client = self.tmdb()?;
                let Some(show) = client.tv(id).await? else {
                    return Err(CatalogError::Missing(format!("TMDB show {id} is gone")));
                };
                for season in &show.seasons {
                    client.season(id, season.season_number).await?;
                }
            }
        }
        Ok(())
    }
}

/// A TMDB candidate id as the client's `u64`.
fn tmdb_id(value: &str) -> Result<u64, CatalogError> {
    value
        .parse()
        .map_err(|_| CatalogError::InvalidId(value.to_owned()))
}
