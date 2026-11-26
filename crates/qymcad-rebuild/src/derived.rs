//! What a rebuild derives from one revision of the document: the state of every node, every body with its mesh and
//! names, the place of every datum and sketch plane, the solved placements of the assembly and the table of
//! topological names. The one job owned here is "hold the derived data of a revision": it is never stored in the
//! document, never in an undo step, never in the dirty key, and the next rebuild reads it back only as a memo.
//!
//! The fields are private: a [`Derived`] is made only by [`crate::derive()`], so a reader cannot be handed one whose
//! bodies, nodes and names disagree.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, BodyRef, BodySlot, ComponentRec, DocKey, DocRev, DocState, DocView, EntityRec, Id, ItemRef, NameId,
    NameTable, Node, PlaceHint, ProjectionRec, Refusal, SketchRec, SourceRec,
};
use qymcad_kernel_port::{BodyVertex, EdgeLine, GeomQuality, LandingNote, SurfaceKind};
use qymcad_math::{AxisLine, Frame3, Plane, Point3, Rgb, Unit3};
use qymcad_mesh::Built;
use qymcad_ops::ProjectedEdge;
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

mod lighter;
mod settled;
mod solved;
mod witness;

pub(crate) use lighter::LighterMemo;
pub use settled::{SettledCopy, SketchSettled};
pub use solved::{AssemblyDerived, AssemblyFault, SlotOf, SurfacePlace, TangentPlaces};
pub(crate) use witness::{SeenAt, Witness, Witnesses};

use crate::resolve::{BodyPools, Live};
use crate::{BodyKey, RebuildReport, RecipeKey};

/// The number of a derived revision: it grows with every pass, so a view cache keyed by it follows every rebuild.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct DerivedRev {
    number: u64,
}

impl DerivedRev {
    /// The number.
    #[must_use]
    pub fn number(self) -> u64 {
        self.number
    }

    pub(crate) fn next(self) -> DerivedRev {
        DerivedRev { number: self.number.saturating_add(1) }
    }

    /// The revision of number `number`, read back from a cache.
    pub(crate) fn at(number: u64) -> DerivedRev {
        DerivedRev { number }
    }
}

/// The derived data of one revision of the document.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    rev: DerivedRev,
    for_doc: Option<DocRev>,
    for_key: Option<DocKey>,
    nodes: BTreeMap<Id<Node>, NodeDerived>,
    bodies: BTreeMap<BodyKey, BodyDerived>,
    sketches: BTreeMap<Id<SketchRec>, SketchDerived>,
    datums: BTreeMap<AnyId, DatumPlace>,
    part_bodies: BTreeMap<Id<ComponentRec>, BodyKey>,
    assembly: AssemblyDerived,
    names: Arc<NameTable>,
    sources: BTreeMap<Id<SourceRec>, SourceDigest>,
    report: RebuildReport,
    settle: Settle,
    witnesses: Arc<Witnesses>,
    pools: PoolMemo,
    /// The quality the meshes of its bodies were laid at: a kernel session of another lays them again.
    meshed_at: GeomQuality,
}

/// The pools of the bodies a reference was resolved on, remembered by the derived data they are worked out of
/// ([`Derived::resolve`]): the data no longer changes, so a tool reading the references of a node every frame walks
/// the names of the document once per body. A copy of the data works them out again.
#[derive(Default)]
pub(crate) struct PoolMemo {
    kept: Mutex<BTreeMap<BodyKey, Arc<BodyPools>>>,
}

impl Clone for PoolMemo {
    fn clone(&self) -> PoolMemo {
        PoolMemo::default()
    }
}

impl core::fmt::Debug for PoolMemo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PoolMemo").finish_non_exhaustive()
    }
}

/// Whether a pass placed every sketch on a face of another component by the placements its own solve gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Settle {
    /// It did: the derived data agrees with itself.
    #[default]
    Settled,
    /// A sketch on a face of another component was placed by the placements of the previous solve, and this solve
    /// moved one of the two components: the scheduler runs the revision once more, from this memo.
    Again,
    /// A sketch was open: the nodes of the work it does not stand on were held at their memo and the assembly not
    /// solved again, so a change in the sketch costs its own nodes alone, as the released program rebuilt on leaving
    /// the sketch (`rebuild_after_sketch`); the scheduler runs the revision again once the sketch is closed.
    Held,
}

/// What became of one node.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeDerived {
    /// The recipe it was derived from.
    pub recipe: RecipeKey,
    /// Built, failed, unbuilt, switched off or past the bar.
    pub outcome: NodeOutcome,
    /// What it says in yellow beside the node.
    pub notes: Vec<NodeNote>,
    /// The bodies it made, slot 0 first.
    pub outputs: Vec<BodyKey>,
    /// What each of its references resolved to this time, where it was not the name itself.
    pub resolved: Vec<Found>,
    /// Where each piece of a cut or a split stood, so the next build keeps every slot on its piece.
    pub pieces: PieceMemo,
}

/// The state of a node after a rebuild.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeOutcome {
    /// Built as asked (or placed, for a sketch, a datum, a pattern of components).
    Built,
    /// Refused: red with its reason.
    Failed {
        /// The reason.
        refusal: Refusal,
        /// Whether the body of its last good build still stands for its dependents.
        kept: Kept,
    },
    /// Not built because what it reads is not.
    Unbuilt {
        /// Why.
        cause: UnbuiltCause,
    },
    /// Switched off by the person.
    Suppressed,
    /// Below the rollback bar.
    PastBar,
}

/// Whether a failed node still has a body standing for its dependents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kept {
    /// The body of its last good build stands; its dependents build on it.
    LastGood,
    /// It never built; its dependents are unbuilt.
    Nothing,
    /// Its bodies were lost with the thread that built them; it is built again by the next run.
    Lost,
    /// Its result was refused after it was built (it left the body of its part in pieces); the body it worked on
    /// passes through in its place, so its dependents build on the body as it stood before the node.
    PassedThrough,
}

/// Why a node was not built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnbuiltCause {
    /// A node it reads has no body.
    InputNotBuilt {
        /// That node.
        maker: Id<Node>,
    },
    /// A node it reads is switched off and passes no body through.
    InputSuppressed {
        /// That node.
        maker: Id<Node>,
    },
    /// The rebuild was stopped before it came to the node.
    Stopped,
}

impl NodeOutcome {
    /// Whether the outcome stands for its recipe: a node the run did not reach, or whose bodies were lost with a
    /// thread, is built again whatever its key.
    pub(crate) fn stands(&self) -> Stands {
        match self {
            NodeOutcome::Unbuilt { cause: UnbuiltCause::Stopped } | NodeOutcome::Failed { kept: Kept::Lost, .. } => {
                Stands::Redo
            }
            NodeOutcome::Built
            | NodeOutcome::Failed { .. }
            | NodeOutcome::Unbuilt { .. }
            | NodeOutcome::Suppressed
            | NodeOutcome::PastBar => Stands::Kept,
        }
    }
}

/// Whether a derived node outcome stands for its recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stands {
    /// It stands; an equal recipe reuses it.
    Kept,
    /// It is built again.
    Redo,
}

/// A yellow note of a node.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeNote {
    /// The kernel built the node, but not wholly as asked.
    Landing(LandingNote),
    /// A warning the file of the released program kept from its last rebuild, for a node the file's own bodies stand
    /// for: the released program showed it on opening, and so does the first run, until the node is built again.
    Kept(KeptNote),
    /// A reference whose name was gone was taken by the one element standing exactly where it was picked.
    FoundByPlace {
        /// The name it held.
        was: NameId,
        /// The name found there.
        now: NameId,
    },
    /// A body of a file of an earlier schema this build rebuilt otherwise than the file saved it: its volume stands
    /// past the step of a document's volumes off the volume of the mesh the file kept.
    RebuiltOtherwise {
        /// The volume of the mesh the file kept.
        saved: qymcad_math::Volume,
        /// The volume of the body this build made.
        now: qymcad_math::Volume,
    },
}

impl Said for NodeNote {
    fn phrase(&self) -> Phrase {
        match self {
            NodeNote::Landing(note) => note.phrase(),
            NodeNote::Kept(note) => note.phrase(),
            NodeNote::FoundByPlace { .. } => Phrase::new(key!("rebuild-found-by-place")),
            NodeNote::RebuiltOtherwise { saved, now } => Phrase::new(key!("rebuild-rebuilt-otherwise"))
                .with("saved", Arg::Number(Measure { value: saved.mm3, precision: Precision::Hundredths }))
                .with("now", Arg::Number(Measure { value: now.mm3, precision: Precision::Hundredths })),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            NodeNote::Landing(note) => note.tone(),
            NodeNote::Kept(_) | NodeNote::FoundByPlace { .. } | NodeNote::RebuiltOtherwise { .. } => Tone::Warning,
        }
    }
}

/// How far the volume of a body rebuilt may stand off the volume of the mesh a file of an earlier schema kept of it
/// before it is said rebuilt otherwise: the two are tessellations of one shape at the same quality, and the step of a
/// document holds its volumes to 0.5 % (the largest seen 0.278 %).
const REBUILT_WITHIN: f64 = 0.005;

/// THE VOLUMES OF THE BODIES A FILE OF AN EARLIER SCHEMA KEPT, by body: what the first rebuild of the opened file
/// compares the bodies it makes with ([`crate::Rebuilder::compare_with`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedBodies {
    volumes: BTreeMap<BodyKey, qymcad_math::Volume>,
}

impl SavedBodies {
    /// The volumes of the meshes of the bodies `shown` holds: the derived data a file of an earlier schema shows
    /// until its rebuild lands ([`Derived::shown_until_rebuilt`]).
    #[must_use]
    pub fn of(shown: &Derived) -> SavedBodies {
        let mut volumes = BTreeMap::new();
        for key in shown.bodies().keys() {
            if let Some(body) = shown.bodies().get(key)
                && body.sheet == Sheetness::Solid
            {
                volumes.insert(*key, qymcad_math::Volume::mm3(body.built.mesh().volume()));
            }
        }
        SavedBodies { volumes }
    }

    /// The volume the file kept of `body`, where it kept one.
    #[must_use]
    pub fn volume(&self, body: BodyKey) -> Option<qymcad_math::Volume> {
        self.volumes.get(&body).copied()
    }

    /// Whether `now` stands past [`REBUILT_WITHIN`] off `saved`.
    #[must_use]
    pub fn otherwise(saved: qymcad_math::Volume, now: qymcad_math::Volume) -> bool {
        (now.mm3 - saved.mm3).abs() > REBUILT_WITHIN * saved.mm3.abs().max(f64::MIN_POSITIVE)
    }
}

/// A WARNING THE RELEASED PROGRAM KEPT IN ITS FILE beside a node (`node_warnings`), in the words it said it with. The
/// file holds the kind and, for dropped edges, the counts, not the names or the share a rebuild of this build gives,
/// so the note is said by the released words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptNote {
    /// `dropped` of the `asked` edges of a blend could not be taken; the rest were.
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

impl Said for KeptNote {
    fn phrase(&self) -> Phrase {
        match self {
            KeptNote::EdgesDropped { asked, dropped } => Phrase::new(key!("warn-edges-dropped"))
                .with("asked", Arg::count(*asked))
                .with("dropped", Arg::count(*dropped)),
            KeptNote::FoundByPlace => Phrase::new(key!("warn-ref-found-by-place")),
            KeptNote::KeptAsItCame => Phrase::new(key!("warn-import-kept-as-it-came")),
            KeptNote::SteppedBack => Phrase::new(key!("warn-built-stepped-back")),
        }
    }

    fn tone(&self) -> Tone {
        Tone::Warning
    }
}

/// A reference that resolved to another name than it held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// The name held.
    pub was: NameId,
    /// The name it resolved to.
    pub now: NameId,
    /// Which step of resolution found it.
    pub by: FoundBy,
}

/// The step of resolution that carried a name onto another, in the order they are asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoundBy {
    /// The record of a merge the name gave way in, or a piece returned to its whole.
    Absorbed,
    /// The same edge between the same faces after a face was split or merged.
    CanonicalEdge,
    /// The one live element of the same recipe.
    SameRecipe,
    /// The one element standing exactly where it was picked; told to the person.
    Place,
    /// The other piece of a split face; told to the person as a find by place is.
    OtherPiece,
    /// The only face of the body.
    OnlyFace,
    /// The one face sharing edges with the most of the faces the lost one shared edges with when last found by name;
    /// told to the person as a find by place is.
    Neighbours,
}

/// Where the pieces of a cut or a split stood.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PieceMemo {
    /// Every piece, by slot.
    pub pieces: Vec<PieceAt>,
}

/// One piece and where its centre of mass stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceAt {
    /// The slot it holds.
    pub slot: BodySlot,
    /// Its centre of mass, in the part.
    pub at: Point3,
}

/// One derived body.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyDerived {
    /// Its display mesh, faces and edges, each under its name.
    pub built: Arc<Built<NameId>>,
    /// A solid, a sheet or a bare mesh.
    pub sheet: Sheetness,
    /// The kind of surface of each face, as the kernel read it.
    pub surfaces: Arc<BTreeMap<NameId, SurfaceKind>>,
    /// The axis of each round face (a cylinder, a cone, a sphere, a torus), as the kernel read it off the exact
    /// surface, in the frame of the body: what an axis taken from a face stands on, read alike with the kernel at hand
    /// or not. A face with no axis is not listed.
    pub axes: Arc<BTreeMap<NameId, AxisLine>>,
    /// The normal of each face's surface at the middle of the surface's own parameter bounds, as the kernel read it
    /// ([`qymcad_kernel_port::FaceInfo::surface_normal`]), in the frame of the body: the normal the card of a face
    /// writes. A face whose surface gives none there, and every face of a body no kernel laid, is not listed.
    pub normals: Arc<BTreeMap<NameId, Unit3>>,
    /// The part it belongs to.
    pub owner: Id<ComponentRec>,
    /// The node that consumes it (THE consumed rule: a body consumed is not shown and not exported).
    pub consumed_by: Option<Id<Node>>,
    /// Where its exact shape is.
    pub shape: ShapeHeld,
    /// The colours single faces carry, by name: the colours the file of an import gives its faces, carried onto every
    /// later body of the part whose faces keep those names.
    pub face_colours: Arc<BTreeMap<NameId, Rgb>>,
    /// Every edge of [`BodyDerived::built`] as it is drawn: its curve laid as points and how its faces meet. The
    /// kernel lays the edges of an exact body; the edges of a bare mesh are its feature edges, where two faces of the
    /// mesh meet or the mesh ends.
    pub lines: Arc<Vec<EdgeLine>>,
    /// Every vertex of the body as its maker lists it: the kernel's own vertices of an exact body, under the names the
    /// kernel gives them; for a bare mesh, the ends of its feature edges, named by the same rule. A reader takes these
    /// and never matches the ends of [`BodyDerived::built`]'s edges by distance.
    pub vertices: Arc<Vec<BodyVertex>>,
    /// Its mesh made lighter for the nodes that read it as a mesh ([`BodyDerived::lighter`]), shared by its copies.
    pub(crate) lighter: LighterMemo,
}

impl BodyDerived {
    /// THE PLACE OF A FLAT FACE of this body, in the frame of the body: its centre (the area-weighted centre of its
    /// triangles) and its outward normal. The one place a sketch is seated on a face from, a hole drilled from, a datum
    /// plane offset from, and a tool's click on the face turned into a shift from, so a hole lands where it was
    /// clicked whatever the outline of its face. `None` for a name the body has no face under, or a face with no
    /// normal.
    #[must_use]
    pub fn face_plane(&self, face: NameId) -> Option<Plane> {
        let named = self.built.faces().iter().find(|f| f.name == face)?;
        named.face.normal().map(|normal| Plane { origin: named.face.centroid(), normal })
    }

    /// THE POINT OF AN EDGE AT `share` OF ITS LENGTH from its start, in the frame of the body, on the line the edge is
    /// drawn as ([`BodyDerived::lines`]): the one walk along an edge to a share of it (`mesh_edges::at_share`). `None`
    /// for a name the body draws no edge under, or a line with no length.
    #[must_use]
    pub fn edge_at(&self, edge: NameId, share: qymcad_math::Relative) -> Option<qymcad_ops::EdgeAt> {
        let line = self.lines.iter().find(|l| l.name == edge)?;
        let on = crate::mesh_edges::at_share(&line.points, share.share)?;
        let along = (*line.points.get(on.chord + 1)? - *line.points.get(on.chord)?).unit()?;
        let length = qymcad_math::measure::CurveLength::along(&line.points)?.length();
        Some(qymcad_ops::EdgeAt { at: on.at, along, length })
    }

    /// The vertices at the two ends of the edge `edge`, as the body walks it ([`BodyDerived::vertices`], each listing the
    /// ends of the edges meeting there). `None` for an edge no vertex lists, or one closing on itself.
    #[must_use]
    pub fn edge_vertices(&self, edge: NameId) -> Option<qymcad_ops::EdgeVertices> {
        let at = |wanted: qymcad_kernel_port::EdgeEnds| {
            self.vertices
                .iter()
                .find(|vertex| vertex.edges.iter().any(|meets| meets.edge == edge && meets.ends == wanted))
                .map(|vertex| vertex.name)
        };
        Some(qymcad_ops::EdgeVertices {
            start: at(qymcad_kernel_port::EdgeEnds::Start)?,
            end: at(qymcad_kernel_port::EdgeEnds::Finish)?,
        })
    }

    /// THE WAY OUT OF THE CORNER OF AN EDGE at `at`, a point of it in the frame of the body: the bisector of the
    /// outward normals of its own two faces (`faces`, as its name says) there, out of the material - where a radius or
    /// a leg of a blend of the edge is dragged ([`crate::mesh_edges::out_between`]). `None` for a face the body has no
    /// triangles of, or two faces meeting flat.
    #[must_use]
    pub fn edge_out(&self, faces: qymcad_kernel_port::FacePair, at: Point3) -> Option<Unit3> {
        crate::mesh_edges::out_between(&self.built, faces, at)
    }

    /// The item whose world placement places this body: the component it belongs to. A body of a part stands where
    /// its part stands; the copy of a component pattern is a body of the pattern's node owned by the copy, and stands
    /// where the copy stands.
    #[must_use]
    pub fn placed_by(&self) -> ItemRef {
        ItemRef::Record(AnyId::Component(self.owner))
    }
}

/// What kind of body a derived body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sheetness {
    /// A closed solid.
    Solid,
    /// An open sheet.
    Sheet,
    /// A mesh with no exact shape behind it (a piece of a mesh file).
    Mesh,
}

/// Where the exact shape of a derived body is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShapeHeld {
    /// Held by the kernel session under the body's key.
    InKernel,
    /// Saved in the bundle and not yet loaded into the session.
    BlobOnly,
    /// Nowhere: a mesh body, or a body whose shape was lost with a thread.
    None,
}

/// Where a datum stands, in the frame of its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatumPlace {
    /// A plane, with its in-plane axes.
    Plane(Frame3),
    /// An axis.
    Axis(AxisLine),
    /// A point.
    Point(Point3),
}

/// The derived data of a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchDerived {
    /// The plane of the sketch, in the frame of its part, its X and Y the sketch's axes.
    pub frame: Frame3,
    /// The curves of the projections that follow their body, laid again from the body as this rebuild built it: each
    /// driven curve by the edge it was projected from. A curve whose edge is gone keeps its stored points.
    pub projected: BTreeMap<Id<EntityRec>, Curve>,
    /// The projections whose curves are not laid yet: one made where nothing was derived, or one of a face that has
    /// gained edges since. Each with the edges of its source laid into the plane, for the one operation that writes
    /// them into the sketch.
    pub to_lay: Vec<ToLay>,
    /// The sketch as its constraints place it ([`qymcad_ops::solved_copy`]): what the nodes reading it are built
    /// from, the document left as it was saved.
    pub settled: SketchSettled,
}

/// A projection whose curves are not all laid, with the curves its source gives now.
#[derive(Clone, Debug, PartialEq)]
pub struct ToLay {
    /// The projection.
    pub projection: Id<ProjectionRec>,
    /// The edges of its source that no curve of it holds, laid into the plane of the sketch.
    pub edges: Vec<ProjectedEdge>,
}

/// The digest of an embedded file, kept with the bytes it was taken of so it is taken once per file.
#[derive(Clone, Debug)]
pub(crate) struct SourceDigest {
    pub(crate) bytes: Arc<[u8]>,
    pub(crate) digest: RecipeKey,
}

impl Derived {
    /// The derived data of nothing: what the first rebuild of a document, and "rebuild everything", start from.
    #[must_use]
    pub fn empty() -> Derived {
        Derived::default()
    }

    /// Nothing derived but the table of names of this one: what a run that builds everything starts from. A name is
    /// a recipe, not a shape, and the references of the document hold names an earlier build gave or the file opened
    /// with; a picked edge whose face a later build merged into its neighbour is read by its recipe, which only the
    /// table holds. Measured on the shipped cooler: the first rebuild of the opened file started from an empty table,
    /// and 3 picked edges of rounding 263 were names it no longer knew; on the private cooler sample 25 edges of
    /// rounding 264, and the rounding was refused.
    pub(crate) fn names_only(&self) -> Derived {
        Derived {
            names: Arc::clone(&self.names),
            witnesses: Arc::clone(&self.witnesses),
            meshed_at: self.meshed_at,
            ..Derived::default()
        }
    }

    /// The quality the meshes of its bodies were laid at.
    #[must_use]
    pub fn meshed_at(&self) -> GeomQuality {
        self.meshed_at
    }

    /// Where the faces references name stood when they were last found by name ([`Witnesses`]).
    pub(crate) fn witnesses(&self) -> &Witnesses {
        &self.witnesses
    }

    /// The witnesses, shared.
    pub(crate) fn witnesses_shared(&self) -> Arc<Witnesses> {
        Arc::clone(&self.witnesses)
    }

    /// The pools of `body` (`derived`), worked out once for this derived data.
    pub(crate) fn pools_of(&self, body: BodyKey, derived: &BodyDerived) -> Arc<BodyPools> {
        let mut kept = self.pools.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pools) = kept.get(&body) {
            return Arc::clone(pools);
        }
        let live =
            Live { built: &derived.built, lines: &derived.lines, names: &self.names, witnessing: None, pools: None };
        let pools = Arc::new(BodyPools::of(&live));
        kept.insert(body, Arc::clone(&pools));
        pools
    }

    /// The number of this derived revision.
    #[must_use]
    pub fn rev(&self) -> DerivedRev {
        self.rev
    }

    /// The revision of the document it was derived from; `None` for [`Derived::empty`].
    #[must_use]
    pub fn for_doc(&self) -> Option<DocRev> {
        self.for_doc
    }

    /// The authored key of the document it was derived from: the stamp of its cache in a saved file. `None` for
    /// [`Derived::empty`].
    #[must_use]
    pub fn for_key(&self) -> Option<DocKey> {
        self.for_key
    }

    /// Every node's derived state.
    #[must_use]
    pub fn nodes(&self) -> &BTreeMap<Id<Node>, NodeDerived> {
        &self.nodes
    }

    /// One node's derived state.
    #[must_use]
    pub fn node(&self, node: Id<Node>) -> Option<&NodeDerived> {
        self.nodes.get(&node)
    }

    /// Every derived body.
    #[must_use]
    pub fn bodies(&self) -> &BTreeMap<BodyKey, BodyDerived> {
        &self.bodies
    }

    /// One derived body.
    #[must_use]
    pub fn body(&self, body: BodyKey) -> Option<&BodyDerived> {
        self.bodies.get(&body)
    }

    /// THE COMPONENT `body` STANDS FOR: the owner of its derived body ([`BodyDerived::placed_by`]) - its part, or the
    /// copy a pattern of components laid it for - else, for a body not built, the part of the node that makes it.
    /// `None` for a body of no node.
    #[must_use]
    pub fn body_owner(&self, doc: DocView<'_>, body: BodyRef) -> Option<Id<ComponentRec>> {
        self.body(BodyKey::from(body)).map(|derived| derived.owner).or_else(|| qymcad_doc::part_of_body(doc, body))
    }

    /// Where an element of a body stands as a reference keeps it, in the frame of the body: the centre and normal of a
    /// face, the middle and direction of an edge, the point of a vertex. The rule resolution finds a reference that no
    /// longer resolves by name again by, so a pick stored with this place is found by it. `None` when the body is not
    /// built or holds nothing under the name.
    #[must_use]
    pub fn seen_place(&self, body: BodyKey, name: NameId) -> Option<PlaceHint> {
        let derived = self.bodies.get(&body)?;
        Live { built: &derived.built, lines: &derived.lines, names: &self.names, witnessing: None, pools: None }
            .place(name)
    }

    /// The derived data of a sketch.
    #[must_use]
    pub fn sketch(&self, sketch: Id<SketchRec>) -> Option<&SketchDerived> {
        self.sketches.get(&sketch)
    }

    /// Where every placed datum stands.
    #[must_use]
    pub fn datums(&self) -> &BTreeMap<AnyId, DatumPlace> {
        &self.datums
    }

    /// The body each part leaves at the end of its timeline: what a tool meets, another part repeats, an export
    /// writes for the part.
    #[must_use]
    pub fn part_body(&self, part: Id<ComponentRec>) -> Option<BodyKey> {
        self.part_bodies.get(&part).copied()
    }

    /// The solved assembly.
    #[must_use]
    pub fn assembly(&self) -> &AssemblyDerived {
        &self.assembly
    }

    /// The table of topological names every reference resolves against.
    #[must_use]
    pub fn names(&self) -> &NameTable {
        &self.names
    }

    /// The report of the pass that made this.
    #[must_use]
    pub fn report(&self) -> &RebuildReport {
        &self.report
    }

    /// The derived data as a document opened from its bundle holds it: every exact shape the session held is now only
    /// in the bundle's blobs ([`ShapeHeld::BlobOnly`]). Opening does not rebuild: the meshes, names and states are
    /// shown as they were saved, and a shape is loaded into the session only when something asks about it
    /// ([`crate::Rebuilder::want`]).
    #[must_use]
    pub fn as_opened(&self) -> Derived {
        let mut out = self.clone();
        for body in out.bodies.values_mut() {
            if body.shape == ShapeHeld::InKernel {
                body.shape = ShapeHeld::BlobOnly;
            }
        }
        out
    }

    /// The same derived data with the report of a run that ended otherwise (a job that unwound): what the scheduler
    /// installs so the end of every run is told.
    #[must_use]
    pub fn with_report(&self, report: RebuildReport) -> Derived {
        Derived { report, ..self.clone() }
    }
}

/// The parts of a [`Derived`] as the pass fills them.
pub(crate) struct DerivedParts {
    pub(crate) rev: DerivedRev,
    pub(crate) for_doc: Option<DocRev>,
    pub(crate) for_key: Option<DocKey>,
    pub(crate) nodes: BTreeMap<Id<Node>, NodeDerived>,
    pub(crate) bodies: BTreeMap<BodyKey, BodyDerived>,
    pub(crate) sketches: BTreeMap<Id<SketchRec>, SketchDerived>,
    pub(crate) datums: BTreeMap<AnyId, DatumPlace>,
    pub(crate) part_bodies: BTreeMap<Id<ComponentRec>, BodyKey>,
    pub(crate) assembly: AssemblyDerived,
    pub(crate) names: Arc<NameTable>,
    pub(crate) sources: BTreeMap<Id<SourceRec>, SourceDigest>,
    pub(crate) report: RebuildReport,
    pub(crate) settle: Settle,
    pub(crate) witnesses: Arc<Witnesses>,
    pub(crate) meshed_at: GeomQuality,
}

impl Derived {
    pub(crate) fn from_parts(parts: DerivedParts) -> Derived {
        let DerivedParts {
            rev,
            for_doc,
            for_key,
            nodes,
            bodies,
            sketches,
            datums,
            part_bodies,
            assembly,
            names,
            sources,
            report,
            settle,
            witnesses,
            meshed_at,
        } = parts;
        Derived {
            rev,
            for_doc,
            for_key,
            nodes,
            bodies,
            sketches,
            datums,
            part_bodies,
            assembly,
            names,
            sources,
            report,
            settle,
            witnesses,
            pools: PoolMemo::default(),
            meshed_at,
        }
    }

    pub(crate) fn settle(&self) -> Settle {
        self.settle
    }

    /// Whether every node was built for the revision: false for a revision built with the nodes an open sketch does
    /// not stand on held at the memo ([`Settle::Held`]), whose bodies are of before the change. What an export waits
    /// for, as it writes the bodies as they stand.
    #[must_use]
    pub fn whole(&self) -> bool {
        self.settle != Settle::Held
    }

    /// The same derived data bound to the revision `state` of the document: what the scheduler takes a document
    /// opened from its bundle with (of the key it was derived from), so opening does not rebuild, and what stands for
    /// a head moved in what no node reads ([`crate::Rebuilder::moved`], [`crate::Moved::Unread`]). The key goes with
    /// the revision: the cache of a saved file is stamped with it, and a stamp of the head before the move would leave
    /// the file saved without its cache.
    pub(crate) fn bound_to(&self, state: &DocState) -> Derived {
        Derived { for_doc: Some(state.rev), for_key: Some(state.key), ..self.clone() }
    }

    /// The same derived data with the shapes of `held` loaded into the session and the shapes of `lost` known to be
    /// in none: what a run starts from after loading the blobs of the bodies wanted, so the nodes of a body whose blob
    /// did not load are built again.
    pub(crate) fn with_shapes(&self, shapes: &ShapesNow) -> Derived {
        let mut out = self.clone();
        for (key, body) in &mut out.bodies {
            if shapes.held.contains(key) {
                body.shape = ShapeHeld::InKernel;
            } else if shapes.lost.contains(key) {
                body.shape = ShapeHeld::None;
            }
        }
        out
    }

    pub(crate) fn sources(&self) -> &BTreeMap<Id<SourceRec>, SourceDigest> {
        &self.sources
    }

    pub(crate) fn names_shared(&self) -> Arc<NameTable> {
        Arc::clone(&self.names)
    }

    pub(crate) fn sketches(&self) -> &BTreeMap<Id<SketchRec>, SketchDerived> {
        &self.sketches
    }

    pub(crate) fn part_bodies(&self) -> &BTreeMap<Id<ComponentRec>, BodyKey> {
        &self.part_bodies
    }
}

/// Which shapes a run starts with in the session and which in none.
#[derive(Clone, Debug, Default)]
pub(crate) struct ShapesNow {
    /// Loaded from their blobs.
    pub(crate) held: Vec<BodyKey>,
    /// In no blob that loads, nor in the session.
    pub(crate) lost: Vec<BodyKey>,
}
