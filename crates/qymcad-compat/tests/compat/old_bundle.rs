//! A bundle of schema 2 read for a check: the number of its schema, the text of its document, the meshes it kept, and
//! where the files of schema 2 of this crate are found - its fixtures and the parts of the library.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use zip::ZipArchive;

/// What `meta.ron` of a schema-2 bundle says.
#[derive(Deserialize)]
struct Meta {
    schema_version: u32,
}

/// A bundle of schema 2, opened.
pub(crate) struct OldBundle {
    /// The schema the bundle names.
    pub(crate) schema: u32,
    /// The text of its document.
    pub(crate) document: Vec<u8>,
    /// The meshes it kept, by the old id of their body.
    pub(crate) meshes: BTreeMap<u64, Vec<u8>>,
    /// The old ids of the bodies whose faces it kept beside their meshes.
    pub(crate) faces: BTreeSet<u64>,
}

/// The bytes of entry `name` of `zip`, when it holds one.
fn entry(zip: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Option<Vec<u8>> {
    let mut file = zip.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The bundles of schema 2 among `paths`: a bundle the program writes now holds `bundle.ron`, one of schema 2 does
/// not. The private samples hold both - a person's reported file of schema 3 among them is no file to bring up.
pub(crate) fn of_schema_two(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths
        .into_iter()
        .filter(|path| {
            fs::read(path)
                .ok()
                .and_then(|bytes| ZipArchive::new(Cursor::new(bytes)).ok())
                .is_some_and(|zip| zip.file_names().all(|name| name != "bundle.ron"))
        })
        .collect()
}

/// The schema-2 bundle at `path`.
pub(crate) fn open(path: &Path) -> OldBundle {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let schema = entry(&mut zip, "meta.ron")
        .map_or(2, |meta| ron::de::from_bytes::<Meta>(&meta).expect("a meta of schema 2").schema_version);
    let document = entry(&mut zip, "document.ron").expect("a document");
    let names: Vec<String> = zip.file_names().map(str::to_owned).collect();
    let mut meshes = BTreeMap::new();
    let faces = names
        .iter()
        .filter_map(|n| n.strip_prefix("faces/").and_then(|n| n.strip_suffix(".ron")))
        .filter_map(|n| n.parse::<u64>().ok())
        .collect();
    for name in names {
        let Some(body) = name.strip_prefix("meshes/").and_then(|n| n.strip_suffix(".ron")) else { continue };
        let Ok(body) = body.parse::<u64>() else { continue };
        meshes.insert(body, entry(&mut zip, &name).expect("a mesh"));
    }
    OldBundle { schema, document, meshes, faces }
}

/// The schema-2 fixtures of this crate: the examples the released program shipped, as it wrote them.
pub(crate) fn fixtures() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .expect("the fixtures folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "qcad"))
        .collect();
    files.sort();
    files
}

/// The parts of the library the program ships, written by the released program in schema 2.
pub(crate) fn library_parts() -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-library/library/parts")];
    while let Some(folder) = folders.pop() {
        for path in fs::read_dir(&folder).expect("a folder of the library").filter_map(|e| e.ok().map(|e| e.path())) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|x| x == "qpart") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// The name a file is reported by.
pub(crate) fn name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
