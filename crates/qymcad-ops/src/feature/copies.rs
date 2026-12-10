//! The behaviour of the kinds that copy, place or combine whole bodies (mirror, the arrays, the boolean of two bodies,
//! a rigid move, a piece made a part, the bodies a part takes from another part), of the kinds that bring a body from
//! a file or a mesh, and of the nodes that only hold a place in the order of building (a sketch, a datum, a pattern of
//! components).
//!
//! Spans kept from the documents: 1 to [`Limits::MAX_PATTERN_INSTANCES`] instances along one direction of an array and
//! the product of the directions up to it (a count typed into a field stops sooner, at [`Limits::MAX_PATTERN_ALONG`]);
//! a step up to [`LONGEST`] each way; a circular array filling 1 to 360 deg; a move up to [`LONGEST`] each way and a
//! whole turn each way; a mesh made lighter within 0 to 10 mm; a recognition tolerance factor of 0.1 to 1000 and a
//! sharp edge of 5 to 90 deg. A file read at a scale from 1e-4 to 1e4: a file written in metres is taken at 1000, one
//! in micrometres at 0.001.

use qymcad_doc::{
    AnyId, ArrayDirection, ArrayRow, ArrayStep, Axis3, AxisRec, BodyBooleanFeature, BodyOp, CircularArrayFeature,
    CompPatternRec, ComponentKind, ComponentRec, DocView, FeatureField, FeatureKind, Id, ImportFeature,
    InstanceFeature, LinearArrayFeature, MeshPieceFeature, MeshRecognisedFeature, MeshSolidFeature, MirrorFeature,
    MirrorKeeps, MirrorPartFeature, MoveBy, MoveFeature, PieceFeature, PlaneRec, PointRec, Refusal, RowStep, SketchRec,
    ToolMet, XyzValues,
};
use qymcad_kernel_port::Intent;
use qymcad_math::tol;
use qymcad_phrase::{Arg, Key, Measure, Phrase, Precision, key};
use qymcad_value::{Limits, ZeroRule};

use super::FeatureBehaviour;
use super::table::{Declared, LONGEST, Number, Read, Span, Takes, angle, count, declared, factor, listed, offset};
use crate::{Cost, DerivedFacts};

/// The most instances a document holds along one direction of a pattern of bodies: the bound of a pattern of a
/// sketch and of components alike ([`Limits::MAX_PATTERN_INSTANCES`]), the product of the directions bounded by it on
/// top; a count typed into a field stops sooner ([`Limits::MAX_PATTERN_ALONG`]).
fn along() -> Span {
    Span { min: 1.0, max: f64::from(Limits::MAX_PATTERN_INSTANCES) }
}

/// The angle a circular array fills.
const FILL: Span = Span { min: 1.0, max: 360.0 };

/// A turn of a move, one whole turn each way.
const TURN_EACH_WAY: Span = Span::both_ways(360.0);

/// The scale a file is read at.
const FILE_SCALE: Span = Span { min: 1e-4, max: 1e4 };

/// The deviation a mesh is made lighter within; zero keeps every triangle.
const SIMPLIFY: Span = Span { min: 0.0, max: 10.0 };

/// The factor on the distance a corner may lie from its recognised surface.
const RECOGNISE: Span = Span { min: 0.1, max: 1000.0 };

/// The angle between neighbouring triangles above which their edge is sharp.
const SHARP: Span = Span { min: 5.0, max: 90.0 };

/// What a field of a linear array takes: a count and a step of each of its three directions, the step a vector or
/// a length along an edge.
pub(super) fn linear_array_takes(field: FeatureField) -> Option<Takes> {
    if matches!(field, FeatureField::Count(_)) {
        Some(count(along()))
    } else {
        matches!(field, FeatureField::Step(_) | FeatureField::StepAlong(_)).then_some(offset(Span::both_ways(LONGEST)))
    }
}

/// What a field of a circular array takes: its one count and the angle it fills.
pub(super) fn circular_array_takes(field: FeatureField) -> Option<Takes> {
    if field == FeatureField::Count(ArrayDirection::First) {
        Some(count(along()))
    } else {
        (field == FeatureField::Angle).then_some(angle(FILL, ZeroRule::Refused))
    }
}

/// What a field of a rigid move takes: a shift and a turn about each axis.
pub(super) fn move_takes(field: FeatureField) -> Option<Takes> {
    if matches!(field, FeatureField::Move(_)) {
        Some(offset(Span::both_ways(LONGEST)))
    } else {
        matches!(field, FeatureField::Turn(_)).then_some(angle(TURN_EACH_WAY, ZeroRule::Takes))
    }
}

/// What a field of a body read from a file (an exact solid or a piece of a mesh) takes: the scale it is read at.
pub(super) fn file_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Scale).then_some(factor(FILE_SCALE))
}

/// What a field of a mesh made a solid takes.
pub(super) fn mesh_solid_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Simplify).then_some(offset(SIMPLIFY))
}

/// What a field of a mesh recognised into faces takes.
pub(super) fn recognised_takes(field: FeatureField) -> Option<Takes> {
    let own = [
        Declared { field: FeatureField::RecogniseTolerance, takes: factor(RECOGNISE) },
        Declared { field: FeatureField::SharpAngle, takes: angle(SHARP, ZeroRule::Refused) },
        Declared { field: FeatureField::Simplify, takes: offset(SIMPLIFY) },
    ];
    declared(&own, field)
}

impl FeatureBehaviour for MirrorFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        // a mirror that keeps the original is judged by its faces, as a union is: a body mirrored onto itself stands
        // built and holds what it held; a mirror of features keeps its body always
        if !self.features.is_empty() {
            return Some(Intent::ChangesFaces);
        }
        Some(match self.keeps {
            // the image made a new body is placed, as the image alone is: its source stands on untouched
            MirrorKeeps::Image | MirrorKeeps::Apart => Intent::Places,
            MirrorKeeps::Both => Intent::ChangesFaces,
        })
    }
}

/// What a pattern of a body is judged by: its faces, as a union is - a copy laid on the source (a ring of two copies
/// over 360 deg) stands built and the body holds what it held.
const PATTERN_INTENT: Intent = Intent::ChangesFaces;

/// The captions of the numbers of one direction of a linear array.
struct RowLabels {
    count: Key,
    x: Key,
    y: Key,
    z: Key,
    along: Key,
}

impl FeatureBehaviour for LinearArrayFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        let mut numbers = row_numbers(
            ArrayDirection::First,
            &self.first,
            &RowLabels {
                count: key!("cmd-copies"),
                x: key!("f-step-x"),
                y: key!("f-step-y"),
                z: key!("f-step-z"),
                along: key!("f-step-along"),
            },
        );
        numbers.extend(row_numbers(
            ArrayDirection::Second,
            &self.second,
            &RowLabels {
                count: key!("f-copies2"),
                x: key!("f-step2-x"),
                y: key!("f-step2-y"),
                z: key!("f-step2-z"),
                along: key!("f-step2-along"),
            },
        ));
        numbers.extend(row_numbers(
            ArrayDirection::Third,
            &self.third,
            &RowLabels {
                count: key!("f-copies3"),
                x: key!("f-step3-x"),
                y: key!("f-step3-y"),
                z: key!("f-step3-z"),
                along: key!("f-step3-along"),
            },
        ));
        numbers
    }

    /// A used direction steps somewhere, and the instances of all directions together make a pattern the program
    /// builds: more than one, at most [`Limits::MAX_PATTERN_INSTANCES`]. Reported behaviour: a pattern of one copy
    /// stood green and changed nothing; a count multiplied in 32 bits wrapped to zero.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        let mut total = 1.0;
        let rows = [
            (ArrayDirection::First, &self.first),
            (ArrayDirection::Second, &self.second),
            (ArrayDirection::Third, &self.third),
        ];
        for (direction, row) in rows {
            let along = read.get(FeatureField::Count(direction))?;
            total *= along;
            let zero = |field| read.get(field).is_some_and(|s: f64| s.abs() <= tol::VALUE);
            let still = match &row.step {
                RowStep::Vector(_) => {
                    Axis3::ALL.into_iter().all(|axis| zero(FeatureField::Step(ArrayStep { direction, axis })))
                }
                RowStep::AlongEdge(_) => zero(FeatureField::StepAlong(direction)),
            };
            if along > 1.0 && still {
                return Some(read.refuse_at(FeatureField::Count(direction), Phrase::new(key!("array-step-zero"))));
            }
        }
        pattern_size(read, total)
    }

    fn intent(&self) -> Option<Intent> {
        Some(PATTERN_INTENT)
    }
}

impl FeatureBehaviour for CircularArrayFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![
            listed(circular_array_takes, FeatureField::Count(ArrayDirection::First), key!("cmd-copies"), &self.count),
            listed(circular_array_takes, FeatureField::Angle, key!("f-angle"), &self.angle),
        ]
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        pattern_size(read, read.get(FeatureField::Count(ArrayDirection::First))?)
    }

    fn intent(&self) -> Option<Intent> {
        Some(PATTERN_INTENT)
    }
}

impl FeatureBehaviour for BodyBooleanFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    /// A boolean of a body with itself changes nothing.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        (self.base == self.tool).then(|| read.refuse(Phrase::new(key!("feature-same-body-twice"))))
    }

    /// A union is judged by its faces only: it stands built whatever it adds, as the released program let it (its
    /// boolean of bodies refused only a cut that removed nothing and an intersection with nothing in common; measured
    /// on its crates, a block 10 x 10 x 5 inside a block 40 x 30 x 10 united into the 12 000 mm^3 of the base, green).
    fn intent(&self) -> Option<Intent> {
        Some(match self.op {
            BodyOp::Cut => Intent::RemovesVolumeInside,
            BodyOp::Union => Intent::ChangesFaces,
            BodyOp::Intersect => Intent::KeepsVolumeInside,
        })
    }
}

/// What a boolean is written from: the document as it stands, the derived data that place its components, the part it
/// builds, its kind as asked, and its kind before the change (none for a boolean made anew).
pub(super) struct BooleanWrite<'a> {
    pub(super) view: DocView<'a>,
    pub(super) facts: &'a dyn DerivedFacts,
    pub(super) part: Id<ComponentRec>,
    pub(super) kind: FeatureKind,
    pub(super) before: Option<&'a FeatureKind>,
}

/// THE TOOL OF A BOOLEAN HELD WHERE IT IS SEEN: a tool of another part, taken in context, is met from now on where
/// that part is seen as the boolean is made, so moving that part later leaves the boolean in this part as it was made;
/// a change that keeps the tool keeps where it was held. A tool of the part itself is met where it stands; any other
/// kind is written as asked. Reported behaviour: a cut by a body of another part broke once that part was moved away.
///
/// # Errors
///
/// The tool is gone, or a part cannot be placed in the world.
pub(super) fn held_where_seen(write: BooleanWrite<'_>) -> Result<FeatureKind, Refusal> {
    let BooleanWrite { view, facts, part, kind, before } = write;
    let FeatureKind::BodyBoolean(mut boolean) = kind else { return Ok(kind) };
    let tool_part = view
        .node(boolean.tool.node)
        .map(|node| node.part)
        .ok_or_else(|| Refusal::gone(AnyId::Node(boolean.tool.node)))?;
    let kept = match before {
        Some(FeatureKind::BodyBoolean(was)) if was.tool == boolean.tool && !was.met.is_in_part() => Some(was.met),
        Some(_) | None => None,
    };
    boolean.met = if tool_part == part {
        ToolMet::InPart
    } else if let Some(met) = kept {
        met
    } else {
        let carry = qymcad_doc::Carry { from: tool_part, into: part };
        ToolMet::Held { carry: crate::seen::seen_carry(view, facts, carry)? }
    };
    Ok(FeatureKind::BodyBoolean(boolean))
}

impl FeatureBehaviour for MoveFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        move_numbers(&self.by)
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::Places)
    }
}

impl FeatureBehaviour for PieceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    /// A piece is made a part of its own from a body of another part; read in its own part it would be the body it
    /// already is.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        let owner = read.view.node(self.source.node)?.part;
        (owner == read.part).then(|| read.refuse(Phrase::new(key!("piece-of-own-part"))))
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::Places)
    }
}

impl FeatureBehaviour for MirrorPartFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        other_part(read, self.source)
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::Places)
    }
}

impl FeatureBehaviour for InstanceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        other_part(read, self.source)
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::Places)
    }
}

impl FeatureBehaviour for ImportFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(file_takes, FeatureField::Scale, key!("f-scale"), &self.scale)]
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for MeshPieceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(file_takes, FeatureField::Scale, key!("f-scale"), &self.scale)]
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for MeshSolidFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(mesh_solid_takes, FeatureField::Simplify, key!("f-recognise-simplify"), &self.simplify)]
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for MeshRecognisedFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![
            listed(recognised_takes, FeatureField::RecogniseTolerance, key!("f-recognise-tol"), &self.tolerance),
            listed(recognised_takes, FeatureField::SharpAngle, key!("f-recognise-sharp"), &self.sharp),
            listed(recognised_takes, FeatureField::Simplify, key!("f-recognise-simplify"), &self.simplify),
        ]
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

/// A node that holds a sketch in the order of building: no number of its own, no body.
impl FeatureBehaviour for Id<SketchRec> {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        None
    }

    fn cost(&self) -> Cost {
        Cost::Light
    }
}

/// A node that holds a datum plane: its numbers are the plane's own.
impl FeatureBehaviour for Id<PlaneRec> {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        None
    }

    fn cost(&self) -> Cost {
        Cost::Light
    }
}

/// A node that holds a datum point: its numbers are the point's own.
impl FeatureBehaviour for Id<PointRec> {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        None
    }

    fn cost(&self) -> Cost {
        Cost::Light
    }
}

/// A node that holds a datum axis: its numbers are the axis's own.
impl FeatureBehaviour for Id<AxisRec> {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        None
    }

    fn cost(&self) -> Cost {
        Cost::Light
    }
}

/// A node that holds a pattern of components: its numbers are the pattern's own, its copies are components.
impl FeatureBehaviour for Id<CompPatternRec> {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        None
    }
}

/// The six numbers of a rigid move.
pub(crate) fn move_numbers(by: &MoveBy) -> Vec<Number<'_>> {
    let mut numbers = xyz_numbers(&by.shift, FeatureField::Move, &MoveLabels::SHIFT);
    numbers.extend(xyz_numbers(&by.turn, FeatureField::Turn, &MoveLabels::TURN));
    numbers
}

/// The captions of three numbers along X, Y and Z.
struct MoveLabels {
    x: Key,
    y: Key,
    z: Key,
}

impl MoveLabels {
    /// The shift of a move.
    const SHIFT: MoveLabels = MoveLabels { x: key!("f-move-x"), y: key!("f-move-y"), z: key!("f-move-z") };
    /// The turns of a move.
    const TURN: MoveLabels = MoveLabels { x: key!("f-turn-x"), y: key!("f-turn-y"), z: key!("f-turn-z") };
}

/// Three numbers of a move along X, Y and Z, each under `field` of its axis, taking what [`move_takes`] says.
fn xyz_numbers<'v>(values: &'v XyzValues, field: fn(Axis3) -> FeatureField, labels: &MoveLabels) -> Vec<Number<'v>> {
    vec![
        listed(move_takes, field(Axis3::X), labels.x, &values.x),
        listed(move_takes, field(Axis3::Y), labels.y, &values.y),
        listed(move_takes, field(Axis3::Z), labels.z, &values.z),
    ]
}

/// The count and the step of one direction of a linear array: three numbers of a vector, or one length along an edge.
fn row_numbers<'v>(direction: ArrayDirection, row: &'v ArrayRow, labels: &RowLabels) -> Vec<Number<'v>> {
    let count = listed(linear_array_takes, FeatureField::Count(direction), labels.count, &row.count);
    match &row.step {
        RowStep::Vector(step) => {
            let along = |axis| FeatureField::Step(ArrayStep { direction, axis });
            vec![
                count,
                listed(linear_array_takes, along(Axis3::X), labels.x, &step.x),
                listed(linear_array_takes, along(Axis3::Y), labels.y, &step.y),
                listed(linear_array_takes, along(Axis3::Z), labels.z, &step.z),
            ]
        }
        RowStep::AlongEdge(edge) => {
            vec![count, listed(linear_array_takes, FeatureField::StepAlong(direction), labels.along, &edge.length)]
        }
    }
}

/// A pattern of `total` instances is one the program builds: more than one (one is the body alone), at most
/// [`Limits::MAX_PATTERN_INSTANCES`].
fn pattern_size(read: &Read<'_>, total: f64) -> Option<Refusal> {
    let limit = Limits::MAX_PATTERN_INSTANCES;
    if total > f64::from(limit) {
        return Some(
            read.refuse(
                Phrase::new(key!("pattern-too-large"))
                    .with("asked", Arg::Number(Measure { value: total, precision: Precision::Whole }))
                    .with("limit", Arg::count(limit)),
            ),
        );
    }
    (total < 2.0).then(|| read.refuse(Phrase::new(key!("array-of-one"))))
}

/// The body of a part taken from another part: the source is a part, and not the node's own.
fn other_part(read: &Read<'_>, source: Id<ComponentRec>) -> Option<Refusal> {
    let component = read.view.component(source)?;
    if component.kind != ComponentKind::Part {
        return Some(read.refuse(Phrase::new(key!("feature-source-not-part"))));
    }
    (source == read.part).then(|| read.refuse(Phrase::new(key!("feature-source-own-part"))))
}
