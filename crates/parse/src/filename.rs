//! The anitomy-ng wrapper.
//!
//! [`parse_name`] parses one file or folder name. [`parse_names`] parses a
//! set together through `anitomy_ng::parse_together`, so a folder batch range
//! and a title that lives only in the parent folder resolve correctly.
//!
//! hunch is asked only for the movie, episode or extra hint, and only when
//! anitomy found no episode number: it is better at telling the three apart
//! and worse at titles and episode numbers (section 1 of the plan).

use std::sync::LazyLock;

use anitomy_ng::{Element, ElementKind, Options};
use hunch::MediaType;
use regex::Regex;

use crate::normalize::nfkc;
use crate::types::{EpisodeNumber, KindHint, ParsedName};

/// Parse one filename or folder name.
#[must_use]
pub fn parse_name(input: &str) -> ParsedName {
    let composed = nfkc(input);
    let elements = anitomy_ng::parse_path(&composed, Options::default());
    from_elements(&elements, &composed, &[composed.as_str()])
}

/// Parse related filenames together, one result per input.
///
/// Names should be relative to the release folder, so the folder name does
/// not leak into the title. The whole list is passed to hunch as sibling
/// context.
#[must_use]
pub fn parse_names(inputs: &[&str]) -> Vec<ParsedName> {
    let composed: Vec<String> = inputs.iter().map(|input| nfkc(input)).collect();
    let refs: Vec<&str> = composed.iter().map(String::as_str).collect();
    let parsed = anitomy_ng::parse_together(&refs, Options::default());
    parsed
        .iter()
        .enumerate()
        .map(|(index, elements)| {
            let input = refs.get(index).copied().unwrap_or_default();
            from_elements(elements, input, &refs)
        })
        .collect()
}

/// Build one [`ParsedName`] from anitomy's elements.
fn from_elements(elements: &[Element], input: &str, siblings: &[&str]) -> ParsedName {
    let mut title = first(elements, ElementKind::Title).map(|value| value.trim().to_owned());
    let episode_title =
        first(elements, ElementKind::EpisodeTitle).map(|value| value.trim().to_owned());
    let media_type = first(elements, ElementKind::Type).map(|value| value.trim().to_owned());
    let source = source_value(elements);
    let resolution =
        first(elements, ElementKind::VideoResolution).map(|value| value.trim().to_owned());
    let episode = first(elements, ElementKind::Episode).and_then(|value| value.parse().ok());
    let season = first(elements, ElementKind::Season).and_then(|value| value.parse().ok());
    let (episode, season, cleaned) = if episode.is_none()
        && let Some((double_season, double_episode)) = double_episode(input)
    {
        let season = if season.is_none() || season == Some(0) {
            Some(double_season)
        } else {
            season
        };
        (Some(double_episode), season, true)
    } else {
        (episode, season, false)
    };
    if cleaned && let Some(value) = title.as_deref() {
        title = strip_episode_pair(value);
    }
    // `Show - 00 (48.5)`: the `00` marks a special, and the number in brackets
    // is an absolute count that anitomy reads as the episode. The special
    // carries no episode of its own in the release's numbering.
    let special = special_episode(input);
    let episode = if special { None } else { episode };
    let theatrical = title.as_deref().is_some_and(is_theatrical);
    if let Some(value) = title.as_deref() {
        title = clean_title(value);
    }
    let year = first(elements, ElementKind::Year).and_then(|value| value.parse().ok());
    let release_version =
        first(elements, ElementKind::ReleaseVersion).and_then(|value| value.parse().ok());
    let release_group =
        first(elements, ElementKind::ReleaseGroup).map(|value| value.trim().to_owned());
    let kind = if special {
        Some(KindHint::Extra)
    } else if theatrical && episode.is_none() {
        Some(KindHint::Movie)
    } else {
        // Anitomy reads a dotted version such as `3.0+1.01` as episode 0; no
        // release numbers an episode 0 except a special, so it is no episode
        // for the kind.
        let hint = kind_hint(
            media_type.as_deref(),
            episode.filter(|number| number.whole > 0),
            input,
            siblings,
        );
        // A release with a year and no episode number is a film; the episode
        // hint then came from a number inside the episode title.
        if hint == Some(KindHint::Episode)
            && episode.is_none_or(|number| number.whole == 0)
            && year.is_some()
        {
            Some(KindHint::Movie)
        } else {
            hint
        }
    };
    ParsedName {
        title: title.filter(|value| !value.is_empty()),
        episode_title: episode_title.filter(|value| !value.is_empty()),
        episode,
        season,
        year,
        release_group,
        release_version,
        media_type,
        source,
        resolution,
        kind,
    }
}

fn first(elements: &[Element], kind: ElementKind) -> Option<String> {
    elements
        .iter()
        .find(|element| element.kind == kind)
        .map(|element| element.value.clone())
}

/// The names of the rip or streaming-service format anitomy reports: the
/// alnum-lowered forms `matcher::duplicates::canonical_source` folds into a
/// ranking family, plus the family names themselves.
const FORMAT_SOURCES: [&str; 15] = [
    "bd", "bluray", "bdremux", "remux", "bdrip", "web", "webdl", "webrip", "hdtvrip", "tvrip",
    "hdtv", "dvd", "dvd5", "dvd9", "dvdrip",
];

/// Lowercase letters and digits only, as the ranking compares sources.
fn alnum_lower(value: &str) -> String {
    value
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// The release's source token.
///
/// A name can carry a streaming-service tag and the rip format as separate
/// `Source` elements, in either order (`NF.WEB-DL`, `WEB-DL.AMZN`): anitomy
/// reports both. The format token is the one duplicate ranking needs, so it
/// wins over a bare service tag; with no recognised format token, the first
/// `Source` element stands, service tag included.
fn source_value(elements: &[Element]) -> Option<String> {
    let mut sources = elements
        .iter()
        .filter(|element| element.kind == ElementKind::Source)
        .map(|element| element.value.trim());
    let first = sources.next()?;
    if FORMAT_SOURCES.contains(&alnum_lower(first).as_str()) {
        return Some(first.to_owned());
    }
    sources
        .find(|value| FORMAT_SOURCES.contains(&alnum_lower(value).as_str()))
        .or(Some(first))
        .map(str::to_owned)
}

/// `S03E23E24`: anitomy 1.0.10 leaves the pair in the title and reports no
/// episode. The first number is the one Jellyfin and the provider episode
/// list can use.
fn double_episode(input: &str) -> Option<(u32, EpisodeNumber)> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the name tests"
        )]
        let regex = Regex::new(r"(?i)(?:^|[^a-z0-9])s(\d{1,2})e(\d{1,3})(?:[^0-9]|$)")
            .expect("literal double-episode pattern compiles");
        regex
    });
    let captures = PATTERN.captures(input)?;
    let season = captures.get(1)?.as_str().parse().ok()?;
    let episode = captures.get(2)?.as_str().parse().ok()?;
    Some((season, episode))
}

/// A theatrical title: `Gekijouban` (the Japanese word for a feature film), or
/// a standalone `Movie` at either end of the title.
fn is_theatrical(title: &str) -> bool {
    let words: Vec<&str> = title.split_whitespace().collect();
    let marker =
        |word: &&str| word.eq_ignore_ascii_case("gekijouban") || word.eq_ignore_ascii_case("movie");
    words.first().is_some_and(marker) || words.last().is_some_and(marker)
}

/// Replace a dot between two words of two or more letters with a space:
/// `Avatar.The` becomes `Avatar The`, while `S.H.I.E.L.D.` and `Mr. Robot` keep
/// their dots.
fn space_dotted_words(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let letters_before = |index: usize| {
        characters[..index]
            .iter()
            .rev()
            .take_while(|character| character.is_ascii_alphabetic())
            .count()
    };
    let letters_after = |index: usize| {
        characters[index + 1..]
            .iter()
            .take_while(|character| character.is_ascii_alphabetic())
            .count()
    };
    characters
        .iter()
        .enumerate()
        .map(|(index, &character)| {
            if character == '.' && letters_before(index) >= 2 && letters_after(index) >= 2 {
                ' '
            } else {
                character
            }
        })
        .collect()
}

/// The title as the library shows it: a `Gekijouban` or `Movie` marker at either
/// end removed, dotted words spaced out (`Avatar.The Way` becomes `Avatar The Way`), and a trailing
/// `Rip by <group>` credit removed. `None` when nothing is left.
fn clean_title(title: &str) -> Option<String> {
    static CREDIT: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the name tests"
        )]
        let regex = Regex::new(r"(?i)[\s._-]+rip(?:[\s._-]+by[\s._-]+[^\s._-]+)?$")
            .expect("literal release-credit pattern compiles");
        regex
    });
    let mut words: Vec<&str> = title.split_whitespace().collect();
    let is_marker =
        |word: &str| word.eq_ignore_ascii_case("gekijouban") || word.eq_ignore_ascii_case("movie");
    if words.first().is_some_and(|word| is_marker(word)) {
        words.remove(0);
    }
    if words.last().is_some_and(|word| is_marker(word)) {
        words.pop();
    }
    let text = words.join(" ");
    let text = space_dotted_words(&text);
    let text = CREDIT.replace(&text, "");
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Remove the `S03E23E24` run from a title anitomy left it in.
fn strip_episode_pair(title: &str) -> Option<String> {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the name tests"
        )]
        let regex = Regex::new(r"(?i)\s*s\d{1,2}(?:e\d{1,3})+")
            .expect("literal episode-pair pattern compiles");
        regex
    });
    let stripped = PATTERN.replace_all(title, " ");
    let stripped = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
    (!stripped.is_empty()).then_some(stripped)
}

/// Movie, episode or extra: anitomy's type first, then hunch.
/// True for a special named `- 00 (x.y)`: a `00` episode followed by a
/// decimal number in brackets.
fn special_episode(input: &str) -> bool {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        #[allow(
            clippy::expect_used,
            reason = "the pattern is a literal, covered by the name tests"
        )]
        let regex = Regex::new(r"(?i)\s-\s00\s\(\d+\.\d+\)").expect("the special pattern compiles");
        regex
    });
    PATTERN.is_match(input)
}

fn kind_hint(
    media_type: Option<&str>,
    episode: Option<EpisodeNumber>,
    input: &str,
    siblings: &[&str],
) -> Option<KindHint> {
    if let Some(kind) = media_type.and_then(type_hint) {
        return Some(kind);
    }
    if extra_marker(input) {
        return Some(KindHint::Extra);
    }
    if episode.is_some() {
        return Some(KindHint::Episode);
    }
    hunch::hunch_with_context(input, siblings)
        .media_type()
        .and_then(hunch_hint)
}

/// Words and folders that mark a bonus video without an anitomy `Type`.
///
/// The scanner decides the stored role from the folder class; this keeps the
/// parser's hint in step when the folder is passed with the file name
/// (`Bonus/Show - Digest Video.mkv`, `NC/Show - Creditless Ending.mkv`).
fn extra_marker(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    let folders: Vec<&str> = lower
        .split(['/', '\\'])
        .take_while(|component| !component.contains('.'))
        .collect();
    let folder_marks = [
        "nc",
        "ncop",
        "nced",
        "creditless",
        "bonus",
        "extra",
        "extras",
        "menu",
        "trailers",
    ];
    if folders.iter().any(|folder| {
        folder
            .split(|character: char| !character.is_alphanumeric())
            .any(|token| folder_marks.contains(&token))
    }) {
        return true;
    }
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    ["creditless", "ncop", "nced", "trailer", "preview"]
        .iter()
        .any(|word| tokens.contains(word))
}

/// What an anitomy `Type` element says: `TV`, `Movie`, `OVA`, `OP`, ...
fn type_hint(media_type: &str) -> Option<KindHint> {
    let value = media_type.to_ascii_lowercase();
    if value.contains("movie") || value == "gekijouban" {
        return Some(KindHint::Movie);
    }
    if ["tv", "ova", "oad", "ona", "sp", "special"]
        .iter()
        .any(|word| value == *word)
    {
        return Some(KindHint::Episode);
    }
    if [
        "op",
        "ed",
        "nc",
        "trailer",
        "bonus",
        "menu",
        "creditless",
        "ending",
        "opening",
    ]
    .iter()
    .any(|word| value == *word)
    {
        return Some(KindHint::Extra);
    }
    None
}

fn hunch_hint(media_type: MediaType) -> Option<KindHint> {
    match media_type {
        MediaType::Movie => Some(KindHint::Movie),
        MediaType::Episode => Some(KindHint::Episode),
        MediaType::Extra => Some(KindHint::Extra),
        // hunch marks the enum non-exhaustive for future kinds.
        _ => None,
    }
}
