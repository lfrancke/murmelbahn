//! This module contains all code needed to read files as used by the official Ravensburger Gravitrax app
//! The data they contain might be suitable for recreating courses and creating building instructions
//! but they are unsuitable for a lot of processing tasks.
//!
//! As such we use this module to process the data and then convert it into a more useful form.
pub mod bom;
pub(crate) mod bounds;
pub mod course;
pub mod download;
pub mod layer;
pub mod picture;
pub mod pillar;
pub(crate) mod placement;
pub(crate) mod plausible;
pub mod power2022;
pub mod rail;
pub mod scene;
pub mod skytrax;
pub mod wall;
pub mod write;
pub mod ziplineadded2019;

pub use bom::BillOfMaterials;

/// Writes a kind this version does not know as a plain name, like the known
/// ones, so it can be a key and readers need no second shape.
pub(crate) fn unknown_kind<S: serde::Serializer>(raw: &u32, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(&format_args!("Unknown{raw}"))
}
