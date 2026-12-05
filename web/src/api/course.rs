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
use serde::{Deserialize, Serialize};
use snafu::prelude::*;
use std::string::FromUtf8Error;
use std::sync::Arc;
use tracing::debug;

use crate::download_guard::client_key;

#[derive(Debug, Snafu)]
pub enum Error {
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
        None | Some(BomFormat::Json) => Json(bom).into_response(),
        Some(BomFormat::Rust) => format!("{bom:#?}").into_response(),
    })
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
    // The bytes behind a course code never change, so a response only goes
    // stale when the scene format or the piece data changes. Browsers
    // revalidate every time and get 304 while both are the same.
    let etag = format!(
        "\"scene-v{}-r2-{:x}\"",
        murmelbahn_lib::app::scene::SCENE_VERSION,
        Catalogue::fingerprint()
    );
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == etag.as_bytes())
    {
        return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response());
    }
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
    Ok((
        [
            (header::CACHE_CONTROL, "public, no-cache".to_string()),
            (header::ETAG, etag),
        ],
        Json(SceneResponse {
            code: course_code.to_string(),
            title: course.meta_data().title.clone(),
            scene,
            marbles,
            verdict,
        }),
    )
        .into_response())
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
