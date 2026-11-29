//! Wrap the filename parsers and normalise titles, season hints and roman
//! numerals.
//!
//! anitomy-ng is the primary parser for all three media types. It is run per
//! folder with `parse_together` (sibling context) and on the release folder
//! name. hunch only supplies the movie, episode or extra hint when anitomy
//! finds no episode number; it tells the three apart better and parses titles
//! worse (section 1 of the plan).
//!
//! The stage is pure: it takes release paths and names, and returns
//! [`ParsedRelease`]. It reads no files.
//!
//! ```
//! let release = bakalibrary_parse::parse_release(
//!     "Anime/[VCB-Studio] Kaguya-sama wa Kokurasetai S2",
//!     &["[VCB-Studio] Kaguya-sama wa Kokurasetai S2 - 01.mkv"],
//! );
//! assert_eq!(release.season, Some(2));
//! assert_eq!(release.folder_title.as_deref(), Some("Kaguya-sama wa Kokurasetai"));
//! ```

pub mod filename;
pub mod normalize;
pub mod release;
pub mod season;
pub mod types;

pub use filename::{parse_name, parse_names};
pub use normalize::{normalize, normalize_keeping_brackets, split_base, strip_brackets};
pub use release::parse_release;
pub use season::{SeasonHint, SeasonSource};
pub use types::{
    EpisodeNumber, EpisodeRange, KindHint, ParsedFile, ParsedName, ParsedRelease, TitleCandidate,
    TitleSource,
};
