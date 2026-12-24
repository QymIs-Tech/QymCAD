//! Every number a person can type: stored as a [`Value`] in exactly one record field, addressed by one [`ValueKey`].
//!
//! There is no side store of formula texts keyed by strings: a [`ValueKey`] names a field that exists, so a formula
//! cannot be written for a field that does not. The spec of each key (quantity, range, whole or real, zero allowed)
//! is declared once by the owner of the field and asked through [`ValueKey`]'s owner, never typed at a widget.

use serde::{Deserialize, Serialize};

use qymcad_value::{ExprError, Formula, Quantity, Scope, ValueSpec};

use crate::evaluate::table::{Given, judge_given};
use crate::records::{
    AxisRec, CompPatternRec, ConnectorRec, ConstraintRec, EntityRec, FigureRec, JointRec, Node, ParamRec, PatternRec,
    PlaneRec, PointRec, RelationRec, SketchRec, TextRec,
};
use crate::{Id, IdMap, ValueRefusal};

/// What a person typed into a field: a plain number or a formula.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ValueInput {
    /// A plain number.
    Literal(f64),
    /// A formula over names (it may also be a plain number written as text; [`Formula::as_literal`] tells).
    Formula(Formula),
}

impl ValueInput {
    /// THE INPUT MOVED BY `by`, the names it reads kept: a number by addition, a formula by a term of its own
    /// ([`qymcad_value::Formula::plus_literal`]: `(w) + 5`). `None` when `by` is not finite or the formula would nest
    /// too deep.
    #[must_use]
    pub fn plus(&self, by: f64) -> Option<ValueInput> {
        match self {
            ValueInput::Literal(number) => by.is_finite().then(|| ValueInput::Literal(number + by)),
            ValueInput::Formula(formula) => formula.plus_literal(by).map(ValueInput::Formula),
        }
    }

    /// THE INPUT A TYPED TEXT STANDS FOR: a bare number as a literal, anything else as a formula, a number typed with
    /// its unit included ([`Formula::bare_number`]), so the unit is judged against the quantity of the value it is
    /// typed for. The text is parsed once.
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of a text that is not a formula.
    pub fn of_text(text: &str) -> Result<ValueInput, ExprError> {
        let formula = Formula::parse(text)?;
        Ok(match formula.bare_number() {
            Some(number) => ValueInput::Literal(number),
            None => ValueInput::Formula(formula),
        })
    }

    /// THE INPUT A TEXT TYPED INTO A FIELD OF `quantity` STANDS FOR, as it is stored: [`ValueInput::of_text`], a bare
    /// number read in the unit the field is shown in ([`qymcad_value::shown_per_stored`]) - `50` typed for a share is
    /// half of it, as `50%` is. A formula carries its own units and is read as written. The one way a field of a stored
    /// value reads the text typed into it.
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of a text that is not a formula.
    pub fn of_shown_text(text: &str, quantity: Quantity) -> Result<ValueInput, ExprError> {
        Ok(match ValueInput::of_text(text)? {
            ValueInput::Literal(number) => ValueInput::Literal(number / qymcad_value::shown_per_stored(quantity)),
            ValueInput::Formula(formula) => ValueInput::Formula(formula),
        })
    }

    /// THE NUMBER THE INPUT STANDS FOR: a literal as it is, a formula worked out over the names of `scope` (the
    /// document's evaluation, or a scope a check builds over it): the number of a value stored, its units judged when
    /// it was stored. A field reads the number typed into it through [`ValueInput::number_for`] or
    /// [`ValueInput::judged`].
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of a formula that has no number over `scope`.
    pub fn number(&self, scope: &dyn Scope) -> Result<f64, ExprError> {
        match self {
            ValueInput::Literal(number) => Ok(*number),
            ValueInput::Formula(formula) => formula.eval(scope),
        }
    }

    /// THE NUMBER THE INPUT GIVES A FIELD THAT MEASURES `quantity`: every unit of a formula judged against the quantity
    /// first ([`Formula::units_fit`]: `1in` typed for an angle is refused, not read as 25.4 deg), then the number
    /// worked out over `scope`. The one way a field reads the number typed into it.
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of a unit of another quantity, or of a formula that has no number over `scope`.
    pub fn number_for(&self, quantity: Quantity, scope: &dyn Scope) -> Result<f64, ExprError> {
        self.units_fit(quantity)?;
        self.number(scope)
    }

    /// Whether every unit typed in the input measures `quantity`, the quantity of the field it is typed for
    /// ([`Formula::units_fit`]); a plain number carries no unit. What [`ValueInput::number_for`] asks first, and what a
    /// field asks when the text is typed, before any name of it has a number.
    ///
    /// # Errors
    ///
    /// [`ExprError::UnitOfOtherQuantity`] for the first unit of another quantity.
    pub fn units_fit(&self, quantity: Quantity) -> Result<(), ExprError> {
        match self {
            ValueInput::Literal(_) => Ok(()),
            ValueInput::Formula(formula) => formula.units_fit(quantity),
        }
    }

    /// THE NUMBER THE INPUT GIVES A FIELD OF `spec`: [`ValueInput::number_for`] with the quantity of the spec, then the
    /// number judged against the spec as the evaluation of the document judges it: a count worked out from a formula
    /// is its nearest whole number.
    ///
    /// # Errors
    ///
    /// [`ValueRefusal::Expr`] from [`ValueInput::number_for`], [`ValueRefusal::Limit`] of a number past the spec.
    pub fn judged(&self, spec: &ValueSpec, scope: &dyn Scope) -> Result<f64, ValueRefusal> {
        let number = self.number_for(spec.quantity, scope).map_err(ValueRefusal::Expr)?;
        let given = match self {
            ValueInput::Literal(_) => Given::Literal,
            ValueInput::Formula(_) => Given::Formula,
        };
        judge_given(spec, number, given).map_err(ValueRefusal::Limit)
    }

    /// Whether the input is a plain number: typed as one, or a formula that is one ([`Formula::as_literal`]), as
    /// against a formula that works a number out.
    #[must_use]
    pub fn is_plain_number(&self) -> bool {
        self.plain_number().is_some()
    }

    /// The number the input stands for when it is a plain number ([`ValueInput::is_plain_number`]); `None` for a
    /// formula that works a number out, which only its evaluation answers.
    #[must_use]
    pub fn plain_number(&self) -> Option<f64> {
        match self {
            ValueInput::Literal(number) => Some(*number),
            ValueInput::Formula(formula) => formula.as_literal(),
        }
    }
}

/// A stored value. Private: written only through [`crate::set_value`] and the record constructors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Value {
    input: ValueInput,
}

impl Value {
    /// A value holding a plain number.
    #[must_use]
    pub fn literal(number: f64) -> Value {
        Value { input: ValueInput::Literal(number) }
    }

    /// A value holding a formula.
    #[must_use]
    pub fn formula(formula: Formula) -> Value {
        Value { input: ValueInput::Formula(formula) }
    }

    /// THE VALUE STORED FOR A TYPED INPUT: what was typed, kept as it was typed.
    #[must_use]
    pub fn typed(input: ValueInput) -> Value {
        Value { input }
    }

    /// What was typed.
    #[must_use]
    pub fn input(&self) -> &ValueInput {
        &self.input
    }

    pub(crate) fn set(&mut self, input: ValueInput) {
        self.input = input;
    }
}

/// The address of one stored value.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ValueKey {
    /// A global parameter.
    Param(Id<ParamRec>),
    /// A sketch dimension.
    Dimension(DimensionValue),
    /// A number of a timeline node.
    Feature(FeatureValue),
    /// A number of a datum.
    Datum(DatumValue),
    /// A drive or a limit of a joint.
    Joint(JointValue),
    /// A placement number of a mate connector.
    Connector(ConnectorValue),
    /// The ratio of a relation between joints.
    Relation(Id<RelationRec>),
    /// A number of a sketch item other than a dimension (pattern, text height, polygon, ellipse).
    SketchItem(SketchItemValue),
    /// A number of a pattern of components.
    CompPattern(CompPatternValue),
}

impl ValueKey {
    /// The address of the same value once its record and what holds it took the ids of `map`.
    #[must_use]
    pub fn moved(&self, map: &IdMap) -> ValueKey {
        match self.clone() {
            ValueKey::Param(id) => ValueKey::Param(map.get(id)),
            ValueKey::Dimension(at) => {
                ValueKey::Dimension(DimensionValue { sketch: map.get(at.sketch), constraint: map.get(at.constraint) })
            }
            ValueKey::Feature(at) => ValueKey::Feature(FeatureValue { node: map.get(at.node), ..at }),
            ValueKey::Datum(DatumValue::Plane { datum, field }) => {
                ValueKey::Datum(DatumValue::Plane { datum: map.get(datum), field })
            }
            ValueKey::Datum(DatumValue::Point { datum, field }) => {
                ValueKey::Datum(DatumValue::Point { datum: map.get(datum), field })
            }
            ValueKey::Datum(DatumValue::Axis { datum, field }) => {
                ValueKey::Datum(DatumValue::Axis { datum: map.get(datum), field })
            }
            ValueKey::Joint(at) => ValueKey::Joint(JointValue { joint: map.get(at.joint), ..at }),
            ValueKey::Connector(at) => ValueKey::Connector(ConnectorValue { connector: map.get(at.connector), ..at }),
            ValueKey::Relation(id) => ValueKey::Relation(map.get(id)),
            ValueKey::SketchItem(at) => {
                ValueKey::SketchItem(SketchItemValue { sketch: map.get(at.sketch), item: at.item.moved(map) })
            }
            ValueKey::CompPattern(at) => ValueKey::CompPattern(CompPatternValue { pattern: map.get(at.pattern), ..at }),
        }
    }
}

/// A sketch dimension: the sketch that holds it and the constraint. The sketch is part of the key so a dimension is
/// found without a scan of every sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DimensionValue {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The dimension.
    pub constraint: Id<ConstraintRec>,
}

/// A number of a timeline node: the node and the field.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FeatureValue {
    /// The node.
    pub node: Id<Node>,
    /// Which of its numbers.
    pub field: FeatureField,
}

/// Which number of a node. One variant per typed number of every operation kind; the operation's field table
/// (`qymcad-ops`) declares the spec and the label of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FeatureField {
    /// The first (or only) distance of an extent.
    Distance,
    /// The second distance of a two-sided extent.
    SecondDistance,
    /// A turning angle (revolve, circular array, draft).
    Angle,
    /// A radius (fillet, primitive).
    Radius,
    /// The second radius of a primitive (cone top, torus tube).
    SecondRadius,
    /// A height of a primitive.
    Height,
    /// A width of a box.
    Width,
    /// A depth of a box.
    Depth,
    /// A thickness (shell, thicken, offset surface).
    Thickness,
    /// The first chamfer distance.
    ChamferDistance,
    /// The second chamfer distance, or the chamfer angle.
    ChamferSecond,
    /// The leg of a fillet of two legs on the other face than its reference ([`crate::FilletLegs::Two`]).
    FilletSecond,
    /// How far the chord of a fillet by a chord is turned from across the edge evenly ([`crate::FilletLegs::Tilted`]).
    ChordTilt,
    /// The number of sides of a prism.
    Sides,
    /// The diameter of a hole.
    Diameter,
    /// The second diameter of a hole (counterbore, countersink).
    SecondDiameter,
    /// The depth of a hole.
    HoleDepth,
    /// The second depth of a hole (counterbore).
    SecondDepth,
    /// A shift of a hole along the face's first axis.
    ShiftU,
    /// A shift of a hole along the face's second axis.
    ShiftV,
    /// The length of a thread or auger.
    Length,
    /// The lead-in of a thread or auger.
    LeadIn,
    /// The lead-out of a thread or auger.
    LeadOut,
    /// The pitch of an auger.
    Pitch,
    /// The outer diameter of an auger.
    OuterDiameter,
    /// A count of copies along an array's direction.
    Count(ArrayDirection),
    /// A step of an array along a direction, per axis.
    Step(ArrayStep),
    /// The step of an array along an edge, in the direction it runs along that edge.
    StepAlong(ArrayDirection),
    /// A move along an axis.
    Move(Axis3),
    /// A turn about an axis.
    Turn(Axis3),
    /// The radius at one vertex of a variable fillet.
    VertexRadius(VertexSlot),
    /// The simplification deviation of a mesh body.
    Simplify,
    /// The recognition tolerance of a mesh body.
    RecogniseTolerance,
    /// The sharp-edge angle of mesh recognition.
    SharpAngle,
    /// The scale of an imported body.
    Scale,
    /// The offset of a split plane.
    SplitOffset,
    /// The distance of an offset surface.
    OffsetDistance,
    /// The gap a stitch closes.
    StitchTolerance,
    /// The nominal diameter of a thread.
    Nominal,
    /// The fit allowance of a thread.
    Fit,
    /// The crest radius of a thread profile.
    CrestRadius,
    /// The root radius of a thread profile.
    RootRadius,
    /// The flank angle of a thread profile.
    ProfileAngle,
    /// The depth of a thread profile.
    ThreadDepth,
    /// The number of starts of a thread or auger.
    Starts,
    /// The flight thickness of an auger.
    FlightThickness,
    /// The edge radius of an auger flight.
    EdgeRadius,
    /// The shoulder of a conic section of a fillet, a share in (0, 1).
    Rho,
    /// The weight of the tangency of a fillet's section continuous in curvature: how far along its faces it runs before
    /// it turns, 1 the section the kernel lays of itself.
    TangencyWeight,
    /// Where the span of each edge a partial fillet rounds starts, a share of the edge's length.
    PartStart,
    /// Where the span of each edge a partial fillet rounds ends, a share of the edge's length.
    PartEnd,
    /// Where the span of one edge of a partial fillet given a span of its own starts.
    OwnPartStart(EdgeSlot),
    /// Where the span of one edge of a partial fillet given a span of its own ends.
    OwnPartEnd(EdgeSlot),
    /// The radius of one edge of a fillet given a radius of its own.
    OwnRadius(EdgeSlot),
    /// How far along its edge a point of a variable fillet stands, a share of the edge's length.
    PointShare(PointSlot),
    /// The radius at a point along an edge of a variable fillet.
    PointRadius(PointSlot),
    /// The first size of one set of edges of a chamfer given a size of its own.
    OwnChamferDistance(EdgeSlot),
    /// The second size of one set of edges of a chamfer given a size of its own, or its angle.
    OwnChamferSecond(EdgeSlot),
}

/// One of the three directions of a linear array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArrayDirection {
    /// The first direction.
    First,
    /// The second direction.
    Second,
    /// The third direction.
    Third,
}

/// One component of an array step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ArrayStep {
    /// Which direction.
    pub direction: ArrayDirection,
    /// Which world axis component.
    pub axis: Axis3,
}

/// A world axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Axis3 {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

impl Axis3 {
    /// The three axes, in the order X, Y, Z: the order of every row of three numbers (a box of a move, the steps of a
    /// pattern, the coordinates of a point).
    pub const ALL: [Axis3; 3] = [Axis3::X, Axis3::Y, Axis3::Z];

    /// The unit vector of the world along the axis.
    #[must_use]
    pub fn unit(self) -> qymcad_math::Unit3 {
        match self {
            Axis3::X => qymcad_math::Unit3::X,
            Axis3::Y => qymcad_math::Unit3::Y,
            Axis3::Z => qymcad_math::Unit3::Z,
        }
    }

    /// The world axis `dir` lies along, either way, within [`qymcad_math::tol::ALONG_WORLD_AXIS`]; `None` for a
    /// direction of its own.
    #[must_use]
    pub fn along(dir: qymcad_math::Unit3) -> Option<Axis3> {
        Axis3::ALL
            .into_iter()
            .find(|axis| dir.get().dot(axis.unit().get()).abs() > 1.0 - qymcad_math::tol::ALONG_WORLD_AXIS)
    }

    /// The word of the axis, as the bars of the tools and the cards write it.
    #[must_use]
    pub fn word(self) -> qymcad_phrase::Key {
        match self {
            Axis3::X => qymcad_phrase::key!("dir-x"),
            Axis3::Y => qymcad_phrase::key!("dir-y"),
            Axis3::Z => qymcad_phrase::key!("dir-z"),
        }
    }

    /// `v` with its component along the axis set to `value`, the others as they are.
    #[must_use]
    pub fn with(self, v: qymcad_math::Vec3, value: f64) -> qymcad_math::Vec3 {
        match self {
            Axis3::X => qymcad_math::Vec3 { x: value, ..v },
            Axis3::Y => qymcad_math::Vec3 { y: value, ..v },
            Axis3::Z => qymcad_math::Vec3 { z: value, ..v },
        }
    }

    /// The component of `v` along the axis: a coordinate of a shift, a number of a row of three.
    #[must_use]
    pub fn of(self, v: qymcad_math::Vec3) -> f64 {
        match self {
            Axis3::X => v.x,
            Axis3::Y => v.y,
            Axis3::Z => v.z,
        }
    }
}

/// The position of a vertex in a variable fillet's vertex list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct VertexSlot {
    /// The index in the list, stable while the list is not edited.
    pub index: u32,
}

/// The position of an edge in a fillet's list of edges given a radius of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EdgeSlot {
    /// The index in the list, stable while the list is not edited.
    pub index: u32,
}

/// The position of a point in a variable fillet's list of points along its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PointSlot {
    /// The index in the list, stable while the list is not edited.
    pub index: u32,
}

/// A number of a datum ([`crate::DatumRec::value`] makes one, [`DatumValue::record`] reads its datum back).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DatumValue {
    /// A number of a datum plane.
    Plane {
        /// The plane.
        datum: Id<PlaneRec>,
        /// Which number.
        field: DatumNumber,
    },
    /// A number of a datum point.
    Point {
        /// The point.
        datum: Id<PointRec>,
        /// Which number.
        field: DatumNumber,
    },
    /// A number of a datum axis.
    Axis {
        /// The axis.
        datum: Id<AxisRec>,
        /// Which number.
        field: DatumNumber,
    },
}

impl DatumValue {
    /// The datum the number belongs to.
    #[must_use]
    pub fn record(self) -> crate::DatumRec {
        match self {
            DatumValue::Plane { datum, .. } => crate::DatumRec::Plane(datum),
            DatumValue::Point { datum, .. } => crate::DatumRec::Point(datum),
            DatumValue::Axis { datum, .. } => crate::DatumRec::Axis(datum),
        }
    }
}

/// Which number of a datum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DatumNumber {
    /// The offset of a plane from its base.
    Offset,
    /// The shift of a plane along the first axis of its base.
    ShiftX,
    /// The shift of a plane along the second axis of its base.
    ShiftY,
    /// The tilt of a plane about its first axis.
    TiltX,
    /// The tilt of a plane about its second axis.
    TiltY,
    /// The turn of a plane about its normal.
    Turn,
    /// A coordinate of a point or of an axis origin.
    At(Axis3),
    /// A component of an axis direction.
    Direction(Axis3),
}

/// A drive or limit of a joint slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct JointValue {
    /// The joint.
    pub joint: Id<JointRec>,
    /// Which of its three slots.
    pub slot: JointSlot,
    /// Drive, lower limit or upper limit.
    pub role: SlotRole,
}

/// One of the three motion slots of a joint (their meaning per joint kind is the solver's slot table).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum JointSlot {
    /// The first slot.
    First,
    /// The second slot.
    Second,
    /// The third slot.
    Third,
}

impl JointSlot {
    /// The three slots in order.
    pub const ALL: [JointSlot; 3] = [JointSlot::First, JointSlot::Second, JointSlot::Third];

    /// THE PLACE OF THE SLOT among the three, from 0: the one number a slot is written by, in a file of the old format,
    /// in the record of a tool and in the code of a row or a button (from 1 there, this place plus one).
    #[must_use]
    pub fn place(self) -> u8 {
        match self {
            JointSlot::First => 0,
            JointSlot::Second => 1,
            JointSlot::Third => 2,
        }
    }

    /// The slot at `place` ([`JointSlot::place`]); `None` past the third.
    #[must_use]
    pub fn at(place: u8) -> Option<JointSlot> {
        JointSlot::ALL.into_iter().find(|slot| slot.place() == place)
    }
}

/// What a joint slot value means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SlotRole {
    /// The slot is held at this value.
    Drive,
    /// The slot may not go below this value.
    LimitMin,
    /// The slot may not go above this value.
    LimitMax,
}

/// A placement number of a mate connector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ConnectorValue {
    /// The connector.
    pub connector: Id<ConnectorRec>,
    /// Which number.
    pub field: ConnectorField,
}

/// Which placement number of a connector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ConnectorField {
    /// The turn about the connector's normal.
    Turn,
    /// An offset along one of the connector's own axes.
    Offset(Axis3),
}

/// A number of a sketch item other than a dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SketchItemValue {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The item and its number.
    pub item: SketchItem,
}

/// Which number of which sketch item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SketchItem {
    /// A number of a sketch pattern.
    Pattern(PatternNumber),
    /// The height of a text.
    TextHeight(Id<TextRec>),
    /// The number of sides of a polygon.
    PolygonSides(Id<FigureRec>),
    /// The turn of a polygon.
    PolygonTurn(Id<FigureRec>),
    /// The width of an ellipse.
    EllipseWidth(Id<EntityRec>),
    /// The height of an ellipse.
    EllipseHeight(Id<EntityRec>),
    /// The turn of an ellipse.
    EllipseTurn(Id<EntityRec>),
}

impl SketchItem {
    /// The same number of the item that took the id of `map`.
    fn moved(self, map: &IdMap) -> SketchItem {
        match self {
            SketchItem::Pattern(number) => {
                SketchItem::Pattern(PatternNumber { pattern: map.get(number.pattern), ..number })
            }
            SketchItem::TextHeight(text) => SketchItem::TextHeight(map.get(text)),
            SketchItem::PolygonSides(figure) => SketchItem::PolygonSides(map.get(figure)),
            SketchItem::PolygonTurn(figure) => SketchItem::PolygonTurn(map.get(figure)),
            SketchItem::EllipseWidth(entity) => SketchItem::EllipseWidth(map.get(entity)),
            SketchItem::EllipseHeight(entity) => SketchItem::EllipseHeight(map.get(entity)),
            SketchItem::EllipseTurn(entity) => SketchItem::EllipseTurn(map.get(entity)),
        }
    }

    /// Which number of which kind of item, without the item: what its spec is chosen by.
    #[must_use]
    pub fn kind(self) -> SketchItemKind {
        match self {
            SketchItem::Pattern(number) => SketchItemKind::Pattern(number.field),
            SketchItem::TextHeight(_) => SketchItemKind::TextHeight,
            SketchItem::PolygonSides(_) => SketchItemKind::PolygonSides,
            SketchItem::PolygonTurn(_) => SketchItemKind::PolygonTurn,
            SketchItem::EllipseWidth(_) => SketchItemKind::EllipseWidth,
            SketchItem::EllipseHeight(_) => SketchItemKind::EllipseHeight,
            SketchItem::EllipseTurn(_) => SketchItemKind::EllipseTurn,
        }
    }
}

/// Which number of which kind of sketch item, by the kind alone: what the spec of the number is chosen by, so a check
/// of an item not made yet (a polygon being drawn, a pattern being laid) needs no id for a record that does not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SketchItemKind {
    /// A number of a sketch pattern.
    Pattern(PatternField),
    /// The height of a text.
    TextHeight,
    /// The number of sides of a polygon.
    PolygonSides,
    /// The turn of a polygon.
    PolygonTurn,
    /// The width of an ellipse.
    EllipseWidth,
    /// The height of an ellipse.
    EllipseHeight,
    /// The turn of an ellipse.
    EllipseTurn,
}

/// A number of a sketch pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PatternNumber {
    /// The pattern.
    pub pattern: Id<PatternRec>,
    /// Which number.
    pub field: PatternField,
}

/// Which number of a sketch pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PatternField {
    /// Copies along the first direction (or around, for a circular pattern).
    Count,
    /// Copies along the second direction.
    SecondCount,
    /// The distance between copies along the first direction.
    Spacing,
    /// The angle of the first direction from what it is measured from, in degrees.
    Angle,
    /// The distance between copies along the second direction.
    SecondSpacing,
    /// The angle of the second direction from what it is measured from, in degrees.
    SecondAngle,
    /// The total angle of a circular pattern.
    TotalAngle,
}

/// A sketch axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Axis2 {
    /// The sketch's first axis.
    X,
    /// The sketch's second axis.
    Y,
}

/// A number of a pattern of components.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CompPatternValue {
    /// The pattern.
    pub pattern: Id<CompPatternRec>,
    /// Which number.
    pub field: CompPatternField,
}

/// Which number of a pattern of components.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompPatternField {
    /// Copies along a direction.
    Count(ArrayDirection),
    /// The step along a direction.
    Step(ArrayDirection),
    /// The total angle of a circular pattern.
    Angle,
}
