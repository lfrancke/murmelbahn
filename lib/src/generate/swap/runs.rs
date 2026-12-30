//! A straight rail in the place of up to three tiles in a line.

use super::*;
use crate::app::picture::layer_cells;
use crate::app::scene::{EXIT_DISTANCE, SceneRailEnd, exit_point};

/// Most small stackers a straight rail goes down. Stored courses use each up
/// to these again and again, and steeper ones only here and there.
fn steepest(length: StraightRailLength) -> f32 {
    match length {
        StraightRailLength::Short => 5.0,
        StraightRailLength::Medium => 7.0,
        StraightRailLength::Long => 8.0,
    }
}

/// Small stackers between a rail and what is in the cells it passes, as
/// stored courses keep them: down to the underside of a tile, up to the
/// column of the next one, to a clear layer above, and to another rail.
const ABOVE_TILE: f32 = 3.0;
const BELOW_COLUMN: f32 = 4.0;
const BELOW_LAYER: f32 = 3.0;
const FROM_RAIL: f32 = 3.0;

/// How a marble gets through a tile of the run: in at `entry` and out at
/// `exit`, in world units.
struct Pass {
    entry: f32,
    exit: f32,
}

/// Puts rails where marbles only go straight through tiles that are missing.
pub(super) fn replace_runs(search: &Search, draft: &mut Draft, swaps: &mut Vec<Swap>) {
    for first in 0..search.scene.tiles.len() {
        for count in 1..=3 {
            let short = search.short(draft);
            if short.is_empty() || search.out_of_time() {
                return;
            }
            let Some((next, run)) = rail_for(search, draft, first, count) else {
                continue;
            };
            let missing = run.iter().any(|&i| {
                draft.tiles[i].as_ref().is_some_and(|t| {
                    Element::elements_for_tilekind(&t.kind)
                        .iter()
                        .any(|part| short.contains_key(part))
                })
            });
            if !missing || !search.helps(&next, &short) || !search.runs_the_same(&next) {
                continue;
            }
            let from = run.iter().map(|&i| original(swaps, draft, i));
            let mut counts: Vec<(Piece, i32)> = Vec::new();
            for piece in from.collect::<Vec<_>>() {
                match counts.iter_mut().find(|(p, _)| *p == piece) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((piece, 1)),
                }
            }
            counts.sort_by_key(|(_, n)| -n);
            let rail = next.rails.len() - 1;
            let to = next.rails[rail].as_ref().and_then(rail_part);
            let (from, n) = counts.remove(0);
            swaps.push(Swap {
                from,
                also: counts,
                to: to.map(Piece::Part),
                counts: [n, 1],
                tile: None,
                rail: Some(rail),
            });
            *draft = next;
            break;
        }
    }
}

/// What tile `i` is in the original. Takes back the swap that put another
/// piece there.
fn original(swaps: &mut Vec<Swap>, draft: &Draft, i: usize) -> Piece {
    let earlier = swaps
        .iter()
        .position(|s| s.tile == Some(i) && matches!(s.from, Piece::Tile(_)));
    match earlier {
        Some(at) => swaps.remove(at).from,
        None => Piece::Tile(
            draft.tiles[i]
                .as_ref()
                .expect("the tile is there")
                .kind
                .clone(),
        ),
    }
}

/// The course with a rail in the place of `count` tiles from `first` on, and
/// those tiles.
fn rail_for(
    search: &Search,
    draft: &Draft,
    first: usize,
    count: usize,
) -> Option<(Draft, Vec<usize>)> {
    // Every marble that gets to the first tile comes from one tile, goes on
    // over the same ones and leaves to one tile.
    let mut line: Option<(Vec<usize>, u8)> = None;
    for (steps, spent) in search.steps.iter().zip(&search.spent) {
        for (at, step) in steps.iter().enumerate().filter(|(_, s)| s.0 == first) {
            let Some(tiles) = steps.get(at.checked_sub(1)?..at + count + 1) else {
                if *spent {
                    continue;
                }
                return None;
            };
            let this = (tiles.iter().map(|s| s.0).collect(), step.2?);
            if *line.get_or_insert_with(|| this.clone()) != this {
                return None;
            }
        }
    }
    let (line, side) = line?;
    let (run, before, after) = (&line[1..=count], line[0], line[count + 1]);
    let back = (side + 3) % 6;
    for steps in &search.steps {
        for step in steps.iter().filter(|s| run.contains(&s.0)) {
            if (step.1, step.2) != (Some(back), Some(side)) {
                return None;
            }
        }
    }

    let tile = |i: usize| draft.tiles[i].as_ref();
    for pair in line.windows(2) {
        let (a, b) = (tile(pair[0])?, tile(pair[1])?);
        if neighbour((a.cell[0], a.cell[1]), side) != (b.cell[0], b.cell[1]) {
            return None;
        }
    }
    let passes: Vec<Pass> = run
        .iter()
        .map(|&i| pass(search, draft, i, back, side))
        .collect::<Option<_>>()?;
    let from = railable(search, tile(before)?, side, passes[0].entry)?;
    let to = railable(search, tile(after)?, back, passes[count - 1].exit)?;
    let ends = [(before, side, from), (after, back, to)].map(|(i, side, y)| {
        let cell = tile(i).expect("the tile is there").cell;
        SceneRailEnd {
            cell,
            side: i32::from(side),
            point: Some(exit_point(cell, i32::from(side), y)),
        }
    });
    let taken = draft.rails.iter().flatten().flat_map(|r| &r.ends).any(|e| {
        ends.iter().any(|mine| {
            e.cell == mine.cell && e.side.rem_euclid(6) == mine.side && near(e.point, mine.point)
        })
    });
    let distance = count as i32 + 1;
    let length = StraightRailLength::for_level_exits(distance, from - to)?;
    let fits = StraightRailLength::from_grid_distance(distance) == Some(length)
        && (from - to).abs() / SMALL_STACKER_HEIGHT <= steepest(length) + 0.1;
    if taken || !fits {
        return None;
    }

    let mut next = draft.clone();
    for &i in run {
        let tile = next.tiles[i].take()?;
        for part in Element::elements_for_tilekind(&tile.kind) {
            next.add(part, -1);
        }
        next.add(Element::Stacker, -(tile.stackers / 2));
        next.add(Element::StackerSmall, -(tile.stackers % 2));
    }
    for (n, &i) in run.iter().enumerate() {
        let along = (n + 1) as f32 / distance as f32;
        let y = (from + (to - from) * along) / SMALL_STACKER_HEIGHT;
        if !is_free(search, &next, tile(i)?.cell, y) {
            return None;
        }
    }
    let rail = SceneRail {
        kind: RailKind::Straight,
        length: Some(length),
        ends,
    };
    next.add(rail_part(&rail)?, 1);
    next.rails.push(Some(rail));
    next.parts
        .values()
        .all(|n| *n >= 0)
        .then(|| (next, run.to_vec()))
}

fn near(a: Option<[f32; 3]>, b: Option<[f32; 3]>) -> bool {
    a.zip(b)
        .is_none_or(|(a, b)| (a[1] - b[1]).abs() <= SMALL_STACKER_HEIGHT)
}

/// Heights at which marbles pass tile `i`, if it does nothing but take them
/// from `back` to `side` and nothing else needs it.
fn pass(search: &Search, draft: &Draft, i: usize, back: u8, side: u8) -> Option<Pass> {
    let tile = draft.tiles[i].as_ref()?;
    let spec = search.cat.get(&tile.kind)?;
    // The arm of a transfer hands a marble straight on, as a rail does.
    if holds_others(&tile.kind)
        || is_skytrax(&tile.kind)
        || is_start_kind(&tile.kind, search.cat)
        || is_finish(&tile.kind)
        || !(is_plain(spec) || tile.kind == TileKind::Transfer)
        || search.landed_on.contains(&i)
        || search.carries(draft, i)
        || search.is_lit(tile.holder)
    {
        return None;
    }
    let base = tile.level as f32 * SMALL_STACKER_HEIGHT;
    let exits = |side| exit_heights(spec, tile.rotation, base, side);
    let cell = (tile.cell[0], tile.cell[1]);
    let rails = draft.rails.iter().flatten().flat_map(|r| &r.ends);
    let held = rails.filter(|e| e.cell == tile.cell).any(|e| {
        e.point.is_none_or(|p| {
            nearest(&exits(e.side.rem_euclid(6) as u8), p[1], EXIT_TOLERANCE).is_some()
        })
    });
    // A marble the simulation does not show may come from another side.
    let crossed = search.varies
        && (0..6)
            .filter(|s| *s != back && *s != side && !exits(*s).is_empty())
            .any(|s| {
                let beyond = neighbour(cell, s);
                draft.tiles.iter().flatten().any(|t| {
                    (t.cell[0], t.cell[1]) == beyond
                        && search
                            .cat
                            .get(&t.kind)
                            .is_some_and(|o| o.exit(local_side((s + 3) % 6, t.rotation)).is_some())
                })
            });
    if held || crossed {
        return None;
    }
    let entry = exits(back).into_iter().reduce(f32::max)?;
    let lift = spec
        .lifts
        .iter()
        .find(|l| world_side(l.from, tile.rotation) == back);
    let exit = match lift {
        Some(lift) => base + lift.height,
        None => exits(side).into_iter().reduce(f32::min)?,
    };
    Some(Pass { entry, exit })
}

/// Height of the exit nearest to `y` that takes a rail.
fn railable(search: &Search, tile: &PlacedTile, side: u8, y: f32) -> Option<f32> {
    let spec = search.cat.get(&tile.kind)?;
    let base = tile.level as f32 * SMALL_STACKER_HEIGHT;
    let local = local_side(side, tile.rotation);
    let at = spec.exits.iter().filter(|e| e.side == local && e.railable);
    let heights: Vec<f32> = at.map(|e| base + e.height).collect();
    nearest(
        &heights,
        y,
        (MAX_STEP_DOWN as f32 + 0.5) * SMALL_STACKER_HEIGHT,
    )
}

/// A rail can pass over the middle of `cell` at `y` small stackers.
fn is_free(search: &Search, draft: &Draft, cell: [i32; 2], y: f32) -> bool {
    let tiles = draft
        .tiles
        .iter()
        .flatten()
        .filter(|t| t.cell == cell)
        .all(|t| {
            let top = match t.kind {
                TileKind::StackerTowerClosed | TileKind::StackerTowerOpened => TOWER as f32,
                _ => ABOVE_TILE,
            };
            t.level as f32 + top <= y || (t.level - t.stackers) as f32 - BELOW_COLUMN >= y
        });
    let pillars = search.scene.pillars.iter().filter(|p| p.cell == cell);
    let pillars = pillars
        .into_iter()
        .all(|p| p.upper as f32 <= y || p.lower as f32 - BELOW_COLUMN >= y);
    let layers = search.scene.layers.iter().all(|l| {
        let covered = layer_cells(&l.kind, true)
            .iter()
            .any(|(q, r)| [l.cell[0] + q, l.cell[1] + r] == cell);
        !covered || l.upper as f32 <= y || l.lower as f32 - BELOW_LAYER >= y
    });
    let rails = draft
        .rails
        .iter()
        .flatten()
        .all(|rail| over(rail, cell).is_none_or(|other| (other - y).abs() >= FROM_RAIL));
    // Walls fill the cells between two towers.
    let walls = search
        .scene
        .walls
        .iter()
        .all(|w| between(w.from, w.to, cell).is_none());
    tiles && pillars && layers && rails && walls
}

/// How far along the way from `a` to `b` the line passes near `cell`, or
/// `None` if it does not.
fn between(a: [i32; 2], b: [i32; 2], cell: [i32; 2]) -> Option<f32> {
    let at = |c: [i32; 2]| {
        let [x, _, z] = exit_point(c, 0, 0.0);
        (x, z)
    };
    let ((ax, az), (bx, bz), (x, z)) = (at(a), at(b), at(cell));
    let (dx, dz) = (bx - ax, bz - az);
    let along = ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz).max(f32::EPSILON);
    let off = (x - ax - along * dx).hypot(z - az - along * dz);
    (a != cell && b != cell && (0.0..=1.0).contains(&along) && off < EXIT_DISTANCE).then_some(along)
}

/// Height of a rail over `cell`, in small stackers.
fn over(rail: &SceneRail, cell: [i32; 2]) -> Option<f32> {
    let [a, b] = &rail.ends;
    let along = between(a.cell, b.cell, cell)?;
    let (from, to) = (a.point?[1], b.point?[1]);
    Some((from + (to - from) * along) / SMALL_STACKER_HEIGHT)
}
