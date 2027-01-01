//! `POST /import` with an export as it is: the ZIP of this or another
//! Pinboard, or a JSON file from Trello or Nextcloud Deck.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use axum::Json;
use axum::extract::{Query, Request, State};
use axum::http::header;
use axum::response::IntoResponse;
use pinboard_core::error::CoreError;
use pinboard_core::ops::take::Files;

use super::{ApiResult, Web, authenticate, blocking, from_here};

const MAX_UPLOAD: usize = 200 * 1024 * 1024;
/// What a ZIP may become: it can hold far more than its size tells.
const MAX_UNPACKED: u64 = 500 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

fn unpack(bytes: &[u8]) -> Result<Files, CoreError> {
    let bad = || CoreError::Invalid("Die ZIP-Datei lässt sich nicht lesen.".into());
    let large = || CoreError::Invalid("Ausgepackt ist die Datei größer als 500 MB.".into());
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad())?;
    if zip.len() > MAX_ENTRIES {
        return Err(large());
    }
    let (mut files, mut left) = (Files::new(), MAX_UNPACKED);
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|_| bad())?;
        // The names are only looked up and never become files here.
        let name = entry.name().to_owned();
        if entry.is_dir() || !(name.ends_with(".json") || name.starts_with("bilder/") || name.starts_with("anhaenge/")) {
            continue;
        }
        // What the entry says about its size is not to be trusted.
        let mut content = Vec::new();
        let n = entry.take(left + 1).read_to_end(&mut content).map_err(|_| bad())?;
        left = left.checked_sub(n as u64).ok_or_else(large)?;
        files.insert(name, content);
    }
    Ok(files)
}

pub(super) async fn import(State(web): State<Web>, Query(q): Query<HashMap<String, String>>, request: Request) -> ApiResult {
    let (parts, body) = request.into_parts();
    let headers = parts.headers;
    let ours = headers.get(header::CONTENT_TYPE).is_some_and(|t| t == "application/octet-stream");
    if !ours || (!headers.contains_key(header::AUTHORIZATION) && !from_here(&headers)) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    let who = blocking(move || authenticate(&core, &headers)).await?;
    let bytes = axum::body::to_bytes(body, MAX_UPLOAD).await.map_err(|_| CoreError::Invalid("Die Datei ist größer als 200 MB.".into()))?;
    let out = blocking(move || {
        let files = if bytes.starts_with(b"PK") { unpack(&bytes)? } else { Files::from([("board.json".to_owned(), bytes.to_vec())]) };
        let offset = q.get("utc_offset").and_then(|o| o.parse().ok()).unwrap_or_default();
        web.core.import(&who, files, q.get("parent").map(String::as_str).filter(|p| !p.is_empty()), offset)
    })
    .await?;
    Ok(Json(out).into_response())
}
