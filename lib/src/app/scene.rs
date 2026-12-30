//! A course flattened into pieces with world positions, for drawing it and
//! for anything else that needs to know where a piece stands.
//!
//! Positions are discrete: cells are the format's axial hex coordinates
//! (`[x, y]`), heights are counts of small stackers. Converting to metric needs
//! [`CELL_RADIUS`], [`EXIT_DISTANCE`] and [`SMALL_STACKER_HEIGHT`]. Cell
//! `[x, y]` has its centre at `(1.5 * R * x, sqrt(3) * R * (y + x / 2))` on the
//! ground plane.

use serde::Serialize;
use std::collections::BTreeMap;

use crate::app::bom::{CountContext, hex_direction, straight_length, walk, wall_side_direction};
use crate::app::course::{Course, HexVector};
use crate::app::layer::{LayerKind, TileKind};
use crate::app::placement::{PlacedTile, SIDE_OFFSETS, StraightRailLength};
use crate::app::rail::{RailConstructionData, RailConstructionExitIdentifier, RailKind};
use crate::app::wall::{WallConstructionData, WallSide};
use crate::generate::catalogue::{Catalogue, Exit, Port, TileSpec};

/// Bumped whenever a field changes meaning, so clients can refuse old data.
pub const SCENE_VERSION: u32 = 11;
pub const CELL_RADIUS: f32 = 2.5;
pub const EXIT_DISTANCE: f32 = 2.1;
pub const SMALL_STACKER_HEIGHT: f32 = 0.36;

/// Exit height above the tile's underside for formats that store none. It is
/// the most common stored value for classic tiles.
const DEFAULT_EXIT_HEIGHT: f32 = 0.27;

#[derive(Debug, Serialize)]
pub struct Scene {
    pub version: u32,
    pub layers: Vec<SceneLayer>,
    /// In a stable order: a tile's position in this list is its id, which
    /// marble routes refer to.
    pub tiles: Vec<PlacedTile>,
    pub pillars: Vec<ScenePillar>,
    pub walls: Vec<SceneWall>,
    pub rails: Vec<SceneRail>,
    pub connectors: Vec<SceneConnector>,
    /// Exits of every tile kind in `tiles`, in the tile's own frame.
    pub exits: BTreeMap<String, Vec<Exit>>,
    /// Pairs of sides joined by a groove, for every tile kind in `tiles`, in
    /// the tile's own frame. Kinds without known paths have none.
    pub grooves: BTreeMap<String, Vec<[u8; 2]>>,
    /// Bridges unfolded onto the piece at their far end, like a rail from the
    /// bridge tile to that piece.
    pub spans: Vec<SceneSpan>,
    /// Ziplines: each start with the end piece its rope runs to.
    pub ropes: Vec<SceneRope>,
}

#[derive(Debug, Serialize)]
pub struct SceneRope {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Serialize)]
pub struct SceneSpan {
    /// The bridge tile.
    pub tile: usize,
    /// The tile the bridge comes down on.
    pub target: usize,
    pub ends: [SceneRailEnd; 2],
}

#[derive(Debug, Serialize)]
pub struct SceneLayer {
    pub id: i32,
    pub kind: LayerKind,
    pub cell: [i32; 2],
    /// Lower edge, in small stackers.
    pub lower: i32,
    /// Build surface, in small stackers.
    pub upper: i32,
}

/// A stacker column between a retainer and the layer resting on it.
#[derive(Debug, Serialize)]
pub struct ScenePillar {
    pub cell: [i32; 2],
    pub lower: i32,
    pub upper: i32,
}

#[derive(Debug, Serialize)]
pub struct SceneWall {
    /// Cells of the two stacker towers the wall hangs between.
    pub from: [i32; 2],
    pub to: [i32; 2],
    /// Top of the first tower, where the wall starts, in small stackers.
    pub base: i32,
    pub balconies: Vec<SceneBalcony>,
}

#[derive(Debug, Serialize)]
pub struct SceneBalcony {
    pub id: i32,
    pub cell: [i32; 2],
    /// Cell of the wall the balcony hangs on.
    pub wall_cell: [i32; 2],
    pub column: i32,
    pub row: i32,
    pub east: bool,
    /// Build surface of the balcony, in small stackers.
    pub level: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct SceneRail {
    pub kind: RailKind,
    /// Set for straight rails only.
    pub length: Option<StraightRailLength>,
    pub ends: [SceneRailEnd; 2],
}

impl SceneRail {
    /// A rail between two exits, each given as cell, world side and height
    /// in world units.
    pub fn between(
        kind: RailKind,
        length: Option<StraightRailLength>,
        a: ([i32; 2], i32, f32),
        b: ([i32; 2], i32, f32),
    ) -> SceneRail {
        let end = |(cell, side, y): ([i32; 2], i32, f32)| SceneRailEnd {
            cell,
            side,
            point: Some(exit_point(cell, side, y)),
        };
        SceneRail {
            kind,
            length,
            ends: [end(a), end(b)],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SceneRailEnd {
    pub cell: [i32; 2],
    /// World side the exit faces, indexing the neighbour offsets
    /// `(0,-1) (1,-1) (1,0) (0,1) (-1,1) (-1,0)`.
    pub side: i32,
    /// World position of the exit, in world units (x, height, z).
    pub point: Option<[f32; 3]>,
}

/// A SkyTrax connector, in the format's own vertex coordinates.
#[derive(Debug, Serialize)]
pub struct SceneConnector {
    pub x: i32,
    pub y: i32,
    pub height: i32,
}

impl Scene {
    pub fn from_course(course: &Course) -> Scene {
        let context = walk(course);
        let mut scene = Scene {
            version: SCENE_VERSION,
            layers: Vec::new(),
            tiles: context.placement.tiles(&context.retainer_positions),
            pillars: Vec::new(),
            walls: Vec::new(),
            rails: Vec::new(),
            connectors: Vec::new(),
            exits: BTreeMap::new(),
            grooves: BTreeMap::new(),
            spans: Vec::new(),
            ropes: Vec::new(),
        };
        let layer = |id: i32, kind: &LayerKind, cell: &HexVector| {
            let height = context.retainer_heights.get(&id);
            SceneLayer {
                id,
                kind: kind.clone(),
                cell: [cell.x, cell.y],
                lower: height.map_or(0, |h| h.lower),
                upper: height.map_or(0, |h| h.upper),
            }
        };
        match course {
            Course::ZiplineAdded2019(course) => {
                for l in &course.layer_construction_data {
                    scene
                        .layers
                        .push(layer(l.layer_id, &l.layer_kind, &l.hex_vector));
                    scene.tiles.extend(zipline_tiles(l, &context));
                }
                scene.pillars = pillars(&course.pillar_construction_data, &context);
                scene.rails = rails(&course.rail_construction_data, &context);
            }
            Course::Power2022(course)
            | Course::Pro2020(course)
            | Course::LightStones2023(course) => {
                for l in &course.layer_construction_data {
                    scene
                        .layers
                        .push(layer(l.layer_id, &l.layer_kind, &l.world_hex_position));
                }
                scene.pillars = pillars(&course.pillar_construction_data, &context);
                scene.walls = walls(&course.wall_construction_data, &context);
                scene.rails = rails(&course.rail_construction_data, &context);
            }
            Course::SkyTrax(course) => {
                for l in &course.layers {
                    scene
                        .layers
                        .push(layer(l.layer_id, &l.layer_kind, &l.position));
                }
                scene.pillars = pillars(&course.pillars, &context);
                scene.walls = walls(&course.walls, &context);
                scene.rails = rails(&course.rails, &context);
                scene.connectors = course
                    .connectors
                    .iter()
                    .map(|c| SceneConnector {
                        x: c.pos_x,
                        y: c.pos_y,
                        height: c.height,
                    })
                    .collect();
            }
        }
        if !course_stores_exit_heights(course) {
            scene.place_unstored_exits();
        }
        scene.fill_piece_data();
        scene
    }

    /// A scene from pieces placed by hand, with exits, grooves, bridges and
    /// ropes filled in as for a course.
    pub fn from_pieces(
        layers: Vec<SceneLayer>,
        tiles: Vec<PlacedTile>,
        rails: Vec<SceneRail>,
    ) -> Scene {
        let mut scene = Scene {
            version: SCENE_VERSION,
            layers,
            tiles,
            pillars: Vec::new(),
            walls: Vec::new(),
            rails,
            connectors: Vec::new(),
            exits: BTreeMap::new(),
            grooves: BTreeMap::new(),
            spans: Vec::new(),
            ropes: Vec::new(),
        };
        scene.fill_piece_data();
        scene
    }

    /// Puts other tiles and rails in the place of the scene's own.
    pub(crate) fn replace_pieces(&mut self, tiles: Vec<PlacedTile>, rails: Vec<SceneRail>) {
        self.tiles = tiles;
        self.rails = rails;
        self.exits.clear();
        self.grooves.clear();
        self.fill_piece_data();
    }

    /// Looks up what the catalogue knows about the scene's pieces.
    fn fill_piece_data(&mut self) {
        let scene = self;
        let catalogue = Catalogue::shared();
        for tile in &scene.tiles {
            let name = format!("{:?}", tile.kind);
            if scene.exits.contains_key(&name) {
                continue;
            }
            let spec = catalogue.get(&tile.kind);
            scene
                .grooves
                .insert(name.clone(), spec.map(grooves).unwrap_or_default());
            scene
                .exits
                .insert(name, spec.map(|s| s.exits.clone()).unwrap_or_default());
        }
        scene.spans = spans(&scene.tiles, catalogue);
        scene.ropes = ropes(&scene.tiles, catalogue);
    }

    /// Puts rail ends of formats without stored exit heights on the lowest
    /// exit of a tile in their cell that faces the same way.
    fn place_unstored_exits(&mut self) {
        let catalogue = Catalogue::shared();
        for end in self.rails.iter_mut().flat_map(|r| r.ends.iter_mut()) {
            let Some(point) = end.point.as_mut() else {
                continue;
            };
            let height = self
                .tiles
                .iter()
                .filter(|t| t.cell == end.cell)
                .filter_map(|t| {
                    let local = (end.side + t.rotation).rem_euclid(6) as u8;
                    let exit = catalogue
                        .get(&t.kind)?
                        .exits
                        .iter()
                        .filter(|e| e.side == local);
                    exit.map(|e| t.level as f32 * SMALL_STACKER_HEIGHT + e.height)
                        .reduce(f32::min)
                })
                .reduce(f32::min);
            if let Some(height) = height {
                point[1] = height;
            }
        }
    }
}

fn grooves(spec: &TileSpec) -> Vec<[u8; 2]> {
    let mut pairs: Vec<[u8; 2]> = spec
        .transitions
        .iter()
        .filter_map(|t| match (t.from, t.to) {
            (Port::Side(a), Port::Side(b)) if a != b => Some([a.min(b), a.max(b)]),
            _ => None,
        })
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// Where each bridge comes down: the piece `cells` cells away in the
/// direction the bridge unfolds, with an entry facing back at a height the
/// bridge can reach. Of several, the one closest below the bridge's end.
pub(crate) fn spans(tiles: &[PlacedTile], catalogue: &Catalogue) -> Vec<SceneSpan> {
    let mut out = Vec::new();
    for (i, tile) in tiles.iter().enumerate() {
        let Some(bridge) = catalogue.get(&tile.kind).and_then(|s| s.bridge.as_ref()) else {
            continue;
        };
        let side = (i32::from(bridge.to) - tile.rotation).rem_euclid(6);
        let (dq, dr) = SIDE_OFFSETS[side as usize];
        let far = [
            tile.cell[0] + dq * bridge.cells,
            tile.cell[1] + dr * bridge.cells,
        ];
        let back = (side + 3) % 6;
        let start = tile.level as f32 * SMALL_STACKER_HEIGHT + bridge.height;
        let target = tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.cell == far)
            .filter_map(|(j, t)| {
                let local = (back + t.rotation).rem_euclid(6) as u8;
                let spec = catalogue.get(&t.kind)?;
                spec.exits
                    .iter()
                    .filter(|e| e.side == local)
                    .map(|e| t.level as f32 * SMALL_STACKER_HEIGHT + e.height)
                    .filter(|y| (bridge.lowest..=0.1).contains(&(y - start)))
                    .reduce(f32::max)
                    .map(|y| (j, y))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((j, y)) = target else { continue };
        out.push(SceneSpan {
            tile: i,
            target: j,
            ends: [
                SceneRailEnd {
                    cell: tile.cell,
                    side,
                    point: Some(exit_point(tile.cell, side, start)),
                },
                SceneRailEnd {
                    cell: far,
                    side: back,
                    point: Some(exit_point(far, back, y)),
                },
            ],
        });
    }
    out
}

/// The end piece of each zipline start. The course format stores no rope. In
/// every corpus course with a working zipline the end sits `cells` cells from
/// the start over its `toward` side, turned to face away from it.
pub(crate) fn ropes(tiles: &[PlacedTile], catalogue: &Catalogue) -> Vec<SceneRope> {
    tiles
        .iter()
        .enumerate()
        .filter_map(|(i, tile)| {
            let rope = catalogue.get(&tile.kind)?.rope.as_ref()?;
            let side = (i32::from(rope.toward) - tile.rotation).rem_euclid(6);
            let (dq, dr) = SIDE_OFFSETS[side as usize];
            let far = [
                tile.cell[0] + dq * rope.cells,
                tile.cell[1] + dr * rope.cells,
            ];
            let end = tiles
                .iter()
                .position(|t| t.cell == far && t.kind == rope.end)?;
            Some(SceneRope { start: i, end })
        })
        .collect()
}

/// World position of the exit on world `side` of `cell`, at height `y`.
pub(crate) fn exit_point(cell: [i32; 2], side: i32, y: f32) -> [f32; 3] {
    let centre = |q: i32, r: i32| {
        let (q, r) = (q as f32, r as f32);
        (
            1.5 * CELL_RADIUS * q,
            CELL_RADIUS * 3f32.sqrt() * (r + q / 2.0),
        )
    };
    let (dq, dr) = SIDE_OFFSETS[side.rem_euclid(6) as usize];
    let (cx, cz) = centre(cell[0], cell[1]);
    let (nx, nz) = centre(cell[0] + dq, cell[1] + dr);
    let along = EXIT_DISTANCE / (CELL_RADIUS * 3f32.sqrt());
    [cx + (nx - cx) * along, y, cz + (nz - cz) * along]
}

fn course_stores_exit_heights(course: &Course) -> bool {
    !matches!(course, Course::ZiplineAdded2019(_))
}

fn cell_of(context: &CountContext, retainer: i32, local: &HexVector) -> Option<[i32; 2]> {
    let (q, r) = context
        .placement
        .retainer_cell(retainer, &context.retainer_positions)?;
    Some([q + local.x, r + local.y])
}

/// The 2019 format stores each cell as a bottom-up list of tile kinds without
/// heights, so stackers in the list raise the tiles above them.
fn zipline_tiles(
    layer: &crate::app::ziplineadded2019::LayerConstructionData,
    context: &CountContext,
) -> Vec<PlacedTile> {
    let surface = context
        .retainer_heights
        .get(&layer.layer_id)
        .map_or(0, |h| h.upper);
    let mut tiles = Vec::new();
    for cell in &layer.cell_construction_data {
        let mut level = surface;
        let mut stackers = 0;
        for kind in &cell.tile_kinds {
            let rise = match kind {
                TileKind::Stacker => 2,
                TileKind::StackerSmall => 1,
                _ => 0,
            };
            if rise > 0 {
                level += rise;
                stackers += rise;
                continue;
            }
            tiles.push(PlacedTile {
                kind: kind.clone(),
                cell: [
                    layer.hex_vector.x + cell.local_hex_position.x,
                    layer.hex_vector.y + cell.local_hex_position.y,
                ],
                level,
                stackers,
                rotation: cell.hex_rotation,
                retainer: None,
                holder: layer.layer_id,
            });
            stackers = 0;
        }
    }
    tiles
}

fn pillars(
    pillars: &[crate::app::pillar::PillarConstructionData],
    context: &CountContext,
) -> Vec<ScenePillar> {
    pillars
        .iter()
        .filter_map(|p| {
            Some(ScenePillar {
                cell: cell_of(context, p.lower_layer_id, &p.lower_cell_local_position)?,
                lower: context.retainer_heights.get(&p.lower_layer_id)?.upper,
                upper: context.retainer_heights.get(&p.upper_layer_id)?.lower,
            })
        })
        .collect()
}

fn walls(walls: &[WallConstructionData], context: &CountContext) -> Vec<SceneWall> {
    walls
        .iter()
        .filter_map(|wall| {
            let from = context
                .retainer_positions
                .get(&wall.lower_stacker_tower_1_retainer_id)?
                .add(&wall.lower_stacker_tower_1_local_hex_pos);
            let to = context
                .retainer_positions
                .get(&wall.lower_stacker_tower_2_retainer_id)?
                .add(&wall.lower_stacker_tower_2_local_hex_pos);
            let direction = hex_direction(&from, &to);
            let base = context
                .retainer_heights
                .get(&wall.lower_stacker_tower_1_retainer_id)
                .map_or(0, |h| h.upper);
            let balconies = wall
                .balcony_construction_datas
                .iter()
                .map(|b| {
                    let wall_cell =
                        from.hex_vector_in_distance(&direction, b.wall_coordinate.column);
                    let cell = wall_cell.neighbor(&wall_side_direction(&direction, &b.wall_side));
                    SceneBalcony {
                        id: b.retainer_id,
                        cell: [cell.x, cell.y],
                        wall_cell: [wall_cell.x, wall_cell.y],
                        column: b.wall_coordinate.column,
                        row: b.wall_coordinate.row,
                        east: matches!(b.wall_side, WallSide::East),
                        level: base + 2 * b.wall_coordinate.row + 2,
                    }
                })
                .collect();
            Some(SceneWall {
                from: [from.x, from.y],
                to: [to.x, to.y],
                base,
                balconies,
            })
        })
        .collect()
}

fn rails(rails: &[RailConstructionData], context: &CountContext) -> Vec<SceneRail> {
    let end = |exit: &RailConstructionExitIdentifier| {
        Some(SceneRailEnd {
            cell: cell_of(context, exit.retainer_id, &exit.cell_local_hex_pos)?,
            side: exit.side_hex_rot,
            point: context.placement.exit_point(
                exit,
                &context.retainer_positions,
                DEFAULT_EXIT_HEIGHT,
            ),
        })
    };
    rails
        .iter()
        .filter(|r| !matches!(r.materialized, Some(false)))
        .filter_map(|r| {
            Some(SceneRail {
                kind: r.rail_kind.clone(),
                length: (r.rail_kind == RailKind::Straight)
                    .then(|| straight_length(r, context))
                    .flatten(),
                ends: [end(&r.exit_1_identifier)?, end(&r.exit_2_identifier)?],
            })
        })
        .collect()
}
