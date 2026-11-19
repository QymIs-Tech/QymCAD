//! The requests of the Sketch workbench: making and placing sketches, drawing, constraining, dimensioning, editing,
//! patterns, projections, and the edits of texts, notes and figures. Every position is in sketch units on the
//! sketch's plane; every value a person types is a [`ValueInput`].

/// What curves are mirrored about: the record of a mirror keeps it as it is asked.
pub use qymcad_doc::MirrorAbout;
/// Whether a projection follows its body: the record's own switch, asked as it is stored.
pub use qymcad_doc::ProjectionFollow;
use qymcad_doc::{
    BasePlane, ComponentRec, ConstraintKind, ConstraintRec, CurveRef, CurveSide, DimLabel, DimMode, DistanceAxis,
    EdgeEnd, EdgeSide, EntityRec, EntityUse, FontRef, GlyphLoop, Id, NoteRec, PatternRec, PlaneRec, ProjectionRec,
    SketchPointRec, SketchRec, TextRec, ValueInput,
};
use qymcad_math::{Point2, Vec2};
use qymcad_value::Ident;

use super::{Cascade, EdgeRef, FaceRef, Rebind, RenameRec};

mod draw;
mod laid;

pub use draw::*;
pub use laid::*;

/// A change of a sketch or of what is drawn in it.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchOp {
    /// A new sketch on a plane of the world, a datum plane or a face.
    Create(NewSketch),
    /// The plane a sketch lies on replaced.
    ReplaceSeat(ReplaceSeat),
    /// The origin of a sketch moved within its plane.
    SetOrigin(SketchOrigin),
    /// A sketch renamed.
    Rename(RenameRec<SketchRec>),
    /// A sketch deleted, alone or with what depends on it.
    DeleteSketch(DeleteSketch),
    /// A shape drawn.
    Draw(DrawShape),
    /// A constraint added; refused when it contradicts what holds already, and when it repeats it unless asked to be
    /// left out then ([`HeldTie`]).
    Constrain(AddConstraint),
    /// A dimension added.
    Dimension(AddDimension),
    /// A body edge projected into the sketch as construction and a dimension laid on the curve it gives, in one step.
    DimensionOnEdge(DimensionOnEdge),
    /// A dimension switched between driving and driven.
    SetDriven(SetDimMode),
    /// The label of a dimension moved.
    MoveLabel(MoveDimLabel),
    /// Curves switched between geometry and construction.
    SetConstruction(SetUse),
    /// Points, curves, constraints, texts and notes deleted.
    DeleteItems(DeleteItems),
    /// A curve trimmed back to its nearest crossings at a point.
    Trim(TrimAt),
    /// A curve extended to the next curve it meets.
    Extend(ExtendCurve),
    /// A curve broken at a point.
    Break(BreakAt),
    /// Two curves cut where they cross.
    CutAtCrossing(CrossingAt),
    /// Every curve a dragged path crosses trimmed.
    PowerTrim(TrimPath),
    /// Corners rounded or bevelled: all of the set, or none.
    Corner(CornerCut),
    /// The size of a corner rounding or bevel changed.
    SetCornerSize(CornerSize),
    /// Curves offset.
    Offset(OffsetItems),
    /// Curves mirrored.
    Mirror(MirrorItems),
    /// Curves moved, copied, turned or scaled.
    Transform(TransformItems),
    /// A pattern of curves made or changed.
    Pattern(SketchPattern),
    /// A pattern deleted: its copies go, its source stays.
    DeletePattern(PatternAt),
    /// Body edges or a face outline projected into a sketch.
    Project(ProjectInto),
    /// A projection released: its curves stay as plain geometry and stop following the body.
    ReleaseProjection(ProjectionAt),
    /// A projection removed with its curves.
    RemoveProjection(ProjectionAt),
    /// The edges the derived data gives the projections of a sketch that no curve of theirs holds yet, laid as their
    /// curves: a projection made where nothing was derived, a fixed one made empty, one of a face that has gained
    /// edges since. What the session runs once after the rebuild that found such edges.
    LayProjections(LayProjections),
    /// Points dragged: a gesture, applied again from its start on every update.
    DragPoints(DragPoints),
    /// Points placed where typed, the sketch solved with them held: the centre and the ends of an arc from its box.
    PlacePoints(PlacePoints),
    /// The content of a text changed.
    SetText(SetText),
    /// The content of a note changed.
    SetNote(SetNote),
    /// The size of a figure changed.
    SetFigure(SetFigure),
    /// The plane of a sketch found by place at the rebuild, accepted.
    AcceptFoundByPlace(AcceptSketchFound),
    /// A point made where a dimension or a constraint needs one the sketch does not hold: the middle of a line or of
    /// an arc, a quadrant of a circle or of an arc, held there by the constraints that keep it there.
    ReferencePoint(ReferencePoint),
    /// A dimension laid switched between holding a radius and a diameter, or a gap between taking the near and the
    /// far edge of its circles, the geometry staying as it stands.
    SwitchDimension(SwitchDimension),
    /// A note moved.
    MoveNote(MoveNote),
    /// The tangent of a node of a spline set by its handle, or given back to the automatic one.
    SetNodeTangent(NodeTangent),
    /// The points of curves standing close together made one.
    Stitch(Stitch),
    /// A sketch moved into another component.
    MoveToComponent(MoveSketch),
}

/// Where a new sketch lies.
#[derive(Clone, Debug, PartialEq)]
pub enum SketchSeat {
    /// A base plane of the world.
    World(BasePlane),
    /// A datum plane.
    Datum(Id<PlaneRec>),
    /// A planar face of a body of the part the sketch belongs to.
    Face(FaceRef),
    /// A planar face of another component: designed in context, through an external reference.
    ForeignFace(FaceRef),
}

/// A new sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct NewSketch {
    /// Where it lies.
    pub seat: SketchSeat,
    /// The part (or assembly, for a skeleton sketch) it belongs to.
    pub part: Id<ComponentRec>,
    /// Where its origin stands in the plane.
    pub origin: Point2,
}

/// The plane of a sketch replaced.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceSeat {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Where it lies now.
    pub seat: SketchSeat,
}

/// The origin of a sketch moved within its plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchOrigin {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Where the origin stands, along the plane's axes.
    pub at: Point2,
}

/// A sketch deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Whether what depends on it goes too.
    pub dependents: Cascade,
}

/// A constraint added.
#[derive(Clone, Debug, PartialEq)]
pub struct AddConstraint {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What it ties.
    pub kind: ConstraintKind,
    /// What it does when the sketch holds what it ties already.
    pub if_held: HeldTie,
}

/// What a constraint asked does when the others hold what it ties already: when its row adds nothing to the rank of
/// the rows of the sketch at the solution, not only when it repeats a constraint record for record. One that argues
/// with the others is refused either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldTie {
    /// It is refused: the person asked for this one constraint.
    Refused,
    /// It is left out and nothing is written: a step of several constraints laid at once, where one the others hold
    /// already must not refuse the rest.
    LeftOut,
}

/// A dimension added.
#[derive(Clone, Debug, PartialEq)]
pub struct AddDimension {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What it measures (one of the eight dimension kinds).
    pub kind: ConstraintKind,
    /// Its value.
    pub value: ValueInput,
    /// Driving or driven.
    pub mode: DimMode,
    /// Where its label stands.
    pub label: DimLabel,
    /// The name formulas read it by, when one is given at once.
    pub name: Option<Ident>,
    /// What a driving one does when the sketch holds what it measures already.
    pub if_held: HeldSize,
}

/// What a driving dimension asked does when the others hold what it measures already: its row adds nothing to the
/// rank of the rows of the sketch at the solution, not only when it repeats a dimension of the same points. One that
/// argues with the others is laid driving either way and the sketch shows the conflict ([`DimStanding::Argues`]):
/// laid as a reference it would measure geometry averaged between them and hide the conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeldSize {
    /// It is refused.
    Refused,
    /// It is laid as a reference (driven) that shows what it measures: what the dimension tool lays, so a dimension
    /// on a size the sketch holds already is kept and agrees with it.
    Reference,
}

/// What a new dimension stands as against the sketch it is laid in, by the rank of the rows of the sketch with it at
/// the solution: what a dimension tool says before Apply ([`crate::dimension_standing`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DimStanding {
    /// It is laid as a reference: asked so, or the others hold what it measures and it asks to be laid as one.
    Reference,
    /// It drives what it measures.
    Driving,
    /// It drives and argues with the others: they cannot all hold, and the sketch shows the conflict.
    Argues,
}

/// A dimension on a body edge, or between two: the edge is projected into the sketch, its curve laid as construction
/// that follows the body (a second edge measured from as well, [`EdgeMeasure::FromEdge`]), and the dimension laid on
/// that curve, all in one step and one undo. A dimension from an edge of the face the
/// sketch sits on so holds what it measures to the body. The dimension's own request ([`AddDimension`]) names the
/// curves it measures by their points, which a curve not laid yet does not have; this one names the edge and what is
/// measured of the curve it lays ([`EdgeMeasure`]), the way a joint names a connector made with it.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionOnEdge {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The edge, one edge of a body: it lays one curve in the sketch's plane.
    pub edge: EdgeRef,
    /// What is measured of the curve the edge lays.
    pub measure: EdgeMeasure,
    /// Its value.
    pub value: ValueInput,
    /// Driving or driven: a driving size of a curve that follows its body holds nothing of its own.
    pub mode: DimMode,
    /// What becomes of a driving one the sketch holds already by the rank of its rows (a size of the curve the body
    /// holds, a distance between two edges that both follow their body): refused, or laid as a reference showing what
    /// it measures, as the dimension tool lays one ([`AddDimension::if_held`]).
    pub if_held: HeldSize,
    /// Where its label stands.
    pub label: DimLabel,
    /// The name formulas read it by, when one is given at once.
    pub name: Option<Ident>,
}

/// What a dimension on a body edge measures of the curve the edge lays, the kind of dimension each curve gives as the
/// dimension tool gives it for a curve of the sketch picked alone or with a second pick.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeMeasure {
    /// Its size: the length of a line measured as `axis` says, the diameter of a circle, the radius of an arc, the
    /// major half axis of an ellipse; a spline has no size and is refused.
    Size(DistanceAxis),
    /// The length of the arc it lays; any other curve is refused.
    ArcLength,
    /// The distance from a point or a curve of the sketch (an axis of the sheet among them, by its frame points) to
    /// it: from a point to a line square to it; between two straights from the end of the edge's line farther from the
    /// other straight, square to that straight, so a line on an axis never measures a degenerate zero; the least
    /// distance otherwise.
    From(CurveRef),
    /// The distance from a second body edge, one edge of a body that lays one curve too, projected into the sketch in
    /// the same step as construction that follows its body: measured between the two curves as [`EdgeMeasure::From`]
    /// measures from a curve of the sketch. The same edge twice measures nothing and is refused. Boxed: a reference
    /// to an edge is many times the size of the other measures.
    FromEdge(Box<EdgeRef>),
    /// The gap between the round curve it lays and a centre or the edge of another circle; any other curve is refused.
    Gap(EdgeGap),
}

/// The gap between the round curve an edge lays and another end ([`EdgeMeasure::Gap`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeGap {
    /// Where on the round curve the edge lays the gap is taken.
    pub own: EdgeSide,
    /// The other end, a point of the sketch or the edge of a circle of it.
    pub other: EdgeEnd,
}

/// A dimension switched between driving and driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetDimMode {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The dimension.
    pub constraint: Id<ConstraintRec>,
    /// Its mode now.
    pub mode: DimMode,
}

/// The label of a dimension moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveDimLabel {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The dimension.
    pub constraint: Id<ConstraintRec>,
    /// Where its label stands now.
    pub label: DimLabel,
}

/// Curves switched between geometry and construction.
#[derive(Clone, Debug, PartialEq)]
pub struct SetUse {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: Vec<Id<EntityRec>>,
    /// What they are now.
    pub usage: EntityUse,
}

/// Items of one sketch, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SketchItems {
    /// Points.
    pub points: Vec<Id<SketchPointRec>>,
    /// Curves.
    pub entities: Vec<Id<EntityRec>>,
    /// Constraints and dimensions.
    pub constraints: Vec<Id<ConstraintRec>>,
    /// Texts.
    pub texts: Vec<Id<TextRec>>,
    /// Notes.
    pub notes: Vec<Id<NoteRec>>,
}

/// Items of a sketch deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteItems {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The items.
    pub items: SketchItems,
}

/// A curve trimmed at a point: the piece between its nearest crossings around the point goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrimAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curve.
    pub entity: Id<EntityRec>,
    /// Where on it.
    pub near: Point2,
}

/// Which ends of a curve an extension moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtendEnds {
    /// The end nearer the point the request names.
    Nearer,
    /// Both ends, each to the next curve its way on meets; an end that meets nothing or is joined to another curve
    /// stays, as long as the other one goes.
    Both,
}

/// What an extension runs on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExtendTill {
    /// The next curve its way on meets.
    Next,
    /// This curve of the sketch, whatever its way on meets first: the curve the person points at. An end whose way
    /// on never meets it runs on to the next curve it meets, as the released Extend took it.
    Curve(Id<EntityRec>),
}

/// A curve extended from its end nearest a point, or from both ends, to the next curve each meets or to a chosen one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExtendCurve {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curve.
    pub entity: Id<EntityRec>,
    /// Near the end to extend.
    pub near: Point2,
    /// Which ends.
    pub ends: ExtendEnds,
    /// What it runs on to.
    pub till: ExtendTill,
}

/// A curve broken in two at a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreakAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curve.
    pub entity: Id<EntityRec>,
    /// Where.
    pub at: Point2,
}

/// Two curves cut at their crossing nearest a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossingAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The first curve.
    pub first: Id<EntityRec>,
    /// The second curve.
    pub second: Id<EntityRec>,
    /// Near the crossing.
    pub near: Point2,
}

/// Every curve a dragged path crosses trimmed at the crossing.
#[derive(Clone, Debug, PartialEq)]
pub struct TrimPath {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The path, in order.
    pub path: Vec<Point2>,
}

/// Which corners a rounding or bevel takes.
#[derive(Clone, Debug, PartialEq)]
pub enum CornerSet {
    /// The corner at this point.
    Vertex(Id<SketchPointRec>),
    /// The corner between these two curves nearest a point.
    Pair {
        /// The first curve.
        first: Id<EntityRec>,
        /// The second curve.
        second: Id<EntityRec>,
        /// Near the corner.
        near: Point2,
    },
    /// These corners: all of them, or none - the corners at `points`, then the corners of `crossings`, each of two
    /// curves cut where they cross, in the quarter its `near` stands in.
    Set {
        /// The points of the corners.
        points: Vec<Id<SketchPointRec>>,
        /// The crossings whose corners join the set.
        crossings: Vec<CornerCrossing>,
    },
    /// The corners these curves make, paired in the order they were picked ([`crate::corner_pairs`]): all of them,
    /// or none. A pair that joins along one straight is no corner and is passed over; the request is refused only
    /// when no pair is left.
    Curves(Vec<Id<EntityRec>>),
    /// Every corner of the sketch's geometry.
    All,
}

/// The corner of two curves where they cross, in the quarter `near` stands in: a corner of a set
/// ([`CornerSet::Set`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CornerCrossing {
    /// The first curve.
    pub first: Id<EntityRec>,
    /// The second curve.
    pub second: Id<EntityRec>,
    /// Near the corner.
    pub near: Point2,
}

/// What a corner gets, and the size it keeps as a dimension: a rounding keeps its radius, its chord or the length of
/// its arc as it was given, so a change of the dimension moves the rounding by that size; a bevel keeps its cut with
/// its legs held equal, its two legs, or its first leg and its angle.
#[derive(Clone, Debug, PartialEq)]
pub enum CornerTool {
    /// A rounding of this radius.
    Fillet {
        /// The radius.
        radius: ValueInput,
    },
    /// A rounding whose chord, the straight distance between the two points where it touches the curves, is this
    /// long: its radius is the chord over twice the sine of half the turn of the corner (on a square corner a chord
    /// of 5 is a radius of 3.54).
    FilletChord {
        /// The chord.
        chord: ValueInput,
    },
    /// A rounding whose arc is this long: its radius is the length over the turn of the corner (on a square corner an
    /// arc of 5 is a radius of 3.18).
    FilletArc {
        /// The length of the arc.
        length: ValueInput,
    },
    /// A bevel whose cut, the bevel line between its two ends, is this long, its two legs from the sharp corner held
    /// equal: on a square corner a cut of 3 is a leg of 2.12.
    ChamferEqual {
        /// The length of the cut.
        cut: ValueInput,
    },
    /// A bevel of these legs.
    Chamfer {
        /// The leg along the first curve.
        first: ValueInput,
        /// The leg along the second curve.
        second: ValueInput,
    },
    /// A bevel by its leg along the first curve and its angle from the first curve's way back to the corner,
    /// 0 < angle < 180 deg.
    ChamferAngle {
        /// The leg along the first curve.
        leg: ValueInput,
        /// The angle, in degrees.
        angle: ValueInput,
    },
}

/// Corners rounded or bevelled.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerCut {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Which corners.
    pub corners: CornerSet,
    /// What they get.
    pub tool: CornerTool,
}

/// The size of a rounding or bevel changed.
#[derive(Clone, Debug, PartialEq)]
pub struct CornerSize {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The arc of the rounding, or the line of the bevel.
    pub corner: Id<EntityRec>,
    /// Its size now.
    pub tool: CornerTool,
}

/// Whether an offset stays tied to its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OffsetTie {
    /// The copies follow the source at the distance its dimension holds.
    Tied,
    /// The copies are plain curves.
    Free,
}

/// Curves offset.
#[derive(Clone, Debug, PartialEq)]
pub struct OffsetItems {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: Vec<Id<EntityRec>>,
    /// How far; a negative distance lays the copies on the side across from `side`
    /// ([`crate::SketchSize::OffsetDistance`]).
    pub distance: ValueInput,
    /// Which side.
    pub side: CurveSide,
    /// Whether the copies stay tied.
    pub tie: OffsetTie,
}

/// Curves and points standing alone mirrored.
#[derive(Clone, Debug, PartialEq)]
pub struct MirrorItems {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: Vec<Id<EntityRec>>,
    /// The points standing alone (no curve ends or turns about them): each copied to its image, a free point, as the
    /// released `dup_entities` copied a point named among the shapes.
    pub points: Vec<Id<SketchPointRec>>,
    /// About what.
    pub about: MirrorAbout,
    /// The mirror reopened, whose copies are laid anew; `None` for a mirror being made.
    pub mirror: Option<Id<PatternRec>>,
}

/// How curves are moved.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemTransform {
    /// Moved by a shift.
    Move {
        /// The shift.
        by: Vec2,
    },
    /// Copied with a shift.
    Copy {
        /// The shift.
        by: Vec2,
    },
    /// Turned about a point.
    Rotate {
        /// The point.
        about: Point2,
        /// The turn in degrees, counter-clockwise, as typed: a formula is read against the values of the document
        /// when the request runs; up to ten whole turns either way, no turn refused
        /// ([`crate::SketchSize::RotateTurn`]).
        by: ValueInput,
    },
    /// Scaled from a point.
    Scale {
        /// The point.
        about: Point2,
        /// The factor.
        factor: f64,
    },
}

/// Curves and texts moved, copied, turned or scaled.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformItems {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: Vec<Id<EntityRec>>,
    /// The texts: moved, copied and turned with the curves (their place, and their turn by a rotation); a scale
    /// leaves them as they are.
    pub texts: Vec<Id<TextRec>>,
    /// The points standing alone (no curve ends or turns about them): moved, turned and scaled where the map takes
    /// them, a copy laying a free point at the image, as [`MirrorItems::points`] does.
    pub points: Vec<Id<SketchPointRec>>,
    /// How.
    pub how: ItemTransform,
}

/// One direction of a linear pattern of curves.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternRowBy {
    /// How many, the source counted.
    pub count: ValueInput,
    /// The step along the sketch's X axis.
    pub step_x: ValueInput,
    /// The step along the sketch's Y axis.
    pub step_y: ValueInput,
}

/// A row of curves, or a grid of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearLayout {
    /// The first direction.
    pub first: PatternRowBy,
    /// The second direction, for a grid.
    pub second: Option<PatternRowBy>,
}

/// The layout of a pattern of curves.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternLayout {
    /// In a row, or a grid of rows. Boxed: two rows of values are many times the size of a circular layout.
    Linear(Box<LinearLayout>),
    /// Turned about a centre.
    Circular {
        /// The centre.
        centre: Point2,
        /// How many, the source counted.
        count: ValueInput,
        /// The angle the copies spread over.
        total_angle: ValueInput,
    },
}

/// A pattern of curves and points standing alone made, or changed when `pattern` names one.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchPattern {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The pattern changed; `None` makes a new one.
    pub pattern: Option<Id<PatternRec>>,
    /// The curves copied.
    pub source: Vec<Id<EntityRec>>,
    /// The points standing alone copied, a free point laid at the image of each, as [`MirrorItems::points`] does.
    pub points: Vec<Id<SketchPointRec>>,
    /// The layout.
    pub layout: PatternLayout,
}

/// A pattern of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The pattern.
    pub pattern: Id<PatternRec>,
}

/// What a projection takes from a body.
#[derive(Clone, Debug, PartialEq)]
pub enum ProjSource {
    /// Edges.
    Edges(Vec<EdgeRef>),
    /// The whole outline of a face.
    FaceOutline(FaceRef),
}

/// Body geometry projected into a sketch.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectInto {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What is projected.
    pub source: ProjSource,
    /// Whether it follows the body.
    pub follow: ProjectionFollow,
    /// What its curves are: geometry that bounds contours, or construction that holds what is drawn on it and makes
    /// no contour (a body edge taken in under a point drawn on it).
    pub usage: EntityUse,
}

/// A projection of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectionAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The projection.
    pub projection: Id<ProjectionRec>,
}

/// The projections of a sketch given the curves of the edges no curve of theirs holds yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayProjections {
    /// The sketch.
    pub sketch: Id<SketchRec>,
}

/// Points dragged. The first point goes to `to`; the others keep their places relative to it.
#[derive(Clone, Debug, PartialEq)]
pub struct DragPoints {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points held.
    pub grip: Vec<Id<SketchPointRec>>,
    /// Where the first point goes.
    pub to: Point2,
}

/// POINTS PLACED WHERE TYPED: each point goes to its place, and the sketch is solved with them held there, so its ties
/// follow; no dimension is laid, so what is placed stays free to move.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacePoints {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points and their places.
    pub places: Vec<PointPlace>,
}

/// A point of a sketch and the place it goes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointPlace {
    /// The point.
    pub point: Id<SketchPointRec>,
    /// Where it goes.
    pub to: Point2,
}

/// The content of a text changed, its outlines traced again by the tool.
#[derive(Clone, Debug, PartialEq)]
pub struct SetText {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The text.
    pub text: Id<TextRec>,
    /// What it says now.
    pub content: String,
    /// Its outlines for a height of 1 mm.
    pub outlines: Vec<GlyphLoop>,
    /// The font they were traced from.
    pub font: Option<FontRef>,
    /// Its height of an em now, when the person changed it with the words; `None` keeps the height it has.
    pub height: Option<ValueInput>,
}

/// The content of a note changed.
#[derive(Clone, Debug, PartialEq)]
pub struct SetNote {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The note.
    pub note: Id<NoteRec>,
    /// What it says now.
    pub content: String,
}

/// The references of a sketch found by place at the rebuild, accepted.
#[derive(Clone, Debug, PartialEq)]
pub struct AcceptSketchFound {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The names it held and the names found in their place.
    pub rebinds: Vec<Rebind>,
}
