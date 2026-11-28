//! HTTP transport and schema only: REST routes over the engine and store,
//! the Server-Sent Events stream, the activity history and the image proxy.
//!
//! The crate holds no engine logic. A route validates its request, calls one
//! engine action (which writes the store and publishes the event) or reads
//! the store, and maps the result to a [`wire`] type. The forward-auth user
//! header is passed to the engine actions so the activity log records who did
//! them; it never authorizes anything.
//!
//! * [`app::router`] builds the `/api` nest.
//! * [`state::ApiState`] is what a handler reads.
//! * [`images::ImageFetch`] is the seam the binary implements with the shared
//!   HTTP client.
//! * [`wire`] holds the JSON contract; `oas-forge` reads its annotations into
//!   the committed OpenAPI document.

pub mod app;
pub mod error;
pub mod images;
pub mod routes;
pub mod state;
mod views;
pub mod wire;

pub use app::router;
pub use error::{ApiError, ProblemBody};
pub use images::{FetchedImage, ImageFetch};
pub use state::{ApiState, DEFAULT_ACTOR_HEADER, parse_actor_header};
