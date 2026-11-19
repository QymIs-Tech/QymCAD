//! The step from schema 2 to schema 3, and the meshes a schema-2 bundle kept beside its document.
//!
//! Schema 2 is what the released program wrote: a document whose records kept their ids in lists, numbers typed as
//! formulas in a table beside the records (`feat_dims`), references to faces and edges as descriptors into a table of
//! names written in the document, and bodies named by the ids of their meshes. Schema 3 keeps every typed number in its
//! record as a value, names a body by the node that makes it, and holds a reference as a query over names that are
//! hashes of their recipes. The step keeps every id the old document gave (a face is named after the ids of the node
//! and the sketch curve that made it, in both schemas), and carries with every picked element where it stood when it
//! was picked, so a name the new kernel spells otherwise is found again by its place.

pub(crate) mod old;
mod to_v3;

use serde::Deserialize;

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle, VertexIndex};

use crate::refusal::UpgradeRefusal;

pub(crate) use to_v3::V3;

use old::shape::positional;

/// The schema this step reads.
pub(crate) const FROM: u32 = 2;

/// The document of schema 2 a text holds, in the shapes schema 2 wrote.
fn read(text: &str) -> Result<old::DocumentFile, UpgradeRefusal> {
    let options = ron::Options::default().with_recursion_limit(qymcad_value::Limits::MAX_FILE_DEPTH);
    options.from_str(text).map_err(|refused| UpgradeRefusal::Unreadable { schema: FROM, detail: refused.to_string() })
}

/// The document of schema 3 a text of schema 2 holds.
pub(crate) fn to_v3(text: &str) -> Result<V3, UpgradeRefusal> {
    to_v3::convert(&read(text)?)
}

positional!(
    /// The three corners of a stored triangle.
    Corners { first: u32, second: u32, third: u32 }
);

/// A point of a stored mesh: the bundle wrote the points of its meshes with named places (`(x: 15.0, y: 4.85, z: 15.0)`),
/// unlike the points of its document, which it wrote as tuples (`old::shape::Xyz`). Read as a tuple, no stored mesh of
/// the released program read (`Expected float`).
#[derive(Deserialize, Default)]
pub(crate) struct StoredPoint {
    x: f64,
    y: f64,
    z: f64,
}

/// The mesh of a body as a schema-2 bundle stored it under `meshes/<id>.ron`. Its normals (a packed number per
/// corner) are read as numbers and not kept: a field left to serde as unknown is skipped by the reader of the text
/// format as a value of any kind, and for every number of such a value it searches all of the text left for a range
/// operator - 84 % of opening the shipped propeller, 0.85 s for its 11 meshes. Read as numbers, the search stops at
/// the end of each.
#[derive(Deserialize)]
struct StoredMesh {
    verts: Vec<StoredPoint>,
    tris: Vec<Corners>,
    #[serde(default, rename = "norms")]
    _normals: Vec<u32>,
}

/// THE MESH A SCHEMA-2 BUNDLE STORED for a body (`meshes/<id>.ron`), as the tessellation the program that wrote it
/// showed: what a converted document rebuilt is compared with, and what a cache could be made from.
///
/// # Errors
///
/// [`UpgradeRefusal::NotText`] or [`UpgradeRefusal::Unreadable`] for bytes that are no stored mesh,
/// [`UpgradeRefusal::Mesh`] for a stored mesh that is no mesh.
pub fn stored_mesh(bytes: &[u8]) -> Result<Mesh, UpgradeRefusal> {
    let text = core::str::from_utf8(bytes).map_err(|_| UpgradeRefusal::NotText { schema: FROM })?;
    let stored: StoredMesh = ron::Options::default()
        .from_str(text)
        .map_err(|refused| UpgradeRefusal::Unreadable { schema: FROM, detail: refused.to_string() })?;
    let verts = stored.verts.iter().map(|v| Point3 { x: v.x, y: v.y, z: v.z }).collect();
    let triangles = stored
        .tris
        .iter()
        .map(|t| Triangle {
            corners: [VertexIndex::new(t.first), VertexIndex::new(t.second), VertexIndex::new(t.third)],
        })
        .collect();
    Mesh::new(verts, triangles).map_err(|refusal| UpgradeRefusal::Mesh { refusal })
}
