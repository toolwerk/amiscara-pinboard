//! The server as one router: pages, API and MCP.

pub mod cli;

use std::sync::Arc;

use axum::Router;
use pinboard_core::Core;
use pinboard_web::live::Hub;
use pinboard_web::oidc::Oidc;

pub fn router(core: Arc<Core>, secure_cookie: bool, oidc: Option<Arc<Oidc>>, hub: Hub) -> Router {
    let tell = hub.clone();
    core.watch(move |event| tell.changed(event));
    let web = pinboard_web::router(pinboard_web::Web { core: core.clone(), secure_cookie, oidc, hub });
    pinboard_web::with_security_headers(web.merge(pinboard_mcp::router(core)))
}
