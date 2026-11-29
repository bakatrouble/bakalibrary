//! A catalog with fixed answers: the matching stage's provider seam.
//!
//! Each answer mirrors one wiremock scenario the provider tests cover: one
//! TMDB film, one TMDB show, one AniList series, a bad candidate for review,
//! no hits, or a provider failure. `warm` seeds the `meta_record` rows the
//! layout reads, exactly as the real client caches an answer.

use std::sync::Mutex;

use async_trait::async_trait;
use bakalibrary_engine::{Catalog, CatalogError};
use bakalibrary_matcher::candidate::{Candidate, Format, Provider};
use bakalibrary_providers::anilist::Media;
use bakalibrary_schema::MediaKind;
use bakalibrary_store::Store;

use crate::support::{
    ANILIST, TMDB, anilist_payload, cache, movie_payload, season_payload, show_payload,
};

/// What the fake provider answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// One TMDB film (`Tremors`, 9362).
    Movie,
    /// One TMDB show (`Westworld`, 1396).
    Show,
    /// One AniList series (`Shingeki no Kyojin`, 16498).
    Anime,
    /// One candidate with an unrelated title, so the thresholds reject it.
    LowScore,
    /// No hits at all.
    None,
    /// The provider request fails.
    Failing,
    /// TMDB lists nothing, Trakt lists the film (`Tremors`, 9362).
    TraktMovie,
}

/// The fake catalog, with the store it seeds.
pub struct FakeCatalog {
    store: Store,
    answer: Answer,
    search_queries: Mutex<Vec<String>>,
}

impl FakeCatalog {
    /// A catalog that answers `answer` and seeds `store`.
    #[must_use]
    pub fn new(store: &Store, answer: Answer) -> Self {
        Self {
            store: store.clone(),
            answer,
            search_queries: Mutex::new(Vec::new()),
        }
    }

    /// The queries the matching stage searched with, in order.
    #[must_use]
    pub fn searches(&self) -> Vec<String> {
        self.search_queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl Catalog for FakeCatalog {
    async fn search_anilist(&self, query: &str) -> Result<Vec<Candidate>, CatalogError> {
        self.search_queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(query.to_owned());
        match self.answer {
            Answer::Anime => Ok(vec![Candidate {
                provider: Provider::Anilist,
                provider_id: "16498".to_owned(),
                kind: MediaKind::Anime,
                format: Format::Tv,
                titles: vec![
                    "Shingeki no Kyojin".to_owned(),
                    "Attack on Titan".to_owned(),
                    "進撃の巨人".to_owned(),
                ],
                episodes: Some(25),
                year: Some(2013),
                airing: false,
                season: None,
            }]),
            Answer::Failing => Err(CatalogError::Missing("the provider is down".to_owned())),
            Answer::Movie | Answer::Show | Answer::LowScore | Answer::None | Answer::TraktMovie => {
                Ok(Vec::new())
            }
        }
    }

    async fn search_trakt(
        &self,
        kind: MediaKind,
        query: &str,
        _year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        self.search_queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(format!("trakt:{query}"));
        match (self.answer, kind) {
            (Answer::TraktMovie, MediaKind::Movie) => Ok(vec![Candidate {
                provider: Provider::Tmdb,
                provider_id: "9362".to_owned(),
                kind: MediaKind::Movie,
                format: Format::movie(),
                titles: vec!["Tremors".to_owned()],
                episodes: None,
                year: Some(1990),
                airing: false,
                season: None,
            }]),
            _ => Ok(Vec::new()),
        }
    }

    async fn anilist_media(&self, id: i32) -> Result<Option<Media>, CatalogError> {
        if self.answer != Answer::Anime || id != 16498 {
            return Ok(None);
        }
        let value = anilist_payload();
        let media: Media = serde_json::from_value(value)
            .map_err(|error| CatalogError::Missing(format!("bad fixture: {error}")))?;
        Ok(Some(media))
    }

    async fn search_tmdb(
        &self,
        kind: MediaKind,
        query: &str,
        _year: Option<i32>,
    ) -> Result<Vec<Candidate>, CatalogError> {
        self.search_queries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(query.to_owned());
        match (self.answer, kind) {
            (Answer::Movie, MediaKind::Movie) => Ok(vec![Candidate {
                provider: Provider::Tmdb,
                provider_id: "9362".to_owned(),
                kind: MediaKind::Movie,
                format: Format::movie(),
                titles: vec!["Tremors".to_owned()],
                episodes: None,
                year: Some(1990),
                airing: false,
                season: None,
            }]),
            (Answer::Show, MediaKind::Show) => Ok(vec![Candidate {
                provider: Provider::Tmdb,
                provider_id: "1396".to_owned(),
                kind: MediaKind::Show,
                format: Format::show(),
                titles: vec!["Westworld".to_owned()],
                episodes: None,
                year: Some(2016),
                airing: false,
                season: None,
            }]),
            (Answer::LowScore, _) => Ok(vec![Candidate {
                provider: Provider::Tmdb,
                provider_id: "999".to_owned(),
                kind: MediaKind::Movie,
                format: Format::movie(),
                titles: vec!["An Unrelated Documentary".to_owned()],
                episodes: None,
                year: Some(2020),
                airing: false,
                season: None,
            }]),
            (Answer::Failing, _) => Err(CatalogError::Missing("the provider is down".to_owned())),
            _ => Ok(Vec::new()),
        }
    }

    async fn warm(&self, candidate: &Candidate) -> Result<(), CatalogError> {
        match candidate.kind {
            MediaKind::Movie => {
                cache(
                    &self.store,
                    TMDB,
                    &format!("movie/{}", candidate.provider_id),
                    MediaKind::Movie,
                    movie_payload(),
                )
                .await;
            }
            MediaKind::Show => {
                cache(
                    &self.store,
                    TMDB,
                    &format!("tv/{}", candidate.provider_id),
                    MediaKind::Show,
                    show_payload(),
                )
                .await;
                cache(
                    &self.store,
                    TMDB,
                    &format!("tv/{}/season/1", candidate.provider_id),
                    MediaKind::Show,
                    season_payload(),
                )
                .await;
            }
            MediaKind::Anime => {
                cache(
                    &self.store,
                    ANILIST,
                    &candidate.provider_id,
                    MediaKind::Anime,
                    anilist_payload(),
                )
                .await;
            }
        }
        Ok(())
    }
}
