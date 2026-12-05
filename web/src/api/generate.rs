use crate::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use metrics::counter;
use murmelbahn_lib::app::BillOfMaterials as AppBillOfMaterials;
use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::generate::build::placeable_kinds;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, Run, routes};
use murmelbahn_lib::generate::{GenerateError, generate_all};
use murmelbahn_lib::physical::{BillOfMaterials, Element, Inventory};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tracing::warn;

/// Bumped whenever the generator, its checks or the flow model change what a
/// given set of parameters produces, so old permalinks are recognisable.
pub const GENERATOR_VERSION: u32 = 1;

/// Most suggestions one request returns.
const SUGGESTIONS: usize = 3;
/// Generations running at the same time; each keeps one CPU core busy.
const CONCURRENT: usize = 2;
/// Longest a request waits for its result. 3000 attempts take well under a
/// second; the deadline guards against slow machines and large inventories.
const BUDGET: Duration = Duration::from_secs(3);
/// Requests one client may start per minute, refilled continuously.
const REQUESTS_PER_MINUTE: f64 = 6.0;
const MAX_SETS: usize = 100;
const MAX_SET_COUNT: i32 = 20;
const MAX_REQUIRED: usize = 12;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    /// Tiles the builder aims for and layouts it tries. The attempt count is
    /// fixed per size rather than time-bound, so the same parameters always
    /// give the same courses.
    fn plan(self) -> (usize, u64) {
        match self {
            Size::Small => (8, 3000),
            Size::Medium => (12, 3000),
            Size::Large => (18, 3000),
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
    pub inventory: InventoryParams,
    #[serde(default)]
    pub required: Vec<String>,
    pub seed: Option<u64>,
    pub size: Option<Size>,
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
    /// Our own code for this course.
    code: String,
    scene: Scene,
    marbles: Vec<Marble>,
    /// Physical parts the course needs.
    parts: HashMap<Element, i32>,
    /// The course in the GraviTrax app's save format, base64 encoded.
    app_file: String,
}

#[derive(Serialize)]
struct Marble {
    start: usize,
    run: Run,
}

#[derive(Serialize)]
struct GenerateResponse {
    version: u32,
    /// Shared prefix of the suggestions' codes, derived from the parameters.
    code: String,
    /// The parameters with the seed and size filled in, base64url encoded
    /// JSON, as used in permalinks.
    params: String,
    seed: u64,
    size: Size,
    courses: Vec<Suggestion>,
    /// Layouts tried and why the others were rejected.
    attempts: u64,
    rejected: BTreeMap<String, usize>,
}

#[derive(Serialize)]
struct Placeable {
    kind: TileKind,
}

/// Limits for the generate endpoint, shared by all requests.
pub struct GenerateLimits {
    running: Arc<Semaphore>,
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
}

impl Default for GenerateLimits {
    fn default() -> Self {
        GenerateLimits {
            running: Arc::new(Semaphore::new(CONCURRENT)),
            buckets: Mutex::new(HashMap::new()),
        }
    }
}

impl GenerateLimits {
    /// Takes a token from the client's bucket, or says when to come back.
    fn allow(&self, client: &str) -> Result<(), u64> {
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
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            Err(((1.0 - *tokens) * 60.0 / REQUESTS_PER_MINUTE).ceil() as u64)
        }
    }
}

fn bad(message: impl Into<String>) -> Response {
    (StatusCode::BAD_REQUEST, message.into()).into_response()
}

/// Our own course code for a set of canonical parameters: "MB" and the
/// first characters of their hash, in a base32 alphabet without look-alikes.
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

fn client_key(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Tile kinds the generator can place, for "this piece must be included".
pub async fn placeable() -> impl IntoResponse {
    Json(
        placeable_kinds()
            .into_iter()
            .map(|kind| Placeable { kind })
            .collect::<Vec<_>>(),
    )
}

/// Generates up to three courses from an inventory.
pub async fn generate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(params): Json<GenerateParams>,
) -> Response {
    counter!("murmelbahn.generate.requests").increment(1);
    if let Err(wait) = state.generate_limits.allow(&client_key(&headers)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [("retry-after", wait.to_string())],
            "Too many courses generated in a short time, try again in a moment",
        )
            .into_response();
    }

    // Validate before doing any work.
    let inv = &params.inventory;
    if inv.sets.len() > MAX_SETS || params.required.len() > MAX_REQUIRED {
        return bad("Too many sets or required pieces");
    }
    for (id, count) in &inv.sets {
        if !state.sets_repo.sets.contains_key(id) {
            return bad(format!("Unknown set [{id}]"));
        }
        if !(1..=MAX_SET_COUNT).contains(count) {
            return bad(format!(
                "Set count for [{id}] must be between 1 and {MAX_SET_COUNT}"
            ));
        }
    }
    let mut extra_elements = HashMap::new();
    for (part, count) in &inv.corrections {
        let Ok(element) = serde_json::from_value::<Element>(serde_json::json!(part)) else {
            return bad(format!("Unknown part [{part}]"));
        };
        if count.abs() > 1000 {
            return bad(format!("Correction for [{part}] is too large"));
        }
        extra_elements.insert(element, *count);
    }
    let mut required = Vec::new();
    for kind in &params.required {
        let Ok(kind) = serde_json::from_value::<TileKind>(serde_json::json!(kind)) else {
            return bad(format!("Unknown piece [{kind}]"));
        };
        required.push(kind);
    }

    let seed = params.seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64)
            ^ u64::from(std::process::id())
    });
    let size = params.size.unwrap_or(Size::Medium);
    let mut required_names: Vec<String> = params.required.clone();
    required_names.sort();
    let canonical = Canonical {
        v: GENERATOR_VERSION,
        sets: &inv.sets,
        corrections: &inv.corrections,
        required: required_names,
        seed,
        size,
    };
    let canonical_json = serde_json::to_string(&canonical).expect("parameters serialise");
    let code = code_for(&canonical_json);
    let permalink = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&GenerateParams {
            inventory: inv.clone(),
            required: canonical.required.clone(),
            seed: Some(seed),
            size: Some(size),
        })
        .expect("parameters serialise"),
    );

    let inventory = Inventory {
        sets: inv.sets.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        extra_elements,
    };
    let mut stock = match BillOfMaterials::from_inventory(&inventory, &state.sets_repo) {
        Ok(stock) => stock,
        Err(e) => return bad(e.to_string()),
    };
    for count in stock.elements.values_mut() {
        *count = (*count).max(0);
    }

    let Ok(permit) = state.generate_limits.running.clone().try_acquire_owned() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [("retry-after", "5")],
            "The generator is busy, try again in a few seconds",
        )
            .into_response();
    };
    let (target, attempts) = size.plan();
    let work = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        generate_all(&stock, &required, seed, attempts, target)
    });
    let generation = match tokio::time::timeout(BUDGET, work).await {
        Err(_) => {
            warn!("Generation for {code} exceeded its time budget");
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "Generating took too long, try a smaller course",
            )
                .into_response();
        }
        Ok(Err(e)) => {
            warn!("Generation task for {code} failed: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error").into_response();
        }
        Ok(Ok(Err(GenerateError::CannotPlace { kind }))) => {
            return bad(format!("The generator cannot place a {kind:?} yet"));
        }
        Ok(Ok(Err(GenerateError::NotInStock { kind }))) => {
            return bad(format!("Your boxes have no {kind:?} to spare"));
        }
        Ok(Ok(Err(e))) => return bad(e.to_string()),
        Ok(Ok(Ok(generation))) => generation,
    };

    let courses = generation
        .courses
        .iter()
        .take(SUGGESTIONS)
        .enumerate()
        .map(|(i, generated)| {
            let course = &generated.course.course;
            let scene = Scene::from_course(course);
            let marbles = routes(&Board::from_scene(&scene), Catalogue::shared())
                .into_iter()
                .map(|(start, run)| Marble { start, run })
                .collect();
            let parts = BillOfMaterials::try_from(AppBillOfMaterials::from(
                murmelbahn_lib::app::course::SavedCourse::from_bytes(&generated.bytes)
                    .expect("generated courses read back")
                    .course,
            ))
            .map(|b| b.elements)
            .unwrap_or_default();
            Suggestion {
                code: format!("{code}{}", i + 1),
                scene,
                marbles,
                parts,
                app_file: STANDARD.encode(&generated.bytes),
            }
        })
        .collect();

    Json(GenerateResponse {
        version: GENERATOR_VERSION,
        code,
        params: permalink,
        seed,
        size,
        courses,
        attempts,
        rejected: generation
            .rejected
            .iter()
            .map(|(why, n)| (format!("{why:?}"), *n))
            .collect(),
    })
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert!(limits.allow("client").is_ok());
        }
        assert!(limits.allow("client").is_err());
        assert!(limits.allow("other").is_ok());
    }
}
