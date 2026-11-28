//! One release waiting for a review decision (`release.state = review`), with
//! the matcher's suggestion when the search found anything.

use super::match_record::MatchRecord;
use super::release::ReleaseRecord;

/// A release in the review queue.
///
/// `suggestion` is the top-scored candidate the matcher kept in `match`
/// (`method = review`). It is `None` when the provider search returned no
/// candidates at all; the release is still in the queue, because a person may
/// pin a ref by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewItem {
    /// The release needing a decision.
    pub release: ReleaseRecord,
    /// The matcher's best candidate, if there was one.
    pub suggestion: Option<MatchRecord>,
}
