//! Passkeys between browser and core. Only with JSON from an own page.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, header};
use axum::response::IntoResponse;
use pinboard_core::error::CoreError;
use pinboard_core::passkey::{Answer, Site};
use serde_json::{Value, json};

use super::{ApiResult, Web, authenticate, blocking, same_origin, session_cookie, text};

/// Shown by the script, if the browser knows passkeys.
pub(super) const BUTTON: &str = r#"<div class="pb-form"><button type="button" class="btn w-full" id="passkey" hidden>[[Mit Passkey anmelden]]</button></div>"#;

/// The site the browser is on, if passkeys work there. Without a public
/// address only on localhost, to try things out.
pub(super) fn site(web: &Web, headers: &HeaderMap) -> Option<Site> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let site = web.site.clone().or_else(|| Site::of(&format!("http://{host}")))?;
    let same = site.origin.split_once("://").is_some_and(|(_, h)| h.eq_ignore_ascii_case(host));
    same.then_some(site)
}

fn here(web: &Web, headers: &HeaderMap) -> Result<Site, CoreError> {
    if !same_origin(headers) {
        return Err(CoreError::Forbidden);
    }
    site(web, headers).ok_or_else(|| CoreError::Invalid("Passkeys gehen nur unter der öffentlichen Adresse des Pinboards und nur mit HTTPS.".into()))
}

fn answer(body: Value) -> Result<Answer, CoreError> {
    serde_json::from_value(body).map_err(|_| CoreError::Invalid("Die Antwort des Browsers ist unvollständig.".into()))
}

pub(super) async fn ask(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    Ok(Json(web.core.passkey_ask(&here(&web, &headers)?)?).into_response())
}

pub(super) async fn login(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    let (site, core) = (here(&web, &headers)?, web.core.clone());
    let secret = blocking(move || core.passkey_login(&site, &answer(body)?)).await?;
    Ok((session_cookie(&web, &secret, pinboard_core::auth::SESSION_SECONDS), Json(json!({"ok": true}))).into_response())
}

pub(super) async fn start(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    let site = here(&web, &headers)?;
    Ok(Json(blocking(move || web.core.passkey_start(&authenticate(&web.core, &headers)?, &site, &text(&body, "password"))).await?).into_response())
}

pub(super) async fn finish(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    let site = here(&web, &headers)?;
    Ok(Json(blocking(move || web.core.passkey_finish(&authenticate(&web.core, &headers)?, &site, &answer(body)?)).await?).into_response())
}
