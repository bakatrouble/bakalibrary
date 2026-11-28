//! Word classification for sidecar names.
//!
//! Names are split into words and each word is sorted into a language, a
//! flag, a role word or a title word. Season markers are removed as whole
//! sequences, because `Season 1` and `Сезон 1` span two words.

use crate::language;

/// Words that mark a forced track. Cyrillic `надписи` is not a Jellyfin flag,
/// so it is rewritten to `forced` and dropped from the title.
const FORCED_WORDS: &[&str] = &[
    "foreign",
    "forced",
    "sign",
    "signs",
    "song",
    "songs",
    "надписи",
    "надпись",
];

/// Words that mark a hearing-impaired track.
const SDH_WORDS: &[&str] = &["cc", "hi", "sdh"];

/// Words that mark a default track in a source name.
const DEFAULT_WORDS: &[&str] = &["default"];

/// Words that introduce a season number instead of a title.
const SEASON_WORDS: &[&str] = &["season", "seasons", "сезон", "сезоны"];

/// Role and technical words that are never part of a track title.
const ROLE_WORDS: &[&str] = &[
    "aac",
    "ac3",
    "ass",
    "audio",
    "avc",
    "avi",
    "bd",
    "bdrip",
    "bluray",
    "comment",
    "commentary",
    "channels",
    "cr",
    "dd",
    "ddp",
    "dts",
    "dub",
    "eac3",
    "ep",
    "fps",
    "flac",
    "font",
    "fonts",
    "h264",
    "h265",
    "hdtv",
    "hevc",
    "idx",
    "m2ts",
    "mkv",
    "mka",
    "mp3",
    "mp4",
    "opus",
    "remux",
    "rip",
    "sdr",
    "sound",
    "ssa",
    "sub",
    "subs",
    "subtitle",
    "subtitles",
    "sup",
    "srt",
    "thd",
    "truehd",
    "ts",
    "vtt",
    "voice",
    "web",
    "webdl",
    "webrip",
    "x264",
    "x265",
    "шрифты",
    "комментарий",
    "комментарии",
    "суб",
    "субтитры",
    "озвучка",
];

/// Split a name into words; dots, brackets and dashes separate words while
/// spaces inside a group name survive as separate words that are joined back.
pub(crate) fn split(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_alphanumeric() || matches!(character, '&' | '\'' | '’') {
            current.push(character);
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// True when a word is a `default` flag word.
pub(crate) fn is_default(word: &str) -> bool {
    DEFAULT_WORDS.contains(&word.to_lowercase().as_str())
}

/// True when a word is a forced-track word (`signs`, `надписи`, ...).
pub(crate) fn is_forced(word: &str) -> bool {
    FORCED_WORDS.contains(&word.to_lowercase().as_str())
}

/// True when a word is a hearing-impaired word (`sdh`, `cc`, `hi`).
pub(crate) fn is_sdh(word: &str) -> bool {
    SDH_WORDS.contains(&word.to_lowercase().as_str())
}

fn is_flag(word: &str) -> bool {
    is_forced(word) || is_sdh(word) || is_default(word)
}

fn is_role(word: &str) -> bool {
    ROLE_WORDS.contains(&word.to_lowercase().as_str())
}

/// True when a word is a language code or alias, a flag or a role word.
pub(crate) fn is_known(word: &str) -> bool {
    is_flag(word) || is_role(word) || language::canonical_language(word).is_some()
}

/// True when a word is a language code or alias.
pub(crate) fn is_language(word: &str) -> bool {
    language::canonical_language(word).is_some()
}

/// True when a word is a bare number.
pub(crate) fn is_number(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|character| character.is_ascii_digit())
}

/// Season and episode markers such as `s01`, `E02` or `Ep05`.
pub(crate) fn is_season_marker(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    for prefix in ["season", "ep", "s", "e"] {
        if let Some(digits) = lower.strip_prefix(prefix) {
            return is_number(digits);
        }
    }
    false
}

/// True when a word introduces a season number (`Season 1`, `Сезон 1`).
fn is_season_word(word: &str) -> bool {
    SEASON_WORDS.contains(&word.to_lowercase().as_str())
}

/// Remove season markers from a word list. `S01` is one word; `Season 1` and
/// `Сезон 1` span two, so the number after the season word goes too.
pub(crate) fn outside_season_markers(words: Vec<String>) -> Vec<String> {
    let mut kept = Vec::with_capacity(words.len());
    let mut pending = words.into_iter().peekable();
    while let Some(word) = pending.next() {
        if is_season_word(&word) {
            if pending.peek().is_some_and(|next| is_number(next)) {
                pending.next();
            }
            continue;
        }
        if is_season_marker(&word) {
            continue;
        }
        kept.push(word);
    }
    kept
}
