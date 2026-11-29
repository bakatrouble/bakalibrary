//! Language codes and text sniffing for sidecar names.
//!
//! The naming language is ISO 639-2/B (`rus`, `eng`, `jpn`), because that is
//! what Jellyfin reads back from a sidecar name and what the sidecar name records.
//! A token is accepted as a language when it is one of the languages the
//! detector knows, in its 639-1, 639-2 or 639-3 form; the check is based on
//! `whatlang`'s language set, so technical words such as `srt`, `ass` or `dub`
//! that are also obscure 639-3 codes are not read as languages.
//!
//! When the name and the folders say nothing, a subtitle's dialogue is
//! sniffed with `whatlang`. Only reliable detections are used.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use bakalibrary_schema::FileRole;

/// Two-letter codes that are English words or flags and would otherwise be
/// read as a language (`It`, `no`, `hi`). Their three-letter form still works.
const AMBIGUOUS_TWO_LETTER: &[&str] = &[
    "am", "an", "as", "at", "be", "by", "do", "go", "he", "hi", "id", "if", "in", "is", "it", "me",
    "my", "no", "of", "on", "or", "ok", "so", "to", "up", "us", "we",
];

/// Alternate 3-letter codes that do not match the code `whatlang` uses for
/// the same language: ISO 639-2/B forms (`chi`, `ger`, ...), and the two
/// macrolanguage 639-3 codes whose individual form `whatlang` knows instead
/// (`zho` is Chinese in general, but `whatlang` only has Mandarin, `cmn`;
/// likewise `fas` and Persian's `pes`). Applied to the 639-3 form from
/// either an ISO token or an [`isolang`] lookup, so `zh`, `zho`, `fa` and
/// `fas` all resolve the same way as `cmn` and `pes`.
const ALT_THREE: &[(&str, &str)] = &[
    ("arm", "hye"),
    ("bur", "mya"),
    ("chi", "cmn"),
    ("cze", "ces"),
    ("dut", "nld"),
    ("fas", "pes"),
    ("fil", "tgl"),
    ("fre", "fra"),
    ("geo", "kat"),
    ("ger", "deu"),
    ("gre", "ell"),
    ("mac", "mkd"),
    ("nor", "nob"),
    ("per", "pes"),
    ("rum", "ron"),
    ("slo", "slk"),
    ("wel", "cym"),
    ("zho", "cmn"),
];

/// Words seen in the sample that mean a language but are not ISO codes.
const ALIASES: &[(&str, &str)] = &[
    ("англ", "eng"),
    ("английские", "eng"),
    ("английский", "eng"),
    ("бел", "bel"),
    ("беларуская", "bel"),
    ("венг", "hun"),
    ("венгерский", "hun"),
    ("дат", "dan"),
    ("исп", "spa"),
    ("испанский", "spa"),
    ("итал", "ita"),
    ("итальянский", "ita"),
    ("кит", "chi"),
    ("китайский", "chi"),
    ("кор", "kor"),
    ("корейский", "kor"),
    ("нем", "ger"),
    ("немецкий", "ger"),
    ("нидер", "dut"),
    ("норв", "nor"),
    ("поль", "pol"),
    ("польский", "pol"),
    ("порт", "por"),
    ("португальский", "por"),
    ("рус", "rus"),
    ("русские", "rus"),
    ("русский", "rus"),
    ("тур", "tur"),
    ("турецкий", "tur"),
    ("укр", "ukr"),
    ("украинский", "ukr"),
    ("українська", "ukr"),
    ("фин", "fin"),
    ("финский", "fin"),
    ("франц", "fre"),
    ("французский", "fre"),
    ("чеш", "cze"),
    ("чешский", "cze"),
    ("швед", "swe"),
    ("шведский", "swe"),
    ("япон", "jpn"),
    ("японские", "jpn"),
    ("японский", "jpn"),
    ("danish", "dan"),
    ("dutch", "dut"),
    ("english", "eng"),
    ("finnish", "fin"),
    ("french", "fre"),
    ("german", "ger"),
    ("hebrew", "heb"),
    ("hungarian", "hun"),
    ("italian", "ita"),
    ("jap", "jpn"),
    ("japanese", "jpn"),
    ("korean", "kor"),
    ("norwegian", "nor"),
    ("polish", "pol"),
    ("portuguese", "por"),
    ("russian", "rus"),
    ("spanish", "spa"),
    ("swedish", "swe"),
    ("turkish", "tur"),
    ("ukrainian", "ukr"),
];

/// A language token in its 639-1 or 639-3 form, as a 639-2/B code.
#[must_use]
pub fn iso_language(word: &str) -> Option<String> {
    let lower = word.to_ascii_lowercase();
    let three = match lower.len() {
        2 => {
            if AMBIGUOUS_TWO_LETTER.contains(&lower.as_str()) {
                return None;
            }
            isolang::Language::from_639_1(&lower)?.to_639_3().to_owned()
        }
        3 => lower,
        _ => return None,
    };
    let three = alt_three(&three);
    whatlang::Lang::from_code(three)?;
    Some(b_code(three).to_owned())
}

/// `code`, or the `whatlang`-native form [`ALT_THREE`] maps it from.
fn alt_three(code: &str) -> &str {
    ALT_THREE
        .iter()
        .find(|(alt, _)| *alt == code)
        .map_or(code, |(_, mapped)| *mapped)
}

/// A language alias (`Rus`, `jap`, `Русские`, `English`), as a 639-2/B code.
/// [`b_code`] re-canonicalizes the table's value, so [`ALIASES`] stays
/// correct even if a future entry is added in its 639-2/T spelling.
#[must_use]
pub fn alias_language(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    ALIASES
        .iter()
        .find(|(alias, _)| *alias == lower)
        .map(|(_, code)| b_code(code).to_owned())
}

/// Read a token as a language, alias first so `rus` and `Russian` agree.
#[must_use]
pub fn canonical_language(word: &str) -> Option<String> {
    alias_language(word).or_else(|| iso_language(word))
}

/// The language of a text, with `whatlang`; unreliable guesses are dropped.
#[must_use]
pub fn detect_language(text: &str) -> Option<String> {
    let info = whatlang::detect(text)?;
    if !info.is_reliable() {
        return None;
    }
    Some(b_code(info.lang().code()).to_owned())
}

/// Sniff one external subtitle. Bitmap formats carry no text, and the file
/// read is best effort: an unreadable sidecar simply keeps its name language.
pub(crate) fn sniff_subtitle(root: &Path, rel_path: &str, role: FileRole) -> Option<String> {
    if role != FileRole::Subtitle {
        return None;
    }
    let extension = Path::new(rel_path)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)?;
    // Bitmap subtitles carry no dialogue text; `.sub` is normally VobSub.
    if matches!(extension.as_str(), "sup" | "sub") {
        return None;
    }
    let mut file = File::open(root.join(rel_path)).ok()?;
    let mut buffer = vec![0_u8; 8192];
    let read = file.read(&mut buffer).ok()?;
    let text = String::from_utf8_lossy(&buffer[..read]);
    let dialogue = dialogue_text(&text, &extension);
    detect_language(&dialogue)
}

/// The 639-2/B spelling of a 639-3 code.
fn b_code(three: &str) -> &str {
    match three {
        "cmn" => "chi",
        "ces" => "cze",
        "cym" => "wel",
        "deu" => "ger",
        "ell" => "gre",
        "fra" => "fre",
        "hye" => "arm",
        "kat" => "geo",
        "mkd" => "mac",
        "mya" => "bur",
        "nld" => "dut",
        "nob" => "nor",
        "pes" => "per",
        "ron" => "rum",
        "slk" => "slo",
        other => other,
    }
}

/// Dialogue lines without timestamps, indices or formatting tags.
fn dialogue_text(text: &str, extension: &str) -> String {
    if matches!(extension, "ass" | "ssa") {
        return text
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("Dialogue:"))
            .filter_map(|line| line.splitn(10, ',').nth(9))
            .map(clean_line)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
    }
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.chars().all(|value| value.is_ascii_digit()))
        .filter(|line| !line.contains("-->"))
        .filter(|line| {
            !["WEBVTT", "NOTE", "STYLE", "Format:", "Dialogue:"]
                .iter()
                .any(|prefix| line.starts_with(prefix))
        })
        .map(clean_line)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Remove subtitle markup from a dialogue line.
fn clean_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut tag = false;
    let mut brace = false;
    for character in line.chars() {
        match character {
            '<' => tag = true,
            '>' => tag = false,
            '{' => brace = true,
            '}' => brace = false,
            _ if tag || brace => {}
            '\\' => out.push(' '),
            _ => out.push(character),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
