//! The table of topological names schema 2 wrote, and its references to geometry: a reference held a descriptor - an
//! index into the table with a tag in its high bits - and the table, written in the document, said which face, edge or
//! vertex the descriptor named.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::shape::{DescPair, DescThree, Xyz};

/// The role of a face in the recipe of the node that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub(crate) enum Role {
    CapStart,
    CapEnd,
    Wall,
    Revolved,
    Swept,
    Lofted,
    Side,
    Hole,
    Blend,
    Corner,
    ShellWall,
    ThreadGroove,
    ThreadRelief,
    HoleTool,
    DraftSide,
    Seam,
    Patch,
    CutSection,
    Thickened,
    ThickenWall,
    Instance,
    Placed,
}

/// Which side of a face a piece lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Side {
    Front,
    Back,
    On,
}

/// What cut a piece off its face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct CutOff {
    pub(crate) feature: u64,
    pub(crate) role: Role,
    pub(crate) src: u64,
    pub(crate) split: u16,
    pub(crate) side: Side,
}

/// The name of a face: the node that made it, its role, its source and its piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) struct GeoName {
    pub(crate) feature: u64,
    pub(crate) role: Role,
    pub(crate) src: u64,
    pub(crate) split: u16,
    #[serde(default)]
    pub(crate) cut: Option<CutOff>,
}

/// The name of an edge: its two faces, the faces at its ends (0 where none), and its number among twins.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct EdgeName {
    pub(crate) faces: DescPair,
    #[serde(default)]
    pub(crate) ends: DescPair,
    pub(crate) index: u16,
}

/// The name of a vertex: the three smallest descriptors of its edges, 0 where fewer.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct VertexName {
    pub(crate) edges: DescThree,
}

/// The table: faces under `NAMED | i`, edges under `EDGE | i`, vertices under `VERTEX | i`, and the faces that gave
/// way to a merged face.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct NameTable {
    #[serde(default)]
    pub(crate) list: Vec<GeoName>,
    #[serde(default)]
    pub(crate) edges: Vec<EdgeName>,
    #[serde(default)]
    pub(crate) verts: Vec<VertexName>,
    #[serde(default)]
    pub(crate) absorbed: BTreeMap<u32, u32>,
}

/// How many elements a reference expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub(crate) enum Cardinality {
    #[default]
    One,
    Some,
    Any,
}

/// A world axis of a descriptive query.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

/// How a reference finds geometry.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) enum Query {
    Id(u32),
    Ids(Vec<u32>),
    OfFeature { feature: u64, role: Option<Role> },
    FromSource { src: u64 },
    Oriented { dir: Xyz, tol_deg: f64 },
    Extreme { axis: Axis, max: bool },
    Largest,
    Adjacent(Box<Query>),
    TangentChain { seed: Box<Query>, tol_deg: f64 },
    Between(Box<Query>, Box<Query>),
    Union(Box<Query>, Box<Query>),
    Minus(Box<Query>, Box<Query>),
    Filter(Box<Query>, Box<Query>),
}

/// Where a picked element stood when it was picked: its centre and its normal.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Fingerprint {
    pub(crate) centroid: Xyz,
    pub(crate) normal: Xyz,
}

/// A reference in full.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Ref {
    pub(crate) query: Query,
    pub(crate) expect: Cardinality,
    #[serde(default)]
    pub(crate) hint: Fingerprint,
}

/// Where an element a node picked stood when the reference was made, in the frame of its body: the middle and the
/// direction of an edge, the centre and the normal of a face.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ElemSnapshot {
    pub(crate) id: u32,
    pub(crate) at: Xyz,
    pub(crate) dir: Xyz,
}

/// A planar face of a body by its descriptor, with where it stood. The positional index the file also holds is a
/// number of one traversal of the old kernel and is not read.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct FaceKey {
    pub(crate) centroid: Xyz,
    pub(crate) normal: Xyz,
    #[serde(default)]
    pub(crate) id: u32,
}
