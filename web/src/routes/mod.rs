mod explain;
mod links;
mod processes;
mod signals;

use axum::{
    Router,
    routing::{get, post},
};
use tower_http::services::ServeDir;

use crate::state::AppState;

pub(crate) const UI_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui");

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/signals", get(signals::list_signals))
        .route("/api/processes", get(processes::list_processes))
        .route("/api/links", get(links::list_links))
        .route("/api/explain/{id}", get(explain::explain))
        .route("/api/judge/{id}", post(explain::judge))
        .fallback_service(ServeDir::new(UI_DIR))
}
