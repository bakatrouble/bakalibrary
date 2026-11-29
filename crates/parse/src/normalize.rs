//! Title normalisation and the NFKC pass the parsers expect.
//!
//! anitomy asks for composed input, so every name goes through NFKC before it
//! is parsed. Matching needs a second, lossier form: brackets and group tags
//! removed, the script transliterated to ASCII, the text lowercased and every
//! punctuation character turned into a word break. That form is what
//! [`crate::TitleCandidate::normalized`] holds and what the matcher scores.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

/// NFKC-normalise a name before handing it to a parser.
///
/// Full-width Latin letters, ligatures and composed accents all fold here.
#[must_use]
pub fn nfkc(text: &str) -> String {
    text.nfkc().collect()
}

/// Remove bracketed groups: `[Group] Show (2024) [1080p]` keeps `Show`.
///
/// One level of `[]`, `()` and `{}` nesting is enough for release names.
#[must_use]
pub fn strip_brackets(text: &str) -> String {
    static BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the normalisation tests"
        )]
        let regex = Regex::new(r"\[[^\]]*\]|\([^)]*\)|\{[^}]*\}")
            .expect("literal bracket pattern compiles");
        regex
    });
    collapse_spaces(&BRACKETS.replace_all(text, " "))
}

/// The form used for similarity scoring: NFKC, no brackets, ASCII,
/// lowercased, alphanumeric words separated by single spaces.
///
/// `Kaguya-sama wa Kokurasetai!` becomes `kaguya sama wa kokurasetai`, and
/// `Мир Дикого Запада` becomes `mir dikogo zapada`.
#[must_use]
pub fn normalize(text: &str) -> String {
    words(&strip_brackets(&nfkc(text)))
}

/// [`normalize`] without the bracket removal: a parenthesised subtitle such
/// as `(Squaddies Story)` stays in the words.
///
/// Provider titles are scored with this form, so a title that adds a subtitle
/// does not read as the bare title it extends.
#[must_use]
pub fn normalize_keeping_brackets(text: &str) -> String {
    words(&nfkc(text))
}

/// ASCII, lowercase, alphanumeric words separated by single spaces.
fn words(text: &str) -> String {
    let ascii = deunicode::deunicode(text);
    let mut words = String::with_capacity(ascii.len());
    for character in ascii.chars() {
        if character.is_alphanumeric() {
            words.extend(character.to_lowercase());
        } else if !words.ends_with(' ') {
            words.push(' ');
        }
    }
    words.trim().to_owned()
}

/// Split a title at its first ` - `, returning the part before it.
///
/// `Kaguya-sama wa Kokurasetai - Ultra Romantic` gives
/// `Kaguya-sama wa Kokurasetai`. A title without a dash, or one that would
/// leave an empty base, gives `None`.
#[must_use]
pub fn split_base(title: &str) -> Option<&str> {
    let (base, _) = title.split_once(" - ")?;
    let base = base.trim();
    if base.is_empty() || base == title {
        None
    } else {
        Some(base)
    }
}

fn collapse_spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
