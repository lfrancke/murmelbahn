//! Small layouts that show what one piece does.

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::demo::demos;
use murmelbahn_lib::generate::flow::Run;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The answer of `/api/course/{id}/scene`, for a demo.
#[derive(Serialize)]
struct DemoResponse<'a> {
    code: &'a str,
    title: &'static str,
    scene: Scene,
    marbles: Vec<Marble>,
}

#[derive(Serialize)]
struct Marble {
    start: usize,
    run: Run,
}

/// All demos with their entity tags. Together they take about half a
/// megabyte and never change while the program runs.
fn answers() -> &'static HashMap<String, (String, Bytes)> {
    static ANSWERS: OnceLock<HashMap<String, (String, Bytes)>> = OnceLock::new();
    ANSWERS.get_or_init(|| {
        demos()
            .iter()
            .map(|(kind, demo)| {
                let (scene, runs) = demo.play();
                let body = serde_json::to_vec(&DemoResponse {
                    code: kind,
                    title: "",
                    scene,
                    marbles: runs
                        .into_iter()
                        .map(|(start, run)| Marble { start, run })
                        .collect(),
                })
                .expect("a demo serialises");
                let etag = super::course::scene_etag(&body);
                (kind.clone(), (etag, Bytes::from(body)))
            })
            .collect()
    })
}

/// The demo of a tile or rail kind.
pub async fn piece_demo(Path(kind): Path<String>, headers: HeaderMap) -> Response {
    let Some((etag, body)) = answers().get(&kind) else {
        return (StatusCode::NOT_FOUND, "No demo of this piece").into_response();
    };
    let cache = [
        (header::CACHE_CONTROL, "public, no-cache".to_string()),
        (header::ETAG, etag.clone()),
    ];
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == etag.as_bytes())
    {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (
        cache,
        [(header::CONTENT_TYPE, "application/json".to_string())],
        body.clone(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_demo_answers_and_revalidates() {
        let first = piece_demo(Path("Cascade".into()), HeaderMap::new()).await;
        assert_eq!(first.status(), StatusCode::OK);
        let mut headers = HeaderMap::new();
        headers.insert(header::IF_NONE_MATCH, first.headers()[header::ETAG].clone());
        let again = piece_demo(Path("Cascade".into()), headers).await;
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        let none = piece_demo(Path("Nonsense".into()), HeaderMap::new()).await;
        assert_eq!(none.status(), StatusCode::NOT_FOUND);
        let bytes: usize = answers().values().map(|(_, b)| b.len()).sum();
        assert!(bytes < 1_000_000, "{bytes} bytes of demos");
    }
}
