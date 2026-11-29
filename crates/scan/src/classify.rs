//! File roles and folder classes, decided by extension and folder path.
//!
//! Everything here is pure: given a file path inside a release, the folder
//! path and whether an `.idx` sibling exists, it names the role. The lists are
//! the lists in this module; add to them when a real file needs a new role.

use std::path::Path;

use bakalibrary_schema::FileRole;

/// What a folder inside a release is for. This is not stored: the stored role
/// folds an extra video into [`FileRole::Extra`], and the parse and sidecar
/// stages use the class to treat specials and sidecar folders correctly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderClass {
    /// Episodes, movies and their normal sidecars.
    Main,
    /// A `Special`, `Specials`, `SP` or `OVA` folder: mapped to season 00.
    Special,
    /// An `NC`, `Bonus`, `Extras`, `Menu` or `Creditless` folder.
    Extra,
    /// A language, subtitle, audio or group folder: it holds sidecars.
    Sidecar,
}

const VIDEO_EXTENSIONS: &[&str] = &["mkv", "mp4", "m4v", "avi", "ts", "m2ts", "webm"];
const SUBTITLE_EXTENSIONS: &[&str] = &["ass", "ssa", "srt", "vtt", "sup"];
const AUDIO_EXTENSIONS: &[&str] = &[
    "mka", "ac3", "eac3", "dts", "thd", "flac", "aac", "mp3", "opus",
];
const FONT_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc"];
const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff", "avif",
];

/// Folder names that mark extras. A video inside one gets
/// [`FileRole::Extra`], so sidecar rules do not count it as a main video.
const EXTRA_FOLDERS: &[&str] = &[
    "bonus",
    "creditless",
    "extra",
    "extras",
    "menu",
    "nc",
    "nced",
    "ncop",
    "trailers",
];

/// Folder names that mark specials: episodes mapped to season 00.
const SPECIAL_FOLDERS: &[&str] = &["oad", "ova", "ovas", "sp", "special", "specials"];

/// Folder names that mark a sidecar folder by role rather than language.
const SIDECAR_WORDS: &[&str] = &[
    "audio",
    "cc",
    "commentary",
    "dub",
    "forced",
    "sdh",
    "signs",
    "songs",
    "sound",
    "soundtrack",
    "sub",
    "subs",
    "subtitle",
    "subtitles",
    "voice",
];

/// Language words and codes that mark a sidecar folder. Only ISO 639-2/B
/// codes and full names are listed for languages whose two-letter code is an
/// English word; the short set below is unambiguous.
const LANGUAGE_WORDS: &[&str] = &[
    "ara",
    "arabic",
    "be",
    "bel",
    "belarusian",
    "ces",
    "chi",
    "chinese",
    "cs",
    "cze",
    "da",
    "dan",
    "danish",
    "de",
    "deu",
    "dut",
    "dutch",
    "en",
    "eng",
    "english",
    "es",
    "fi",
    "fin",
    "finnish",
    "fra",
    "fre",
    "french",
    "fr",
    "ger",
    "german",
    "he",
    "heb",
    "hebrew",
    "hun",
    "hungarian",
    "it",
    "ita",
    "italian",
    "ja",
    "jap",
    "jpn",
    "japanese",
    "ko",
    "kor",
    "korean",
    "nl",
    "nld",
    "no",
    "nor",
    "norwegian",
    "pl",
    "pol",
    "polish",
    "por",
    "portuguese",
    "pt",
    "ru",
    "rus",
    "russian",
    "spanish",
    "spa",
    "sv",
    "swe",
    "swedish",
    "tr",
    "tur",
    "turkish",
    "uk",
    "ukr",
    "ukrainian",
    "zh",
    "zho",
];

/// Russian folder words in the sample (`Rus subs`, `надписи`).
const CYRILLIC_WORDS: &[&str] = &[
    "англ",
    "надписи",
    "озвучка",
    "рус",
    "русские",
    "русский",
    "субтитры",
    "япон",
    "японский",
];

/// The role of one file.
///
/// `rel_path` is the file path relative to its release folder, so a folder
/// name inside the release is what marks extras and sidecars; `has_idx_sibling`
/// makes a `.sub` file a subtitle only when its `.idx` companion exists.
#[must_use]
pub fn role(rel_path: &Path, folder: FolderClass, has_idx_sibling: bool) -> FileRole {
    let extension = rel_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let role = match extension.as_deref() {
        Some(extension) if VIDEO_EXTENSIONS.contains(&extension) => FileRole::Video,
        Some(extension) if SUBTITLE_EXTENSIONS.contains(&extension) => FileRole::Subtitle,
        Some("sub") if has_idx_sibling => FileRole::Subtitle,
        Some(extension) if AUDIO_EXTENSIONS.contains(&extension) => FileRole::Audio,
        Some(extension) if FONT_EXTENSIONS.contains(&extension) => FileRole::Font,
        Some(extension) if IMAGE_EXTENSIONS.contains(&extension) => FileRole::Image,
        _ => FileRole::Ignored,
    };
    if folder == FolderClass::Extra && role == FileRole::Video {
        FileRole::Extra
    } else {
        role
    }
}

/// The class of a folder, from the path relative to its release folder.
///
/// Extra wins over special, which wins over sidecar, so `Bonus/RUS Sound`
/// stays extra.
#[must_use]
pub fn folder_class(dir: &Path) -> FolderClass {
    let mut extra = false;
    let mut special = false;
    let mut sidecar = false;
    for component in dir.components() {
        let Some(name) = component.as_os_str().to_str() else {
            continue;
        };
        match folder_kind(name) {
            Some(FolderClass::Extra) => extra = true,
            Some(FolderClass::Special) => special = true,
            Some(FolderClass::Sidecar) => sidecar = true,
            Some(FolderClass::Main) | None => {}
        }
    }
    if extra {
        FolderClass::Extra
    } else if special {
        FolderClass::Special
    } else if sidecar {
        FolderClass::Sidecar
    } else {
        FolderClass::Main
    }
}

/// What one folder name marks, before the precedence between names is applied.
fn folder_kind(name: &str) -> Option<FolderClass> {
    let lower = name.to_lowercase();
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.iter().any(|token| EXTRA_FOLDERS.contains(token)) {
        return Some(FolderClass::Extra);
    }
    if tokens.iter().any(|token| SPECIAL_FOLDERS.contains(token)) {
        return Some(FolderClass::Special);
    }
    if lower.contains('[') && lower.contains(']') {
        return Some(FolderClass::Sidecar);
    }
    let sidecar = tokens.iter().any(|token| {
        SIDECAR_WORDS.contains(token)
            || LANGUAGE_WORDS.contains(token)
            || CYRILLIC_WORDS.contains(token)
    });
    if sidecar {
        Some(FolderClass::Sidecar)
    } else {
        None
    }
}
