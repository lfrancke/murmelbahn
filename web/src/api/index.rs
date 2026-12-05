use crate::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use metrics::counter;
use murmelbahn_lib::physical::{CourseIndex, Element};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::warn;

/// Bumped when the shape of the index response changes.
const INDEX_VERSION: u32 = 1;

#[derive(Serialize)]
struct IndexResponse<'a> {
    version: u32,
    courses: Vec<IndexEntry<'a>>,
}

#[derive(Serialize)]
struct IndexEntry<'a> {
    code: &'a str,
    title: &'a str,
    pieces: i32,
    parts: &'a HashMap<Element, i32>,
}

/// Loads the parts index from the database unless it is loaded already.
pub async fn ensure_index(state: &Arc<AppState>) -> bool {
    if state.course_index.read().await.is_some() {
        return true;
    }
    let mut guard = state.course_index.write().await;
    if guard.is_some() {
        return true;
    }
    match state.course_repo.load_index().await {
        Ok(index) => {
            *guard = Some(index);
            true
        }
        Err(e) => {
            warn!("Could not load the parts index: {e}");
            false
        }
    }
}

/// Reloads the parts index from the database, so courses stored since the
/// last load appear.
pub async fn refresh_index(state: &Arc<AppState>) {
    match state.course_repo.load_index().await {
        Ok(index) => *state.course_index.write().await = Some(index),
        Err(e) => warn!("Could not refresh the parts index: {e}"),
    }
}

/// The physical parts list of every stored course. Browsers check an
/// inventory against it locally, so no inventory is sent to the server.
pub async fn course_index(State(state): State<Arc<AppState>>) -> Response {
    counter!("murmelbahn.index.requests").increment(1);
    if !ensure_index(&state).await {
        return (StatusCode::SERVICE_UNAVAILABLE, "Parts index unavailable").into_response();
    }
    let guard = state.course_index.read().await;
    let index: &CourseIndex = guard.as_ref().expect("index is loaded");
    let body = IndexResponse {
        version: INDEX_VERSION,
        courses: index
            .courses()
            .iter()
            .map(|c| IndexEntry {
                code: &c.code,
                title: &c.title,
                pieces: c.pieces,
                parts: &c.bom.elements,
            })
            .collect(),
    };
    ([(header::CACHE_CONTROL, "public, max-age=600")], Json(body)).into_response()
}
