//! Exits and marble paths of every tile kind, from `data/tiles.json`,
//! `data/tile_flow.json` and `data/tile_catches.json`. The flow file comes
//! from tracing the grooves of each tile's geometry, plus role rules for
//! starts, finishes and funnels. The catches file is read off the corpus:
//! where builders put the tiles that feed a piece and the tiles it feeds.
//! Its `transitions` replace those of the flow file. A kind's `bounces` list
//! the sides a marble rolls back out of. Letting marbles bounce off the exit
//! side of catches, cascades, flips and volcanoes mostly ends in loops or
//! back at the start over the corpus, so no kind has one. A kind's `releases`
//! lists the sides that each let out one waiting marble when a marble is
//! caught in the piece or falls into it, as a Splash does. A kind's `lifts`
//! carry a marble from one side to another and let it out higher than any
//! exit: a cascade tips over, lifts the marble that rolls in at its bottom
//! and releases it at the top. A kind's `reset_seconds` is how long the
//! piece needs after a marble before it takes the next one, about 3.5 for a
//! cascade. The flow model does not time marbles, so nothing reads it yet.
//! A kind's `rope` is a zipline: a marble rolling in sets a weight off along
//! the rope to the paired end piece, which lets out the marble waiting there.
//! A path that ends in `M` falls through the piece's middle and one that ends
//! in `H` and a side through a hole beside the middle, towards that side.
//! Paths that start with one of these are for marbles from above. Which side
//! a SkyTrax piece's holes and landing spots are on agrees with the saved
//! courses that stack them.
//! A kind's `trampoline` throws a marble that drops onto its mat on in an
//! arc, towards local side 0 where the mat tilts that way.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::app::layer::TileKind;

const TILES: &str = include_str!("../../../data/tiles.json");
const PATHS: &str = include_str!("../../../data/tile_flow.json");
const CATCHES: &str = include_str!("../../../data/tile_catches.json");

/// A marble dropping in through a side from above, where the tile has no
/// exit: it is caught when it arrives between `low` and `high` world units
/// above the tile's underside, and leaves through `to`.
#[derive(Clone, Debug, Deserialize)]
pub struct CatchEntry {
    pub side: u8,
    pub low: f32,
    pub high: f32,
    pub to: u8,
}

/// A throw over a piece: entered through local side `from`, the marble is
/// thrown out over local side `to` at `speed` world units per second,
/// `angle` degrees above the horizontal, from `height` world units above the
/// thrower's underside, and flies under gravity until it comes down on a
/// piece.
#[derive(Clone, Debug, Deserialize)]
pub struct Throw {
    pub from: u8,
    pub to: u8,
    pub speed: f32,
    pub angle: f32,
    pub height: f32,
}

/// An exit that throws the marble up into a neighbour whose entry is up to
/// `rise` world units higher.
#[derive(Clone, Debug, Deserialize)]
pub struct Launch {
    pub side: u8,
    pub rise: f32,
    /// The launcher works for the first marble only, like a jumper's spring.
    #[serde(default)]
    pub once: bool,
}

/// A marble entering through `from` leaves through `to`, `height` world units
/// above the tile's underside. A lift that works `once` stays spent after its
/// first marble, and later marbles come to rest in it. A lift with a `ground`
/// height that finds nothing to hand the marble to at the top throws it on
/// through `to` at that height instead.
#[derive(Clone, Debug, Deserialize)]
pub struct Lift {
    pub from: u8,
    pub to: u8,
    pub height: f32,
    #[serde(default)]
    pub once: bool,
    #[serde(default)]
    pub ground: Option<f32>,
}

/// A bridge folded up on the piece: a marble entering through `from` rolls
/// to `to`, where the bridge unfolds across `cells` cells onto the piece
/// waiting there, at most `lowest` world units below the bridge's end at
/// `height` above the underside (a negative number) and at most a small
/// tolerance above it.
#[derive(Clone, Debug, Deserialize)]
pub struct Bridge {
    pub from: u8,
    pub to: u8,
    pub cells: i32,
    pub height: f32,
    pub lowest: f32,
    pub unfold: Unfold,
}

/// A zipline start: a marble rolling in through `from` knocks the weight off,
/// which runs along the rope to the `end` piece `cells` cells away over local
/// side `toward` and knocks the marble waiting there out through the end's
/// local side `out`, `seconds` after the hit. The arriving marble stays, and
/// the zipline works once.
#[derive(Clone, Debug, Deserialize)]
pub struct Rope {
    pub from: u8,
    pub toward: u8,
    pub cells: i32,
    pub end: TileKind,
    pub out: u8,
    pub seconds: f32,
}

/// A trampoline's mat, `mat` world units above the underside, tilted down
/// towards local side 0 by `tilt` degrees. A flat mat throws the marble on
/// the way it came; a tilted one throws it over side 0. The tilt does not
/// change how far: over the corpus the same speed fits flat and tilted mats.
#[derive(Clone, Debug, Deserialize)]
pub struct Trampoline {
    pub mat: f32,
    pub tilt: f32,
}

/// A way through a piece that depends on the height a marble comes in at: in
/// through local side `from`, `enter` world units above the underside, and
/// out through `to` at `leave`. Pieces with openings on two levels, such as
/// a helix or a carousel, have several.
#[derive(Clone, Debug, Deserialize)]
pub struct Deck {
    pub from: u8,
    pub to: u8,
    pub enter: f32,
    pub leave: f32,
}

/// A hatch in an upper lane: a marble of at least `speed` world units per
/// second rolls over it, straight across at `height` above the underside.
/// Slower ones drop through and follow the piece's transitions.
#[derive(Clone, Debug, Deserialize)]
pub struct Hatch {
    pub sides: Vec<u8>,
    pub speed: f32,
    pub height: f32,
}

/// Marbles wait in the piece until `count` of them are in, counting the one
/// that has just arrived, and then roll on together. With `keeps_last` the
/// arriving marble only pushes the others on and waits itself, as in a
/// carousel; otherwise it leaves with them, as in a tip tube.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Hold {
    pub count: usize,
    pub keeps_last: bool,
}

/// Which marble the bridge carries across.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Unfold {
    /// The first marble unfolds the bridge and rolls across it.
    First,
    /// The first marble unfolds the bridge and stays at its end; later
    /// marbles roll across.
    After,
}

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
pub struct Exit {
    pub side: u8,
    /// Height of the exit above the tile's base, in world units.
    pub height: f32,
    pub railable: bool,
    pub skytrax_rails: bool,
}

/// Where a marble enters or leaves a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Port {
    Side(u8),
    /// Falls through the tile, or arrives from above.
    Middle,
    /// Falls through a hole beside the middle towards this side, or arrives
    /// from above on that spot.
    Hole(u8),
    /// Leaves the course (a finish) or appears in it (a start).
    Outside,
    /// A port this model does not follow (SkyTrax vertices, flights).
    Other,
}

#[derive(Clone, Debug)]
pub struct Transition {
    pub from: Port,
    pub to: Port,
    /// For switching tiles: the state the tile must be in, and the state it
    /// changes to after the marble passes.
    pub switch: Option<(i32, i32)>,
}

#[derive(Clone, Debug, Default)]
pub struct TileSpec {
    pub exits: Vec<Exit>,
    pub transitions: Vec<Transition>,
    pub catches: Vec<CatchEntry>,
    pub launches: Vec<Launch>,
    /// Sides a marble can roll in through but not out of again: it comes to
    /// rest in the piece.
    pub rests: Vec<u8>,
    /// Sides a marble rolling in leaves again the same way, after running up
    /// into the piece and back.
    pub bounces: Vec<u8>,
    /// Sides that each let out one waiting marble when a marble is caught in
    /// the piece or falls into it. The arriving marble stays inside.
    pub releases: Vec<u8>,
    /// Sides a marble rolling in stops at and sets off `releases`, as in a
    /// Volcano. The arriving marble stays inside, and so does the marble
    /// waiting at the side it came in through.
    pub triggers: Vec<u8>,
    /// Sides a marble rolling in stops at a magnet, so that one waiting
    /// marble shoots out of the opposite side, as in a Gauss cannon. The
    /// arriving marble stays inside.
    pub fires: Vec<u8>,
    /// A marble rolling in through `from` is thrown out over `to`, as by a
    /// catapult, and lands in a piece that takes marbles from above.
    pub throw: Option<Throw>,
    /// Speed, as climbable height in world units, a marble shot out of the
    /// piece starts with.
    pub shot: Option<f32>,
    /// Switch position before the first marble passes. The kind names it:
    /// a right switch starts with its flipper the other way to a left one.
    pub start_state: i32,
    pub lifts: Vec<Lift>,
    /// Seconds after a marble before the piece takes the next one.
    pub reset_seconds: Option<f32>,
    /// Speed, as climbable height in world units, a marble at least leaves
    /// the piece with because the piece drives it: a cannon's magnet, a lift.
    pub boost: Option<f32>,
    /// Height of an upper deck above the underside. A marble that goes
    /// straight across the piece, out of the side opposite the one it came
    /// in at, stays on the deck and leaves at this height, as on a
    /// turntable's top lane. Other paths drop to the lowest exit.
    pub upper: Option<f32>,
    /// Ways through that depend on the height of the entry. A marble coming
    /// in at a height none of them starts at finds no way on.
    pub decks: Vec<Deck>,
    pub hatch: Option<Hatch>,
    pub bridge: Option<Bridge>,
    pub rope: Option<Rope>,
    pub trampoline: Option<Trampoline>,
    pub hold: Option<Hold>,
}

impl TileSpec {
    pub fn exit(&self, side: u8) -> Option<&Exit> {
        self.exits.iter().find(|e| e.side == side)
    }

    /// Ways out when entering through `from` with the tile in `state`.
    pub fn next(&self, from: Port, state: i32) -> Vec<&Transition> {
        self.transitions
            .iter()
            .filter(|t| t.from == from && t.switch.is_none_or(|(need, _)| need == state))
            .collect()
    }

    pub fn is_start(&self) -> bool {
        self.transitions.iter().any(|t| t.from == Port::Outside)
    }

    pub fn finishes_from(&self, side: u8) -> bool {
        self.transitions
            .iter()
            .any(|t| t.from == Port::Side(side) && t.to == Port::Outside)
    }
}

pub struct Catalogue {
    tiles: HashMap<TileKind, TileSpec>,
    pub physics: Physics,
}

/// How much speed a marble has and loses, as the height it could still climb,
/// in world units. Speed comes from rolling down, from start pieces and from
/// lifts and launchers; every piece and rail costs a little of it, and a
/// marble that would need more than it has stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Physics {
    /// Push a start piece gives a marble.
    pub start: f32,
    /// Lost rolling across one piece.
    pub tile_friction: f32,
    /// Share kept rolling across one piece, before the friction above. The
    /// app loses next to nothing; [`Catalogue::worse`] models worse pieces.
    pub tile_keep: f32,
    /// Lost per world unit of rail.
    pub rail_friction: f32,
    /// Share kept when a marble runs up into a piece and back out.
    pub bounce_keep: f32,
    /// Speed a marble leaves a piece with after dropping into it, a catch's
    /// slope for example, or after falling through to a piece below.
    pub caught: f32,
    /// Speed a lift lets a marble out with.
    pub lift: f32,
    /// Speed a marble a release lets out starts with.
    pub release: f32,
    /// Share of its speed a marble keeps when it lands after flying off an
    /// open side.
    pub landing_keep: f32,
    /// Share of the height a marble drops onto a trampoline that it bounces
    /// back up.
    pub trampoline_keep: f32,
}

impl Physics {
    // Tuned on the corpus. Friction and landing barely change the result
    // within half or double their value; a stronger start push lets more
    // marbles finish but also climb further than a real start allows.
    pub const DEFAULT: Physics = Physics {
        start: 1.2,
        tile_friction: 0.01,
        tile_keep: 1.0,
        rail_friction: 0.002,
        bounce_keep: 0.8,
        caught: 1.2,
        lift: 1.2,
        release: 1.2,
        landing_keep: 0.5,
        trampoline_keep: 0.96,
    };
}

/// Share a catapult's throw may be off in [`Catalogue::worse`]. The cells are
/// so far apart that no landing three cells on survives much more: its window
/// is a sixth of the way either side, and the way grows with the square of
/// the speed.
const THROW_MARGIN: f32 = 0.05;

impl Catalogue {
    pub fn load() -> Catalogue {
        let mut tiles: HashMap<TileKind, TileSpec> = HashMap::new();

        #[derive(Deserialize)]
        struct TileEntry {
            exits: Vec<Exit>,
        }
        let exits: HashMap<TileKind, TileEntry> =
            serde_json::from_str(TILES).expect("data/tiles.json is valid");
        for (kind, entry) in exits {
            tiles.entry(kind).or_default().exits = entry.exits;
        }

        let paths: HashMap<TileKind, Value> =
            serde_json::from_str(PATHS).expect("data/tile_flow.json is valid");
        let catches: HashMap<TileKind, Value> =
            serde_json::from_str(CATCHES).expect("data/tile_catches.json is valid");
        let mut kinds: Vec<&TileKind> = paths.keys().chain(catches.keys()).collect();
        kinds.sort_by_key(|k| format!("{k:?}"));
        kinds.dedup();
        for kind in kinds {
            let entry = match (catches.get(kind), paths.get(kind)) {
                (Some(c), _) if c.get("transitions").is_some() => c,
                (_, Some(p)) => p,
                _ => continue,
            };
            let spec = tiles.entry(kind.clone()).or_default();
            for t in entry["transitions"].as_array().into_iter().flatten() {
                let (from, to) = (port(&t["from"]), port(&t["to"]));
                let switch = match (t["state"].as_i64(), t["next"].as_i64()) {
                    (Some(state), Some(next)) => Some((state as i32, next as i32)),
                    _ => None,
                };
                spec.transitions.push(Transition { from, to, switch });
            }
        }
        for (kind, entry) in catches {
            let spec = tiles.entry(kind).or_default();
            if let Some(c) = entry.get("catches") {
                spec.catches = serde_json::from_value(c.clone()).expect("catches are valid");
            }
            if let Some(r) = entry.get("rests") {
                spec.rests = serde_json::from_value(r.clone()).expect("rests are valid");
            }
            if let Some(r) = entry.get("releases") {
                spec.releases = serde_json::from_value(r.clone()).expect("releases are valid");
            }
            if let Some(t) = entry.get("triggers") {
                spec.triggers = serde_json::from_value(t.clone()).expect("triggers are valid");
            }
            if let Some(t) = entry.get("throw") {
                spec.throw = Some(serde_json::from_value(t.clone()).expect("throw is valid"));
            }
            if let Some(f) = entry.get("fires") {
                spec.fires = serde_json::from_value(f.clone()).expect("fires are valid");
            }
            if let Some(s) = entry.get("shot").and_then(|v| v.as_f64()) {
                spec.shot = Some(s as f32);
            }
            if let Some(n) = entry.get("start_state").and_then(|v| v.as_i64()) {
                spec.start_state = n as i32;
            }
            if let Some(u) = entry.get("upper") {
                spec.upper = u.as_f64().map(|u| u as f32);
            }
            if let Some(d) = entry.get("decks") {
                spec.decks = serde_json::from_value(d.clone()).expect("decks are valid");
            }
            if let Some(h) = entry.get("hatch") {
                spec.hatch = Some(serde_json::from_value(h.clone()).expect("hatch is valid"));
            }
            if let Some(b) = entry.get("boost") {
                spec.boost = b.as_f64().map(|b| b as f32);
            }
            if let Some(b) = entry.get("bounces") {
                spec.bounces = serde_json::from_value(b.clone()).expect("bounces are valid");
            }
            if let Some(l) = entry.get("launches") {
                spec.launches = serde_json::from_value(l.clone()).expect("launches are valid");
            }
            if let Some(r) = entry.get("reset_seconds").and_then(|v| v.as_f64()) {
                spec.reset_seconds = Some(r as f32);
            }
            if let Some(b) = entry.get("bridge") {
                let bridge: Bridge = serde_json::from_value(b.clone()).expect("bridge is valid");
                spec.transitions.push(Transition {
                    from: Port::Side(bridge.from),
                    to: Port::Side(bridge.to),
                    // Unfolding after the first marble: that marble stays and
                    // only an unfolded bridge (state 1) lets marbles across.
                    switch: (bridge.unfold == Unfold::After).then_some((1, 1)),
                });
                if bridge.unfold == Unfold::After {
                    spec.rests.push(bridge.from);
                }
                spec.bridge = Some(bridge);
            }
            if let Some(t) = entry.get("trampoline") {
                spec.trampoline =
                    Some(serde_json::from_value(t.clone()).expect("trampoline is valid"));
            }
            if let Some(h) = entry.get("hold") {
                spec.hold = Some(serde_json::from_value(h.clone()).expect("hold is valid"));
            }
            if let Some(r) = entry.get("rope") {
                spec.rope = Some(serde_json::from_value(r.clone()).expect("rope is valid"));
            }
            if let Some(l) = entry.get("lifts") {
                spec.lifts = serde_json::from_value(l.clone()).expect("lifts are valid");
                for lift in &spec.lifts {
                    spec.transitions.push(Transition {
                        from: Port::Side(lift.from),
                        to: Port::Side(lift.to),
                        // A one-shot lift is a switch that never flips back.
                        switch: lift.once.then_some((0, 1)),
                    });
                }
            }
        }
        Catalogue {
            tiles,
            physics: Physics::DEFAULT,
        }
    }

    /// Fingerprint of the tile, path and catch data the catalogue is built
    /// from. It changes whenever a rule changes, so cached results derived
    /// from the catalogue can be told apart.
    pub fn fingerprint() -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        static FINGERPRINT: std::sync::LazyLock<u64> = std::sync::LazyLock::new(|| {
            let mut hasher = DefaultHasher::new();
            (TILES, PATHS, CATCHES).hash(&mut hasher);
            hasher.finish()
        });
        *FINGERPRINT
    }

    /// The catalogue, parsed once per process.
    /// Two readings of how a real course may run worse than the app's: pieces
    /// with ten times the friction, weaker pushes and lifts and short throws,
    /// and pieces that each cost a marble a fifth of its speed, with long
    /// throws. A course that finishes under both has some margin.
    pub fn worse() -> &'static [Catalogue; 2] {
        static WORSE: std::sync::LazyLock<[Catalogue; 2]> = std::sync::LazyLock::new(|| {
            // Speeds are kept as climbable heights, so a share of the speed
            // goes in squared.
            let squared = |share: f32| share * share;
            let mut rough = Catalogue::load();
            let p = &mut rough.physics;
            p.tile_friction *= 10.0;
            p.rail_friction *= 10.0;
            for push in [&mut p.start, &mut p.caught, &mut p.lift, &mut p.release] {
                *push *= squared(0.9);
            }
            for spec in rough.tiles.values_mut() {
                for push in [&mut spec.shot, &mut spec.boost] {
                    *push = push.map(|e| e * squared(0.9));
                }
            }
            let mut sluggish = Catalogue::load();
            sluggish.physics.tile_keep = squared(0.8);
            for (cat, share) in [
                (&mut rough, 1.0 - THROW_MARGIN),
                (&mut sluggish, 1.0 + THROW_MARGIN),
            ] {
                for throw in cat.tiles.values_mut().filter_map(|s| s.throw.as_mut()) {
                    throw.speed *= share;
                }
            }
            [rough, sluggish]
        });
        &WORSE
    }

    pub fn shared() -> &'static Catalogue {
        static SHARED: std::sync::LazyLock<Catalogue> = std::sync::LazyLock::new(Catalogue::load);
        &SHARED
    }

    /// Replaces the sides of `kind` that marbles bounce back from, for
    /// trying out a rule against the corpus.
    pub fn set_bounces(&mut self, kind: &TileKind, sides: Vec<u8>) {
        self.tiles.entry(kind.clone()).or_default().bounces = sides;
    }

    pub fn get(&self, kind: &TileKind) -> Option<&TileSpec> {
        self.tiles.get(kind)
    }
}

fn port(v: &Value) -> Port {
    match v {
        Value::Number(n) => n
            .as_u64()
            .and_then(|s| u8::try_from(s).ok())
            .filter(|s| *s < 6)
            .map_or(Port::Other, Port::Side),
        Value::String(s) if s.is_empty() => Port::Outside,
        Value::String(s) if s == "M" => Port::Middle,
        Value::String(s) => s
            .strip_prefix('H')
            .and_then(|s| s.parse().ok())
            .filter(|s| *s < 6)
            .map_or(Port::Other, Port::Hole),
        _ => Port::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_connects_its_two_grooves_both_ways() {
        let cat = Catalogue::load();
        let curve = cat.get(&TileKind::Curve).unwrap();
        let outs = |from| -> Vec<Port> {
            curve
                .next(Port::Side(from), 0)
                .iter()
                .map(|t| t.to)
                .collect()
        };
        assert_eq!(outs(0), vec![Port::Side(2)]);
        assert_eq!(outs(2), vec![Port::Side(0)]);
        assert_eq!(outs(4), vec![Port::Side(5)]);
        assert_eq!(outs(5), vec![Port::Side(4)]);
    }

    /// A path may only enter or leave through a side the piece has an exit
    /// on, or a side it launches or lifts marbles out of. Anything else is a path the
    /// marble cannot take, such as a groove traced to a closed edge.
    #[test]
    fn paths_only_use_sides_with_exits() {
        let cat = Catalogue::load();
        let mut wrong = Vec::new();
        for (kind, spec) in &cat.tiles {
            let open: Vec<u8> = spec
                .exits
                .iter()
                .map(|e| e.side)
                .chain(spec.launches.iter().map(|l| l.side))
                .chain(spec.lifts.iter().map(|l| l.to))
                .chain(spec.bridge.iter().map(|b| b.to))
                .collect();
            for t in &spec.transitions {
                for port in [t.from, t.to] {
                    if let Port::Side(side) = port
                        && !open.contains(&side)
                    {
                        wrong.push(format!("{kind:?} {:?} -> {:?}", t.from, t.to));
                    }
                }
            }
        }
        wrong.sort();
        wrong.dedup();
        assert!(
            wrong.is_empty(),
            "paths through closed sides:\n{}",
            wrong.join("\n")
        );
    }

    #[test]
    fn a_switch_alternates_between_its_outputs() {
        let cat = Catalogue::load();
        let switch = cat.get(&TileKind::SwitchLeft).unwrap();
        let first = switch.next(Port::Side(0), 0);
        let second = switch.next(Port::Side(0), first[0].switch.unwrap().1);
        assert_eq!(first.len(), 1);
        assert_ne!(first[0].to, second[0].to);
    }
}
