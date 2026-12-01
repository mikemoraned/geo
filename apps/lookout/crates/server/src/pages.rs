use askama::Template;
use askama_web::WebTemplate;
use axum::Router;
use axum::routing::get;

#[derive(Template, WebTemplate)]
#[template(path = "index.html")]
struct Index;

#[derive(Template, WebTemplate)]
#[template(path = "live.html")]
struct Live;

#[derive(Template, WebTemplate)]
#[template(path = "kiosk.html")]
struct Kiosk;

#[derive(Template, WebTemplate)]
#[template(path = "signin.html")]
struct Signin;

#[derive(Template, WebTemplate)]
#[template(path = "record.html")]
struct Record;

pub fn open<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route("/", get(async || Index))
        .route("/live/", get(async || Live))
        .route("/kiosk/", get(async || Kiosk))
        .route("/signin/", get(async || Signin))
}

pub fn record<S: Clone + Send + Sync + 'static>(path: &str) -> Router<S> {
    Router::new()
        .route(path, get(async || Record))
        .route(&format!("{path}/"), get(async || Record))
}
