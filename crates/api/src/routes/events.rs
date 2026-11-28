//! `/api/events`: the live Server-Sent Events stream.
//!
//! The engine writes every event to the store and then broadcasts it, so a
//! live subscriber and a page reload see the same history. A subscriber that
//! falls behind the broadcast buffer gets a `lag` event and reloads the
//! Activity history; the stream itself stays open.

use std::convert::Infallible;

use axum::Router;
use axum::extract::State;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use axum::routing::get;
use bakalibrary_engine::Event;
use futures_util::stream::{Stream, unfold};
use tokio::sync::broadcast::error::RecvError;

use crate::error::ApiError;
use crate::state::ApiState;
use crate::views;

/// Mount the event stream.
pub fn router() -> Router<ApiState> {
    Router::new().route("/events", get(events))
}

/// Stream engine events as Server-Sent Events.
///
/// Each frame's `event` is the dotted kind, its `id` is the store row id and
/// its data is the [`EventView`](crate::wire::EventView) JSON. A `lag` frame
/// says how many events a slow client missed; the client reloads the activity
/// history in response. The stream has no end while the process runs.
/// @route GET /api/events
/// @tag Activity
/// @scope http
/// @return 200: String text/event-stream "The live event stream"
async fn events(
    State(state): State<ApiState>,
) -> Result<Sse<impl Stream<Item = Result<SseEvent, Infallible>>>, ApiError> {
    let receiver = state.engine.events().subscribe();
    Ok(Sse::new(event_stream(receiver)).keep_alive(KeepAlive::default()))
}

/// Map a broadcast receiver to SSE frames.
///
/// The lag and close cases are handled inline, so the returned stream is
/// `Infallible` and axum needs no error type.
pub fn event_stream(
    receiver: tokio::sync::broadcast::Receiver<Event>,
) -> impl Stream<Item = Result<SseEvent, Infallible>> {
    unfold(receiver, |mut receiver| async move {
        match receiver.recv().await {
            Ok(event) => Some((Ok(frame(&event)), receiver)),
            Err(RecvError::Lagged(missed)) => {
                let frame = SseEvent::default().event("lag").data(missed.to_string());
                Some((Ok(frame), receiver))
            }
            Err(RecvError::Closed) => None,
        }
    })
}

/// One SSE frame from one event.
fn frame(event: &Event) -> SseEvent {
    let (id, kind, data) = frame_data(event);
    SseEvent::default().id(id).event(kind).data(data)
}

/// The `id`, `event` and `data` fields of one event's SSE frame.
///
/// This is the contract the browser sees: the dotted kind as the event name,
/// the store row id as the message id, and the [`EventView`] JSON as the data.
#[must_use]
pub fn frame_data(event: &Event) -> (String, String, String) {
    let value = views::event(&event_record(event));
    let data = serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned());
    (event.id.to_string(), event.kind.as_str().to_owned(), data)
}

/// The stored shape of an engine event, for the shared view mapper.
fn event_record(event: &Event) -> bakalibrary_store::records::EventRecord {
    bakalibrary_store::records::EventRecord {
        id: event.id,
        at: event.at,
        kind: event.kind.as_str().to_owned(),
        release_id: event.release_id,
        payload: event.payload.clone(),
    }
}
