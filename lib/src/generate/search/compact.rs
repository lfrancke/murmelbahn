//! Height compaction: lowers the tiles of a partial course where marbles drop
//! further than they need to, and returns the stackers that frees.
//!
//! Drops between tiles shrink towards one small stacker, never grow, and
//! lifts and stacked cells keep their exact height differences. A smaller
//! drop means less speed, so the flow model decides whether the marbles
//! still get through.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::app::course::Course;
use crate::app::layer::TileKind;
use crate::app::rail::RailKind;
use crate::app::scene::Scene;
use crate::generate::build::{
    BALCONY_HEIGHT, Builder, Open, Support, TOWER_HEIGHT, into_plan, to_course,
};
use crate::generate::catalogue::Catalogue;
use crate::generate::collides;
use crate::generate::flow::{Board, routes};
use crate::physical::Element;

/// Drop in small stackers a link keeps at least.
const MIN_DROP: i32 = 1;

/// Height a tile stands on: its clear layer's top, the plate otherwise, plus
/// the tower or balcony under it.
fn floor(b: &Builder, tile: usize) -> i32 {
    let t = &b.tiles[tile];
    surface(b, tile)
        + match t.support {
            Support::Tower { .. } => TOWER_HEIGHT,
            Support::Balcony { .. } | Support::Beside(_) => BALCONY_HEIGHT,
            _ => 0,
        }
}

/// Height of the plate or clear layer a tile's cell offers.
fn surface(b: &Builder, tile: usize) -> i32 {
    b.tiles[tile].layer.map_or(0, |l| b.layers[l].height + 1)
}

/// The tiles marbles pass, as plan indices, and the links between them.
fn links(b: &Builder, cat: &Catalogue) -> BTreeSet<(usize, usize)> {
    let plan = into_plan(b.clone());
    let (_, course) = to_course(&plan, cat);
    let board = Board::from_course(&Course::SkyTrax(course));
    let index: HashMap<_, _> = plan
        .tiles
        .iter()
        .enumerate()
        .map(|(i, t)| ((t.cell, t.height), i))
        .collect();
    let mut out = BTreeSet::new();
    for (_, run) in routes(&board, cat) {
        let tiles: Vec<usize> = run
            .steps
            .iter()
            .filter_map(|s| {
                let t = &board.tiles[s.tile];
                index.get(&(t.cell, t.height)).copied()
            })
            .collect();
        for w in tiles.windows(2) {
            if w[0] != w[1] {
                out.insert((w[0], w[1]));
            }
        }
    }
    out
}

/// The lowest heights that keep every link as it was in kind: a drop stays a
/// drop of at least [`MIN_DROP`] (or level, if it was) and never grows, a
/// rise (a lift), a SkyTrax rail and two tiles in one cell keep their exact
/// difference, and `fixed` tiles and those no marble passes stay where they
/// are. Computed as the least fixed point from the floors upwards, so no
/// height ends above its original.
fn lowest(
    b: &Builder,
    links: &BTreeSet<(usize, usize)>,
    fixed: &BTreeSet<usize>,
) -> Option<Vec<i32>> {
    let orig: Vec<i32> = b.tiles.iter().map(|t| t.height).collect();
    let on_path: BTreeSet<usize> = links.iter().flat_map(|&(a, c)| [a, c]).collect();
    let mut h: Vec<i32> = (0..orig.len())
        .map(|i| {
            if fixed.contains(&i) || !on_path.contains(&i) {
                orig[i]
            } else {
                floor(b, i)
            }
        })
        .collect();
    // Each pair asks for h[a] - h[c] to stay within [lo, hi].
    let mut pairs: Vec<(usize, usize, i32, i32)> = Vec::new();
    for &(a, c) in links {
        let d = orig[a] - orig[c];
        if d > 0 && b.tiles[a].cell != b.tiles[c].cell {
            pairs.push((a, c, d.min(MIN_DROP), d));
        } else {
            pairs.push((a, c, d, d));
        }
    }
    for r in b.rails.iter().filter(|r| r.kind != RailKind::Straight) {
        let d = orig[r.from_tile] - orig[r.to_tile];
        pairs.push((r.from_tile, r.to_tile, d, d));
    }
    let mut cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for (i, t) in b.tiles.iter().enumerate() {
        cells.entry(t.cell).or_default().push(i);
    }
    for tiles in cells.values().filter(|v| v.len() > 1) {
        for w in tiles.windows(2) {
            let d = orig[w[0]] - orig[w[1]];
            pairs.push((w[0], w[1], d, d));
        }
    }
    raise(&mut h, &pairs).then_some(h)
}

/// Raises heights in `h` until every pair `(a, c, lo, hi)` has
/// `h[a] - h[c]` within `[lo, hi]`. Raising is the only move, so this ends at
/// the least fixed point above the starting heights; `false` when a loop of
/// lifts keeps pushing.
fn raise(h: &mut [i32], pairs: &[(usize, usize, i32, i32)]) -> bool {
    for _ in 0..4 * h.len() + 8 {
        let mut moved = false;
        for &(a, c, lo, hi) in pairs {
            if h[a] < h[c] + lo {
                h[a] = h[c] + lo;
                moved = true;
            }
            if h[c] < h[a] - hi {
                h[c] = h[a] - hi;
                moved = true;
            }
        }
        if !moved {
            return true;
        }
    }
    false
}

/// `b` with every tile at `h`, the stackers settled with the stock. `None`
/// when the stock lacks a small stacker a new parity needs.
fn with_heights<'a>(b: &Builder<'a>, open: &mut [Open], h: &[i32]) -> Option<Builder<'a>> {
    let mut nb = b.clone();
    let (mut large, mut small) = (0i32, 0i32);
    for (i, &new_h) in h.iter().enumerate() {
        if b.tiles[i].height == new_h {
            continue;
        }
        let base = floor(b, i);
        let old = b.tiles[i].height - base;
        let new = new_h - base;
        if new < 0 {
            return None;
        }
        nb.tiles[i].height = new_h;
        match b.tiles[i].support {
            Support::Piece(_) => continue,
            Support::Pillar { .. } => {
                nb.give_support_back(old, b.tiles[i].support);
                let support = nb.support_for(&b.tiles[i].kind, new);
                if !nb.take_support(new, support) {
                    return None;
                }
                nb.tiles[i].support = support;
                continue;
            }
            Support::Stackers
            | Support::Tower { .. }
            | Support::Balcony { .. }
            | Support::Beside(_) => {}
        }
        large += old / 2 - new / 2;
        small += old % 2 - new % 2;
    }
    for (element, n) in [(Element::Stacker, large), (Element::StackerSmall, small)] {
        if n > 0 {
            nb.give_back(&element, n);
        } else if n < 0 && !nb.take(&element, -n) {
            return None;
        }
    }
    for o in open.iter_mut() {
        o.height = nb.tiles[o.tile].height;
    }
    Some(nb)
}

/// Lowers `b` where marbles drop more than they need to. `still_runs` says
/// whether a candidate keeps every marble going as the original did; a full
/// lowering that slows a marble too much is retried halfway and a quarter of
/// the way down. Returns the compacted builder and open ends, with the freed
/// stackers back in stock, and how far each lowered tile went down, or
/// `None` when nothing could be lowered.
pub(super) fn compact<'a>(
    b: &Builder<'a>,
    open: &[Open],
    cat: &Catalogue,
    still_runs: impl Fn(&Builder<'a>, &[Open]) -> bool,
) -> Option<(Builder<'a>, Vec<Open>, BTreeMap<usize, i32>)> {
    let links = links(b, cat);
    // A rope's height over the ground and its slope stay as they were placed.
    let fixed: BTreeSet<usize> = open
        .iter()
        .map(|o| o.tile)
        .chain((0..b.tiles.len()).filter(|i| {
            matches!(
                b.tiles[*i].kind,
                TileKind::ZiplineStart | TileKind::ZiplineEnd
            )
        }))
        .collect();
    let low = lowest(b, &links, &fixed)?;
    let orig: Vec<i32> = b.tiles.iter().map(|t| t.height).collect();
    if low == orig {
        return None;
    }
    for share in [4, 2, 1] {
        // Every tile goes share/4 of its way down, rounded towards its old
        // height, which keeps each pair between its old and lowest
        // difference only approximately, so the checks below decide.
        let h: Vec<i32> = orig
            .iter()
            .zip(&low)
            .map(|(&o, &l)| o - (o - l) * share / 4)
            .collect();
        if h == orig {
            continue;
        }
        let mut o = open.to_vec();
        if let Some(nb) = with_heights(b, &mut o, &h)
            && still_runs(&nb, &o)
            && !collides(&scene(&nb, cat))
        {
            let down = orig
                .iter()
                .zip(&h)
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, (a, b))| (i, a - b))
                .collect();
            return Some((nb, o, down));
        }
    }
    None
}

fn scene(b: &Builder, cat: &Catalogue) -> Scene {
    let (_, course) = to_course(&into_plan(b.clone()), cat);
    Scene::from_course(&Course::SkyTrax(course))
}

#[cfg(test)]
mod tests {
    use super::raise;

    #[test]
    fn drops_shrink_lifts_keep_their_rise_and_nothing_goes_up() {
        // Start 20 -> rail drop 8 -> 12 -> lift rising 6 -> 18 -> drop 5 -> 13,
        // the last tile an open end held at 13, the rest free down to 0.
        let orig = [20, 12, 18, 13];
        let pairs = [(0, 1, 1, 8), (1, 2, -6, -6), (2, 3, 1, 5)];
        let mut h = [0, 0, 0, 13];
        assert!(raise(&mut h, &pairs));
        assert_eq!(h, [9, 8, 14, 13]);
        assert!(h.iter().zip(&orig).all(|(n, o)| n <= o));
    }

    #[test]
    fn a_loop_of_lifts_gives_up() {
        let pairs = [(0, 1, 1, 9), (1, 0, 1, 9)];
        let mut h = [0, 0];
        assert!(!raise(&mut h, &pairs));
    }
}
