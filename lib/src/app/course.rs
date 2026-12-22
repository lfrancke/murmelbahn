use std::cmp::max;
use std::path::{Path, PathBuf};
use std::{fs, io};

use deku::prelude::*;
use serde::Serialize;
use snafu::prelude::*;

use crate::app::{power2022, skytrax, ziplineadded2019};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Failed to deserialize course: {source}"))]
    DeserializationFailedError { source: DekuError },

    #[snafu(display("Failed to read file [{path:?}]"))]
    IoError { path: PathBuf, source: io::Error },

    #[snafu(display("Course data is implausible, the file is probably damaged: {reason}"))]
    ImplausibleError { reason: String },
}

#[derive(Clone, Debug, DekuRead, DekuWrite, Serialize)]
#[repr(u32)]
#[deku(id_type = "u32")]
pub enum CourseKind {
    None = 0,
    // All tracks downloaded using a code from the app seem to be "Custom" courses
    Custom = 1,
    RegularEditorial = 2,
    Tutorial = 4,
    DownloadUser = 5,
    Recovery = 6,
    DownloadEditorial = 7,
    InAppPurchase = 8,
    ProEditorial = 9,
    PowerEditorial = 10,
}

#[derive(Clone, Debug, DekuRead, DekuWrite, Serialize)]
#[deku(id_type = "u32")]
pub enum ObjectiveKind {
    #[deku(id = "0")]
    None,

    /// A discriminant this parser version does not define, for example one
    /// introduced by a newer app release. Keeping the raw value consumes the
    /// fixed four-byte tag so the rest of the course still parses.
    #[deku(id_pat = "_")]
    Unknown(u32),
}

#[derive(Debug, DekuRead, DekuWrite, Serialize)]
#[deku(id_type = "u32")]
pub enum CourseElementGeneration {
    #[deku(id = "0")]
    InitialLaunch,
    #[deku(id = "1")]
    Christmas2018,
    #[deku(id = "2")]
    Easter2019,
    #[deku(id = "3")]
    Autumn2019,
    #[deku(id = "4")]
    Easter2020,
    #[deku(id = "5")]
    Pro,
    #[deku(id = "6")]
    Fall2021,
    #[deku(id = "7")]
    Spring2022,
    #[deku(id = "8")]
    Power,
    #[deku(id = "9")]
    Autumn2023,
    #[deku(id = "10")]
    Autumn2024,
    #[deku(id = "11")]
    Spring2025,
    #[deku(id = "12")]
    Advent2025,
    #[deku(id = "13")]
    SkyTrax,

    /// A discriminant this parser version does not define, for example one
    /// introduced by a newer app release. Keeping the raw value consumes the
    /// fixed four-byte tag so the rest of the course still parses.
    #[deku(id_pat = "_")]
    Unknown(u32),
}

#[derive(Debug, PartialEq)]
pub enum Direction {
    NorthEast,
    East,
    SouthEast,
    SouthWest,
    West,
    NorthWest,
}

impl Direction {
    pub fn hex_rotation_to_direction(hex_rotation: i32) -> Direction {
        match hex_rotation {
            0 => Direction::East,
            1 => Direction::SouthEast,
            2 => Direction::SouthWest,
            3 => Direction::West,
            4 => Direction::NorthWest,
            5 => Direction::NorthEast,
            _ => panic!("Invalid hex rotation"),
        }
    }
}

#[derive(Clone, Debug, DekuRead, Serialize)]
pub struct HexVector {
    pub y: i32,
    pub x: i32,
}

impl HexVector {
    pub fn new(x: i32, y: i32) -> HexVector {
        HexVector { x, y }
    }

    pub fn add(&self, other: &HexVector) -> HexVector {
        HexVector {
            y: self.y + other.y,
            x: self.x + other.x,
        }
    }

    pub fn hex_vector_in_distance(&self, direction: &Direction, amount: i32) -> HexVector {
        match direction {
            Direction::NorthEast => HexVector::new(self.x + amount, self.y - amount),
            Direction::East => HexVector::new(self.x, self.y - amount),
            Direction::SouthEast => HexVector::new(self.x - amount, self.y),
            Direction::SouthWest => HexVector::new(self.x - amount, self.y + amount),
            Direction::West => HexVector::new(self.x, self.y + amount),
            Direction::NorthWest => HexVector::new(self.x + amount, self.y),
        }
    }

    pub fn neighbor(&self, direction: &Direction) -> HexVector {
        self.hex_vector_in_distance(direction, 1)
    }

    /// This expects world coordinates
    pub fn distance(&self, to: &HexVector) -> i32 {
        // Distance between the two on each axis
        let dx = (self.x - to.x).abs();
        let dy = (self.y - to.y).abs();

        dx + max(0, dy - dx)
    }
}

#[deku_derive(DekuRead)]
#[derive(Clone, Debug, Serialize)]
pub struct CourseMetaData {
    pub creation_timestamp: u64,

    #[deku(temp)]
    size: u8,

    #[deku(count = "size")]
    #[deku(map = "CourseMetaData::decode_title")]
    pub title: String,

    pub order_number: i32,
    pub course_kind: CourseKind,
    pub objective_kind: ObjectiveKind,
    pub difficulty: i32,
    pub completed: bool,
}

impl CourseMetaData {
    /// This tries to decode the original title that was used by the creator in the App.
    /// As this should always come from the App directly it _should_ not fail.
    fn decode_title(bytes: Vec<u8>) -> Result<String, DekuError> {
        std::str::from_utf8(&bytes)
            .map(|title| title.to_string())
            .map_err(|source| {
                DekuError::Parse(
                    format!("Could not interpret title bytes as valid UTF-8: {source}").into(),
                )
            })
    }
}

#[derive(Debug, DekuRead, Serialize)]
pub struct SavedCourse {
    pub header: SaveDataHeader,
    #[deku(ctx = "header.version")]
    pub course: Course,
}

impl SavedCourse {
    /// Reads a serialized course from a `Path`
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<SavedCourse, Error> {
        let path = path.as_ref();
        let contents = fs::read(path).context(IoSnafu { path })?;
        SavedCourse::from_bytes(&contents)
    }

    /// Reads a serialized course from the provided bytes.
    ///
    /// Note: This does not take an offset or return the rest as it wasn't required for my use-case.
    /// Such a method could be included easily if needed.
    ///
    /// Courses with values far outside anything the app builds are rejected
    /// as damaged, so code working on the result can add heights and
    /// positions without overflowing.
    pub fn from_bytes(bytes: &[u8]) -> Result<SavedCourse, Error> {
        let course = crate::app::bounds::reading(bytes, || {
            <SavedCourse as DekuContainerRead>::from_bytes((bytes, 0))
        })
        .context(DeserializationFailedSnafu)?
        .1;
        if let Some(reason) = crate::app::plausible::problem(&course.course) {
            return ImplausibleSnafu { reason }.fail();
        }
        Ok(course)
    }
}

/// A `Course` is the main entry point.
///
/// There are multiple versions of courses which have been added over the years.
/// Anything older than 2019 (`ZiplineAdded2019`) is not currently supported.
/// Only courses since 2020 (`Pro2020` and `LightStones2023`) have any meaningful support besides showing their contents.
/// This is because most courses that have been created are 2020 or newer.
#[derive(Debug, DekuRead, Serialize)]
#[deku(ctx = "version: CourseSaveDataVersion", id = "version")]
#[serde(untagged)]
pub enum Course {
    #[deku(id_pat = "CourseSaveDataVersion::ZiplineAdded2019")]
    ZiplineAdded2019(
        #[deku(ctx = "CourseSaveDataVersion::ZiplineAdded2019")] ziplineadded2019::Course,
    ),

    #[deku(id_pat = "CourseSaveDataVersion::Power2022")]
    Power2022(#[deku(ctx = "CourseSaveDataVersion::Power2022")] power2022::Course),

    #[deku(id_pat = "CourseSaveDataVersion::Pro2020")]
    Pro2020(#[deku(ctx = "CourseSaveDataVersion::Pro2020")] power2022::Course),

    #[deku(id_pat = "CourseSaveDataVersion::LightStones2023")]
    LightStones2023(#[deku(ctx = "CourseSaveDataVersion::LightStones2023")] power2022::Course),

    #[deku(id_pat = "CourseSaveDataVersion::SkyTrax")]
    SkyTrax(#[deku(ctx = "CourseSaveDataVersion::SkyTrax")] skytrax::Course),
}

impl Course {
    pub fn meta_data(&self) -> CourseMetaData {
        match self {
            Course::ZiplineAdded2019(course) => course.meta_data.clone(),
            Course::Power2022(course) | Course::Pro2020(course) => course.meta_data.clone(),
            Course::LightStones2023(course) => course.meta_data.clone(),
            Course::SkyTrax(course) => course.meta_data.clone(),
        }
    }
}

#[derive(Debug, DekuRead, Serialize)]
pub struct SaveDataHeader {
    pub guid: u128,
    pub version: CourseSaveDataVersion,
}

impl SaveDataHeader {
    /// Reads only the version field from a course's raw bytes, without parsing
    /// the (possibly newer, unparseable) body. The version is a little-endian
    /// `u32` right after the 16-byte guid. Returns the raw value even if it
    /// isn't a known [`CourseSaveDataVersion`], so a course whose body layout
    /// changed can still be identified. `None` if the input is too short.
    pub fn peek_version_raw(bytes: &[u8]) -> Option<u32> {
        let slice = bytes.get(16..20)?;
        Some(u32::from_le_bytes(slice.try_into().ok()?))
    }
}

// Copy needed for deku magic
#[derive(Clone, Copy, Debug, DekuRead, DekuWrite, PartialEq, Serialize)]
#[repr(u32)]
#[deku(id_type = "u32")]
pub enum CourseSaveDataVersion {
    InitialLaunch = 100101,
    RailRework2018 = 100201,
    PersistenceRefactor2019 = 1,
    ZiplineAdded2019 = 2,
    Pro2020 = 3,
    Power2022 = 4,
    LightStones2023 = 5,
    PreSkyTraxDuringDevelopment = 6,
    SkyTrax = 7,
}

impl CourseSaveDataVersion {
    /// Whether the parser can decode a course *body* of this version. The older
    /// pre-2019 versions are recognised in the header but have no `Course`
    /// implementation, so a course of one of those versions parses its header
    /// but not its body.
    pub fn is_supported(self) -> bool {
        matches!(
            self,
            Self::ZiplineAdded2019
                | Self::Pro2020
                | Self::Power2022
                | Self::LightStones2023
                | Self::SkyTrax
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The version sits right after the 16-byte guid. Reading it raw lets us
    /// identify a course's version even when the body layout changed and the
    /// full parse fails.
    #[test]
    fn peek_version_reads_version_without_full_parse() {
        let mut bytes = vec![0u8; 16]; // guid
        bytes.extend_from_slice(&4u32.to_le_bytes()); // version = Power2022
        bytes.extend_from_slice(&[0xAB; 32]); // unparseable body
        assert_eq!(SaveDataHeader::peek_version_raw(&bytes), Some(4));
    }

    #[test]
    fn peek_version_is_none_for_truncated_input() {
        assert_eq!(SaveDataHeader::peek_version_raw(&[0u8; 10]), None);
    }

    /// `is_supported` marks the versions whose body the parser can decode.
    #[test]
    fn supported_versions_are_the_decodable_ones() {
        assert!(CourseSaveDataVersion::ZiplineAdded2019.is_supported());
        assert!(CourseSaveDataVersion::Power2022.is_supported());
        assert!(CourseSaveDataVersion::LightStones2023.is_supported());
        assert!(!CourseSaveDataVersion::InitialLaunch.is_supported());
        assert!(!CourseSaveDataVersion::PersistenceRefactor2019.is_supported());
    }

    /// SkyTrax (version 7) is decodable. The development-only version 6 that
    /// precedes it is recognised in the header but has no parser.
    #[test]
    fn skytrax_is_supported_but_its_predecessor_is_not() {
        let bytes = 7u32.to_le_bytes();
        let (_, sky) = CourseSaveDataVersion::from_bytes((&bytes, 0)).unwrap();
        assert_eq!(sky, CourseSaveDataVersion::SkyTrax);
        assert!(sky.is_supported());

        let bytes = 6u32.to_le_bytes();
        let (_, pre) = CourseSaveDataVersion::from_bytes((&bytes, 0)).unwrap();
        assert_eq!(pre, CourseSaveDataVersion::PreSkyTraxDuringDevelopment);
        assert!(!pre.is_supported());
    }
}
