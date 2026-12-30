//! Motifs: short runs of pieces the search lays as one move, so a course
//! gets the arcs, S-bends and straights human builders use instead of one
//! random curve after another.
//!
//! A motif lists its pieces with the way each turns the marble, relative to
//! rolling straight on: `-2`, `-1`, `1` or `2` sixths of a turn, `0` for
//! straight through. Its mirror turns every piece the other way. Each piece
//! goes onto the neighbour cell unless the step asks for a rail, or goes down
//! and a rail is left to take the slope.

use crate::app::layer::TileKind;
use crate::generate::build::{Builder, Open, PATH_TILES};

/// One piece of a motif.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub kind: TileKind,
    /// Sixths of a turn the piece sends the marble, see the module docs.
    pub turn: i8,
    /// Small stackers the piece stands below the one before.
    pub drop: i32,
    /// Rail pieces between the piece and the one before, 0 for neighbours.
    pub rail: usize,
}

#[derive(Debug)]
pub(crate) struct Motif {
    pub steps: &'static [Step],
}

impl Motif {
    /// Whether the motif has a mechanism, a piece that is neither track nor
    /// finish.
    pub(crate) fn mechanism(&self) -> bool {
        self.steps.iter().any(|s| {
            !PATH_TILES.contains(&s.kind)
                && !matches!(s.kind, TileKind::GoalBasin | TileKind::GoalRail)
        })
    }
}

const fn curve(turn: i8, drop: i32) -> Step {
    Step {
        kind: TileKind::Curve,
        turn,
        drop,
        rail: 0,
    }
}

/// A mechanism: it leaves the marble where its own rules say (a drop's
/// catch, a cascade's top, a cannon's far side, a splash's three exits), so
/// its turn is not used.
const fn action(kind: TileKind, drop: i32) -> Step {
    Step {
        kind,
        turn: 0,
        drop,
        rail: 0,
    }
}

const fn straight(kind: TileKind, drop: i32, rail: usize) -> Step {
    Step {
        kind,
        turn: 0,
        drop,
        rail,
    }
}

/// The library. Mined runs from saved courses: same-turn curve runs on one
/// level (circles and half circles), mixed S-bends, a straight through a
/// crossing between rails, a half circle into a finish.
pub(crate) const MOTIFS: &[Motif] = &[
    // half circle
    Motif {
        steps: &[curve(1, 0), curve(1, 0), curve(1, 1)],
    },
    // quarter arc
    Motif {
        steps: &[curve(1, 0), curve(1, 1)],
    },
    // s-bend
    Motif {
        steps: &[curve(1, 0), curve(-1, 1)],
    },
    // long s-bend
    Motif {
        steps: &[curve(1, 0), curve(1, 0), curve(-1, 1), curve(-1, 0)],
    },
    // hairpin
    Motif {
        steps: &[curve(2, 0), curve(1, 1)],
    },
    // crossing straight
    Motif {
        steps: &[
            straight(TileKind::Cross, 1, 1),
            straight(TileKind::Cross, 1, 1),
        ],
    },
    // rail run
    Motif {
        steps: &[
            Step {
                kind: TileKind::Curve,
                turn: 1,
                drop: 2,
                rail: 2,
            },
            Step {
                kind: TileKind::Curve,
                turn: -1,
                drop: 2,
                rail: 2,
            },
        ],
    },
    // cannon relay: the marble stops in a cannon, the shot marble runs a
    // short arc into a second cannon, which shoots the next one on
    Motif {
        steps: &[
            action(TileKind::Cannon, 0),
            curve(1, 0),
            curve(1, 0),
            curve(-1, 1),
            action(TileKind::Cannon, 0),
        ],
    },
    // cascade lift between two curves: buys height back mid-course
    Motif {
        steps: &[curve(1, 0), action(TileKind::Cascade, 0), curve(-1, 0)],
    },
    // splash fan-out: an arc high above a splash, which lets three marbles go
    Motif {
        steps: &[curve(1, 0), action(TileKind::Splash, 0)],
    },
    // goal hook
    Motif {
        steps: &[
            curve(1, 0),
            curve(1, 0),
            Step {
                kind: TileKind::GoalBasin,
                turn: 0,
                drop: 0,
                rail: 0,
            },
        ],
    },
];

/// Lays `motif` (mirrored when `mirror`) from `open`. Returns the open ends
/// after it, or `None` when a piece does not fit; `b` is then left half
/// built and the caller drops it.
pub(crate) fn lay(b: &mut Builder, open: &Open, motif: &Motif, mirror: bool) -> Option<Vec<Open>> {
    let mut at = open.clone();
    let mut ends = Vec::new();
    for (i, step) in motif.steps.iter().enumerate() {
        if step.drop > at.height {
            return None;
        }
        let ledge = step.rail == 0 && step.drop > 0;
        let reach = (1..=3)
            .filter(|length| ledge && b.has_rail(*length))
            .find_map(|length| b.reach(&at, length, step.drop))
            .or_else(|| b.reach(&at, step.rail, step.drop))?;
        let turn = if mirror { -step.turn } else { step.turn };
        let finish =
            step.turn == 0 && matches!(step.kind, TileKind::GoalBasin | TileKind::GoalRail);
        let mechanism = !PATH_TILES.contains(&step.kind) && !finish;
        b.want_exit =
            (!finish && !mechanism).then(|| (at.side as i32 + turn as i32).rem_euclid(6) as u8);
        let placed = b.put_on(&at, &reach, &step.kind);
        b.want_exit = None;
        let more = placed.ok()?;
        if i + 1 == motif.steps.len() {
            ends = more;
            break;
        }
        if mechanism {
            // A motif goes on after a mechanism only along a single track.
            let [next] = <[Open; 1]>::try_from(more).ok()?;
            at = next;
            continue;
        }
        let want = (at.side as i32 + turn as i32).rem_euclid(6) as u8;
        at = more.into_iter().find(|o| o.side == want)?;
    }
    Some(ends)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::build::{
        MORE_PLATE_POSITIONS, PLATE_POSITIONS, PlannedTile, Support, into_plan, new_builder,
    };
    use crate::generate::catalogue::{Catalogue, Port};
    use crate::generate::flow::world_side;
    use crate::generate::verify;
    use crate::physical::{BillOfMaterials, Inventory, SetRepo};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn stock() -> BillOfMaterials {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("sets load");
        let inventory = Inventory {
            sets: [("pro_starter_giant", 1), ("starter_xxl", 1)]
                .iter()
                .map(|(s, n)| (s.to_string(), *n))
                .collect(),
            extra_elements: HashMap::new(),
        };
        BillOfMaterials::from_inventory(&inventory, &repo).expect("known sets")
    }

    /// Lays `motif` after a starter and ends it in a finish, trying a few
    /// starting cells, turns and heights; true when one such course passes
    /// the generator's final check.
    fn runs(motif: &Motif, mirror: bool) -> bool {
        let cat = Catalogue::shared();
        let stock = stock();
        let positions: Vec<_> = PLATE_POSITIONS
            .iter()
            .chain(MORE_PLATE_POSITIONS.iter())
            .copied()
            .collect();
        for cell in [(2, 2), (3, 1), (8, -2), (1, 6)] {
            for rotation in 0..6 {
                for height in [4, 6, 9] {
                    let Some(mut b) = new_builder(cat, &stock.elements, &[], 1, &positions) else {
                        continue;
                    };
                    let spec = cat.get(&TileKind::Starter).expect("starter");
                    let Port::Side(out) = spec.next(Port::Outside, 0)[0].to else {
                        continue;
                    };
                    if !b.free(cell) || !b.take_tile(&TileKind::Starter, height, Support::Stackers)
                    {
                        continue;
                    }
                    b.taken.insert(cell);
                    b.tiles.push(PlannedTile {
                        cell,
                        kind: TileKind::Starter,
                        rotation,
                        height,
                        support: Support::Stackers,
                        layer: None,
                    });
                    let open = Open {
                        tile: 0,
                        cell,
                        side: world_side(out, rotation),
                        height,
                        level_run: 0,
                        depth: 0,
                        adjacent_only: false,
                    };
                    let Some(ends) = lay(&mut b, &open, motif, mirror) else {
                        continue;
                    };
                    let mut ok = true;
                    for end in &ends {
                        let placed = (0..=2.min(end.height)).any(|drop| {
                            b.reach(end, 0, drop)
                                .is_some_and(|r| b.put_on(end, &r, &TileKind::GoalBasin).is_ok())
                        });
                        ok &= placed;
                    }
                    if ok && verify(into_plan(b), cat, &stock, 1).is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[test]
    fn every_motif_runs_both_ways() {
        for (i, motif) in MOTIFS.iter().enumerate() {
            for mirror in [false, true] {
                assert!(
                    runs(motif, mirror),
                    "motif {i} (mirror {mirror}) never runs"
                );
            }
        }
    }
}
