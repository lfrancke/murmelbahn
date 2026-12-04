//! `data/tiles.json` lists the exits of each tile kind. Its keys must stay
//! valid `TileKind` names, so a renamed variant cannot leave a dead entry.

use murmelbahn_lib::app::layer::TileKind;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tile {
    exits: Vec<Exit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exit {
    side: u8,
    #[allow(dead_code)]
    height: f32,
    #[allow(dead_code)]
    railable: bool,
    #[allow(dead_code)]
    skytrax_rails: bool,
}

#[test]
fn tile_data_matches_tile_kinds() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/tiles.json");
    let text = std::fs::read_to_string(&path).expect("read data/tiles.json");
    let tiles: HashMap<String, Tile> = serde_json::from_str(&text).expect("valid tile data");

    for (name, tile) in &tiles {
        let kind: TileKind = serde_json::from_value(serde_json::Value::String(name.clone()))
            .unwrap_or_else(|_| panic!("{name} is not a TileKind"));
        assert!(!matches!(kind, TileKind::Unknown(_)), "{name}");
        for exit in &tile.exits {
            assert!(exit.side < 6, "{name}: side {}", exit.side);
        }
    }
}
