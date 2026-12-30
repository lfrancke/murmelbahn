//! Pictures of stored courses, for link previews and the course list.

use crate::AppState;
use crate::api::course::Error;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use metrics::counter;
use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::picture::{Caption, PICTURE_VERSION, picture};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::common::CourseCode;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use murmelbahn_lib::physical::BillOfMaterials as PhysicalBom;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Pictures drawn at once. One takes a few milliseconds to a few dozen, and
/// about 5 MB while it is drawn.
static DRAWING: Semaphore = Semaphore::const_new(2);

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Size {
    /// 1200x630 with the title, the size link previews ask for.
    #[default]
    Link,
    /// 480x300, only the course.
    Card,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Lang {
    #[default]
    En,
    De,
}

#[derive(Deserialize)]
pub struct PreviewParams {
    #[serde(default)]
    size: Size,
    #[serde(default)]
    lang: Lang,
}

/// A JPEG of a stored course. Codes that are not stored answer 404 without
/// asking Ravensburger, so nobody can spend lookups through pictures.
pub(crate) async fn course_preview(
    Path(code): Path<String>,
    Query(params): Query<PreviewParams>,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, Error> {
    counter!("murmelbahn.preview.requests").increment(1);
    let code = CourseCode::new(code);
    // Stored courses never change, so the picture depends only on how it is
    // drawn and on the data behind the marbles' ways.
    let etag = format!("\"picture-{PICTURE_VERSION}-{}\"", Catalogue::fingerprint());
    let cache = [
        (header::CACHE_CONTROL, "public, max-age=604800".to_string()),
        (header::ETAG, etag.clone()),
    ];
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == etag.as_bytes())
    {
        return Ok((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    let Some(bytes) = state.course_repo.stored_course(&code).await? else {
        return Ok((StatusCode::NOT_FOUND, "No picture of this course").into_response());
    };
    let _slot = DRAWING.acquire().await.expect("never closed");
    let jpeg = tokio::task::spawn_blocking(move || draw(&code, &bytes, params))
        .await
        .ok()
        .flatten();
    Ok(match jpeg {
        Some(jpeg) => (
            cache,
            [(header::CONTENT_TYPE, "image/jpeg".to_string())],
            Bytes::from(jpeg),
        )
            .into_response(),
        None => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "No picture of this course",
        )
            .into_response(),
    })
}

fn draw(code: &CourseCode, bytes: &[u8], params: PreviewParams) -> Option<Vec<u8>> {
    let course = SavedCourse::from_bytes(bytes).ok()?.course;
    let scene = Scene::from_course(&course);
    let runs = routes(&Board::from_scene(&scene), Catalogue::shared());
    if params.size == Size::Card {
        return picture(&scene, &runs, (480, 300), None);
    }
    let title = course.meta_data().title.trim().to_string();
    let bom = BillOfMaterials::from(course);
    let unknown = bom.unknown_tiles();
    let mut lines = Vec::new();
    if let Ok(parts) = PhysicalBom::try_from(bom) {
        let pieces = parts.elements.values().sum::<i32>() + unknown;
        lines.push(match params.lang {
            Lang::En => format!("{pieces} pieces"),
            Lang::De => format!("{pieces} Teile"),
        });
    }
    let code = code.to_string();
    if !title.is_empty() {
        lines.push(code.clone());
    }
    let caption = Caption {
        title: if title.is_empty() { &code } else { &title },
        lines: &lines,
    };
    picture(&scene, &runs, (1200, 630), Some(caption))
}
