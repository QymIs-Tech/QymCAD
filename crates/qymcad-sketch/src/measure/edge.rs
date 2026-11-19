//! The dimension on a body edge: a grey edge of a body clicked with the dimension tool is projected into the sketch as
//! construction that follows its body and the dimension laid on the curve it gives, in one step and one undo
//! ([`qymcad_ops::DimensionOnEdge`]). Alone the edge gives its size (a line's length, by where the label is put, a
//! circle's diameter, an arc's radius) or, by the tool's mode, its arc length; with a point or a curve of the sketch,
//! the distance between them or the gap to its edge; with a second edge, the distance between the two, both projected
//! in the one step ([`EdgeMeasure::FromEdge`]). The one job owned here: what an edge picked measures, and the request
//! and the value offered for it.
//!
//! The size and the arc length of a curve that follows its body hold nothing of their own (the body holds them), so
//! they are laid as references showing what they measure, as a dimension the sketch holds already is kept; a distance
//! the bodies hold already (between two edges that both follow their body) is laid as a reference too, by the rank the
//! operation judges it by. The plate says so before Apply, from the same judgement
//! ([`qymcad_ops::edge_dimension_laid_as`]).

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, ConstraintKind, DimMode, DistanceAxis, EdgeEnd, EdgeSide, ItemRef, SketchRec, ValueInput};
use qymcad_math::Point2;
use qymcad_ops::{
    AddDimension, DimensionOnEdge, EdgeGap, EdgeMeasure, EdgeRef, HeldSize, OpRequest, ProjSource, SketchOp,
    edge_dimension_laid_as,
};
use qymcad_tool::{Derived, Draft, Product, ToolRead, ToolState, Wanted};

use super::dim::Measures;
use super::geometry::{self, axis_by_place};
use super::picked::edge_end;
use super::shared::{Held, Sheet};
use super::value::{Repeat, ValueKeys, mode_of, offered, repeat_note};

/// The value a distance is judged with where the curves alone do not tell what it measures (the gap between an axis
/// and an ellipse): whether the bodies hold a distance is a judgement of rank, which no value changes, and a value the
/// geometry cannot take is refused by the check, which is the answer "not held" too.
const STAND_IN_MM: f64 = 1.0;

/// A dimension on a body edge the picks make: the edge, what is measured of the curve it lays, where its label is put.
pub(super) struct OnEdge {
    /// The edge.
    pub(super) edge: EdgeRef,
    /// What is measured of the curve it lays.
    pub(super) measure: EdgeMeasure,
    /// Where its label is put, when a place was clicked.
    pub(super) place: Option<Point2>,
}

/// The curve the edge lays in the open sketch, as the derived data has it; `None` before the body is built.
pub(super) fn laid_curve(read: &ToolRead<'_>, sheet: Sheet<'_>, edge: &EdgeRef) -> Option<Curve> {
    let projected = read.facts.edges_in_sketch(sheet.rec().id, &ProjSource::Edges(vec![edge.clone()]))?;
    projected.into_iter().next().map(|edge| edge.curve)
}

/// What an edge picked alone measures by the mode: its size (a line's length the way the label's place says), its
/// arc length; `None` for a mode that needs a second pick, or a curve that has no such measure. An edge whose curve
/// is not known yet is taken: the operation's check judges it.
pub(super) fn alone(curve: Option<&Curve>, measures: Measures, place: Option<Point2>) -> Option<EdgeMeasure> {
    match measures {
        Measures::Distance => {
            let axis = curve.and_then(geometry::edge_line).map_or(DistanceAxis::Aligned, |l| axis_by_place(l, place));
            let sized = curve.is_none_or(geometry::edge_sized);
            sized.then_some(EdgeMeasure::Size(axis))
        }
        Measures::ArcLength => curve.is_none_or(geometry::edge_arc).then_some(EdgeMeasure::ArcLength),
        Measures::EdgeDistance => None,
    }
}

/// What an edge picked with `other`, a pick of the sketch, measures by the mode: the distance from `other` to it, or
/// the gap from its near edge to `other` (a point or the edge of a circle) for a round edge.
pub(super) fn with(other: Held, curve: Option<&Curve>, measures: Measures) -> Option<EdgeMeasure> {
    match measures {
        Measures::Distance => other.curve().map(EdgeMeasure::From),
        Measures::EdgeDistance => {
            let round = curve.is_none_or(geometry::edge_round);
            let other = edge_end(other)?;
            round.then_some(EdgeMeasure::Gap(EdgeGap { own: EdgeSide::Near, other }))
        }
        Measures::ArcLength => None,
    }
}

/// Whether the measure is laid driving: the size and the arc length of a curve its body holds are references; a
/// distance or a gap to the sketch's own geometry drives it, unless the switch lays it as a reference.
fn mode(state: &ToolState, keys: &ValueKeys<'_>, measure: &EdgeMeasure) -> DimMode {
    match measure {
        EdgeMeasure::Size(_) | EdgeMeasure::ArcLength => DimMode::Driven,
        EdgeMeasure::From(_) | EdgeMeasure::FromEdge(_) | EdgeMeasure::Gap(_) => {
            mode_of(state, keys.reference, Repeat::No)
        }
    }
}

/// THE EDGE DISTANCE OF WHAT IS SELECTED, LAID AT ONCE, as the released menu laid it (`sketch_context_menu`: the
/// gap measured as the sketch stands, driving, its label at its own place, `finish_dim`): two ends in the order
/// picked, a point at itself and a circle or an arc at its edge nearer the other end, at least one of them round.
/// `None` for anything else, the menu's item then greyed. A gap the others hold already is laid as a reference, as the
/// tool lays one.
pub(crate) fn gap_at_once(sketch: &SketchRec, picked: &[ItemRef]) -> Option<OpRequest> {
    let end = |item: &ItemRef| match item {
        ItemRef::Record(AnyId::SketchPoint(point)) if sketch.points.contains(*point) => {
            Some(EdgeEnd { centre: *point, side: EdgeSide::Centre })
        }
        ItemRef::Record(AnyId::Entity(curve)) => {
            sketch.entities.get(*curve)?.kind.round_centre().map(|centre| EdgeEnd { centre, side: EdgeSide::Near })
        }
        ItemRef::Record(_) | ItemRef::Body(_) => None,
    };
    let [first, second] = picked else { return None };
    let (first, second) = (end(first)?, end(second)?);
    if first.side == EdgeSide::Centre && second.side == EdgeSide::Centre {
        return None;
    }
    let sheet = Sheet::of(sketch);
    let kind = ConstraintKind::EdgeDistance { first, second };
    let number = geometry::measured(sheet, &kind)?;
    Some(OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch: sketch.id,
        label: geometry::label(sheet, &kind, None),
        kind,
        value: ValueInput::Literal(number),
        mode: DimMode::Driving,
        name: None,
        if_held: HeldSize::Reference,
    })))
}

/// The value and the mode a dimension on a body edge is asked with.
struct Asked {
    /// The value.
    value: ValueInput,
    /// Driving or a reference.
    mode: DimMode,
}

/// The request of the dimension on a body edge `on` asked as `asked`: a driving one the bodies hold already laid as a
/// reference showing what it measures, as the dimension tool lays one on the sketch's own geometry.
fn request_of(read: &ToolRead<'_>, sheet: Sheet<'_>, on: &OnEdge, asked: Asked) -> DimensionOnEdge {
    DimensionOnEdge {
        sketch: sheet.rec().id,
        edge: on.edge.clone(),
        measure: on.measure.clone(),
        value: asked.value,
        mode: asked.mode,
        if_held: HeldSize::Reference,
        label: geometry::edge_label(laid_curve(read, sheet, &on.edge).as_ref(), &on.measure, on.place),
        name: None,
    }
}

/// The request of a dimension on a body edge, or what it still waits for.
pub(super) fn draft(state: &ToolState, read: &ToolRead<'_>, keys: &ValueKeys<'_>, on: &OnEdge) -> Draft {
    let waiting = || Draft::Waiting(Wanted::Field(keys.value.clone()));
    let Some(sheet) = Sheet::open(read) else { return waiting() };
    let Some(input) = state.input(keys.value) else { return waiting() };
    let asked = Asked { value: input.clone(), mode: mode(state, keys, &on.measure) };
    let request = OpRequest::Sketch(SketchOp::DimensionOnEdge(request_of(read, sheet, on, asked)));
    Draft::Ready(Product::Operation(Box::new(request)))
}

/// Whether a driving dimension of `number` on the edge would be laid as a reference: the judgement of the write, run
/// on a scratch copy with the edge projected ([`edge_dimension_laid_as`]); `false` where the check refuses it (the
/// field says that refusal).
fn held(read: &ToolRead<'_>, sheet: Sheet<'_>, on: &OnEdge, number: f64) -> bool {
    let asked = Asked { value: ValueInput::Literal(number), mode: DimMode::Driving };
    let request = request_of(read, sheet, on, asked);
    let ctx = read.checking();
    edge_dimension_laid_as(&ctx, &request) == Ok(DimMode::Driven)
}

/// What two edges picked measure by the mode: the distance between the curves they lay; `None` for the same edge
/// twice, which measures nothing, or a mode that does not measure between two curves.
pub(super) fn between_edges(edges: TwoEdges<'_>, measures: Measures) -> Option<EdgeMeasure> {
    match measures {
        Measures::Distance => {
            (edges.first != edges.second).then(|| EdgeMeasure::FromEdge(Box::new(edges.second.clone())))
        }
        Measures::ArcLength | Measures::EdgeDistance => None,
    }
}

/// Two body edges picked, in the order picked.
#[derive(Clone, Copy)]
pub(super) struct TwoEdges<'e> {
    /// The first.
    pub(super) first: &'e EdgeRef,
    /// The second.
    pub(super) second: &'e EdgeRef,
}

/// What the field offers for a dimension on a body edge: what the curve the edge lays measures, and the distance to
/// the curve a second edge lays; and on the plate, before Apply, that it is laid as a reference where the bodies hold
/// what it measures (the size of the curve, the distance between two edges), by the judgement its write lays it by.
pub(super) fn measured_default(read: &ToolRead<'_>, keys: &ValueKeys<'_>, on: &OnEdge) -> Derived {
    let Some(sheet) = Sheet::open(read) else { return offered(keys.value, None, Vec::new()) };
    let number = laid_curve(read, sheet, &on.edge).and_then(|curve| match &on.measure {
        EdgeMeasure::FromEdge(second) => {
            let other = laid_curve(read, sheet, second)?;
            geometry::edges_gap(sheet, geometry::LaidEdges { first: &curve, second: &other })
        }
        EdgeMeasure::Size(_) | EdgeMeasure::ArcLength | EdgeMeasure::From(_) | EdgeMeasure::Gap(_) => {
            geometry::edge_measured(sheet, &curve, &on.measure)
        }
    });
    let reference = match &on.measure {
        // The size and the arc length of a curve its body holds are always laid as references ([`mode`]), whatever
        // a driving one would be judged.
        EdgeMeasure::Size(_) | EdgeMeasure::ArcLength => number.is_some(),
        EdgeMeasure::From(_) | EdgeMeasure::FromEdge(_) | EdgeMeasure::Gap(_) => {
            held(read, sheet, on, number.unwrap_or(STAND_IN_MM))
        }
    };
    let says = if reference { vec![repeat_note()] } else { Vec::new() };
    offered(keys.value, number, says)
}
