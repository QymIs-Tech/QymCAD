//! THE BODIES A SCHEMA-2 BUNDLE KEPT BESIDE ITS DOCUMENT, in the names of this build: what a file of the released
//! program shows the moment it is opened, before the rebuild has made its bodies again.
//!
//! The released program wrote, for every body, its mesh (`meshes/<id>.ron`) and the faces of that mesh
//! (`faces/<id>.ron`: the triangles of each face and the descriptor of its name in the document's table), and opened a
//! file by showing them. The step of the document translates every face descriptor of the table into the recipe of
//! schema 3 ([`KeptNames`]), so a face kept is shown under the name the rebuild gives the same face. A descriptor with
//! no recipe (a positional number of the old kernel) is shown under a name of its body and its number, which no
//! reference holds; the rebuild names it when it lands.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use qymcad_doc::{BodyRef, Id, NameTable, Node};
use qymcad_kernel_port::{EdgeName, FaceName, FaceRole, NameId, NameSource, NewName, NodeKey, ReleasedName};
use qymcad_mesh::{Mesh, TriangleIndex};

use crate::refusal::UpgradeRefusal;
use crate::v2::old::shape::Xyz;
use crate::v2::{self, StoredPoint};

/// The names a step of schema 2 gave what its bundle kept: the recipe of every face descriptor of the old table, and
/// the body each old body id became.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptNames {
    /// The recipe of every face descriptor that translates to one.
    pub(crate) faces: BTreeMap<u32, FaceName>,
    /// The recipe of every edge descriptor that translates to one.
    pub(crate) edges: Vec<EdgeName>,
    /// The body of schema 3 each old body id became, for the bodies of the nodes the step kept.
    pub(crate) bodies: BTreeMap<u64, BodyRef>,
    /// Every descriptor of the old table with the name it translates to: what the shapes the released kernel kept are
    /// read by.
    pub(crate) released: Vec<ReleasedName>,
    /// The warnings the file kept beside the nodes the step kept, from the released program's last rebuild.
    pub(crate) warnings: BTreeMap<Id<Node>, KeptWarning>,
    /// The nodes the step kept that the released program refused in its last rebuild.
    pub(crate) refused: BTreeSet<Id<Node>>,
}

/// A WARNING THE RELEASED PROGRAM KEPT beside a node (`node_warnings`): what it showed in yellow on opening the file,
/// before any rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptWarning {
    /// `dropped` of the `asked` edges of a blend could not be taken.
    EdgesDropped {
        /// The edges asked.
        asked: u32,
        /// The edges left out.
        dropped: u32,
    },
    /// A reference was taken by its place, not by its name.
    FoundByPlace,
    /// A body brought in from a file could not be repaired and is kept as it came.
    KeptAsItCame,
    /// A blend was built a hair short of its size.
    SteppedBack,
}

impl KeptNames {
    /// The body of schema 3 the old body `id` became, when its node was kept.
    #[must_use]
    pub fn body(&self, id: u64) -> Option<BodyRef> {
        self.bodies.get(&id).copied()
    }

    /// THE NAMES THE SHAPES THE BUNDLE KEPT ARE READ BY: every descriptor the released program wrote beside a face or
    /// an edge of a body's blob, with the name of this build it translates to
    /// (`qymcad_kernel_port::KernelSession::load_released`).
    #[must_use]
    pub fn released(&self) -> &[ReleasedName] {
        &self.released
    }

    /// The warnings the file kept beside its nodes, by the node of schema 3.
    #[must_use]
    pub fn warnings(&self) -> &BTreeMap<Id<Node>, KeptWarning> {
        &self.warnings
    }

    /// The nodes the released program refused in its last rebuild, by the node of schema 3.
    #[must_use]
    pub fn refused(&self) -> &BTreeSet<Id<Node>> {
        &self.refused
    }

    /// The old body ids that became a body, in the order of the ids.
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.bodies.keys().copied()
    }

    /// EVERY FACE AND EDGE NAME OF THE OLD TABLE, each with its recipe: what the references of the document hold, for
    /// the table of names the file opens with. The released program kept its table beside the document and read a
    /// picked edge by its recipe after a merge renamed it; the rebuild of this build reads it the same way only from a
    /// table that holds the recipe. Measured on the private cooler sample: 25 edges of rounding 264 were held by names
    /// no rebuild gives once the new kernel merges a wall of the cut into the wall beside it, and with no recipe in the
    /// table the rounding was refused.
    #[must_use]
    pub fn held(&self) -> Vec<NewName> {
        let faces = self.faces.values().map(|name| NewName::Face { id: NameId::of_face(name), name: *name });
        let edges = self.edges.iter().map(|name| NewName::Edge { id: NameId::of_edge(name), name: *name });
        faces.chain(edges).collect()
    }

    /// The table of names of [`KeptNames::held`], taken as the file has them: what a part of the old schema reads its
    /// faces by when it comes in without a cache of its own.
    #[must_use]
    pub fn table(&self) -> NameTable {
        NameTable::holding(&self.held())
    }
}

/// A face of a kept body: its name and its triangles in the kept mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptFace {
    /// The recipe it is shown under.
    pub name: FaceName,
    /// Its triangles.
    pub triangles: Vec<TriangleIndex>,
}

/// A body as the bundle kept it.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptBody {
    /// The body of schema 3.
    pub body: BodyRef,
    /// The mesh the released program showed.
    pub mesh: Mesh,
    /// Its faces.
    pub faces: Vec<KeptFace>,
}

/// The bytes of one body as a schema-2 bundle kept them.
#[derive(Clone, Copy, Debug)]
pub struct KeptFiles<'b> {
    /// The old id of the body: the number of its files.
    pub id: u64,
    /// `meshes/<id>.ron`.
    pub mesh: &'b [u8],
    /// `faces/<id>.ron`.
    pub faces: &'b [u8],
}

/// A face as `faces/<id>.ron` wrote it. Its normal, centre and area are the mesh's own and are not kept, but read as
/// numbers: skipped as unknown, every number of them searched the rest of the text (see [`crate::stored_mesh`]).
#[derive(Deserialize)]
struct StoredFace {
    triangles: Vec<u32>,
    id: u32,
    #[serde(default, rename = "normal")]
    _normal: Xyz,
    #[serde(default, rename = "centroid")]
    _centroid: StoredPoint,
    #[serde(default, rename = "area")]
    _area: f64,
}

/// THE ONE DOOR: the body the bundle kept in `files`, its faces under the names of this build. `None` for an old body
/// whose node the step did not keep.
///
/// # Errors
///
/// As [`crate::stored_mesh`] for a mesh that does not read; [`UpgradeRefusal::NotText`] or
/// [`UpgradeRefusal::Unreadable`] for faces that do not read.
pub fn kept_body(names: &KeptNames, files: KeptFiles<'_>) -> Result<Option<KeptBody>, UpgradeRefusal> {
    let Some(body) = names.body(files.id) else { return Ok(None) };
    let mesh = v2::stored_mesh(files.mesh)?;
    let text = core::str::from_utf8(files.faces).map_err(|_| UpgradeRefusal::NotText { schema: v2::FROM })?;
    let stored: Vec<StoredFace> = ron::Options::default()
        .from_str(text)
        .map_err(|refused| UpgradeRefusal::Unreadable { schema: v2::FROM, detail: refused.to_string() })?;
    // A face holding a triangle past the mesh is left out, the rest of the body shown: the shipped Filter-v2 kept four
    // bodies whose faces name 16 triangles more than their meshes hold (3 378 of 3 362), faces of another
    // tessellation of the same body. The rebuild names those triangles when it lands.
    let count = mesh.triangles().len();
    let fits = |face: &StoredFace| face.triangles.iter().all(|t| usize::try_from(*t).is_ok_and(|t| t < count));
    let mut faces = Vec::with_capacity(stored.len());
    for face in stored.into_iter().filter(fits) {
        let name = names.faces.get(&face.id).copied().unwrap_or_else(|| {
            FaceName::whole(NodeKey::from_bits(body.node.raw()), FaceRole::Placed, NameSource::Index { index: face.id })
        });
        faces.push(KeptFace { name, triangles: face.triangles.into_iter().map(TriangleIndex::new).collect() });
    }
    Ok(Some(KeptBody { body, mesh, faces }))
}
