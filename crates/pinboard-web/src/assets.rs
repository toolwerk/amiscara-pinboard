//! Files in the binary. Nothing is loaded from foreign hosts.

use axum::extract::{Path, RawQuery};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::pack;

pub struct Asset {
    pub path: &'static str,
    pub sha256: &'static str,
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

pub fn find(path: &str) -> Option<&'static Asset> {
    ASSETS.iter().find(|a| a.path == path)
}

/// Replaces `{{name}}` in a page with the versioned address of the file.
pub fn page(html: &str) -> String {
    let mut out = crate::lang::page(html, crate::lang::now()).replace("{{version}}", env!("CARGO_PKG_VERSION"));
    while let Some(start) = out.find("{{") {
        let Some(len) = out[start..].find("}}") else { break };
        let name = out[start + 2..start + len].to_owned();
        let url = find(&name).map_or(format!("/assets/{name}"), |a| format!("/assets/{name}?v={}", &a.sha256[..12]));
        out.replace_range(start..start + len + 2, &url);
    }
    out
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, e)| e) {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webmanifest") => "application/manifest+json",
        Some("json") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// `GET /assets/{*path}`. With `?v=` for ever, without it (the modules import
/// each other by plain name) the browser asks each time and gets a 304.
pub async fn serve(Path(path): Path<String>, RawQuery(query): RawQuery, headers: HeaderMap) -> Response {
    let Some(asset) = find(&path) else { return StatusCode::NOT_FOUND.into_response() };
    let etag = format!("\"{}\"", asset.sha256);
    let cache = if query.is_some_and(|q| q.starts_with("v=")) { "public, max-age=31536000, immutable" } else { "no-cache" };
    let head = [(header::ETAG, etag.clone()), (header::CACHE_CONTROL, cache.into()), (header::CONTENT_TYPE, content_type(&path).to_owned())];
    if headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains(&etag)) {
        return (StatusCode::NOT_MODIFIED, head).into_response();
    }
    // Fonts and pictures are packed already.
    let text = matches!(path.rsplit_once('.').map(|(_, e)| e), Some("css" | "js" | "svg"));
    (head, pack::answer(text && pack::takes_gzip(&headers), content_type(&path), asset.bytes)).into_response()
}
