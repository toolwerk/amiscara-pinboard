//! What a read link opens, for people without an account. Everything here
//! only reads, and nothing looks at a cookie: a signed-in person sees with
//! such a link exactly what everybody else sees.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse};
use pinboard_core::error::CoreError;

use super::{ApiResult, Web, assets, blocking, pack, to_save};

pub(super) async fn page(State(web): State<Web>, Path(token): Path<String>) -> ApiResult {
    let open = blocking(move || match web.core.guest_enter(&token) {
        Ok(()) => Ok(true),
        Err(CoreError::NotFound(_)) => Ok(false),
        Err(e) => Err(e),
    })
    .await?;
    Ok(if open {
        Html(assets::page(include_str!("../pages/lesen.html"))).into_response()
    } else {
        (StatusCode::NOT_FOUND, Html(assets::page(include_str!("../pages/lesen-ende.html")))).into_response()
    })
}

pub(super) async fn board(State(web): State<Web>, Path(token): Path<String>, Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> ApiResult {
    let known = q.get("known").and_then(|v| v.parse().ok());
    blocking(move || Ok(pack::json(&headers, &web.core.guest_board(&token, known)?))).await
}

pub(super) async fn note(State(web): State<Web>, Path((token, id)): Path<(String, i64)>) -> ApiResult {
    Ok(Json(blocking(move || web.core.guest_note(&token, id)).await?).into_response())
}

pub(super) async fn image(State(web): State<Web>, Path((token, id)): Path<(String, String)>) -> ApiResult {
    let (mime, bytes) = blocking(move || web.core.guest_image(&token, &id)).await?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=600".into())], bytes).into_response())
}

pub(super) async fn file(State(web): State<Web>, Path((token, id)): Path<(String, String)>) -> ApiResult {
    let (name, bytes) = blocking(move || web.core.guest_file(&token, &id)).await?;
    Ok(to_save(&name, bytes))
}
