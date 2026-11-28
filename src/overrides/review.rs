//! `bakalibrary review`: the releases waiting for a decision.

use std::fmt::Write as _;

use bakalibrary_schema::MediaKind;
use bakalibrary_store::records::ReviewItem;
use bakalibrary_store::{Store, StoreError};

use super::plural;

/// One review queue read.
#[derive(Clone, Debug)]
pub struct ReviewReport {
    /// The releases in `release.state = review`, in relative path order.
    pub items: Vec<ReviewItem>,
}

impl ReviewReport {
    /// Read the queue.
    ///
    /// # Errors
    ///
    /// A database failure.
    pub async fn load(store: &Store) -> Result<Self, StoreError> {
        Ok(Self {
            items: store.matches.review_queue().await?,
        })
    }

    /// Render the queue as the lines the command prints, with a trailing
    /// newline. A suggestion is the matcher's best candidate; `no candidates`
    /// means the provider search found nothing and a person must pin by hand.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            let _ = writeln!(out, "release {:?}", item.release.rel_path);
            match &item.suggestion {
                None => out.push_str("  no candidates\n"),
                Some(suggestion) => {
                    let _ = writeln!(
                        out,
                        "  suggestion {}:{} kind={} season={} score={}",
                        suggestion.provider,
                        suggestion.provider_id,
                        kind_name(suggestion.kind),
                        number(suggestion.season),
                        score(suggestion.score),
                    );
                }
            }
        }
        let _ = writeln!(
            out,
            "review queue: {} {}",
            self.items.len(),
            plural(self.items.len(), "release", "releases")
        );
        out
    }
}

fn kind_name(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Anime => "anime",
        MediaKind::Movie => "movie",
        MediaKind::Show => "show",
    }
}

fn number(value: Option<i32>) -> String {
    value.map_or_else(|| "-".to_owned(), |number| number.to_string())
}

fn score(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |score| format!("{score:.4}"))
}
