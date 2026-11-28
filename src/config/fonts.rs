//! The fallback-font folder settings (PLAN section 5.12).

use serde::{Deserialize, Serialize};

/// How fonts are gathered for Jellyfin's fallback-font folder.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct FontsConfig {
    /// Link only the families the release's `.ass`/`.ssa` files name.
    ///
    /// The web player downloads every file in the folder on each playback,
    /// so the default keeps the folder to what the subtitles actually use.
    pub only_referenced: bool,
}

impl Default for FontsConfig {
    fn default() -> Self {
        Self {
            only_referenced: true,
        }
    }
}

impl FontsConfig {
    /// The folder the layout stage fills.
    ///
    /// The layout crate takes the flag as a plain value so it does not depend
    /// on the binary's config; this is the one place the setting becomes one.
    #[must_use]
    pub fn folder(&self) -> bakalibrary_layout::FontFolder {
        bakalibrary_layout::FontFolder::new(self.only_referenced)
    }
}
