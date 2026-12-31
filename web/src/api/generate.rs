use crate::AppState;
use crate::download_guard::client_key;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use metrics::counter;
use murmelbahn_lib::app::BillOfMaterials as AppBillOfMaterials;
use murmelbahn_lib::app::course::SavedCourse;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::build::placeable_kinds;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Run, routes};
use murmelbahn_lib::generate::{GenerateError, Generation, Settings, generate_with};
use murmelbahn_lib::physical::{BillOfMaterials, Element, Inventory, SetRepo};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::warn;

/// Bumped whenever the generator, its checks or the flow model change what a
/// given set of parameters produces, so old permalinks are recognisable. The
/// golden test below fails when the output changes without a bump.
pub const GENERATOR_VERSION: u32 = 15;

/// Version whose links still give the same courses unless the stock has a
/// double balcony.
const WITHOUT_BALCONIES: u32 = 14;
/// Version whose links still give the same courses unless the stock has a
/// double balcony or the inventory one of [`RECOUNTED_SETS`].
const SAME_FOR_OTHER_SETS: u32 = 13;
/// Sets whose pieces were counted differently in [`SAME_FOR_OTHER_SETS`].
const RECOUNTED_SETS: [&str; 3] = ["starter_race", "action_elevation", "go_rotative"];

/// Most suggestions one request returns.
const SUGGESTIONS: usize = 3;
/// Generations running at the same time unless GENERATE_CONCURRENCY says
/// otherwise; each keeps one CPU core busy.
const DEFAULT_CONCURRENCY: usize = 1;
/// Longest a generation may run. The search counts its work in steps so links
/// reproduce, and this is only a safety net that returns its best courses so
/// far.
pub(super) const BUDGET: Duration = Duration::from_secs(3);
/// Safety net for the two biggest sizes. They take up to about 2.5 s on one
/// core of a desktop CPU, and a shared server core can be twice as slow. A
/// result cut short by the net is marked truncated and never cached.
const BIG_BUDGET: Duration = Duration::from_secs(6);
/// Tokens one client gets per minute, refilled continuously. A request costs
/// [`Size::tokens`].
const REQUESTS_PER_MINUTE: f64 = 6.0;
/// Bytes of results kept in memory; identical requests are answered from here.
/// A big course is over 100 KB, and the server shares 256 MB with the frontend.
const CACHE_BYTES: usize = 8 * 1024 * 1024;
/// Counted per result on top of key and body, for the map and the allocator.
const CACHE_ENTRY_OVERHEAD: usize = 256;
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
    Xl,
    Xxl,
}

impl Size {
    /// Tiles the search aims for. Its step budget follows from it.
    fn target(self) -> usize {
        match self {
            Size::Small => 15,
            Size::Medium => 35,
            Size::Large => 70,
            Size::Xl => 140,
            Size::Xxl => 220,
        }
    }

    /// Rate-limit tokens a request of this size costs: the big sizes keep a
    /// core busy several times as long.
    fn tokens(self) -> f64 {
        match self {
            Size::Xl => 3.0,
            Size::Xxl => 5.0,
            _ => 1.0,
        }
    }

    /// Whether this size runs in its own slot, so big requests never keep
    /// the small ones waiting.
    fn big(self) -> bool {
        matches!(self, Size::Xl | Size::Xxl)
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
    /// Links made before generator version 9 name an engine. They open with
    /// the current generator, like any link from an older version.
    #[serde(default, skip_serializing)]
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
pub(super) struct Marble {
    pub(super) start: usize,
    pub(super) run: Run,
}

#[derive(Serialize)]
struct GenerateResponse {
    version: u32,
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

/// Error body: a machine-readable reason, a sentence, and the piece the
/// reason is about so the frontend can name it.
#[derive(Debug, Serialize)]
pub(super) struct ApiError {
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
    pub(super) fn new(status: StatusCode, error: &'static str, message: impl Into<String>) -> Self {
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
    bytes: usize,
    tick: u64,
}

fn cache_cost(key: &str, body: &[u8]) -> usize {
    key.len() + body.len() + CACHE_ENTRY_OVERHEAD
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
        let cost = cache_cost(&key, &body);
        if cost > CACHE_BYTES {
            return;
        }
        self.remove(&key);
        while self.bytes + cost > CACHE_BYTES
            && let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
        {
            self.remove(&oldest);
        }
        self.bytes += cost;
        self.entries.insert(key, (body, self.tick));
    }

    fn remove(&mut self, key: &str) {
        if let Some((body, _)) = self.entries.remove(key) {
            self.bytes -= cache_cost(key, &body);
        }
    }
}

/// Limits and cache for the generate endpoint, shared by all requests.
pub struct GenerateLimits {
    running: Arc<Semaphore>,
    /// One slot for the big sizes, apart from `running`.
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

    pub(super) fn cached(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        let mut cache = self.cache.lock().expect("cache lock is not poisoned");
        cache.get(key)
    }

    pub(super) fn keep(&self, key: String, body: Arc<Vec<u8>>) {
        let mut cache = self.cache.lock().expect("cache lock is not poisoned");
        cache.put(key, body);
    }

    /// A slot to work in, paid for with `cost` tokens of the client, or the
    /// answer that says when to come back.
    pub(super) fn start(
        &self,
        big: bool,
        client: &str,
        cost: f64,
    ) -> Result<OwnedSemaphorePermit, ApiError> {
        let slot = if big { &self.big } else { &self.running };
        let Ok(permit) = slot.clone().try_acquire_owned() else {
            return Err(ApiError {
                retry_after: Some(5),
                ..ApiError::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "busy",
                    "The generator is busy, try again in a few seconds",
                )
            });
        };
        // The token is taken only once the request can actually run.
        self.allow(client, cost).map_err(|wait| ApiError {
            retry_after: Some(wait),
            ..ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many courses generated in a short time, try again in a moment",
            )
        })?;
        Ok(permit)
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

/// The parts an inventory adds up to, or why it is not a valid one.
pub(super) fn stock_of(inv: &InventoryParams, sets: &SetRepo) -> Result<BillOfMaterials, ApiError> {
    if inv.sets.len() > MAX_SETS {
        return Err(ApiError::bad("Too many sets"));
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
    let inventory = Inventory {
        sets: inv.sets.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        extra_elements,
    };
    let mut stock = BillOfMaterials::from_inventory(&inventory, sets)
        .map_err(|e| ApiError::bad(e.to_string()))?;
    for count in stock.elements.values_mut() {
        *count = (*count).max(0);
    }
    Ok(stock)
}

fn prepare(params: &GenerateParams, sets: &SetRepo) -> Result<Prepared, ApiError> {
    let inv = &params.inventory;
    if params.required.len() > MAX_REQUIRED {
        return Err(ApiError::bad("Too many required pieces"));
    }
    let stock = stock_of(inv, sets)?;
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
    let mut required_names: Vec<String> = params.required.clone();
    required_names.sort();
    let canonical = Canonical {
        v: GENERATOR_VERSION,
        sets: &inv.sets,
        corrections: &inv.corrections,
        required: required_names.clone(),
        seed,
        size,
    };
    let canonical_json = serde_json::to_string(&canonical).expect("parameters serialise");
    let permalink = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&GenerateParams {
            v: Some(GENERATOR_VERSION),
            inventory: inv.clone(),
            required: required_names,
            seed: Some(seed),
            size: Some(size),
            engine: None,
        })
        .expect("parameters serialise"),
    );

    let has_recounted_set = RECOUNTED_SETS.iter().any(|id| inv.sets.contains_key(*id));
    let has_balcony = stock
        .elements
        .get(&Element::DoubleBalcony)
        .is_some_and(|n| *n > 0);
    Ok(Prepared {
        code: code_for(&canonical_json),
        canonical_json,
        permalink,
        stock,
        required,
        seed,
        size,
        // An engine without a version is from before links carried one.
        requested_version: params
            .v
            .or(params.engine.map(u32::from))
            .filter(|v| *v != GENERATOR_VERSION)
            .filter(|v| match *v {
                WITHOUT_BALCONIES => has_balcony,
                SAME_FOR_OTHER_SETS => has_balcony || has_recounted_set,
                _ => true,
            }),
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
        e @ GenerateError::NoCourse { .. } => {
            ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "no_course", e.to_string())
        }
    }
}

/// Runs the generator for a prepared request, stopping early once `cancel`
/// is set.
fn run(
    prepared: &Prepared,
    deadline: Option<Instant>,
    cancel: Option<&AtomicBool>,
) -> Result<Generation, GenerateError> {
    generate_with(
        &prepared.stock,
        &prepared.required,
        prepared.seed,
        Settings::for_target(prepared.size.target()),
        deadline,
        cancel,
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
        version: GENERATOR_VERSION,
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
pub(super) struct CancelOnDrop(pub(super) Arc<AtomicBool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub(super) fn json_body(body: Arc<Vec<u8>>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.as_ref().clone(),
    )
        .into_response()
}

/// Tile kinds the generator can place, for "this piece must be included", with
/// the parts each takes so the page can tell which ones the boxes have.
pub async fn placeable() -> Response {
    if !enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(
        placeable_kinds()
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
    if let Some(body) = limits.cached(&cache_key) {
        counter!("murmelbahn.generate.cache_hits").increment(1);
        return json_body(body);
    }

    let big = prepared.size.big();
    let permit = match limits.start(big, &client_key(&headers), prepared.size.tokens()) {
        Ok(permit) => permit,
        Err(e) => return e.into_response(),
    };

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
        Ok(Err(e)) => e.into_response(),
        Ok(Ok((_, response))) => {
            let body = Arc::new(serde_json::to_vec(&response).expect("response serialises"));
            if response.truncated {
                warn!("A generation hit its safety net; not caching it");
            } else {
                limits.keep(cache_key, body.clone());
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
    fn a_taken_slot_costs_no_token() {
        let limits = GenerateLimits {
            running: Arc::new(Semaphore::new(1)),
            ..GenerateLimits::default()
        };
        let permit = limits.start(false, "client", 1.0).expect("a free slot");
        let busy = limits
            .start(false, "client", 1.0)
            .expect_err("the slot is taken");
        assert_eq!(busy.status, StatusCode::SERVICE_UNAVAILABLE);
        drop(permit);
        for _ in 1..REQUESTS_PER_MINUTE as usize {
            assert!(limits.start(false, "client", 1.0).is_ok());
        }
        let spent = limits
            .start(false, "client", 1.0)
            .expect_err("no token is left");
        assert_eq!(spent.status, StatusCode::TOO_MANY_REQUESTS);
    }

    #[test]
    fn big_sizes_cost_more_tokens() {
        let limits = GenerateLimits::default();
        let xxl = Size::Xxl.tokens();
        assert!(limits.allow("client", xxl).is_ok());
        assert!(limits.allow("client", xxl).is_err());
        assert!(limits.allow("client", Size::Small.tokens()).is_ok());
        assert!(Size::Xl.big() && !Size::Large.big());
    }

    #[test]
    fn the_cache_drops_the_least_recently_used_entry() {
        let body = Arc::new(vec![0; CACHE_BYTES / 4]);
        let mut cache = Cache::default();
        for key in ["a", "b", "c"] {
            cache.put(key.to_string(), body.clone());
        }
        assert!(cache.get("a").is_some());
        cache.put("new".to_string(), body.clone());
        assert!(cache.get("a").is_some());
        assert!(cache.get("b").is_none());
        assert!(cache.bytes <= CACHE_BYTES);

        cache.put("new".to_string(), Arc::new(vec![0; 10]));
        cache.put("huge".to_string(), Arc::new(vec![0; CACHE_BYTES]));
        assert!(cache.get("huge").is_none());
        let kept: usize = cache
            .entries
            .iter()
            .map(|(k, (b, _))| cache_cost(k, b))
            .sum();
        assert_eq!(cache.bytes, kept);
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
        let fresh = params(&[("starter", 1)], &[], 5, Size::Small);
        let prepared = prepare(&fresh, &sets()).expect("valid request");
        let json = URL_SAFE_NO_PAD
            .decode(&prepared.permalink)
            .expect("base64url");
        let back: GenerateParams = serde_json::from_slice(&json).expect("parameters");
        assert_eq!(back.v, Some(GENERATOR_VERSION));
        let mut old = params(&[("starter", 1)], &[], 5, Size::Small);
        old.v = Some(GENERATOR_VERSION - 3);
        let prepared = prepare(&old, &sets()).expect("valid request");
        assert_eq!(prepared.requested_version, Some(GENERATOR_VERSION - 3));
    }

    #[test]
    fn an_old_permalink_does_not_share_a_cached_answer_with_a_fresh_one() {
        let fresh = params(&[("starter", 1)], &[], 5, Size::Small);
        let fresh = prepare(&fresh, &sets()).expect("valid request");
        let mut old = params(&[("starter", 1)], &[], 5, Size::Small);
        old.v = Some(GENERATOR_VERSION - 3);
        let old = prepare(&old, &sets()).expect("valid request");
        assert_eq!(fresh.canonical_json, old.canonical_json);
        assert_ne!(fresh.cache_key(false), old.cache_key(false));
    }

    /// Links from the time of two engines still open and say they are old.
    #[test]
    fn links_naming_an_engine_open_as_older_ones() {
        for (v, engine) in [
            (Some(5), None),
            (Some(6), Some(5)),
            (None, Some(5)),
            (None, Some(6)),
        ] {
            let mut p = params(&[("starter", 1)], &[], 5, Size::Small);
            p.v = v;
            p.engine = engine;
            let prepared = prepare(&p, &sets()).expect("valid request");
            assert!(prepared.requested_version.is_some(), "{v:?} {engine:?}");
        }
        let fresh = params(&[("starter", 1)], &[], 5, Size::Small);
        let prepared = prepare(&fresh, &sets()).expect("valid request");
        assert_eq!(prepared.requested_version, None);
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

    #[test]
    fn older_links_are_outdated_only_where_the_courses_changed() {
        let requested_from = |version: u32, set: &str| {
            let mut old = params(&[("starter", 1), (set, 1)], &[], 1, Size::Small);
            old.v = Some(version);
            prepare(&old, &sets()).expect("valid").requested_version
        };
        let requested = |set: &str| requested_from(SAME_FOR_OTHER_SETS, set);
        for set in ["starter_xxl", "ext_skytrax", "starter_obstacle"] {
            assert_eq!(requested(set), None, "{set}");
        }
        for set in RECOUNTED_SETS {
            assert_eq!(requested(set), Some(SAME_FOR_OTHER_SETS), "{set}");
            assert_eq!(requested_from(WITHOUT_BALCONIES, set), None, "{set}");
        }
        for version in [SAME_FOR_OTHER_SETS, WITHOUT_BALCONIES] {
            assert_eq!(
                requested_from(version, "pro_starter_giant"),
                Some(version),
                "a set with double balconies"
            );
        }
    }

    #[test]
    fn a_link_that_requires_a_tip_tube_names_it() {
        let p = params(
            &[("starter_xxl", 1), ("action_tiptube", 1)],
            &["TipTube"],
            1,
            Size::Small,
        );
        let prepared = prepare(&p, &sets()).expect("valid request");
        let Err(GenerateError::CannotPlace { kind }) = run(&prepared, None, None) else {
            panic!("a course with a TipTube");
        };
        assert_eq!(kind, TileKind::TipTube);
    }

    /// Courses the generator gives for fixed parameters. When this fails,
    /// the generator's output changed: bump GENERATOR_VERSION so old links
    /// say they were made with an older generator, then update the hashes.
    #[test]
    fn output_matches_its_version() {
        const GOLDEN: [(u32, &str); 8] = [
            (15, "41caaa9b9382b140"),
            (15, "ce9bafa5f39de443"),
            (15, "76c0dc2801ddcf68"),
            (15, "d7a04c1867d9e82c"),
            (15, "c4166161b8ed2f35"),
            (15, "b6224e4fd4c0bd8b"),
            (15, "eabd42d796f7edc0"),
            (15, "ef8d780e71e0cbc5"),
        ];
        let cases = [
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
            params(
                &[("starter", 1), ("ext_skytrax", 1)],
                &["KstGtDrop"],
                6,
                Size::Medium,
            ),
            params(&[("action_m_skytrax", 1)], &[], 7, Size::Small),
            params(&[("pro_starter_giant", 1)], &[], 8, Size::Small),
        ];
        let repo = sets();
        let mut actual = Vec::new();
        for case in &cases {
            actual.push(digest_of(&prepare(case, &repo).expect("valid request")));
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
