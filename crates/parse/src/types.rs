//! The parser's output types.
//!
//! A [`ParsedName`] is what one filename (or one release folder name) parses
//! to. A [`ParsedRelease`] adds the release-wide facts the matcher needs: the
//! title candidates, the season hint, the kind hint and the episode range.
//!
//! Everything here is plain data: `serde` derives let the store keep the
//! parse result as the `parsed` JSON column.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// What the parser thinks a video is, before a provider says otherwise.
///
/// The plan's "movie, episode or extra" hint. An extra is a creditless OP/ED,
/// a bonus video or a menu; it is not counted as an episode of the release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KindHint {
    /// A single film.
    Movie,
    /// An episode of a series, or a special that maps to one.
    Episode,
    /// A video that is not an episode: OP/ED, bonus, menu, trailer.
    Extra,
}

/// An episode number, with the half numbers the sample uses (`48.5`).
///
/// `hundredths` keeps the fractional part as an integer so the type stays
/// `Eq` and `Hash`. `48.5` is `whole = 48, hundredths = 50`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EpisodeNumber {
    /// The part before the decimal point.
    pub whole: u32,
    /// The fractional part scaled to hundredths; zero for a whole number.
    pub hundredths: u32,
}

impl EpisodeNumber {
    /// A whole episode number.
    #[must_use]
    pub const fn new(whole: u32) -> Self {
        Self {
            whole,
            hundredths: 0,
        }
    }

    /// True when the number has a fractional part (`48.5`).
    #[must_use]
    pub const fn is_fractional(&self) -> bool {
        self.hundredths != 0
    }

    /// A total order key that sorts `48.5` between `48` and `49`.
    #[must_use]
    pub const fn key(&self) -> u64 {
        self.whole as u64 * 100 + self.hundredths as u64
    }
}

// The failure has no payload and no user-facing message: callers only need to
// know that the element was not a number.
impl FromStr for EpisodeNumber {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (whole, fraction) = value
            .split_once('.')
            .map_or((value, None), |parts| (parts.0, Some(parts.1)));
        let whole: u32 = whole.parse().map_err(|_| ())?;
        let Some(fraction) = fraction else {
            return Ok(Self::new(whole));
        };
        let digits: String = fraction.chars().take(2).collect();
        let mut padded = digits;
        while padded.len() < 2 {
            padded.push('0');
        }
        let hundredths: u32 = padded.parse().map_err(|_| ())?;
        Ok(Self { whole, hundredths })
    }
}

impl fmt::Display for EpisodeNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.hundredths == 0 {
            return write!(formatter, "{}", self.whole);
        }
        let mut text = format!("{}.{:02}", self.whole, self.hundredths);
        while text.ends_with('0') {
            text.pop();
        }
        formatter.write_str(&text)
    }
}

/// One filename parsed by anitomy, with the hunch fallback hint.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedName {
    /// The title anitomy found, NFKC-normalised.
    pub title: Option<String>,
    /// The episode title, when the name carries one.
    pub episode_title: Option<String>,
    /// The episode number, half numbers included.
    pub episode: Option<EpisodeNumber>,
    /// The season number from anitomy (`S2`, `2nd Season`, `Season II`).
    pub season: Option<u32>,
    /// A release year.
    pub year: Option<i32>,
    /// The release group tag.
    pub release_group: Option<String>,
    /// The release version (`v2` in `01v2`).
    pub release_version: Option<u32>,
    /// The anitomy type token: `TV`, `Movie`, `OVA`, `SP`, `OP`, `ED`, ...
    pub media_type: Option<String>,
    /// The source token as anitomy found it: `BDRip`, `BluRay`, `WEB-DL`,
    /// `WEBRip`, `HDTV`, a streaming service name. Duplicate ranking compares
    /// it through the configured source order (see
    /// `matcher::duplicates::Ranking`).
    pub source: Option<String>,
    /// The resolution token as anitomy found it: `1080p` or `1920x1080`.
    pub resolution: Option<String>,
    /// The movie, episode or extra hint.
    pub kind: Option<KindHint>,
}

/// One video file with its parsed name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedFile {
    /// Path relative to the release folder (or the file name for a loose
    /// release), as given to [`crate::parse_release`].
    pub rel_path: String,
    /// The parsed file name.
    pub name: ParsedName,
}

/// Where a title candidate came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleSource {
    /// The title most files share.
    Invariant,
    /// The release folder name, or the loose video's name.
    Folder,
    /// The invariant title with its season suffix removed.
    InvariantWithoutSeason,
    /// The folder title with its season suffix removed.
    FolderWithoutSeason,
    /// The part before ` - ` in the invariant title.
    InvariantBase,
    /// The part before ` - ` in the folder title.
    FolderBase,
}

/// One title the matcher may search with.
///
/// `normalized` is the NFKC, transliterated, lowercased and punctuation-free
/// form used for scoring; `text` is what the provider search sends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleCandidate {
    /// The display title, with its original case and script.
    pub text: String,
    /// The form used for similarity scoring and cache keys.
    pub normalized: String,
    /// Which rule produced this candidate.
    pub source: TitleSource,
}

/// The lowest and highest episode number in a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeRange {
    /// The lowest number, ignoring extras.
    pub first: EpisodeNumber,
    /// The highest number, ignoring extras.
    pub last: EpisodeNumber,
}

/// Everything the parse stage tells the matcher about one release.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParsedRelease {
    /// The release folder path (or loose video path) as given.
    pub rel_path: String,
    /// The title parsed from the release name, without season words.
    pub folder_title: Option<String>,
    /// Every title worth searching with, deduplicated by `normalized`.
    pub titles: Vec<TitleCandidate>,
    /// The season the release says it is, when it says one.
    pub season: Option<u32>,
    /// The release year, from the files or the folder.
    pub year: Option<i32>,
    /// The source token (`BDRip`, `WEB-DL`, ...): the token most videos
    /// agree on, falling back to the release name.
    pub source: Option<String>,
    /// The resolution token (`1080p`, `1920x1080`): the token most videos
    /// agree on, falling back to the release name.
    pub resolution: Option<String>,
    /// The movie, episode or extra hint for the release.
    pub kind: Option<KindHint>,
    /// The episode span of the release's main videos.
    pub episodes: Option<EpisodeRange>,
    /// One entry per video, in the order given to
    /// [`crate::parse_release`].
    pub files: Vec<ParsedFile>,
}

impl ParsedRelease {
    /// The candidate texts, for a provider search that takes several titles.
    pub fn title_texts(&self) -> impl Iterator<Item = &str> {
        self.titles.iter().map(|candidate| candidate.text.as_str())
    }
}
