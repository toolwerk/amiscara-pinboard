//! „Teilen“ on a phone: the installed app gets a page, a text or photos
//! from another app. They wait here for a few minutes, until the person has
//! chosen a board. Nothing is written before that.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Redirect, Response};
use pinboard_core::error::CoreError;
use serde_json::json;

use crate::{ApiResult, Web, authenticate, blocking, to_save};

const WAIT: Duration = Duration::from_secs(15 * 60);
const MAX_FILES: usize = 10;
/// What one call may bring.
pub(super) const MAX_SHARED: usize = 30 * 1024 * 1024;
/// Of one person, and of all together.
const MAX_OWN: usize = 3;
const MAX_ALL: usize = 200 * 1024 * 1024;

struct Draft {
    account: String,
    title: String,
    text: String,
    url: String,
    files: Vec<(String, axum::body::Bytes)>,
    at: Instant,
}

#[derive(Clone, Default)]
pub struct Drafts(Arc<Mutex<HashMap<String, Draft>>>);

impl Drafts {
    fn all(&self) -> MutexGuard<'_, HashMap<String, Draft>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, d| d.at.elapsed() < WAIT);
        all
    }

    fn keep(&self, draft: Draft) -> Result<String, CoreError> {
        let id = pinboard_core::util::random_secret()?;
        let mut all = self.all();
        while all.values().filter(|d| d.account == draft.account).count() >= MAX_OWN {
            let Some(old) = all.iter().filter(|(_, d)| d.account == draft.account).min_by_key(|(_, d)| d.at).map(|(id, _)| id.clone()) else { break };
            all.remove(&old);
        }
        let size = |d: &Draft| d.files.iter().map(|f| f.1.len()).sum::<usize>();
        if all.values().map(size).sum::<usize>() + size(&draft) > MAX_ALL {
            return Err(CoreError::RateLimited);
        }
        all.insert(id.clone(), draft);
        Ok(id)
    }
}

fn gone() -> CoreError {
    CoreError::NotFound("Das Geteilte ist nicht mehr da. Teile es bitte noch einmal.".into())
}

/// `POST /teilen`, sent by the phone itself. Another page cannot send it in
/// somebody's name: its request comes without the cookie, and even with it
/// there would only be a draft nobody looks at.
pub(super) async fn take(State(web): State<Web>, headers: HeaderMap, mut form: Multipart) -> Response {
    let core = web.core.clone();
    let Ok(who) = blocking(move || authenticate(&core, &headers)).await else { return Redirect::to("/anmelden").into_response() };
    let mut d = Draft { account: who.id, title: String::new(), text: String::new(), url: String::new(), files: Vec::new(), at: Instant::now() };
    let full = || Redirect::to("/teilen?entwurf=voll").into_response();
    loop {
        let field = match form.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(_) => return full(),
        };
        let name = field.name().unwrap_or_default().to_owned();
        if let Some(file) = field.file_name().map(str::to_owned) {
            let Ok(bytes) = field.bytes().await else { return full() };
            if !bytes.is_empty() && d.files.len() < MAX_FILES {
                d.files.push((if file.is_empty() { "Foto".into() } else { file }, bytes));
            }
            continue;
        }
        let text: String = field.text().await.unwrap_or_default().chars().take(50_000).collect();
        match name.as_str() {
            "title" => d.title = text,
            "text" => d.text = text,
            "url" => d.url = text,
            _ => {}
        }
    }
    match web.drafts.keep(d) {
        Ok(id) => Redirect::to(&format!("/teilen?entwurf={id}")).into_response(),
        Err(_) => full(),
    }
}

pub(super) async fn show(State(web): State<Web>, headers: HeaderMap, Path(id): Path<String>) -> ApiResult {
    let core = web.core.clone();
    let who = blocking(move || authenticate(&core, &headers)).await?;
    let all = web.drafts.all();
    let d = all.get(&id).filter(|d| d.account == who.id).ok_or_else(gone)?;
    Ok(Json(json!({"title": d.title, "text": d.text, "url": d.url, "files": d.files.iter().map(|(name, b)| json!({"name": name, "size": b.len()})).collect::<Vec<_>>()})).into_response())
}

/// One of the files, only to save: the page reads it and hands it on.
pub(super) async fn file(State(web): State<Web>, headers: HeaderMap, Path((id, n)): Path<(String, usize)>) -> ApiResult {
    let core = web.core.clone();
    let who = blocking(move || authenticate(&core, &headers)).await?;
    let (name, bytes) = web.drafts.all().get(&id).filter(|d| d.account == who.id).and_then(|d| d.files.get(n).cloned()).ok_or_else(gone)?;
    let mut r = to_save(&name, bytes.to_vec());
    r.headers_mut().insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    Ok(r)
}
