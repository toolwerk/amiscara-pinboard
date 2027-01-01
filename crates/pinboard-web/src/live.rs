//! Live collaboration: who is on a board, where the mice are, who writes a
//! text, and a message for every change. Nothing of it is stored.
//!
//! `GET /api/live?board=<id>` is a stream (server-sent events), and
//! `POST /api/live` tells the place of the mouse or the note being written.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::sse::{Event as Sse, Sse as Stream};
use axum::response::{IntoResponse, Response};
use pinboard_core::error::CoreError;
use pinboard_core::{Event, Principal};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Receiver, Sender, channel};

use crate::{ApiResult, Web, authenticate, blocking, same_origin};

/// Messages one browser may be behind before it has to connect again.
const QUEUE: usize = 256;
/// How often a quiet stream shows a sign of life and checks the access.
const BEAT: Duration = Duration::from_secs(25);
/// Streams one account may hold open.
const PER_ACCOUNT: usize = 40;

#[derive(Clone, Debug)]
enum Message {
    /// To send as it is: name and data
    Say(&'static str, String),
    /// A change: check the access first, it may have been taken away
    Change(String),
    Close,
}

#[derive(Serialize, Clone)]
struct Presence {
    /// Names the browser tab, for everybody
    id: String,
    account: String,
    name: String,
    /// The note whose text this person has open for writing
    writes: Option<i64>,
}

struct Seat {
    presence: Presence,
    board: String,
    tx: Sender<Message>,
}

/// All open streams, by a secret that only the browser tab knows.
#[derive(Clone, Default)]
pub struct Hub(Arc<Mutex<HashMap<String, Seat>>>);

impl Hub {
    fn seats(&self) -> MutexGuard<'_, HashMap<String, Seat>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends to everybody on the board except one. Who cannot follow is cut
    /// off and connects again.
    fn say(seats: &mut HashMap<String, Seat>, board: &str, except: &str, message: &Message) {
        seats.retain(|key, seat| {
            seat.board != board || key == except || !matches!(seat.tx.try_send(message.clone()), Err(TrySendError::Full(_) | TrySendError::Closed(_)))
        });
    }

    fn people(seats: &mut HashMap<String, Seat>, board: &str) {
        // Who is on no board is nobody's neighbour.
        if board.is_empty() {
            return;
        }
        let mut here: Vec<Presence> = seats.values().filter(|s| s.board == board).map(|s| s.presence.clone()).collect();
        here.sort_by(|a, b| a.id.cmp(&b.id));
        Self::say(seats, board, "", &Message::Say("people", json!(here).to_string()));
    }

    fn enter(&self, who: &Principal, board: &str) -> Result<(String, Receiver<Message>), CoreError> {
        let (tx, rx) = channel(QUEUE);
        let key = pinboard_core::util::random_secret()?;
        let id = pinboard_core::util::new_id();
        let mut seats = self.seats();
        if seats.values().filter(|s| s.presence.account == who.id).count() >= PER_ACCOUNT {
            return Err(CoreError::RateLimited);
        }
        let _ = tx.try_send(Message::Say("hello", json!({"key": key, "id": id}).to_string()));
        let presence = Presence { id, account: who.id.clone(), name: who.name.clone(), writes: None };
        seats.insert(key.clone(), Seat { presence, board: board.to_owned(), tx });
        Self::people(&mut seats, board);
        Ok((key, rx))
    }

    fn leave(&self, key: &str) {
        let mut seats = self.seats();
        if let Some(seat) = seats.remove(key) {
            Self::people(&mut seats, &seat.board);
        }
    }

    /// Passes a change on to everybody who sees one of its boards, and tells
    /// those with a new notification to look.
    pub fn changed(&self, event: &Event) {
        let mut seats = self.seats();
        if !event.notify.is_empty() {
            seats.retain(|_, s| !event.notify.contains(&s.presence.account) || s.tx.try_send(Message::Say("notice", "{}".into())).is_ok());
        }
        for board in &event.boards {
            let text = json!({"board": event.board, "note": event.note, "account": event.account, "name": event.name,
                "kind": event.kind, "channel": event.channel, "summary": event.summary});
            Self::say(&mut seats, board, "", &Message::Change(text.to_string()));
        }
    }

    /// Ends all streams, so that the server can stop.
    pub fn close(&self) {
        for (_, seat) in self.seats().drain() {
            let _ = seat.tx.try_send(Message::Close);
        }
    }
}

/// Leaves the board when the browser is gone, however that happens.
struct Guard(Hub, String);
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.leave(&self.1);
    }
}

#[derive(Deserialize)]
pub(crate) struct Where {
    /// Empty on a page without a board: only notifications arrive
    #[serde(default)]
    board: String,
}

async fn may_stay(web: &Web, headers: &HeaderMap, board: &str) -> bool {
    let (core, headers, board) = (web.core.clone(), headers.clone(), board.to_owned());
    blocking(move || {
        let who = authenticate(&core, &headers)?;
        Ok(board.is_empty() || core.may_read(&who, &board))
    })
    .await.unwrap_or(false)
}

pub(crate) async fn stream(State(web): State<Web>, Query(at): Query<Where>, headers: HeaderMap) -> ApiResult {
    let core = web.core.clone();
    let (asked, board) = (headers.clone(), at.board.clone());
    let who = blocking(move || {
        let who = authenticate(&core, &asked)?;
        if board.is_empty() || core.may_read(&who, &board) { Ok(who) } else { Err(CoreError::NotFound("Dieses Board gibt es nicht.".into())) }
    })
    .await?;
    let (key, rx) = web.hub.enter(&who, &at.board)?;
    let guard = Guard(web.hub.clone(), key);
    let state = (rx, guard, web, headers, at.board);
    let messages = futures_util::stream::unfold(state, |(mut rx, guard, web, headers, board)| async move {
        let sse = match tokio::time::timeout(BEAT, rx.recv()).await {
            Ok(Some(Message::Say(name, data))) => Sse::default().event(name).data(data),
            Ok(Some(Message::Change(data))) => {
                if !may_stay(&web, &headers, &board).await {
                    return None;
                }
                Sse::default().event("change").data(data)
            }
            Ok(Some(Message::Close) | None) => return None,
            Err(_) => {
                if !may_stay(&web, &headers, &board).await {
                    return None;
                }
                Sse::default().comment("")
            }
        };
        Some((Ok::<_, Infallible>(sse), (rx, guard, web, headers, board)))
    });
    // nginx would otherwise collect the messages before it passes them on.
    Ok(([(HeaderName::from_static("x-accel-buffering"), "no")], Stream::new(messages)).into_response())
}

/// Shows the browser a field that is there and null apart from a missing one.
fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::<i64>::deserialize(d).map(Some)
}

#[derive(Deserialize)]
pub(crate) struct Signal {
    key: String,
    /// Place of the mouse on the board
    at: Option<(f64, f64)>,
    /// The note being written, null: none any more
    #[serde(default, deserialize_with = "some")]
    writes: Option<Option<i64>>,
}

/// The key from the stream is the proof; the database is not asked.
pub(crate) async fn signal(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let Ok(signal) = serde_json::from_value::<Signal>(body) else { return StatusCode::UNPROCESSABLE_ENTITY.into_response() };
    if !same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut seats = web.hub.seats();
    let Some(seat) = seats.get_mut(&signal.key) else { return StatusCode::GONE.into_response() };
    let (id, board) = (seat.presence.id.clone(), seat.board.clone());
    let writes = signal.writes.filter(|w| *w != seat.presence.writes);
    if let Some(writes) = writes {
        seat.presence.writes = writes;
        Hub::people(&mut seats, &board);
    }
    if board.is_empty() {
        return StatusCode::NO_CONTENT.into_response();
    }
    if let Some((x, y)) = signal.at.filter(|(x, y)| x.is_finite() && y.is_finite()) {
        Hub::say(&mut seats, &board, &signal.key, &Message::Say("mouse", json!({"id": id, "x": x.round(), "y": y.round()}).to_string()));
    }
    StatusCode::NO_CONTENT.into_response()
}
