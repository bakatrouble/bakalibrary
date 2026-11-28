//! Ignore globs: the paths that are skipped before classification.
//!
//! The globs are matched case-insensitively against every path from the
//! release root down. A match on a folder also ignores everything under it,
//! because a glob such as `**/BD menu/**` only matches the entries inside the
//! folder, never the folder itself.

use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::error::ScanError;

/// The default ignore globs from the plan. They are configurable: pass another
/// set to [`crate::Scanner::with_ignore`] to replace them.
pub const DEFAULT_IGNORE_GLOBS: &[&str] = &[
    "**/.unwanted/**",
    "**/.*",
    "**/*.parts",
    "**/*.!qB",
    "**/BD menu/**",
    "**/Scan/**",
    "**/*sample*",
];

/// A set of ignore glob patterns. A pattern set replaces the defaults; use
/// [`IgnoreGlobs::defaults`] to keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IgnoreGlobs {
    patterns: Vec<String>,
}

impl Default for IgnoreGlobs {
    fn default() -> Self {
        Self::defaults()
    }
}

impl IgnoreGlobs {
    /// The built-in default globs.
    #[must_use]
    pub fn defaults() -> Self {
        Self::new(DEFAULT_IGNORE_GLOBS.iter().copied())
    }

    /// A pattern set from any iterator of patterns.
    pub fn new<I, S>(patterns: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            patterns: patterns.into_iter().map(Into::into).collect(),
        }
    }

    /// The patterns as written, for config round-tripping and logs.
    #[must_use]
    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    /// Compile the patterns once, so a caller that matches many paths (the
    /// watcher on every event) does not rebuild the glob set each time.
    ///
    /// # Errors
    ///
    /// A pattern does not compile.
    pub fn matcher(&self) -> Result<IgnoreMatcher, ScanError> {
        let mut builder = GlobSetBuilder::new();
        for pattern in &self.patterns {
            let glob = GlobBuilder::new(pattern)
                .literal_separator(true)
                .case_insensitive(true)
                .build()
                .map_err(|source| ScanError::Glob {
                    pattern: pattern.clone(),
                    source,
                })?;
            builder.add(glob);
        }
        let set = builder.build().map_err(|source| ScanError::Glob {
            pattern: self.patterns.join(", "),
            source,
        })?;
        Ok(IgnoreMatcher { set })
    }
}

/// A compiled [`IgnoreGlobs`].
#[derive(Clone, Debug)]
pub struct IgnoreMatcher {
    set: GlobSet,
}

impl IgnoreMatcher {
    /// True when `rel_path` or one of its parent folders matches a glob.
    #[must_use]
    pub fn is_ignored(&self, rel_path: &Path) -> bool {
        let mut prefix = PathBuf::new();
        for component in rel_path.components() {
            prefix.push(component);
            if self.set.is_match(&prefix) {
                return true;
            }
        }
        false
    }
}
