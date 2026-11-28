//! Own the dirty-release queue, run the pipeline stages and publish domain
//! events.
//!
//! The queue and the daemon's timers land with the watch stage. The linking
//! part lives here because it is a business rule, not a pure stage:
//! [`link::link_library`] runs the scan, parse, sidecar, season and layout
//! stages over every matched release, ranks duplicate claims, and returns the
//! desired entries the sync stage reconciles (PLAN sections 5.4 and 5.7).
//! The stage is offline: it reads the provider payloads the matcher cached and
//! reports a release with missing metadata as skipped.

pub mod link;
