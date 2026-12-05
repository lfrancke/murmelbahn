//! Rejects courses whose numbers lie far outside anything the app builds.
//!
//! The counting, placement and flow code add up heights and positions freely.
//! A damaged file can carry values near `i32::MAX`, which would overflow
//! there. Real courses stay within a few hundred cells and a few thousand
//! small stackers, so anything beyond [`LIMIT`] is treated as corrupt.

use crate::app::course::{Course, HexVector};
use crate::app::layer::{CellConstructionData, TileTowerTreeNodeData};
use crate::app::pillar::PillarConstructionData;
use crate::app::rail::{RailConstructionData, RailConstructionExitIdentifier};
use crate::app::wall::WallConstructionData;

/// Largest absolute coordinate, height in small stackers, rotation or wall
/// coordinate a plausible course uses.
const LIMIT: i32 = 10_000;

/// Explains the first implausible value, or `None` when the course is fine.
pub(crate) fn problem(course: &Course) -> Option<String> {
    match course {
        Course::ZiplineAdded2019(c) => {
            for layer in &c.layer_construction_data {
                if let Some(p) = height(layer.layer_height).or_else(|| hex(&layer.hex_vector)) {
                    return Some(p);
                }
                for cell in &layer.cell_construction_data {
                    if let Some(p) =
                        hex(&cell.local_hex_position).or_else(|| int(cell.hex_rotation))
                    {
                        return Some(p);
                    }
                }
            }
            rails(&c.rail_construction_data).or_else(|| pillars(&c.pillar_construction_data))
        }
        Course::Power2022(c) | Course::Pro2020(c) | Course::LightStones2023(c) => {
            for layer in &c.layer_construction_data {
                if let Some(p) = height(layer.layer_height)
                    .or_else(|| hex(&layer.world_hex_position))
                    .or_else(|| cells(&layer.cell_construction_datas))
                {
                    return Some(p);
                }
            }
            rails(&c.rail_construction_data)
                .or_else(|| pillars(&c.pillar_construction_data))
                .or_else(|| walls(&c.wall_construction_data))
        }
        Course::SkyTrax(c) => {
            for layer in &c.layers {
                if let Some(p) = hex(&layer.position)
                    .or_else(|| int(layer.small_stacker_height))
                    .or_else(|| cells(&layer.cells))
                {
                    return Some(p);
                }
            }
            for connector in &c.connectors {
                if let Some(p) = int(connector.pos_x)
                    .or_else(|| int(connector.pos_y))
                    .or_else(|| int(connector.height))
                {
                    return Some(p);
                }
            }
            rails(&c.rails)
                .or_else(|| pillars(&c.pillars))
                .or_else(|| walls(&c.walls))
        }
    }
}

fn int(value: i32) -> Option<String> {
    (value.abs_diff(0) > LIMIT.unsigned_abs()).then(|| format!("value {value} out of range"))
}

fn hex(v: &HexVector) -> Option<String> {
    int(v.x).or_else(|| int(v.y))
}

/// Layer heights and exit heights are floats in world units.
fn height(value: f32) -> Option<String> {
    (!value.is_finite() || value.abs() > LIMIT as f32)
        .then(|| format!("height {value} out of range"))
}

fn cells(cells: &[CellConstructionData]) -> Option<String> {
    cells
        .iter()
        .find_map(|c| hex(&c.local_hex_position).or_else(|| tree(&c.tree_node_data)))
}

fn tree(node: &TileTowerTreeNodeData) -> Option<String> {
    let tile = &node.construction_data;
    int(tile.height_in_small_stacker)
        .or_else(|| int(tile.hex_rotation))
        .or_else(|| int(node.index))
        .or_else(|| node.children.iter().find_map(tree))
}

fn exit(e: &RailConstructionExitIdentifier) -> Option<String> {
    hex(&e.cell_local_hex_pos)
        .or_else(|| int(e.side_hex_rot))
        .or_else(|| e.exit_local_pos_y.and_then(height))
}

fn rails(rails: &[RailConstructionData]) -> Option<String> {
    rails
        .iter()
        .find_map(|r| exit(&r.exit_1_identifier).or_else(|| exit(&r.exit_2_identifier)))
}

fn pillars(pillars: &[PillarConstructionData]) -> Option<String> {
    pillars.iter().find_map(|p| {
        hex(&p.lower_cell_local_position).or_else(|| hex(&p.upper_cell_local_position))
    })
}

fn walls(walls: &[WallConstructionData]) -> Option<String> {
    walls.iter().find_map(|w| {
        hex(&w.lower_stacker_tower_1_local_hex_pos)
            .or_else(|| hex(&w.lower_stacker_tower_2_local_hex_pos))
            .or_else(|| {
                w.balcony_construction_datas.iter().find_map(|b| {
                    int(b.wall_coordinate.column)
                        .or_else(|| int(b.wall_coordinate.row))
                        .or_else(|| {
                            b.cell_construction_datas.as_ref().and_then(|c| {
                                hex(&c.local_hex_position).or_else(|| tree(&c.tree_node_data))
                            })
                        })
                })
            })
    })
}
