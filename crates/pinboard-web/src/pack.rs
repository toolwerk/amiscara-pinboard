//! Packs large answers for browsers that take gzip: boards and the files of
//! the surface. Nothing else, because the size of a packed answer can tell
//! something about secrets in it.

use std::io::Write as _;

use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use flate2::Compression;
use flate2::write::GzEncoder;

/// Less than this fits into one packet anyway.
const MIN: usize = 1400;

pub(crate) fn takes_gzip(headers: &HeaderMap) -> bool {
    headers.get_all(header::ACCEPT_ENCODING).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(',')).any(|part| {
        let mut words = part.split(';').map(str::trim);
        words.next().is_some_and(|name| name.eq_ignore_ascii_case("gzip")) && !words.any(|w| matches!(w.replace(' ', "").as_str(), "q=0" | "q=0.0" | "q=0.00" | "q=0.000"))
    })
}

fn gzip(bytes: &[u8]) -> Option<Vec<u8>> {
    // The fastest level: it already leaves about a tenth.
    let mut out = GzEncoder::new(Vec::with_capacity(bytes.len() / 6), Compression::fast());
    out.write_all(bytes).ok()?;
    out.finish().ok()
}

/// An answer whose body may be packed.
pub(crate) fn answer(gzipped: bool, kind: &'static str, bytes: &[u8]) -> Response {
    let packed = (gzipped && bytes.len() >= MIN).then(|| gzip(bytes)).flatten();
    let encoded = packed.is_some();
    let mut r = packed.unwrap_or_else(|| bytes.to_vec()).into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    r.headers_mut().insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    if encoded {
        r.headers_mut().insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    }
    r
}

/// A board as JSON.
pub(crate) fn json(headers: &HeaderMap, value: &serde_json::Value) -> Response {
    answer(takes_gzip(headers), "application/json", value.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_takes_gzip() {
        let with = |v: &'static str| takes_gzip(&HeaderMap::from_iter([(header::ACCEPT_ENCODING, HeaderValue::from_static(v))]));
        assert!(with("gzip, deflate, br") && with("br;q=1.0, GZIP;q=0.8"));
        assert!(!with("br") && !with("gzip;q=0") && !with("") && !takes_gzip(&HeaderMap::new()));
    }
}
