//! Course generation: a tile catalogue, a marble-flow model to check courses,
//! and a builder that lays out new courses from a given inventory.
//!
//! [`generate`] and [`generate_all`] are the only ways to get a generated
//! course. Both write every candidate in the app's save format, read it back,
//! and keep it only if the parts it needs are in stock and every marble
//! reaches a finish. Checks added later belong in [`verify`], so no caller can
//! skip them.

pub mod build;
pub mod catalogue;
pub mod flow;

use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::SavedCourse;
use crate::app::write::skytrax_course_bytes;
use crate::generate::build::{Plan, build_one, to_course};
use crate::generate::catalogue::{Catalogue, Port};
use crate::generate::flow::{Board, Cell, Outcome, roll};
use crate::physical::BillOfMaterials;
use serde::Serialize;
use snafu::Snafu;
use std::collections::{BTreeMap, HashSet};

/// A course that passed every check.
pub struct GeneratedCourse {
    pub plan: Plan,
    /// The course in the app's save format.
    pub bytes: Vec<u8>,
    pub course: SavedCourse,
    /// The way of one marble per switch state, in order.
    pub marbles: Vec<Vec<MarbleStep>>,
    /// Seed of the attempt that built the course; the same seed and stock
    /// build it again.
    pub seed: u64,
}

/// One step of a marble through a generated course.
#[derive(Clone, Debug, Serialize)]
pub struct MarbleStep {
    pub cell: Cell,
    pub entered: Option<u8>,
    pub left: Option<u8>,
}

/// Why a complete layout was thrown away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum Rejection {
    /// The course could not be written in the save format.
    Write,
    /// The written course did not parse again.
    Reparse,
    /// A part has no physical element.
    UnmappedElement,
    /// The course needs parts that are not in stock.
    PartsNotOwned,
    NoStarter,
    /// A marble stops anywhere but in a finish, coming to rest included.
    MarbleDoesNotFinish,
}

/// What a run of attempts produced.
pub struct Generation {
    /// Distinct courses that passed every check, highest score first.
    pub courses: Vec<GeneratedCourse>,
    /// Attempts that ended in a complete layout.
    pub complete: usize,
    pub rejected: BTreeMap<Rejection, usize>,
}

#[derive(Debug, Snafu)]
pub enum GenerateError {
    #[snafu(display(
        "no course passed the checks in {attempts} attempts ({complete} complete layouts, rejected: {rejected:?})"
    ))]
    NoCourse {
        attempts: u64,
        complete: usize,
        rejected: BTreeMap<Rejection, usize>,
    },
}

/// Seed of attempt `attempt` in a run started from `seed`.
fn attempt_seed(seed: u64, attempt: u64) -> u64 {
    seed.wrapping_mul(1_000_003).wrapping_add(attempt)
}

/// Tries up to `attempts` layouts with about `target_tiles` tiles from `stock`
/// and returns every distinct one that passes the checks.
pub fn generate_all(
    stock: &BillOfMaterials,
    seed: u64,
    attempts: u64,
    target_tiles: usize,
) -> Generation {
    let cat = Catalogue::shared();
    let mut generation = Generation {
        courses: Vec::new(),
        complete: 0,
        rejected: BTreeMap::new(),
    };
    let mut seen = HashSet::new();
    for attempt in 0..attempts {
        let s = attempt_seed(seed, attempt);
        // Varying the size spreads the results between short and long courses.
        let target = target_tiles + (attempt as usize % 8);
        let Some(plan) = build_one(cat, &stock.elements, s, target) else {
            continue;
        };
        generation.complete += 1;
        match verify(plan, cat, stock, s) {
            Ok(course) => {
                let key: Vec<_> = course
                    .plan
                    .tiles
                    .iter()
                    .map(|t| (t.cell, format!("{:?}", t.kind), t.rotation, t.height))
                    .collect();
                if seen.insert(format!("{key:?}")) {
                    generation.courses.push(course);
                }
            }
            Err(why) => *generation.rejected.entry(why).or_default() += 1,
        }
    }
    generation
        .courses
        .sort_by_key(|c| std::cmp::Reverse(c.plan.score));
    generation
}

/// The best course out of up to `attempts` layouts, or why there was none.
pub fn generate(
    stock: &BillOfMaterials,
    seed: u64,
    attempts: u64,
    target_tiles: usize,
) -> Result<GeneratedCourse, GenerateError> {
    let generation = generate_all(stock, seed, attempts, target_tiles);
    generation
        .courses
        .into_iter()
        .next()
        .ok_or(GenerateError::NoCourse {
            attempts,
            complete: generation.complete,
            rejected: generation.rejected,
        })
}

/// Writes the plan in the save format, reads it back and checks parts and
/// marble paths.
fn verify(
    plan: Plan,
    cat: &Catalogue,
    stock: &BillOfMaterials,
    seed: u64,
) -> Result<GeneratedCourse, Rejection> {
    let (header, course) = to_course(&plan, cat);
    let bytes = skytrax_course_bytes(&header, &course).map_err(|_| Rejection::Write)?;
    let parsed = SavedCourse::from_bytes(&bytes).map_err(|_| Rejection::Reparse)?;

    let app_bom = AppBillOfMaterials::from(
        SavedCourse::from_bytes(&bytes)
            .map_err(|_| Rejection::Reparse)?
            .course,
    );
    let needed = BillOfMaterials::try_from(app_bom).map_err(|_| Rejection::UnmappedElement)?;
    if stock.subtract(&needed).any_missing() {
        return Err(Rejection::PartsNotOwned);
    }

    let board = Board::from_course(&parsed.course);
    let starter = board
        .tiles
        .iter()
        .position(|t| cat.get(&t.kind).is_some_and(|s| s.is_start()))
        .ok_or(Rejection::NoStarter)?;
    // Each marble can flip a switch, so one more marble than there are
    // switches sees every switch in both positions.
    let switches = board
        .tiles
        .iter()
        .filter(|t| format!("{:?}", t.kind).starts_with("Switch"))
        .count();
    let choices = cat
        .get(&board.tiles[starter].kind)
        .map_or(0, |s| s.next(Port::Outside, 0).len());
    for choice in 0..choices {
        let mut states = std::collections::HashMap::new();
        let runs: Vec<_> = (0..=switches)
            .map(|_| roll(&board, cat, starter, choice, &mut states))
            .collect();
        if runs.iter().all(|r| r.outcome == Outcome::Finished) {
            let marbles = runs
                .iter()
                .map(|r| {
                    r.steps
                        .iter()
                        .map(|s| MarbleStep {
                            cell: board.tiles[s.tile].cell,
                            entered: s.entered,
                            left: s.left,
                        })
                        .collect()
                })
                .collect();
            return Ok(GeneratedCourse {
                plan,
                bytes,
                course: parsed,
                marbles,
                seed,
            });
        }
    }
    Err(Rejection::MarbleDoesNotFinish)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physical::{Inventory, SetRepo};
    use std::collections::HashMap;
    use std::path::PathBuf;

    #[test]
    fn a_starter_set_course_passes_and_every_marble_finishes() {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("sets load");
        let inventory = Inventory {
            sets: HashMap::from([("starter".to_string(), 1)]),
            extra_elements: HashMap::new(),
        };
        let stock = BillOfMaterials::from_inventory(&inventory, &repo).expect("known set");

        let course = generate(&stock, 7, 400, 12).expect("a course");

        let cat = Catalogue::shared();
        let board = Board::from_course(&course.course.course);
        let starter = board
            .tiles
            .iter()
            .position(|t| cat.get(&t.kind).is_some_and(|s| s.is_start()))
            .expect("a starter");
        let finishes = (0..cat
            .get(&board.tiles[starter].kind)
            .unwrap()
            .next(Port::Outside, 0)
            .len())
            .any(|choice| {
                roll(&board, cat, starter, choice, &mut HashMap::new()).outcome == Outcome::Finished
            });
        assert!(finishes);
        assert!(!course.marbles.is_empty());
    }
}
