//! The timeline: its nodes, the rollback bar, and the kinds of operation a node holds.
//!
//! A [`Node`] is what the person authored for one step of building: which kind of operation, with every typed number
//! a [`Value`] (addressed by [`crate::FeatureField`]), every choice an enum, every reference a typed id or a
//! [`TopoRef`]. A node never names the bodies it makes: a body is derived by the rebuild as the node that makes it and
//! the output slot of that node, and an input body is named the same way, by [`BodyRef`]. Whether a node needs
//! rebuilding, what it built and what went wrong are derived and live with the rebuild.
//!
//! The behaviour of each kind (its fields, its refusal, its intent, the tool that edits it) lives in `qymcad-ops`;
//! this module holds the shape only.

use serde::{Deserialize, Serialize};

use qymcad_curve2::thread::{Hand, ThreadSide, ThreadStandard};
use qymcad_math::{Placement, Point3, Unit3};

use crate::records::{
    AxisRec, BasePlane, CompPatternRec, ComponentRec, ContourRec, EntityRec, PlaneRec, PointRec, SketchRec, SourceRec,
    TopoRef, XyzValues,
};
use crate::{AnyId, Axis2, Id, Name, Value};

mod copies;
mod finish;
mod import;
mod profile;
mod surface;

pub use copies::*;
pub use finish::*;
pub use import::*;
pub use profile::*;
pub use surface::*;

/// A node of the timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// The id.
    pub id: Id<Node>,
    /// The name shown in the timeline.
    pub name: Name,
    /// The operation and its values.
    pub kind: FeatureKind,
    /// The part (or assembly) the node belongs to.
    pub part: Id<ComponentRec>,
    /// Whether it is built.
    pub state: NodeState,
    /// The bodies the node makes that the person deleted, by slot: a piece of a split, a piece a cut leaves beside
    /// the body cut. The node still makes them (a split's intent is checked against all its pieces) and the rebuild
    /// leaves these slots out of what it keeps. A piece is no node of its own, so deleting one is written here;
    /// deleting the node would take every piece with it. Reported behaviour: a body a cut parted off could not be
    /// deleted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<BodySlot>,
}

/// Whether a node is built. Separate from the rollback bar: the bar leaves the tail of the timeline unbuilt, this
/// switches off one node, and its dependents with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeState {
    /// Built.
    Active,
    /// Not built and not shown; dependents follow into the same state.
    Suppressed,
}

/// Where the rollback bar of a part stands, over the nodes of that part alone: every part has a bar of its own, so a
/// part rolled back leaves every other part built. Only the nodes of the part above it are built; a node of the part
/// added while its bar stands above the end is put in at the bar, and the bar moves past it, which is how building
/// between existing steps works. The bar names a node, never a place in the list, so a reorder or a delete above it
/// cannot move it to another node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RollbackBar {
    /// Above every node: nothing is built.
    AtStart,
    /// Right below this node: it and every node above it are built.
    After(Id<Node>),
    /// Below every node: everything is built.
    AtEnd,
}

/// The rollback bar of one part: the part and where its bar stands, as the file holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PartBar {
    /// The part.
    pub part: Id<ComponentRec>,
    /// Where its bar stands; a bar after a node names a node of the part.
    pub bar: RollbackBar,
}

/// WHERE A ROLLBACK BAR IS MOVED: the bar of one part, told by a node of it or by the part, or the bars of every part
/// at once - what a plugin, which names no part, asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarAt {
    /// Right below this node, in the bar of its part: it and every node of its part above it are built.
    After(Id<Node>),
    /// Above every node of this part: no node of it is built.
    StartOf(Id<ComponentRec>),
    /// Below every node of this part: all of it is built.
    EndOf(Id<ComponentRec>),
    /// The bar of every part above all its nodes.
    StartOfEvery,
    /// The bar of every part below all its nodes: the whole document built.
    EndOfEvery,
}

/// A body read by a node: the node that made it and which of that node's bodies it is. The rebuild derives the same
/// pair as its body key, so a reference to a body survives every rebuild of the node that makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyRef {
    /// The node that makes the body.
    pub node: Id<Node>,
    /// Which of its bodies.
    pub slot: BodySlot,
}

/// Which of the bodies of a node. Slot 0 is the node's own body; a cut, an intersection or a split that parts a body
/// in several solids gives the further pieces the next slots, matched to the solids by the rebuild's own memo of where
/// each piece was, so an edit that moves the pieces keeps every slot on its piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodySlot {
    /// The number of the slot, from 0.
    pub index: u32,
}

impl BodySlot {
    /// The node's own body.
    pub const OWN: BodySlot = BodySlot { index: 0 };
}

/// How the tool a profile operation or a primitive makes meets a body of its part. A node in a part that has no body
/// yet with [`Combine::Add`] of [`Target::PartBody`] makes the body; [`Combine::Cut`] and [`Combine::Intersect`] with
/// no body are refused (by the operation's own check, not here).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Combine {
    /// The tool is a body of its own.
    NewBody,
    /// United with the target.
    Add(Target),
    /// Taken out of the target.
    Cut(Target),
    /// What the tool and the target have in common is kept.
    Intersect(Target),
}

/// The body a boolean of a node works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    /// The body of the part, as the nodes above leave it - one solid or several standing apart.
    PartBody,
    /// One piece of a part parted by a cut or a split: such a part holds several bodies, and the node names which.
    Piece(BodyRef),
}

/// An axis taken from the geometry of a body, read at every rebuild through the names of the body as built, so it
/// follows the body: the line of a straight edge or the axis of a circular one, the axis of a round face, or the line
/// from one vertex towards another. Which body it is read on is said by the record that holds it ([`AxisOnBody`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum BodyAxis {
    /// Along an edge: a straight edge's line, the axis of a circle or an arc.
    Edge(TopoRef),
    /// The axis of a round face (a cylinder, a cone, a sphere, a torus), as the kernel reads it off the surface.
    Face(TopoRef),
    /// Through two vertices, from the first towards the second.
    Vertices(VertexPair),
}

/// Two vertices of a body an axis runs through.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VertexPair {
    /// The vertex the axis starts at.
    pub from: TopoRef,
    /// The vertex it runs towards.
    pub to: TopoRef,
}

/// A face of a body: the body that holds it and the face by topological name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceRef {
    /// The body.
    pub body: BodyRef,
    /// The face.
    pub face: TopoRef,
}

/// An axis taken from the geometry of a named body: the body and the axis on it. What a revolve, a circular array or a
/// circular pattern of components turns about when it is picked on an edge, a round face or two vertices. The body is
/// held with the axis, so it may be another body of the part than the one the node works on (a piece of a split, a
/// body made beside it), and a reopened pick comes back on the body it was taken on with nothing built.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxisOnBody {
    /// The body the axis is read on.
    pub body: BodyRef,
    /// The axis.
    pub axis: BodyAxis,
}

/// The operation of a node, with its values. One variant per kind; the payload of each is a struct with named fields
/// so the behaviour of a kind is written once, on its struct.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FeatureKind {
    /// A sketch: its place in the order of building. The geometry is the [`SketchRec`].
    Sketch(Id<SketchRec>),
    /// A datum plane: its place in the order of building. The definition is the [`PlaneRec`].
    Plane(Id<PlaneRec>),
    /// A datum point.
    Point(Id<PointRec>),
    /// A datum axis.
    Axis(Id<AxisRec>),
    /// Regions of a sketch pushed along the normal of their plane.
    Prism(PrismFeature),
    /// Regions of a sketch turned about an axis.
    Revolve(RevolveFeature),
    /// Regions of a sketch carried along a path.
    Sweep(SweepFeature),
    /// A body or a surface through ordered sections.
    Loft(LoftFeature),
    /// A box, cylinder, sphere, cone, torus or regular prism.
    Primitive(PrimitiveFeature),
    /// Rounded edges.
    Fillet(FilletFeature),
    /// Bevelled edges.
    Chamfer(ChamferFeature),
    /// A body hollowed to walls, some faces opened.
    Shell(ShellFeature),
    /// Faces tilted from a neutral face.
    Draft(DraftFeature),
    /// Holes drilled in a body.
    Hole(HoleFeature),
    /// A thread cut on a cylinder or in a hole.
    Thread(ThreadFeature),
    /// A helical flight welded onto a shaft.
    Auger(AugerFeature),
    /// A face moved along its normal.
    PushFace(PushFaceFeature),
    /// Faces removed, their neighbours extended to close the body.
    RemoveFace(RemoveFaceFeature),
    /// A face made a plate.
    Thicken(ThickenFeature),
    /// Faces copied out as a sheet.
    FaceCopy(FaceCopyFeature),
    /// Faces copied out as a sheet moved along their normals.
    OffsetSurface(OffsetSurfaceFeature),
    /// Faces of a body replaced by a sheet.
    SurfaceReplace(SurfaceReplaceFeature),
    /// A surface spanned over a chain of edges.
    Patch(PatchFeature),
    /// Sheets sewn into one surface (or a solid, when they close).
    Stitch(StitchFeature),
    /// A sheet cut by a body, one piece kept.
    Trim(TrimFeature),
    /// Faces split by a plane, the body left whole.
    SplitFace(SplitFaceFeature),
    /// A body split by a plane into several bodies of the same part.
    SplitBody(SplitBodyFeature),
    /// A body reflected in a plane.
    Mirror(MirrorFeature),
    /// Copies of a body along up to three directions.
    LinearArray(LinearArrayFeature),
    /// Copies of a body about an axis.
    CircularArray(CircularArrayFeature),
    /// A boolean of two bodies of one part.
    BodyBoolean(BodyBooleanFeature),
    /// A body moved and turned rigidly.
    Move(MoveFeature),
    /// A piece of a cut or a split of another part, made a part by hand.
    Piece(PieceFeature),
    /// The body of a part reflected from the body of another part.
    MirrorPart(MirrorPartFeature),
    /// The body of a part repeated one to one from the body of another part.
    Instance(InstanceFeature),
    /// A pattern of components: its place in the order of building. The layout is the [`CompPatternRec`].
    CompPattern(Id<CompPatternRec>),
    /// A solid of an imported exact file.
    Import(ImportFeature),
    /// A piece of an imported mesh file.
    MeshPiece(MeshPieceFeature),
    /// A mesh body turned into a solid of flat faces.
    MeshSolid(MeshSolidFeature),
    /// A mesh body recognised into a body of exact surfaces.
    MeshRecognised(MeshRecognisedFeature),
}

/// The name of a kind of node, without its values: what catalogues, tables and tests are keyed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FeatureCode {
    /// [`FeatureKind::Sketch`].
    Sketch,
    /// [`FeatureKind::Plane`].
    Plane,
    /// [`FeatureKind::Point`].
    Point,
    /// [`FeatureKind::Axis`].
    Axis,
    /// [`FeatureKind::Prism`].
    Prism,
    /// [`FeatureKind::Revolve`].
    Revolve,
    /// [`FeatureKind::Sweep`].
    Sweep,
    /// [`FeatureKind::Loft`].
    Loft,
    /// [`FeatureKind::Primitive`].
    Primitive,
    /// [`FeatureKind::Fillet`].
    Fillet,
    /// [`FeatureKind::Chamfer`].
    Chamfer,
    /// [`FeatureKind::Shell`].
    Shell,
    /// [`FeatureKind::Draft`].
    Draft,
    /// [`FeatureKind::Hole`].
    Hole,
    /// [`FeatureKind::Thread`].
    Thread,
    /// [`FeatureKind::Auger`].
    Auger,
    /// [`FeatureKind::PushFace`].
    PushFace,
    /// [`FeatureKind::RemoveFace`].
    RemoveFace,
    /// [`FeatureKind::Thicken`].
    Thicken,
    /// [`FeatureKind::FaceCopy`].
    FaceCopy,
    /// [`FeatureKind::OffsetSurface`].
    OffsetSurface,
    /// [`FeatureKind::SurfaceReplace`].
    SurfaceReplace,
    /// [`FeatureKind::Patch`].
    Patch,
    /// [`FeatureKind::Stitch`].
    Stitch,
    /// [`FeatureKind::Trim`].
    Trim,
    /// [`FeatureKind::SplitFace`].
    SplitFace,
    /// [`FeatureKind::SplitBody`].
    SplitBody,
    /// [`FeatureKind::Mirror`].
    Mirror,
    /// [`FeatureKind::LinearArray`].
    LinearArray,
    /// [`FeatureKind::CircularArray`].
    CircularArray,
    /// [`FeatureKind::BodyBoolean`].
    BodyBoolean,
    /// [`FeatureKind::Move`].
    Move,
    /// [`FeatureKind::Piece`].
    Piece,
    /// [`FeatureKind::MirrorPart`].
    MirrorPart,
    /// [`FeatureKind::Instance`].
    Instance,
    /// [`FeatureKind::CompPattern`].
    CompPattern,
    /// [`FeatureKind::Import`].
    Import,
    /// [`FeatureKind::MeshPiece`].
    MeshPiece,
    /// [`FeatureKind::MeshSolid`].
    MeshSolid,
    /// [`FeatureKind::MeshRecognised`].
    MeshRecognised,
}

impl FeatureCode {
    /// WHETHER A NODE OF THIS KIND STANDS OUT OF THE HISTORY: a sketch and a datum hold a place and make no body; the
    /// order of building never refuses them, the bar never stands on one nor puts it aside - each is laid, shown and
    /// read by an operation wherever the bar stands - and an operation reading one takes it along when it moves. The
    /// one door of the rule, for the timeline, the bar, the rebuild, the tree, the view and the operations. Reported
    /// behaviour: a datum past the bar was hidden and not built, as if it were a step of the history.
    #[must_use]
    pub fn out_of_history(self) -> bool {
        matches!(self, FeatureCode::Sketch | FeatureCode::Plane | FeatureCode::Point | FeatureCode::Axis)
    }

    /// Whether a node of this kind makes a body: a sketch and a datum ([`FeatureCode::out_of_history`]) and a pattern
    /// of components only hold a place.
    #[must_use]
    pub fn makes_body(self) -> bool {
        !self.out_of_history() && self != FeatureCode::CompPattern
    }

    /// THE KIND OF THE NODE HOLDING THE RECORD `id` its place in the timeline ([`crate::held_by`]): a sketch, a datum
    /// plane, axis or point, a pattern of components; `None` for a record no node holds its place for.
    #[must_use]
    pub fn holding(id: AnyId) -> Option<FeatureCode> {
        match id {
            AnyId::Sketch(_) => Some(FeatureCode::Sketch),
            AnyId::Plane(_) => Some(FeatureCode::Plane),
            AnyId::Point(_) => Some(FeatureCode::Point),
            AnyId::Axis(_) => Some(FeatureCode::Axis),
            AnyId::CompPattern(_) => Some(FeatureCode::CompPattern),
            AnyId::Param(_)
            | AnyId::Node(_)
            | AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => None,
        }
    }
}

impl FeatureCode {
    /// Every code, in the order of [`FeatureKind`]: what a table test over all kinds walks.
    pub const ALL: [FeatureCode; 40] = [
        FeatureCode::Sketch,
        FeatureCode::Plane,
        FeatureCode::Point,
        FeatureCode::Axis,
        FeatureCode::Prism,
        FeatureCode::Revolve,
        FeatureCode::Sweep,
        FeatureCode::Loft,
        FeatureCode::Primitive,
        FeatureCode::Fillet,
        FeatureCode::Chamfer,
        FeatureCode::Shell,
        FeatureCode::Draft,
        FeatureCode::Hole,
        FeatureCode::Thread,
        FeatureCode::Auger,
        FeatureCode::PushFace,
        FeatureCode::RemoveFace,
        FeatureCode::Thicken,
        FeatureCode::FaceCopy,
        FeatureCode::OffsetSurface,
        FeatureCode::SurfaceReplace,
        FeatureCode::Patch,
        FeatureCode::Stitch,
        FeatureCode::Trim,
        FeatureCode::SplitFace,
        FeatureCode::SplitBody,
        FeatureCode::Mirror,
        FeatureCode::LinearArray,
        FeatureCode::CircularArray,
        FeatureCode::BodyBoolean,
        FeatureCode::Move,
        FeatureCode::Piece,
        FeatureCode::MirrorPart,
        FeatureCode::Instance,
        FeatureCode::CompPattern,
        FeatureCode::Import,
        FeatureCode::MeshPiece,
        FeatureCode::MeshSolid,
        FeatureCode::MeshRecognised,
    ];
}

impl FeatureKind {
    /// The name of this kind, without its values.
    #[must_use]
    pub fn code(&self) -> FeatureCode {
        match self {
            FeatureKind::Sketch(_) => FeatureCode::Sketch,
            FeatureKind::Plane(_) => FeatureCode::Plane,
            FeatureKind::Point(_) => FeatureCode::Point,
            FeatureKind::Axis(_) => FeatureCode::Axis,
            FeatureKind::Prism(_) => FeatureCode::Prism,
            FeatureKind::Revolve(_) => FeatureCode::Revolve,
            FeatureKind::Sweep(_) => FeatureCode::Sweep,
            FeatureKind::Loft(_) => FeatureCode::Loft,
            FeatureKind::Primitive(_) => FeatureCode::Primitive,
            FeatureKind::Fillet(_) => FeatureCode::Fillet,
            FeatureKind::Chamfer(_) => FeatureCode::Chamfer,
            FeatureKind::Shell(_) => FeatureCode::Shell,
            FeatureKind::Draft(_) => FeatureCode::Draft,
            FeatureKind::Hole(_) => FeatureCode::Hole,
            FeatureKind::Thread(_) => FeatureCode::Thread,
            FeatureKind::Auger(_) => FeatureCode::Auger,
            FeatureKind::PushFace(_) => FeatureCode::PushFace,
            FeatureKind::RemoveFace(_) => FeatureCode::RemoveFace,
            FeatureKind::Thicken(_) => FeatureCode::Thicken,
            FeatureKind::FaceCopy(_) => FeatureCode::FaceCopy,
            FeatureKind::OffsetSurface(_) => FeatureCode::OffsetSurface,
            FeatureKind::SurfaceReplace(_) => FeatureCode::SurfaceReplace,
            FeatureKind::Patch(_) => FeatureCode::Patch,
            FeatureKind::Stitch(_) => FeatureCode::Stitch,
            FeatureKind::Trim(_) => FeatureCode::Trim,
            FeatureKind::SplitFace(_) => FeatureCode::SplitFace,
            FeatureKind::SplitBody(_) => FeatureCode::SplitBody,
            FeatureKind::Mirror(_) => FeatureCode::Mirror,
            FeatureKind::LinearArray(_) => FeatureCode::LinearArray,
            FeatureKind::CircularArray(_) => FeatureCode::CircularArray,
            FeatureKind::BodyBoolean(_) => FeatureCode::BodyBoolean,
            FeatureKind::Move(_) => FeatureCode::Move,
            FeatureKind::Piece(_) => FeatureCode::Piece,
            FeatureKind::MirrorPart(_) => FeatureCode::MirrorPart,
            FeatureKind::Instance(_) => FeatureCode::Instance,
            FeatureKind::CompPattern(_) => FeatureCode::CompPattern,
            FeatureKind::Import(_) => FeatureCode::Import,
            FeatureKind::MeshPiece(_) => FeatureCode::MeshPiece,
            FeatureKind::MeshSolid(_) => FeatureCode::MeshSolid,
            FeatureKind::MeshRecognised(_) => FeatureCode::MeshRecognised,
        }
    }
}
