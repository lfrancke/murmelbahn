use crate::AppState;
use crate::course_repo::{CourseFacts, LoadedIndex};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use metrics::counter;
use murmelbahn_lib::physical::Element;
use serde::Serialize;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use tracing::warn;

/// Bumped when the shape of the index response changes.
const INDEX_VERSION: u32 = 2;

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
    #[serde(flatten)]
    facts: Option<&'a CourseFacts>,
}

/// The parts index as served: its JSON body and an ETag derived from it, so
/// it is serialised once per load instead of once per request.
pub struct ServedIndex {
    body: Bytes,
    etag: String,
    courses: usize,
}

impl ServedIndex {
    fn new(loaded: &LoadedIndex) -> ServedIndex {
        let index = &loaded.index;
        let response = IndexResponse {
            version: INDEX_VERSION,
            courses: index
                .courses()
                .iter()
                .map(|c| IndexEntry {
                    code: &c.code,
                    title: &c.title,
                    pieces: c.pieces,
                    parts: &c.bom.elements,
                    facts: loaded.facts.get(&c.code),
                })
                .collect(),
        };
        let body = Bytes::from(serde_json::to_vec(&response).expect("the index serialises"));
        let mut hasher = DefaultHasher::new();
        body.hash(&mut hasher);
        ServedIndex {
            etag: format!("\"index-{:x}\"", hasher.finish()),
            body,
            courses: index.len(),
        }
    }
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
            *guard = Some(ServedIndex::new(&index));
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
        Ok(index) => *state.course_index.write().await = Some(ServedIndex::new(&index)),
        Err(e) => warn!("Could not refresh the parts index: {e}"),
    }
}

/// The physical parts list of every stored course. Browsers check an
/// inventory against it locally, so no inventory is sent to the server.
/// Answers 304 when the client already has the current index.
pub async fn course_index(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    counter!("murmelbahn.index.requests").increment(1);
    if !ensure_index(&state).await {
        return (StatusCode::SERVICE_UNAVAILABLE, "Parts index unavailable").into_response();
    }
    let guard = state.course_index.read().await;
    let served = guard.as_ref().expect("index is loaded");
    let cache = [
        (header::CACHE_CONTROL, "public, max-age=600".to_string()),
        (header::ETAG, served.etag.clone()),
    ];
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == served.etag.as_bytes())
    {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    tracing::debug!("serving the parts index with {} courses", served.courses);
    (
        cache,
        [(header::CONTENT_TYPE, "application/json".to_string())],
        served.body.clone(),
    )
        .into_response()
}
