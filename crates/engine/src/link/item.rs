//! Turn one matched release into the layout item, the episode map and the
//! duplicate claims it makes.

use bakalibrary_layout::{Movie, Naming, Show};
use bakalibrary_matcher::duplicates::ReleaseClaim;
use bakalibrary_matcher::episode::{EpisodeMap, map_episodes, map_show};
use bakalibrary_matcher::season::SeasonResolver;
use bakalibrary_parse::ParsedRelease;
use bakalibrary_providers::anilist::{Media, MediaFormat};
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_schema::{MediaKind, ProviderKind, ProviderRef};
use bakalibrary_store::Store;
use bakalibrary_store::records::MatchRecord;

use super::LinkError;
use super::meta::{self, CachedMedia};

/// The library item a release links into.
pub(crate) enum Item {
    Movie(Movie),
    Show(Show),
}

/// What one release contributes before duplicate ranking.
pub(crate) struct Built {
    pub(crate) item: Item,
    pub(crate) map: Option<EpisodeMap>,
    pub(crate) claims: Vec<ReleaseClaim>,
}

/// Build the item, the episode map and the claims.
///
/// `Err` carries the reason the release cannot be linked yet (missing cached
/// metadata, a film matched as a show, ...); the caller reports it as a
/// skipped release.
pub(crate) async fn build(
    store: &Store,
    release: &str,
    matched: &MatchRecord,
    parsed: &ParsedRelease,
    naming: Naming,
    crosswalk: Option<&Crosswalk>,
) -> Result<Result<Built, String>, LinkError> {
    match matched.kind {
        MediaKind::Movie => tmdb_movie(store, release, matched, parsed, naming).await,
        MediaKind::Show => tmdb_show(store, release, matched, parsed, naming).await,
        MediaKind::Anime => anilist(store, release, matched, parsed, naming, crosswalk).await,
    }
}

async fn tmdb_movie(
    store: &Store,
    release: &str,
    matched: &MatchRecord,
    parsed: &ParsedRelease,
    naming: Naming,
) -> Result<Result<Built, String>, LinkError> {
    if matched.provider != bakalibrary_providers::tmdb::cache::PROVIDER {
        return Ok(Err(format!(
            "a film match names provider {:?}, not tmdb",
            matched.provider
        )));
    }
    let id = provider_id(&matched.provider_id)?;
    let Some(payload) = meta::movie(store, id).await? else {
        return Ok(Err("the TMDB film payload is not cached".to_owned()));
    };
    let movie = match Movie::from_tmdb(&payload, naming) {
        Ok(movie) => movie,
        Err(error) => return Ok(Err(error.to_string())),
    };
    let claim = ReleaseClaim::for_movie(release, movie.reference, parsed);
    Ok(Ok(Built {
        item: Item::Movie(movie),
        map: None,
        claims: vec![claim],
    }))
}

async fn tmdb_show(
    store: &Store,
    release: &str,
    matched: &MatchRecord,
    parsed: &ParsedRelease,
    naming: Naming,
) -> Result<Result<Built, String>, LinkError> {
    if matched.provider != bakalibrary_providers::tmdb::cache::PROVIDER {
        return Ok(Err(format!(
            "a show match names provider {:?}, not tmdb",
            matched.provider
        )));
    }
    let id = provider_id(&matched.provider_id)?;
    let Some(payload) = meta::show(store, id).await? else {
        return Ok(Err("the TMDB show payload is not cached".to_owned()));
    };
    let numbers: Vec<u32> = payload.seasons.iter().map(season_number).collect();
    let seasons = meta::seasons(store, id, numbers).await?;
    let show = match Show::from_tmdb(&payload, &seasons, naming) {
        Ok(show) => show,
        Err(error) => return Ok(Err(error.to_string())),
    };
    let Ok(reference_id) = i64::try_from(id) else {
        return Ok(Err(format!("TMDB show id {id} does not fit the schema")));
    };
    let reference = ProviderRef::new(ProviderKind::TmdbTv, reference_id);
    let map = map_show(&with_match_season(parsed, matched), reference);
    let claims = ReleaseClaim::from_episode_map(release, parsed, &map);
    Ok(Ok(Built {
        item: Item::Show(show),
        map: Some(map),
        claims,
    }))
}

async fn anilist(
    store: &Store,
    release: &str,
    matched: &MatchRecord,
    parsed: &ParsedRelease,
    naming: Naming,
    crosswalk: Option<&Crosswalk>,
) -> Result<Result<Built, String>, LinkError> {
    if matched.provider != bakalibrary_providers::anilist::PROVIDER {
        return Ok(Err(format!(
            "an anime match names provider {:?}, not anilist",
            matched.provider
        )));
    }
    let Ok(id) = i64::try_from(provider_id(&matched.provider_id)?) else {
        return Ok(Err(format!(
            "AniList id {:?} is too large",
            matched.provider_id
        )));
    };
    let Some(entry) = meta::media(store, id).await? else {
        return Ok(Err("the AniList entry is not cached".to_owned()));
    };
    if entry.format == Some(MediaFormat::Music) {
        return Ok(Err("a music entry has no library slot".to_owned()));
    }
    if entry.format == Some(MediaFormat::Movie) {
        return anilist_movie(store, release, &entry, parsed, naming, crosswalk).await;
    }
    let hint = parsed.season.or_else(|| {
        matched
            .season
            .and_then(|season| u32::try_from(season).ok())
            .filter(|season| *season > 0)
    });
    anilist_show(store, release, entry, parsed, hint, naming, crosswalk).await
}

async fn anilist_movie(
    store: &Store,
    release: &str,
    entry: &Media,
    parsed: &ParsedRelease,
    naming: Naming,
    crosswalk: Option<&Crosswalk>,
) -> Result<Result<Built, String>, LinkError> {
    let movie_id = crosswalk
        .and_then(|crosswalk| crosswalk.get(entry.id))
        .and_then(|entry| entry.tmdb_movies.first().copied());
    let tmdb = match movie_id {
        Some(id) => meta::movie(store, id).await?,
        None => None,
    };
    let movie = match Movie::from_anilist(
        entry,
        crosswalk.and_then(|c| c.get(entry.id)),
        tmdb.as_ref(),
        naming,
    ) {
        Ok(movie) => movie,
        Err(error) => return Ok(Err(error.to_string())),
    };
    let claim = ReleaseClaim::for_movie(release, movie.reference, parsed);
    Ok(Ok(Built {
        item: Item::Movie(movie),
        map: None,
        claims: vec![claim],
    }))
}

async fn anilist_show(
    store: &Store,
    release: &str,
    entry: Media,
    parsed: &ParsedRelease,
    hint: Option<u32>,
    naming: Naming,
    crosswalk: Option<&Crosswalk>,
) -> Result<Result<Built, String>, LinkError> {
    let source = CachedMedia::new(store);
    let chain = SeasonResolver::new(&source);
    let resolved = match chain.resolve(entry.id, hint, crosswalk).await {
        Ok(Some(resolved)) => resolved,
        Ok(None) => {
            return Ok(Err(
                "the AniList entry is not in the metadata cache".to_owned()
            ));
        }
        Err(error) => return Err(LinkError::Matcher(error)),
    };
    let Some(map) = map_episodes(parsed, &resolved, crosswalk) else {
        return Ok(Err("the entry is not episodic".to_owned()));
    };
    let target = &resolved.media;
    let show = if resolved.group.show.provider == ProviderKind::TmdbTv {
        let Some(crosswalk_entry) = crosswalk.and_then(|crosswalk| crosswalk.get(target.id)) else {
            return Ok(Err(
                "the crosswalk entry for the grouped show is missing".to_owned()
            ));
        };
        let Some(id) = u64::try_from(resolved.group.show.id).ok() else {
            return Ok(Err("the grouped TMDB show id is not a TMDB id".to_owned()));
        };
        let Some(payload) = meta::show(store, id).await? else {
            return Ok(Err("the grouped TMDB show payload is not cached".to_owned()));
        };
        let numbers: Vec<u32> = payload.seasons.iter().map(season_number).collect();
        let seasons = meta::seasons(store, id, numbers).await?;
        match Show::from_grouped_anime(target, crosswalk_entry, &payload, &seasons, naming) {
            Ok(show) => show,
            Err(error) => return Ok(Err(error.to_string())),
        }
    } else {
        match Show::from_anilist(
            target,
            crosswalk.and_then(|crosswalk| crosswalk.get(target.id)),
            naming,
        ) {
            Ok(show) => show,
            Err(error) => return Ok(Err(error.to_string())),
        }
    };
    let claims = ReleaseClaim::from_episode_map(release, parsed, &map);
    Ok(Ok(Built {
        item: Item::Show(show),
        map: Some(map),
        claims,
    }))
}

/// The release parse, with the matcher's resolved season as the fallback when
/// the release name does not name one.
fn with_match_season(parsed: &ParsedRelease, matched: &MatchRecord) -> ParsedRelease {
    let mut parsed = parsed.clone();
    if parsed.season.is_none() {
        parsed.season = matched
            .season
            .and_then(|season| u32::try_from(season).ok())
            .filter(|season| *season > 0);
    }
    parsed
}

/// A show payload's season numbers.
fn season_number(season: &bakalibrary_providers::tmdb::SeasonSummary) -> u32 {
    season.season_number
}

/// One provider id as a number.
fn provider_id(text: &str) -> Result<u64, LinkError> {
    text.parse()
        .map_err(|_| LinkError::InvalidId(text.to_owned()))
}
