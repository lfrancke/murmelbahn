//! Garbled course files never panic the parser, the bill of materials, the
//! scene or the flow model. Corpus courses get a few bytes overwritten at
//! pseudo-random positions; whatever still parses must count and place
//! without a panic. The fixtures are local-only, so the test skips when they
//! are absent.

use murmelbahn_lib::app::BillOfMaterials;
use murmelbahn_lib::app::course::{
    CourseElementGeneration, CourseKind, CourseMetaData, CourseSaveDataVersion, HexVector,
    ObjectiveKind, SaveDataHeader, SavedCourse,
};
use murmelbahn_lib::app::layer::{
    CellConstructionData, LayerKind, TileKind, TileTowerConstructionData, TileTowerTreeNodeData,
};
use murmelbahn_lib::app::scene::Scene;
use murmelbahn_lib::app::skytrax;
use murmelbahn_lib::app::write::skytrax_course_bytes;
use murmelbahn_lib::generate::catalogue::Catalogue;
use murmelbahn_lib::generate::flow::{Board, routes};
use murmelbahn_lib::physical::BillOfMaterials as PhysicalBillOfMaterials;
use std::path::PathBuf;

const COURSES: usize = 60;
const MUTATIONS_PER_COURSE: u64 = 25;

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

#[test]
fn garbled_courses_do_not_panic() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!("tests/test-data not present, skipping");
        return;
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "course"))
        .collect();
    paths.sort();
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let (mut parsed, mut tried) = (0, 0);
    let mut panics = Vec::new();
    for path in paths.iter().take(COURSES) {
        let original = std::fs::read(path).expect("fixture reads");
        for _ in 0..MUTATIONS_PER_COURSE {
            let mut bytes = original.clone();
            // Leave the header alone sometimes, so mutations reach the body.
            for _ in 0..(1 + next(&mut state) % 4) {
                let at = (next(&mut state) as usize) % bytes.len();
                bytes[at] = next(&mut state) as u8;
            }
            tried += 1;
            let result = std::panic::catch_unwind(|| {
                let Ok(course) = SavedCourse::from_bytes(&bytes) else {
                    return false;
                };
                let scene = Scene::from_course(&course.course);
                let _ = routes(&Board::from_scene(&scene), Catalogue::shared());
                let _ = PhysicalBillOfMaterials::try_from(BillOfMaterials::from(course.course));
                true
            });
            match result {
                Ok(true) => parsed += 1,
                Ok(false) => {}
                Err(_) => panics.push(path.file_name().unwrap().to_string_lossy().into_owned()),
            }
        }
    }
    eprintln!(
        "{tried} garbled courses, {parsed} still parse, {} panicked",
        panics.len()
    );
    assert!(panics.is_empty(), "panicked on: {}", panics.join(", "));
}

/// A course whose only cell holds `depth` tiles standing on each other.
fn stacked(depth: usize) -> Vec<u8> {
    let tile = || TileTowerConstructionData {
        kind: TileKind::Curve,
        height_in_small_stacker: 1,
        hex_rotation: 0,
        retainer_id: None,
        power_signal_mode: None,
        light_stone_color_mode: None,
    };
    let node = |children| TileTowerTreeNodeData {
        index: 0,
        construction_data: tile(),
        children,
    };
    let mut tree = node(Vec::new());
    for _ in 1..depth {
        tree = node(vec![tree]);
    }
    let course = skytrax::Course {
        meta_data: CourseMetaData {
            creation_timestamp: 0,
            title: String::new(),
            order_number: 0,
            course_kind: CourseKind::Custom,
            objective_kind: ObjectiveKind::None,
            difficulty: 0,
            completed: false,
        },
        generation: CourseElementGeneration::Pro,
        layers: vec![skytrax::Layer {
            layer_id: 1,
            layer_kind: LayerKind::BaseLayerPiece,
            position: HexVector::new(0, 0),
            small_stacker_height: 0,
            cells: vec![CellConstructionData {
                local_hex_position: HexVector::new(0, 0),
                tree_node_data: tree,
            }],
        }],
        rails: Vec::new(),
        pillars: Vec::new(),
        walls: Vec::new(),
        connectors: Vec::new(),
    };
    let header = SaveDataHeader {
        guid: 0,
        version: CourseSaveDataVersion::SkyTrax,
    };
    let bytes = skytrax_course_bytes(&header, &course).expect("writes");
    // The derived drop of a deep tree recurses too.
    std::mem::forget(course);
    bytes
}

/// A list length the file cannot hold is refused before memory is reserved
/// for it. Reserving it would abort the process, which no test can catch, so
/// passing means coming back at all.
#[test]
fn absurd_list_lengths_are_refused() {
    let original = stacked(3);
    assert!(SavedCourse::from_bytes(&original).is_ok());
    let mut refused = 0;
    for at in 20..original.len() - 4 {
        for count in [i32::MAX, 0x00ff_ffff, -1] {
            let mut bytes = original.clone();
            bytes[at..at + 4].copy_from_slice(&count.to_le_bytes());
            refused += usize::from(SavedCourse::from_bytes(&bytes).is_err());
        }
    }
    assert!(refused > 20, "only {refused} refused");
}

#[test]
fn absurdly_deep_stacks_are_refused() {
    assert!(SavedCourse::from_bytes(&stacked(150)).is_ok());
    assert!(SavedCourse::from_bytes(&stacked(202)).is_err());
    // Deep enough to overflow the stack if the parser follows it. The course
    // is built on a large stack, only the parsing runs on this one.
    let bytes = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| stacked(20_000))
        .unwrap()
        .join()
        .unwrap();
    assert!(SavedCourse::from_bytes(&bytes).is_err());
}
