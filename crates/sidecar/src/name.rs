//! Track description and Jellyfin names.
//!
//! A sidecar is described from the words after the video stem, its whole name
//! or its folders (which part depends on the rule) plus the folders between the
//! release root and the file. Language and role words are removed, flag words
//! set the flags, and everything else becomes the track title. The same words
//! supply the language and flags, so `Track.rus` and `English SDH` are read
//! even when the rule has no suffix.
//!
//! The name follows `<target stem>[.<title>].<lang>[.<flags>].<ext>`. Jellyfin
//! splits the name on dots, so the title is one segment and may contain
//! spaces; a dot in a title would turn into another segment and is replaced.

use crate::language;
use crate::words;

/// The Jellyfin flags a sidecar name carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// `default`: the preferred subtitle of its video.
    pub default: bool,
    /// `forced` or `foreign`: signs and songs only.
    pub forced: bool,
    /// `sdh`, `cc` or `hi`: hearing impaired.
    pub sdh: bool,
}

/// Where a track title may come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitleScope {
    /// The words after the video stem, then the folders (stem rules).
    Suffix,
    /// The whole sidecar name, then the folders (single video rule).
    Name,
    /// Only the folders (episode-key rule; the name is the show and the
    /// episode title, not a track description).
    Folders,
}

/// The description of one sidecar, before collision handling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Description {
    /// Every title candidate, most specific first, without duplicates.
    pub titles: Vec<String>,
    /// Words removed as language words; a colliding title is extended with
    /// them before a number is appended.
    pub dropped: Vec<String>,
    /// The resolved 639-2/B language.
    pub language: Option<String>,
    /// The resolved flags.
    pub flags: Flags,
}

/// Describe a sidecar from its suffix, its whole name and its folders.
///
/// `suffix` is the part of the name after the video stem; `name` is the whole
/// sidecar stem; `folders` holds the components between the release root and
/// the file, nearest first, and `sniffed` is the text-detected language when
/// the names gave none.
///
/// Languages and flags come from the same words that may name the title: the
/// suffix for the stem rules, the whole name for the single-video rule, and
/// the name's dot-separated tags for the episode-key rule, whose remaining
/// words are the show and episode titles (`Red Rum` in
/// `The Mentalist.2009.1x12 - Red Rum.srt` is not a Romanian tag).
pub(crate) fn describe(
    suffix: &str,
    name: &str,
    folders: &[String],
    sniffed: Option<String>,
    scope: TitleScope,
) -> Description {
    let suffix_words = words::outside_season_markers(words::split(suffix));
    let name_words = words::outside_season_markers(words::split(name));
    let folder_words: Vec<Vec<String>> = folders
        .iter()
        .map(|folder| words::outside_season_markers(words::split(folder)))
        .collect();
    let name_tokens = match scope {
        TitleScope::Suffix => suffix_words.clone(),
        TitleScope::Name => name_words.clone(),
        TitleScope::Folders => name_tags(name),
    };
    let mut tokens: Vec<&String> = name_tokens.iter().collect();
    tokens.extend(folder_words.iter().flatten());
    let language = language_token(&tokens)
        .or_else(|| alias_token(&tokens))
        .or(sniffed);
    let flags = flags_of(&tokens);
    let mut titles = Vec::new();
    match scope {
        TitleScope::Suffix => push_title(&mut titles, &suffix_words),
        TitleScope::Name => push_title(&mut titles, &name_words),
        TitleScope::Folders => {}
    }
    for folder in &folder_words {
        push_title(&mut titles, folder);
    }
    let dropped = tokens
        .iter()
        .filter(|word| words::is_language(word))
        .map(|word| (*word).clone())
        .collect();
    Description {
        titles,
        dropped,
        language,
        flags,
    }
}

/// The Jellyfin file name for one sidecar.
#[must_use]
pub(crate) fn jellyfin_name(
    stem: &str,
    title: Option<&str>,
    language: Option<&str>,
    flags: Flags,
    extension: &str,
) -> String {
    let mut name = String::from(stem);
    if let Some(title) = title.map(sanitize).filter(|title| !title.is_empty()) {
        name.push('.');
        name.push_str(&title);
    }
    if let Some(language) = language {
        name.push('.');
        name.push_str(language);
    }
    if flags.default {
        name.push_str(".default");
    }
    if flags.forced {
        name.push_str(".forced");
    }
    if flags.sdh {
        name.push_str(".sdh");
    }
    name.push('.');
    name.push_str(extension);
    name
}

/// Extend a title with the removed language words, for a colliding name.
///
/// Flag and role words stay out: `signs` and `sub` describe the sidecar, not
/// the track, and Jellyfin would show them as a title.
pub(crate) fn extend_title(title: Option<&str>, dropped: &[String]) -> Option<String> {
    let mut parts: Vec<String> = title.map_or_default(words::split);
    for word in dropped {
        if !parts.iter().any(|part| part.eq_ignore_ascii_case(word)) {
            parts.push(word.clone());
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Replace dots and path separators so the title stays one Jellyfin segment.
pub(crate) fn sanitize(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|character| {
            if character == '.' || "\\/:*?\"<>|".contains(character) || character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn push_title(titles: &mut Vec<String>, words: &[String]) {
    let mut kept: Vec<&str> = Vec::new();
    for word in words {
        if words::is_known(word) || words::is_number(word) {
            continue;
        }
        if !kept.iter().any(|seen| seen.eq_ignore_ascii_case(word)) {
            kept.push(word);
        }
    }
    if kept.is_empty() {
        return;
    }
    let title = kept.join(" ");
    if !titles
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(&title))
    {
        titles.push(title);
    }
}

fn language_token(words: &[&String]) -> Option<String> {
    words.iter().find_map(|word| language::iso_language(word))
}

fn alias_token(words: &[&String]) -> Option<String> {
    words.iter().find_map(|word| language::alias_language(word))
}

fn flags_of(words: &[&String]) -> Flags {
    Flags {
        default: words.iter().any(|word| words::is_default(word)),
        forced: words.iter().any(|word| words::is_forced(word)),
        sdh: words.iter().any(|word| words::is_sdh(word)),
    }
}

/// Words of a name that may carry a language or flag tag, for the episode-key
/// rule: a tag is a whole dot-separated segment of its own (`rus` in
/// `Show 1x02.rus.srt`), while a segment with spaces is free text, the show or
/// episode title, and never a tag.
fn name_tags(name: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for segment in name.split('.') {
        let parts = words::split(segment);
        if let [word] = parts.as_slice() {
            tags.push(word.clone());
        }
    }
    words::outside_season_markers(tags)
}

/// True when a title is a full subtitle, used to pick the default.
#[must_use]
pub(crate) fn is_full_subtitle(title: Option<&str>) -> bool {
    let Some(title) = title else {
        return false;
    };
    let lower = title.to_lowercase();
    ["full", "полн", "complete", "полные"]
        .iter()
        .any(|word| lower.contains(word))
}
