//! The server as one router: pages, API and MCP.

pub mod cli;

use std::sync::Arc;

use axum::Router;
use pinboard_core::Core;
use pinboard_core::passkey::Site;
use pinboard_web::live::Hub;
use pinboard_web::oidc::Oidc;

pub fn router(core: Arc<Core>, public_url: &str, oidc: Option<Arc<Oidc>>, hub: Hub) -> Router {
    let tell = hub.clone();
    core.watch(move |event| tell.changed(event));
    let web = pinboard_web::router(pinboard_web::Web { core: core.clone(), drafts: pinboard_web::share::Drafts::default(), secure_cookie: public_url.starts_with("https://"), site: Site::of(public_url), oidc, hub });
    pinboard_web::with_security_headers(web.merge(pinboard_mcp::router(core)))
}
