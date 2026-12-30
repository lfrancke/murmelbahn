//! A stored course changed so that it needs only the visitor's pieces.

use crate::AppState;
use crate::api::course;
use crate::api::generate::{
    ApiError, BUDGET, CancelOnDrop, InventoryParams, Marble, enabled, json_body, stock_of,
};
use crate::download_guard::client_key;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use metrics::counter;
use murmelbahn_lib::app::course::{Course, SavedCourse};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::common::CourseCode;
use murmelbahn_lib::generate::swap::{Status, Swap, swap_missing};
use murmelbahn_lib::physical::{BillOfMaterials, Element};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;
use tracing::warn;

#[derive(Deserialize)]
pub struct FitParams {
    code: String,
    inventory: InventoryParams,
}

#[derive(Serialize)]
struct FitResponse {
    code: String,
    title: String,
    status: Status,
    /// Tile and rail numbers refer to `scene`.
    swaps: Vec<Swap>,
    /// Physical parts the changed course needs.
    parts: HashMap<Element, i32>,
    scene: Scene,
    marbles: Vec<Marble>,
    /// The time ran out, so the answer may be different another time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    truncated: bool,
}

fn respond(
    code: &CourseCode,
    course: &Course,
    stock: &BillOfMaterials,
    deadline: Option<Instant>,
    cancel: Option<&AtomicBool>,
) -> FitResponse {
    let changed = swap_missing(course, stock, deadline, cancel);
    FitResponse {
        code: code.to_string(),
        title: course.meta_data().title.clone(),
        status: changed.status,
        swaps: changed.swaps,
        parts: changed.parts,
        scene: changed.scene,
        marbles: changed
            .runs
            .into_iter()
            .map(|(start, run)| Marble { start, run })
            .collect(),
        truncated: changed.truncated,
    }
}

pub async fn fit(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(params): Json<FitParams>,
) -> Response {
    if !enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    counter!("murmelbahn.fit.requests").increment(1);
    let stock = match stock_of(&params.inventory, &state.sets_repo) {
        Ok(stock) => stock,
        Err(e) => return e.into_response(),
    };
    let code = CourseCode::new(params.code);
    let client = client_key(&headers);
    let limits = &state.generate_limits;
    let inventory = serde_json::to_string(&params.inventory).expect("the inventory serialises");
    let cache_key = format!("fit|{code}|{inventory}");
    if let Some(body) = limits.cached(&cache_key) {
        return json_body(body);
    }
    let bytes = match state.course_repo.get_course_bytes(&code, &client).await {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return course::Error::CourseNotFound { course_code: code }.into_response(),
        Err(e) => return course::Error::from(e).into_response(),
    };
    let permit = match limits.start(false, &client, 1.0) {
        Ok(permit) => permit,
        Err(e) => return e.into_response(),
    };

    let deadline = Instant::now() + BUDGET;
    let cancel = Arc::new(AtomicBool::new(false));
    let _cancel_on_drop = CancelOnDrop(cancel.clone());
    let work = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let course = SavedCourse::from_bytes(&bytes)
            .map_err(|source| {
                course::Error::DeserializationFailed {
                    course_code: code.clone(),
                    source,
                }
                .into_response()
            })?
            .course;
        let response = respond(&code, &course, &stock, Some(deadline), Some(&cancel));
        let body = serde_json::to_vec(&response).expect("response serialises");
        Ok::<_, Response>((Arc::new(body), response.truncated))
    });
    match work.await {
        Err(e) => {
            warn!("Changing a course failed: {e}");
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal server error",
            )
            .into_response()
        }
        Ok(Err(response)) => response,
        Ok(Ok((body, truncated))) => {
            if !truncated {
                limits.keep(cache_key, body.clone());
            }
            json_body(body)
        }
    }
}
