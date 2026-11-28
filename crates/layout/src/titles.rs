//! Choosing the display title, the alternative title and the extra title.
//!
//! PLAN decisions 5: an anime entry's display title is romaji, English or
//! native per `naming.anime_title`, and its alternative title is English or
//! native per `naming.anime_alt_title`; a TMDB film or show is titled from
//! `original_title`/`original_name` or from the localised title per
//! `naming.tmdb_title`, with the other one as the alternative.
//!
//! The alternative goes into `<originaltitle>`, which is the only field next
//! to the display name that Jellyfin's search matches. A third title has no
//! searchable slot and becomes a `<tag>` so it is at least visible and
//! filterable. `<sorttitle>` is never an alternative: it only sorts.

use serde::{Deserialize, Serialize};

/// AniList title used as the display name of an anime entry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimeTitle {
    /// AniList `title.romaji`.
    #[default]
    Romaji,
    /// AniList `title.english`.
    English,
    /// AniList `title.native`.
    Native,
}

/// AniList title written to an anime entry's `<originaltitle>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnimeAltTitle {
    /// AniList `title.english`.
    #[default]
    English,
    /// AniList `title.native`.
    Native,
}

/// Title used for TMDB films and shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TmdbTitle {
    /// TMDB `original_title` / `original_name`.
    #[default]
    Original,
    /// The localised title the client requested; the metadata language is
    /// `en-US` by default, which makes this the English title.
    English,
}

/// The three title choices from `[naming]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct Naming {
    /// Anime display title.
    pub anime_title: AnimeTitle,
    /// Anime alternative title.
    pub anime_alt_title: AnimeAltTitle,
    /// TMDB display title.
    pub tmdb_title: TmdbTitle,
}

/// The titles one library item carries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Titles {
    /// The display name and the file stem: it is what Jellyfin shows and
    /// searches first.
    pub title: String,
    /// The alternative title for `<originaltitle>`, omitted when it repeats
    /// the display title.
    pub original: Option<String>,
    /// Titles with no searchable slot; each becomes a `<tag>`.
    pub tags: Vec<String>,
}

impl Titles {
    /// The display title without a leading English article, for
    /// `<sorttitle>`.
    #[must_use]
    pub fn sort(&self) -> String {
        sort_title(&self.title)
    }

    /// Pick the anime titles: the configured display variant, the configured
    /// alternative, and every remaining variant as a tag.
    #[must_use]
    pub fn anime(naming: Naming, romaji: &str, english: &str, native: &str) -> Self {
        let order = [romaji, english, native];
        let chosen = pick(order, display_index(naming.anime_title));
        let alternative = pick(order, alt_index(naming.anime_alt_title));
        let title = chosen.unwrap_or_default().to_owned();
        let original = alternative
            .filter(|alternative| !same(alternative, &title))
            .map(str::to_owned);
        let tags = order
            .iter()
            .map(|variant| variant.trim())
            .filter(|variant| !variant.is_empty())
            .filter(|variant| !same(variant, &title))
            .filter(|variant| original.as_deref().is_none_or(|alt| !same(variant, alt)))
            .map(str::to_owned)
            .collect();
        Self {
            title,
            original,
            tags,
        }
    }

    /// Pick the TMDB titles: the configured variant, with the other one as the
    /// alternative. There is no third variant, so no tag comes from here.
    #[must_use]
    pub fn tmdb(naming: Naming, localised: &str, original: &str) -> Self {
        let (title, alternative) = match naming.tmdb_title {
            TmdbTitle::Original => (original, localised),
            TmdbTitle::English => (localised, original),
        };
        let title = fallback(title, alternative);
        let alternative = alternative.trim();
        let original =
            (!alternative.is_empty() && alternative != title).then(|| alternative.to_owned());
        Self {
            title,
            original,
            tags: Vec::new(),
        }
    }
}

/// A leading article removal, for `<sorttitle>`.
///
/// Jellyfin sorts by this field only, so it is a plain "strip the article"
/// rewrite of the display title: `The Mentalist` sorts under `M`.
#[must_use]
pub fn sort_title(title: &str) -> String {
    let trimmed = title.trim();
    for article in ["the ", "an ", "a "] {
        // `get` keeps a byte index that lands inside a multi-byte character
        // (a native title's first letter, or a Latin one with an accent) from
        // panicking; such a title simply has no article to remove.
        if trimmed
            .get(..article.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(article))
            && let Some(rest) = trimmed.get(article.len()..)
        {
            return rest.trim_start().to_owned();
        }
    }
    trimmed.to_owned()
}

fn display_index(choice: AnimeTitle) -> usize {
    match choice {
        AnimeTitle::Romaji => 0,
        AnimeTitle::English => 1,
        AnimeTitle::Native => 2,
    }
}

fn alt_index(choice: AnimeAltTitle) -> usize {
    match choice {
        AnimeAltTitle::English => 1,
        AnimeAltTitle::Native => 2,
    }
}

/// The chosen variant, or the first non-empty one in plan order.
fn pick(order: [&str; 3], chosen: usize) -> Option<&str> {
    order
        .get(chosen)
        .map(|title| title.trim())
        .filter(|title| !title.is_empty())
        .or_else(|| {
            order
                .iter()
                .map(|title| title.trim())
                .find(|title| !title.is_empty())
        })
}

fn fallback<'a>(title: &'a str, alternative: &'a str) -> String {
    if title.trim().is_empty() {
        alternative.trim().to_owned()
    } else {
        title.trim().to_owned()
    }
}

fn same(left: &str, right: &str) -> bool {
    left.trim() == right.trim()
}
