use crate::AppState;
use crate::api::course::Error::CourseNotFound;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use csv::Writer;
use metrics::counter;
use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::common::CourseCode;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Run, routes};
use murmelbahn_lib::generate::verdict::{Verdict, verdict};
use murmelbahn_lib::gravisheet::GraviSheetOutput;
use murmelbahn_lib::physical::{BillOfMaterials as PhysicalBom, Element};
use serde::{Deserialize, Serialize};
use snafu::prelude::*;
use std::collections::HashMap;
use std::string::FromUtf8Error;
use std::sync::Arc;
use tracing::debug;

use crate::download_guard::client_key;

#[derive(Debug, Snafu)]
pub(crate) enum Error {
    #[snafu(display("Failed to deserialize course [{course_code}]: {source}"))]
    DeserializationFailed {
        course_code: CourseCode,
        source: murmelbahn_lib::app::course::Error,
    },

    #[snafu(display("Error in CourseRepo"))]
    #[snafu(context(false))]
    CourseRepo { source: crate::course_repo::Error },

    #[snafu(display("Course [{course_code}] not found"))]
    CourseNotFound { course_code: CourseCode },

    #[snafu(display("Error serializing response to CSV"))]
    #[snafu(context(false))]
    CsvSerialization { source: csv::Error },

    #[snafu(display("Error serializing response to CSV (into inner)"))]
    #[snafu(context(false))]
    CsvSerializationIntoInner {
        #[snafu(source(from(csv::IntoInnerError<Writer<Vec<u8>>>, Box::new)))]
        source: Box<csv::IntoInnerError<Writer<Vec<u8>>>>,
    },

    #[snafu(display("Could not convert serialized CSV to UTF-8"))]
    #[snafu(context(false))]
    Utf8 { source: FromUtf8Error },
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        if let Error::CourseRepo {
            source: crate::course_repo::Error::RateLimited { retry_after },
        } = &self
        {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [(header::RETRY_AFTER, retry_after.to_string())],
                "Too many lookups of unknown course codes, please wait a moment",
            )
                .into_response();
        }
        if let Error::CourseRepo {
            source: crate::course_repo::Error::DownloadUnavailable { retry_after },
        } = &self
        {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::RETRY_AFTER, retry_after.to_string())],
                "The GraviTrax server could not be reached, please try again shortly",
            )
                .into_response();
        }
        if let Error::CourseRepo {
            source: crate::course_repo::Error::DatabaseBusy { retry_after },
        } = &self
        {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::RETRY_AFTER, retry_after.to_string())],
                "The database is busy, please try again in a moment",
            )
                .into_response();
        }
        if let Error::DeserializationFailed {
            course_code,
            source,
        } = &self
        {
            tracing::warn!("Course [{course_code}] cannot be read: {source}");
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                format!("Course [{course_code}] is damaged and cannot be shown"),
            )
                .into_response();
        }
        if let CourseNotFound { course_code } = &self {
            return (
                StatusCode::NOT_FOUND,
                format!("Course [{course_code}] could not be found"),
            )
                .into_response();
        }
        tracing::error!("{:?}", self);
        (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BomFormat {
    Csv,
    Json,
    Rust,
}

#[derive(Default, Deserialize)]
pub(crate) struct BomParams {
    format: Option<BomFormat>,
}

pub(crate) async fn course_bom(
    Path(course): Path<String>,
    Query(BomParams { format }): Query<BomParams>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, Error> {
    counter!("murmelbahn.bom.requests").increment(1);
    let course_code = CourseCode::new(course);
    debug!("Request for BOM for course [{course_code}]");

    let course_bytes = state
        .course_repo
        .get_course_bytes(&course_code, &client_key(&headers))
        .await?;
    let Some(course_bytes) = course_bytes else {
        return Ok((
            StatusCode::NOT_FOUND,
            format!("Course [{}] could not be found", course_code),
        )
            .into_response());
    };
    let course = SavedCourse::from_bytes(&course_bytes)
        .context(DeserializationFailedSnafu {
            course_code: course_code.clone(),
        })?
        .course;

    let title = course.meta_data().title.clone();
    let bom = BillOfMaterials::from(course);

    Ok(match format {
        Some(BomFormat::Csv) => {
            let mut wtr = Writer::from_writer(Vec::new());
            let mut output = GraviSheetOutput::from(bom);
            output.title = title;
            output.course_code = course_code.to_string();
            wtr.serialize(output)?;
            let bytes = wtr.into_inner()?;
            String::from_utf8(bytes)?.into_response()
        }
        None | Some(BomFormat::Json) => {
            let elements = (bom.unknown_tiles() == 0)
                .then(|| PhysicalBom::try_from(bom.clone()).ok())
                .flatten()
                .map(|p| p.elements);
            Json(BomResponse { bom, elements }).into_response()
        }
        Some(BomFormat::Rust) => format!("{bom:#?}").into_response(),
    })
}

#[derive(Serialize)]
struct BomResponse {
    #[serde(flatten)]
    bom: BillOfMaterials,
    /// The same course in parts as they lie in the box: a tunnel, say, is an
    /// insert and the basic tile it sits in.
    #[serde(skip_serializing_if = "Option::is_none")]
    elements: Option<HashMap<Element, i32>>,
}

#[derive(Serialize)]
pub struct SceneResponse {
    code: String,
    title: String,
    scene: Scene,
    /// One marble per start. Tile indices refer to `scene.tiles`.
    marbles: Vec<Marble>,
    /// Why the course does not run to the end, for one that does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    verdict: Option<Verdict>,
}

#[derive(Serialize)]
struct Marble {
    start: usize,
    run: Run,
}

/// Every piece of a course with its world position, plus the way the flow
/// model sends a marble from each start.
pub async fn course_scene(
    Path(course): Path<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, Error> {
    counter!("murmelbahn.scene.requests").increment(1);
    let course_code = CourseCode::new(course);
    let Some(course_bytes) = state
        .course_repo
        .get_course_bytes(&course_code, &client_key(&headers))
        .await?
    else {
        return Ok((
            StatusCode::NOT_FOUND,
            format!("Course [{course_code}] could not be found"),
        )
            .into_response());
    };
    let course = SavedCourse::from_bytes(&course_bytes)
        .context(DeserializationFailedSnafu {
            course_code: course_code.clone(),
        })?
        .course;
    let scene = Scene::from_course(&course);
    let board = Board::from_scene(&scene);
    let runs = routes(&board, Catalogue::shared());
    let verdict = verdict(&board, &runs, Catalogue::shared());
    let marbles = runs
        .into_iter()
        .map(|(start, run)| Marble { start, run })
        .collect();
    let body = serde_json::to_vec(&SceneResponse {
        code: course_code.to_string(),
        title: course.meta_data().title.clone(),
        scene,
        marbles,
        verdict,
    })
    .expect("the scene serialises");
    // The tag hashes the whole answer, so any change to the scene, the piece
    // data or the flow model's routes and verdict gives a new one. Browsers
    // revalidate every time and get 304 while it is the same.
    let etag = scene_etag(&body);
    let cache = [
        (header::CACHE_CONTROL, "public, no-cache".to_string()),
        (header::ETAG, etag.clone()),
    ];
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == etag.as_bytes())
    {
        return Ok((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    Ok((
        cache,
        [(header::CONTENT_TYPE, "application/json".to_string())],
        body,
    )
        .into_response())
}

pub(super) fn scene_etag(body: &[u8]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    body.hash(&mut hasher);
    format!("\"scene-{:x}\"", hasher.finish())
}

/// Dumps a course in JSON format
pub async fn course_dump(
    Path(course): Path<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<SavedCourse>, Error> {
    counter!("murmelbahn.dump.requests").increment(1);

    // Could write a custom Axum extractor at some point
    let course_code = CourseCode::new(course);
    let course_bytes = state
        .course_repo
        .get_course_bytes(&course_code, &client_key(&headers))
        .await?;

    let Some(course_bytes) = course_bytes else {
        return Err(CourseNotFound { course_code });
    };

    let course = SavedCourse::from_bytes(&course_bytes)
        .context(DeserializationFailedSnafu { course_code })?;
    Ok(Json(course))
}

/// Dumps the raw course data as they come from Ravensburger
/// The only thing we do is to decode base64
pub async fn course_raw_download(
    Path(course): Path<String>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Vec<u8>, Error> {
    counter!("murmelbahn.raw_download.requests").increment(1);

    // Could write a custom Axum extractor at some point
    let course_code = CourseCode::new(course);
    let course_bytes = state
        .course_repo
        .get_course_bytes(&course_code, &client_key(&headers))
        .await?;

    let Some(course_bytes) = course_bytes else {
        return Err(CourseNotFound { course_code });
    };

    Ok(course_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_tag_follows_the_answer() {
        assert_eq!(scene_etag(b"{\"a\":1}"), scene_etag(b"{\"a\":1}"));
        assert_ne!(scene_etag(b"{\"a\":1}"), scene_etag(b"{\"a\":2}"));
    }

    #[test]
    fn a_damaged_course_is_unprocessable_and_a_failed_download_unavailable() {
        let damaged = Error::DeserializationFailed {
            course_code: CourseCode::new("ABCDEFGHIJ".into()),
            source: murmelbahn_lib::app::course::Error::ImplausibleError {
                reason: "too high".into(),
            },
        };
        assert_eq!(
            damaged.into_response().status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        let down = Error::CourseRepo {
            source: crate::course_repo::Error::DownloadUnavailable { retry_after: 30 },
        };
        let response = down.into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[header::RETRY_AFTER], "30");
    }
}
