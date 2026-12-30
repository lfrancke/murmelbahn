//! Searches a small layout for every piece that shows what it does, and
//! writes them to `data/piece_demos.json`. A layout is a start that feeds the
//! piece and a finish wherever a marble comes out, judged by the flow model:
//! every marble has to end on purpose, and the more different ways the
//! marbles take the better.
//!
//! Usage: `cargo run --release -p murmelbahn-lib --example piece_demos [KIND]...`
//! With kinds, only those are searched again and the others are kept.

use murmelbahn_lib::app::layer::TileKind;
use murmelbahn_lib::app::rail::RailKind;
use murmelbahn_lib::generate::catalogue::{Catalogue, Port};
use murmelbahn_lib::generate::demo::{Demo, DemoRail, DemoTile, demos, shows};
use murmelbahn_lib::generate::flow::{Run, Stop, is_finish};
use std::collections::HashSet;

const SIDES: [(i32, i32); 6] = [(0, -1), (1, -1), (1, 0), (0, 1), (-1, 1), (-1, 0)];
const TILES: &str = include_str!("../../data/tiles.json");

fn cell(side: i32, distance: i32) -> [i32; 2] {
    let (q, r) = SIDES[side.rem_euclid(6) as usize];
    [q * distance, r * distance]
}

fn tile(kind: TileKind, cell: [i32; 2], level: i32, rotation: i32) -> DemoTile {
    DemoTile {
        kind,
        cell,
        level,
        rotation: rotation.rem_euclid(6),
    }
}

fn sorted_levels(low: i32, high: i32, near: i32) -> Vec<i32> {
    let mut v: Vec<i32> = (low..=high).collect();
    v.sort_by_key(|l| ((l - near).abs(), *l));
    v
}

fn ends_well(run: &Run) -> bool {
    use murmelbahn_lib::generate::flow::Outcome;
    run.ends_on_purpose() || run.outcome == Outcome::Released
}

/// Adds finishes until every marble has one. `None` when that fails.
fn complete(mut demo: Demo, budget: usize) -> Option<Demo> {
    for _ in 0..=budget {
        let runs = demo.runs();
        let Some(at) = runs.iter().position(|(_, r)| !ends_well(r)) else {
            return Some(demo);
        };
        if demo.tiles.len() > budget {
            return None;
        }
        let run = &runs[at].1;
        let last = run.steps.last()?;
        let from = demo.tiles[last.tile].clone();
        let flight = last.flight || from.kind == TileKind::Bridge;
        // Only a piece that drops marbles, or lets them out above the way
        // they came in, needs another one in the same cell.
        let stacks = matches!(run.stop, Some(Stop::Fall))
            || matches!(
                demo.tiles[0].kind,
                TileKind::Flip | TileKind::MixerSameExits
            );
        let exit_level = |side: i32| {
            let local = (side + from.rotation).rem_euclid(6) as u8;
            Catalogue::shared()
                .get(&from.kind)
                .and_then(|s| {
                    let lift = s.lifts.iter().find(|l| l.to == local);
                    let launch = s.launches.iter().find(|l| l.side == local);
                    lift.map(|l| l.height)
                        .or_else(|| launch.map(|l| 0.27 + l.rise))
                        .or_else(|| s.exit(local).map(|e| e.height))
                })
                .map_or(0, |h| ((h - 0.27) / 0.36).floor() as i32)
        };
        let mut spots: Vec<(TileKind, [i32; 2], i32)> = Vec::new();
        let free = |c: [i32; 2], level: i32| {
            demo.tiles
                .iter()
                .all(|t| t.cell != c || (stacks && (t.level - level).abs() >= 7))
        };
        match &run.stop {
            Some(
                Stop::NothingAttached { side }
                | Stop::HeightMismatch { side }
                | Stop::TooSlow { side },
            ) => {
                let side = i32::from(*side);
                let near = from.level + exit_level(side);
                for distance in 1..=if flight { 5 } else { 1 } {
                    let (q, r) = SIDES[side as usize];
                    let c = [from.cell[0] + q * distance, from.cell[1] + r * distance];
                    for level in sorted_levels(from.level - 12, from.level + 24, near) {
                        for kind in [TileKind::GoalBasin, TileKind::Catch] {
                            spots.push((kind, c, level));
                        }
                    }
                }
            }
            Some(Stop::Fall) => {
                // The piece the marble falls through is not among its steps.
                let level = demo.tiles[0].level;
                for level in (level - 14..=level - 7).rev() {
                    spots.push((TileKind::Catch, demo.tiles[0].cell, level));
                }
            }
            _ => return None,
        }
        let before = runs.iter().filter(|(_, r)| ends_well(r)).count();
        let mut found = None;
        'spots: for (kind, c, level) in spots {
            if !free(c, level) {
                continue;
            }
            for rotation in 0..6 {
                let mut next = demo.clone();
                next.tiles.push(tile(kind.clone(), c, level, rotation));
                let runs = next.runs();
                let Some((_, r)) = runs.get(at) else { continue };
                let added = next.tiles.len() - 1;
                let taken = r.steps.iter().any(|s| s.tile == added);
                // A catch passes the marble on, and the next round finds it
                // a finish.
                let better = if kind == TileKind::Catch {
                    taken
                        && !flight_into_same(r, added)
                        && !matches!(r.stop, Some(Stop::HeightMismatch { .. }))
                } else {
                    taken && ends_well(r)
                };
                if better && runs.iter().filter(|(_, r)| ends_well(r)).count() >= before {
                    found = Some(next);
                    break 'spots;
                }
            }
        }
        demo = found?;
    }
    None
}

/// The marble stays in tile `added`, so it is no way on.
fn flight_into_same(run: &Run, added: usize) -> bool {
    run.steps
        .last()
        .is_some_and(|s| s.tile == added && s.left.is_none())
}

struct Scored {
    score: i32,
    demo: Demo,
}

fn score(demo: &Demo) -> i32 {
    let runs = demo.runs();
    let (good, ways) = shows(&runs, 0);
    if !good {
        return i32::MIN;
    }
    let passes = runs
        .iter()
        .any(|(_, r)| r.steps.iter().any(|s| s.tile == 0));
    if !passes {
        return i32::MIN;
    }
    let entries: HashSet<_> = runs
        .iter()
        .flat_map(|(_, r)| r.steps.iter())
        .filter(|s| s.tile == 0)
        .filter_map(|s| s.entered)
        .collect();
    let lowest = demo.tiles.iter().map(|t| t.level).min().unwrap_or(0);
    let height: i32 = demo.tiles.iter().map(|t| t.level - lowest).sum();
    // Marbles that never reach the piece only distract.
    let idle = runs
        .iter()
        .filter(|(_, r)| r.released_by.is_none() && !r.steps.iter().any(|s| s.tile == 0))
        .count() as i32;
    // A marble that comes back confuses more than it shows.
    let twice = runs
        .iter()
        .filter(|(_, r)| r.steps.iter().filter(|s| s.tile == 0).count() > 1)
        .count() as i32;
    let catches = demo.tiles[1..]
        .iter()
        .filter(|t| t.kind == TileKind::Catch)
        .count() as i32;
    // Marbles roll downhill unless the piece lifts them.
    let spec = Catalogue::shared().get(&demo.tiles[0].kind);
    let height_at = |side: u8| {
        let local = (i32::from(side) + demo.tiles[0].rotation).rem_euclid(6) as u8;
        spec.and_then(|s| {
            s.exits
                .iter()
                .filter(|e| e.side == local)
                .map(|e| e.height)
                .reduce(f32::max)
        })
    };
    let uphill = runs
        .iter()
        .flat_map(|(_, r)| r.steps.iter())
        .filter(|s| s.tile == 0)
        .filter_map(|s| Some((height_at(s.entered?)?, height_at(s.left?)?)))
        .filter(|(i, o)| o > &(i + 0.1))
        .count() as i32;
    let driven = spec.is_some_and(|s| s.boost.is_some());
    // A spring is there to throw the marble up.
    let sprung = spec.is_some_and(|s| !s.launches.is_empty())
        && ways
            .keys()
            .any(|(_, next)| demo.tiles[*next].level >= demo.tiles[0].level + 5);
    60 * i32::from(sprung) + 100 * ways.len().min(6) as i32 + 40 * entries.len().min(3) as i32
        - 12 * demo.tiles.len() as i32
        - height / 3
        - 60 * idle
        - 90 * catches
        - 80 * twice
        - if driven { 0 } else { 30 * uphill }
}

/// Every start that brings a marble into the piece, next to it.
fn feeders(demo: &Demo, starts: &[TileKind]) -> Vec<Demo> {
    let mut out = Vec::new();
    let mat = format!("{:?}", demo.tiles[0].kind).starts_with("Trampolin");
    let spec = Catalogue::shared().get(&demo.tiles[0].kind);
    let exits = spec.map(|s| s.exits.clone()).unwrap_or_default();
    // A lift or a vertical cannon is there to bring marbles up.
    let lowest = exits.iter().map(|e| e.height).fold(f32::MAX, f32::min);
    let upwards = spec.is_some_and(|s| s.boost.is_some());
    for side in 0..6 {
        let c = cell(side, 1);
        if demo.tiles.iter().any(|t| t.cell == c) {
            continue;
        }
        // Where a side has openings on two levels, the upper one is the way
        // in and the lower one a way out.
        let top = exits
            .iter()
            .filter(|e| i32::from(e.side) == side)
            .map(|e| e.height)
            .fold(0.0, f32::max);
        let facing: Vec<f32> = exits
            .iter()
            .filter(|e| {
                i32::from(e.side) == side
                    && (if upwards {
                        e.height < lowest + 0.1
                    } else {
                        e.height > top - 0.1
                    })
            })
            .map(|e| e.height)
            .collect();
        // Only a piece that catches marbles takes them where it has no
        // opening.
        let catches = spec.is_none_or(|s| exits.is_empty() || !s.catches.is_empty());
        if facing.is_empty() && !catches {
            continue;
        }
        for start in starts {
            for level in -1..=22 {
                // Rolling in through an exit takes a start about as high.
                let out_at = level as f32 * 0.36 + 0.27;
                if !facing.is_empty() && !facing.iter().any(|h| (-0.1..1.2).contains(&(out_at - h)))
                {
                    continue;
                }
                let level = demo.tiles[0].level + level;
                let mut next = demo.clone();
                // A start lets no marble out towards a trampoline's mat, so
                // the marble rolls off a tunnel onto it.
                if mat {
                    next.tiles
                        .push(tile(TileKind::StraightTunnel, c, level, side));
                }
                let at = cell(side, if mat { 2 } else { 1 });
                next.tiles.push(tile(start.clone(), at, level, -(side + 3)));
                let me = next.tiles.len() - 1;
                let runs = next.runs();
                let enters = runs.iter().any(|(s, r)| {
                    let dropped = matches!(r.stop, Some(Stop::Fall)) && r.steps.len() == 1;
                    *s == me && (dropped || r.steps.iter().take(3).any(|s| s.tile == 0))
                });
                if enters {
                    out.push(next);
                }
            }
        }
    }
    out
}

fn search(kind: &TileKind) -> Option<Demo> {
    let catalogue = Catalogue::shared();
    let spec = catalogue.get(kind)?;
    // The rope goes down to the end piece.
    let level = if *kind == TileKind::ZiplineStart {
        4
    } else {
        0
    };
    let mut base = Demo {
        tiles: vec![tile(kind.clone(), [0, 0], level, 0)],
        rails: Vec::new(),
    };
    let is_start = spec.is_start();
    if *kind == TileKind::ZiplineStart {
        // The end piece faces away from the start.
        base.tiles
            .push(tile(TileKind::ZiplineEnd, cell(3, 4), 0, 3));
        if base.play().0.ropes.is_empty() {
            return None;
        }
    }
    let mut best: Option<Scored> = None;
    let keep = |demo: Demo, best: &mut Option<Scored>| {
        let s = score(&demo);
        if s > i32::MIN && best.as_ref().is_none_or(|b| s > b.score) {
            *best = Some(Scored { score: s, demo });
        }
    };
    if is_start {
        // A gate with nothing attached gets no marble, so every outlet needs
        // its finish from the beginning.
        let mut demo = base;
        for t in spec.next(Port::Outside, 0) {
            if let Port::Side(side) = t.to {
                let side = i32::from(side);
                // A finish has openings on sides 0, 2 and 4.
                demo.tiles
                    .push(tile(TileKind::GoalBasin, cell(side, 1), 0, -(side + 3)));
            }
        }
        keep(demo, &mut best);
        return lift(best?.demo);
    }
    // A flip lets the marble out above the way it came in, so its feeder
    // stands further off and the finish between them on its own level.
    if *kind == TileKind::Flip {
        for distance in 3..=4 {
            for up in 0..3 {
                let mut demo = base.clone();
                demo.tiles
                    .push(tile(TileKind::Starter, cell(0, distance), up, -3));
                demo.rails.push(DemoRail {
                    kind: RailKind::Straight,
                    from: 1,
                    from_side: 3,
                    to: 0,
                    to_side: 0,
                });
                if let Some(done) = complete(demo, 6) {
                    keep(done, &mut best);
                }
            }
        }
        return lift(best?.demo);
    }
    // The last marble stays in a carousel, so each one after the first shows
    // the one before it leaving. The second comes in on the other level.
    if spec.hold.is_some_and(|h| h.keeps_last) {
        let low = &spec.decks[0];
        let high = spec.decks.iter().find(|d| {
            d.enter > low.enter && ![low.from, low.to].contains(&d.from) && d.to != low.from
        })?;
        let last = spec
            .decks
            .iter()
            .find(|d| d.enter == low.enter && ![low.from, high.from, high.to].contains(&d.from))?;
        let mut demo = base.clone();
        for deck in [low, high, last] {
            let side = i32::from(deck.from);
            let level = ((deck.enter - 0.27) / 0.36).round() as i32;
            demo.tiles
                .push(tile(TileKind::Starter, cell(side, 1), level, -(side + 3)));
        }
        return lift(complete(demo, 6)?);
    }
    let one = [TileKind::Starter];
    let many = [TileKind::DomeStarter, TileKind::Starter];
    let stateful = spec.hold.is_some() || spec.transitions.iter().any(|t| t.switch.is_some());
    let first = feeders(&base, if stateful { &many } else { &one });
    for demo in first {
        let Some(done) = complete(demo, 10) else {
            continue;
        };
        keep(done, &mut best);
    }
    // A second and third way in, when they show another path.
    for _ in 0..2 {
        let Some(current) = best.as_ref().map(|b| b.demo.clone()) else {
            break;
        };
        if stateful {
            break;
        }
        for demo in feeders(&current, &one) {
            if let Some(done) = complete(demo, 9) {
                keep(done, &mut best);
            }
        }
    }
    lift(best?.demo)
}

/// Turns the layout so that what stands around the piece hides it least from
/// where the 3D view starts.
fn in_view(demo: Demo) -> Demo {
    let turned = |steps: i32| {
        let mut d = demo.clone();
        for t in &mut d.tiles {
            for _ in 0..steps {
                t.cell = [-t.cell[1], t.cell[0] + t.cell[1]];
            }
            t.rotation = (t.rotation - steps).rem_euclid(6);
        }
        for r in &mut d.rails {
            r.from_side = (r.from_side + steps) % 6;
            r.to_side = (r.to_side + steps) % 6;
        }
        d
    };
    let hides = |d: &Demo| -> i32 {
        d.tiles
            .iter()
            .map(|t| {
                let (q, r) = (t.cell[0] as f32, t.cell[1] as f32);
                let near = 0.38 * 1.5 * q - 0.58 * 1.73 * (r + q / 2.0);
                // Starts are taller than finishes.
                let tall = t.level + if is_finish(&t.kind) { 2 } else { 4 };
                (near.max(0.0) * tall as f32 * 100.0) as i32
            })
            .sum()
    };
    (0..6)
        .map(turned)
        .min_by_key(|d| hides(d))
        .expect("six ways round")
}

/// Sets the lowest tile on the plate.
fn lift(mut demo: Demo) -> Option<Demo> {
    let lowest = demo.tiles.iter().map(|t| t.level).min()?;
    for t in &mut demo.tiles {
        t.level -= lowest;
    }
    let demo = in_view(demo);
    shows(&demo.runs(), 0).0.then_some(demo)
}

/// Where each rail kind goes, as seen in saved courses: from the low end's
/// side 0 to the cell and side of the high end, and how much higher that is.
fn rails() -> Vec<(&'static str, RailKind, [i32; 2], i32, i32)> {
    vec![
        ("StraightSmall", RailKind::Straight, [0, -2], 3, 1),
        ("StraightMedium", RailKind::Straight, [0, -3], 3, 2),
        ("StraightLarge", RailKind::Straight, [0, -4], 3, 2),
        ("Bernoulli", RailKind::Bernoulli, [0, -4], 3, 14),
        (
            "BernoulliSmallLeft",
            RailKind::BernoulliSmallLeft,
            [-1, -1],
            2,
            6,
        ),
        (
            "BernoulliSmallRight",
            RailKind::BernoulliSmallRight,
            [1, -2],
            4,
            6,
        ),
        (
            "BernoulliSmallStraight",
            RailKind::BernoulliSmallStraight,
            [0, -2],
            3,
            6,
        ),
        ("DropHill", RailKind::DropHill, [0, -4], 3, 3),
        ("DropValley", RailKind::DropValley, [0, -4], 3, 6),
        ("FlexTube", RailKind::FlexTube180, [0, -2], 3, 7),
        ("Narrow", RailKind::Narrow, [0, -5], 3, 2),
        ("Slow", RailKind::Slow, [0, -5], 3, 3),
        ("UTurn", RailKind::UTurn, [0, 0], 0, 7),
    ]
}

fn main() {
    let only: Vec<String> = std::env::args().skip(1).collect();
    let mut all = if only.is_empty() {
        Default::default()
    } else {
        demos().clone()
    };
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| o == name);
    let names: Vec<String> =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(TILES)
            .expect("tiles.json")
            .keys()
            .cloned()
            .collect();
    std::thread::scope(|s| {
        let jobs: Vec<_> = names
            .iter()
            .filter(|n| wanted(n))
            .map(|name| {
                s.spawn(move || {
                    let kind: TileKind =
                        serde_json::from_value(serde_json::Value::String(name.clone())).ok()?;
                    Some((name.clone(), search(&kind)))
                })
            })
            .collect();
        for job in jobs {
            let Some((name, demo)) = job.join().expect("search") else {
                continue;
            };
            match demo {
                Some(d) => {
                    let runs = d.runs();
                    eprintln!(
                        "{name}: {} tiles, {} marbles, {} ways out, finish kind {}",
                        d.tiles.len(),
                        runs.len(),
                        shows(&runs, 0).1.len(),
                        is_finish(&d.tiles[0].kind)
                    );
                    all.insert(name, d);
                }
                None => {
                    eprintln!("{name}: none");
                    all.remove(&name);
                }
            }
        }
    });
    for (name, kind, high, side, up) in rails() {
        if !wanted(name) {
            continue;
        }
        let demo = in_view(Demo {
            tiles: vec![
                tile(TileKind::GoalBasin, [0, 0], 0, 0),
                tile(TileKind::Starter, high, up, -side),
            ],
            rails: vec![DemoRail {
                kind,
                from: 1,
                from_side: side,
                to: 0,
                to_side: 0,
            }],
        });
        let (good, _) = shows(&demo.runs(), 0);
        eprintln!("{name}: rail, good {good}");
        if good {
            all.insert(name.to_string(), demo);
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/piece_demos.json");
    let lines: Vec<String> = all
        .iter()
        .map(|(k, d)| format!("  {k:?}: {}", serde_json::to_string(d).expect("serialises")))
        .collect();
    std::fs::write(path, format!("{{\n{}\n}}\n", lines.join(",\n"))).expect("write demos");
}
