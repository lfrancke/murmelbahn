//! Serialises a SkyTrax course (save format 7) to the bytes the app stores.
//!
//! The layout mirrors the reader field by field: little-endian integers, a
//! length prefix before every list, and a SHA-256 over all preceding bytes at
//! the end.

use deku::{DekuContainerWrite, DekuError};
use sha2::{Digest, Sha256};

use crate::app::course::{CourseMetaData, CourseSaveDataVersion, HexVector, SaveDataHeader};
use crate::app::layer::{CellConstructionData, TileTowerConstructionData, TileTowerTreeNodeData};
use crate::app::pillar::PillarConstructionData;
use crate::app::rail::{RailConstructionData, RailConstructionExitIdentifier};
use crate::app::skytrax;
use crate::app::wall::{WallBalconyConstructionData, WallConstructionData};

/// Retainer id the app writes for a tile that holds nothing.
const NO_RETAINER: i32 = -2147483647;

/// Value the app writes for an unset power signal or light mode.
const NO_MODE: u32 = 2147483648;

/// The complete file for a SkyTrax course, including the trailing checksum.
pub fn skytrax_course_bytes(
    header: &SaveDataHeader,
    course: &skytrax::Course,
) -> Result<Vec<u8>, DekuError> {
    let mut w = Writer::default();
    w.bytes(&header.guid.to_le_bytes());
    w.bytes(&CourseSaveDataVersion::SkyTrax.to_bytes()?);
    w.meta(&course.meta_data)?;
    w.bytes(&course.generation.to_bytes()?);

    w.len(course.layers.len());
    for layer in &course.layers {
        w.i32(layer.layer_id);
        w.bytes(&layer.layer_kind.to_bytes()?);
        w.hex(&layer.position);
        w.i32(layer.small_stacker_height);
        w.len(layer.cells.len());
        for cell in &layer.cells {
            w.cell(cell)?;
        }
    }

    w.len(course.rails.len());
    for rail in &course.rails {
        w.rail(rail)?;
    }

    w.len(course.pillars.len());
    for pillar in &course.pillars {
        w.pillar(pillar);
    }

    w.len(course.walls.len());
    for wall in &course.walls {
        w.wall(wall)?;
    }

    w.len(course.connectors.len());
    for connector in &course.connectors {
        w.i32(connector.pos_x);
        w.i32(connector.pos_y);
        w.i32(connector.height);
    }

    let checksum = Sha256::digest(&w.out);
    w.bytes(&checksum);
    Ok(w.out)
}

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn bytes(&mut self, b: &[u8]) {
        self.out.extend_from_slice(b);
    }

    fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    fn len(&mut self, n: usize) {
        self.i32(i32::try_from(n).expect("list longer than i32::MAX"));
    }

    fn hex(&mut self, h: &HexVector) {
        // The reader takes y before x.
        self.i32(h.y);
        self.i32(h.x);
    }

    fn meta(&mut self, m: &CourseMetaData) -> Result<(), DekuError> {
        self.bytes(&m.creation_timestamp.to_le_bytes());
        let title = m.title.as_bytes();
        let len = u8::try_from(title.len())
            .map_err(|_| DekuError::Assertion("course title longer than 255 bytes".into()))?;
        self.bytes(&[len]);
        self.bytes(title);
        self.i32(m.order_number);
        self.bytes(&m.course_kind.to_bytes()?);
        self.bytes(&m.objective_kind.to_bytes()?);
        self.i32(m.difficulty);
        self.bytes(&[u8::from(m.completed)]);
        Ok(())
    }

    fn cell(&mut self, cell: &CellConstructionData) -> Result<(), DekuError> {
        self.hex(&cell.local_hex_position);
        self.tree(&cell.tree_node_data)
    }

    fn tree(&mut self, node: &TileTowerTreeNodeData) -> Result<(), DekuError> {
        self.i32(node.index);
        self.len(node.children.len());
        self.tile(&node.construction_data)?;
        for child in &node.children {
            self.tree(child)?;
        }
        Ok(())
    }

    fn tile(&mut self, t: &TileTowerConstructionData) -> Result<(), DekuError> {
        self.bytes(&t.kind.to_bytes()?);
        self.i32(t.height_in_small_stacker);
        self.i32(t.hex_rotation);
        self.i32(t.retainer_id.unwrap_or(NO_RETAINER));
        match &t.power_signal_mode {
            Some(mode) => self.bytes(&mode.to_bytes()?),
            None => self.u32(NO_MODE),
        }
        match &t.light_stone_color_mode {
            Some(mode) => self.bytes(&mode.to_bytes()?),
            None => self.u32(NO_MODE),
        }
        Ok(())
    }

    fn exit(&mut self, e: &RailConstructionExitIdentifier) {
        self.i32(e.retainer_id);
        self.hex(&e.cell_local_hex_pos);
        self.i32(e.side_hex_rot);
        self.bytes(&e.exit_local_pos_y.unwrap_or(-1.0).to_le_bytes());
    }

    fn rail(&mut self, r: &RailConstructionData) -> Result<(), DekuError> {
        self.exit(&r.exit_1_identifier);
        self.exit(&r.exit_2_identifier);
        self.bytes(&r.rail_kind.to_bytes()?);
        Ok(())
    }

    fn pillar(&mut self, p: &PillarConstructionData) {
        self.i32(p.lower_layer_id);
        self.hex(&p.lower_cell_local_position);
        self.i32(p.upper_layer_id);
        self.hex(&p.upper_cell_local_position);
    }

    fn wall(&mut self, wall: &WallConstructionData) -> Result<(), DekuError> {
        self.i32(wall.lower_stacker_tower_1_retainer_id);
        self.hex(&wall.lower_stacker_tower_1_local_hex_pos);
        self.i32(wall.lower_stacker_tower_2_retainer_id);
        self.hex(&wall.lower_stacker_tower_2_local_hex_pos);
        self.len(wall.balcony_construction_datas.len());
        for balcony in &wall.balcony_construction_datas {
            self.balcony(balcony)?;
        }
        Ok(())
    }

    fn balcony(&mut self, b: &WallBalconyConstructionData) -> Result<(), DekuError> {
        self.i32(b.retainer_id);
        self.bytes(&b.wall_side.to_bytes()?);
        self.i32(b.wall_coordinate.column);
        self.i32(b.wall_coordinate.row);
        self.bytes(&[u8::from(b.cell_construction_datas.is_some())]);
        if let Some(cell) = &b.cell_construction_datas {
            self.cell(cell)?;
        }
        Ok(())
    }
}
