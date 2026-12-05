use metrics::counter;
use std::time::{Duration, Instant};

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::{LayerKind, TileKind};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::common::CourseCode;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Outcome, routes};
use murmelbahn_lib::generate::verdict::{Verdict, verdict};
use murmelbahn_lib::physical::CourseIndex;
use serde::Serialize;
use snafu::{ResultExt, Snafu};
use sqlx::{Pool, Postgres};
use std::collections::HashMap;
use tracing::{debug, info};

use crate::download_guard::DownloadGuard;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Database error: {}", source))]
    Database { source: sqlx::Error },
    Download {
        source: murmelbahn_lib::app::download::Error,
    },
    #[snafu(display("Parts index task failed: {source}"))]
    IndexTask { source: tokio::task::JoinError },
    #[snafu(display("Too many lookups of unknown courses, retry in {retry_after} s"))]
    RateLimited { retry_after: u64 },
}

pub struct CourseRepo {
    db: Pool<Postgres>,
    /// When the last request to the Ravensburger API started.
    last_download: tokio::sync::Mutex<Option<Instant>>,
    guard: DownloadGuard,
}

/// Least time between two requests to the Ravensburger API.
const DOWNLOAD_INTERVAL: Duration = Duration::from_secs(1);

impl CourseRepo {
    pub fn new(db: Pool<Postgres>) -> CourseRepo {
        CourseRepo {
            db,
            last_download: tokio::sync::Mutex::new(None),
            guard: DownloadGuard::default(),
        }
    }

    /// This gets the bytes for a course from the database or tries to download it from the
    /// Ravensburger API if we haven't cached it yet.
    ///
    /// We treat all courses as immutable and assume that they will never change once downloaded.
    ///
    /// A code the database does not have costs `client` one of its download
    /// tokens, and a code Ravensburger recently did not know is answered with
    /// `None` without asking again.
    pub async fn get_course_bytes(
        &self,
        course_code: &CourseCode,
        client: &str,
    ) -> Result<Option<Vec<u8>>, Error> {
        if !course_code.is_plausible() {
            return Ok(None);
        }
        info!("Request for course: {}", course_code);

        let course = self.course_from_db(course_code).await?;

        match course {
            None => {
                // A course page asks for the same code several times at once.
                // Holding the download slot from here and looking again makes
                // the later requests find the first one's result instead of
                // spending more tokens and downloading the course again.
                let mut slot = self.last_download.lock().await;
                if let Some(course) = self.course_from_db(course_code).await? {
                    return Ok(Some(course));
                }
                let now = Instant::now();
                if self.guard.is_known_miss(course_code.as_str(), now) {
                    counter!("murmelbahn.course.downloads.known_miss").increment(1);
                    return Ok(None);
                }
                if let Err(retry_after) = self.guard.allow(client, now) {
                    counter!("murmelbahn.course.downloads.limited").increment(1);
                    return RateLimitedSnafu { retry_after }.fail();
                }
                info!("{} not found in cache, downloading", course_code);
                counter!("murmelbahn.course.cache.miss").increment(1);

                let course = self
                    .download_and_cache_course(course_code, &mut slot)
                    .await?;
                if course.is_none() {
                    self.guard
                        .remember_miss(course_code.as_str(), Instant::now());
                }
                Ok(course)
            }
            Some(course) => {
                debug!("Serving {} from cache", course_code);
                counter!("murmelbahn.course.cache.hit").increment(1);
                Ok(Some(course))
            }
        }
    }

    pub async fn course_from_db(&self, course_code: &CourseCode) -> Result<Option<Vec<u8>>, Error> {
        // Check if we already have it in the database
        debug!("Trying to retrieve course {} from DB", course_code);

        Ok(
            sqlx::query_as("SELECT serialized_bytes FROM courses WHERE code = $1")
                .bind(course_code.as_str())
                .fetch_optional(&self.db)
                .await
                .context(DatabaseSnafu)?
                .map(|x: (Vec<u8>,)| x.0),
        )
    }

    /// Downloads a course from the Ravensburger API and stores it. Returns
    /// `None` when Ravensburger does not know the code. `last` is the held
    /// download slot, so requests are spaced at least [`DOWNLOAD_INTERVAL`]
    /// apart.
    async fn download_and_cache_course(
        &self,
        course_code: &CourseCode,
        last: &mut Option<Instant>,
    ) -> Result<Option<Vec<u8>>, Error> {
        if let Some(previous) = *last {
            let wait = DOWNLOAD_INTERVAL.saturating_sub(previous.elapsed());
            tokio::time::sleep(wait).await;
        }
        *last = Some(Instant::now());

        let response = match murmelbahn_lib::app::download::download_course(course_code).await {
            Ok(Some(response)) => response,
            Ok(None) => {
                info!("Ravensburger does not know course {course_code}");
                counter!("murmelbahn.course.downloads.not_found").increment(1);
                return Ok(None);
            }
            Err(err) => {
                info!("Download not successful for {course_code}");
                counter!("murmelbahn.course.downloads.error").increment(1);
                return Err(err).context(DownloadSnafu);
            }
        };
        let course = response.decode_base64_file().context(DownloadSnafu)?;
        debug!("Successfully downloaded {course_code}");
        counter!("murmelbahn.course.downloads.success").increment(1);

        sqlx::query("INSERT INTO courses (code, serialized_bytes) VALUES ($1, $2)")
            .bind(course_code.to_string())
            .bind(&course)
            .execute(&self.db)
            .await
            .context(DatabaseSnafu)?;
        Ok(Some(course))
    }

    /// Reads every stored course into a parts index.
    pub async fn load_index(&self) -> Result<LoadedIndex, Error> {
        let rows: Vec<(String, Vec<u8>, Option<String>)> = sqlx::query_as(
            "SELECT code, serialized_bytes, to_char(created_at, 'YYYY-MM-DD') \
             FROM courses ORDER BY created_at",
        )
        .fetch_all(&self.db)
        .await
        .context(DatabaseSnafu)?;
        let loaded = tokio::task::spawn_blocking(move || {
            let mut loaded = LoadedIndex::default();
            for (code, bytes, added) in rows {
                loaded.add(&code, &bytes, added);
            }
            loaded
        })
        .await
        .context(IndexTaskSnafu)?;
        info!("Parts index holds {} courses", loaded.index.len());
        Ok(loaded)
    }
}

/// Facts about a course shown in the course list, worked out once when the
/// index loads so the list can filter without loading each course.
#[derive(Clone, Debug, Serialize)]
pub struct CourseFacts {
    /// Save format, such as `Pro2020` or `SkyTrax`.
    pub format: String,
    /// Day the course was stored, `YYYY-MM-DD`.
    pub added: Option<String>,
    pub plates: usize,
    /// Clear layers.
    pub layers: usize,
    /// Highest point of any piece, in small stackers.
    pub height: i32,
    pub starts: usize,
    pub marbles: usize,
    /// Marbles that reach a finish in the simulation.
    pub finishing: usize,
    /// A marble reaches a finish or comes to rest where the course ends.
    pub complete: bool,
    pub power: bool,
    pub skytrax: bool,
    /// Why the course does not run to the end, for one that does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

/// Kinds only Power sets contain.
const POWER_KINDS: [&str; 7] = [
    "Controller",
    "DomeStarter",
    "DropdownSwitch",
    "Elevator",
    "FinishTrigger",
    "Lever",
    "Trigger",
];

impl CourseFacts {
    pub fn of(course: &SavedCourse, added: Option<String>) -> CourseFacts {
        let scene = Scene::from_course(&course.course);
        let board = Board::from_scene(&scene);
        let runs = routes(&board, Catalogue::shared());
        let kinds: Vec<String> = scene
            .tiles
            .iter()
            .map(|t| format!("{:?}", t.kind))
            .collect();
        let base =
            |kind: &LayerKind| matches!(kind, LayerKind::BaseLayerPiece | LayerKind::BaseLayer);
        let height = scene
            .tiles
            .iter()
            .map(|t| {
                let tower = matches!(
                    t.kind,
                    TileKind::StackerTowerClosed | TileKind::StackerTowerOpened
                );
                t.level + if tower { 14 } else { 1 }
            })
            .max()
            .unwrap_or(0);
        CourseFacts {
            format: format!("{:?}", course.header.version),
            added,
            plates: scene.layers.iter().filter(|l| base(&l.kind)).count(),
            layers: scene.layers.iter().filter(|l| !base(&l.kind)).count(),
            height,
            starts: runs
                .iter()
                .filter(|(_, r)| r.released_by.is_none() && r.sequence == 0)
                .map(|(start, _)| *start)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            marbles: runs.len(),
            finishing: runs
                .iter()
                .filter(|(_, r)| r.outcome == Outcome::Finished)
                .count(),
            complete: runs.iter().any(|(_, r)| {
                r.outcome == Outcome::Finished || (r.outcome == Outcome::Rest && r.stop.is_none())
            }),
            power: kinds.iter().any(|k| POWER_KINDS.contains(&k.as_str())),
            skytrax: kinds.iter().any(|k| k.starts_with("Kst")),
            verdict: verdict(&board, &runs, Catalogue::shared()),
        }
    }
}

/// The parts index together with the course list facts, keyed by code.
#[derive(Default)]
pub struct LoadedIndex {
    pub index: CourseIndex,
    pub facts: HashMap<String, CourseFacts>,
}

impl LoadedIndex {
    /// Adds a stored course. Courses that do not parse, or whose parts do
    /// not map to physical pieces, are left out.
    pub fn add(&mut self, code: &str, bytes: &[u8], added: Option<String>) {
        match SavedCourse::from_bytes(bytes) {
            Ok(course) => {
                let facts = CourseFacts::of(&course, added);
                if self.index.add(code, course) {
                    self.facts.insert(code.to_string(), facts);
                }
            }
            Err(e) => info!("Skipping course '{code}' in the parts index: {e}"),
        }
    }
}
