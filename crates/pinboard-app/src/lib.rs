//! The server as one router: pages, API and MCP.

pub mod cli;

use std::sync::Arc;

use axum::Router;
use pinboard_core::Core;

pub fn router(core: Arc<Core>, secure_cookie: bool) -> Router {
    let web = pinboard_web::router(pinboard_web::Web { core: core.clone(), secure_cookie });
    pinboard_web::with_security_headers(web.merge(pinboard_mcp::router(core)))
}
