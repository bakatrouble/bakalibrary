//! The layout stage's failure.

use thiserror::Error;

/// A layout failure.
#[derive(Debug, Error)]
pub enum LayoutError {
    /// An NFO document could not be serialised.
    #[error("cannot write the NFO document: {0}")]
    Xml(#[from] quick_xml::se::SeError),
    /// A provider id does not fit the signed id the rest of the pipeline uses.
    #[error("{0} is too large for a provider id")]
    Id(u64),
}
