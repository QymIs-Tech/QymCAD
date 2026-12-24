//! Why the rebuild could not build a node, place a datum or translate a mate, as a typed reason with words. The one
//! job owned here is "say what the document asked that the rebuild could not do": a reason of the kernel stays a
//! [`qymcad_kernel_port::KernelRefusal`], a fault of a value stays a [`qymcad_doc::ValueRefusal`], and only what the
//! translation itself finds is a [`RebuildRefusal`]. Every reason reaches the person through [`Said`].

use qymcad_doc::{
    AnyId, ComponentRec, ConnectorRec, ContourRec, EntityRec, Id, MateRec, NameClash, Node, RefFault, Refusal,
    RefusalPlace, SketchRec, SourceRec, Unplaced, raw_of,
};
use qymcad_kernel_port::ExchangeError;
use qymcad_mesh::{MeshRefusal, MeshSplitRefusal};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// A reason the rebuild gives itself.
#[derive(Clone, Debug, PartialEq)]
pub enum RebuildRefusal {
    /// The id of the node is too large to be packed into a kernel key with its slot.
    BodyKeyTooLarge {
        /// The node.
        node: Id<Node>,
    },
    /// A record the node reads is not in the document.
    InputGone {
        /// The record.
        input: AnyId,
    },
    /// The node reads a body of another part; a part builds only on its own bodies.
    InputOtherPart {
        /// The node that makes the body read.
        maker: Id<Node>,
    },
    /// A tool meets the body of its part, and the part has no body above the node.
    NoPartBody,
    /// A body the node reads was not built: its node failed before it ever built, or is past the bar.
    InputNotBuilt {
        /// The node that makes the body.
        maker: Id<Node>,
    },
    /// The body of a part another part repeats or mirrors was not built.
    PartHasNoBody {
        /// The part.
        part: Id<ComponentRec>,
    },
    /// A part a sketch projects an edge of stands nowhere in the assembly the sketch's part is placed in, so the edge
    /// cannot be carried into the sketch.
    PartNotPlaced {
        /// The part.
        part: Id<ComponentRec>,
        /// Why it stands nowhere.
        why: Unplaced,
    },
    /// A datum the node reads could not be placed.
    DatumNotPlaced {
        /// The datum.
        datum: AnyId,
    },
    /// A face read as a plane is not flat.
    FaceNotFlat,
    /// A face taken as a region of a profile does not lie on the plane of its other regions.
    FaceOffProfile,
    /// The regions of a sketch taken into a profile do not lie on the plane of its first regions.
    SketchOffProfile {
        /// The sketch off the plane.
        sketch: Id<SketchRec>,
    },
    /// A face taken as a region of a profile has an outline that closes into no region.
    FaceNoOutline,
    /// A feature a pattern repeats makes no body.
    NotRepeatable {
        /// The feature.
        feature: Id<Node>,
    },
    /// An edge read as a rim is not a circle.
    EdgeNotRound,
    /// A fillet by a chord holds radii at vertices: a chord keeps one width, a radius at a vertex is a law of the
    /// radius.
    ChordAtVertices,
    /// A fillet of two legs is also by a chord or a full round, holds radii at vertices, at points or of its own edges,
    /// or rounds a span of its edges: two legs are laid at one size each along every edge, whole.
    LegsWithLaw,
    /// A fillet whose edges have radii of their own is also by a chord or holds radii at vertices or points: a fillet
    /// keeps one law of its radius.
    EdgeRadiiMixed,
    /// The span of each edge of a fillet, or of an edge given its own, ends where it starts or before it.
    SpanBackwards,
    /// One edge of a partial fillet is given a span of its own twice.
    EdgeSpanTwice,
    /// One edge of a fillet is given a radius of its own twice.
    EdgeRadiusTwice,
    /// An edge of a chamfer named in two sets of edges given a size of their own.
    EdgeSizeTwice,
    /// An edge of a chamfer turned twice: two of its turns name one edge.
    EdgeTurnedTwice,
    /// An edge given a size of its own is not among the edges the blend takes.
    EdgeSetOffEdges,
    /// A point along an edge of a fillet stands on an edge the fillet does not round.
    PointOffEdges,
    /// Two points along one edge of a fillet stand at one share of it.
    PointsAtOneShare,
    /// A face read as an axis has none: a plane or a free surface, not a cylinder, a cone, a sphere or a torus.
    FaceNotRound,
    /// The two vertices an axis runs through stand in one place.
    AxisPointsMeet,
    /// A picked contour of a sketch encloses no region of its curves as they stand.
    ContourNotRegion {
        /// The contour.
        contour: Id<ContourRec>,
    },
    /// A contour used as a path or a section is lost: its sketch still holds it, but its curves, or its text, were
    /// deleted, turned into construction aids or changed so it no longer is what the feature asks
    /// ([`qymcad_doc::ContourUse::Lost`]).
    ContourLost {
        /// The contour.
        contour: Id<ContourRec>,
        /// Why it is lost.
        why: qymcad_doc::LostWhy,
    },
    /// The curves of a contour used as a path or a section do not run end to end.
    ContourNotChain {
        /// The contour.
        contour: Id<ContourRec>,
    },
    /// A curve of a sketch has a point missing or no size.
    CurveUnreadable {
        /// The curve.
        entity: Id<EntityRec>,
    },
    /// A hole at the lone points of a sketch, and the sketch has no lone point.
    NoLonePoints,
    /// A profile node takes no contour.
    NoContour,
    /// The plane of a sketch the node reads could not be placed.
    SketchNotPlaced {
        /// The sketch.
        sketch: Id<SketchRec>,
    },
    /// The solid of an import was asked without the kernel having read its file (a translation outside a rebuild).
    ImportShapeNotRead {
        /// The embedded file.
        source: Id<SourceRec>,
    },
    /// A topological reference did not resolve.
    Reference(RefFault),
    /// The embedded file of an import is not of an exact format the kernel reads.
    ImportFormat {
        /// The embedded file.
        source: Id<SourceRec>,
    },
    /// The embedded file of an import could not be read.
    ImportUnread(ExchangeError),
    /// The solid an import names is not in its file.
    SolidNotInFile {
        /// The place asked.
        solid: u32,
        /// How many solids the file holds.
        solids: usize,
    },
    /// The piece of a mesh file could not be read.
    MeshPieceUnread {
        /// The embedded file.
        source: Id<SourceRec>,
    },
    /// A mesh was not split by the plane of the node.
    MeshNotSplit(MeshSplitRefusal),
    /// An operation of exact shapes reads a body that is a bare mesh.
    MeshBody {
        /// The node that makes the mesh.
        maker: Id<Node>,
    },
    /// The copies of a mesh are asked united with it: two meshes are not made one body.
    MeshNotUnited,
    /// A mesh moved, turned, reflected or copied was not taken where it lands.
    MeshNotPlaced(MeshRefusal),
    /// A topological name the kernel gave clashes with another in the table.
    NameClash(NameClash),
    /// The copies of a pattern multiply past the limit.
    PatternTooLarge {
        /// How many were asked.
        asked: u64,
    },
    /// A wave of the rebuild built this node on another thread, and that thread failed; the bodies it held are built
    /// again by the next run.
    ParcelLost,
    /// A connector could not be placed on its anchor.
    AnchorNotPlaced {
        /// The connector.
        connector: Id<ConnectorRec>,
    },
    /// A mate of a kind the solver has no primitive for between the surfaces it names.
    MateNotSolvable {
        /// The mate.
        mate: Id<MateRec>,
    },
    /// A sketch stands on a face of another component without an external reference of its own component to that
    /// face: the dependency across components is held only by such a reference, and it was removed.
    ForeignFaceUnheld {
        /// The sketch.
        sketch: Id<SketchRec>,
    },
    /// An axis lies along an edge of another component without an external reference of its own component to that
    /// edge: the dependency across components is held only by such a reference, and it was removed.
    ForeignEdgeUnheld {
        /// The node of the axis.
        node: Id<Node>,
    },
    /// A node reads a face of another component (a profile, the face an extrusion runs up to) without an external
    /// reference of its own component to that face: the dependency across components is held only by such a reference.
    ForeignFaceReadUnheld {
        /// The node.
        node: Id<Node>,
    },
    /// A face of another component a node reads cannot be carried into its own part: the placement of one of the two
    /// components is not known.
    ForeignFaceReadUnplaced {
        /// The node.
        node: Id<Node>,
    },
    /// A boolean takes a body of another part as its tool without an external reference of its own component to that
    /// body: the dependency across components is held only by such a reference.
    ForeignBodyUnheld {
        /// The node.
        node: Id<Node>,
    },
    /// The body of another part a boolean takes cannot be carried into its own part: the placement of one of the two
    /// components is not known.
    ForeignBodyUnplaced {
        /// The node.
        node: Id<Node>,
    },
    /// A node builds from a sketch drawn in another component, and its component holds no external reference to that
    /// sketch: the reference was removed, so the sketch is read by nothing listed and breakable.
    ForeignSketchUnheld {
        /// The node.
        node: Id<Node>,
    },
    /// A node builds from a sketch drawn in another component, and the place of one of the two components is not
    /// known, or it reads sketches of two other components.
    ForeignSketchUnplaced {
        /// The node.
        node: Id<Node>,
    },
    /// An axis along an edge of another component cannot be carried into its own part: the placement of one of the
    /// two components is not known.
    ForeignEdgeUnplaced {
        /// The node of the axis.
        node: Id<Node>,
    },
}

/// A record id as an argument of a phrase.
fn id_arg(id: AnyId) -> Arg {
    Arg::count(raw_of(id))
}

impl Said for RebuildRefusal {
    #[expect(clippy::too_many_lines, reason = "one arm per refusal reads as the table of every refusal's words")]
    fn phrase(&self) -> Phrase {
        match self {
            RebuildRefusal::BodyKeyTooLarge { node } => {
                Phrase::new(key!("rebuild-body-key-too-large")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::InputGone { input } => Phrase::new(key!("rebuild-input-gone")).with("id", id_arg(*input)),
            RebuildRefusal::InputOtherPart { maker } => {
                Phrase::new(key!("rebuild-input-other-part")).with("node", id_arg(AnyId::Node(*maker)))
            }
            RebuildRefusal::NoPartBody => Phrase::new(key!("rebuild-no-part-body")),
            RebuildRefusal::InputNotBuilt { maker } => {
                Phrase::new(key!("rebuild-input-not-built")).with("node", id_arg(AnyId::Node(*maker)))
            }
            RebuildRefusal::PartHasNoBody { part } => {
                Phrase::new(key!("rebuild-part-has-no-body")).with("part", id_arg(AnyId::Component(*part)))
            }
            RebuildRefusal::DatumNotPlaced { datum } => {
                Phrase::new(key!("rebuild-datum-not-placed")).with("datum", id_arg(*datum))
            }
            RebuildRefusal::PartNotPlaced { part, why } => Phrase::new(key!("rebuild-part-not-placed"))
                .with("part", id_arg(AnyId::Component(*part)))
                .with("why", Arg::Phrase(Box::new(why.phrase()))),
            RebuildRefusal::FaceNotFlat => Phrase::new(key!("rebuild-face-not-flat")),
            RebuildRefusal::FaceOffProfile => Phrase::new(key!("rebuild-face-off-profile")),
            RebuildRefusal::SketchOffProfile { sketch } => {
                Phrase::new(key!("rebuild-sketch-off-profile")).with("sketch", id_arg(AnyId::Sketch(*sketch)))
            }
            RebuildRefusal::FaceNoOutline => Phrase::new(key!("rebuild-face-no-outline")),
            RebuildRefusal::NotRepeatable { feature } => {
                Phrase::new(key!("rebuild-not-repeatable")).with("node", id_arg(AnyId::Node(*feature)))
            }
            RebuildRefusal::EdgeNotRound => Phrase::new(key!("rebuild-edge-not-round")),
            RebuildRefusal::ChordAtVertices => Phrase::new(key!("rebuild-chord-at-vertices")),
            RebuildRefusal::LegsWithLaw => Phrase::new(key!("rebuild-legs-with-law")),
            RebuildRefusal::EdgeRadiiMixed => Phrase::new(key!("rebuild-edge-radii-mixed")),
            RebuildRefusal::SpanBackwards => Phrase::new(key!("rebuild-span-backwards")),
            RebuildRefusal::EdgeSpanTwice => Phrase::new(key!("rebuild-edge-span-twice")),
            RebuildRefusal::EdgeRadiusTwice => Phrase::new(key!("rebuild-edge-radius-twice")),
            RebuildRefusal::EdgeSizeTwice => Phrase::new(key!("rebuild-edge-size-twice")),
            RebuildRefusal::EdgeTurnedTwice => Phrase::new(key!("rebuild-edge-turned-twice")),
            RebuildRefusal::EdgeSetOffEdges => Phrase::new(key!("rebuild-edge-set-off-edges")),
            RebuildRefusal::PointOffEdges => Phrase::new(key!("rebuild-point-off-edges")),
            RebuildRefusal::PointsAtOneShare => Phrase::new(key!("rebuild-points-at-one-share")),
            RebuildRefusal::FaceNotRound => Phrase::new(key!("rebuild-face-not-round")),
            RebuildRefusal::AxisPointsMeet => Phrase::new(key!("rebuild-axis-points-meet")),
            RebuildRefusal::ContourNotRegion { contour } => {
                Phrase::new(key!("rebuild-contour-not-region")).with("contour", id_arg(AnyId::Contour(*contour)))
            }
            RebuildRefusal::ContourLost { contour: _, why } => why.phrase(),
            RebuildRefusal::ContourNotChain { contour } => {
                Phrase::new(key!("rebuild-contour-not-chain")).with("contour", id_arg(AnyId::Contour(*contour)))
            }
            RebuildRefusal::CurveUnreadable { entity } => {
                Phrase::new(key!("rebuild-curve-unreadable")).with("curve", id_arg(AnyId::Entity(*entity)))
            }
            RebuildRefusal::NoLonePoints => Phrase::new(key!("rebuild-no-lone-points")),
            RebuildRefusal::NoContour => Phrase::new(key!("rebuild-no-contour")),
            RebuildRefusal::SketchNotPlaced { sketch } => {
                Phrase::new(key!("rebuild-sketch-not-placed")).with("sketch", id_arg(AnyId::Sketch(*sketch)))
            }
            RebuildRefusal::ImportShapeNotRead { source } => {
                Phrase::new(key!("rebuild-import-not-read")).with("source", id_arg(AnyId::Source(*source)))
            }
            RebuildRefusal::Reference(fault) => fault.phrase(),
            RebuildRefusal::ImportFormat { source } => {
                Phrase::new(key!("rebuild-import-format")).with("source", id_arg(AnyId::Source(*source)))
            }
            RebuildRefusal::ImportUnread(error) => error.phrase(),
            RebuildRefusal::SolidNotInFile { solid, solids } => Phrase::new(key!("rebuild-solid-not-in-file"))
                .with("solid", Arg::count(*solid))
                .with("solids", Arg::count(*solids)),
            RebuildRefusal::MeshPieceUnread { source } => {
                Phrase::new(key!("rebuild-mesh-piece-unread")).with("source", id_arg(AnyId::Source(*source)))
            }
            RebuildRefusal::MeshNotSplit(why) => why.phrase(),
            RebuildRefusal::MeshBody { maker } => {
                Phrase::new(key!("rebuild-mesh-body")).with("node", id_arg(AnyId::Node(*maker)))
            }
            RebuildRefusal::MeshNotUnited => Phrase::new(key!("rebuild-mesh-not-united")),
            RebuildRefusal::MeshNotPlaced(why) => why.phrase(),
            RebuildRefusal::NameClash(clash) => clash.phrase(),
            RebuildRefusal::PatternTooLarge { asked } => {
                Phrase::new(key!("rebuild-pattern-too-large")).with("asked", Arg::count(*asked))
            }
            RebuildRefusal::ParcelLost => Phrase::new(key!("rebuild-parcel-lost")),
            RebuildRefusal::AnchorNotPlaced { connector } => {
                Phrase::new(key!("rebuild-anchor-not-placed")).with("connector", id_arg(AnyId::Connector(*connector)))
            }
            RebuildRefusal::MateNotSolvable { mate } => {
                Phrase::new(key!("rebuild-mate-not-solvable")).with("mate", id_arg(AnyId::Mate(*mate)))
            }
            RebuildRefusal::ForeignFaceUnheld { sketch } => {
                Phrase::new(key!("rebuild-foreign-face-unheld")).with("sketch", id_arg(AnyId::Sketch(*sketch)))
            }
            RebuildRefusal::ForeignEdgeUnheld { node } => {
                Phrase::new(key!("rebuild-foreign-edge-unheld")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignEdgeUnplaced { node } => {
                Phrase::new(key!("rebuild-foreign-edge-unplaced")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignFaceReadUnheld { node } => {
                Phrase::new(key!("rebuild-foreign-face-read-unheld")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignFaceReadUnplaced { node } => {
                Phrase::new(key!("rebuild-foreign-face-read-unplaced")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignBodyUnheld { node } => {
                Phrase::new(key!("rebuild-foreign-body-unheld")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignBodyUnplaced { node } => {
                Phrase::new(key!("rebuild-foreign-body-unplaced")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignSketchUnheld { node } => {
                Phrase::new(key!("rebuild-foreign-sketch-unheld")).with("node", id_arg(AnyId::Node(*node)))
            }
            RebuildRefusal::ForeignSketchUnplaced { node } => {
                Phrase::new(key!("rebuild-foreign-sketch-unplaced")).with("node", id_arg(AnyId::Node(*node)))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RebuildRefusal::Reference(fault) => fault.tone(),
            RebuildRefusal::ImportUnread(error) => error.tone(),
            RebuildRefusal::MeshNotSplit(why) => why.tone(),
            RebuildRefusal::MeshNotPlaced(why) => why.tone(),
            RebuildRefusal::NameClash(clash) => clash.tone(),
            RebuildRefusal::BodyKeyTooLarge { .. } | RebuildRefusal::ParcelLost => Tone::Error,
            RebuildRefusal::InputGone { .. }
            | RebuildRefusal::InputOtherPart { .. }
            | RebuildRefusal::NoPartBody
            | RebuildRefusal::InputNotBuilt { .. }
            | RebuildRefusal::PartHasNoBody { .. }
            | RebuildRefusal::DatumNotPlaced { .. }
            | RebuildRefusal::PartNotPlaced { .. }
            | RebuildRefusal::FaceNotFlat
            | RebuildRefusal::FaceOffProfile
            | RebuildRefusal::SketchOffProfile { .. }
            | RebuildRefusal::FaceNoOutline
            | RebuildRefusal::NotRepeatable { .. }
            | RebuildRefusal::EdgeNotRound
            | RebuildRefusal::ChordAtVertices
            | RebuildRefusal::LegsWithLaw
            | RebuildRefusal::EdgeRadiiMixed
            | RebuildRefusal::SpanBackwards
            | RebuildRefusal::EdgeSpanTwice
            | RebuildRefusal::EdgeRadiusTwice
            | RebuildRefusal::EdgeSizeTwice
            | RebuildRefusal::EdgeTurnedTwice
            | RebuildRefusal::EdgeSetOffEdges
            | RebuildRefusal::PointOffEdges
            | RebuildRefusal::PointsAtOneShare
            | RebuildRefusal::FaceNotRound
            | RebuildRefusal::AxisPointsMeet
            | RebuildRefusal::ContourNotRegion { .. }
            | RebuildRefusal::ContourLost { .. }
            | RebuildRefusal::ContourNotChain { .. }
            | RebuildRefusal::CurveUnreadable { .. }
            | RebuildRefusal::NoLonePoints
            | RebuildRefusal::NoContour
            | RebuildRefusal::SketchNotPlaced { .. }
            | RebuildRefusal::ImportShapeNotRead { .. }
            | RebuildRefusal::ImportFormat { .. }
            | RebuildRefusal::SolidNotInFile { .. }
            | RebuildRefusal::MeshPieceUnread { .. }
            | RebuildRefusal::MeshBody { .. }
            | RebuildRefusal::MeshNotUnited
            | RebuildRefusal::PatternTooLarge { .. }
            | RebuildRefusal::AnchorNotPlaced { .. }
            | RebuildRefusal::MateNotSolvable { .. }
            | RebuildRefusal::ForeignFaceUnheld { .. }
            | RebuildRefusal::ForeignEdgeUnheld { .. }
            | RebuildRefusal::ForeignFaceReadUnheld { .. }
            | RebuildRefusal::ForeignFaceReadUnplaced { .. }
            | RebuildRefusal::ForeignBodyUnheld { .. }
            | RebuildRefusal::ForeignBodyUnplaced { .. }
            | RebuildRefusal::ForeignSketchUnheld { .. }
            | RebuildRefusal::ForeignSketchUnplaced { .. }
            | RebuildRefusal::ForeignEdgeUnplaced { .. } => Tone::Refusal,
        }
    }
}

impl RebuildRefusal {
    /// The refusal of the program carrying this reason, placed at `at`.
    #[must_use]
    pub fn at(&self, at: RefusalPlace) -> Refusal {
        Refusal::told(self, at)
    }

    /// The refusal of the program carrying this reason, placed at the node.
    #[must_use]
    pub fn of_node(&self, node: Id<Node>) -> Refusal {
        self.at(RefusalPlace::Record(AnyId::Node(node)))
    }
}
