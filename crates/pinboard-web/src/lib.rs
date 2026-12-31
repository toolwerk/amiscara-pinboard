//! Web adapter: pages, files and the API.
//!
//! `POST /api/v1/<operation>` takes the arguments as JSON and answers with
//! JSON, for every entry of [`pinboard_core::ops::OPS`]. The browser signs
//! in with a cookie, everything else with `Authorization: Bearer pin_…`.

pub mod assets;

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use pinboard_core::error::CoreError;
use pinboard_core::{Channel, Core, Principal, ops};
use serde_json::{Value, json};

const COOKIE: &str = "pinboard_session";
/// An image of 8 MB as Base64 and a little around it.
const MAX_BODY: usize = 12 * 1024 * 1024;

#[derive(Clone)]
pub struct Web {
    pub core: Arc<Core>,
    /// Behind HTTPS the cookie is only sent encrypted.
    pub secure_cookie: bool,
}

struct ApiError(CoreError);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            CoreError::Unauthenticated => StatusCode::UNAUTHORIZED,
            CoreError::Forbidden => StatusCode::FORBIDDEN,
            CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            CoreError::Conflict(_) => StatusCode::CONFLICT,
            CoreError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            CoreError::Internal(detail) => {
                tracing::error!(detail, "internal error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(json!({"error": {"code": self.0.code(), "message": self.0.text()}}))).into_response()
    }
}

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        Self(e)
    }
}

type ApiResult = Result<Response, ApiError>;

/// SQLite and password hashes work outside of the async threads.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, CoreError> + Send + 'static) -> Result<T, ApiError> {
    tokio::task::spawn_blocking(f).await.map_err(|e| CoreError::Internal(e.to_string()))?.map_err(ApiError)
}

fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('=').map(str::to_owned))
}

/// A page on another site must not act with the cookie of this one.
fn same_origin(headers: &HeaderMap) -> bool {
    let text = |name: HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    let json = text(header::CONTENT_TYPE).is_some_and(|t| t.starts_with("application/json"));
    let origin = match (text(header::ORIGIN), text(header::HOST)) {
        (None, _) => true,
        (Some(o), Some(h)) => o.split_once("://").is_some_and(|(_, host)| host.eq_ignore_ascii_case(h)),
        _ => false,
    };
    json && origin
}

fn authenticate(core: &Core, headers: &HeaderMap) -> Result<Principal, CoreError> {
    if let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        let token = auth.strip_prefix("Bearer ").ok_or(CoreError::Unauthenticated)?;
        let cli = headers.get("x-pinboard-client").is_some_and(|v| v == "cli");
        return core.token(token.trim(), if cli { Channel::Cli } else { Channel::Api });
    }
    core.session(&cookie(headers).ok_or(CoreError::Unauthenticated)?)
}

async fn call(State(web): State<Web>, Path(op): Path<String>, headers: HeaderMap, body: Bytes) -> ApiResult {
    if !headers.contains_key(header::AUTHORIZATION) && !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let out = blocking(move || {
        let who = authenticate(&web.core, &headers)?;
        let args: Value = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).map_err(|e| CoreError::Invalid(format!("Das ist kein gültiges JSON: {e}")))?
        };
        web.core.execute(&who, &op, args)
    })
    .await?;
    Ok(Json(out).into_response())
}

fn text(body: &Value, name: &str) -> String {
    body[name].as_str().unwrap_or_default().to_owned()
}

fn session_cookie(web: &Web, secret: &str, max_age: i64) -> [(HeaderName, String); 1] {
    let secure = if web.secure_cookie { "; Secure" } else { "" };
    [(header::SET_COOKIE, format!("{COOKIE}={secret}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"))]
}

async fn setup(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    let secret = blocking(move || {
        let who = core.setup(&text(&body, "name"), &text(&body, "email"), &text(&body, "password"))?;
        core.open_session(&who.id)
    })
    .await?;
    Ok((session_cookie(&web, &secret, 30 * 24 * 3600), Json(json!({"ok": true}))).into_response())
}

async fn login(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    let secret = blocking(move || core.login(&text(&body, "email"), &text(&body, "password"))).await?;
    Ok((session_cookie(&web, &secret, 30 * 24 * 3600), Json(json!({"ok": true}))).into_response())
}

async fn logout(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    if let Some(secret) = cookie(&headers) {
        blocking(move || core.logout(&secret)).await?;
    }
    Ok((session_cookie(&web, "", 0), Json(json!({"ok": true}))).into_response())
}

async fn me(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    let who = blocking(move || authenticate(&web.core, &headers)).await?;
    Ok(Json(json!({"id": who.id, "name": who.name, "kind": who.kind, "is_admin": who.is_admin})).into_response())
}

async fn image(State(web): State<Web>, Path(id): Path<String>, headers: HeaderMap) -> ApiResult {
    let (mime, bytes) = blocking(move || web.core.image(&authenticate(&web.core, &headers)?, &id)).await?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=86400, immutable".into())], bytes).into_response())
}

async fn health(State(web): State<Web>) -> ApiResult {
    blocking(move || web.core.health()).await?;
    Ok(Json(json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")})).into_response())
}

/// OpenAPI 3.1, made from the table of operations.
async fn openapi() -> Json<Value> {
    let mut paths = serde_json::Map::new();
    for op in ops::OPS {
        let mut schema = (op.schema)();
        if let Some(s) = schema.as_object_mut() {
            s.remove("$schema");
        }
        paths.insert(
            format!("/api/v1/{}", op.name),
            json!({"post": {"operationId": op.name, "description": op.description,
                "requestBody": {"content": {"application/json": {"schema": schema}}},
                "responses": {"200": {"description": "Ergebnis"}, "default": {"description": "Fehler mit error.code und error.message"}}}}),
        );
    }
    Json(json!({"openapi": "3.1.0", "info": {"title": "Amiscara Pinboard", "version": env!("CARGO_PKG_VERSION")},
        "components": {"securitySchemes": {"token": {"type": "http", "scheme": "bearer"}}}, "security": [{"token": []}], "paths": paths}))
}

/// The page for the state of the installation: set up, sign in or work.
async fn app(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    let core = web.core.clone();
    let (empty, signed_in) = blocking(move || Ok((core.needs_setup()?, authenticate(&core, &headers).is_ok()))).await?;
    Ok(match (empty, signed_in) {
        (true, _) => Redirect::to("/einrichten").into_response(),
        (_, false) => Redirect::to("/anmelden").into_response(),
        _ => Html(assets::page(include_str!("../pages/app.html"))).into_response(),
    })
}

async fn access(State(web): State<Web>, request: Request) -> ApiResult {
    let core = web.core.clone();
    let empty = blocking(move || core.needs_setup()).await?;
    let wants_setup = request.uri().path() == "/einrichten";
    Ok(match (empty, wants_setup) {
        (true, false) => Redirect::to("/einrichten").into_response(),
        (false, true) => Redirect::to("/anmelden").into_response(),
        (true, true) => Html(assets::page(include_str!("../pages/einrichten.html"))).into_response(),
        (false, false) => Html(assets::page(include_str!("../pages/anmelden.html"))).into_response(),
    })
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-security-policy", "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "same-origin"),
    ] {
        headers.insert(HeaderName::from_static(name), HeaderValue::from_static(value));
    }
    headers.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    response
}

pub fn router(web: Web) -> Router {
    Router::new()
        .route("/", get(app))
        .route("/board/{id}", get(app))
        .route("/einstellungen/{page}", get(app))
        .route("/faellig", get(app))
        .route("/anmelden", get(access))
        .route("/einrichten", get(access))
        .route("/assets/{*path}", get(assets::serve))
        .route("/bilder/{id}", get(image))
        .route("/healthz", get(health))
        .route("/api/openapi.json", get(openapi))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/v1/{op}", post(call))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(web)
}

/// Applies to every answer of the server, MCP included.
pub fn with_security_headers(router: Router) -> Router {
    router.layer(middleware::from_fn(security_headers))
}
