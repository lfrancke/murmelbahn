use metrics::counter;
use std::time::{Duration, Instant};

use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::common::CourseCode;
use murmelbahn_lib::physical::CourseIndex;
use snafu::{ResultExt, Snafu};
use sqlx::{Pool, Postgres};
use tracing::{debug, info};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Database error: {}", source))]
    Database { source: sqlx::Error },
    Download {
        source: murmelbahn_lib::app::download::Error,
    },
    #[snafu(display("Parts index task failed: {source}"))]
    IndexTask { source: tokio::task::JoinError },
}

pub struct CourseRepo {
    db: Pool<Postgres>,
    /// When the last request to the Ravensburger API started.
    last_download: tokio::sync::Mutex<Option<Instant>>,
}

/// Least time between two requests to the Ravensburger API.
const DOWNLOAD_INTERVAL: Duration = Duration::from_secs(1);

impl CourseRepo {
    pub fn new(db: Pool<Postgres>) -> CourseRepo {
        CourseRepo {
            db,
            last_download: tokio::sync::Mutex::new(None),
        }
    }

    /// This gets the bytes for a course from the database or tries to download it from the
    /// Ravensburger API if we haven't cached it yet.
    ///
    /// We treat all courses as immutable and assume that they will never change once downloaded.
    pub async fn get_course_bytes(
        &self,
        course_code: &CourseCode,
    ) -> Result<Option<Vec<u8>>, Error> {
        if !course_code.is_plausible() {
            return Ok(None);
        }
        info!("Request for course: {}", course_code);

        let course = self.course_from_db(course_code).await?;

        match course {
            None => {
                info!("{} not found in cache, downloading", course_code);
                counter!("murmelbahn.course.cache.miss").increment(1);

                self.download_and_cache_course(course_code).await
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
    /// `None` when Ravensburger does not know the code. Requests are spaced
    /// at least [`DOWNLOAD_INTERVAL`] apart.
    pub async fn download_and_cache_course(
        &self,
        course_code: &CourseCode,
    ) -> Result<Option<Vec<u8>>, Error> {
        {
            let mut last = self.last_download.lock().await;
            if let Some(previous) = *last {
                let wait = DOWNLOAD_INTERVAL.saturating_sub(previous.elapsed());
                tokio::time::sleep(wait).await;
            }
            *last = Some(Instant::now());
        }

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
    pub async fn load_index(&self) -> Result<CourseIndex, Error> {
        let rows: Vec<(String, Vec<u8>)> =
            sqlx::query_as("SELECT code, serialized_bytes FROM courses ORDER BY created_at")
                .fetch_all(&self.db)
                .await
                .context(DatabaseSnafu)?;
        let index = tokio::task::spawn_blocking(move || {
            let mut index = CourseIndex::default();
            for (code, bytes) in rows {
                match SavedCourse::from_bytes(&bytes) {
                    Ok(course) => {
                        // The bill of materials walk panics on some malformed
                        // courses; one such course must not empty the index.
                        let added = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            index.add(&code, course)
                        }));
                        if added.is_err() {
                            info!("Skipping course '{code}' in the parts index: counting failed");
                        }
                    }
                    Err(e) => info!("Skipping course '{code}' in the parts index: {e}"),
                }
            }
            index
        })
        .await
        .context(IndexTaskSnafu)?;
        info!("Parts index holds {} courses", index.len());
        Ok(index)
    }
}
