//! Where every range of a typed value is declared, and the routing of each [`ValueKey`] to the owner that declares it.
//!
//! A number a person types is judged against one [`ValueSpec`], declared once beside the field that holds it: by the
//! field table of the node's kind ([`FieldTable`]), by the kind of a sketch dimension, by the motion of a joint slot,
//! by the meaning of a relation's ratio, by the item of a sketch or a pattern. [`Specs`] routes a key to the owner in
//! the document asked about and answers its spec, so the field on every keystroke, Apply, the evaluation of each
//! revision and the file reader judge a number by the same spec.
//!
//! The limits kept from the measured behaviour: a sketch length up to [`Limits::MAX_SKETCH_LENGTH`] and above zero; the
//! opening between two lines above 0 and below 180 deg (0.01 and 179.99, the ends the fields took), an angle by three
//! points below a whole turn; a polygon of 3 to 64 sides; a pattern of at most [`Limits::MAX_PATTERN_INSTANCES`]
//! instances, as a document holds it (a count typed into a field of a tool stops at [`Limits::MAX_PATTERN_ALONG`]).

use qymcad_doc::{
    ArrayDirection, Axis3, CompPatternField, ConnectorField, DatumNumber, DatumValue, DimensionKind, DocView,
    FeatureCode, FeatureField, FeatureKind, JointKind, JointSlot, PatternField, RatioMeaning, RelationKind,
    RelationMotion, SketchItemKind, SlotRole, SpecSource, ValueKey,
};
use qymcad_phrase::{Key, key};
use qymcad_solver::assembly::{AxisIndex, JointKind as SolverJoint, SlotFrame, SlotIndex, SlotMotion};

use crate::{JointEnd, PlacementField};
use qymcad_value::{Limits, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// One typed number of a node's kind: which field, what it takes, and the catalogue key of its caption.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldDecl {
    /// The field.
    pub field: FeatureField,
    /// What it takes.
    pub spec: ValueSpec,
    /// The caption of the field.
    pub label: Key,
}

/// The typed numbers of a node's kind, with their specs: the one place a range of a feature field is written.
/// Implemented by every kind; a kind whose fields depend on its choices (a counterbored hole has a second diameter)
/// lists the fields it holds as it stands.
pub trait FieldTable {
    /// Every typed number the kind holds as it stands.
    fn fields(&self) -> Vec<FieldDecl>;

    /// The declaration of one field, if the kind holds it.
    fn decl(&self, field: FeatureField) -> Option<FieldDecl> {
        self.fields().into_iter().find(|d| d.field == field)
    }
}

impl FieldTable for FeatureKind {
    fn fields(&self) -> Vec<FieldDecl> {
        crate::feature::fields_of(self)
    }
}

/// The two ends of a range as declared.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    /// The lowest value taken.
    min: f64,
    /// The highest value taken.
    max: f64,
}

impl Bounds {
    /// Every number: the range of a field with no bound of its own.
    const ANY: Bounds = Bounds { min: f64::NEG_INFINITY, max: f64::INFINITY };
}

/// The opening between two lines, kept clear of 0 and 180 deg where the two lines would be one.
const OPENING: Bounds = Bounds { min: 0.01, max: 179.99 };
/// The angle at a vertex by three points: past 180 deg, short of a whole turn.
const THREE_POINT_ANGLE: Bounds = Bounds { min: 0.01, max: 359.99 };
/// The sides of a regular polygon.
const POLYGON_SIDES: Bounds = Bounds { min: 3.0, max: 64.0 };
/// The least width or height of an ellipse.
const ELLIPSE_LEAST: f64 = 0.02;

/// The least size of a shape in its box, mm: the released box of a rectangle, a slot, a polygon and a round took from
/// 0.01, a zero said past the limits.
const SHAPE_LEAST: f64 = 0.01;
/// One whole turn each way, in degrees.
const TURN_EACH_WAY: Bounds = Bounds { min: -360.0, max: 360.0 };

/// A declared range as a [`Range`]. Every range of this module is declared with `min <= max`; a declaration that
/// were not would widen to every number rather than refuse every number, and the table test of the crate walks every
/// declaration to keep that from happening unseen.
fn range(bounds: Bounds) -> Range {
    let mut asked = bounds;
    loop {
        if let Some(range) = Range::new(asked.min..=asked.max) {
            return range;
        }
        // The second pass asks for every number, which is always a range, so the loop ends there.
        asked = Bounds::ANY;
    }
}

/// A real spec.
fn real(quantity: Quantity, bounds: Bounds, zero: ZeroRule) -> ValueSpec {
    ValueSpec { quantity, range: range(bounds), number: NumberKind::Real, zero }
}

/// A whole-number spec of counts, zero refused.
fn count(bounds: Bounds) -> ValueSpec {
    ValueSpec { quantity: Quantity::Count, range: range(bounds), number: NumberKind::Whole, zero: ZeroRule::Refused }
}

/// A spec of `quantity` taking every finite number.
fn any(quantity: Quantity) -> ValueSpec {
    real(quantity, Bounds::ANY, ZeroRule::Takes)
}

/// The instances of a pattern, the source counted.
fn instances() -> ValueSpec {
    count(Bounds { min: 1.0, max: f64::from(Limits::MAX_PATTERN_INSTANCES) })
}

/// A length of a sketch: above zero, up to the longest a sketch takes.
fn sketch_length() -> ValueSpec {
    real(Quantity::Length, Bounds { min: 0.0, max: Limits::MAX_SKETCH_LENGTH.mm }, ZeroRule::Refused)
}

/// The spec of a global parameter: any finite number, of no unit.
#[must_use]
pub fn param_spec() -> ValueSpec {
    any(Quantity::Plain)
}

/// The spec of a feature field before a kind narrows it: its quantity, any finite number (a count any number of
/// instances the program takes). What a field of a node is judged by when its kind's table does not declare it.
#[must_use]
pub fn field_spec(field: FeatureField) -> ValueSpec {
    match field {
        FeatureField::Distance
        | FeatureField::SecondDistance
        | FeatureField::Radius
        | FeatureField::SecondRadius
        | FeatureField::Height
        | FeatureField::Width
        | FeatureField::Depth
        | FeatureField::Thickness
        | FeatureField::ChamferDistance
        | FeatureField::FilletSecond
        | FeatureField::Diameter
        | FeatureField::SecondDiameter
        | FeatureField::HoleDepth
        | FeatureField::SecondDepth
        | FeatureField::ShiftU
        | FeatureField::ShiftV
        | FeatureField::Length
        | FeatureField::LeadIn
        | FeatureField::LeadOut
        | FeatureField::Pitch
        | FeatureField::OuterDiameter
        | FeatureField::Step(_)
        | FeatureField::StepAlong(_)
        | FeatureField::Move(_)
        | FeatureField::VertexRadius(_)
        | FeatureField::OwnRadius(_)
        | FeatureField::PointRadius(_)
        | FeatureField::OwnChamferDistance(_)
        | FeatureField::Simplify
        | FeatureField::SplitOffset
        | FeatureField::OffsetDistance
        | FeatureField::StitchTolerance
        | FeatureField::Nominal
        | FeatureField::Fit
        | FeatureField::CrestRadius
        | FeatureField::RootRadius
        | FeatureField::ThreadDepth
        | FeatureField::FlightThickness
        | FeatureField::EdgeRadius => any(Quantity::Length),
        FeatureField::Angle
        | FeatureField::Turn(_)
        | FeatureField::SharpAngle
        | FeatureField::ProfileAngle
        | FeatureField::ChordTilt => any(Quantity::Angle),
        FeatureField::ChamferSecond | FeatureField::OwnChamferSecond(_) => any(Quantity::Plain),
        FeatureField::Rho | FeatureField::TangencyWeight => any(Quantity::Ratio),
        // a share along an edge: typed in per cent where `%` is written (`50 %` is 0.5)
        FeatureField::PointShare(_)
        | FeatureField::PartStart
        | FeatureField::PartEnd
        | FeatureField::OwnPartStart(_)
        | FeatureField::OwnPartEnd(_) => any(Quantity::Share),
        FeatureField::RecogniseTolerance | FeatureField::Scale => any(Quantity::Scale),
        FeatureField::Sides | FeatureField::Count(_) => instances(),
        FeatureField::Starts => count(Bounds { min: 1.0, max: f64::from(Limits::MAX_HELIX_STARTS) }),
    }
}

/// The spec a field of a kind of node takes whatever the kind's choices, without a node: what a tool judges a number
/// typed for a node it has not made yet by (the factor of an import before its nodes exist), and the same spec the
/// kind's field table answers for a node. `None` when the kind holds no such field, or when its choices decide the
/// spec (a primitive's radius by its shape, a chamfer's second number a leg or an angle).
#[must_use]
pub fn kind_field_spec(code: FeatureCode, field: FeatureField) -> Option<ValueSpec> {
    crate::feature::kind_spec(code, field)
}

/// Whether a node of the kind `code` holds the number `field` under some choice of its own: what tells a field the
/// kind never has from one whose spec its choices decide, for both of which [`kind_field_spec`] answers `None`. A
/// tool declaring a field of a kind is checked by it when its workbench registers.
#[must_use]
pub fn kind_holds(code: FeatureCode, field: FeatureField) -> bool {
    crate::feature::kind_holds(code, field)
}

/// The spec of a sketch dimension of this kind: the opening between two lines, the angle at a vertex, or a length.
/// Keyed by the kind alone, so a dimension not made yet is judged without ids for its points.
#[must_use]
pub fn dimension_spec(kind: DimensionKind) -> ValueSpec {
    match kind {
        DimensionKind::AngleLines => real(Quantity::Angle, OPENING, ZeroRule::Refused),
        DimensionKind::Angle => real(Quantity::Angle, THREE_POINT_ANGLE, ZeroRule::Refused),
        DimensionKind::Distance
        | DimensionKind::Diameter
        | DimensionKind::DistancePL
        | DimensionKind::EdgeDistance
        | DimensionKind::CurveDistance
        | DimensionKind::ArcLength => sketch_length(),
    }
}

/// The spec of a number of a datum.
#[must_use]
pub fn datum_spec(field: DatumNumber) -> ValueSpec {
    match field {
        DatumNumber::Offset | DatumNumber::ShiftX | DatumNumber::ShiftY | DatumNumber::At(_) => any(Quantity::Length),
        DatumNumber::TiltX | DatumNumber::TiltY | DatumNumber::Turn => any(Quantity::Angle),
        DatumNumber::Direction(_) => any(Quantity::Plain),
    }
}

/// What a slot of a joint of this kind moves: a turn or a travel, or `None` for a slot the kind does not move. THE
/// table of which slots a kind moves, read from the solver's one slot table: the spec of a slot ([`joint_spec`]), the
/// check of a relation's freedoms, and a tool showing the drives of a joint all read it here.
#[must_use]
pub fn slot_motion(kind: JointKind, slot: JointSlot) -> Option<RelationMotion> {
    // the axis a slider slides along changes what a slot moves along, never whether it turns or travels
    slot_axis(kind, qymcad_doc::slide_default(), slot).map(|axis| axis.motion)
}

/// How many freedoms a joint of this kind leaves between its two parts: none for a rigid joint, one for a revolute or
/// a slider, two for a cylindrical joint or a pin in a slot, three for a planar or a ball joint, four for parallel
/// axes. The definition of the kind, read from the solver's one table, so the count a joint shows is the count its
/// solve keeps.
#[must_use]
pub fn joint_freedom(kind: JointKind) -> u8 {
    solver_kind_any(kind).free_dof()
}

/// Along or about which axis a slot of a joint of this kind moves, and of which end's connector frame. `None` for a
/// slot the kind does not move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotAxis {
    /// The axis of the connector frame: Z the main axis (the turn of a hinge, the travel of a slider), X the secondary
    /// (the travel of a pin in its slot), Y the third.
    pub axis: Axis3,
    /// A turn about it or a travel along it.
    pub motion: RelationMotion,
    /// Whose connector frame: the first end's as the joint's side lays it, the second end's for the travel of a pin in
    /// its slot.
    pub of: JointEnd,
}

/// THE AXIS OF A SLOT of a joint of this kind ([`SlotAxis`]), a slider sliding along `slide`, read from the solver's
/// one slot table and its one rule of which anchor a slot is measured in: what a handle of a drive is laid along and a
/// sweep of the slot runs along. `None` for a slot the kind does not move.
#[must_use]
pub fn slot_axis(kind: JointKind, slide: Axis3, slot: JointSlot) -> Option<SlotAxis> {
    let index = slot_index(slot);
    let solver = solver_kind(kind, slide);
    let found = solver.slot(index)?;
    let axis = frame_axis(found.axis);
    let motion = match found.motion {
        SlotMotion::Turn => RelationMotion::Turn,
        SlotMotion::Travel => RelationMotion::Travel,
    };
    let of = match solver.slot_frame(index) {
        SlotFrame::First => JointEnd::First,
        SlotFrame::Second => JointEnd::Second,
    };
    Some(SlotAxis { axis, motion, of })
}

/// Whether `slot` is a freedom of a joint of `kind`: what a relation ties, a hand drags, a play runs and a limit
/// bounds. A rigid joint has none - its turn and gap are settings - and a slider has its travel alone. Read from the
/// solver's one table.
#[must_use]
pub fn slot_frees(kind: JointKind, slot: JointSlot) -> bool {
    solver_kind_any(kind).frees(slot_index(slot))
}

/// Whether `slot` of a joint of `kind` holds a value - a drive a person types and the solve takes: every freedom, and
/// the turn and the gap of a rigid joint, settings a fastened part is turned and moved by. A slot that holds none
/// keeps no drive and no limits.
#[must_use]
pub fn slot_holds(kind: JointKind, slot: JointSlot) -> bool {
    slot_frees(kind, slot) || (kind == JointKind::Rigid && slot_motion(kind, slot).is_some())
}

/// Whether `slot` of a joint of `kind` takes a value of `role`: a drive where it holds a value ([`slot_holds`]), a
/// limit on a freedom ([`slot_frees`]). A value of a role it takes none of is no value of the joint: the value door
/// refuses it and the rebuild hands the solver none.
#[must_use]
pub fn slot_takes(kind: JointKind, slot: JointSlot, role: SlotRole) -> bool {
    match role {
        SlotRole::Drive => slot_holds(kind, slot),
        SlotRole::LimitMin | SlotRole::LimitMax => slot_frees(kind, slot),
    }
}

/// The first slot of a joint of `kind` that is a freedom moving as `motion` asks: what a relation of that motion
/// ties. `None` when the kind frees no such motion.
#[must_use]
pub fn free_slot(kind: JointKind, motion: RelationMotion) -> Option<JointSlot> {
    JointSlot::ALL.into_iter().find(|slot| frees_as(kind, *slot, motion))
}

/// Whether `slot` of a joint of `kind` is a freedom moving as `motion` asks.
#[must_use]
pub fn frees_as(kind: JointKind, slot: JointSlot, motion: RelationMotion) -> bool {
    slot_frees(kind, slot) && slot_motion(kind, slot) == Some(motion)
}

/// THE SOLVER'S SLOT of a slot of the document: the one map between the two, read by the joint's specs here and by the
/// rebuild that hands the joints to the solver.
#[must_use]
pub fn slot_index(slot: JointSlot) -> SlotIndex {
    match slot {
        JointSlot::First => SlotIndex::First,
        JointSlot::Second => SlotIndex::Second,
        JointSlot::Third => SlotIndex::Third,
    }
}

/// The slot of the document of a solver's slot: [`slot_index`] read back, what a reading of the solve is filed under.
#[must_use]
pub fn joint_slot(slot: SlotIndex) -> JointSlot {
    match slot {
        SlotIndex::First => JointSlot::First,
        SlotIndex::Second => JointSlot::Second,
        SlotIndex::Third => JointSlot::Third,
    }
}

/// The caption of a number of a datum: what a refusal of that number of a datum not made yet names as its input, so
/// the tool finds the field it was typed in.
#[must_use]
pub fn datum_label(field: DatumNumber) -> Key {
    match field {
        DatumNumber::Offset => key!("f-offset"),
        DatumNumber::ShiftX => key!("f-move-x"),
        DatumNumber::ShiftY => key!("f-move-y"),
        DatumNumber::TiltX => key!("f-tilt-x"),
        DatumNumber::TiltY => key!("f-tilt-y"),
        DatumNumber::Turn => key!("f-turn"),
        DatumNumber::At(Axis3::X) => key!("part-at-x"),
        DatumNumber::At(Axis3::Y) => key!("part-at-y"),
        DatumNumber::At(Axis3::Z) => key!("part-at-z"),
        DatumNumber::Direction(Axis3::X) => key!("part-dir-x"),
        DatumNumber::Direction(Axis3::Y) => key!("part-dir-y"),
        DatumNumber::Direction(Axis3::Z) => key!("part-dir-z"),
    }
}

/// The code a refusal of the number of a dimension names as its input, whichever field of the tool it was typed in.
pub const DIMENSION_CODE: &str = "value";

/// The code a refusal of the first leg of a corner cut by two legs names as its input.
pub const FIRST_LEG_CODE: &str = "first";

/// The code a refusal of the second leg of a corner cut by two legs names as its input.
pub const SECOND_LEG_CODE: &str = "second";

/// The code of a number of a pattern of components: what a refusal of that number of a pattern not made yet names as
/// its input, so the tool finds the field it was typed in.
#[must_use]
pub fn comp_pattern_code(field: CompPatternField) -> &'static str {
    match field {
        CompPatternField::Count(ArrayDirection::First) => "count-first",
        CompPatternField::Count(ArrayDirection::Second) => "count-second",
        CompPatternField::Count(ArrayDirection::Third) => "count-third",
        CompPatternField::Step(ArrayDirection::First) => "step-first",
        CompPatternField::Step(ArrayDirection::Second) => "step-second",
        CompPatternField::Step(ArrayDirection::Third) => "step-third",
        CompPatternField::Angle => "angle",
    }
}

/// How far a drive or limit of a joint and an offset of a connector reach either way, as the released fields took them
/// (-100000..100000).
const JOINT_REACH: Bounds = Bounds { min: -100_000.0, max: 100_000.0 };

/// The spec of a drive or limit of a slot of a joint of this kind: a turn for a slot that turns, a travel for one that
/// travels ([`slot_motion`]); a plain number for a slot the kind does not move; each within [`JOINT_REACH`].
#[must_use]
pub fn joint_spec(kind: JointKind, slot: JointSlot) -> ValueSpec {
    let quantity = match slot_motion(kind, slot) {
        Some(RelationMotion::Turn) => Quantity::Angle,
        Some(RelationMotion::Travel) => Quantity::Length,
        None => Quantity::Plain,
    };
    real(quantity, JOINT_REACH, ZeroRule::Takes)
}

/// THE SOLVER'S KIND of a joint kind of the document, a slider sliding along `slide`: the one map between the two,
/// read by the joint's specs here ([`solver_kind_any`] for what no axis changes) and by the rebuild that hands the
/// joints to the solver.
#[must_use]
pub fn solver_kind(kind: JointKind, slide: Axis3) -> SolverJoint {
    match kind {
        JointKind::Rigid => SolverJoint::Rigid,
        JointKind::Revolute => SolverJoint::Revolute,
        JointKind::Slider => SolverJoint::Slider(axis_index(slide)),
        JointKind::Cylindrical => SolverJoint::Cylindrical,
        JointKind::Planar => SolverJoint::Planar,
        JointKind::Ball => SolverJoint::Ball,
        JointKind::PinSlot => SolverJoint::PinSlot,
        JointKind::Parallel => SolverJoint::Parallel,
    }
}

/// THE SOLVER'S KIND for what no axis of a slider changes: the count of freedoms, which slots are freedoms, and
/// whether a slot turns or travels are the same along any axis, read with a slider along Z.
fn solver_kind_any(kind: JointKind) -> SolverJoint {
    solver_kind(kind, qymcad_doc::slide_default())
}

/// The axis of a connector frame the solver names by its index, as the document names it.
fn frame_axis(index: AxisIndex) -> Axis3 {
    match index {
        AxisIndex::X => Axis3::X,
        AxisIndex::Y => Axis3::Y,
        AxisIndex::Z => Axis3::Z,
    }
}

/// The index the solver names an axis of a connector frame by.
fn axis_index(axis: Axis3) -> AxisIndex {
    match axis {
        Axis3::X => AxisIndex::X,
        Axis3::Y => AxisIndex::Y,
        Axis3::Z => AxisIndex::Z,
    }
}

/// The spec of a number of a step of a component's placement: a shift of any length, a turn of any angle.
#[must_use]
pub fn placement_spec(field: PlacementField) -> ValueSpec {
    match field {
        PlacementField::Shift(_) => any(Quantity::Length),
        PlacementField::Turn(_) => any(Quantity::Angle),
    }
}

/// Ten whole turns either way, deg: how far the released boxes of the turn of a connector and of a rotation of a
/// sketch reached (-3600..3600; the card of a connector in the panel took one, -360..360).
const TEN_TURNS: Bounds = Bounds { min: -3_600.0, max: 3_600.0 };

/// The spec of a placement number of a connector: a turn within [`TEN_TURNS`], an offset within [`JOINT_REACH`].
#[must_use]
pub fn connector_spec(field: ConnectorField) -> ValueSpec {
    match field {
        ConnectorField::Turn => real(Quantity::Angle, TEN_TURNS, ZeroRule::Takes),
        ConnectorField::Offset(_) => real(Quantity::Length, JOINT_REACH, ZeroRule::Takes),
    }
}

/// How far the ratio of a relation reaches either way, as the released field took it (-10000..10000).
const RATIO_REACH: Bounds = Bounds { min: -10_000.0, max: 10_000.0 };

/// The spec of the ratio of a relation of this kind: a plain ratio, or a travel per turn, within [`RATIO_REACH`];
/// zero ties nothing.
#[must_use]
pub fn relation_spec(kind: RelationKind) -> ValueSpec {
    match kind.ratio_meaning() {
        RatioMeaning::Plain => real(Quantity::Ratio, RATIO_REACH, ZeroRule::Refused),
        RatioMeaning::PerTurn => real(Quantity::Length, RATIO_REACH, ZeroRule::Refused),
    }
}

/// The spec of a number of a sketch item, by the kind of the item alone, so an item not made yet is judged without an
/// id.
#[must_use]
pub fn sketch_item_spec(kind: SketchItemKind) -> ValueSpec {
    match kind {
        SketchItemKind::Pattern(field) => match field {
            PatternField::Count | PatternField::SecondCount => instances(),
            // the way of a row is its own switch, so the spacing is a length; none stacks the copies on the source, as
            // a step of none did in schema 2
            PatternField::Spacing | PatternField::SecondSpacing => {
                real(Quantity::Length, Bounds { min: 0.0, max: Limits::MAX_SKETCH_LENGTH.mm }, ZeroRule::Takes)
            }
            PatternField::Angle | PatternField::SecondAngle => real(Quantity::Angle, TURN_EACH_WAY, ZeroRule::Takes),
            PatternField::TotalAngle => real(Quantity::Angle, TURN_EACH_WAY, ZeroRule::Refused),
        },
        SketchItemKind::TextHeight => sketch_length(),
        SketchItemKind::PolygonSides => count(POLYGON_SIDES),
        SketchItemKind::PolygonTurn | SketchItemKind::EllipseTurn => {
            real(Quantity::Angle, TURN_EACH_WAY, ZeroRule::Takes)
        }
        SketchItemKind::EllipseWidth | SketchItemKind::EllipseHeight => {
            real(Quantity::Length, Bounds { min: ELLIPSE_LEAST, max: Limits::MAX_SKETCH_LENGTH.mm }, ZeroRule::Refused)
        }
    }
}

/// A number a tool of the sketch types for a sketch request that is no stored value of its own: the sizes of a
/// figure, of a corner, of an offset, of a touching circle, the turn of a rotation. Where the request keeps the
/// number, it keeps it as a dimension (the width of a rectangle, the radius of a rounding,
/// [`crate::value_key_of`] finds it); the spec of the number is declared here once, by its meaning, so the field of
/// the tool, the check of the request and the dimension it lays judge it alike.
///
/// The sides and the turn of a polygon and the axes and the turn of an ellipse are numbers of their items
/// ([`SketchItemKind`], [`sketch_item_spec`]) and are not repeated here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SketchSize {
    /// The width of a rectangle, along its first side.
    RectWidth,
    /// The height of a rectangle, along its second side.
    RectHeight,
    /// The length of a slot, between the centres of its ends.
    SlotLength,
    /// The width of a slot, across.
    SlotWidth,
    /// The radius of the circle a polygon stands on.
    PolygonRadius,
    /// The length of a side of a polygon.
    PolygonSide,
    /// The radius of a rounding of a corner.
    FilletRadius,
    /// The chord of a rounding: the straight distance between the two points where it touches the curves.
    FilletChord,
    /// The length of the arc of a rounding.
    FilletArc,
    /// A leg of a bevel, straight from the sharp corner: the first, along the first curve.
    ChamferLeg,
    /// The second leg of a bevel of two distances, along the second curve.
    ChamferSecondLeg,
    /// Both legs of a bevel of equal legs: one value laid on each, the first leg read where one number is meant.
    ChamferEqualLegs,
    /// The cut of a bevel of equal legs: the length of the bevel line.
    ChamferCut,
    /// The angle of a bevel from its first curve: short of a half turn, where the bevel would lie along the curve.
    ChamferAngle,
    /// The distance of an offset; a negative one lays the copies on the other side.
    OffsetDistance,
    /// The radius of a circle drawn touching two curves.
    TouchingRadius,
    /// The turn of curves rotated: either way, up to ten whole turns; no turn is no rotation.
    RotateTurn,
    /// The factor curves are scaled by, above zero: a drawing of thousandths of its size or of a thousand times it.
    ScaleFactor,
    /// A coordinate of the centre of an arc placed from its box, X or Y: anywhere a sketch reaches, the origin too.
    ArcCentre,
    /// The angle of an end of an arc placed from its box, from the X axis: either way up to a turn, zero too.
    ArcEndAngle,
}

/// The factors a scale of curves takes: from a millimetre to a metre and back, the farthest two units of a drawing
/// stand apart.
const SCALE_REACH: Bounds = Bounds { min: 0.001, max: 1_000.0 };

/// The spec of a number of a sketch request by its meaning ([`SketchSize`]): a size above zero up to the longest a
/// sketch takes; the angle of a bevel 0 < a < 180 deg (0.01 and 179.99, the ends the opening between two lines
/// takes); an offset either way up to that length, no distance refused; a rotation either way up to ten whole turns,
/// no turn refused; a scale from a thousandth to a thousand times. The one place each of these ranges is declared: a
/// tool resolves its field through this, never through the spec of another number.
#[must_use]
pub fn sketch_size_spec(size: SketchSize) -> ValueSpec {
    match size {
        // the box of a shape takes from 0.01 and says a zero as past its limits, as the released box did
        SketchSize::RectWidth
        | SketchSize::RectHeight
        | SketchSize::SlotLength
        | SketchSize::SlotWidth
        | SketchSize::PolygonRadius
        | SketchSize::PolygonSide
        | SketchSize::TouchingRadius => {
            real(Quantity::Length, Bounds { min: SHAPE_LEAST, max: Limits::MAX_SKETCH_LENGTH.mm }, ZeroRule::Takes)
        }
        SketchSize::FilletRadius
        | SketchSize::FilletChord
        | SketchSize::FilletArc
        | SketchSize::ChamferLeg
        | SketchSize::ChamferSecondLeg
        | SketchSize::ChamferEqualLegs
        | SketchSize::ChamferCut => sketch_length(),
        SketchSize::ChamferAngle => real(Quantity::Angle, OPENING, ZeroRule::Refused),
        SketchSize::OffsetDistance => real(
            Quantity::Length,
            Bounds { min: -Limits::MAX_SKETCH_LENGTH.mm, max: Limits::MAX_SKETCH_LENGTH.mm },
            ZeroRule::Refused,
        ),
        SketchSize::RotateTurn => real(Quantity::Angle, TEN_TURNS, ZeroRule::Refused),
        SketchSize::ScaleFactor => real(Quantity::Scale, SCALE_REACH, ZeroRule::Refused),
        SketchSize::ArcCentre => real(
            Quantity::Length,
            Bounds { min: -Limits::MAX_SKETCH_LENGTH.mm, max: Limits::MAX_SKETCH_LENGTH.mm },
            ZeroRule::Takes,
        ),
        SketchSize::ArcEndAngle => real(Quantity::Angle, TURN_EACH_WAY, ZeroRule::Takes),
    }
}

/// The spec of a number of a pattern of components.
#[must_use]
pub fn comp_pattern_spec(field: CompPatternField) -> ValueSpec {
    match field {
        CompPatternField::Count(_) => instances(),
        CompPatternField::Step(_) => real(Quantity::Length, Bounds::ANY, ZeroRule::Refused),
        CompPatternField::Angle => real(Quantity::Angle, TURN_EACH_WAY, ZeroRule::Refused),
    }
}

/// The spec of every value: the routing of every key to its owner's declaration. Holds nothing; the owner whose kind
/// decides a spec (the node of a feature field, the dimension, the joint, the relation) is read from the document the
/// question carries, so a spec never lags behind an edit that just made or changed its owner.
///
/// A key whose owner is not in the document (a record gone) is judged by the spec its field has before any kind
/// narrows it: it has no value to judge anyway.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Specs;

impl SpecSource for Specs {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        match key {
            ValueKey::Param(_) => param_spec(),
            ValueKey::Dimension(dimension) => view
                .sketch(dimension.sketch)
                .and_then(|sketch| sketch.constraints.get(dimension.constraint))
                .filter(|constraint| constraint.dimension().is_some())
                .and_then(|constraint| constraint.kind.dimension_kind())
                .map_or_else(sketch_length, dimension_spec),
            ValueKey::Feature(value) => view
                .node(value.node)
                .and_then(|node| node.kind.decl(value.field))
                .map_or_else(|| field_spec(value.field), |decl| decl.spec),
            ValueKey::Datum(
                DatumValue::Plane { field, .. } | DatumValue::Point { field, .. } | DatumValue::Axis { field, .. },
            ) => datum_spec(*field),
            ValueKey::Joint(value) => {
                view.joint(value.joint).map_or_else(|| any(Quantity::Plain), |joint| joint_spec(joint.kind, value.slot))
            }
            ValueKey::Connector(value) => connector_spec(value.field),
            ValueKey::Relation(relation) => {
                view.relation(*relation).map_or_else(|| any(Quantity::Plain), |r| relation_spec(r.kind))
            }
            ValueKey::SketchItem(value) => sketch_item_spec(value.item.kind()),
            ValueKey::CompPattern(value) => comp_pattern_spec(value.field),
        }
    }
}
