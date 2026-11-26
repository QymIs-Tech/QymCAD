//! Topological names as values: what a face, an edge or a vertex of a body is called, the id of each name, the
//! naming facts a landing returns, and the read-only lookup the kernel is handed. The one job owned here is "say a
//! name and its id"; the rules that decide which face gets which name live in the implementation, and the table that
//! keeps the names lives above the port.
//!
//! A name is a recipe, not a traversal number: which node made the face, in what role, from what source, and which
//! piece of it. Its id is a content hash of that recipe ([`NameId::of_face`]), so interning a name is a pure function:
//! the kernel and the document compute the same id without a shared counter, and a lost table is rebuilt identically.
//! The kernel never writes the table; it returns [`NamedAfter`] and the document interns the [`NewName`]s in its own
//! door (a hash collision is refused there).

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{EntityKey, NodeKey};

/// The id of a face, edge or vertex name: a 64-bit content hash of the name, tagged by kind so a face and an edge
/// never share an id. Made by [`NameId::of_face`], [`NameId::of_edge`] and [`NameId::of_vertex`]; the bits are read
/// back only from the kernel's own records and from the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NameId {
    hash: u64,
}

impl NameId {
    /// The id of a face name.
    #[must_use]
    pub fn of_face(name: &FaceName) -> NameId {
        let mut h = Fnv::new(KIND_FACE);
        h.face(name);
        NameId { hash: h.finish() }
    }

    /// The id of an edge name.
    #[must_use]
    pub fn of_edge(name: &EdgeName) -> NameId {
        let mut h = Fnv::new(KIND_EDGE);
        h.id(name.faces.low);
        h.id(name.faces.high);
        h.maybe_id(name.ends.first);
        h.maybe_id(name.ends.second);
        h.u16(name.index);
        NameId { hash: h.finish() }
    }

    /// The id of a vertex name.
    #[must_use]
    pub fn of_vertex(name: &VertexName) -> NameId {
        let mut h = Fnv::new(KIND_VERTEX);
        h.u64(u64::try_from(name.edges.len()).unwrap_or(u64::MAX));
        for e in &name.edges {
            h.id(*e);
        }
        // the end goes into the hash of a vertex of one edge alone; a vertex where edges meet hashes by its edges
        match name.end {
            VertexEnd::Meeting => {}
            VertexEnd::Start => h.u64(1),
            VertexEnd::Finish => h.u64(2),
        }
        NameId { hash: h.finish() }
    }

    /// An id read back from the kernel's own records or from the file. Never invented: a fresh id is always the hash
    /// of a name.
    #[must_use]
    pub const fn from_bits(bits: u64) -> NameId {
        NameId { hash: bits }
    }

    /// The bits, for the kernel's records and the file.
    #[must_use]
    pub const fn bits(self) -> u64 {
        self.hash
    }
}

/// The role of a face in the recipe of the operation that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FaceRole {
    /// The cap at the start of a profile operation: the profile itself.
    CapStart,
    /// The cap at the end of a profile operation: the profile carried to its end.
    CapEnd,
    /// A side of a prism, made by an edge of the profile.
    Wall,
    /// A surface of revolution, made by an edge of the profile.
    Revolved,
    /// A swept surface, made by an edge of the profile.
    Swept,
    /// A lofted surface, made by an edge of a section.
    Lofted,
    /// The side surface of a primitive.
    Side,
    /// The wall of a hole, named after the sketch point that placed it.
    Hole,
    /// The other faces of the drill: the point cone, the counterbore wall and its floor.
    HoleTool,
    /// The surface of a fillet or chamfer, made by an edge.
    Blend,
    /// The patch closing a corner where blends meet.
    Corner,
    /// The inner wall of a shell, made from a face.
    ShellWall,
    /// A face of a thread groove or auger flight, made by an edge of the groove profile and a start.
    ThreadGroove,
    /// A face of a run-out relief or lead-in of a helix.
    ThreadRelief,
    /// The side face a draft makes beside a face it tilts.
    DraftSide,
    /// A face born where two parts meet, named by its named neighbours.
    Seam,
    /// The one face of a patch.
    Patch,
    /// The section a split leaves on its pieces.
    CutSection,
    /// The offset side of a thickened face.
    Thickened,
    /// A wall of a thickening, made by a boundary edge.
    ThickenWall,
    /// The image of a face in a copy (a pattern instance, a mirror image, a face copy or offset).
    Instance,
    /// A face named by where it lies, its history silent: a face of an imported body or of a mesh made solid.
    Placed,
}

impl FaceRole {
    /// Every role, in the order of their codes.
    pub const EVERY: [FaceRole; 22] = [
        FaceRole::CapStart,
        FaceRole::CapEnd,
        FaceRole::Wall,
        FaceRole::Revolved,
        FaceRole::Swept,
        FaceRole::Lofted,
        FaceRole::Side,
        FaceRole::Hole,
        FaceRole::HoleTool,
        FaceRole::Blend,
        FaceRole::Corner,
        FaceRole::ShellWall,
        FaceRole::ThreadGroove,
        FaceRole::ThreadRelief,
        FaceRole::DraftSide,
        FaceRole::Seam,
        FaceRole::Patch,
        FaceRole::CutSection,
        FaceRole::Thickened,
        FaceRole::ThickenWall,
        FaceRole::Instance,
        FaceRole::Placed,
    ];

    /// THE FIXED CODE OF A ROLE: the number a face name's hash is made of, and the number a role crosses the bridge
    /// by (the `QymFaceRole` of the C++ side holds the same numbers). A new role takes a new code; a code is never
    /// reused.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            FaceRole::CapStart => 1,
            FaceRole::CapEnd => 2,
            FaceRole::Wall => 3,
            FaceRole::Revolved => 4,
            FaceRole::Swept => 5,
            FaceRole::Lofted => 6,
            FaceRole::Side => 7,
            FaceRole::Hole => 8,
            FaceRole::HoleTool => 9,
            FaceRole::Blend => 10,
            FaceRole::Corner => 11,
            FaceRole::ShellWall => 12,
            FaceRole::ThreadGroove => 13,
            FaceRole::ThreadRelief => 14,
            FaceRole::DraftSide => 15,
            FaceRole::Seam => 16,
            FaceRole::Patch => 17,
            FaceRole::CutSection => 18,
            FaceRole::Thickened => 19,
            FaceRole::ThickenWall => 20,
            FaceRole::Instance => 21,
            FaceRole::Placed => 22,
        }
    }

    /// The role of `code`; `None` for a number that is no role's.
    #[must_use]
    pub fn of_code(code: u8) -> Option<FaceRole> {
        FaceRole::EVERY.into_iter().find(|role| role.code() == code)
    }
}

/// What a face name is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NameSource {
    /// The role stands alone: a cap, a patch, a section.
    Alone,
    /// A sketch entity or point.
    Entity {
        /// The entity.
        entity: EntityKey,
    },
    /// Another name: the face a copy is the image of, the edge a blend rounds.
    Name {
        /// The name it comes from.
        name: NameId,
    },
    /// A place in a recipe the operation itself defines: an edge of a groove profile, a place in a pick of edges, a
    /// surface of a drill.
    Index {
        /// The place.
        index: u32,
    },
    /// Where the face lies, as a key of its rounded place and normal.
    Place {
        /// The key of the place.
        key: u64,
    },
}

/// Which side of a face something lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    /// The side the normal points to.
    Front,
    /// The other side.
    Back,
    /// Neither can be told.
    On,
}

/// What cut a piece off its face: the face of the splitting node beside the piece that comes first in the order of
/// its recipe, and the side of that face the piece lies on. Neither depends on how many other pieces there are, so
/// taking one piece away renames no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CutOff {
    /// The node of the cutting face.
    pub node: NodeKey,
    /// Its role.
    pub role: FaceRole,
    /// Its source.
    pub source: NameSource,
    /// Its piece number.
    pub piece: u16,
    /// The side of it the piece lies on.
    pub side: Side,
}

/// The name of a face: who made it, in what role, from what, and as which piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FaceName {
    /// The node that made the face: its creator, not the last node that touched it.
    pub node: NodeKey,
    /// Its role in the recipe.
    pub role: FaceRole,
    /// What it is made from.
    pub source: NameSource,
    /// The piece number when one source made several faces; 0 for a whole face.
    pub piece: u16,
    /// What cut the piece off, where a face of the splitting node stands beside it.
    pub cut: Option<CutOff>,
}

impl FaceName {
    /// A whole face of `node` in `role` from `source`.
    #[must_use]
    pub const fn whole(node: NodeKey, role: FaceRole, source: NameSource) -> FaceName {
        FaceName { node, role, source, piece: 0, cut: None }
    }
}

/// The two faces an edge runs between, in the order of their ids, so the name does not depend on the side it is seen
/// from. An edge with one face on both sides (a seam) has the same id twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FacePair {
    low: NameId,
    high: NameId,
}

impl FacePair {
    /// The pair of the two faces, ordered: the two are one kind of thing in no order, so they come as one array.
    #[must_use]
    pub fn of(faces: [NameId; 2]) -> FacePair {
        let [one, other] = faces;
        FacePair { low: one.min(other), high: one.max(other) }
    }

    /// The face of the smaller id.
    #[must_use]
    pub const fn low(self) -> NameId {
        self.low
    }

    /// The face of the larger id.
    #[must_use]
    pub const fn high(self) -> NameId {
        self.high
    }

    /// Whether `face` is one of the two: the edge so named runs along it.
    #[must_use]
    pub fn holds(self, face: NameId) -> bool {
        self.low == face || self.high == face
    }
}

/// The two named faces meeting at the ends of an edge apart from its own two that come first in the order of names the
/// kernel keeps (the earlier node first), held in the order of their ids: what tells two edges between the same pair
/// of faces apart by the recipe (the upper and lower edge of a slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct EndFaces {
    first: Option<NameId>,
    second: Option<NameId>,
}

impl EndFaces {
    /// The faces at the ends, put in order so the name does not depend on the order they were told in: the two are one
    /// kind of thing in no order, so they come as one array.
    #[must_use]
    pub fn of(ends: [Option<NameId>; 2]) -> EndFaces {
        let [one, other] = ends;
        match (one, other) {
            (Some(a), Some(b)) => EndFaces { first: Some(a.min(b)), second: Some(a.max(b)) },
            (Some(a), None) | (None, Some(a)) => EndFaces { first: Some(a), second: None },
            (None, None) => EndFaces { first: None, second: None },
        }
    }

    /// The smaller.
    #[must_use]
    pub const fn first(self) -> Option<NameId> {
        self.first
    }

    /// The larger.
    #[must_use]
    pub const fn second(self) -> Option<NameId> {
        self.second
    }
}

/// The name of an edge: the pair of its faces, the faces at its ends, and a number left only to edges of one pair
/// with the same ends, numbered by where they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EdgeName {
    /// The faces it runs between.
    pub faces: FacePair,
    /// The faces at its ends.
    pub ends: EndFaces,
    /// The number among twins.
    pub index: u16,
}

/// The name of a vertex: three of the edges meeting at it - the three the kernel picks first in its order of names (the
/// earlier node first) - so a fourth edge appearing nearby (a chamfer) does not rename it. Made only by
/// [`VertexName::of`], which sorts by id and trims.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VertexName {
    edges: Vec<NameId>,
    /// Which end of its one edge the vertex stands at, where one edge alone ends there.
    #[serde(default)]
    end: VertexEnd,
}

/// Where a vertex stands on the edges it is named by: where several meet, or at the start or the finish of the one edge
/// that ends there. The two poles of a sphere both stand on its one seam, and named by the seam alone they wore one
/// name: a pick of one pole found the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VertexEnd {
    /// Where the edges of the name meet.
    #[default]
    Meeting,
    /// At the start of its one edge.
    Start,
    /// At the finish of its one edge.
    Finish,
}

impl VertexName {
    /// The most edges a vertex name holds: the kernel names a vertex by the same number of the edges meeting there.
    pub const MOST_EDGES: usize = 3;

    /// The name of a vertex where `edges` meet.
    #[must_use]
    pub fn of(mut edges: Vec<NameId>) -> VertexName {
        edges.sort_unstable();
        edges.dedup();
        edges.truncate(VertexName::MOST_EDGES);
        VertexName { edges, end: VertexEnd::Meeting }
    }

    /// The name of a vertex at the `end` of the one edge `edge` that ends there.
    #[must_use]
    pub fn at_end(edge: NameId, end: VertexEnd) -> VertexName {
        VertexName { edges: vec![edge], end }
    }

    /// THE NAME THE KERNEL GIVES A VERTEX: where one edge alone ends, that edge and which end of it stands there; else
    /// [`VertexName::of`] the edges `chosen` of those meeting (`meetings`). The one rule of every namer of vertices.
    #[must_use]
    pub fn of_meetings(meetings: &[crate::MeetingEdge], chosen: Vec<NameId>) -> VertexName {
        match meetings {
            [crate::MeetingEdge { edge, ends: crate::EdgeEnds::Start }] => VertexName::at_end(*edge, VertexEnd::Start),
            [crate::MeetingEdge { edge, ends: crate::EdgeEnds::Finish }] => {
                VertexName::at_end(*edge, VertexEnd::Finish)
            }
            _ => VertexName::of(chosen),
        }
    }

    /// The same place on other edges: the edges taken in again as [`VertexName::of`] takes them, the end kept.
    #[must_use]
    pub fn on(&self, edges: Vec<NameId>) -> VertexName {
        VertexName { end: self.end, ..VertexName::of(edges) }
    }

    /// Where the vertex stands on its edges.
    #[must_use]
    pub fn end(&self) -> VertexEnd {
        self.end
    }

    /// The edges, ascending, at most three.
    #[must_use]
    pub fn edges(&self) -> &[NameId] {
        &self.edges
    }
}

/// A name the kernel gave that the document's table may not hold yet, with its id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewName {
    /// A face name.
    Face {
        /// Its id.
        id: NameId,
        /// The name.
        name: FaceName,
    },
    /// An edge name.
    Edge {
        /// Its id.
        id: NameId,
        /// The name.
        name: EdgeName,
    },
    /// A vertex name.
    Vertex {
        /// Its id.
        id: NameId,
        /// The name.
        name: VertexName,
    },
}

impl NewName {
    /// The id of the name, whatever it names.
    #[must_use]
    pub fn id(&self) -> NameId {
        match self {
            NewName::Face { id, .. } | NewName::Edge { id, .. } | NewName::Vertex { id, .. } => *id,
        }
    }
}

/// A name that gave way: two faces merged into one (coplanar faces of a union), and a reference to the loser finds
/// the winner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Absorbed {
    /// The name that gave way.
    pub loser: NameId,
    /// The name of the merged face.
    pub winner: NameId,
}

/// The naming facts of a landed body beyond the names its faces and edges carry in [`crate::Landed::built`]: the
/// names absorbed by merges, and the names given that the document may not hold yet.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NamedAfter {
    /// Names that gave way to merged faces.
    pub absorbed: Vec<Absorbed>,
    /// Names given that the document interns.
    pub new_names: Vec<NewName>,
}

/// The read-only view of the document's name table the kernel names by: whether an id is a name, and which. The
/// kernel asks it and never writes it.
pub trait NameLookup: Send + Sync {
    /// Whether the table holds `id`.
    fn knows(&self, id: NameId) -> bool;
    /// The face name of `id`, when it is one.
    fn face(&self, id: NameId) -> Option<FaceName>;
    /// The edge name of `id`, when it is one.
    fn edge(&self, id: NameId) -> Option<EdgeName>;
}

/// A table that holds no names: for a body raised without a recipe and for checks that start from nothing. It is a
/// value the caller chooses, never what a missing table falls back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoNames;

impl NameLookup for NoNames {
    fn knows(&self, _id: NameId) -> bool {
        false
    }

    fn face(&self, _id: NameId) -> Option<FaceName> {
        None
    }

    fn edge(&self, _id: NameId) -> Option<EdgeName> {
        None
    }
}

/// The name table handed to the kernel with an operation: shared, read-only, cheap to clone into a parcel.
#[derive(Clone)]
pub struct NameBook {
    lookup: Arc<dyn NameLookup>,
}

impl NameBook {
    /// A book over `lookup`.
    #[must_use]
    pub fn new(lookup: Arc<dyn NameLookup>) -> NameBook {
        NameBook { lookup }
    }

    /// The table.
    #[must_use]
    pub fn lookup(&self) -> &dyn NameLookup {
        self.lookup.as_ref()
    }
}

/// Two books are the same when they lend the same table: a book is a shared handle, and the trials of one revision of
/// the derived data hand every operation the one table of that revision. Comparing the tables entry by entry would
/// cost a walk over every name for each lookup of a kept trial.
impl PartialEq for NameBook {
    fn eq(&self, other: &NameBook) -> bool {
        Arc::ptr_eq(&self.lookup, &other.lookup)
    }
}

impl fmt::Debug for NameBook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NameBook").finish_non_exhaustive()
    }
}

/// The kind tags hashed first, so names of different kinds never share an id.
const KIND_FACE: u8 = 1;
const KIND_EDGE: u8 = 2;
const KIND_VERTEX: u8 = 3;

/// FNV-1a over a canonical byte encoding: fixed across platforms and releases, unlike the standard hasher, so an id
/// written into a file means the same name on every machine.
struct Fnv {
    state: qymcad_math::Fnv64,
}

impl Fnv {
    fn new(kind: u8) -> Fnv {
        let mut h = Fnv { state: qymcad_math::Fnv64::new() };
        h.byte(kind);
        h
    }

    fn byte(&mut self, b: u8) {
        self.state.bytes(&[b]);
    }

    fn u64(&mut self, v: u64) {
        self.state.bytes(&v.to_le_bytes());
    }

    fn u16(&mut self, v: u16) {
        self.state.bytes(&v.to_le_bytes());
    }

    fn id(&mut self, id: NameId) {
        self.u64(id.hash);
    }

    fn maybe_id(&mut self, id: Option<NameId>) {
        match id {
            Some(id) => {
                self.byte(1);
                self.id(id);
            }
            None => self.byte(0),
        }
    }

    fn source(&mut self, source: NameSource) {
        match source {
            NameSource::Alone => self.byte(0),
            NameSource::Entity { entity } => {
                self.byte(1);
                self.u64(entity.bits());
            }
            NameSource::Name { name } => {
                self.byte(2);
                self.id(name);
            }
            NameSource::Index { index } => {
                self.byte(3);
                self.u64(u64::from(index));
            }
            NameSource::Place { key } => {
                self.byte(4);
                self.u64(key);
            }
        }
    }

    fn face(&mut self, name: &FaceName) {
        self.u64(name.node.bits());
        self.byte(name.role.code());
        self.source(name.source);
        self.u16(name.piece);
        match name.cut {
            Some(cut) => {
                self.byte(1);
                self.u64(cut.node.bits());
                self.byte(cut.role.code());
                self.source(cut.source);
                self.u16(cut.piece);
                self.byte(side_code(cut.side));
            }
            None => self.byte(0),
        }
    }

    fn finish(&self) -> u64 {
        self.state.value()
    }
}

/// The fixed code of a side in the hash.
fn side_code(side: Side) -> u8 {
    match side {
        Side::Front => 1,
        Side::Back => 2,
        Side::On => 3,
    }
}
