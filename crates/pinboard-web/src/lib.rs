//! Web adapter: pages, files and the API.
//!
//! `POST /api/v1/<operation>` takes the arguments as JSON and answers with
//! JSON, for every entry of [`pinboard_core::ops::OPS`]. The browser signs
//! in with a cookie, everything else with `Authorization: Bearer pin_…`.

pub mod assets;
pub mod guest;
pub mod import;
pub mod live;
pub mod oidc;
mod calendar;
mod join;
mod lang;
mod pack;
pub mod share;
pub mod passkey;
pub mod second;

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use pinboard_core::auth::SignIn;
use pinboard_core::error::CoreError;
use pinboard_core::passkey::Site;
use pinboard_core::{Channel, Core, Principal, ops};
use serde_json::{Value, json};

const COOKIE: &str = "pinboard_session";
const OIDC_COOKIE: &str = "pinboard_oidc";
/// An image of 8 MB as Base64 and a little around it.
const MAX_BODY: usize = 12 * 1024 * 1024;

#[derive(Clone)]
pub struct Web {
    pub core: Arc<Core>,
    /// Behind HTTPS the cookie is only sent encrypted.
    pub secure_cookie: bool,
    /// The public address, if passkeys can belong to it
    pub site: Option<Site>,
    /// Sign-in with an outside service, if set up
    pub oidc: Option<Arc<oidc::Oidc>>,
    /// Who is on which board
    pub hub: live::Hub,
    /// What was shared from a phone and waits for a board
    pub drafts: share::Drafts,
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
        (status, Json(json!({"error": {"code": self.0.code(), "message": lang::now().say(&self.0.text())}}))).into_response()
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
    let lang = lang::now();
    tokio::task::spawn_blocking(move || lang::with(lang, f)).await.map_err(|e| CoreError::Internal(e.to_string()))?.map_err(ApiError)
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| p.trim().strip_prefix(name)?.strip_prefix('=').map(str::to_owned))
}

/// A page on another site must not act with the cookie of this one.
fn same_origin(headers: &HeaderMap) -> bool {
    let text = |name: HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    text(header::CONTENT_TYPE).is_some_and(|t| t.starts_with("application/json")) && from_here(headers)
}

fn from_here(headers: &HeaderMap) -> bool {
    let text = |name: HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    match (text(header::ORIGIN), text(header::HOST)) {
        (None, _) => true,
        (Some(o), Some(h)) => o.split_once("://").is_some_and(|(_, host)| host.eq_ignore_ascii_case(h)),
        _ => false,
    }
}

fn authenticate(core: &Core, headers: &HeaderMap) -> Result<Principal, CoreError> {
    if let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        let token = auth.strip_prefix("Bearer ").ok_or(CoreError::Unauthenticated)?;
        let cli = headers.get("x-pinboard-client").is_some_and(|v| v == "cli");
        return core.token(token.trim(), if cli { Channel::Cli } else { Channel::Api });
    }
    let who = core.session(&cookie(headers, COOKIE).ok_or(CoreError::Unauthenticated)?)?;
    // What the page shows is what the person reads right now.
    Ok(Principal { lang: lang::now(), ..who })
}

async fn call(State(web): State<Web>, Path(op): Path<String>, headers: HeaderMap, body: Bytes) -> ApiResult {
    if !headers.contains_key(header::AUTHORIZATION) && !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let lang = lang::now();
    let out = blocking(move || {
        let who = authenticate(&web.core, &headers)?;
        let args: Value = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).map_err(|e| CoreError::Invalid(format!("Das ist kein gültiges JSON: {e}")))?
        };
        let mut out = web.core.execute(&who, &op, args)?;
        lang.answer(&op, &mut out);
        Ok(if op == "board_get" { pack::json(&headers, &out) } else { Json(out).into_response() })
    })
    .await?;
    Ok(out)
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
    let (core, lang) = (web.core.clone(), lang::now());
    let secret = blocking(move || {
        let who = core.setup_in(&text(&body, "name"), &text(&body, "email"), &text(&body, "password"), lang)?;
        // The first sign-in then sets up the second factor.
        if core.policy().second_required { Ok(None) } else { core.open_session(&who.id).map(Some) }
    })
    .await?;
    let Some(secret) = secret else { return Ok(Json(json!({"ok": true})).into_response()) };
    Ok((session_cookie(&web, &secret, 30 * 24 * 3600), Json(json!({"ok": true}))).into_response())
}

async fn login(State(web): State<Web>, headers: HeaderMap, Json(body): Json<Value>) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    let how = blocking(move || core.sign_in(&text(&body, "email"), &text(&body, "password"), body["code"].as_str())).await?;
    Ok(match how {
        SignIn::Open { session, codes } => (session_cookie(&web, &session, pinboard_core::auth::SESSION_SECONDS), Json(json!({"ok": true, "codes": codes}))).into_response(),
        SignIn::Code => Json(json!({"second": "code"})).into_response(),
        SignIn::SetUp(offer) => Json(json!({"second": "setup", "offer": offer})).into_response(),
    })
}

async fn logout(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    if !same_origin(&headers) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    if let Some(secret) = cookie(&headers, COOKIE) {
        blocking(move || core.logout(&secret)).await?;
    }
    Ok((session_cookie(&web, "", 0), Json(json!({"ok": true}))).into_response())
}

async fn me(State(web): State<Web>, headers: HeaderMap) -> ApiResult {
    let passkeys = passkey::site(&web, &headers).is_some();
    let (who, has_password) = blocking(move || {
        let who = authenticate(&web.core, &headers)?;
        let has = web.core.has_password(&who.id)?;
        Ok((who, has))
    })
    .await?;
    Ok(Json(json!({"id": who.id, "name": who.name, "kind": who.kind, "is_admin": who.is_admin, "has_password": has_password, "passkeys": passkeys})).into_response())
}

fn to_save(name: &str, bytes: Vec<u8>) -> Response {
    let to = format!("attachment; filename=\"datei\"; filename*=UTF-8''{}", percent(name));
    ([(header::CONTENT_TYPE, "application/octet-stream".to_owned()), (header::CONTENT_DISPOSITION, to)], bytes).into_response()
}

async fn image(State(web): State<Web>, Path(id): Path<String>, headers: HeaderMap) -> ApiResult {
    let (mime, bytes) = blocking(move || web.core.image(&authenticate(&web.core, &headers)?, &id)).await?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "private, max-age=86400, immutable".into())], bytes).into_response())
}

/// A file, always to save and never to show: it may be a page with scripts.
async fn file(State(web): State<Web>, Path(id): Path<String>, headers: HeaderMap) -> ApiResult {
    let (name, bytes) = blocking(move || web.core.file(&authenticate(&web.core, &headers)?, &id)).await?;
    Ok(to_save(&name, bytes))
}

/// `POST /anhaenge/<note>?name=<name>` with the file as it is. Who asks is
/// checked before the content is read.
async fn attach(State(web): State<Web>, Path(note): Path<String>, Query(q): Query<HashMap<String, String>>, request: Request) -> ApiResult {
    let (parts, body) = request.into_parts();
    let headers = parts.headers;
    // Not a type that a form of another site can send.
    let ours = headers.get(header::CONTENT_TYPE).is_some_and(|t| t == "application/octet-stream");
    if !ours || (!headers.contains_key(header::AUTHORIZATION) && !from_here(&headers)) {
        return Err(CoreError::Forbidden.into());
    }
    let core = web.core.clone();
    let who = blocking(move || authenticate(&core, &headers)).await?;
    let max = pinboard_core::ops::draw::MAX_FILE;
    let bytes = axum::body::to_bytes(body, max).await.map_err(|_| CoreError::Invalid("Die Datei ist größer als 25 MB.".into()))?;
    let out = blocking(move || {
        let note: i64 = note.parse().map_err(|_| CoreError::NotFound("Diesen Zettel gibt es nicht.".into()))?;
        let content = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
        web.core.execute(&who, "file_add", json!({"note": note, "name": q.get("name"), "content_base64": content}))
    })
    .await?;
    Ok(Json(out).into_response())
}

/// Leaves only what every browser understands in a header.
fn percent(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A board with the boards below it and all pictures, as one file.
async fn export(State(web): State<Web>, Path(board): Path<String>, headers: HeaderMap) -> ApiResult {
    let (name, bytes) = blocking(move || {
        let who = authenticate(&web.core, &headers)?;
        let export = web.core.export(&who, &board)?;
        let broken = |e: &dyn std::fmt::Display| CoreError::Internal(format!("export: {e}"));
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (path, bytes) in export.files {
            zip.start_file(path, zip::write::SimpleFileOptions::default()).map_err(|e| broken(&e))?;
            std::io::Write::write_all(&mut zip, &bytes).map_err(|e| broken(&e))?;
        }
        Ok((export.name, zip.finish().map_err(|e| broken(&e))?.into_inner()))
    })
    .await?;
    let file = format!("attachment; filename=\"board.zip\"; filename*=UTF-8''{}.zip", percent(&name));
    Ok(([(header::CONTENT_TYPE, "application/zip".to_owned()), (header::CONTENT_DISPOSITION, file)], bytes).into_response())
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
    let (empty, signed_in) = blocking(move || {
        let who = authenticate(&core, &headers).ok().filter(|w| w.channel == Channel::Web);
        // Mails then come in the language of the page.
        if let Some(who) = &who {
            core.speaks(who)?;
        }
        Ok((core.needs_setup()?, who.is_some()))
    })
    .await?;
    Ok(match (empty, signed_in) {
        (true, _) => Redirect::to("/einrichten").into_response(),
        (_, false) => Redirect::to("/anmelden").into_response(),
        _ => Html(assets::page(include_str!("../pages/app.html"))).into_response(),
    })
}

async fn access(State(web): State<Web>, request: Request) -> ApiResult {
    let passkeys = passkey::site(&web, request.headers()).is_some();
    let core = web.core.clone();
    let empty = blocking(move || core.needs_setup()).await?;
    let wants_setup = request.uri().path() == "/einrichten";
    Ok(match (empty, wants_setup) {
        (true, false) => Redirect::to("/einrichten").into_response(),
        (false, true) => Redirect::to("/anmelden").into_response(),
        (true, true) => Html(assets::page(include_str!("../pages/einrichten.html"))).into_response(),
        (false, false) => {
            let button = web.oidc.as_ref().map_or(String::new(), |o| {
                format!(r#"<div class="pb-form"><a class="btn w-full" href="/oidc/start">{}</a></div>"#, escape(&lang::now().say(&format!("Mit {} anmelden", o.name()))))
            });
            Html(assets::page(&include_str!("../pages/anmelden.html").replace("<!--oidc-->", &button).replace("<!--passkey-->", if passkeys { passkey::BUTTON } else { "" }))).into_response()
        }
    })
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace(['{', '}'], "")
}

/// Holds state, nonce and verifier while the person is at the service.
fn oidc_cookie(web: &Web, value: &str, max_age: i64) -> String {
    let secure = if web.secure_cookie { "; Secure" } else { "" };
    format!("{OIDC_COOKIE}={value}; Path=/oidc; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}")
}

/// Back to the sign-in page, which knows the text for each reason.
fn refused(web: &Web, failure: oidc::Failure) -> Response {
    let reason = match failure {
        oidc::Failure::Aborted => "abgebrochen",
        oidc::Failure::NoRole => "rolle",
        oidc::Failure::Service(detail) => {
            tracing::warn!(detail, "sign-in service failed");
            "dienst"
        }
        oidc::Failure::Core(CoreError::Conflict(_)) => "adresse",
        oidc::Failure::Core(CoreError::Forbidden) => "gesperrt",
        oidc::Failure::Core(e) => {
            tracing::error!(detail = %e, "sign-in failed");
            "dienst"
        }
    };
    ([(header::SET_COOKIE, oidc_cookie(web, "", 0))], Redirect::to(&format!("/anmelden?fehler={reason}"))).into_response()
}

async fn oidc_start(State(web): State<Web>) -> ApiResult {
    let Some(service) = web.oidc.clone() else { return Err(CoreError::NotFound("Diese Anmeldung ist nicht eingerichtet.".into()).into()) };
    let core = web.core.clone();
    // The first account belongs to the person who sets up the server.
    if blocking(move || core.needs_setup()).await? {
        return Ok(Redirect::to("/einrichten").into_response());
    }
    Ok(match blocking(move || Ok(service.start())).await? {
        Ok(s) => ([(header::SET_COOKIE, oidc_cookie(&web, &s.cookie, 600))], Redirect::to(&s.location)).into_response(),
        Err(e) => refused(&web, e),
    })
}

async fn oidc_callback(State(web): State<Web>, Query(q): Query<HashMap<String, String>>, headers: HeaderMap) -> ApiResult {
    let Some(service) = web.oidc.clone() else { return Err(CoreError::NotFound("Diese Anmeldung ist nicht eingerichtet.".into()).into()) };
    let core = web.core.clone();
    let kept = cookie(&headers, OIDC_COOKIE).unwrap_or_default();
    let lang = lang::now();
    let done = blocking(move || {
        let part = |name: &str| q.get(name).cloned().unwrap_or_default();
        Ok(service.finish(&kept, &part("state"), &part("code")).and_then(|person| core.login_external_in(&person, lang).map_err(oidc::Failure::Core)))
    })
    .await?;
    Ok(match done {
        Ok(secret) => {
            let mut response = (session_cookie(&web, &secret, pinboard_core::auth::EXTERNAL_SESSION_SECONDS), Redirect::to("/")).into_response();
            if let Ok(clear) = HeaderValue::from_str(&oidc_cookie(&web, "", 0)) {
                response.headers_mut().append(header::SET_COOKIE, clear);
            }
            response
        }
        Err(e) => refused(&web, e),
    })
}

async fn security_headers(request: Request, next: Next) -> Response {
    // The address of a read link is its key: it stays out of search
    // engines and of the address other pages get to see.
    let guest = ["/lesen/", "/mitmachen/", "/kalender/"].iter().any(|p| request.uri().path().starts_with(p));
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-security-policy", "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; manifest-src 'self'"),
        ("x-content-type-options", "nosniff"),
    ] {
        headers.insert(HeaderName::from_static(name), HeaderValue::from_static(value));
    }
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static(if guest { "no-referrer" } else { "same-origin" }));
    if guest {
        headers.insert(HeaderName::from_static("x-robots-tag"), HeaderValue::from_static("noindex, nofollow, noarchive"));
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
        .route("/meine", get(app))
        .route("/kalender", get(app))
        .route("/rueckblick", get(app))
        .route("/mitmachen/{token}", get(join::page))
        .route("/mitmachen/{token}/daten", get(join::show))
        .route("/mitmachen/{token}/beitrag", post(join::give).layer(DefaultBodyLimit::max(16 * 1024)))
        .route("/mitmachen/{token}/aushang", get(join::sheet))
        .route("/teilen", get(app).post(share::take).layer(DefaultBodyLimit::max(share::MAX_SHARED)))
        .route("/api/share/{id}", get(share::show))
        .route("/api/share/{id}/{n}", get(share::file))
        .route("/kalender/{file}", get(calendar::feed))
        .route("/export/{board}", get(export))
        .route("/import", post(import::import))
        .route("/anmelden", get(access))
        .route("/einrichten", get(access))
        .route("/oidc/start", get(oidc_start))
        .route("/oidc/callback", get(oidc_callback))
        .route("/assets/{*path}", get(assets::serve))
        .route("/bilder/{id}", get(image))
        .route("/anhaenge/{id}", get(file).post(attach))
        .route("/lesen/{token}", get(guest::page))
        .route("/lesen/{token}/board", get(guest::board))
        .route("/lesen/{token}/zettel/{id}", get(guest::note))
        .route("/lesen/{token}/bilder/{id}", get(guest::image))
        .route("/lesen/{token}/anhaenge/{id}", get(guest::file))
        .route("/healthz", get(health))
        .route("/api/openapi.json", get(openapi))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/passkey/login/start", post(passkey::ask))
        .route("/api/passkey/login", post(passkey::login))
        .route("/api/passkey/create/start", post(passkey::start))
        .route("/api/passkey/create", post(passkey::finish))
        .route("/api/second/start", post(second::start))
        .route("/api/second/finish", post(second::finish))
        .route("/api/second/codes", post(second::renew))
        .route("/api/second/off", post(second::off))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/live", get(live::stream).post(live::signal))
        .route("/api/v1/{op}", post(call))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn(lang::choose))
        .with_state(web)
}

/// Applies to every answer of the server, MCP included.
pub fn with_security_headers(router: Router) -> Router {
    router.layer(middleware::from_fn(security_headers))
}
