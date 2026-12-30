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
use std::sync::Arc;
use tracing::{debug, info, warn};

use crate::download_guard::{DownloadGuard, FAILURE_TTL};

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
    #[snafu(display("Downloading the course failed recently, retry in {retry_after} s"))]
    DownloadUnavailable { retry_after: u64 },
    #[snafu(display("The database is busy, retry in {retry_after} s"))]
    DatabaseBusy { retry_after: u64 },
}

/// Seconds a client is asked to wait when no database connection is free.
pub const BUSY_RETRY_AFTER: u64 = 5;

/// Turns a stalled database into [`Error::DatabaseBusy`], so callers answer
/// 503 instead of a generic error.
fn database(source: sqlx::Error) -> Error {
    match source {
        sqlx::Error::PoolTimedOut | sqlx::Error::Io(_) | sqlx::Error::PoolClosed => {
            counter!("murmelbahn.db.busy").increment(1);
            Error::DatabaseBusy {
                retry_after: BUSY_RETRY_AFTER,
            }
        }
        source => Error::Database { source },
    }
}

/// Course files read recently, bounded by their total size, so the parallel
/// requests of one course page and repeat visits do not each query the
/// database. Courses never change once stored, so nothing goes stale.
pub struct ByteCache {
    capacity: usize,
    size: usize,
    tick: u64,
    entries: HashMap<String, (Arc<Vec<u8>>, u64)>,
}

impl ByteCache {
    pub fn new(capacity: usize) -> ByteCache {
        ByteCache {
            capacity,
            size: 0,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    pub fn get(&mut self, code: &str) -> Option<Arc<Vec<u8>>> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(code).map(|(bytes, used)| {
            *used = tick;
            bytes.clone()
        })
    }

    /// Stores `bytes`, evicting the least recently used files until the
    /// total fits. A file larger than the whole cache is not stored.
    pub fn insert(&mut self, code: &str, bytes: Arc<Vec<u8>>) {
        if bytes.len() > self.capacity || self.entries.contains_key(code) {
            return;
        }
        while self.size + bytes.len() > self.capacity {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((evicted, _)) = self.entries.remove(&oldest) {
                self.size -= evicted.len();
            }
        }
        self.tick += 1;
        self.size += bytes.len();
        self.entries.insert(code.to_string(), (bytes, self.tick));
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

/// Upper bound of [`ByteCache`]. A stored course is 10 to 300 KB, so this
/// holds several hundred, a small share of the machine's 256 MB.
const MEMORY_CACHE_BYTES: usize = 32 * 1024 * 1024;

/// Courses fetched per query while the parts index loads, so neither the
/// process nor one connection holds every course at once.
const INDEX_BATCH: usize = 100;

pub struct CourseRepo {
    db: Pool<Postgres>,
    /// When the next request to the Ravensburger API may start.
    next_download: std::sync::Mutex<Instant>,
    /// One lock per code being fetched, so parallel requests for the same
    /// code wait for the first one's result instead of querying or
    /// downloading again, while other codes go ahead.
    in_flight: InFlightLocks,
    guard: DownloadGuard,
    memory: std::sync::Mutex<ByteCache>,
    /// Course reads from the database, for tests and metrics.
    db_reads: std::sync::atomic::AtomicUsize,
}

type InFlightLocks = std::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>;

/// Removes a code's entry from the locks once no request uses it any more,
/// also when a request is dropped halfway.
struct InFlight<'a> {
    entries: &'a InFlightLocks,
    code: &'a str,
    lock: Arc<tokio::sync::Mutex<()>>,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        let mut entries = self.entries.lock().expect("in-flight lock is not poisoned");
        // The map holds one reference, this guard one, and its request one.
        if Arc::strong_count(&self.lock) <= 3 {
            entries.remove(self.code);
        }
    }
}

/// Longest course code looked up in the database at all.
const MAX_CODE_LEN: usize = 64;

/// Least time between two requests to the Ravensburger API.
const DOWNLOAD_INTERVAL: Duration = Duration::from_secs(1);

impl CourseRepo {
    pub fn new(db: Pool<Postgres>) -> CourseRepo {
        CourseRepo {
            db,
            next_download: std::sync::Mutex::new(Instant::now()),
            in_flight: std::sync::Mutex::new(HashMap::new()),
            guard: DownloadGuard::default(),
            memory: std::sync::Mutex::new(ByteCache::new(MEMORY_CACHE_BYTES)),
            db_reads: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn remembered(&self, code: &CourseCode) -> Option<Vec<u8>> {
        let bytes = self
            .memory
            .lock()
            .expect("memory cache lock is not poisoned")
            .get(code.as_str())?;
        counter!("murmelbahn.course.memory.hit").increment(1);
        Some(bytes.as_ref().clone())
    }

    fn remember(&self, code: &CourseCode, bytes: &[u8]) {
        let mut memory = self
            .memory
            .lock()
            .expect("memory cache lock is not poisoned");
        memory.insert(code.as_str(), Arc::new(bytes.to_vec()));
        metrics::gauge!("murmelbahn.course.memory.bytes").set(memory.size() as f64);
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
        if course_code.len() > MAX_CODE_LEN {
            return Ok(None);
        }
        debug!("Request for course: {}", course_code);
        if let Some(course) = self.remembered(course_code) {
            return Ok(Some(course));
        }

        // A course page asks for the same code several times at once. The
        // later requests wait on the first one and then find its result.
        let lock = self
            .in_flight
            .lock()
            .expect("in-flight lock is not poisoned")
            .entry(course_code.to_string())
            .or_default()
            .clone();
        // Declared before the lock is held, so it goes last. A visitor who
        // leaves drops this future at any await.
        let _entry = InFlight {
            entries: &self.in_flight,
            code: course_code.as_str(),
            lock: lock.clone(),
        };
        let _held = lock.lock().await;
        self.fetch_once(course_code, client).await
    }

    /// A course that is already stored, without asking Ravensburger for it.
    pub async fn stored_course(&self, code: &CourseCode) -> Result<Option<Vec<u8>>, Error> {
        if code.len() > MAX_CODE_LEN {
            return Ok(None);
        }
        if let Some(bytes) = self.remembered(code) {
            return Ok(Some(bytes));
        }
        let bytes = self.course_from_db(code).await?;
        if let Some(bytes) = &bytes {
            self.remember(code, bytes);
        }
        Ok(bytes)
    }

    async fn fetch_once(
        &self,
        course_code: &CourseCode,
        client: &str,
    ) -> Result<Option<Vec<u8>>, Error> {
        if let Some(course) = self.remembered(course_code) {
            return Ok(Some(course));
        }
        if let Some(course) = self.course_from_db(course_code).await? {
            counter!("murmelbahn.course.cache.hit").increment(1);
            self.remember(course_code, &course);
            return Ok(Some(course));
        }
        // Only codes that can be share codes are worth asking Ravensburger
        // about, and labels of generated courses never are.
        if !course_code.is_plausible() || course_code.is_generated_label() {
            return Ok(None);
        }
        let now = Instant::now();
        if self.guard.is_known_miss(course_code.as_str(), now) {
            counter!("murmelbahn.course.downloads.known_miss").increment(1);
            return Ok(None);
        }
        if let Some(retry_after) = self.guard.recent_failure(course_code.as_str(), now) {
            return DownloadUnavailableSnafu { retry_after }.fail();
        }
        if let Err(retry_after) = self.guard.allow(client, now) {
            counter!("murmelbahn.course.downloads.limited").increment(1);
            return RateLimitedSnafu { retry_after }.fail();
        }
        info!("{} not found in cache, downloading", course_code);
        counter!("murmelbahn.course.cache.miss").increment(1);

        match self.download_and_cache_course(course_code).await {
            Ok(None) => {
                self.guard
                    .remember_miss(course_code.as_str(), Instant::now());
                Ok(None)
            }
            Ok(Some(course)) => {
                self.remember(course_code, &course);
                Ok(Some(course))
            }
            Err(Error::Download { .. }) => {
                self.guard
                    .remember_failure(course_code.as_str(), Instant::now());
                DownloadUnavailableSnafu {
                    retry_after: FAILURE_TTL.as_secs(),
                }
                .fail()
            }
            other => other,
        }
    }

    pub async fn course_from_db(&self, course_code: &CourseCode) -> Result<Option<Vec<u8>>, Error> {
        // Check if we already have it in the database
        debug!("Trying to retrieve course {} from DB", course_code);
        self.db_reads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Some rows were stored with spaces around the code. The first query
        // uses the index, the second reads all codes and only runs without a
        // match.
        for query in [
            "SELECT serialized_bytes FROM courses WHERE code = $1",
            "SELECT serialized_bytes FROM courses WHERE btrim(code) = $1 LIMIT 1",
        ] {
            let row: Option<(Vec<u8>,)> = sqlx::query_as(query)
                .bind(course_code.as_str())
                .fetch_optional(&self.db)
                .await
                .map_err(database)?;
            if let Some((bytes,)) = row {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }

    /// Downloads a course from the Ravensburger API and stores it. Returns
    /// `None` when Ravensburger does not know the code. Requests start at
    /// least [`DOWNLOAD_INTERVAL`] apart, without holding a lock while one
    /// runs.
    async fn download_and_cache_course(
        &self,
        course_code: &CourseCode,
    ) -> Result<Option<Vec<u8>>, Error> {
        let start = {
            let mut next = self
                .next_download
                .lock()
                .expect("download slot lock is not poisoned");
            let start = (*next).max(Instant::now());
            *next = start + DOWNLOAD_INTERVAL;
            start
        };
        tokio::time::sleep_until(start.into()).await;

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

        // A file that cannot be read is shown as damaged but not stored, so a
        // later parser gets to download it again.
        if let Err(e) = SavedCourse::from_bytes(&course) {
            warn!("Not storing course {course_code}, it cannot be read: {e}");
            return Ok(Some(course));
        }

        sqlx::query("INSERT INTO courses (code, serialized_bytes) VALUES ($1, $2)")
            .bind(course_code.to_string())
            .bind(&course)
            .execute(&self.db)
            .await
            .map_err(database)?;
        Ok(Some(course))
    }

    /// Adds the stored courses `loaded` has not seen yet, in batches of
    /// [`INDEX_BATCH`], and returns how many it looked at. Courses are never
    /// changed once stored, so a seen code is not read again.
    pub async fn extend_index(&self, loaded: &mut LoadedIndex) -> Result<usize, Error> {
        let seen: Vec<String> = loaded.seen.iter().cloned().collect();
        let codes: Vec<(String,)> = sqlx::query_as(
            "SELECT code FROM courses WHERE code <> ALL($1) ORDER BY created_at, code",
        )
        .bind(&seen)
        .fetch_all(&self.db)
        .await
        .map_err(database)?;
        let codes: Vec<String> = codes.into_iter().map(|(c,)| c).collect();
        for batch in codes.chunks(INDEX_BATCH) {
            let mut rows: Vec<(String, Vec<u8>, Option<String>)> = sqlx::query_as(
                "SELECT code, serialized_bytes, to_char(created_at, 'YYYY-MM-DD') \
                 FROM courses WHERE code = ANY($1)",
            )
            .bind(batch)
            .fetch_all(&self.db)
            .await
            .map_err(database)?;
            // Keep the stored order, which the query above does not promise.
            let position: HashMap<&str, usize> = batch
                .iter()
                .enumerate()
                .map(|(i, c)| (c.as_str(), i))
                .collect();
            rows.sort_by_key(|(code, _, _)| position.get(code.as_str()).copied());
            let mut taken = std::mem::take(loaded);
            taken = tokio::task::spawn_blocking(move || {
                for (code, bytes, added) in rows {
                    taken.add(&code, &bytes, added);
                }
                taken
            })
            .await
            .context(IndexTaskSnafu)?;
            *loaded = taken;
        }
        if !codes.is_empty() {
            info!(
                "Parts index holds {} courses, {} new",
                loaded.index.len(),
                codes.len()
            );
        }
        Ok(codes.len())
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
    /// Marbles that are not lost: they reach a finish, set others free, stay
    /// where the course ends, or wait in a piece for others.
    pub done: usize,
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
            done: runs
                .iter()
                .filter(|(_, r)| r.outcome == Outcome::Released || r.ends_on_purpose() || r.waits())
                .count(),
            complete: runs.iter().any(|(_, r)| r.ends_on_purpose()),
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
    /// Every code offered to [`LoadedIndex::add`], kept or not and as stored,
    /// so a refresh reads only courses stored since.
    pub seen: std::collections::HashSet<String>,
}

impl LoadedIndex {
    /// Adds a stored course. Courses that do not parse, or whose parts do
    /// not map to physical pieces, are left out.
    /// A course that cannot be read, or that makes the flow model panic, is
    /// left out instead of failing the whole index.
    pub fn add(&mut self, code: &str, bytes: &[u8], added: Option<String>) {
        self.seen.insert(code.to_string());
        let code = CourseCode::new(code.to_string());
        let code = code.as_str();
        let course = match SavedCourse::from_bytes(bytes) {
            Ok(course) => course,
            Err(e) => {
                info!("Skipping course '{code}' in the parts index: {e}");
                return;
            }
        };
        let facts = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            CourseFacts::of(&course, added)
        })) {
            Ok(facts) => facts,
            Err(_) => {
                warn!("Skipping course '{code}' in the parts index: the flow model panicked");
                return;
            }
        };
        if self.index.add(code, course) {
            self.facts.insert(code.to_string(), facts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(n: usize) -> Arc<Vec<u8>> {
        Arc::new(vec![0; n])
    }

    #[test]
    fn a_cached_course_is_found_again() {
        let mut cache = ByteCache::new(100);
        cache.insert("A", bytes(10));
        assert_eq!(cache.get("A").map(|b| b.len()), Some(10));
        assert!(cache.get("B").is_none());
    }

    #[test]
    fn the_least_recently_used_course_goes_first() {
        let mut cache = ByteCache::new(100);
        cache.insert("A", bytes(40));
        cache.insert("B", bytes(40));
        cache.get("A");
        cache.insert("C", bytes(40));
        assert!(cache.get("A").is_some());
        assert!(cache.get("B").is_none());
        assert!(cache.get("C").is_some());
        assert_eq!(cache.size(), 80);
    }

    #[test]
    fn a_course_larger_than_the_cache_is_not_kept() {
        let mut cache = ByteCache::new(100);
        cache.insert("A", bytes(60));
        cache.insert("B", bytes(101));
        assert!(cache.get("B").is_none());
        assert!(cache.get("A").is_some());
        assert!(cache.size() <= 100);
    }

    #[tokio::test]
    async fn dropped_requests_leave_no_lock_behind() {
        let locks: InFlightLocks = std::sync::Mutex::new(HashMap::new());
        let request = async |ms: u64| {
            let lock = locks.lock().unwrap().entry("A".into()).or_default().clone();
            let _entry = InFlight {
                entries: &locks,
                code: "A",
                lock: lock.clone(),
            };
            let _held = lock.lock().await;
            tokio::time::sleep(Duration::from_millis(ms)).await;
        };
        // One finishes, one is dropped while it holds the lock, one while it
        // waits for it.
        let limit = Duration::from_millis(20);
        let _ = tokio::join!(
            tokio::time::timeout(limit, request(500)),
            tokio::time::timeout(limit, request(500)),
            request(1),
        );
        assert!(locks.lock().unwrap().is_empty());
    }

    /// Needs a database with at least one stored course, so it runs only
    /// when `TEST_DATABASE_URL` names one.
    #[tokio::test]
    async fn parallel_requests_for_one_course_read_the_database_once() {
        let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
            eprintln!("TEST_DATABASE_URL not set, skipping");
            return;
        };
        let db = sqlx::postgres::PgPoolOptions::new()
            .connect(&url)
            .await
            .expect("test database");
        let (code,): (String,) = sqlx::query_as("SELECT code FROM courses LIMIT 1")
            .fetch_one(&db)
            .await
            .expect("a stored course");
        let repo = Arc::new(CourseRepo::new(db));
        let code = CourseCode::new(code);
        let tasks: Vec<_> = (0..3)
            .map(|_| {
                let (repo, code) = (repo.clone(), code.clone());
                tokio::spawn(async move { repo.get_course_bytes(&code, "test").await })
            })
            .collect();
        for task in tasks {
            assert!(task.await.unwrap().unwrap().is_some());
        }
        assert!(
            repo.get_course_bytes(&code, "test")
                .await
                .unwrap()
                .is_some()
        );
        assert_eq!(repo.db_reads.load(std::sync::atomic::Ordering::Relaxed), 1);
    }
}
