use axum::http::StatusCode;
use server::GIT_HASH;
use server::auth::Allowing;

use crate::support::{Server, get, signed_in_with_code};

const PLAUSIBLE: &str =
    r#"<script async src="https://plausible.io/js/pa-44SpBrQMn7fLhyc-Qs-xM.js"></script>"#;
const ABOUT: &str = r#"<a href="https://geo.houseofmoran.io/posts/2026-11-21/">About</a>"#;

#[tokio::test]
async fn every_page_reports_to_plausible_links_about_and_shows_its_version() {
    let server = Server::hosted(Allowing::ByAdmin);
    let (_, cookie) = signed_in_with_code(&server).await;
    let version = format!(r#"<span id="version">1.0.0-alpha.3 ({GIT_HASH})</span>"#);

    for path in ["/", "/live/", "/kiosk/", "/signin/", "/record/"] {
        let reply = get(&server.app, path, Some(&cookie)).await;
        let page = String::from_utf8(reply.body.to_vec()).expect("a page in UTF-8");

        assert_eq!(reply.status, StatusCode::OK, "{path}");
        assert!(page.contains(PLAUSIBLE), "{path}");
        assert!(page.contains(ABOUT), "{path}");
        assert!(page.contains(&version), "{path}");
    }
}
