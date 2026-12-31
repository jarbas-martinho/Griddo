//! The service of Griddo over HTTP, for a browser to use what the window of the app would.
//!
//! It only knows made-up iPhones and contacts, and forgets everything when it stops. The interface sends the
//! same requests that it sends to the window, so it can be developed and tested without an
//! iPhone, without Tauri and on any system.
//!
//! Each name in `/api/{desk}/` is a computer apart, with its own iPhones, contacts, draft and settings,
//! so that tests can run at the same time.

mod desk;

use std::{convert::Infallible, io, net::IpAddr, path::PathBuf, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::{self, DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header, uri::Authority},
    middleware::{self, Next},
    response::{IntoResponse, Response, Sse, sse},
    routing::{get, post},
};
use griddo_service::Request;
use serde::Deserialize;
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::desk::{AccountHappening, Desk, Desks, Happening};

/// Pictures of the usage of the apps travel inside the requests.
const LARGEST_REQUEST: usize = 64 * 1024 * 1024;

/// The configuration of the window, which says what the page may do.
const WINDOW: &str = include_str!("../../../apps/desktop/src-tauri/tauri.conf.json");

/// How the server works.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// How long each answer of an iPhone takes.
    pub delay: Duration,
    /// Folder with the interface already built.
    pub site: Option<PathBuf>,
}

/// The whole server.
pub fn router(options: &Options) -> io::Result<Router> {
    let api = Router::new()
        .route("/api/{desk}/call", post(call))
        .route("/api/{desk}/events", get(events))
        .route("/api/{desk}/iphones/{number}", post(happen))
        .route("/api/{desk}/contacts", post(happen_to_contacts))
        .route("/api/{desk}/export-folder", post(choose_export_folder))
        .layer(DefaultBodyLimit::max(LARGEST_REQUEST))
        .with_state(Arc::new(Desks::new(options.delay)?));
    let server = match &options.site {
        Some(site) => {
            let header = header::CONTENT_SECURITY_POLICY;
            let policy = SetResponseHeaderLayer::overriding(header, policy()?);
            let site = Router::new().fallback_service(ServeDir::new(site));
            api.merge(site.layer(policy))
        }
        None => api,
    };
    Ok(server.layer(middleware::from_fn(only_by_address)))
}

/// Refuses every name but `localhost`. A page of someone else can make its own name lead to this
/// computer, and the browser would then take this server for a part of that page.
async fn only_by_address(headers: HeaderMap, request: extract::Request, next: Next) -> Response {
    let is_address = |host: &HeaderValue| {
        Authority::try_from(host.as_bytes()).is_ok_and(|host| {
            let host = host.host().trim_matches(['[', ']']);
            host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok()
        })
    };
    if headers.get(header::HOST).is_none_or(is_address) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

/// The same policy that the window has, so that what it forbids fails here too.
fn policy() -> io::Result<HeaderValue> {
    #[derive(Deserialize)]
    struct Window {
        app: App,
    }
    #[derive(Deserialize)]
    struct App {
        security: Security,
    }
    #[derive(Deserialize)]
    struct Security {
        csp: String,
    }
    let window: Window = serde_json::from_str(WINDOW)?;
    window.app.security.csp.parse().map_err(io::Error::other)
}

async fn call(
    State(desks): State<Arc<Desks>>,
    Path(desk): Path<String>,
    request: Result<Json<Request>, JsonRejection>,
) -> Response {
    let request = match request {
        Ok(Json(request)) => request,
        Err(refused) => return (StatusCode::BAD_REQUEST, refused.body_text()).into_response(),
    };
    match desks.at(&desk).service.answer(request).await {
        Ok(reply) => Json(reply).into_response(),
        Err(failure) => (StatusCode::UNPROCESSABLE_ENTITY, Json(failure)).into_response(),
    }
}

async fn events(
    State(desks): State<Arc<Desks>>,
    Path(desk): Path<String>,
) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    let news = BroadcastStream::new(desks.at(&desk).service.events());
    // What does not fit in the queue of a slow browser is lost, as in the window.
    let news = news.filter_map(|event| sse::Event::default().json_data(event.ok()?).ok());
    Sse::new(news.map(Ok)).keep_alive(sse::KeepAlive::default())
}

/// Stands for the window of the system where the person picks a folder. The page does not say which
/// one, so that nothing outside of the folder of the desk can be written.
async fn choose_export_folder(
    State(desks): State<Arc<Desks>>,
    Path(desk): Path<String>,
) -> Response {
    let desk = desks.at(&desk);
    if std::fs::create_dir_all(&desk.exports).is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    desk.service.set_export_folder(desk.exports.clone());
    Json(desk.exports.display().to_string()).into_response()
}

async fn happen(
    State(desks): State<Arc<Desks>>,
    Path((desk, number)): Path<(String, usize)>,
    Json(happening): Json<Happening>,
) -> StatusCode {
    let desk: Arc<Desk> = desks.at(&desk);
    match desk.iphones.get(number) {
        Some(iphone) => {
            happening.happen_to(iphone);
            StatusCode::OK
        }
        None => StatusCode::NOT_FOUND,
    }
}

async fn happen_to_contacts(
    State(desks): State<Arc<Desks>>,
    Path(desk): Path<String>,
    Json(happening): Json<AccountHappening>,
) {
    happening.happen_to(&desks.at(&desk).account);
}
