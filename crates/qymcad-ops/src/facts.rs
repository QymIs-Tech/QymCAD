//! The facts of the derived data a check or an apply may read: what the rebuild and the solvers worked out, which the
//! document does not hold (solved placements, boxes of parts, frames of connectors, places of faces, edges laid into a
//! sketch and laid again by the rebuild, where the plane of a sketch stands, what a body, a face or an edge of it is,
//! how many surfaces of each kind a mesh body is found to hold, where a datum stands, the table of topological names).
//!
//! The session implements [`DerivedFacts`] over the latest derived data of the rebuild. A fact the rebuild has not
//! worked out yet answers `None`; [`NothingDerived`] is a document nothing was derived for. A tool reads the same
//! facts through its read view, so a field's default derived from the geometry (a thread's length is the span of
//! its face) reads what the check of the operation reads.

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, AttachPoint, BodyRef, ComponentRec, ConnectorAnchor, ConnectorRec, DocState, DocView, EdgeName, Id,
    JointRec, NameId, NameTable, Node, PlaceHint, Refusal, RelationSlot, SecondaryAxis, SideChoice, SketchRec, TopoRef,
};
use qymcad_kernel_port::{BodyKind, Fineness, KernelRefusal, KindCounts, Overlap, Stop, SurfaceKind};
use qymcad_math::{AxisLine, AxisSpan, Box3, Frame3, Length, Placement, Point2, Point3, Relative, Unit3};
use qymcad_mesh::{MeshEdge, cylinders::CylinderSide};
use qymcad_meshfit::RecogniseSettings;
use qymcad_phrase::Phrase;

use crate::{ProjSource, PullMechanism};

/// The facts of the derived data an operation may read. Given by the session from its latest derived data.
pub trait DerivedFacts {
    /// The revision these facts were read against: its document and the evaluation of its values. `None` for facts
    /// read against no revision. A check of that very revision reads its numbers from here ([`crate::CheckCtx`]).
    fn revision(&self) -> Option<&DocState> {
        None
    }

    /// Where the last assembly solve put a component, in the frame of its parent.
    fn solved_placement(&self, component: Id<ComponentRec>) -> Option<Placement>;

    /// Where the last assembly solve put a component in the world, as it composed it, for `view` only where it holds
    /// the components that solve composed over; `None` otherwise, and the chain is walked
    /// ([`qymcad_doc::WorldPoses::world`]).
    fn solved_world(&self, view: &DocView<'_>, component: Id<ComponentRec>) -> Option<Placement>;

    /// The reading of a joint slot as the last assembly solve left it (radians for a turn, mm for a travel).
    fn slot_reading(&self, slot: RelationSlot) -> Option<f64>;

    /// The body the nodes of a part leave at the rollback bar: the one a new node of the part works on.
    fn part_body(&self, part: Id<ComponentRec>) -> Option<BodyRef>;

    /// The recipe key of the node that left `body`: a number that changes exactly when something its build reads
    /// changes, the whole chain of the part before it included (and the quality of the meshes). `None` when the body
    /// was not built.
    fn body_recipe(&self, body: BodyRef) -> Option<qymcad_math::Bits128>;

    /// The body the nodes of a part up to the node `node` leave: the one a node put in after `node` works on.
    fn part_body_after(&self, part: Id<ComponentRec>, node: Id<Node>) -> Option<BodyRef>;

    /// The body the node `node` of the document `view` hands on when it does not build: the one a switched-off node
    /// passes through, which its readers read once it is deleted alone. Read from `view`, the draft being written, so
    /// the second of two nodes deleted in one step hands on what the first left. `None` for a node consuming no body.
    fn passed_on(&self, view: DocView<'_>, node: Id<Node>) -> Option<BodyRef>;

    /// The body the node `node` was last built on where it reads `asked`: `asked`, or the body a piece gone it reads
    /// stands in now - a sketch put on another face moved the piece into the body of another node.
    fn stands_in(&self, node: Id<Node>, asked: BodyRef) -> BodyRef;

    /// The bodies the parts show: those built that no later node consumed, each with its part.
    fn shown_bodies(&self) -> Vec<ShownBody>;

    /// THE BODY THAT STANDS NOW for `body`: itself while no node consumed it, else what the node that consumed it made
    /// of it, and so on to the one shown. A node that made several pieces of it is followed to the first. `None` for a
    /// body the last rebuild did not build.
    fn standing_body(&self, body: BodyRef) -> Option<BodyRef>;

    /// How many bodies a part shows ([`DerivedFacts::shown_bodies`]). A piece is made a part only where there are two
    /// or more.
    fn bodies_shown(&self, part: Id<ComponentRec>) -> usize {
        self.shown_bodies().iter().filter(|shown| shown.part == part).count()
    }

    /// The box of what a component shows, in world space: the bodies of a part, or of every part under an assembly.
    /// `None` when nothing of it is built.
    fn part_box(&self, component: Id<ComponentRec>) -> Option<Box3>;

    /// Where a copy or a paste of a component stands so that it is not inside another body, as the world move from
    /// the original to the copy: right of the original (along world X) by the width of its box and a gap, the gap
    /// taken again while the copy's box would still overlap the box of another component or one of `clear_of`. A
    /// component with no box yet is not moved ([`Placement::IDENTITY`]): a copy of a part with no body stands where its
    /// original stands.
    ///
    /// `clear_of` holds the world boxes of the copies the same request placed before this one, which the derived data
    /// does not hold yet: two copies of one paste never land in one spot.
    fn free_place_beside(&self, component: Id<ComponentRec>, clear_of: &[Box3]) -> Placement;

    /// The frame of a mate connector in world space, as the last rebuild and solve left it: its origin and axes on
    /// the face, edge or vertex it stands on, with its offsets, facing and turn applied. `None` when what it stands on
    /// is not built or not found.
    fn connector_frame(&self, connector: Id<ConnectorRec>) -> Option<Frame3>;

    /// The frame an anchor on geometry gives in world space before a connector stands on it, as the last rebuild and
    /// solve left the body: its origin at the point asked of the face, edge or vertex, its main axis the face's normal
    /// or the edge's tangent, its secondary axis derived from the anchor or laid along the pick asked; without the
    /// facing, offsets and turn of a connector, which its records hold. What a joint made or re-anchored in one step
    /// decides its side and takes its arrangement from, before the rebuild has built the new connector. `None` when the
    /// body is not built or the anchor does not resolve on it.
    fn anchor_frame(&self, ask: AnchorAsk<'_>) -> Option<Frame3>;

    /// Where a face of a body stood when it was last built, in world space. `None` when the reference does not
    /// resolve to one face of the body, or the face is not planar.
    fn face_place(&self, body: BodyRef, face: &TopoRef) -> Option<FacePlace>;

    /// The point of an edge of a body at `share` of its length from its start, in world space, as the body was last
    /// built: the one place a point along an edge is drawn and dragged at. `None` when the reference does not resolve
    /// to one edge of the body, or the edge is drawn as no line.
    fn edge_at(&self, body: BodyRef, edge: &TopoRef, share: Relative) -> Option<EdgeAt>;

    /// The way out of the corner of an edge of a body at `share` of its length, in world space: the bisector of the
    /// outward normals of its own two faces there, out of the material - where a radius or a leg of a blend of the
    /// edge is dragged. `None` where the reference does not resolve to one edge, the edge has no two named faces, or
    /// they meet flat.
    fn edge_out(&self, body: BodyRef, edge: &TopoRef, share: Relative) -> Option<Unit3>;

    /// The vertices at the two ends of an edge of a body, as the body walks it: where its shares are counted from and
    /// where they run to. `None` where the reference does not resolve to one edge, or the edge closes on itself (a
    /// whole circle, one vertex at both ends).
    fn edge_vertices(&self, body: BodyRef, edge: &TopoRef) -> Option<EdgeVertices>;

    /// The edges of a body a projection takes, laid into the plane of `sketch` as its curves, each with the name of
    /// the edge it comes from. `None` when the body or the sketch's seat is not built, or the source does not resolve.
    fn edges_in_sketch(&self, sketch: Id<SketchRec>, source: &ProjSource) -> Option<Vec<ProjectedEdge>>;

    /// Why the edges a projection takes cannot be laid into `sketch`: a source that does not resolve, a part placed
    /// nowhere the sketch's part is. `None` when they can, or when nothing is known of it yet.
    fn projection_refusal(&self, sketch: Id<SketchRec>, source: &ProjSource) -> Option<Refusal>;

    /// The curves of the projections of `sketch` that follow their body, as the last rebuild laid them again from the
    /// body it built: one per edge a driven curve of such a projection names and the rebuild found, with that name. A
    /// curve whose edge is gone is not among them and keeps its stored points. What the contours of the sketch are
    /// found from in place of the stored points, and what those points are written back from when the person edits the
    /// sketch. `None` when the rebuild has not placed the sketch.
    fn projected_curves(&self, sketch: Id<SketchRec>) -> Option<Vec<ProjectedEdge>>;

    /// Where the plane of a sketch stands in world space, as the last rebuild seated it and the last solve placed its
    /// part: its origin at the sketch's origin, its X and Y the sketch's axes, so a point of the sheet `(x, y)` stands
    /// at `origin + x * X + y * Y`. What a tool draws its marks on the sheet by in the 3D view (the ghost of an insert,
    /// a rubber band, the trail of a fence). `None` when the rebuild has not seated the sketch.
    fn sketch_plane(&self, sketch: Id<SketchRec>) -> Option<Frame3>;

    /// What a body is as it was last built: a solid, a sheet or a bare mesh, the counts of what it is drawn with
    /// (what a recognition of a heavy mesh is weighed by before Enter) and its box. `None` when the body is not built.
    fn body_facts(&self, body: BodyRef) -> Option<BodyFacts>;

    /// The convex outline of a body as it was last built, seen along the normal of `plane`, a frame of the world, in
    /// that frame ([`Frame3::WORLD`] sees it from above): the points of its mesh nothing of it reaches past,
    /// counter-clockwise. What a block or a bar round it is measured by. Empty when the body is not built.
    fn body_outline(&self, body: BodyRef, plane: Frame3) -> Vec<Point2>;

    /// A face of a body as it was last built, in world space: the kind of its surface, its area, and for a round face
    /// the axis the kernel read off the surface with the span of the face along it (a thread's length is that span)
    /// and whether it is a shaft or a hole. `None` when the reference does not resolve to one face of the body.
    fn face_facts(&self, body: BodyRef, face: &TopoRef) -> Option<FaceFacts>;

    /// An edge of a body as it was last built, in world space: its ends, its middle, its direction there, the circle
    /// a round edge lies on (the radius of a rim) and its length along its curve. `None` when the reference does not
    /// resolve to one edge of the body.
    fn edge_facts(&self, body: BodyRef, edge: &TopoRef) -> Option<EdgeFacts>;

    /// The edges on the face `face` of a body as it was last built: those the kernel lists with the face on one of
    /// their sides now, whatever faces their names were made between. Empty for a body not built.
    fn edges_on_face(&self, body: BodyRef, face: NameId) -> Vec<NameId>;

    /// A vertex of a body as it was last built, in world space: the point the reference finds. `None` when the
    /// reference does not resolve to one vertex of the body.
    fn vertex_at(&self, body: BodyRef, vertex: &TopoRef) -> Option<Point3>;

    /// Where an element of a body stands as a reference keeps it, in the frame of the body: the centre and normal of
    /// a face, the middle and direction of an edge, the point of a vertex, by the rule the rebuild finds a lost
    /// reference again by. What a tool stores with a pick ([`qymcad_doc::Picked::seen`]). `None` when the body is not
    /// built or holds no element of that name.
    fn seen_place(&self, body: BodyRef, name: NameId) -> Option<PlaceHint>;

    /// The names of the elements a reference finds on a body as it was last built: every edge of a face picked now,
    /// for a tool that lays a list of the elements of the moment rather than the reference (the released asymmetric
    /// chamfer laid the edges a face click gave). `None` when the body is not built or the reference finds nothing.
    fn names_now(&self, body: BodyRef, reference: &TopoRef) -> Option<Vec<NameId>>;

    /// The edges a blend of `ask.edges` of a body takes, along their tangent chain or not as `ask.reach` asks, as the
    /// kernel lays the chain without a build: what a fillet or a chamfer lights before Enter as the edges it will
    /// round. Asked of the body the last rebuild built, never waiting on a kernel a job holds.
    fn blend_chain(&self, ask: BlendChainAsk<'_>) -> ChainFacts;

    /// Which bodies of different parts of an assembly go into each other, as the kernel measures the bodies the last
    /// rebuild built where the last solve put them; asked when the person asks, measured once per revision.
    fn clashes(&self, assembly: Id<ComponentRec>) -> ClashFacts;

    /// What a drag of a body leads in the assembly `ask.at`, and where it puts what it moves with the pointer at
    /// `ask.to`: the poses a solve pulling the grabbed point toward the pointer gives, or one free component moved as
    /// it is, or the joint the drag drives.
    fn pull(&self, ask: PullAsk) -> PullFacts;

    /// How many regions of each kind of surface the mesh of a body is found to be by a recognition with the settings
    /// asked, as the kernel builds it ([`qymcad_kernel_port::KernelSession::recognised_kinds`], the recognition the
    /// build makes, its rounds with the kernel included): what a recognition shows before Enter. A
    /// count takes seconds on a large mesh, so it runs off the window's thread and answers
    /// [`KindFacts::Counting`] until it lands; asked again with the same body and settings, it answers what landed.
    fn surface_kinds(&self, ask: KindsAsk) -> KindFacts;

    /// THE DRAWING OF THE EXACT SHAPE `side` - a copy an add-on keeps in a side file of its section - from the one
    /// seat of drawings the view draws from, as finely as `fineness` asks: what landed for its digest and that
    /// fineness, or [`ShapeDrawn::Waiting`] while a job of the next tick draws it; a tool reads the copy the view shows
    /// by [`Fineness::View`]. The facts a check of an operation reads draw nothing: [`ShapeDrawn::Unfinished`].
    fn drawn_shape(&self, side: &qymcad_doc::SideFile, fineness: Fineness) -> ShapeDrawn;

    /// THE BODY `body` DRAWN AS A COPY TAKEN OF IT NOW WOULD BE: its mesh, its edges and the kinds of its faces under
    /// the names a copy carries, read off the last rebuild with no kernel and no wait. [`ShapeDrawn::Unfinished`] for a
    /// body not built, a bare mesh, and the facts of a check.
    fn body_drawn(&self, body: BodyRef) -> ShapeDrawn;

    /// THE VALUE AN ADD-ON DERIVES under `ask.key` (the path of an operation laid for the view, the run of a setup):
    /// what landed, or [`DerivedAnswer::Waiting`] while a job of the next tick computes it once - a frame never
    /// computes it. The facts a check of an operation reads derive nothing: [`DerivedAnswer::Unfinished`].
    fn derived(&self, ask: &DeriveAsk<'_>) -> DerivedAnswer;

    /// How many freedoms the whole stack of joints, mates and relations leaves a component where the last solve put
    /// it: the motions of the chain that move it counted, not only the joints standing on it (a part held rigidly to a
    /// free chain moves with the chain). 0 for a grounded component, 6 for one nothing holds. `None` when nothing is
    /// solved. What the panel of joints says of the part a joint drives.
    fn freedom(&self, component: Id<ComponentRec>) -> Option<u32>;

    /// Whether a joint, a mate or a relation holds as the last solve left the assembly: it holds, it argues with the
    /// others (the solve could not make it hold with them), or it could not enter the solve at all (a connector not
    /// placed, a surface of a tangency not round), with the reason. What the panel of joints marks each row by.
    fn rule_state(&self, rule: AnyId) -> RuleState;

    /// Where a datum plane, axis or point stands in world space, as the last rebuild placed it. `None` for a record
    /// that is no datum or a datum not placed.
    fn datum_at(&self, datum: AnyId) -> Option<DatumAt>;

    /// The table of topological names the last rebuild filled: what a copy of a part renames its references by and
    /// what a reference is read against.
    fn names(&self) -> &NameTable;

    /// The side the last solve laid a joint on: its decided side, or for a side not decided the one the rebuild took
    /// as nearest to how the bodies stood. `None` when the joint was not laid.
    fn joint_side(&self, joint: Id<JointRec>) -> Option<SideChoice>;
}

/// A body a part shows ([`DerivedFacts::shown_bodies`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownBody {
    /// The body.
    pub body: BodyRef,
    /// The part it stands in.
    pub part: Id<ComponentRec>,
}

/// What an exact shape is copied of, for an add-on that keeps its own copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeOf {
    /// A body of the document.
    Body(BodyRef),
    /// The plate a sketch bounds, which is no body of the document: the kernel builds it for the copy alone.
    Plate(PlateAsk),
}

/// A plate asked of a sketch: its closed contours ([`crate::plate_contours`]) pushed down from the plane of the sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateAsk {
    /// The sketch; its plane is the top of the plate.
    pub sketch: Id<SketchRec>,
    /// How far down from that plane it goes, above zero.
    pub thickness: Length,
}

/// The copy of a shape as the kernel saved it: what it is of and the bytes, which only the kernel reads. What an add-on
/// keeps of a body or a plate it works on ([`crate::SectionWrite`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeCopy {
    /// What was copied.
    pub of: ShapeOf,
    /// The bytes of its shape.
    pub bytes: std::sync::Arc<[u8]>,
}

/// What a body is as it was last built ([`DerivedFacts::body_facts`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyFacts {
    /// A solid, a sheet or a bare mesh.
    pub made: BodyMade,
    /// The mesh it is drawn with.
    pub mesh: MeshCounts,
    /// The faces it has under names.
    pub faces: u32,
    /// The edges it has under names.
    pub edges: u32,
    /// The box of its mesh in world space: what a simplification of a mesh is sized by.
    pub bounds: Box3,
}

/// An edge of a body as it was last built, in world space ([`DerivedFacts::edge_facts`]).
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeFacts {
    /// The edge as the display mesh carries it: its ends, its middle, its direction there, the circle of a round edge.
    pub edge: MeshEdge<NameId>,
    /// Its length along its curve: the pieces of the curve as the kernel laid it added up, so a curved edge that is not
    /// round (an ellipse, a spline) is measured as well as a straight one or an arc.
    pub length: Length,
}

/// Two bodies of different parts of an assembly that go into each other, or that the kernel could not measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clash {
    /// One body.
    pub first: BodyRef,
    /// The other.
    pub second: BodyRef,
    /// How much they share; "could not measure" is not "clear of each other", so such a pair is told too.
    pub overlap: Overlap,
}

/// The clashes of an assembly ([`DerivedFacts::clashes`]).
#[derive(Clone, Debug, PartialEq)]
pub enum ClashFacts {
    /// Measured at the revision asked about: every pair that goes into each other, none when the parts stand clear.
    Measured(Vec<Clash>),
    /// Not measured yet: a rebuild holds the kernel, or shapes of the assembly are still being loaded; asked again on
    /// a later frame.
    Measuring,
    /// The kernel refused the question.
    Refused(KernelRefusal),
    /// Nothing is derived to measure: the facts of a check, of a document nothing was built for.
    NotDerived,
}

/// A chain asked ([`DerivedFacts::blend_chain`]): the body, the edges asked of it, how far the blend reaches.
#[derive(Clone, Copy, Debug)]
pub struct BlendChainAsk<'a> {
    /// The body.
    pub body: BodyRef,
    /// The edges asked.
    pub edges: &'a [NameId],
    /// How far along tangent edges the blend reaches.
    pub reach: qymcad_doc::EdgeReach,
}

/// The edges a blend takes before it is built ([`DerivedFacts::blend_chain`]).
#[derive(Clone, Debug, PartialEq)]
pub enum ChainFacts {
    /// Every edge the blend takes, each once.
    Takes(Vec<NameId>),
    /// Not asked yet: a job holds the kernel, or the body is loading; asked again on a later frame.
    Asking,
    /// Nothing to light: no body built, the facts of a check, or the kernel refused the question.
    NotDerived,
}

/// Whether a joint, a mate or a relation of an assembly holds ([`DerivedFacts::rule_state`]).
#[derive(Clone, Debug, PartialEq)]
pub enum RuleState {
    /// It holds.
    Holds,
    /// It argues with the others: the solve left it off by more than its residual, so the parts it joins stand
    /// where the others put them and its freedoms cannot be counted.
    Conflict,
    /// It could not enter the solve, and why.
    Fault(Refusal),
    /// Nothing is solved yet, or the record is no joint, mate or relation.
    NotDerived,
}

/// A body of a component grabbed and pulled ([`DerivedFacts::pull`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PullAsk {
    /// The component whose body is grabbed.
    pub owner: Id<ComponentRec>,
    /// The assembly the drag is made in.
    pub at: Id<ComponentRec>,
    /// The point grabbed, in the world, where the drag began.
    pub grip: Point3,
    /// Where the pointer is now, in the world.
    pub to: Point3,
}

/// What a pull leads and where it puts what it moves ([`DerivedFacts::pull`]).
#[derive(Clone, Debug, PartialEq)]
pub enum PullFacts {
    /// The components moved, each where it stands now in its parent: what the end of the drag writes
    /// ([`crate::AssemblyOp::Pull`]). The solver pulls the grabbed point toward the pointer along the freedoms the
    /// joints leave, so a mechanism follows as a chain; a component nothing holds moves as it is.
    Moves(PullMechanism),
    /// The drag drives this joint: a drive follows the pointer, not a pull.
    Drives(Id<JointRec>),
    /// Nothing is led: the component is grounded, or nothing reaches it from the assembly worked in; the drag goes to
    /// the camera.
    Nothing,
    /// The derived data cannot tell yet: nothing is solved, or the grabbed part stands nowhere known.
    NotDerived,
}

/// A mesh body asked how many regions of each kind of surface it holds ([`DerivedFacts::surface_kinds`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindsAsk {
    /// The body.
    pub body: BodyRef,
    /// How strictly it is recognised.
    pub settings: RecogniseSettings,
}

/// WHAT AN ADD-ON COMPUTES OFF THE WINDOW'S THREAD ([`DerivedFacts::derived`]): pure, from what it holds; the value
/// comes back as `Any`, read back by the add-on that asked under its own key.
pub trait Derive: Send + Sync {
    /// The value, or why it is not computed, in words. `stop` is asked between the steps of a long one: once it is
    /// asked, whatever the work gives is dropped, a refusal as well.
    ///
    /// # Errors
    ///
    /// The add-on's refusal of what it was asked.
    fn derive(&self, stop: &dyn Stop) -> Result<std::sync::Arc<dyn std::any::Any + Send + Sync>, Phrase>;
}

/// A value an add-on asks derived: its key - the add-on's digest of everything the value is computed from, so equal
/// keys are equal values - and what computes it when the key is new.
#[derive(Clone, Copy)]
pub struct DeriveAsk<'a> {
    /// The key.
    pub key: u128,
    /// What computes the value, made only when the key is new: a frame that finds it landed makes nothing.
    pub make: &'a dyn Fn() -> std::sync::Arc<dyn Derive>,
    /// How long it is kept.
    pub keeps: Keeps,
}

/// How long a derived value is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// For the life of the open document: a small value many are asked of, as the path of an operation.
    Document,
    /// Until another value of this name is asked: a big one shown alone, as the run of a whole setup.
    Last(&'static str),
    /// Until another of this name and subject is asked: a big one, one of each subject, as the rest of each setup. Two
    /// keys of one subject asked in a frame forget each other; the last of a subject no longer asked stays.
    LastOf(LastOf),
    /// Until it is answered: whoever asked keeps what it made of it, as a picture turned into a texture.
    Once,
}

/// The name and the subject a value of [`Keeps::LastOf`] is kept under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastOf {
    /// The name of the kind of value.
    pub name: &'static str,
    /// What it is of, as the raw id of a setup.
    pub of: u128,
}

/// What the seat of derived values answers of one key ([`DerivedFacts::derived`]).
#[derive(Clone)]
pub enum DerivedAnswer {
    /// Computed: shared by every frame that reads it.
    Ready(std::sync::Arc<dyn std::any::Any + Send + Sync>),
    /// Asked; computed by a job of the next tick, or running now.
    Waiting,
    /// The add-on refused to compute it, in these words.
    Refused(Phrase),
    /// Its job ended without an answer, or nothing derives here.
    Unfinished,
}

/// What the seat of drawings answers of one shape ([`DerivedFacts::drawn_shape`]).
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeDrawn {
    /// Drawn: shared by every frame that shows it.
    Drawn(std::sync::Arc<qymcad_kernel_port::Drawn>),
    /// Asked; drawn by a job of the next tick, or running now.
    Waiting,
    /// The kernel did not draw it, for this reason.
    Refused(qymcad_kernel_port::RefusalReason),
    /// Its job ended without an answer, or nothing draws here: the shape is not drawn in this run.
    Unfinished,
}

/// The regions of each kind of surface a mesh body holds ([`DerivedFacts::surface_kinds`]).
#[derive(Clone, Debug, PartialEq)]
pub enum KindFacts {
    /// Counted at the settings asked.
    Counted(KindCounts),
    /// The kernel refused the recognition the count asked, for this reason: Enter would be refused alike.
    Refused(qymcad_kernel_port::RefusalReason),
    /// The count runs; asked again on a later frame.
    Counting,
    /// The count ended without an answer (stopped, or it failed).
    NotCounted,
    /// Nothing is derived to count: the body is not built, or the facts of a check, which start no count.
    NotDerived,
}

/// What a body is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyMade {
    /// An exact shape the kernel holds: a solid or a sheet.
    Exact(BodyKind),
    /// A mesh with no exact shape behind it (a piece of a mesh file).
    Mesh,
}

/// The counts of a mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshCounts {
    /// Its triangles.
    pub triangles: u32,
    /// Its vertices.
    pub vertices: u32,
}

/// A face of a body as it was last built, in world space ([`DerivedFacts::face_facts`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceFacts {
    /// The kind of its surface, as the kernel read it.
    pub surface: SurfaceKind,
    /// Its area, mm^2.
    pub area: f64,
    /// Its axis, for a round face.
    pub axis: FaceAxis,
    /// The normal of its surface at the middle of the surface's own parameter bounds, out of the material, as the
    /// kernel read it ([`qymcad_kernel_port::FaceInfo::surface_normal`]): what the card of a face writes. `None` for a
    /// face no kernel laid (a bare mesh) or whose surface gives no normal there.
    pub normal: Option<Unit3>,
}

/// Whether a face has an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceAxis {
    /// A round face (a cylinder, a cone, a sphere, a torus): the axis the kernel read off its surface.
    Round(RoundFace),
    /// A face with no axis (a plane, a free surface).
    NoAxis,
}

/// A round face along its axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundFace {
    /// The axis, in world space.
    pub axis: AxisLine,
    /// Where the face begins and ends along the axis: the lowest and the highest points of the axis its own points
    /// fall on.
    pub span: AxisSpan,
    /// How far the face stands from its axis on the mean of its points: the radius of a cylinder.
    pub radius: Length,
    /// Which side of the face the material is on: a shaft or a hole, decided triangle by triangle by the one mesh
    /// reading of a cylinder ([`qymcad_mesh::cylinders::analyse`]); what a thread on the face is cut as. `None` when
    /// the face has too few triangles off its axis to tell.
    pub side: Option<CylinderSide>,
}

/// Where a datum stands in world space ([`DerivedFacts::datum_at`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DatumAt {
    /// A plane, with its in-plane axes.
    Plane(Frame3),
    /// An axis.
    Axis(AxisLine),
    /// A point.
    Point(Point3),
}

/// An anchor asked for its frame ([`DerivedFacts::anchor_frame`]): what a connector would stand on, with where on it
/// and its secondary axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorAsk<'a> {
    /// The component the connector would stand in: its place in the world is the one the frame is seen at.
    pub owner: Id<ComponentRec>,
    /// What it would stand on.
    pub anchor: &'a ConnectorAnchor,
    /// Where on the anchor.
    pub point: AttachPoint,
    /// Where its secondary axis comes from.
    pub secondary: &'a SecondaryAxis,
}

/// A point of an edge at a share of its length, in world space: the point, the way the edge runs on there, and the
/// length of the edge, mm - what a drag along the edge turns into a share of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeAt {
    /// The point.
    pub at: Point3,
    /// The way the edge runs on from it.
    pub along: Unit3,
    /// The length of the edge.
    pub length: Length,
}

/// The vertices at the two ends of an edge, as the body walks it ([`DerivedFacts::edge_vertices`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeVertices {
    /// The vertex it starts at: its shares are counted from here.
    pub start: NameId,
    /// The vertex it ends at.
    pub end: NameId,
}

/// Where a planar face stood when it was last built, in world space: the one place of a face the rebuild seats a
/// sketch on, drills a hole from and offsets a datum plane from, so a click turned into a shift from this place lands
/// where the rebuild builds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacePlace {
    /// The centre of the face: the area-weighted centre of its triangles, on its plane.
    pub origin: Point3,
    /// The outward normal of the face.
    pub normal: Unit3,
    /// The frame laid on the face: its origin at [`FacePlace::origin`], its normal [`FacePlace::normal`], its X axis
    /// by [`Frame3::from_normal`] in the frame of the body, carried into the world with the body, so a sketch frozen on
    /// the face lies as a sketch seated on it lay and a hole's shift reads along the axes the rebuild shifts it by.
    pub frame: Frame3,
    /// The outward normal of the face in the frame of its body, as the rebuild seats a sketch on it: what the X a
    /// sketch on the face holds is taken from ([`qymcad_math::SeatRule::held_on`]).
    pub body_normal: Unit3,
}

/// One edge of a body laid into a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectedEdge {
    /// The name of the edge it comes from, so the projection follows that edge through rebuilds.
    pub name: EdgeName,
    /// The edge as a curve of the sketch, in sketch units.
    pub curve: Curve,
}

/// The table of names of a document nothing was built for.
static NO_NAMES: NameTable = NameTable::EMPTY;

/// Derived facts of a document nothing was derived for yet: every question answers `None`, a copy stands where its
/// original stands, and the table of names is empty.
#[derive(Clone, Copy, Debug, Default)]
pub struct NothingDerived;

impl DerivedFacts for NothingDerived {
    fn solved_placement(&self, _component: Id<ComponentRec>) -> Option<Placement> {
        None
    }

    fn solved_world(&self, _view: &DocView<'_>, _component: Id<ComponentRec>) -> Option<Placement> {
        None
    }

    fn slot_reading(&self, _slot: RelationSlot) -> Option<f64> {
        None
    }

    fn part_body(&self, _part: Id<ComponentRec>) -> Option<BodyRef> {
        None
    }

    fn body_outline(&self, _body: BodyRef, _plane: Frame3) -> Vec<Point2> {
        Vec::new()
    }

    fn body_recipe(&self, _body: BodyRef) -> Option<qymcad_math::Bits128> {
        None
    }

    fn part_body_after(&self, _part: Id<ComponentRec>, _node: Id<Node>) -> Option<BodyRef> {
        None
    }

    fn passed_on(&self, _view: DocView<'_>, _node: Id<Node>) -> Option<BodyRef> {
        None
    }

    fn stands_in(&self, _node: Id<Node>, asked: BodyRef) -> BodyRef {
        asked
    }

    fn shown_bodies(&self) -> Vec<ShownBody> {
        Vec::new()
    }

    fn standing_body(&self, _body: BodyRef) -> Option<BodyRef> {
        None
    }

    fn part_box(&self, _component: Id<ComponentRec>) -> Option<Box3> {
        None
    }

    fn free_place_beside(&self, _component: Id<ComponentRec>, _clear_of: &[Box3]) -> Placement {
        Placement::IDENTITY
    }

    fn connector_frame(&self, _connector: Id<ConnectorRec>) -> Option<Frame3> {
        None
    }

    fn anchor_frame(&self, _ask: AnchorAsk<'_>) -> Option<Frame3> {
        None
    }

    fn edge_at(&self, _body: BodyRef, _edge: &TopoRef, _share: Relative) -> Option<EdgeAt> {
        None
    }

    fn edge_out(&self, _body: BodyRef, _edge: &TopoRef, _share: Relative) -> Option<Unit3> {
        None
    }

    fn edge_vertices(&self, _body: BodyRef, _edge: &TopoRef) -> Option<EdgeVertices> {
        None
    }

    fn face_place(&self, _body: BodyRef, _face: &TopoRef) -> Option<FacePlace> {
        None
    }

    fn edges_in_sketch(&self, _sketch: Id<SketchRec>, _source: &ProjSource) -> Option<Vec<ProjectedEdge>> {
        None
    }

    fn projection_refusal(&self, _sketch: Id<SketchRec>, _source: &ProjSource) -> Option<Refusal> {
        None
    }

    fn projected_curves(&self, _sketch: Id<SketchRec>) -> Option<Vec<ProjectedEdge>> {
        None
    }

    fn sketch_plane(&self, _sketch: Id<SketchRec>) -> Option<Frame3> {
        None
    }

    fn body_facts(&self, _body: BodyRef) -> Option<BodyFacts> {
        None
    }

    fn face_facts(&self, _body: BodyRef, _face: &TopoRef) -> Option<FaceFacts> {
        None
    }

    fn edge_facts(&self, _body: BodyRef, _edge: &TopoRef) -> Option<EdgeFacts> {
        None
    }

    fn vertex_at(&self, _body: BodyRef, _vertex: &TopoRef) -> Option<Point3> {
        None
    }

    fn edges_on_face(&self, _body: BodyRef, _face: NameId) -> Vec<NameId> {
        Vec::new()
    }

    fn drawn_shape(&self, _side: &qymcad_doc::SideFile, _fineness: Fineness) -> ShapeDrawn {
        ShapeDrawn::Unfinished
    }

    fn body_drawn(&self, _body: BodyRef) -> ShapeDrawn {
        ShapeDrawn::Unfinished
    }

    fn derived(&self, _ask: &DeriveAsk<'_>) -> DerivedAnswer {
        DerivedAnswer::Unfinished
    }

    fn seen_place(&self, _body: BodyRef, _name: NameId) -> Option<PlaceHint> {
        None
    }

    fn names_now(&self, _body: BodyRef, _reference: &TopoRef) -> Option<Vec<NameId>> {
        None
    }

    fn blend_chain(&self, _ask: BlendChainAsk<'_>) -> ChainFacts {
        ChainFacts::NotDerived
    }

    fn clashes(&self, _assembly: Id<ComponentRec>) -> ClashFacts {
        ClashFacts::NotDerived
    }

    fn pull(&self, _ask: PullAsk) -> PullFacts {
        PullFacts::NotDerived
    }

    fn surface_kinds(&self, _ask: KindsAsk) -> KindFacts {
        KindFacts::NotDerived
    }

    fn freedom(&self, _component: Id<ComponentRec>) -> Option<u32> {
        None
    }

    fn rule_state(&self, _rule: AnyId) -> RuleState {
        RuleState::NotDerived
    }

    fn datum_at(&self, _datum: AnyId) -> Option<DatumAt> {
        None
    }

    fn names(&self) -> &NameTable {
        &NO_NAMES
    }

    fn joint_side(&self, _joint: Id<JointRec>) -> Option<SideChoice> {
        None
    }
}
