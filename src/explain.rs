//! Explain how one release name scores against provider candidates.
//!
//! `bakalibrary explain <NAME>` parses a release folder name as the pipeline
//! does, scores it with the matcher's own [`score`], and prints every term of
//! each score. A surprising match can then be traced to the title, year,
//! format or episode count that caused it.
//!
//! Candidates come from the configured providers (the catalog `serve` uses) or
//! from a JSON file of [`Candidate`] values, which needs no config and no
//! network. The season resolver does not run here, so every candidate's season
//! is `None` and the season term is zero; the output states that.

use std::collections::HashSet;
use std::fmt::{Debug, Write as _};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use bakalibrary_engine::{Catalog, CatalogError};
use bakalibrary_matcher::MatcherError;
use bakalibrary_matcher::candidate::{Candidate, Provider};
use bakalibrary_matcher::score::{ReleaseSignals, ScoredCandidate, score};
use bakalibrary_matcher::season::{MediaSource, SeasonResolver};
use bakalibrary_parse::{ParsedRelease, parse_release};
use bakalibrary_providers::crosswalk::Crosswalk;
use bakalibrary_schema::MediaKind;

/// Most titles one explanation searches each provider with.
const MAX_QUERIES: usize = 3;

/// The file of candidates could not be read or decoded.
#[derive(Debug, thiserror::Error)]
pub enum ExplainError {
    /// The candidates file could not be read.
    #[error("cannot read candidates {}: {source}", path.display())]
    Read {
        /// The file that was given.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The candidates file is not a JSON list of candidates.
    #[error("candidates {} are not a JSON list of candidates: {source}", path.display())]
    Decode {
        /// The file that was given.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: serde_json::Error,
    },
}

/// The parse, the signals and the ranked candidates for one release name.
#[derive(Debug)]
pub struct Explanation {
    /// The release name as given.
    pub release: String,
    /// What the parser found in the name.
    pub parsed: ParsedRelease,
    /// The signals the score reads.
    pub signals: ReleaseSignals,
    /// Every candidate, best first.
    pub ranked: Vec<ScoredCandidate>,
    /// Search failures and other notes, shown after the table.
    pub notes: Vec<String>,
    /// The season resolution of the top candidate, one line each.
    pub season: Vec<String>,
}

/// Score `candidates` against `release`, best first.
///
/// Ties on the score are broken by provider and provider id, so the order does
/// not depend on the input order.
#[must_use]
pub fn rank(release: &str, candidates: &[Candidate]) -> Explanation {
    let parsed = parse_release(release, &[]);
    let signals = ReleaseSignals::from_parsed(&parsed);
    let mut ranked: Vec<ScoredCandidate> = candidates
        .iter()
        .map(|candidate| score(&signals, candidate))
        .collect();
    ranked.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| {
                left.candidate
                    .provider
                    .as_str()
                    .cmp(right.candidate.provider.as_str())
            })
            .then_with(|| left.candidate.provider_id.cmp(&right.candidate.provider_id))
    });
    Explanation {
        release: release.to_owned(),
        parsed,
        signals,
        ranked,
        notes: Vec::new(),
        season: Vec::new(),
    }
}

/// Search the providers with the release's titles and collect the candidates.
///
/// AniList is searched for every title; TMDB is searched as a movie and as a
/// show. A failed search adds a note and the rest continue. Each candidate
/// appears once per provider, id and kind.
pub async fn search(release: &str, catalog: &dyn Catalog) -> (Vec<Candidate>, Vec<String>) {
    let parsed = parse_release(release, &[]);
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let mut notes = Vec::new();
    let mut tmdb_missing = false;
    for title in query_titles(&parsed) {
        match catalog.search_anilist(&title).await {
            Ok(hits) => keep_new(hits, &mut seen, &mut found),
            Err(error) => notes.push(format!("AniList search {title:?} failed: {error}")),
        }
        for kind in [MediaKind::Movie, MediaKind::Show] {
            if tmdb_missing {
                break;
            }
            match catalog.search_tmdb(kind, &title, parsed.year).await {
                Ok(hits) => keep_new(hits, &mut seen, &mut found),
                Err(CatalogError::NotConfigured(_)) => {
                    tmdb_missing = true;
                    notes.push("TMDB is not configured; only AniList was searched".to_owned());
                }
                Err(error) => notes.push(format!("TMDB {kind:?} search {title:?} failed: {error}")),
            }
        }
    }
    (found, notes)
}

/// The pipeline's view of the catalog: one AniList entry at a time.
struct CatalogMedia<'a> {
    catalog: &'a dyn Catalog,
}

#[async_trait]
impl MediaSource for CatalogMedia<'_> {
    async fn media(
        &self,
        id: i32,
    ) -> Result<Option<bakalibrary_providers::anilist::Media>, MatcherError> {
        self.catalog
            .anilist_media(id)
            .await
            .map_err(MatcherError::source)
    }
}

/// Search, annotate with the season chain, rank, and resolve the top candidate
/// the way the pipeline does.
///
/// The annotation and the resolution read the same AniList entries and the
/// same crosswalk as the matching stage, so the season lines show what a
/// match would store. A failed season lookup adds a note and keeps the
/// unannotated candidates.
pub async fn live(
    release: &str,
    catalog: &dyn Catalog,
    crosswalk: Option<&Crosswalk>,
) -> Explanation {
    let (candidates, mut notes) = search(release, catalog).await;
    let source = CatalogMedia { catalog };
    let resolver = SeasonResolver::new(&source);
    let candidates = match resolver.annotate(&candidates, crosswalk).await {
        Ok(annotated) => annotated,
        Err(error) => {
            notes.push(format!("season annotation failed: {error}"));
            candidates
        }
    };
    let mut explanation = rank(release, &candidates);
    explanation.season = resolve_top(&explanation, &resolver, crosswalk).await;
    explanation.notes = notes;
    explanation
}

/// The season lines for the top candidate: the entry the resolver targets,
/// its chain position, its group, and the library season a match would store.
async fn resolve_top(
    explanation: &Explanation,
    resolver: &SeasonResolver<'_>,
    crosswalk: Option<&Crosswalk>,
) -> Vec<String> {
    let Some(top) = explanation.ranked.first() else {
        return Vec::new();
    };
    let candidate = &top.candidate;
    if candidate.provider != Provider::Anilist {
        return vec![
            "season: the top candidate is not AniList; no season chain applies".to_owned(),
        ];
    }
    let Ok(id) = candidate.provider_id.parse::<i32>() else {
        return vec![format!(
            "season: {} is not an AniList id",
            candidate.provider_id
        )];
    };
    let hint = explanation.signals.season;
    match resolver.resolve(id, hint, crosswalk).await {
        Ok(Some(target)) => {
            let stored = target.candidate().season;
            let mut line = format!(
                "season: top candidate {id} resolves to {} (chain position {}), group {:?}, stored library season {stored:?}, release hint {hint:?}",
                target.media.id, target.position, target.group.show,
            );
            if target.hint_unmet {
                line.push_str("; the hint is not reachable, so the release would go to review");
            }
            vec![line]
        }
        Ok(None) => vec![format!("season: {id} is not in the catalog")],
        Err(error) => vec![format!("season: resolution failed: {error}")],
    }
}

/// The distinct parsed titles to search, most specific first, at most
/// [`MAX_QUERIES`].
fn query_titles(parsed: &ParsedRelease) -> Vec<String> {
    let mut titles: Vec<String> = Vec::new();
    for title in &parsed.titles {
        if !title.text.is_empty() && !titles.contains(&title.text) {
            titles.push(title.text.clone());
        }
    }
    titles.truncate(MAX_QUERIES);
    titles
}

/// Append the hits whose provider, id and kind were not seen before.
fn keep_new(hits: Vec<Candidate>, seen: &mut HashSet<String>, found: &mut Vec<Candidate>) {
    for hit in hits {
        let key = format!(
            "{}:{}:{:?}",
            hit.provider.as_str(),
            hit.provider_id,
            hit.kind
        );
        if seen.insert(key) {
            found.push(hit);
        }
    }
}

/// Read a JSON list of candidates from `path`.
///
/// # Errors
///
/// The file cannot be read ([`ExplainError::Read`]) or is not a JSON list of
/// candidates ([`ExplainError::Decode`]).
pub fn load_candidates(path: &Path) -> Result<Vec<Candidate>, ExplainError> {
    let text = std::fs::read_to_string(path).map_err(|source| ExplainError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| ExplainError::Decode {
        path: path.to_path_buf(),
        source,
    })
}

/// Explain `name` against the candidates in `path` and print the result.
///
/// # Errors
///
/// The candidates file is unreadable or malformed ([`ExplainError`]), or
/// stdout cannot be written.
pub fn print_from_file(name: &str, path: &Path, limit: usize) -> Result<(), ExplainError> {
    let candidates = load_candidates(path)?;
    let explanation = offline(name, &candidates);
    print!("{}", render(&explanation, limit));
    Ok(())
}

/// Rank candidates given as data, with no season chain: the file has no
/// catalog to read the entries from, so the season line says so.
#[must_use]
pub fn offline(release: &str, candidates: &[Candidate]) -> Explanation {
    let mut explanation = rank(release, candidates);
    explanation.season.push(
        "season: not resolved from --candidates; the season chain needs the live catalog"
            .to_owned(),
    );
    explanation
}

/// The explanation as the command prints it.
#[must_use]
pub fn render(explanation: &Explanation, limit: usize) -> String {
    let mut out = String::new();
    let parsed = &explanation.parsed;
    let signals = &explanation.signals;
    let _ = writeln!(out, "release: {}", explanation.release);
    let _ = writeln!(out, "parsed:");
    let _ = writeln!(out, "  folder title: {}", opt(parsed.folder_title.as_ref()));
    let titles: Vec<&str> = parsed
        .titles
        .iter()
        .map(|title| title.text.as_str())
        .collect();
    let _ = writeln!(out, "  titles:       {titles:?}");
    let _ = writeln!(
        out,
        "  season: {}  year: {}  kind: {}",
        opt(parsed.season.as_ref()),
        opt(parsed.year.as_ref()),
        opt(parsed.kind.as_ref())
    );
    let _ = writeln!(
        out,
        "  source: {}  resolution: {}",
        opt(parsed.source.as_ref()),
        opt(parsed.resolution.as_ref())
    );
    let _ = writeln!(out, "signals:");
    let _ = writeln!(out, "  normalized titles: {:?}", signals.titles);
    let _ = writeln!(
        out,
        "  last episode: {}",
        opt(signals.last_episode.as_ref())
    );
    let _ = writeln!(out);

    let total = explanation.ranked.len();
    let shown = total.min(limit);
    let _ = writeln!(out, "candidates: {total} scored, showing {shown}");
    let _ = writeln!(
        out,
        "  score   similar  year    format  season  subtitle  episodes  provider  id          kind    eps   year  title"
    );
    for scored in explanation.ranked.iter().take(limit) {
        let c = &scored.candidate;
        let a = &scored.adjustment;
        let _ = writeln!(
            out,
            "  {:.3}   {:.3}    {:+.2}   {:+.2}   {:+.2}   {:+.2}   {:+.2}   {:<8}  {:<10}  {:<6}  {:>4}  {:>5}  {}",
            scored.score,
            scored.similarity,
            a.year,
            a.format,
            a.episodes,
            a.season,
            a.subtitle,
            c.provider.as_str(),
            c.provider_id,
            format!("{:?}", c.format).to_lowercase(),
            c.episodes.map_or("-".to_owned(), |n| n.to_string()),
            c.year.map_or("-".to_owned(), |y| y.to_string()),
            c.titles.first().map_or("", String::as_str),
        );
    }
    for line in &explanation.season {
        let _ = writeln!(out, "{line}");
    }
    for note in &explanation.notes {
        let _ = writeln!(out, "note: {note}");
    }
    out
}

/// A value for the table, or `-` when the parser found none.
fn opt<T: Debug>(value: Option<&T>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| format!("{value:?}"))
}
