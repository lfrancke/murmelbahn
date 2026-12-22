use crate::app::bounds::fits;
use deku::prelude::*;
use serde::Serialize;

use crate::app::course::{
    CourseElementGeneration, CourseMetaData, CourseSaveDataVersion, HexVector,
};
use crate::app::layer::{LayerKind, TileKind};
use crate::app::pillar::PillarConstructionData;
use crate::app::rail::RailConstructionData;

#[derive(Debug, DekuRead, Serialize)]
#[deku(id_type = "u32")]
pub enum RopeKind {
    #[deku(id = "0")]
    None,
    #[deku(id = "1")]
    Straight,
    #[deku(id = "3")]
    TODO,

    /// A discriminant this parser version does not define, for example one
    /// introduced by a newer app release. Keeping the raw value consumes the
    /// fixed four-byte tag so the rest of the course still parses.
    #[deku(id_pat = "_")]
    Unknown(u32),
}

#[deku_derive(DekuRead)]
#[derive(Debug, Serialize)]
#[deku(ctx = "version: CourseSaveDataVersion")]
pub struct Course {
    pub meta_data: CourseMetaData,

    #[deku(temp, assert = "fits(*layer_construction_data_size, 8)")]
    layer_construction_data_size: u32,
    #[deku(count = "layer_construction_data_size")]
    pub layer_construction_data: Vec<LayerConstructionData>,

    #[deku(temp, assert = "fits(*rail_construction_data_size, 8)")]
    rail_construction_data_size: u32,
    #[deku(ctx = "version")]
    #[deku(count = "rail_construction_data_size")]
    pub rail_construction_data: Vec<RailConstructionData>,

    #[deku(temp, assert = "fits(*pillar_construction_data_size, 8)")]
    pillar_construction_data_size: u32,
    #[deku(count = "pillar_construction_data_size")]
    pub pillar_construction_data: Vec<PillarConstructionData>,

    #[deku(temp, assert = "fits(*rope_construction_data_size, 8)")]
    rope_construction_data_size: u32,
    #[deku(count = "rope_construction_data_size")]
    pub rope_construction_data: Vec<RopeConstructionData>,

    pub generation: CourseElementGeneration,
}

#[deku_derive(DekuRead)]
#[derive(Debug, Serialize)]
pub struct CellConstructionData {
    pub hex_rotation: i32,
    pub local_hex_position: HexVector,

    #[deku(temp, assert = "fits(*tile_kind_size, 4)")]
    tile_kind_size: i32,
    #[deku(count = "tile_kind_size")]
    pub tile_kinds: Vec<TileKind>,
}

// TODO: Can this at least be generic over CellConstructionData? Check deku
#[deku_derive(DekuRead)]
#[derive(Debug, Serialize)]
pub struct LayerConstructionData {
    pub layer_id: i32,
    pub layer_kind: LayerKind,
    pub layer_height: f32,
    pub hex_vector: HexVector,

    #[deku(temp, assert = "fits(*cell_construction_data_size, 8)")]
    cell_construction_data_size: i32,
    #[deku(count = "cell_construction_data_size")]
    pub cell_construction_data: Vec<CellConstructionData>,
}

#[derive(Debug, DekuRead, Serialize)]
pub struct RopeConstructionData {
    pub start_tile_layer_index: u32,
    pub start_tile_local_hex_pos: HexVector,
    pub end_tile_layer_index: u32,
    pub end_tile_local_hex_pos: HexVector,
    pub rope_kind: RopeKind,
}
