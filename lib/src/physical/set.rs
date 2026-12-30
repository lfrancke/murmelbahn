use crate::physical::Element;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snafu::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::{fs, io};
use tracing::{debug, info};
use ts_rs::TS;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Failed to read file [{path:?}]"))]
    FileRead { path: PathBuf, source: io::Error },

    #[snafu(display("Failed to deserialize JSON set file: [{path:?}]"))]
    JsonDeserialization {
        path: PathBuf,
        source: serde_json::Error,
    },

    #[snafu(display("Path [{path:?}] does not exist, can't load set file"))]
    InvalidPath { path: PathBuf },

    #[snafu(display("IO Error while traversing directory [{dir:?}]"))]
    Io { dir: PathBuf, source: io::Error },
}

#[derive(Clone, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct Name {
    pub language_code: String,
    pub name: String,
}

#[derive(Clone, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct Note {
    pub language_code: String,
    pub text: String,
}

#[derive(Clone, Serialize, Default, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub struct Set {
    pub id: String,

    #[serde(default)]
    pub names: Vec<Name>,

    /// Where the list differs from what is in the box, one entry per language.
    #[serde(default)]
    pub notes: Vec<Note>,

    /// Marbles count only when they lie loose in the box. Marbles that work
    /// as weights inside a piece (Bridge, Catapult, Hammer, Cascade, Dipper,
    /// TipTube, Zipline) belong to that piece.
    #[serde(default)]
    pub content: HashMap<Element, i32>,
}

impl Set {
    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Set, Error> {
        let path = path.as_ref();
        let file = File::open(path).context(FileReadSnafu { path })?;
        let reader = BufReader::new(file);

        let set: Set =
            serde_json::from_reader(reader).context(JsonDeserializationSnafu { path })?;
        debug!("Successfully read set [{}] from file [{:?}]", set.id, path);
        Ok(set)
    }
}

#[derive(TS)]
#[ts(export)]
pub struct SetRepo {
    pub sets: HashMap<String, Set>,
}

impl Default for SetRepo {
    fn default() -> Self {
        Self::new()
    }
}

impl SetRepo {
    pub fn new() -> SetRepo {
        SetRepo {
            sets: HashMap::new(),
        }
    }

    pub fn read_directory<P: AsRef<Path>>(&mut self, path: P) -> Result<(), Error> {
        let path = path.as_ref();

        ensure!(
            path.exists() && path.is_dir(),
            InvalidPathSnafu {
                path: path.to_path_buf()
            }
        );

        debug!("Reading set definitions from directory [{path:?}] now");

        // Read all files in the directory
        for entry in fs::read_dir(path).context(IoSnafu { dir: path })? {
            let entry = entry.context(IoSnafu { dir: path })?;
            let file_path = entry.path();

            // Only process files
            if file_path.is_file() {
                let set = Set::from_path(file_path)?;
                let set_id = set.id.clone();
                if self.sets.insert(set_id.clone(), set).is_some() {
                    info!(
                        "Set with ID [{}] occurs twice, will use a random one",
                        set_id
                    );
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::SetRepo;
    use crate::app::layer::TileKind;
    use crate::physical::Element;
    use std::path::PathBuf;

    /// Every committed set definition parses, including its element names.
    #[test]
    fn all_committed_sets_load() {
        let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        dir.push("../data/sets");
        let mut repo = SetRepo::new();
        repo.read_directory(&dir)
            .expect("all sets in data/sets parse");
        assert!(
            repo.sets.len() >= 80,
            "expected the full set catalogue, got {}",
            repo.sets.len()
        );
        for set in repo.sets.values().filter(|s| !s.notes.is_empty()) {
            let languages: Vec<_> = set.notes.iter().map(|n| n.language_code.as_str()).collect();
            assert_eq!(languages, ["en", "de"], "{}", set.id);
        }
    }

    /// A box holds what its own inserts need: a tile from the box can be
    /// built with nothing but the box.
    #[test]
    fn every_set_can_place_its_own_inserts() {
        let mut repo = SetRepo::new();
        repo.read_directory(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sets"))
            .expect("all sets in data/sets parse");
        for set in repo.sets.values() {
            for (insert, kind) in [
                (Element::Catch, TileKind::Catch),
                (Element::Drop, TileKind::Drop),
                (Element::Splash, TileKind::Splash),
                (Element::StraightTunnel, TileKind::StraightTunnel),
                (Element::CurveTunnel, TileKind::CurveTunnel),
                (Element::SwitchTunnel, TileKind::SwitchTunnel),
            ] {
                let owned = set.content.get(&insert).copied().unwrap_or(0);
                for part in Element::elements_for_tilekind(&kind) {
                    let have = set.content.get(&part).copied().unwrap_or(0);
                    assert!(
                        have >= owned,
                        "{}: {owned} {insert:?} but only {have} {part:?}",
                        set.id
                    );
                }
            }
        }
    }
}
