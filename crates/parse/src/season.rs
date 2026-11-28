//! Season hints from release names.
//!
//! anitomy already reads `S2`, `2nd Season`, `Season 2` and `Season II`. The
//! sample also spells the season as `TV-2`, as a bare roman numeral
//! (`Re Zero ... III`) and in Russian (`3 сезон`), which this table adds.
//!
//! The table runs on top of the anitomy output; the release stage prefers
//! anitomy's season and only falls back here. A roman numeral is reported as
//! [`SeasonSource::Roman`] so a film whose title ends in one (`Rocky III`)
//! is not mistaken for a season when no file has an episode number.

use std::sync::LazyLock;

use regex::Regex;

use crate::normalize::nfkc;

/// How a season hint was spelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeasonSource {
    /// A word or prefix: `S2`, `2nd Season`, `TV-2`, `3 сезон`.
    Words,
    /// A bare roman numeral at the end of the title.
    Roman,
}

/// A season number and how it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SeasonHint {
    /// The season number.
    pub season: u32,
    /// The spelling that produced it.
    pub source: SeasonSource,
}

/// Find a season hint in one release or file name.
#[must_use]
pub fn hint(text: &str) -> Option<SeasonHint> {
    let text = nfkc(text);
    for regex in word_patterns() {
        if let Some(captures) = regex.captures(&text) {
            let value = captures.get(1).and_then(|m| parse_number(m.as_str()));
            if let Some(season) = value {
                return Some(SeasonHint {
                    season,
                    source: SeasonSource::Words,
                });
            }
        }
    }
    roman_suffix(&text).map(|season| SeasonHint {
        season,
        source: SeasonSource::Roman,
    })
}

/// Remove a season suffix from a title, when one is there.
///
/// `Re Zero III` becomes `Re Zero`, `Gochuumon wa Usagi Desuka 2` becomes
/// `Gochuumon wa Usagi Desuka` when the hint is 2, and `Мир Дикого Запада.
/// 3 сезон.` becomes `Мир Дикого Запада`. Returns `None` when nothing matched
/// or the result would be empty.
#[must_use]
pub fn strip_suffix(title: &str, season: u32) -> Option<String> {
    let text = nfkc(title);
    for regex in strip_patterns() {
        if let Some(found) = regex.find(&text) {
            return non_empty_head(&text, found.start());
        }
    }
    if roman_suffix(&text) == Some(season) {
        let token_start = text
            .char_indices()
            .rev()
            .find(|(_, character)| !character.is_ascii_alphabetic())
            .map_or(0, |(index, character)| index + character.len_utf8());
        return non_empty_head(&text, token_start);
    }
    trailing_number(&text, season).and_then(|start| non_empty_head(&text, start))
}

/// The value of a bare roman numeral at the end of the name, 2 through 20.
///
/// `Re Zero III` gives 3. `Rocky III` also gives 3; the release stage decides
/// whether a season makes sense there.
#[must_use]
pub fn roman_suffix(text: &str) -> Option<u32> {
    let trimmed = text.trim_end_matches(|character: char| {
        character.is_whitespace() || matches!(character, '.' | ',' | ')' | ']' | '}' | '!')
    });
    let token = trimmed
        .rsplit_once(|character: char| !character.is_ascii_alphabetic())
        .map_or(trimmed, |(_, token)| token);
    if token.is_empty() || token.len() > 5 {
        return None;
    }
    let value = roman_value(&token.to_ascii_uppercase())?;
    (2..=20).contains(&value).then_some(value)
}

fn word_patterns() -> &'static [Regex] {
    static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r"(?i)(?:^|[^a-z0-9])tv[_ -]?(\d{1,2})(?:[^0-9]|$)",
            r"(?i)(\d{1,2})\s*сезон",
            r"(?i)сезон\s*(\d{1,2})",
            r"(?i)(?:^|[^a-z0-9])(\d{1,2})(?:st|nd|rd|th)\s+season",
            r"(?i)(?:^|[^a-z0-9])season\s*(\d{1,2})(?:[^0-9]|$)",
            r"(?i)(?:^|[^a-z0-9])s(\d{1,2})(?:[^0-9]|$)",
        ]
        .iter()
        .map(|pattern| compile(pattern))
        .collect()
    });
    &PATTERNS
}

fn strip_patterns() -> &'static [Regex] {
    static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r"(?i)\s*\[?tv[_ -]?\d{1,2}\]?$",
            r"(?i)\s*\d{1,2}(?:st|nd|rd|th)\s+season$",
            r"(?i)\s*season\s*\d{1,2}$",
            r"(?i)\s*s\d{1,2}$",
            r"(?i)\s*\d{1,2}\s*сезон\.?$",
            r"(?i)\s*сезон\s*\d{1,2}$",
        ]
        .iter()
        .map(|pattern| compile(pattern))
        .collect()
    });
    &PATTERNS
}

#[allow(
    clippy::expect_used,
    reason = "the patterns are literals, covered by the season tests"
)]
fn compile(pattern: &str) -> Regex {
    Regex::new(pattern).expect("literal season pattern compiles")
}

fn parse_number(text: &str) -> Option<u32> {
    text.parse().ok().filter(|value| *value <= 99)
}

/// The text before `end`, with trailing separators removed.
fn non_empty_head(text: &str, end: usize) -> Option<String> {
    let head = text.get(..end)?;
    let head = head.trim_end_matches(|character: char| {
        character.is_whitespace()
            || matches!(
                character,
                '.' | ',' | ':' | ';' | '-' | '\u{2013}' | '\u{2014}' | '[' | ']'
            )
    });
    (!head.is_empty() && head != text).then(|| head.to_owned())
}

/// The start of a trailing number equal to `season`, if there is one.
fn trailing_number(text: &str, season: u32) -> Option<usize> {
    let trimmed = text.trim_end();
    let token = trimmed
        .rsplit_once(|character: char| !character.is_ascii_digit())
        .map_or(trimmed, |(_, token)| token);
    if token.parse::<u32>().ok()? != season {
        return None;
    }
    Some(trimmed.len() - token.len())
}

fn roman_value(text: &str) -> Option<u32> {
    let mut total = 0_u32;
    let mut previous = 0_u32;
    for character in text.chars().rev() {
        let value = match character {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            'D' => 500,
            'M' => 1000,
            _ => return None,
        };
        if value < previous {
            total = total.checked_sub(value)?;
        } else {
            total = total.checked_add(value)?;
            previous = value;
        }
    }
    Some(total)
}
