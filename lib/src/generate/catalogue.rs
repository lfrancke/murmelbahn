//! Exits and marble paths of every tile kind, from `data/tiles.json` and
//! `data/tile_paths.json`.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::app::layer::TileKind;

const TILES: &str = include_str!("../../../data/tiles.json");
const PATHS: &str = include_str!("../../../data/tile_paths.json");

#[derive(Clone, Debug, Deserialize)]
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
}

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
            serde_json::from_str(PATHS).expect("data/tile_paths.json is valid");
        for (kind, entry) in paths {
            let spec = tiles.entry(kind).or_default();
            for t in entry["transitions"].as_array().into_iter().flatten() {
                let (from, to) = (port(&t["from"]), port(&t["to"]));
                let switch = match &t["result"] {
                    Value::Number(n) => {
                        let need = t["condition"].as_i64().unwrap_or(0);
                        n.as_i64().map(|result| (need as i32, result as i32))
                    }
                    _ => None,
                };
                spec.transitions.push(Transition { from, to, switch });
                if t["reversible"].as_bool() == Some(true) {
                    spec.transitions.push(Transition {
                        from: to,
                        to: from,
                        switch: None,
                    });
                }
            }
        }
        Catalogue { tiles }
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
