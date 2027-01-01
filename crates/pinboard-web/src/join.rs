//! Pages for people without an account who leave something for a board.
//! Like the read links: no cookie is looked at, the address is all.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse};
use pinboard_core::error::CoreError;
use pinboard_core::second::picture;
use serde::Deserialize;
use serde_json::json;

use super::{ApiResult, Web, assets, blocking};

async fn open(web: Web, token: String, html: &'static str) -> ApiResult {
    let found = blocking(move || match web.core.entry_call(&token) {
        Ok(_) => Ok(true),
        Err(CoreError::NotFound(_)) => Ok(false),
        Err(e) => Err(e),
    })
    .await?;
    Ok(if found { Html(assets::page(html)).into_response() } else { (StatusCode::NOT_FOUND, Html(assets::page(include_str!("../pages/lesen-ende.html")))).into_response() })
}

pub(super) async fn page(State(web): State<Web>, Path(token): Path<String>) -> ApiResult {
    open(web, token, include_str!("../pages/mitmachen.html")).await
}

/// A sheet for the wall or the projector.
pub(super) async fn sheet(State(web): State<Web>, Path(token): Path<String>) -> ApiResult {
    open(web, token, include_str!("../pages/aushang.html")).await
}

/// What both pages show. The picture holds the address people are to open:
/// the public one, or else the one this was asked with.
pub(super) async fn show(State(web): State<Web>, Path(token): Path<String>, headers: HeaderMap) -> ApiResult {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default().to_owned();
    let out = blocking(move || {
        let call = web.core.entry_call(&token)?;
        let home = Some(web.core.policy().public_url).filter(|u| !u.is_empty()).unwrap_or_else(|| format!("http://{host}"));
        let address = format!("{}/mitmachen/{token}", home.trim_end_matches('/'));
        Ok(json!({"title": call.title, "intro": call.intro, "ask_name": call.ask_name, "board": call.show_board.then(|| format!("/lesen/{token}")), "address": address, "picture": picture(&address)?}))
    })
    .await?;
    Ok(Json(out).into_response())
}

#[derive(Deserialize)]
pub(super) struct Given {
    text: String,
    #[serde(default)]
    name: String,
    /// A field nobody sees. Whoever fills it in is a machine.
    #[serde(default)]
    website: String,
}

pub(super) async fn give(State(web): State<Web>, Path(token): Path<String>, Json(g): Json<Given>) -> ApiResult {
    if g.website.is_empty() {
        blocking(move || web.core.entry_add(&token, &g.text, &g.name)).await?;
    }
    Ok(Json(json!({"ok": true})).into_response())
}
