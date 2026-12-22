use crate::AppState;
use crate::download_guard::client_key;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use metrics::counter;
use murmelbahn_lib::app::BillOfMaterials as AppBillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::build::{placeable_kinds, placeable_kinds_v6};
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Run, routes};
use murmelbahn_lib::generate::{GenerateError, Generation, generate_all_until, v6};
use murmelbahn_lib::physical::{BillOfMaterials, Element, Inventory, SetRepo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tracing::warn;

/// Bumped whenever the generator, its checks or the flow model change what a
/// given set of parameters produces, so old permalinks are recognisable. The
/// golden test below fails when the output changes without a bump.
pub const GENERATOR_VERSION: u32 = 6;

/// Like [`GENERATOR_VERSION`], for the v6 engine. Its own golden test below
/// fails when its output changes without a bump.
pub const V6_VERSION: u32 = 8;

/// Most suggestions one request returns.
const SUGGESTIONS: usize = 3;
/// Generations running at the same time unless GENERATE_CONCURRENCY says
/// otherwise; each keeps one CPU core busy.
const DEFAULT_CONCURRENCY: usize = 1;
/// Longest a generation may run. v5 stops at this deadline and answers with
/// an error. v6 counts its work in steps so links reproduce, and the
/// deadline is only a safety net that returns its best courses so far.
const BUDGET: Duration = Duration::from_secs(3);
/// Safety net for v6's two biggest sizes. They take up to about 2.5 s on one
/// core of a desktop CPU, and a shared server core can be twice as slow. A
/// result cut short by the net is marked truncated and never cached.
const BIG_BUDGET: Duration = Duration::from_secs(6);
/// Tokens one client gets per minute, refilled continuously. A request costs
/// [`Size::tokens`].
const REQUESTS_PER_MINUTE: f64 = 6.0;
/// Results kept in memory; identical requests are answered from here.
const CACHE_ENTRIES: usize = 300;
const MAX_SETS: usize = 100;
const MAX_SET_COUNT: i32 = 20;
const MAX_REQUIRED: usize = 12;
/// Largest seed a JavaScript number holds exactly.
const MAX_SEED: u64 = (1 << 53) - 1;

/// Whether the generator is offered at all. GENERATOR_ENABLED=false turns
/// it off, for deploying the rest of the site first.
pub fn enabled() -> bool {
    !matches!(
        std::env::var("GENERATOR_ENABLED").as_deref(),
        Ok("0" | "false" | "off" | "no")
    )
}

/// Engine a fresh request without an `engine` field gets: 6 unless
/// GENERATOR_ENGINE says 5. Permalinks always name their engine, and a link
/// that has a version but no engine predates v6, so it stays on v5.
fn default_engine() -> u8 {
    match std::env::var("GENERATOR_ENGINE").as_deref() {
        Ok("5" | "v5") => 5,
        _ => 6,
    }
}

/// Whether responses carry the course in the app's save format. Off unless
/// GENERATE_APP_FILE is set, since generated courses reach the app only
/// through Ravensburger's share codes.
fn app_file_enabled() -> bool {
    matches!(
        std::env::var("GENERATE_APP_FILE").as_deref(),
        Ok("1" | "true" | "on" | "yes")
    )
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
    /// Only the v6 engine builds bigger courses for it; v5 treats it as
    /// large.
    Xl,
    /// Like [`Size::Xl`], bigger still.
    Xxl,
}

impl Size {
    /// Tiles the builder aims for and layouts it tries. The attempt count is
    /// fixed per size rather than time-bound, so the same parameters always
    /// give the same courses.
    fn plan(self) -> (usize, u64) {
        match self {
            Size::Small => (8, 3000),
            Size::Medium => (12, 3000),
            Size::Large | Size::Xl | Size::Xxl => (18, 3000),
        }
    }

    /// Rate-limit tokens a request of this size costs: v6's big sizes keep a
    /// core busy several times as long.
    fn tokens(self, engine: u8) -> f64 {
        match (engine, self) {
            (6, Size::Xl) => 3.0,
            (6, Size::Xxl) => 5.0,
            _ => 1.0,
        }
    }

    /// Whether v6 builds this size in its own slot, so big requests never
    /// keep the small ones waiting.
    fn big(self, engine: u8) -> bool {
        engine == 6 && matches!(self, Size::Xl | Size::Xxl)
    }

    /// Tiles the v6 engine aims for. Its extension budget follows from it.
    fn v6_target(self) -> usize {
        match self {
            Size::Small => 15,
            Size::Medium => 35,
            Size::Large => 70,
            Size::Xl => 140,
            Size::Xxl => 220,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct InventoryParams {
    #[serde(default)]
    pub sets: BTreeMap<String, i32>,
    /// Pieces added (positive) or missing (negative) on top of the sets.
    #[serde(default)]
    pub corrections: BTreeMap<String, i32>,
}

/// Everything that determines a generated course. A permalink carries
/// exactly this, and the course code is derived from it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GenerateParams {
    /// Generator version the parameters were made with; links from an older
    /// version are generated with the current one and say so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v: Option<u32>,
    pub inventory: InventoryParams,
    #[serde(default)]
    pub required: Vec<String>,
    pub seed: Option<u64>,
    pub size: Option<Size>,
    /// Generator engine, 5 or 6; see [`default_engine`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<u8>,
}

/// Parameters with every default filled in, in a stable order.
#[derive(Clone, Debug, Serialize)]
struct Canonical<'a> {
    v: u32,
    sets: &'a BTreeMap<String, i32>,
    corrections: &'a BTreeMap<String, i32>,
    required: Vec<String>,
    seed: u64,
    size: Size,
    /// Left out for v5, so v5 codes stay what they were.
    #[serde(skip_serializing_if = "Option::is_none")]
    engine: Option<u8>,
}

#[derive(Serialize)]
struct Suggestion {
    /// Reference label for this course; the permalink brings it back.
    code: String,
    scene: Scene,
    marbles: Vec<Marble>,
    /// Physical parts the course needs.
    parts: HashMap<Element, i32>,
    /// The course in the GraviTrax app's save format, base64 encoded, when
    /// GENERATE_APP_FILE is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    app_file: Option<String>,
}

#[derive(Serialize)]
struct Marble {
    start: usize,
    run: Run,
}

#[derive(Serialize)]
struct GenerateResponse {
    version: u32,
    engine: u8,
    /// Version the request's link was made with, when it is older than the
    /// current one; the courses then differ from those the link once showed.
    #[serde(skip_serializing_if = "Option::is_none")]
    requested_version: Option<u32>,
    /// Shared prefix of the suggestions' labels, derived from the parameters.
    code: String,
    /// The parameters with version, seed and size filled in, base64url
    /// encoded JSON, as used in permalinks.
    params: String,
    seed: u64,
    size: Size,
    /// The safety net stopped the search early, so the same link may show
    /// other courses another time. Such a response is not cached.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    truncated: bool,
    courses: Vec<Suggestion>,
}

#[derive(Serialize)]
struct Placeable {
    kind: TileKind,
    /// Parts one such tile takes from the boxes.
    parts: Vec<Element>,
}

#[derive(Deserialize)]
pub struct PlaceableParams {
    engine: Option<u8>,
}

/// Error body: a machine-readable reason, a sentence, and the piece the
/// reason is about so the frontend can name it.
#[derive(Debug, Serialize)]
struct ApiError {
    #[serde(skip)]
    status: StatusCode,
    error: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    piece: Option<TileKind>,
    #[serde(skip)]
    retry_after: Option<u64>,
}

impl ApiError {
    fn new(status: StatusCode, error: &'static str, message: impl Into<String>) -> Self {
        ApiError {
            status,
            error,
            message: message.into(),
            piece: None,
            retry_after: None,
        }
    }

    fn bad(message: impl Into<String>) -> Self {
        ApiError::new(StatusCode::BAD_REQUEST, "invalid", message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status;
        let retry = self.retry_after;
        let mut response = (status, Json(self)).into_response();
        if let Some(seconds) = retry {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                seconds
                    .to_string()
                    .parse()
                    .expect("a number is a header value"),
            );
        }
        response
    }
}

/// Results by canonical request, oldest dropped first.
#[derive(Default)]
struct Cache {
    entries: HashMap<String, (Arc<Vec<u8>>, u64)>,
    tick: u64,
}

impl Cache {
    fn get(&mut self, key: &str) -> Option<Arc<Vec<u8>>> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(key).map(|(body, used)| {
            *used = tick;
            body.clone()
        })
    }

    fn put(&mut self, key: String, body: Arc<Vec<u8>>) {
        self.tick += 1;
        if self.entries.len() >= CACHE_ENTRIES
            && !self.entries.contains_key(&key)
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
        {
            self.entries.remove(&oldest);
        }
        self.entries.insert(key, (body, self.tick));
    }
}

/// Limits and cache for the generate endpoint, shared by all requests.
pub struct GenerateLimits {
    running: Arc<Semaphore>,
    /// One slot for v6's big sizes, apart from `running`.
    big: Arc<Semaphore>,
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
    cache: Mutex<Cache>,
}

impl Default for GenerateLimits {
    fn default() -> Self {
        let concurrency = std::env::var("GENERATE_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|n| *n > 0)
            .unwrap_or(DEFAULT_CONCURRENCY);
        GenerateLimits {
            running: Arc::new(Semaphore::new(concurrency)),
            big: Arc::new(Semaphore::new(1)),
            buckets: Mutex::new(HashMap::new()),
            cache: Mutex::new(Cache::default()),
        }
    }
}

impl GenerateLimits {
    /// Takes `cost` tokens from the client's bucket, or says when to come
    /// back.
    fn allow(&self, client: &str, cost: f64) -> Result<(), u64> {
        let mut buckets = self.buckets.lock().expect("bucket lock is not poisoned");
        let now = Instant::now();
        // Forget idle clients so the map stays small.
        if buckets.len() > 10_000 {
            buckets.retain(|_, (_, at)| now.duration_since(*at) < Duration::from_secs(600));
        }
        let (tokens, at) = buckets
            .entry(client.to_string())
            .or_insert((REQUESTS_PER_MINUTE, now));
        *tokens = (*tokens + now.duration_since(*at).as_secs_f64() * REQUESTS_PER_MINUTE / 60.0)
            .min(REQUESTS_PER_MINUTE);
        *at = now;
        if *tokens >= cost {
            *tokens -= cost;
            Ok(())
        } else {
            Err(((cost - *tokens) * 60.0 / REQUESTS_PER_MINUTE).ceil() as u64)
        }
    }
}

/// Reference label for a set of canonical parameters: "MB" and the first
/// characters of their hash, in a base32 alphabet without look-alikes.
fn code_for(canonical: &str) -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let digest = Sha256::digest(canonical.as_bytes());
    let mut bits: u64 = u64::from_be_bytes(digest[..8].try_into().expect("8 bytes"));
    let mut code = String::from("MB");
    for _ in 0..8 {
        code.push(ALPHABET[(bits & 31) as usize] as char);
        bits >>= 5;
    }
    code
}

/// A validated request, ready to generate.
struct Prepared {
    canonical_json: String,
    code: String,
    permalink: String,
    stock: BillOfMaterials,
    required: Vec<TileKind>,
    seed: u64,
    size: Size,
    engine: u8,
    requested_version: Option<u32>,
}

impl Prepared {
    /// The answer differs by `requested_version` (the older-generator notice)
    /// and the app file, so both are part of the key.
    fn cache_key(&self, include_app_file: bool) -> String {
        format!(
            "{}|{include_app_file}|{:?}",
            self.canonical_json, self.requested_version
        )
    }
}

fn prepare(params: &GenerateParams, sets: &SetRepo) -> Result<Prepared, ApiError> {
    let inv = &params.inventory;
    if inv.sets.len() > MAX_SETS || params.required.len() > MAX_REQUIRED {
        return Err(ApiError::bad("Too many sets or required pieces"));
    }
    for (id, count) in &inv.sets {
        if !sets.sets.contains_key(id) {
            return Err(ApiError::bad(format!("Unknown set [{id}]")));
        }
        if !(1..=MAX_SET_COUNT).contains(count) {
            return Err(ApiError::bad(format!(
                "Set count for [{id}] must be between 1 and {MAX_SET_COUNT}"
            )));
        }
    }
    let mut extra_elements = HashMap::new();
    for (part, count) in &inv.corrections {
        let Ok(element) = serde_json::from_value::<Element>(serde_json::json!(part)) else {
            return Err(ApiError::bad(format!("Unknown part [{part}]")));
        };
        if count.abs() > 1000 {
            return Err(ApiError::bad(format!(
                "Correction for [{part}] is too large"
            )));
        }
        extra_elements.insert(element, *count);
    }
    let mut required = Vec::new();
    for kind in &params.required {
        let Ok(kind) = serde_json::from_value::<TileKind>(serde_json::json!(kind)) else {
            return Err(ApiError::bad(format!("Unknown piece [{kind}]")));
        };
        required.push(kind);
    }
    let seed = match params.seed {
        Some(seed) if seed > MAX_SEED => {
            return Err(ApiError::bad(format!("Seed must be at most {MAX_SEED}")));
        }
        Some(seed) => seed,
        None => {
            (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64)
                ^ u64::from(std::process::id()))
                & MAX_SEED
        }
    };
    let size = params.size.unwrap_or(Size::Medium);
    let engine = match params.engine {
        None if params.v.is_some() => 5,
        None => default_engine(),
        Some(e @ (5 | 6)) => e,
        Some(_) => return Err(ApiError::bad("Engine must be 5 or 6")),
    };
    let version = if engine == 6 {
        V6_VERSION
    } else {
        GENERATOR_VERSION
    };
    let mut required_names: Vec<String> = params.required.clone();
    required_names.sort();
    let canonical = Canonical {
        v: version,
        sets: &inv.sets,
        corrections: &inv.corrections,
        required: required_names.clone(),
        seed,
        size,
        engine: (engine != 5).then_some(engine),
    };
    let canonical_json = serde_json::to_string(&canonical).expect("parameters serialise");
    let permalink = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&GenerateParams {
            v: Some(version),
            inventory: inv.clone(),
            required: required_names,
            seed: Some(seed),
            size: Some(size),
            engine: Some(engine),
        })
        .expect("parameters serialise"),
    );

    let inventory = Inventory {
        sets: inv.sets.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        extra_elements,
    };
    let mut stock = BillOfMaterials::from_inventory(&inventory, sets)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    for count in stock.elements.values_mut() {
        *count = (*count).max(0);
    }
    Ok(Prepared {
        code: code_for(&canonical_json),
        canonical_json,
        permalink,
        stock,
        required,
        seed,
        size,
        engine,
        requested_version: params.v.filter(|v| *v != version),
    })
}

fn generation_error(e: GenerateError) -> ApiError {
    match e {
        GenerateError::CannotPlace { kind } => ApiError {
            piece: Some(kind),
            ..ApiError::new(
                StatusCode::BAD_REQUEST,
                "cannot_place",
                "The generator cannot place this piece yet",
            )
        },
        GenerateError::NotInStock { kind } => ApiError {
            piece: Some(kind),
            ..ApiError::new(
                StatusCode::BAD_REQUEST,
                "not_in_stock",
                "Your boxes have none of this piece to spare",
            )
        },
        GenerateError::TimedOut => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "timed_out",
            "Generating took too long, try a smaller course",
        ),
        e @ GenerateError::NoCourse { .. } => {
            ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "no_course", e.to_string())
        }
    }
}

/// Runs the generator for a prepared request. v6 stops early once `cancel`
/// is set.
fn run(
    prepared: &Prepared,
    deadline: Option<Instant>,
    cancel: Option<&AtomicBool>,
) -> Result<Generation, GenerateError> {
    if prepared.engine == 6 {
        // The deadline is a safety net here: v6 returns its best courses
        // so far when it hits.
        return v6::generate_with(
            &prepared.stock,
            &prepared.required,
            prepared.seed,
            v6::Settings::for_target(prepared.size.v6_target()),
            deadline,
            cancel,
        );
    }
    let (target, attempts) = prepared.size.plan();
    generate_all_until(
        &prepared.stock,
        &prepared.required,
        prepared.seed,
        attempts,
        target,
        deadline,
    )
}

/// Turns a generation into the response body.
fn respond(
    prepared: &Prepared,
    generation: &Generation,
    include_app_file: bool,
) -> Result<GenerateResponse, ApiError> {
    let mut courses = Vec::new();
    for (i, generated) in generation.courses.iter().take(SUGGESTIONS).enumerate() {
        let course = &generated.course.course;
        let parts = SavedCourse::from_bytes(&generated.bytes)
            .ok()
            .and_then(|saved| {
                BillOfMaterials::try_from(AppBillOfMaterials::from(saved.course)).ok()
            });
        // A course whose parts cannot be listed is left out rather than shown
        // as needing nothing.
        let Some(parts) = parts else {
            warn!("Skipping a generated course whose parts cannot be listed");
            continue;
        };
        let scene = Scene::from_course(course);
        let marbles = routes(&Board::from_scene(&scene), Catalogue::shared())
            .into_iter()
            .map(|(start, run)| Marble { start, run })
            .collect();
        courses.push(Suggestion {
            code: format!("{}{}", prepared.code, i + 1),
            scene,
            marbles,
            parts: parts.elements,
            app_file: include_app_file.then(|| STANDARD.encode(&generated.bytes)),
        });
    }
    if courses.is_empty() && !generation.courses.is_empty() {
        return Err(ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Internal server error",
        ));
    }
    Ok(GenerateResponse {
        version: if prepared.engine == 6 {
            V6_VERSION
        } else {
            GENERATOR_VERSION
        },
        engine: prepared.engine,
        requested_version: prepared.requested_version,
        code: prepared.code.clone(),
        params: prepared.permalink.clone(),
        seed: prepared.seed,
        size: prepared.size,
        truncated: generation.truncated,
        courses,
    })
}

/// Sets its flag when dropped.
struct CancelOnDrop(Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn json_body(body: Arc<Vec<u8>>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.as_ref().clone(),
    )
        .into_response()
}

/// Tile kinds the engine can place, for "this piece must be included", with
/// the parts each takes so the page can tell which ones the boxes have.
pub async fn placeable(Query(params): Query<PlaceableParams>) -> Response {
    if !enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let kinds = match params.engine.unwrap_or_else(default_engine) {
        5 => placeable_kinds(),
        _ => placeable_kinds_v6(),
    };
    Json(
        kinds
            .into_iter()
            .map(|kind| Placeable {
                parts: Element::elements_for_tilekind(&kind),
                kind,
            })
            .collect::<Vec<_>>(),
    )
    .into_response()
}

/// Generates up to three courses from an inventory.
pub async fn generate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(params): Json<GenerateParams>,
) -> Response {
    if !enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    counter!("murmelbahn.generate.requests").increment(1);
    let prepared = match prepare(&params, &state.sets_repo) {
        Ok(p) => p,
        Err(e) => return e.into_response(),
    };
    let include_app_file = app_file_enabled();
    let cache_key = prepared.cache_key(include_app_file);
    let limits = &state.generate_limits;
    // The same parameters always give the same courses, so a cached answer is
    // exact and costs neither work nor a rate-limit token.
    let cached = limits
        .cache
        .lock()
        .expect("cache lock is not poisoned")
        .get(&cache_key);
    if let Some(body) = cached {
        counter!("murmelbahn.generate.cache_hits").increment(1);
        return json_body(body);
    }

    let big = prepared.size.big(prepared.engine);
    let slot = if big { &limits.big } else { &limits.running };
    let Ok(permit) = slot.clone().try_acquire_owned() else {
        return ApiError {
            retry_after: Some(5),
            ..ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "busy",
                "The generator is busy, try again in a few seconds",
            )
        }
        .into_response();
    };
    // The token is taken only once the request can actually run.
    let cost = prepared.size.tokens(prepared.engine);
    if let Err(wait) = limits.allow(&client_key(&headers), cost) {
        drop(permit);
        return ApiError {
            retry_after: Some(wait),
            ..ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many courses generated in a short time, try again in a moment",
            )
        }
        .into_response();
    }

    let budget = if big { BIG_BUDGET } else { BUDGET };
    let deadline = Instant::now() + budget;
    // Set when this handler is dropped, i.e. the client went away, so the
    // search stops and frees its slot instead of running to its deadline.
    let cancel = Arc::new(AtomicBool::new(false));
    let _cancel_on_drop = CancelOnDrop(cancel.clone());
    let work = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let generation = run(&prepared, Some(deadline), Some(&cancel)).map_err(generation_error)?;
        let response = respond(&prepared, &generation, include_app_file)?;
        Ok::<_, ApiError>((prepared, response))
    });
    match work.await {
        Err(e) => {
            warn!("Generation task failed: {e}");
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "Internal server error",
            )
            .into_response()
        }
        Ok(Err(e)) => {
            if e.error == "timed_out" {
                warn!("A generation exceeded its time budget");
            }
            e.into_response()
        }
        Ok(Ok((_, response))) => {
            let body = Arc::new(serde_json::to_vec(&response).expect("response serialises"));
            if response.truncated {
                warn!("A generation hit its safety net; not caching it");
            } else {
                limits
                    .cache
                    .lock()
                    .expect("cache lock is not poisoned")
                    .put(cache_key, body.clone());
            }
            json_body(body)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn codes_are_stable_and_differ_by_parameters() {
        let a = code_for("{\"v\":1,\"seed\":1}");
        assert_eq!(a, code_for("{\"v\":1,\"seed\":1}"));
        assert_ne!(a, code_for("{\"v\":1,\"seed\":2}"));
        assert!(a.starts_with("MB"));
        assert_eq!(a.len(), 10);
    }

    #[test]
    fn a_client_runs_out_of_tokens() {
        let limits = GenerateLimits::default();
        for _ in 0..REQUESTS_PER_MINUTE as usize {
            assert!(limits.allow("client", 1.0).is_ok());
        }
        assert!(limits.allow("client", 1.0).is_err());
        assert!(limits.allow("other", 1.0).is_ok());
    }

    #[test]
    fn big_sizes_cost_more_tokens() {
        let limits = GenerateLimits::default();
        let xxl = Size::Xxl.tokens(6);
        assert!(limits.allow("client", xxl).is_ok());
        assert!(limits.allow("client", xxl).is_err());
        assert!(limits.allow("client", Size::Small.tokens(6)).is_ok());
        assert_eq!(Size::Xxl.tokens(5), 1.0);
        assert!(Size::Xl.big(6) && !Size::Xl.big(5) && !Size::Large.big(6));
    }

    #[test]
    fn the_cache_drops_the_least_recently_used_entry() {
        let mut cache = Cache::default();
        for i in 0..CACHE_ENTRIES {
            cache.put(format!("k{i}"), Arc::new(vec![]));
        }
        assert!(cache.get("k0").is_some());
        cache.put("new".to_string(), Arc::new(vec![]));
        assert!(cache.get("k0").is_some());
        assert!(cache.get("k1").is_none());
        assert_eq!(cache.entries.len(), CACHE_ENTRIES);
    }

    fn sets() -> SetRepo {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("sets load");
        repo
    }

    fn params(sets: &[(&str, i32)], required: &[&str], seed: u64, size: Size) -> GenerateParams {
        GenerateParams {
            v: None,
            inventory: InventoryParams {
                sets: sets.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
                corrections: BTreeMap::new(),
            },
            required: required.iter().map(|s| s.to_string()).collect(),
            seed: Some(seed),
            size: Some(size),
            engine: None,
        }
    }

    #[test]
    fn seeds_beyond_javascript_numbers_are_refused() {
        let p = params(&[("starter", 1)], &[], MAX_SEED + 1, Size::Small);
        assert!(prepare(&p, &sets()).is_err());
    }

    #[test]
    fn permalinks_carry_the_generator_version() {
        let mut fresh = params(&[("starter", 1)], &[], 5, Size::Small);
        fresh.engine = Some(5);
        let prepared = prepare(&fresh, &sets()).expect("valid request");
        let json = URL_SAFE_NO_PAD
            .decode(&prepared.permalink)
            .expect("base64url");
        let back: GenerateParams = serde_json::from_slice(&json).expect("parameters");
        assert_eq!(back.v, Some(GENERATOR_VERSION));
        let mut old = params(&[("starter", 1)], &[], 5, Size::Small);
        old.v = Some(GENERATOR_VERSION + 1);
        let prepared = prepare(&old, &sets()).expect("valid request");
        assert_eq!(prepared.requested_version, Some(GENERATOR_VERSION + 1));
    }

    #[test]
    fn an_old_permalink_does_not_share_a_cached_answer_with_a_fresh_one() {
        let mut fresh = params(&[("starter", 1)], &[], 5, Size::Small);
        fresh.engine = Some(5);
        let fresh = prepare(&fresh, &sets()).expect("valid request");
        let mut old = params(&[("starter", 1)], &[], 5, Size::Small);
        old.engine = Some(5);
        old.v = Some(GENERATOR_VERSION + 1);
        let old = prepare(&old, &sets()).expect("valid request");
        assert_eq!(fresh.canonical_json, old.canonical_json);
        assert_ne!(fresh.cache_key(false), old.cache_key(false));
    }

    #[test]
    fn permalinks_carry_the_engine() {
        let mut p = params(&[("starter", 1)], &[], 5, Size::Small);
        p.engine = Some(5);
        let v5 = prepare(&p, &sets()).expect("valid request");
        p.engine = Some(6);
        let v6 = prepare(&p, &sets()).expect("valid request");
        let back = |link: &str| -> GenerateParams {
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(link).expect("base64url"))
                .expect("parameters")
        };
        assert_eq!(back(&v5.permalink).engine, Some(5));
        assert_eq!(back(&v6.permalink).engine, Some(6));
        assert_eq!(back(&v6.permalink).v, Some(V6_VERSION));
        assert_ne!(v5.code, v6.code);
        p.engine = Some(7);
        assert!(prepare(&p, &sets()).is_err());
        // A link with a version but no engine was made before v6 existed.
        p.engine = None;
        p.v = Some(GENERATOR_VERSION);
        assert_eq!(prepare(&p, &sets()).expect("valid request").engine, 5);
        p.v = None;
        assert_eq!(prepare(&p, &sets()).expect("valid request").engine, 6);
        p.engine = Some(7);
        assert!(prepare(&p, &sets()).is_err());
    }

    fn digest_of(prepared: &Prepared) -> String {
        let mut hasher = Sha256::new();
        if let Ok(generation) = run(prepared, None, None) {
            for course in generation.courses.iter().take(SUGGESTIONS) {
                hasher.update(&course.bytes);
            }
        }
        hasher.finalize()[..8]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Like the v5 test below, for the v6 engine and [`V6_VERSION`].
    #[test]
    fn v6_output_matches_its_version() {
        const GOLDEN: [(u32, &str); 5] = [
            (8, "32ad60c722f35c84"),
            (8, "3c88da9c701d404d"),
            (8, "cdb1f9231fd2dcf0"),
            (8, "77cbbaf9b198baa3"),
            (8, "dd3d4ddc9c43bb32"),
        ];
        let mut cases = [
            params(&[("starter", 1)], &[], 1, Size::Small),
            params(&[("starter_xxl", 1)], &[], 2, Size::Medium),
            params(&[("starter_xxl", 1)], &["Splash"], 3, Size::Small),
            params(
                &[("starter_race", 1), ("action_volcano", 1)],
                &["Volcano"],
                4,
                Size::Medium,
            ),
            params(
                &[("starter_xxl", 1), ("pro_action_mixer", 1)],
                &["MixerOffsetExits"],
                5,
                Size::Medium,
            ),
        ];
        let repo = sets();
        let mut actual = Vec::new();
        for case in &mut cases {
            case.engine = Some(6);
            actual.push(digest_of(&prepare(case, &repo).expect("valid request")));
        }
        let expected: Vec<String> = GOLDEN
            .iter()
            .map(|(v, h)| {
                assert_eq!(*v, V6_VERSION, "bump the golden hashes with the version");
                h.to_string()
            })
            .collect();
        assert_eq!(
            actual, expected,
            "v6 output changed: bump V6_VERSION and update GOLDEN"
        );
    }

    /// Courses the generator gives for fixed parameters. When this fails,
    /// the generator's output changed: bump GENERATOR_VERSION so old links
    /// say they were made with an older generator, then update the hashes.
    #[test]
    fn generator_output_matches_its_version() {
        const GOLDEN: [(u32, &str); 5] = [
            (6, "6307ccd1de058d48"),
            (6, "2e9f39759ffaf5c3"),
            (6, "0ba3dec158fbc603"),
            (6, "56d974c8ab5a6050"),
            (6, "012507efcfc7275f"),
        ];
        let cases = [
            params(&[("starter", 1)], &[], 1, Size::Small),
            params(&[("starter", 1)], &[], 2, Size::Medium),
            params(&[("starter_xxl", 1)], &[], 3, Size::Large),
            params(&[("starter", 2)], &["Cross"], 4, Size::Medium),
            params(&[("pro_starter_vertical", 1)], &[], 5, Size::Small),
        ];
        let repo = sets();
        let mut actual = Vec::new();
        for case in &cases {
            let case = &GenerateParams {
                engine: Some(5),
                ..case.clone()
            };
            let prepared = prepare(case, &repo).expect("valid request");
            let mut hasher = Sha256::new();
            if let Ok(generation) = run(&prepared, None, None) {
                for course in generation.courses.iter().take(SUGGESTIONS) {
                    hasher.update(&course.bytes);
                }
            }
            let digest = hasher.finalize();
            actual.push(
                digest[..8]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>(),
            );
        }
        let expected: Vec<String> = GOLDEN
            .iter()
            .map(|(v, h)| {
                assert_eq!(
                    *v, GENERATOR_VERSION,
                    "bump the golden hashes with the version"
                );
                h.to_string()
            })
            .collect();
        assert_eq!(
            actual, expected,
            "generator output changed: bump GENERATOR_VERSION and update GOLDEN"
        );
    }
}
