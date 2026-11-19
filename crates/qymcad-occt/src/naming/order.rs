//! THE ORDER OF NAMES: which of two names comes first where a rule takes "the smallest" - the winner of two named
//! faces merged into one, the two faces at the ends of an edge that tell twins apart, the three edges a vertex is
//! named by, the named neighbour a seam is named after.
//!
//! The released program numbered every name by the place its table handed it out at, and the table handed names out
//! in the order of the build: the names of an earlier node before those of a later one, and within a node the faces
//! the operation made before the pieces it cut, the seams and the faces named by their place. Its "smallest" was the
//! earliest name, and the names a document saved by it holds were chosen that way: a merge kept the face of the base,
//! not of the boss; an edge between twins was told by the two earliest faces at its ends. A name of this kernel is a
//! hash, which orders nothing, so the order is read back from the recipe the name holds ([`NameOrder`]) and the hash
//! only parts two names the recipe ranks alike - the same document gives the same choice on every rebuild, and the
//! choice the released program made. Measured: on two named bars united, the smaller hash gave 8 of 16 merged walls
//! the name of the later bar; over the sample documents, the order of the faces at the ends of edges and of the edges
//! at vertices names 96 of the 510 vertex names of one sample as its document holds them, 95 by the hash.

use qymcad_kernel_port::{EdgeName, FaceName, FaceRole, NameId, NameSource};

/// The bits of [`NameOrder::within`] above the source: the stage a name was handed out at within its node.
const STAGE_SHIFT: u32 = 30;
/// The bit of [`NameOrder::within`] that puts the caps, corners and drill faces after the faces swept or blended.
const CLASS_SHIFT: u32 = 29;
/// The largest source number [`NameOrder::within`] keeps: past it the hash decides.
const SOURCE_MAX: u32 = (1 << CLASS_SHIFT) - 1;

/// Where a name stood in the order the released program handed names out in: the node it was handed out at, then its
/// place within that node. Two halves of 32 bits, because the bridge carries the order of a named face in the two
/// places of its label (`cpp/ffi.hpp`, the merge rule) and a node id of a document past 2^32 never occurred; a larger
/// one stays at the last place, where the hash decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct NameOrder {
    /// The node the name was handed out at.
    pub(crate) node: u32,
    /// Its place within the node: the stage, the class of the role, the source.
    pub(crate) within: u32,
}

/// A name with its order: what "the smallest" compares. The hash decides only between names of one order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Ranked {
    /// The order.
    pub(crate) order: NameOrder,
    /// The name.
    pub(crate) id: NameId,
}

/// The stage within a node a face name was handed out at: the faces the operation made, then the pieces it cut off,
/// then the seams, then the faces named by their place - the order of the rules of the naming.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// A face the operation made.
    Made,
    /// A piece cut off a face.
    Piece,
    /// A seam.
    Seam,
    /// A face named by its place.
    Placed,
}

impl Stage {
    fn number(self) -> u32 {
        match self {
            Stage::Made => 0,
            Stage::Piece => 1,
            Stage::Seam => 2,
            Stage::Placed => 3,
        }
    }
}

impl NameOrder {
    /// The order of a name nothing is known of: after every known one.
    pub(crate) const LAST: NameOrder = NameOrder { node: u32::MAX, within: u32::MAX };

    /// The order of a face name. A piece cut off a face of an earlier node is handed out at the node that cut it,
    /// which its `cut` names; the faces an operation makes come in the order it gives them: the swept and blended
    /// faces by their source (the sketch entity, the place in a pick), the caps, corners and drill faces after.
    pub(crate) fn of_face(name: &FaceName) -> NameOrder {
        let stage = match name.role {
            FaceRole::Seam => Stage::Seam,
            FaceRole::Placed => Stage::Placed,
            FaceRole::CapStart
            | FaceRole::CapEnd
            | FaceRole::Corner
            | FaceRole::HoleTool
            | FaceRole::Wall
            | FaceRole::Revolved
            | FaceRole::Swept
            | FaceRole::Lofted
            | FaceRole::Side
            | FaceRole::Hole
            | FaceRole::Blend
            | FaceRole::ShellWall
            | FaceRole::ThreadGroove
            | FaceRole::ThreadRelief
            | FaceRole::DraftSide
            | FaceRole::Patch
            | FaceRole::CutSection
            | FaceRole::Thickened
            | FaceRole::ThickenWall
            | FaceRole::Instance => {
                if name.cut.is_some() {
                    Stage::Piece
                } else {
                    Stage::Made
                }
            }
        };
        let class: u32 = match name.role {
            FaceRole::CapStart | FaceRole::CapEnd | FaceRole::Corner | FaceRole::HoleTool => 1,
            FaceRole::Seam
            | FaceRole::Placed
            | FaceRole::Wall
            | FaceRole::Revolved
            | FaceRole::Swept
            | FaceRole::Lofted
            | FaceRole::Side
            | FaceRole::Hole
            | FaceRole::Blend
            | FaceRole::ShellWall
            | FaceRole::ThreadGroove
            | FaceRole::ThreadRelief
            | FaceRole::DraftSide
            | FaceRole::Patch
            | FaceRole::CutSection
            | FaceRole::Thickened
            | FaceRole::ThickenWall
            | FaceRole::Instance => 0,
        };
        let node = match name.cut {
            Some(cut) if stage == Stage::Piece => cut.node,
            Some(_) | None => name.node,
        };
        let source = match name.source {
            NameSource::Entity { entity } => qymcad_value::count32(entity.bits()).min(SOURCE_MAX),
            NameSource::Index { index } => index.min(SOURCE_MAX),
            NameSource::Alone | NameSource::Name { .. } | NameSource::Place { .. } => 0,
        };
        let within = (stage.number() << STAGE_SHIFT) | (class << CLASS_SHIFT) | source;
        NameOrder { node: qymcad_value::count32(node.bits()), within }
    }

    /// The order of an edge name, from the orders of its two faces: an edge is handed out at the node that made the
    /// later of them, and among the edges of that node by the earlier.
    pub(crate) fn of_edge(faces: [NameOrder; 2]) -> NameOrder {
        let [a, b] = faces;
        NameOrder { node: a.node.max(b.node), within: a.node.min(b.node) }
    }
}

/// What the order of a name is read from: the face and edge names the naming knows.
pub(crate) trait Orders {
    /// The face name of `id`.
    fn face_of(&self, id: NameId) -> Option<FaceName>;
    /// The edge name of `id`.
    fn edge_of(&self, id: NameId) -> Option<EdgeName>;

    /// A face name with its order; a name not known comes last.
    fn face_ranked(&self, id: NameId) -> Ranked {
        let order = self.face_of(id).map_or(NameOrder::LAST, |n| NameOrder::of_face(&n));
        Ranked { order, id }
    }

    /// An edge name with its order; a name not known comes last.
    fn edge_ranked(&self, id: NameId) -> Ranked {
        let order = self.edge_of(id).map_or(NameOrder::LAST, |e| {
            NameOrder::of_edge([self.face_ranked(e.faces.low()).order, self.face_ranked(e.faces.high()).order])
        });
        Ranked { order, id }
    }
}

/// The `count` smallest of `ids` by `rank`, each once.
pub(crate) fn smallest(
    ids: impl IntoIterator<Item = NameId>,
    rank: &dyn Fn(NameId) -> Ranked,
    count: usize,
) -> Vec<NameId> {
    let mut ranked: Vec<Ranked> = ids.into_iter().map(rank).collect();
    ranked.sort_unstable();
    ranked.dedup();
    ranked.into_iter().take(count).map(|r| r.id).collect()
}
