//! Typed values across the boundary: what is typed into a value, what a value takes, and where a value lives.

use qymcad_doc::{
    ArrayDirection, ArrayStep, Axis3, CompPatternField, CompPatternValue, ConnectorField, ConnectorValue, DatumNumber,
    DatumValue, DimensionValue, EdgeSlot, FeatureCode, FeatureField, FeatureValue, JointSlot, JointValue, PatternField,
    PatternNumber, PointSlot, SketchItem, SketchItemValue, SlotRole, ValueInput, ValueKey, VertexSlot,
};
use qymcad_value::{ExprError, Formula, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use super::id;
use crate::bindings::{wit, wit_req};

same_cases!(axis3_out, axis3_in, Axis3, wit::Axis3, [X, Y, Z]);
same_cases!(direction_out, direction_in, ArrayDirection, wit::ArrayDirection, [First, Second, Third]);
same_cases!(joint_slot_out, joint_slot_in, JointSlot, wit::JointSlot, [First, Second, Third]);
same_cases!(slot_role_out, slot_role_in, SlotRole, wit::SlotRole, [Drive, LimitMin, LimitMax]);
/// A quantity as a plugin reads it: a share is a ratio of the whole to a plugin, the number it holds (0 to 1) the same;
/// a feed, a speed and a time are numbers of no unit; the API carries none of the four of its own, so no plugin sees a
/// case it was not built with.
pub(crate) fn quantity_out(value: Quantity) -> wit::Quantity {
    match value {
        Quantity::Length => wit::Quantity::Length,
        Quantity::Angle => wit::Quantity::Angle,
        Quantity::Count => wit::Quantity::Count,
        Quantity::Ratio | Quantity::Share => wit::Quantity::Ratio,
        Quantity::Scale => wit::Quantity::Scale,
        Quantity::Feed | Quantity::Turns | Quantity::Time | Quantity::Plain => wit::Quantity::Plain,
    }
}

/// A quantity a plugin names, as the program holds it.
pub(crate) fn quantity_in(value: wit::Quantity) -> Quantity {
    match value {
        wit::Quantity::Length => Quantity::Length,
        wit::Quantity::Angle => Quantity::Angle,
        wit::Quantity::Count => Quantity::Count,
        wit::Quantity::Ratio => Quantity::Ratio,
        wit::Quantity::Scale => Quantity::Scale,
        wit::Quantity::Plain => Quantity::Plain,
    }
}
same_cases!(number_kind_out, number_kind_in, NumberKind, wit::NumberKind, [Real, Whole]);
same_cases!(zero_out, zero_in, ZeroRule, wit::ZeroRule, [Takes, Refused, Point]);
same_cases!(
    feature_code_out,
    feature_code_in,
    FeatureCode,
    wit_req::FeatureCode,
    [
        Sketch,
        Plane,
        Point,
        Axis,
        Prism,
        Revolve,
        Sweep,
        Loft,
        Primitive,
        Fillet,
        Chamfer,
        Shell,
        Draft,
        Hole,
        Thread,
        Auger,
        PushFace,
        RemoveFace,
        Thicken,
        FaceCopy,
        OffsetSurface,
        SurfaceReplace,
        Patch,
        Stitch,
        Trim,
        SplitFace,
        SplitBody,
        Mirror,
        LinearArray,
        CircularArray,
        BodyBoolean,
        Move,
        Piece,
        MirrorPart,
        Instance,
        CompPattern,
        Import,
        MeshPiece,
        MeshSolid,
        MeshRecognised,
    ]
);

/// Writes both directions of the numbers of a node, the unit cases from one list and the cases with a payload by
/// hand, so a case named on one side only fails the build.
macro_rules! feature_fields {
    ($($case:ident),+ $(,)?) => {
        /// A number of a node, as the package writes it; `None` for the numbers the package does not carry (the step of
        /// a linear array along its own direction, the weight of the tangency of a fillet's curve, its second leg, the
        /// tilt of its chord, the start and the end of the span of a partial fillet).
        pub(crate) fn feature_field_out(field: FeatureField) -> Option<wit::FeatureField> {
            Some(match field {
                $(FeatureField::$case => wit::FeatureField::$case,)+
                FeatureField::Count(direction) => wit::FeatureField::Count(direction_out(direction)),
                FeatureField::Step(step) => wit::FeatureField::Step(wit::ArrayStep {
                    direction: direction_out(step.direction),
                    axis: axis3_out(step.axis),
                }),
                FeatureField::Move(axis) => wit::FeatureField::Move(axis3_out(axis)),
                FeatureField::Turn(axis) => wit::FeatureField::Turn(axis3_out(axis)),
                FeatureField::VertexRadius(slot) => wit::FeatureField::VertexRadius(slot.index),
                FeatureField::OwnRadius(slot) => wit::FeatureField::OwnRadius(slot.index),
                FeatureField::PointShare(slot) => wit::FeatureField::PointShare(slot.index),
                FeatureField::PointRadius(slot) => wit::FeatureField::PointRadius(slot.index),
                FeatureField::OwnChamferDistance(slot) => wit::FeatureField::OwnChamferDistance(slot.index),
                FeatureField::OwnChamferSecond(slot) => wit::FeatureField::OwnChamferSecond(slot.index),
                FeatureField::StepAlong(_)
                | FeatureField::TangencyWeight
                | FeatureField::FilletSecond
                | FeatureField::ChordTilt
                | FeatureField::PartStart
                | FeatureField::PartEnd
                | FeatureField::OwnPartStart(_)
                | FeatureField::OwnPartEnd(_) => return None,
            })
        }

        /// A number of a node a plugin wrote.
        pub(crate) fn feature_field_in(field: wit::FeatureField) -> FeatureField {
            match field {
                $(wit::FeatureField::$case => FeatureField::$case,)+
                wit::FeatureField::Count(direction) => FeatureField::Count(direction_in(direction)),
                wit::FeatureField::Step(step) => FeatureField::Step(ArrayStep {
                    direction: direction_in(step.direction),
                    axis: axis3_in(step.axis),
                }),
                wit::FeatureField::Move(axis) => FeatureField::Move(axis3_in(axis)),
                wit::FeatureField::Turn(axis) => FeatureField::Turn(axis3_in(axis)),
                wit::FeatureField::VertexRadius(index) => FeatureField::VertexRadius(VertexSlot { index }),
                wit::FeatureField::OwnRadius(index) => FeatureField::OwnRadius(EdgeSlot { index }),
                wit::FeatureField::PointShare(index) => FeatureField::PointShare(PointSlot { index }),
                wit::FeatureField::PointRadius(index) => FeatureField::PointRadius(PointSlot { index }),
                wit::FeatureField::OwnChamferDistance(index) => FeatureField::OwnChamferDistance(EdgeSlot { index }),
                wit::FeatureField::OwnChamferSecond(index) => FeatureField::OwnChamferSecond(EdgeSlot { index }),
            }
        }
    };
}

feature_fields!(
    Distance,
    SecondDistance,
    Angle,
    Radius,
    SecondRadius,
    Height,
    Width,
    Depth,
    Thickness,
    ChamferDistance,
    ChamferSecond,
    Sides,
    Diameter,
    SecondDiameter,
    HoleDepth,
    SecondDepth,
    ShiftU,
    ShiftV,
    Length,
    LeadIn,
    LeadOut,
    Pitch,
    OuterDiameter,
    Simplify,
    RecogniseTolerance,
    SharpAngle,
    Scale,
    SplitOffset,
    OffsetDistance,
    StitchTolerance,
    Nominal,
    Fit,
    CrestRadius,
    RootRadius,
    ProfileAngle,
    ThreadDepth,
    Starts,
    FlightThickness,
    EdgeRadius,
    Rho,
);

/// What is typed into a value, as the package writes it.
pub(crate) fn value_input_out(input: &ValueInput) -> wit::ValueInput {
    match input {
        ValueInput::Literal(number) => wit::ValueInput::Literal(*number),
        ValueInput::Formula(formula) => wit::ValueInput::Formula(formula.text().to_owned()),
    }
}

/// What a plugin typed into a value: a formula read by the program's one parser, a plain number as itself.
pub(crate) fn value_input_in(input: &wit::ValueInput) -> Result<ValueInput, ExprError> {
    match input {
        wit::ValueInput::Literal(number) => Ok(ValueInput::Literal(*number)),
        wit::ValueInput::Formula(text) => Formula::parse(text).map(ValueInput::Formula),
    }
}

/// What a value takes, as the package writes it.
pub(crate) fn value_spec_out(spec: &ValueSpec) -> wit::ValueSpec {
    wit::ValueSpec {
        quantity: quantity_out(spec.quantity),
        range: wit::ValueRange { min: spec.range.min(), max: spec.range.max() },
        number: number_kind_out(spec.number),
        zero: zero_out(spec.zero),
    }
}

/// What a value of a plugin's own takes, as it wrote it; `None` for a range that is not one.
pub(crate) fn value_spec_in(spec: &wit::ValueSpec) -> Option<ValueSpec> {
    Some(ValueSpec {
        quantity: quantity_in(spec.quantity),
        range: Range::new(spec.range.min..=spec.range.max)?,
        number: number_kind_in(spec.number),
        zero: zero_in(spec.zero),
    })
}

fn datum_number_out(number: DatumNumber) -> wit::DatumNumber {
    match number {
        DatumNumber::Offset => wit::DatumNumber::Offset,
        DatumNumber::ShiftX => wit::DatumNumber::ShiftX,
        DatumNumber::ShiftY => wit::DatumNumber::ShiftY,
        DatumNumber::TiltX => wit::DatumNumber::TiltX,
        DatumNumber::TiltY => wit::DatumNumber::TiltY,
        DatumNumber::Turn => wit::DatumNumber::Turn,
        DatumNumber::At(axis) => wit::DatumNumber::At(axis3_out(axis)),
        DatumNumber::Direction(axis) => wit::DatumNumber::Direction(axis3_out(axis)),
    }
}

fn datum_number_in(number: wit::DatumNumber) -> DatumNumber {
    match number {
        wit::DatumNumber::Offset => DatumNumber::Offset,
        wit::DatumNumber::ShiftX => DatumNumber::ShiftX,
        wit::DatumNumber::ShiftY => DatumNumber::ShiftY,
        wit::DatumNumber::TiltX => DatumNumber::TiltX,
        wit::DatumNumber::TiltY => DatumNumber::TiltY,
        wit::DatumNumber::Turn => DatumNumber::Turn,
        wit::DatumNumber::At(axis) => DatumNumber::At(axis3_in(axis)),
        wit::DatumNumber::Direction(axis) => DatumNumber::Direction(axis3_in(axis)),
    }
}

fn pattern_field_out(field: PatternField) -> wit::PatternField {
    match field {
        PatternField::Count => wit::PatternField::Count,
        PatternField::SecondCount => wit::PatternField::SecondCount,
        PatternField::Spacing => wit::PatternField::Spacing,
        PatternField::Angle => wit::PatternField::Angle,
        PatternField::SecondSpacing => wit::PatternField::SecondSpacing,
        PatternField::SecondAngle => wit::PatternField::SecondAngle,
        PatternField::TotalAngle => wit::PatternField::TotalAngle,
    }
}

fn pattern_field_in(field: wit::PatternField) -> PatternField {
    match field {
        wit::PatternField::Count => PatternField::Count,
        wit::PatternField::SecondCount => PatternField::SecondCount,
        wit::PatternField::Spacing => PatternField::Spacing,
        wit::PatternField::Angle => PatternField::Angle,
        wit::PatternField::SecondSpacing => PatternField::SecondSpacing,
        wit::PatternField::SecondAngle => PatternField::SecondAngle,
        wit::PatternField::TotalAngle => PatternField::TotalAngle,
    }
}

/// Where a value lives, as the package writes it; `None` for a number the package does not carry yet.
pub(crate) fn value_key_out(key: &ValueKey) -> Option<wit::ValueKey> {
    Some(match key.clone() {
        ValueKey::Param(param) => wit::ValueKey::Param(wit::ParamId { raw: param.raw() }),
        ValueKey::Dimension(value) => wit::ValueKey::Dimension(wit::DimensionValue {
            sketch: wit::SketchId { raw: value.sketch.raw() },
            constraint: wit::ConstraintId { raw: value.constraint.raw() },
        }),
        ValueKey::Feature(value) => wit::ValueKey::Feature(wit::FeatureValue {
            node: wit::NodeId { raw: value.node.raw() },
            field: feature_field_out(value.field)?,
        }),
        ValueKey::Datum(value) => wit::ValueKey::Datum(match value {
            DatumValue::Plane { datum, field } => wit::DatumValue {
                datum: wit::DatumRef::Plane(wit::PlaneId { raw: datum.raw() }),
                field: datum_number_out(field),
            },
            DatumValue::Point { datum, field } => wit::DatumValue {
                datum: wit::DatumRef::Point(wit::PointId { raw: datum.raw() }),
                field: datum_number_out(field),
            },
            DatumValue::Axis { datum, field } => wit::DatumValue {
                datum: wit::DatumRef::Axis(wit::AxisId { raw: datum.raw() }),
                field: datum_number_out(field),
            },
        }),
        ValueKey::Joint(value) => wit::ValueKey::Joint(wit::JointValue {
            joint: wit::JointId { raw: value.joint.raw() },
            slot: joint_slot_out(value.slot),
            role: slot_role_out(value.role),
        }),
        ValueKey::Connector(value) => wit::ValueKey::Connector(wit::ConnectorValue {
            connector: wit::ConnectorId { raw: value.connector.raw() },
            field: match value.field {
                ConnectorField::Turn => wit::ConnectorField::Turn,
                ConnectorField::Offset(axis) => wit::ConnectorField::Offset(axis3_out(axis)),
            },
        }),
        ValueKey::Relation(relation) => wit::ValueKey::Relation(wit::RelationId { raw: relation.raw() }),
        ValueKey::SketchItem(value) => wit::ValueKey::SketchItem(wit::SketchItemValue {
            sketch: wit::SketchId { raw: value.sketch.raw() },
            item: match value.item {
                SketchItem::Pattern(number) => wit::SketchItem::Pattern(wit::PatternNumber {
                    pattern: wit::PatternId { raw: number.pattern.raw() },
                    field: pattern_field_out(number.field),
                }),
                SketchItem::TextHeight(text) => wit::SketchItem::TextHeight(wit::TextId { raw: text.raw() }),
                SketchItem::PolygonSides(figure) => wit::SketchItem::PolygonSides(wit::FigureId { raw: figure.raw() }),
                SketchItem::PolygonTurn(figure) => wit::SketchItem::PolygonTurn(wit::FigureId { raw: figure.raw() }),
                SketchItem::EllipseWidth(entity) => wit::SketchItem::EllipseWidth(wit::EntityId { raw: entity.raw() }),
                SketchItem::EllipseHeight(entity) => {
                    wit::SketchItem::EllipseHeight(wit::EntityId { raw: entity.raw() })
                }
                SketchItem::EllipseTurn(entity) => wit::SketchItem::EllipseTurn(wit::EntityId { raw: entity.raw() }),
            },
        }),
        ValueKey::CompPattern(value) => wit::ValueKey::CompPattern(wit::CompPatternValue {
            pattern: wit::CompPatternId { raw: value.pattern.raw() },
            field: match value.field {
                CompPatternField::Count(direction) => wit::CompPatternField::Count(direction_out(direction)),
                CompPatternField::Step(direction) => wit::CompPatternField::Step(direction_out(direction)),
                CompPatternField::Angle => return None,
            },
        }),
    })
}

/// Where a value a plugin names lives.
pub(crate) fn value_key_in(key: &wit::ValueKey) -> Option<ValueKey> {
    Some(match key {
        wit::ValueKey::Param(param) => ValueKey::Param(id(param.raw)?),
        wit::ValueKey::Dimension(value) => {
            ValueKey::Dimension(DimensionValue { sketch: id(value.sketch.raw)?, constraint: id(value.constraint.raw)? })
        }
        wit::ValueKey::Feature(value) => {
            ValueKey::Feature(FeatureValue { node: id(value.node.raw)?, field: feature_field_in(value.field) })
        }
        wit::ValueKey::Datum(value) => {
            let field = datum_number_in(value.field);
            ValueKey::Datum(match value.datum {
                wit::DatumRef::Plane(datum) => DatumValue::Plane { datum: id(datum.raw)?, field },
                wit::DatumRef::Point(datum) => DatumValue::Point { datum: id(datum.raw)?, field },
                wit::DatumRef::Axis(datum) => DatumValue::Axis { datum: id(datum.raw)?, field },
            })
        }
        wit::ValueKey::Joint(value) => ValueKey::Joint(JointValue {
            joint: id(value.joint.raw)?,
            slot: joint_slot_in(value.slot),
            role: slot_role_in(value.role),
        }),
        wit::ValueKey::Connector(value) => ValueKey::Connector(ConnectorValue {
            connector: id(value.connector.raw)?,
            field: match value.field {
                wit::ConnectorField::Turn => ConnectorField::Turn,
                wit::ConnectorField::Offset(axis) => ConnectorField::Offset(axis3_in(axis)),
            },
        }),
        wit::ValueKey::Relation(relation) => ValueKey::Relation(id(relation.raw)?),
        wit::ValueKey::SketchItem(value) => ValueKey::SketchItem(SketchItemValue {
            sketch: id(value.sketch.raw)?,
            item: match value.item {
                wit::SketchItem::Pattern(number) => SketchItem::Pattern(PatternNumber {
                    pattern: id(number.pattern.raw)?,
                    field: pattern_field_in(number.field),
                }),
                wit::SketchItem::TextHeight(text) => SketchItem::TextHeight(id(text.raw)?),
                wit::SketchItem::PolygonSides(figure) => SketchItem::PolygonSides(id(figure.raw)?),
                wit::SketchItem::PolygonTurn(figure) => SketchItem::PolygonTurn(id(figure.raw)?),
                wit::SketchItem::EllipseWidth(entity) => SketchItem::EllipseWidth(id(entity.raw)?),
                wit::SketchItem::EllipseHeight(entity) => SketchItem::EllipseHeight(id(entity.raw)?),
                wit::SketchItem::EllipseTurn(entity) => SketchItem::EllipseTurn(id(entity.raw)?),
            },
        }),
        wit::ValueKey::CompPattern(value) => ValueKey::CompPattern(CompPatternValue {
            pattern: id(value.pattern.raw)?,
            field: match value.field {
                wit::CompPatternField::Count(direction) => CompPatternField::Count(direction_in(direction)),
                wit::CompPatternField::Step(direction) => CompPatternField::Step(direction_in(direction)),
            },
        }),
    })
}
