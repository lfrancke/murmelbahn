//! Small layouts that show what one piece does: something that feeds it a
//! marble and a finish wherever a marble comes out. Only the layout is
//! stored, in `data/piece_demos.json`; the marbles' ways come from the flow
//! model every time, so a demo always shows what the simulation does.
//! `lib/examples/piece_demos.rs` searches for the layouts.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::app::layer::{LayerKind, TileKind};
use crate::app::placement::{PlacedTile, SIDE_OFFSETS, StraightRailLength};
use crate::app::rail::RailKind;
use crate::app::scene::{SMALL_STACKER_HEIGHT, Scene, SceneLayer, SceneRail};
use crate::generate::catalogue::Catalogue;
use crate::generate::flow::{Board, Run, routes};

const DEMOS: &str = include_str!("../../../data/piece_demos.json");

/// Cells of a base plate, from its own cell.
const PLATE: [(i32, i32); 27] = crate::generate::build::PLATE_SLOTS;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DemoTile {
    pub kind: TileKind,
    pub cell: [i32; 2],
    pub level: i32,
    pub rotation: i32,
}

/// A rail between two tiles, by index, and the world sides it leaves them at.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DemoRail {
    pub kind: RailKind,
    pub from: usize,
    pub from_side: i32,
    pub to: usize,
    pub to_side: i32,
}

/// The piece on show is the first tile, or the first rail when there is one
/// and `rail` is set.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Demo {
    pub tiles: Vec<DemoTile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rails: Vec<DemoRail>,
}

/// Every stored demo, by tile or rail kind name.
pub fn demos() -> &'static BTreeMap<String, Demo> {
    static ALL: OnceLock<BTreeMap<String, Demo>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(DEMOS).expect("data/piece_demos.json is valid"))
}

impl Demo {
    /// The layout as a scene on as many base plates as it needs, and the way
    /// of every marble in it.
    pub fn play(&self) -> (Scene, Vec<(usize, Run)>) {
        self.on(self.plates())
    }

    /// The way of every marble.
    pub fn runs(&self) -> Vec<(usize, Run)> {
        self.on(Vec::new()).1
    }

    fn on(&self, plates: Vec<SceneLayer>) -> (Scene, Vec<(usize, Run)>) {
        let catalogue = Catalogue::shared();
        // Stackers under a tile reach down to the tile below it in its cell,
        // or to the plate.
        let below = |t: &DemoTile| {
            self.tiles
                .iter()
                .filter(|o| o.cell == t.cell && o.level < t.level)
                .map(|o| o.level + 1)
                .max()
                .unwrap_or(0)
        };
        let tiles: Vec<PlacedTile> = self
            .tiles
            .iter()
            .map(|t| PlacedTile {
                kind: t.kind.clone(),
                cell: t.cell,
                level: t.level,
                stackers: (t.level - below(t)).max(0),
                rotation: t.rotation,
                retainer: None,
                holder: 0,
            })
            .collect();
        let rails = self
            .rails
            .iter()
            .map(|r| {
                let point = |tile: usize, side: i32| {
                    let t = &self.tiles[tile];
                    let local = (side + t.rotation).rem_euclid(6) as u8;
                    let exit = catalogue
                        .get(&t.kind)
                        .and_then(|s| s.exit(local))
                        .map_or(0.27, |e| e.height);
                    (
                        t.cell,
                        side.rem_euclid(6),
                        t.level as f32 * SMALL_STACKER_HEIGHT + exit,
                    )
                };
                let (a, b) = (point(r.from, r.from_side), point(r.to, r.to_side));
                let cells = (a.0[0] - b.0[0]).abs().max((a.0[1] - b.0[1]).abs());
                SceneRail::between(
                    r.kind.clone(),
                    matches!(r.kind, RailKind::Straight).then_some(match cells {
                        ..=2 => StraightRailLength::Short,
                        3 => StraightRailLength::Medium,
                        _ => StraightRailLength::Long,
                    }),
                    a,
                    b,
                )
            })
            .collect();
        let scene = Scene::from_pieces(plates, tiles, rails);
        let runs = routes(&Board::from_scene(&scene), catalogue);
        (scene, runs)
    }

    /// Base plates under every tile, on the lattice plates join up in.
    fn plates(&self) -> Vec<SceneLayer> {
        let holds = |plate: (i32, i32), cell: [i32; 2]| {
            PLATE.contains(&(cell[0] - plate.0, cell[1] - plate.1))
        };
        // Shift the lattice so that one plate holds as much as possible.
        // Of those that need as few plates, take the one with the most plate
        // around the pieces.
        let mut best: Option<(usize, Vec<(i32, i32)>)> = None;
        for origin in PLATE {
            let mut plates: Vec<(i32, i32)> = Vec::new();
            for t in &self.tiles {
                if plates.iter().any(|p| holds(*p, t.cell)) {
                    continue;
                }
                'search: for a in -4..=4 {
                    for b in -6..=6 {
                        let plate = (-origin.0 - 6 * a, -origin.1 + 3 * a + 5 * b);
                        if holds(plate, t.cell) {
                            plates.push(plate);
                            break 'search;
                        }
                    }
                }
            }
            let covered = self
                .tiles
                .iter()
                .all(|t| plates.iter().any(|p| holds(*p, t.cell)));
            let around = self
                .tiles
                .iter()
                .flat_map(|t| SIDE_OFFSETS.map(|(q, r)| [t.cell[0] + q, t.cell[1] + r]))
                .filter(|c| plates.iter().any(|p| holds(*p, *c)))
                .count();
            if covered
                && best.as_ref().is_none_or(|(a, b)| {
                    plates.len() < b.len() || (plates.len() == b.len() && around > *a)
                })
            {
                best = Some((around, plates));
            }
        }
        best.map(|(_, plates)| plates)
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(i, p)| SceneLayer {
                id: i as i32,
                kind: LayerKind::BaseLayerPiece,
                cell: [p.0, p.1],
                lower: -1,
                upper: 0,
            })
            .collect()
    }
}

/// What a demo is worth: whether every marble ends on purpose or sets others
/// free, and the different ways marbles take out of tile `piece`.
pub fn shows(runs: &[(usize, Run)], piece: usize) -> (bool, HashMap<(u8, usize), usize>) {
    use crate::generate::flow::Outcome;
    let good = !runs.is_empty()
        && runs
            .iter()
            .all(|(_, r)| r.ends_on_purpose() || r.outcome == Outcome::Released);
    let mut ways = HashMap::new();
    for (_, run) in runs {
        for (i, step) in run.steps.iter().enumerate() {
            if step.tile == piece
                && let Some(side) = step.left
            {
                let next = run.steps.get(i + 1).map_or(piece, |s| s.tile);
                *ways.entry((side, next)).or_default() += 1;
            }
        }
    }
    (good, ways)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::flow::Outcome;

    /// A change to the flow model that breaks a demo has to be answered with
    /// a new layout: `cargo run --release -p murmelbahn-lib --example
    /// piece_demos`.
    #[test]
    fn every_demo_plays_to_its_end() {
        assert!(demos().len() > 80, "only {} demos", demos().len());
        for (name, demo) in demos() {
            let runs = demo.runs();
            let (good, _) = shows(&runs, 0);
            assert!(good, "{name}: {runs:?}");
            if demo.rails.is_empty() {
                assert!(
                    runs.iter()
                        .any(|(_, r)| r.steps.iter().any(|s| s.tile == 0)),
                    "{name}: no marble passes the piece"
                );
            }
        }
    }

    fn ways_out(kind: &str) -> usize {
        let runs = demos()[kind].runs();
        shows(&runs, 0).1.len()
    }

    #[test]
    fn demos_show_what_sets_a_piece_apart() {
        for (kind, ways) in [
            ("Splash", 2),
            ("Volcano", 3),
            ("SwitchLeft", 2),
            ("SwitchRight", 2),
            ("MixerOffsetExits", 3),
            ("Splitter", 2),
            ("Starter", 3),
        ] {
            assert!(ways_out(kind) >= ways, "{kind}: {}", ways_out(kind));
        }
        for (kind, leaving) in [
            ("TipTube", 3),
            ("CarouselSameExits", 2),
            ("CarouselOffsetExits", 2),
        ] {
            let runs = demos()[kind].runs();
            let sent_on = runs
                .iter()
                .flat_map(|(_, r)| &r.steps)
                .filter(|s| s.waits.is_some_and(|w| w.until.is_some()))
                .count();
            assert_eq!(sent_on, leaving, "{kind}");
        }
        for kind in ["Cannon", "Volcano", "Splash", "ZiplineStart"] {
            let runs = demos()[kind].runs();
            assert!(runs.iter().any(|(_, r)| r.outcome == Outcome::Released));
            assert!(runs.iter().any(|(_, r)| r.released_by.is_some()));
        }
    }
}
