//! Setting up the second factor, only in the browser and with the password.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::IntoResponse;
use pinboard_core::error::CoreError;
use pinboard_core::{Core, Principal};
use serde_json::Value;

use super::{ApiResult, Web, authenticate, blocking, same_origin, text};

async fn with(web: Web, headers: HeaderMap, body: Value, run: fn(&Core, &Principal, &Value) -> Result<Value, CoreError>) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    Ok(Json(blocking(move || run(&web.core, &authenticate(&web.core, &headers)?, &body)).await?).into_response())
}

pub(super) async fn start(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    with(web, headers, body, |core, who, b| core.second_start(who, &text(b, "password"))).await
}

pub(super) async fn finish(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    with(web, headers, body, |core, who, b| core.second_finish(who, &text(b, "code"))).await
}

pub(super) async fn renew(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    with(web, headers, body, |core, who, b| core.second_renew(who, &text(b, "password"))).await
}

pub(super) async fn off(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    with(web, headers, body, |core, who, b| core.second_off(who, &text(b, "password"), &text(b, "code"))).await
}
