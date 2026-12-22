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
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::warn;

/// Bumped when the shape of the index response changes.
const INDEX_VERSION: u32 = 4;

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
    #[serde(serialize_with = "sorted_parts")]
    parts: &'a HashMap<Element, i32>,
    /// Pieces without a known part, which no inventory can cover.
    #[serde(skip_serializing_if = "is_zero")]
    unknown: i32,
    #[serde(flatten)]
    facts: Option<&'a CourseFacts>,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// Writes parts in a fixed order. A `HashMap` iterates in a different order
/// in every process and every reload, which would change the body and its
/// ETag and make every client download the unchanged index again.
fn sorted_parts<S: serde::Serializer>(
    parts: &&HashMap<Element, i32>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut entries: Vec<_> = parts.iter().collect();
    entries.sort_by_cached_key(|(element, _)| serde_json::to_string(element).unwrap_or_default());
    serializer.collect_map(entries)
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
                    unknown: c.unknown,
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

/// How long after a failed load requests answer 503 without loading again,
/// so a broken database or course does not reload everything per page view.
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(60);

static LAST_FAILURE: Mutex<Option<Instant>> = Mutex::new(None);

fn recently_failed(now: Instant) -> bool {
    LAST_FAILURE
        .lock()
        .expect("failure lock is not poisoned")
        .is_some_and(|at| now.saturating_duration_since(at) < RETRY_AFTER_FAILURE)
}

/// Loads the parts index from the database unless it is loaded already.
pub async fn ensure_index(state: &Arc<AppState>) -> bool {
    if state.course_index.read().await.is_some() {
        return true;
    }
    if recently_failed(Instant::now()) {
        return false;
    }
    refresh_index(state).await;
    state.course_index.read().await.is_some()
}

/// Adds courses stored since the last load to the parts index. Readers keep
/// getting the previous index while this runs, and only the swap at the end
/// takes the write lock.
pub async fn refresh_index(state: &Arc<AppState>) {
    let mut loaded = state.index_source.lock().await;
    let first = state.course_index.read().await.is_none();
    match state.course_repo.extend_index(&mut loaded).await {
        Ok(0) if !first => {}
        Ok(_) => *state.course_index.write().await = Some(ServedIndex::new(&loaded)),
        Err(e) => {
            warn!("Could not load the parts index: {e}");
            *LAST_FAILURE.lock().expect("failure lock is not poisoned") = Some(Instant::now());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_load_is_not_retried_for_a_minute() {
        let now = Instant::now();
        *LAST_FAILURE.lock().unwrap() = Some(now);
        assert!(recently_failed(now + Duration::from_secs(59)));
        assert!(!recently_failed(now + RETRY_AFTER_FAILURE));
        *LAST_FAILURE.lock().unwrap() = None;
    }

    #[test]
    fn the_same_courses_give_the_same_etag() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../lib/tests/test-data");
        if !std::path::Path::new(dir).exists() {
            eprintln!("{dir} not present, skipping");
            return;
        }
        let load = || {
            let mut loaded = LoadedIndex::default();
            for code in ["2AIYOOC4ZT", "2AV8D3WVQH", "2BB4BK7AIM"] {
                let bytes = std::fs::read(format!("{dir}/{code}.course")).expect("corpus course");
                loaded.add(code, &bytes, None);
            }
            ServedIndex::new(&loaded)
        };
        let (first, second) = (load(), load());
        assert_eq!(first.courses, 3);
        assert_eq!(first.etag, second.etag);
    }
}
