//! Provider references and their text form.
//!
//! An override, a match row and a library item all name a provider entry the
//! same way: `anilist:12345`, `tmdb-tv:1396` or `tmdb-movie:603` (PLAN
//! section 5.3). [`ProviderRef`] keeps the pair apart and serialises as that
//! text, so the override payload and the wire schema carry one consistent
//! spelling.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

use crate::MediaKind;

/// Which provider an id belongs to.
///
/// The text form is the prefix of a [`ProviderRef`]: `anilist`, `tmdb-tv` or
/// `tmdb-movie`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    /// An AniList entry: a series, film, OVA or special.
    Anilist,
    /// A TMDB show (`tmdb-tv`).
    TmdbTv,
    /// A TMDB film (`tmdb-movie`).
    TmdbMovie,
}

impl ProviderKind {
    /// The text form, used as the ref prefix.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Anilist => "anilist",
            Self::TmdbTv => "tmdb-tv",
            Self::TmdbMovie => "tmdb-movie",
        }
    }

    /// The media kind an entry of this provider is.
    #[must_use]
    pub const fn media_kind(self) -> MediaKind {
        match self {
            Self::Anilist => MediaKind::Anime,
            Self::TmdbTv => MediaKind::Show,
            Self::TmdbMovie => MediaKind::Movie,
        }
    }
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for ProviderKind {
    type Err = InvalidProviderRef;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "anilist" => Ok(Self::Anilist),
            "tmdb-tv" => Ok(Self::TmdbTv),
            "tmdb-movie" => Ok(Self::TmdbMovie),
            _ => Err(InvalidProviderRef::new(value)),
        }
    }
}

/// One provider entry, as `<provider>:<id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProviderRef {
    /// The provider the id belongs to.
    pub provider: ProviderKind,
    /// The provider's own positive id.
    pub id: i64,
}

impl ProviderRef {
    /// A reference from its parts.
    #[must_use]
    pub const fn new(provider: ProviderKind, id: i64) -> Self {
        Self { provider, id }
    }

    /// The media kind the referenced entry is.
    #[must_use]
    pub const fn kind(&self) -> MediaKind {
        self.provider.media_kind()
    }
}

impl fmt::Display for ProviderRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.provider, self.id)
    }
}

impl FromStr for ProviderRef {
    type Err = InvalidProviderRef;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (provider, id) = value
            .split_once(':')
            .ok_or_else(|| InvalidProviderRef::new(value))?;
        let provider = ProviderKind::from_str(provider)?;
        let id: i64 = id.parse().map_err(|_| InvalidProviderRef::new(value))?;
        if id <= 0 {
            return Err(InvalidProviderRef::new(value));
        }
        Ok(Self::new(provider, id))
    }
}

// A ref is one string on the wire and in the override payload, not a struct
// with two fields: the text form is what a person edits and what the CLI pins.
impl Serialize for ProviderRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ProviderRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_str(&text).map_err(de::Error::custom)
    }
}

/// A provider reference that is not `<anilist|tmdb-tv|tmdb-movie>:<id>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidProviderRef {
    /// The rejected text.
    pub text: String,
}

impl InvalidProviderRef {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
        }
    }
}

impl fmt::Display for InvalidProviderRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:?} is not a provider reference (want anilist:<id>, tmdb-tv:<id> or tmdb-movie:<id>)",
            self.text
        )
    }
}

impl std::error::Error for InvalidProviderRef {}
