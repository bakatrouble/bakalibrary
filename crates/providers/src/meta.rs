//! The metadata refresh window every provider client shares.
//!
//! `meta_record.refresh_after` is the next time a provider may be asked for an
//! entry (PLAN section 5.6): one day while the entry is still airing, because
//! episode counts and air dates move, and fourteen days once it has finished.
//! Each client decides what "airing" means for its own payload; the window
//! itself is the same everywhere.

use time::{Duration, OffsetDateTime};

/// How long an airing entry stays fresh.
pub const AIRING_REFRESH: Duration = Duration::days(1);

/// How long a finished entry stays fresh.
pub const FINISHED_REFRESH: Duration = Duration::days(14);

/// When a record fetched at `now` should be fetched again.
#[must_use]
pub fn refresh_after(airing: bool, now: OffsetDateTime) -> OffsetDateTime {
    now + if airing {
        AIRING_REFRESH
    } else {
        FINISHED_REFRESH
    }
}
