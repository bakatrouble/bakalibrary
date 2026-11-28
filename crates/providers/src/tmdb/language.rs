//! The two language choices the TMDB client makes.
//!
//! TMDB takes a single 639-1 language code, so the configured metadata
//! language (`en-US`) loses its region (`en`); `zh-TW` and `pt-BR` therefore
//! cannot be requested exactly (spike: tmdb-client).
//!
//! A search runs in Russian when the release title is Cyrillic, because the
//! Russian TMDB entry carries the title a Russian release is named after, and
//! in the configured language otherwise (PLAN section 5.3). Detail calls use
//! the configured language, since they already carry an id.

use tmdb_rs::Language;
use whatlang::Script;

/// The 639-1 primary subtag of a configured language such as `en-US`.
///
/// The subtag is lowercased before the lookup, because `isolang` wants `en`
/// and a config may write `EN` or `en_US`. `None` when there is no 639-1 code
/// for the value, such as a blank string or a language isolang does not know.
#[must_use]
pub fn primary_language(value: &str) -> Option<Language> {
    let primary = value
        .split(['-', '_'])
        .next()
        .map(|part| part.trim().to_ascii_lowercase())?;
    Language::from_639_1(&primary)
}

/// The language to search in: Russian for a Cyrillic title, `configured`
/// otherwise.
#[must_use]
pub fn search_language(query: &str, configured: Language) -> Language {
    if whatlang::detect_script(query) == Some(Script::Cyrillic) {
        Language::Rus
    } else {
        configured
    }
}
