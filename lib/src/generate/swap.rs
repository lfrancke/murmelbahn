//! Changes a finished course so that it needs only pieces someone has.
//!
//! Every change is checked in the flow model: each marble has to take the same
//! way over the same pieces and end the same way as in the original. A course
//! whose marbles the model cannot bring to an end is not touched, because
//! nothing could be said about a change to it.

use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::Course;
use crate::app::layer::{LayerKind, TileKind};
use crate::app::placement::{PlacedTile, StraightRailLength};
use crate::app::rail::RailKind;
use crate::app::scene::{SMALL_STACKER_HEIGHT, Scene, SceneRail};
use crate::generate::catalogue::{Catalogue, Port, TileSpec};
use crate::generate::flow::{
    Board, MAX_STEP_DOWN, Outcome, Run, is_finish, local_side, neighbour, routes, world_side,
};
use crate::generate::verdict::is_start_kind;
use crate::physical::{BillOfMaterials, Element};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

mod runs;

/// Height of a stacker tower, in small stackers.
const TOWER: i32 = 14;

/// How far a rail end may sit from the exit it is attached to, in world units.
const EXIT_TOLERANCE: f32 = 0.05;

type Parts = HashMap<Element, i32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The changed course needs only pieces that are there.
    Ready,
    /// Some pieces were replaced, others are still missing.
    Partly,
    /// No missing piece could be replaced.
    Nothing,
    /// The flow model does not bring a marble of this course to an end, so no
    /// change to it can be checked.
    Unchecked,
}

/// One piece as named in the parts list or in the course.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Piece {
    Tile(TileKind),
    Part(Element),
}

#[derive(Clone, Debug, Serialize)]
pub struct Swap {
    pub from: Piece,
    /// Other pieces that go together with `from`, with their number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<(Piece, i32)>,
    /// `None` for a piece that is left out because no marble gets to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Piece>,
    /// Pieces of `from` and `to` in this swap: seven large stackers stand in
    /// for one tower.
    pub counts: [i32; 2],
    /// Position in the new scene's tiles of the piece that is there now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<usize>,
    /// The same for a rail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rail: Option<usize>,
}

pub struct Swapped {
    pub status: Status,
    pub swaps: Vec<Swap>,
    /// The changed course, or the original one without swaps.
    pub scene: Scene,
    /// The marbles of `scene`, as [`routes`] gives them.
    pub runs: Vec<(usize, Run)>,
    /// Parts `scene` needs.
    pub parts: Parts,
    /// The search ran out of time, so there may be more to replace.
    pub truncated: bool,
}

/// Parts that always do for a missing one, with how many of them one missing
/// part takes. The frontend counts by the same list, in `inventory.ts`.
const SUBSTITUTES: [(Element, &[(Element, i32)]); 4] = [
    (Element::LightStackerSmall, &[(Element::StackerSmall, 1)]),
    (Element::StackerSmall, &[(Element::LightStackerSmall, 1)]),
    (
        Element::LightStacker,
        &[
            (Element::Stacker, 1),
            (Element::LightStackerSmall, 2),
            (Element::StackerSmall, 2),
        ],
    ),
    (
        Element::Stacker,
        &[
            (Element::LightStacker, 1),
            (Element::StackerSmall, 2),
            (Element::LightStackerSmall, 2),
        ],
    ),
];

/// What `need` takes beyond `have`, after the parts that always do.
fn missing(need: &Parts, have: &Parts) -> Parts {
    let mut spare = have.clone();
    let mut short = Parts::new();
    for (part, n) in need {
        let left = spare.entry(part.clone()).or_default();
        *left -= n;
        if *left < 0 {
            short.insert(part.clone(), -*left);
            *left = 0;
        }
    }
    for (part, stand_ins) in &SUBSTITUTES {
        let Some(open) = short.get_mut(part) else {
            continue;
        };
        for (other, per) in *stand_ins {
            let left = spare.entry(other.clone()).or_default();
            let used = (*open).min(*left / per);
            *left -= used * per;
            *open -= used;
        }
    }
    short.retain(|_, n| *n > 0);
    short
}

fn total(parts: &Parts) -> i32 {
    parts.values().sum()
}

/// Pieces that hold up, power or keep marbles back for others, so their own way through says
/// nothing about whether they can go.
fn holds_others(kind: &TileKind) -> bool {
    matches!(
        kind,
        TileKind::StackerTowerClosed
            | TileKind::StackerTowerOpened
            | TileKind::DoubleBalcony
            | TileKind::LightBase
            | TileKind::KstHs5
            | TileKind::KstHs20
            | TileKind::Stacker
            | TileKind::StackerSmall
            | TileKind::StackerBatch
            | TileKind::LightStacker
            | TileKind::LightStackerSmall
            | TileKind::LightStackerBatch
            | TileKind::Queue
            | TileKind::Elevator
            | TileKind::ZiplineEnd
            | TileKind::Trigger
            | TileKind::Lever
            | TileKind::FinishTrigger
            | TileKind::None
            | TileKind::Unknown(_)
    )
}

/// SkyTrax pieces join over connectors and take no others in their place.
fn is_skytrax(kind: &TileKind) -> bool {
    format!("{kind:?}").starts_with("Kst")
}

/// The piece treats every marble the same and does nothing but let it roll
/// through.
fn is_plain(spec: &TileSpec) -> bool {
    !remembers(spec)
        && spec.launches.is_empty()
        && spec.lifts.is_empty()
        && spec.throw.is_none()
        && spec.shot.is_none()
        && spec.boost.is_none()
        && spec.bridge.is_none()
        && spec.rope.is_none()
        && spec.trampoline.is_none()
        && spec.reset_seconds.is_none()
}

/// The next marble may take another way through the piece than this one.
fn remembers(spec: &TileSpec) -> bool {
    spec.transitions.iter().any(|t| t.switch.is_some()) || serves_others(spec)
}

/// The piece keeps marbles back or sets other pieces off.
fn serves_others(spec: &TileSpec) -> bool {
    spec.hold.is_some()
        || spec.hatch.is_some()
        || !spec.releases.is_empty()
        || !spec.triggers.is_empty()
        || !spec.fires.is_empty()
}

/// Kinds that can stand in for others: plain track, plain starts and
/// finishes.
fn stand_ins(cat: &Catalogue) -> Vec<TileKind> {
    [
        TileKind::Starter,
        TileKind::Spinner,
        TileKind::Curve,
        TileKind::Cross,
        TileKind::Threeway,
        TileKind::TwoWay,
        TileKind::TwoInOneSmallCurveA,
        TileKind::TwoInOneSmallCurveB,
        TileKind::FlexibleTwoInOneA,
        TileKind::FlexibleTwoInOneB,
        TileKind::RibbonCurve,
        TileKind::CurveCrossing,
        TileKind::DoubleBigCurve,
        TileKind::DoubleSmallCurve,
        TileKind::MultiJunction,
        TileKind::StraightCurveCrossing,
        TileKind::TripleSmallCurve,
        TileKind::StraightTunnel,
        TileKind::CurveTunnel,
        TileKind::SwitchTunnel,
        TileKind::Catch,
        TileKind::Drop,
        TileKind::Spiral,
        TileKind::ThreeEntranceFunnel,
        TileKind::K2In1Slope,
        TileKind::K3In1Slope,
        TileKind::K120DoubleCurveSlope,
        TileKind::KBoomerangSlope,
        TileKind::KCrossingSlope,
        TileKind::KCurveSlope1,
        TileKind::KCurveSlope2,
        TileKind::GoalBasin,
        TileKind::GoalRail,
    ]
    .into_iter()
    .filter(|k| cat.get(k).is_some_and(is_plain))
    .collect()
}

fn rail_part(rail: &SceneRail) -> Option<Element> {
    match (&rail.kind, rail.length) {
        (RailKind::Straight, Some(StraightRailLength::Short)) => Some(Element::StraightSmall),
        (RailKind::Straight, Some(StraightRailLength::Medium)) => Some(Element::StraightMedium),
        (RailKind::Straight, Some(StraightRailLength::Long)) => Some(Element::StraightLarge),
        (RailKind::Straight, None) => None,
        (kind, _) => Element::try_from(kind).ok(),
    }
}

/// The course while it is being changed. Pieces that were left out are
/// `None`, so a piece keeps its position.
#[derive(Clone)]
struct Draft {
    tiles: Vec<Option<PlacedTile>>,
    rails: Vec<Option<SceneRail>>,
    /// Ids of the layers that are left out.
    without_layers: HashSet<i32>,
    parts: Parts,
}

impl Draft {
    fn add(&mut self, part: Element, n: i32) {
        *self.parts.entry(part).or_default() += n;
    }

    fn set_kind(&mut self, i: usize, kind: &TileKind, rotation: i32) {
        let tile = self.tiles[i].as_mut().expect("the tile is there");
        let old = std::mem::replace(&mut tile.kind, kind.clone());
        tile.rotation = rotation;
        for part in Element::elements_for_tilekind(&old) {
            self.add(part, -1);
        }
        for part in Element::elements_for_tilekind(kind) {
            self.add(part, 1);
        }
    }

    /// Gives rail `at` the length its ends now need, or `None` when no such
    /// rail exists.
    fn resize_rail(&mut self, at: usize) -> Option<()> {
        let rail = self.rails[at].as_ref()?;
        if rail.kind != RailKind::Straight {
            return None;
        }
        let before = rail_part(rail)?;
        let (_, length) = rails_like(rail)
            .into_iter()
            .find(|(k, _)| *k == RailKind::Straight)?;
        self.rails[at].as_mut()?.length = length;
        let after = rail_part(self.rails[at].as_ref()?)?;
        self.add(before, -1);
        self.add(after, 1);
        Some(())
    }

    /// The board without the pieces that were left out, and where each of its
    /// tiles is in the draft.
    fn board(&self, cat: &Catalogue) -> (Board, Vec<usize>) {
        let (ids, tiles): (Vec<usize>, Vec<PlacedTile>) = self
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(i, t)| Some((i, t.clone()?)))
            .unzip();
        let rails = self.rails.iter().flatten();
        (Board::from_pieces(&tiles, rails, cat), ids)
    }
}

/// What a marble did, for telling whether another one did the same.
type Way = (usize, usize, Vec<(usize, bool)>, Outcome, String);

fn ways(runs: &[(usize, Run)], ids: &[usize]) -> Vec<Way> {
    runs.iter()
        .map(|(start, run)| {
            (
                ids[*start],
                run.sequence,
                run.steps.iter().map(|s| (ids[s.tile], s.flight)).collect(),
                run.outcome,
                run.stop
                    .as_ref()
                    .map(|s| format!("{:?}", std::mem::discriminant(s)))
                    .unwrap_or_default(),
            )
        })
        .collect()
}

fn finishing(runs: &[(usize, Run)]) -> usize {
    runs.iter().filter(|(_, r)| r.ends_on_purpose()).count()
}

fn lost(runs: &[(usize, Run)]) -> usize {
    runs.len() - finishing(runs)
}

/// A tile a marble is on, with the world sides it comes in and leaves by.
type Through = (usize, Option<u8>, Option<u8>);

struct Search<'a> {
    scene: &'a Scene,
    cat: &'a Catalogue,
    have: &'a Parts,
    /// The marbles of the original course.
    ways: Vec<Way>,
    /// Whether each marble stays in a piece that works once and was used up.
    spent: Vec<bool>,
    /// The way of each marble, for those without the piece they stay in.
    steps: Vec<Vec<Through>>,
    /// Marbles that do not come to an end under each of
    /// [`Catalogue::worse`].
    lost: Vec<usize>,
    /// Pieces some marble gets to.
    passed: HashSet<usize>,
    /// Pieces a thrown marble lands on.
    landed_on: HashSet<usize>,
    /// Marbles may come other ways than the simulated ones: one of those
    /// passes a piece that may send the next one elsewhere, or the model loses
    /// one.
    varies: bool,
    /// Ids of pieces that others stand on.
    holders: HashSet<i32>,
    deadline: Option<Instant>,
    cancel: Option<&'a AtomicBool>,
}

impl Search<'_> {
    fn out_of_time(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
            || self.cancel.is_some_and(|c| c.load(Ordering::Relaxed))
    }

    fn short(&self, draft: &Draft) -> Parts {
        missing(&draft.parts, self.have)
    }

    /// Less is missing in `next` than `short`, and more of nothing.
    fn helps(&self, next: &Draft, short: &Parts) -> bool {
        let left = self.short(next);
        total(&left) < total(short)
            && left
                .iter()
                .all(|(part, n)| short.get(part).is_some_and(|before| n <= before))
    }

    /// Every marble does what it did in the original on the pieces that are
    /// left, and no more are lost if the pieces run worse than the app's.
    fn runs_the_same(&self, draft: &Draft) -> bool {
        let (board, ids) = draft.board(self.cat);
        let after = ways(&routes(&board, self.cat), &ids);
        let mut after = after.iter().peekable();
        for (was, spent) in self.ways.iter().zip(&self.spent) {
            let mut was = was.clone();
            let last = was.2.last().map(|(tile, _)| *tile);
            was.2.retain(|(tile, _)| draft.tiles[*tile].is_some());
            // A marble that stayed in a used-up piece may go on without it.
            // The model leaves it out where it does the same as one before.
            let freed = *spent && last.is_some_and(|tile| draft.tiles[tile].is_none());
            let same = |now: &&Way| {
                if freed {
                    (now.0, now.1) == (was.0, was.1)
                        && now.2.starts_with(&was.2)
                        && now.3 == Outcome::Finished
                } else {
                    **now == was
                }
            };
            if after.next_if(same).is_none() && !freed {
                return false;
            }
        }
        after.next().is_none()
            && Catalogue::worse()
                .iter()
                .zip(&self.lost)
                .all(|(cat, before)| lost(&routes(&board, cat)) <= *before)
    }

    /// The simulated marbles tell whether a stand-in for the piece works.
    fn can_check(&self, i: usize, kind: &TileKind) -> bool {
        self.cat
            .get(kind)
            .is_some_and(|spec| is_plain(spec) || self.passed.contains(&i) && !serves_others(spec))
            && !self.landed_on.contains(&i)
    }

    /// Something stands on the piece or hangs in its cell above it.
    fn carries(&self, draft: &Draft, i: usize) -> bool {
        let tile = &self.scene.tiles[i];
        tile.retainer.is_some_and(|r| self.holders.contains(&r))
            || self
                .scene
                .pillars
                .iter()
                .any(|p| p.cell == tile.cell && p.lower >= tile.level)
            || draft
                .tiles
                .iter()
                .flatten()
                .any(|t| t.cell == tile.cell && t.level > tile.level && t.stackers > 0)
    }

    /// The column under the piece is made of light stackers.
    fn is_lit(&self, holder: i32) -> bool {
        self.scene
            .tiles
            .iter()
            .any(|t| t.retainer == Some(holder) && t.kind == TileKind::LightBase)
    }

    /// Tile `i` replaced by `kind`, turned to `rotation`, with its rails moved
    /// to the exits of the new piece. `None` when a rail would hang in the
    /// air, a level way to a neighbour would get a step higher than a small
    /// stacker, or later marbles that come another way would find no way on.
    fn put(&self, draft: &Draft, i: usize, kind: &TileKind, rotation: i32) -> Option<Draft> {
        let tile = draft.tiles[i].as_ref()?;
        let old = self.cat.get(&tile.kind)?;
        let new = self.cat.get(kind)?;
        let cell = (tile.cell[0], tile.cell[1]);
        let base = tile.level as f32 * SMALL_STACKER_HEIGHT;
        let olds = |side| exit_heights(old, tile.rotation, base, side);
        let news = |side| exit_heights(new, rotation, base, side);

        let mut next = draft.clone();
        next.set_kind(i, kind, rotation);
        let mut railed = HashSet::new();
        for (at, rail) in draft.rails.iter().enumerate() {
            let Some(rail) = rail else { continue };
            for (n, end) in rail.ends.iter().enumerate() {
                let (true, Some(point)) = (end.cell == tile.cell, end.point) else {
                    continue;
                };
                let side = end.side.rem_euclid(6) as u8;
                if nearest(&olds(side), point[1], EXIT_TOLERANCE).is_none() {
                    continue;
                }
                railed.insert(side);
                let reach = SMALL_STACKER_HEIGHT + EXIT_TOLERANCE;
                let y = nearest(&news(side), point[1], reach)?;
                if (y - point[1]).abs() > EXIT_TOLERANCE {
                    next.rails[at].as_mut()?.ends[n].point.as_mut()?[1] = y;
                    next.resize_rail(at)?;
                }
            }
        }

        // The simulated marbles get over a small step the way they come.
        // Others may come from below it.
        let ledge = if self.varies {
            0.0
        } else {
            SMALL_STACKER_HEIGHT
        } + EXIT_TOLERANCE;
        let mut open = railed.clone();
        for side in (0..6).filter(|s| !railed.contains(s)) {
            let beyond = neighbour(cell, side);
            let next_to = draft.tiles.iter().flatten();
            for other in next_to.filter(|t| (t.cell[0], t.cell[1]) == beyond) {
                let Some(spec) = self.cat.get(&other.kind) else {
                    continue;
                };
                let base = other.level as f32 * SMALL_STACKER_HEIGHT;
                for y in exit_heights(spec, other.rotation, base, (side + 3) % 6) {
                    let step = (MAX_STEP_DOWN as f32 + 0.5) * SMALL_STACKER_HEIGHT;
                    if nearest(&olds(side), y, step).is_some() {
                        open.insert(side);
                    }
                    let level = |heights: &[f32]| nearest(heights, y, EXIT_TOLERANCE).is_some();
                    if level(&olds(side))
                        && !news(side).is_empty()
                        && nearest(&news(side), y, ledge).is_none()
                    {
                        return None;
                    }
                }
            }
        }
        if !self.varies {
            return Some(next);
        }
        let covered = old.transitions.iter().all(|t| {
            // The port of the new piece where this one is, or `None` for a
            // side with nothing there.
            let turned = |p: Port| match p {
                Port::Side(s) => {
                    let side = world_side(s, tile.rotation);
                    open.contains(&side)
                        .then(|| Port::Side(local_side(side, rotation)))
                }
                other => Some(other),
            };
            let (Some(from), Some(to)) = (turned(t.from), turned(t.to)) else {
                return true;
            };
            new.transitions.iter().any(|n| n.from == from && n.to == to)
        });
        covered.then_some(next)
    }
}

/// World heights of a piece's exits over one world side.
fn exit_heights(spec: &TileSpec, rotation: i32, base: f32, side: u8) -> Vec<f32> {
    let local = local_side(side, rotation);
    let at = spec.exits.iter().filter(|e| e.side == local);
    at.map(|e| base + e.height).collect()
}

fn nearest(heights: &[f32], y: f32, within: f32) -> Option<f32> {
    let off = |h: &f32| (h - y).abs();
    let best = heights
        .iter()
        .copied()
        .min_by(|a, b| off(a).total_cmp(&off(b)))?;
    (off(&best) <= within).then_some(best)
}

/// Changes `course` so that it needs as few pieces beyond `have` as possible.
/// The search stops at `deadline` or once `cancel` is set and returns what it
/// has by then.
pub fn swap_missing(
    course: &Course,
    have: &BillOfMaterials,
    deadline: Option<Instant>,
    cancel: Option<&AtomicBool>,
) -> Swapped {
    let bill = AppBillOfMaterials::from(course);
    let scene = Scene::from_course(course);
    let parts = BillOfMaterials::known_parts(&bill);
    let known = bill.unknown_tiles() == 0;
    change(scene, parts, known, &have.elements, deadline, cancel)
}

/// [`swap_missing`] for a scene that needs `parts`. `known` is false when it
/// has pieces without a known part.
fn change(
    scene: Scene,
    parts: Parts,
    known: bool,
    have: &Parts,
    deadline: Option<Instant>,
    cancel: Option<&AtomicBool>,
) -> Swapped {
    let cat = Catalogue::shared();
    let board = Board::from_scene(&scene);
    let runs = routes(&board, cat);

    let unchanged = |scene: Scene, runs, parts, status| Swapped {
        status,
        swaps: Vec::new(),
        scene,
        runs,
        parts,
        truncated: false,
    };
    if finishing(&runs) == 0 || !known {
        return unchanged(scene, runs, parts, Status::Unchecked);
    }
    if missing(&parts, have).is_empty() {
        return unchanged(scene, runs, parts, Status::Ready);
    }

    let ids: Vec<usize> = (0..scene.tiles.len()).collect();
    let passed: HashSet<usize> = runs
        .iter()
        .flat_map(|(s, r)| r.steps.iter().map(|x| x.tile).chain([*s]))
        .collect();
    let search = Search {
        scene: &scene,
        cat,
        have,
        ways: ways(&runs, &ids),
        spent: runs.iter().map(|(_, r)| r.spent).collect(),
        steps: runs
            .iter()
            .map(|(_, r)| {
                let went = &r.steps[..r.steps.len() - usize::from(r.spent)];
                went.iter().map(|s| (s.tile, s.entered, s.left)).collect()
            })
            .collect(),
        lost: Catalogue::worse()
            .iter()
            .map(|c| lost(&routes(&board, c)))
            .collect(),
        landed_on: runs
            .iter()
            .flat_map(|(_, r)| r.steps.windows(2))
            .filter(|pair| pair[0].flight)
            .map(|pair| pair[1].tile)
            .collect(),
        varies: finishing(&runs) < runs.len()
            || passed
                .iter()
                .any(|&i| cat.get(&scene.tiles[i].kind).is_none_or(remembers)),
        passed,
        holders: scene.tiles.iter().map(|t| t.holder).collect(),
        deadline,
        cancel,
    };
    let mut draft = Draft {
        tiles: scene.tiles.iter().cloned().map(Some).collect(),
        rails: scene.rails.iter().cloned().map(Some).collect(),
        without_layers: HashSet::new(),
        parts,
    };
    let mut swaps = Vec::new();
    // Replacing comes first, so a piece is left out only where nothing else
    // helps. A second round uses pieces the first one set free.
    for _ in 0..2 {
        let before = total(&search.short(&draft));
        replace_tiles(&search, &mut draft, &mut swaps);
        replace_rails(&search, &mut draft, &mut swaps);
        runs::replace_runs(&search, &mut draft, &mut swaps);
        replace_towers(&search, &mut draft, &mut swaps);
        leave_out(&search, &mut draft, &mut swaps);
        let after = total(&search.short(&draft));
        if after == 0 || after == before {
            break;
        }
    }
    let left = total(&search.short(&draft));
    let truncated = left > 0 && search.out_of_time();
    let status = match (swaps.is_empty(), left) {
        (true, _) => Status::Nothing,
        (false, 0) => Status::Ready,
        (false, _) => Status::Partly,
    };

    // Positions in the draft become positions in the scene without the pieces
    // that were left out.
    let place = |there: Vec<bool>| -> Vec<Option<usize>> {
        let mut next = 0;
        there
            .into_iter()
            .map(|t| {
                t.then(|| {
                    next += 1;
                    next - 1
                })
            })
            .collect()
    };
    let tile_at = place(draft.tiles.iter().map(Option::is_some).collect());
    let rail_at = place(draft.rails.iter().map(Option::is_some).collect());
    for swap in &mut swaps {
        swap.tile = swap.tile.and_then(|i| tile_at[i]);
        swap.rail = swap.rail.and_then(|i| rail_at[i]);
    }
    let mut changed = scene;
    changed
        .layers
        .retain(|l| !draft.without_layers.contains(&l.id));
    changed.replace_pieces(
        draft.tiles.into_iter().flatten().collect(),
        draft.rails.into_iter().flatten().collect(),
    );
    let runs = routes(&Board::from_scene(&changed), cat);
    draft.parts.retain(|_, n| *n > 0);
    Swapped {
        status,
        swaps,
        scene: changed,
        runs,
        parts: draft.parts,
        truncated,
    }
}

/// Notes that tile `i` is replaced or left out. A piece that was replaced
/// before stays one swap.
fn record(swaps: &mut Vec<Swap>, i: usize, from: &TileKind, to: Option<Piece>) {
    let earlier = swaps
        .iter()
        .position(|s| s.tile == Some(i) && matches!(s.from, Piece::Tile(_)))
        .map(|at| swaps.remove(at).from);
    let from = earlier.unwrap_or_else(|| Piece::Tile(from.clone()));
    if to.as_ref() != Some(&from) {
        swaps.push(Swap {
            from,
            also: Vec::new(),
            counts: [1, i32::from(to.is_some())],
            to,
            tile: Some(i),
            rail: None,
        });
    }
}

fn replace_tiles(search: &Search, draft: &mut Draft, swaps: &mut Vec<Swap>) {
    let kinds = stand_ins(search.cat);
    for i in 0..draft.tiles.len() {
        let short = search.short(draft);
        if short.is_empty() || search.out_of_time() {
            return;
        }
        let Some(tile) = draft.tiles[i].clone() else {
            continue;
        };
        if holds_others(&tile.kind)
            || is_skytrax(&tile.kind)
            || !search.can_check(i, &tile.kind)
            || search.carries(draft, i)
            || !Element::elements_for_tilekind(&tile.kind)
                .iter()
                .any(|e| short.contains_key(e))
        {
            continue;
        }
        let start = is_start_kind(&tile.kind, search.cat);
        let finish = is_finish(&tile.kind);
        // The stand-in that leaves least missing comes first, then the one
        // most are left of.
        let mut options: Vec<(i32, i32, &TileKind)> = kinds
            .iter()
            .filter(|k| {
                **k != tile.kind && is_start_kind(k, search.cat) == start && is_finish(k) == finish
            })
            .filter_map(|k| {
                let mut next = draft.clone();
                next.set_kind(i, k, tile.rotation);
                let left = total(&search.short(&next));
                let spare = Element::elements_for_tilekind(k)
                    .iter()
                    .map(|e| search.have.get(e).unwrap_or(&0) - next.parts.get(e).unwrap_or(&0))
                    .min()?;
                search.helps(&next, &short).then_some((left, -spare, k))
            })
            .collect();
        options.sort_by_key(|(left, spare, ..)| (*left, *spare));
        'options: for (_, _, kind) in options {
            for turn in 0..6 {
                if search.out_of_time() {
                    return;
                }
                let rotation = (tile.rotation + turn).rem_euclid(6);
                let Some(next) = search.put(draft, i, kind, rotation) else {
                    continue;
                };
                if search.helps(&next, &short) && search.runs_the_same(&next) {
                    *draft = next;
                    record(swaps, i, &tile.kind, Some(Piece::Tile(kind.clone())));
                    break 'options;
                }
            }
        }
    }
}

/// Rail kinds that join the two exits `rail` joins, its own among them. The
/// drops are those the app builds the rail with.
fn rails_like(rail: &SceneRail) -> Vec<(RailKind, Option<StraightRailLength>)> {
    let (Some(a), Some(b)) = (rail.ends[0].point, rail.ends[1].point) else {
        return Vec::new();
    };
    let (dx, dy) = (
        rail.ends[1].cell[0] - rail.ends[0].cell[0],
        rail.ends[1].cell[1] - rail.ends[0].cell[1],
    );
    let distance = dx.abs().max(dy.abs()).max((dx + dy).abs());
    let straight = (rail.ends[0].side - rail.ends[1].side).rem_euclid(6) == 3
        && (dx == 0 || dy == 0 || dx + dy == 0);
    if !straight {
        return Vec::new();
    }
    let drop = a[1] - b[1];
    let steps = (drop / SMALL_STACKER_HEIGHT).abs();
    let mut out = Vec::new();
    if let Some(length) = StraightRailLength::for_level_exits(distance, drop) {
        out.push((RailKind::Straight, Some(length)));
    }
    if distance == 2 && (4.9..=7.1).contains(&steps) {
        out.push((RailKind::BernoulliSmallStraight, None));
    }
    if distance == 2 && steps <= 7.1 {
        out.push((RailKind::FlexTube180, None));
    }
    out
}

fn replace_rails(search: &Search, draft: &mut Draft, swaps: &mut Vec<Swap>) {
    for i in 0..draft.rails.len() {
        let short = search.short(draft);
        if short.is_empty() || search.out_of_time() {
            return;
        }
        let Some(rail) = draft.rails[i].clone() else {
            continue;
        };
        let Some(part) = rail_part(&rail).filter(|p| short.contains_key(p)) else {
            continue;
        };
        for (kind, length) in rails_like(&rail) {
            let other = SceneRail {
                kind,
                length,
                ends: rail.ends.clone(),
            };
            let Some(to) = rail_part(&other) else {
                continue;
            };
            let mut next = draft.clone();
            next.rails[i] = Some(other);
            next.add(part.clone(), -1);
            next.add(to.clone(), 1);
            if search.helps(&next, &short) && search.runs_the_same(&next) {
                *draft = next;
                swaps.push(Swap {
                    from: Piece::Part(part),
                    also: Vec::new(),
                    to: Some(Piece::Part(to)),
                    counts: [1, 1],
                    tile: None,
                    rail: Some(i),
                });
                break;
            }
        }
    }
}

/// Swaps a tower for the seven large stackers it is as high as, and the other
/// way round. Heights stay the same, so no marble is affected.
fn replace_towers(search: &Search, draft: &mut Draft, swaps: &mut Vec<Swap>) {
    // Walls hang between towers.
    if !search.scene.walls.is_empty() {
        return;
    }
    let mut swap = |from: Element, to: Element, counts, tile| {
        swaps.push(Swap {
            from: Piece::Part(from),
            also: Vec::new(),
            to: Some(Piece::Part(to)),
            counts,
            tile: Some(tile),
            rail: None,
        });
    };
    for i in 0..search.scene.tiles.len() {
        let short = search.short(draft);
        let Some(tile) = draft.tiles[i].clone() else {
            continue;
        };
        let pillar_here = search.scene.pillars.iter().any(|p| p.cell == tile.cell);
        if pillar_here || search.is_lit(tile.holder) {
            continue;
        }
        if tile.kind == TileKind::StackerTowerClosed {
            let on_top: Vec<usize> = (0..draft.tiles.len())
                .filter(|&j| {
                    let other = draft.tiles[j].as_ref();
                    other.is_some_and(|t| tile.retainer.is_some_and(|r| t.holder == r))
                })
                .collect();
            let &[top] = on_top.as_slice() else { continue };
            let odd = |n: i32| n % 2 == 1;
            let above = draft.tiles[top].as_ref().expect("the tile is there");
            // Two odd stacks would join their small stackers into a large one.
            if !short.contains_key(&Element::StackerTowerClosed)
                || above.cell != tile.cell
                || above.level != tile.level + TOWER + above.stackers
                || odd(tile.stackers) && odd(above.stackers)
            {
                continue;
            }
            let mut next = draft.clone();
            let above = next.tiles[top].as_mut().expect("the tile is there");
            above.stackers += TOWER + tile.stackers;
            above.holder = tile.holder;
            next.tiles[i] = None;
            next.add(Element::StackerTowerClosed, -1);
            next.add(Element::Stacker, TOWER / 2);
            if search.helps(&next, &short) {
                *draft = next;
                swap(
                    Element::StackerTowerClosed,
                    Element::Stacker,
                    [1, TOWER / 2],
                    top,
                );
            }
        } else if tile.stackers >= TOWER && short.contains_key(&Element::Stacker) {
            let mut next = draft.clone();
            next.tiles[i].as_mut().expect("the tile is there").stackers -= TOWER;
            next.tiles.push(Some(PlacedTile {
                kind: TileKind::StackerTowerClosed,
                level: tile.level - tile.stackers,
                stackers: 0,
                rotation: 0,
                retainer: None,
                ..tile
            }));
            next.add(Element::Stacker, -TOWER / 2);
            next.add(Element::StackerTowerClosed, 1);
            if search.helps(&next, &short) {
                *draft = next;
                swap(
                    Element::Stacker,
                    Element::StackerTowerClosed,
                    [TOWER / 2, 1],
                    i,
                );
            }
        }
    }
}

/// Leaves out missing pieces no marble can get to.
fn leave_out(search: &Search, draft: &mut Draft, swaps: &mut Vec<Swap>) {
    // Where a marble is lost, waits or may go another way next time, a piece
    // without a marble may still have a purpose.
    let started: HashSet<usize> = search.ways.iter().map(|w| w.0).collect();
    let all_known = draft.tiles.iter().enumerate().all(|(i, t)| {
        t.as_ref().is_none_or(|t| {
            holds_others(&t.kind)
                || search.cat.get(&t.kind).is_some()
                    && (!is_start_kind(&t.kind, search.cat) || started.contains(&i))
        })
    });
    if search.varies || !all_known {
        return;
    }
    for i in 0..search.scene.tiles.len() {
        let short = search.short(draft);
        if short.is_empty() || search.out_of_time() {
            return;
        }
        let Some(tile) = draft.tiles[i].clone() else {
            continue;
        };
        if search.passed.contains(&i)
            || holds_others(&tile.kind)
            || search.carries(draft, i)
            || search.is_lit(tile.holder)
        {
            continue;
        }
        let mut next = draft.clone();
        next.tiles[i] = None;
        for part in Element::elements_for_tilekind(&tile.kind) {
            next.add(part, -1);
        }
        next.add(Element::Stacker, -(tile.stackers / 2));
        next.add(Element::StackerSmall, -(tile.stackers % 2));
        // Rails to the piece would hang in the air.
        let held = next.rails.iter().flatten().any(|r| {
            r.ends.iter().any(|e| {
                e.cell == tile.cell
                    && e.point.is_none_or(|p| {
                        let above = p[1] - tile.level as f32 * SMALL_STACKER_HEIGHT;
                        (-EXIT_TOLERANCE..1.5).contains(&above)
                    })
            })
        });
        if !held
            && next.parts.values().all(|n| *n >= 0)
            && search.helps(&next, &short)
            && search.runs_the_same(&next)
        {
            *draft = next;
            record(swaps, i, &tile.kind, None);
        }
    }
    let empty = |draft: &Draft, id: i32| !draft.tiles.iter().flatten().any(|t| t.holder == id);
    if !search.scene.pillars.is_empty() {
        return;
    }
    for layer in &search.scene.layers {
        if layer.kind == LayerKind::BaseLayerPiece
            && !draft.without_layers.contains(&layer.id)
            && search.short(draft).contains_key(&Element::BaseLayer)
            && empty(draft, layer.id)
        {
            draft.without_layers.insert(layer.id);
            draft.add(Element::BaseLayer, -1);
            swaps.push(Swap {
                from: Piece::Part(Element::BaseLayer),
                also: Vec::new(),
                to: None,
                counts: [1, 0],
                tile: None,
                rail: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::course::SavedCourse;
    use crate::generate::{Settings, generate_with};
    use crate::physical::{Inventory, SetRepo};

    fn stock(set: &str) -> BillOfMaterials {
        let mut sets = SetRepo::new();
        sets.read_directory(concat!(env!("CARGO_MANIFEST_DIR"), "/../data/sets"))
            .expect("sets load");
        let inventory = Inventory {
            sets: HashMap::from([(set.to_string(), 1)]),
            extra_elements: HashMap::new(),
        };
        BillOfMaterials::from_inventory(&inventory, &sets).expect("the set exists")
    }

    fn courses() -> Vec<SavedCourse> {
        let settings = Settings::for_target(15);
        generate_with(&stock("starter"), &[], 5, settings, None, None)
            .expect("a course")
            .courses
            .into_iter()
            .map(|c| c.course)
            .collect()
    }

    fn parts_of(course: &Course) -> Parts {
        let parts = BillOfMaterials::known_parts(&AppBillOfMaterials::from(course));
        parts.into_iter().filter(|(_, n)| *n > 0).collect()
    }

    #[test]
    fn a_course_with_all_its_pieces_stays_as_it_is() {
        for course in courses() {
            let have = BillOfMaterials {
                elements: parts_of(&course.course),
            };
            let result = swap_missing(&course.course, &have, None, None);
            assert_eq!(result.status, Status::Ready);
            assert!(result.swaps.is_empty());
        }
    }

    /// Takes every kind of piece away in turn, with a whole other set to
    /// replace it from.
    #[test]
    fn a_changed_course_runs_like_the_original_and_lacks_less() {
        let mut ready = 0;
        for course in courses() {
            let course = &course.course;
            let need = parts_of(course);
            let marbles = routes(&Board::from_course(course), Catalogue::shared());
            for part in need.keys() {
                let mut have = need.clone();
                for (extra, n) in stock("starter_xxl").elements {
                    *have.entry(extra).or_default() += n;
                }
                have.insert(part.clone(), 0);
                let before = missing(&need, &have);
                let have = BillOfMaterials { elements: have };
                let result = swap_missing(course, &have, None, None);
                let after = missing(&result.parts, &have.elements);
                assert_eq!(finishing(&result.runs), finishing(&marbles), "{part:?}");
                assert_eq!(
                    result.status,
                    match (result.swaps.is_empty(), after.is_empty()) {
                        (_, true) => Status::Ready,
                        (true, false) => Status::Nothing,
                        (false, false) => Status::Partly,
                    }
                );
                assert!(result.swaps.is_empty() || total(&after) < total(&before));
                assert!(after.keys().all(|p| p == part), "{part:?}: {after:?}");
                for swap in &result.swaps {
                    if let (Some(i), Some(Piece::Tile(kind))) = (swap.tile, &swap.to) {
                        assert_eq!(&result.scene.tiles[i].kind, kind);
                    }
                }
                ready += usize::from(!result.swaps.is_empty() && after.is_empty());
            }
        }
        assert!(ready > 0, "no piece could be replaced");
    }

    #[test]
    fn a_course_no_marble_finishes_is_not_judged() {
        let mut course = courses().remove(0).course;
        let Course::SkyTrax(empty) = &mut course else {
            panic!("the generator writes the newest format");
        };
        empty.layers.clear();
        let have = BillOfMaterials {
            elements: HashMap::new(),
        };
        let result = swap_missing(&course, &have, None, None);
        assert_eq!(result.status, Status::Unchecked);
    }

    #[test]
    fn stackers_stand_in_for_each_other_as_on_the_course_page() {
        let need = HashMap::from([(Element::Stacker, 3), (Element::StackerSmall, 1)]);
        let have = HashMap::from([(Element::Stacker, 1), (Element::StackerSmall, 4)]);
        let left = missing(&need, &have);
        assert_eq!(left, HashMap::from([(Element::Stacker, 1)]));
    }

    /// A scene of `tiles`, each on level 0 with its stackers.
    fn scene(tiles: &[(TileKind, [i32; 2], i32, i32)]) -> Scene {
        let mut scene = Scene::from_course(&courses()[0].course);
        scene.layers.clear();
        let tiles = tiles
            .iter()
            .map(|(kind, cell, level, rotation)| PlacedTile {
                kind: kind.clone(),
                cell: *cell,
                level: *level,
                stackers: *level,
                rotation: *rotation,
                retainer: None,
                holder: 0,
            })
            .collect();
        scene.replace_pieces(tiles, Vec::new());
        scene
    }

    /// The scene changed for someone with rails who has none of `without`.
    fn changed(scene: Scene, without: Element) -> Swapped {
        let mut need = Parts::new();
        for tile in &scene.tiles {
            for part in Element::elements_for_tilekind(&tile.kind) {
                *need.entry(part).or_default() += 1;
            }
            *need.entry(Element::Stacker).or_default() += tile.stackers / 2;
            *need.entry(Element::StackerSmall).or_default() += tile.stackers % 2;
        }
        let mut have = need.clone();
        have.extend([
            (Element::StraightSmall, 1),
            (Element::StraightMedium, 1),
            (Element::StraightLarge, 1),
        ]);
        have.insert(without, 0);
        change(scene, need, true, &have, None, None)
    }

    fn transfers(first_level: i32) -> Scene {
        scene(&[
            (TileKind::DomeStarter, [0, 0], first_level, 4),
            (TileKind::Transfer, [1, 0], 4, 1),
            (TileKind::Transfer, [2, 0], 2, 1),
            (TileKind::Transfer, [3, 0], 0, 1),
            (TileKind::GoalBasin, [4, 0], 8, 1),
        ])
    }

    #[test]
    fn one_rail_takes_the_place_of_three_transfers() {
        let result = changed(transfers(14), Element::Transfer);
        assert_eq!(result.status, Status::Ready);
        let [swap] = result.swaps.as_slice() else {
            panic!("{:?}", result.swaps);
        };
        assert_eq!(swap.from, Piece::Tile(TileKind::Transfer));
        assert_eq!(swap.to, Some(Piece::Part(Element::StraightLarge)));
        assert_eq!((swap.counts, swap.rail), ([3, 1], Some(0)));
        assert_eq!(result.scene.tiles.len(), 2);
        assert_eq!(result.parts.get(&Element::Stacker), Some(&11));
    }

    #[test]
    fn a_rail_does_not_go_through_what_stands_in_its_way() {
        let mut blocked = transfers(14);
        let mut tiles = blocked.tiles.clone();
        tiles.push(PlacedTile {
            kind: TileKind::Curve,
            level: 15,
            stackers: 0,
            ..tiles[2].clone()
        });
        blocked.replace_pieces(tiles, Vec::new());
        assert_eq!(changed(blocked, Element::Transfer).status, Status::Nothing);
    }

    #[test]
    fn a_tile_that_marbles_cross_stays() {
        let one_way = [
            (TileKind::DomeStarter, [-1, 0], 0, 4),
            (TileKind::Cross, [0, 0], 0, 1),
            (TileKind::GoalBasin, [1, 0], 0, 1),
        ];
        let result = changed(scene(&one_way), Element::Cross);
        assert_eq!(result.status, Status::Ready);
        assert_eq!(
            result.swaps[0].to,
            Some(Piece::Part(Element::StraightSmall))
        );

        let crossing = [
            (TileKind::DomeStarter, [0, -2], 0, 3),
            (TileKind::StraightTunnel, [0, -1], 0, 0),
            (TileKind::GoalBasin, [0, 1], 0, 0),
        ];
        let both: Vec<_> = one_way.into_iter().chain(crossing).collect();
        let result = changed(scene(&both), Element::Cross);
        assert_eq!(finishing(&result.runs), 2);
        assert_eq!(result.status, Status::Nothing);
    }

    /// Two curves after its transfers a marble hops onto a trampoline. Off a
    /// rail it would come too fast and fly past. Skipped without the corpus.
    #[test]
    fn a_rail_that_makes_a_marble_too_fast_is_refused() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/test-data/EF3O4NS73G.course"
        );
        if !std::path::Path::new(path).exists() {
            eprintln!("{path} not present, skipping");
            return;
        }
        let course = SavedCourse::from_path(path).expect("corpus course").course;
        let mut have = parts_of(&course);
        *have.entry(Element::StraightLarge).or_default() += 1;
        have.insert(Element::Transfer, 0);
        let have = BillOfMaterials { elements: have };
        let result = swap_missing(&course, &have, None, None);
        assert_eq!(result.status, Status::Nothing);
    }
}
