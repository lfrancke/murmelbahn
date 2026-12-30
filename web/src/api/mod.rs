mod course;
mod fit;
pub mod generate;
pub mod index;
mod piece;
mod preview;
mod set;

use crate::AppState;
use axum::Router;
use axum::routing::{get, post};
use std::sync::Arc;

use course::{course_bom, course_dump, course_raw_download, course_scene};
use set::set_list;

/// The generator's routes, with their full paths. They are kept apart from
/// [`router`] so they get no permissive CORS: only the site's own frontend,
/// which proxies them, may spend the generator's budget.
pub fn generate_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/generate", post(generate::generate))
        .route("/api/generate/fit", post(fit::fit))
        .route("/api/generate/placeable", get(generate::placeable))
        .with_state(state)
}

/// Builds the `/api` router (mounted with `nest("/api", ...)` in main).
pub fn router(state: Arc<AppState>) -> Router {
    let course_routes = Router::new()
        .route("/{id}/dump", get(course_dump))
        .route("/{id}/bom", get(course_bom))
        .route("/{id}/scene", get(course_scene))
        .route("/{id}/raw", get(course_raw_download))
        .route("/{id}/preview", get(preview::course_preview))
        .with_state(state.clone());

    let set_routes = Router::new()
        .route("/list", get(set_list))
        .with_state(state.clone());

    Router::new()
        // Sent as it is: the web server on the same machine packs it.
        .route("/courses/index", get(index::course_index))
        .with_state(state)
        .nest("/course", course_routes)
        .nest("/set", set_routes)
        .route("/piece/{kind}/demo", get(piece::piece_demo))
}
