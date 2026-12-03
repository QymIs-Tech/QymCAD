//! The touch-ups of what a sketch has laid already: a reference point made on a curve ([`ReferencePoint`]), a
//! dimension switched to measure its geometry another way ([`SwitchDimension`]), a note moved ([`MoveNote`]), the
//! tangent of a node of a spline set ([`NodeTangent`]), and the close points of curves stitched ([`Stitch`]). The one
//! job owned here besides their checks and writes: the point a reference place holds already
//! ([`reference_point`]), which a tool lays its dimension on instead of making a second one.

use qymcad_doc::{
    AnyId, ArriveTangent, ConstraintKind, DimensionValue, DocView, EdgeSide, Edit, EntityKind, Id, LeaveTangent,
    LinePoints, Refusal, RefusalPlace, RoundSize, SketchPointRec, SketchRec, StoreEdit, ValueInput, ValueKey,
    set_value,
};
use qymcad_math::{Point2, Vec2, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::Formula;

use super::merge::weld_within;
use super::refusals as r;
use super::work::Work;
use crate::assembly::{HoldAfter, hold_edge_refs};
use crate::operation::said;
use crate::remove::{deletion, remove_all};
use crate::{
    Applied, Cascade, DimSwitch, MoveNote, MoveSketch, NodeTangent, QuadrantSide, Reference, ReferencePoint, Specs,
    Stitch, SwitchDimension, TangentGiven, TrialProbe,
};

/// Where a reference place stands on its curve, and how a point there is held.
struct Place {
    /// Where.
    at: Point2,
    /// What holds a point there.
    holds: Hold,
}

/// How a reference point is held at its place.
#[derive(Clone, Copy)]
enum Hold {
    /// On the middle of a line.
    MiddleOfLine(LinePoints),
    /// On the middle of an arc.
    MiddleOfArc(qymcad_doc::ArcPoints),
    /// On the circle about `centre`, level with the centre.
    Level(Id<SketchPointRec>),
    /// On the circle about `centre`, upright of the centre.
    Upright(Id<SketchPointRec>),
}

impl Hold {
    /// The constraints that hold `point` at the place.
    fn ties(self, point: Id<SketchPointRec>) -> Vec<ConstraintKind> {
        match self {
            Hold::MiddleOfLine(of) => vec![ConstraintKind::Midpoint { point, of }],
            Hold::MiddleOfArc(of) => vec![ConstraintKind::MidpointOnArc { point, of }],
            Hold::Level(centre) => vec![
                ConstraintKind::PointOnCircle { point, centre },
                ConstraintKind::Horizontal { first: centre, second: point },
            ],
            Hold::Upright(centre) => vec![
                ConstraintKind::PointOnCircle { point, centre },
                ConstraintKind::Vertical { first: centre, second: point },
            ],
        }
    }

    /// Whether `kind` is one of the constraints holding `point` at the place.
    fn holds(self, point: Id<SketchPointRec>, kind: &ConstraintKind) -> bool {
        match (self, kind) {
            (Hold::MiddleOfLine(line), ConstraintKind::Midpoint { point: p, of }) => {
                *p == point && (*of == line || (of.start == line.end && of.end == line.start))
            }
            (Hold::MiddleOfArc(arc), ConstraintKind::MidpointOnArc { point: p, of }) => *p == point && *of == arc,
            (Hold::Level(centre) | Hold::Upright(centre), ConstraintKind::PointOnCircle { point: p, centre: c }) => {
                *p == point && *c == centre
            }
            _ => false,
        }
    }
}

/// The place `at` names on its curve: the middle of a line or of an arc; a quadrant of a circle, or of an arc that
/// reaches it. `None` for a curve that has no such place (the middle of a circle, a quadrant of a line, a quadrant an
/// arc does not reach).
fn place_of(sketch: &SketchRec, at: Reference) -> Option<Place> {
    let curve_id = match at {
        Reference::Middle(curve) | Reference::Quadrant { curve, .. } => curve,
    };
    let entity = sketch.entities.get(curve_id)?;
    let curve = sketch.curve(entity)?;
    let point = |id: Id<SketchPointRec>| sketch.point_at(id);
    match (at, &entity.kind) {
        (Reference::Middle(_), EntityKind::Line(line)) => {
            Some(Place { at: point(line.start)?.lerp(point(line.end)?, 0.5), holds: Hold::MiddleOfLine(*line) })
        }
        (Reference::Middle(_), EntityKind::Arc(arc)) => {
            let range = curve.range();
            Some(Place { at: curve.at(f64::midpoint(range.from, range.to)), holds: Hold::MiddleOfArc(*arc) })
        }
        (Reference::Quadrant { side, .. }, EntityKind::Arc(_) | EntityKind::Circle { .. }) => {
            let centre = entity.kind.round_centre()?;
            let c = point(centre)?;
            let radius = match &entity.kind {
                EntityKind::Circle { radius, .. } => radius.mm,
                EntityKind::Arc(arc) => c.distance(point(arc.start)?),
                EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => return None,
            };
            let (way, holds) = match side {
                QuadrantSide::Right => (Vec2 { x: 1.0, y: 0.0 }, Hold::Level(centre)),
                QuadrantSide::Left => (Vec2 { x: -1.0, y: 0.0 }, Hold::Level(centre)),
                QuadrantSide::Top => (Vec2 { x: 0.0, y: 1.0 }, Hold::Upright(centre)),
                QuadrantSide::Bottom => (Vec2 { x: 0.0, y: -1.0 }, Hold::Upright(centre)),
            };
            let at = c + way * radius;
            // an arc that does not reach the quadrant has no point there
            (curve.nearest(at).point.distance(at) <= tol::SAME_POINT.mm).then_some(Place { at, holds })
        }
        (Reference::Middle(_) | Reference::Quadrant { .. }, _) => None,
    }
}

/// THE POINT a reference place holds already: a point of the sketch standing there and held there (on the middle of
/// the line or the arc by its midpoint constraint; on the circle at the quadrant). What a dimension or a constraint on
/// that place stands on instead of a point made a second time by [`crate::SketchOp::ReferencePoint`]. `None` where no
/// point is held there, or the curve has no such place.
#[must_use]
pub fn reference_point(sketch: &SketchRec, at: Reference) -> Option<Id<SketchPointRec>> {
    let place = place_of(sketch, at)?;
    sketch
        .points
        .iter()
        .filter(|p| p.at.distance(place.at) <= tol::SAME_POINT.mm)
        .map(|p| p.id)
        .find(|p| sketch.constraints.iter().any(|c| place.holds.holds(*p, &c.kind)))
}

/// The check of a reference point: the curve is there and has the place, and no point is held there already.
fn reference_refusal(sketch: &SketchRec, op: &ReferencePoint) -> Result<(), Refusal> {
    let curve = match op.at {
        Reference::Middle(curve) | Reference::Quadrant { curve, .. } => curve,
    };
    if !sketch.entities.contains(curve) {
        return Err(Refusal::gone(AnyId::Entity(curve)));
    }
    if place_of(sketch, op.at).is_none() {
        return Err(said(Phrase::new(key!("sketch-reference-no-place")), RefusalPlace::Record(AnyId::Entity(curve))));
    }
    match reference_point(sketch, op.at) {
        Some(point) => {
            Err(said(Phrase::new(key!("sketch-reference-held")), RefusalPlace::Record(AnyId::SketchPoint(point))))
        }
        None => Ok(()),
    }
}

/// Makes a reference point: a point at the place and the constraints that hold it there.
fn make_reference(edit: &mut Edit<'_>, op: &ReferencePoint) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    reference_refusal(&work.sketch, op)?;
    let place = place_of(&work.sketch, op.at).ok_or_else(r::no_size)?;
    let point = work.point_made(place.at, op.made)?;
    for tie in place.holds.ties(point) {
        work.constraint(tie)?;
    }
    work.close()
}

/// What a dimension switched becomes: its kind, and the value it is given.
struct Switched {
    /// The kind it measures now.
    kind: ConstraintKind,
    /// Its value now.
    value: ValueInput,
}

/// The dimension `op` switched, read off the sketch as it stands.
fn switched(sketch: &SketchRec, op: &SwitchDimension) -> Result<Switched, Refusal> {
    let held = sketch.constraints.get(op.constraint).ok_or_else(|| Refusal::gone(AnyId::Constraint(op.constraint)))?;
    let dimension = held.dimension().ok_or_else(|| r::not_a_dimension(op.constraint))?;
    let no_switch =
        || said(Phrase::new(key!("sketch-dimension-no-switch")), RefusalPlace::Record(AnyId::Constraint(held.id)));
    match (op.to, &held.kind) {
        (DimSwitch::Round(size), ConstraintKind::Diameter { centre, size: now }) if size != *now => {
            let factor = match size {
                RoundSize::Diameter => Factor::Double,
                RoundSize::Radius => Factor::Half,
            };
            let value = scaled(dimension.value.input(), factor).ok_or_else(no_switch)?;
            Ok(Switched { kind: ConstraintKind::Diameter { centre: *centre, size }, value })
        }
        (DimSwitch::Gap(sides), ConstraintKind::EdgeDistance { first, second }) => {
            if sides.first == EdgeSide::Centre && sides.second == EdgeSide::Centre {
                return Err(r::measures_nothing());
            }
            for centre in [first.centre, second.centre] {
                sketch.points.get(centre).ok_or_else(|| Refusal::gone(AnyId::SketchPoint(centre)))?;
            }
            let mut kind = held.kind.clone();
            if let ConstraintKind::EdgeDistance { first, second } = &mut kind {
                first.side = sides.first;
                second.side = sides.second;
            }
            // the gap the dimension measures with its new sides, read by its row as the solve holds it
            let measured = super::translate::dimension_measure(sketch, &[], &kind).ok_or_else(no_switch)?;
            Ok(Switched { kind, value: ValueInput::Literal(measured) })
        }
        (DimSwitch::Round(_) | DimSwitch::Gap(_), _) => Err(no_switch()),
    }
}

/// Twice or half a value.
#[derive(Clone, Copy)]
enum Factor {
    /// Twice: a radius made a diameter.
    Double,
    /// Half: a diameter made a radius.
    Half,
}

/// `input` scaled by `factor`: a number by arithmetic, a formula as a term of its own so the names it reads stay.
fn scaled(input: &ValueInput, factor: Factor) -> Option<ValueInput> {
    let (times, written) = match factor {
        Factor::Double => (2.0, "* 2"),
        Factor::Half => (0.5, "/ 2"),
    };
    match input {
        ValueInput::Literal(n) => Some(ValueInput::Literal(n * times)),
        ValueInput::Formula(f) => match f.as_literal() {
            Some(n) => Some(ValueInput::Literal(n * times)),
            None => Formula::parse(&format!("({}) {written}", f.text())).ok().map(ValueInput::Formula),
        },
    }
}

/// Switches a dimension: its kind rewritten, then its value set through the value door.
fn switch(edit: &mut Edit<'_>, op: &SwitchDimension) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let now = switched(&work.sketch, op)?;
    if let Some(held) = StoreEdit::over(&mut work.sketch.constraints).get_mut(op.constraint) {
        held.kind = now.kind;
    }
    work.close()?;
    let key = ValueKey::Dimension(DimensionValue { sketch: op.sketch, constraint: op.constraint });
    set_value(edit, key, &now.value, &Specs)?;
    Ok(Applied::in_place())
}

/// The check of a note moved.
fn move_note_refusal(sketch: &SketchRec, op: &MoveNote) -> Result<(), Refusal> {
    if !sketch.notes.contains(op.note) {
        return Err(Refusal::gone(AnyId::Note(op.note)));
    }
    if op.to.is_finite() { Ok(()) } else { Err(r::no_size()) }
}

/// Moves a note.
fn move_note(edit: &mut Edit<'_>, op: &MoveNote) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    move_note_refusal(&work.sketch, op)?;
    if let Some(note) = StoreEdit::over(&mut work.sketch.notes).get_mut(op.note) {
        note.at = op.to;
    }
    work.close()?;
    Ok(Applied::in_place())
}

/// The check of the tangent of a node set: the spline is there, the point is one of its nodes, a tangent given is a
/// finite vector of some length.
fn tangent_refusal(sketch: &SketchRec, op: &NodeTangent) -> Result<(), Refusal> {
    let spline = sketch.entities.get(op.spline).ok_or_else(|| Refusal::gone(AnyId::Entity(op.spline)))?;
    let EntityKind::Spline { nodes, .. } = &spline.kind else {
        return Err(said(
            Phrase::new(key!("sketch-not-a-spline-node")),
            RefusalPlace::Record(AnyId::Entity(op.spline)),
        ));
    };
    if !nodes.iter().any(|n| n.point == op.node) {
        return Err(said(
            Phrase::new(key!("sketch-not-a-spline-node")),
            RefusalPlace::Record(AnyId::SketchPoint(op.node)),
        ));
    }
    match op.tangent {
        TangentGiven::Automatic => Ok(()),
        TangentGiven::Given(v) if v.x.is_finite() && v.y.is_finite() && v.length() > tol::SAME_POINT.mm => Ok(()),
        TangentGiven::Given(_) => Err(r::no_size()),
    }
}

/// Sets the tangent of a node: arriving by the vector given and leaving by the one it arrives by, so the node stays
/// smooth; or the automatic one back.
fn set_tangent(edit: &mut Edit<'_>, op: &NodeTangent) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    tangent_refusal(&work.sketch, op)?;
    if let Some(spline) = StoreEdit::over(&mut work.sketch.entities).get_mut(op.spline)
        && let EntityKind::Spline { nodes, .. } = &mut spline.kind
    {
        for node in nodes.iter_mut().filter(|n| n.point == op.node) {
            node.arrive = match op.tangent {
                TangentGiven::Automatic => ArriveTangent::Automatic,
                TangentGiven::Given(v) => ArriveTangent::Given(v),
            };
            node.leave = LeaveTangent::AsArrived;
        }
    }
    work.close()?;
    Ok(Applied::in_place())
}

/// Stitches the close points of curves and the ends of curves by the origin to it, each pair only where the sketch
/// still solves with it made one (`probe`), or every pair of a sketch that did not solve before; refused when none
/// stand within the reach, or the reach is no distance.
fn stitch(edit: &mut Edit<'_>, op: Stitch, probe: &dyn TrialProbe) -> Result<Applied, Refusal> {
    reach_refusal(op).map_or(Ok(()), Err)?;
    let numbers = super::work::numbers(edit);
    let mut work = Work::open(edit, op.sketch)?;
    let welded = weld_within(&mut work, op.within, &numbers, probe);
    work.close()?;
    if welded.gone.is_empty() {
        return Err(nothing_to_stitch());
    }
    let mut applied = Applied::in_place();
    applied.removed.extend(welded.gone.iter().map(|p| AnyId::SketchPoint(*p)));
    let doomed = deletion(edit.view().as_view(), &welded.dropped, Cascade::Alone);
    remove_all(edit, &doomed)?;
    applied.removed.extend(doomed);
    Ok(applied)
}

/// The sketch `id` of the document, or the refusal that it is gone.
fn sketch_in(view: DocView<'_>, id: Id<SketchRec>) -> Result<&SketchRec, Refusal> {
    view.sketch(id).ok_or_else(|| Refusal::gone(AnyId::Sketch(id)))
}

/// The check of a reference point.
pub(super) fn check_reference(view: DocView<'_>, op: &ReferencePoint) -> Result<(), Refusal> {
    reference_refusal(sketch_in(view, op.sketch)?, op)
}

/// The check of a dimension switched.
pub(super) fn check_switch(view: DocView<'_>, op: &SwitchDimension) -> Result<(), Refusal> {
    switched(sketch_in(view, op.sketch)?, op).map(drop)
}

/// The check of a note moved.
pub(super) fn check_move_note(view: DocView<'_>, op: &MoveNote) -> Result<(), Refusal> {
    move_note_refusal(sketch_in(view, op.sketch)?, op)
}

/// The check of the tangent of a node set.
pub(super) fn check_tangent(view: DocView<'_>, op: &NodeTangent) -> Result<(), Refusal> {
    tangent_refusal(sketch_in(view, op.sketch)?, op)
}

/// The check of a stitch: the sketch is there, the reach is a distance, and some point stands within it to be made
/// one - the weld of [`stitch`] made on a copy of the sketch ([`super::merge::stitched_points`]), with no scratch
/// history: a commit of a scratch, keyed and audited, would come on top of the weld and its solve.
pub(super) fn check_stitch(at: super::check::Checked<'_>, op: Stitch, probe: &dyn TrialProbe) -> Result<(), Refusal> {
    let sketch = sketch_in(at.view, op.sketch)?;
    reach_refusal(op).map_or(Ok(()), Err)?;
    if super::merge::stitched_points(sketch, op.within, at.values, probe) == 0 {
        return Err(nothing_to_stitch());
    }
    Ok(())
}

/// The refusal of a stitch that finds no points within its reach.
fn nothing_to_stitch() -> Refusal {
    said(Phrase::new(key!("sk-no-coincident-points")), RefusalPlace::Whole)
}

/// The refusal of a stitch whose reach is no distance.
fn reach_refusal(op: Stitch) -> Option<Refusal> {
    (!(op.within.mm.is_finite() && op.within.mm > 0.0)).then(r::no_size)
}

/// Writes a reference point.
pub(super) fn apply_reference(edit: &mut Edit<'_>, op: &ReferencePoint) -> Result<Applied, Refusal> {
    make_reference(edit, op)
}

/// Writes a dimension switched.
pub(super) fn apply_switch(edit: &mut Edit<'_>, op: &SwitchDimension) -> Result<Applied, Refusal> {
    switch(edit, op)
}

/// Writes a note moved.
pub(super) fn apply_move_note(edit: &mut Edit<'_>, op: &MoveNote) -> Result<Applied, Refusal> {
    move_note(edit, op)
}

/// Writes the tangent of a node.
pub(super) fn apply_tangent(edit: &mut Edit<'_>, op: &NodeTangent) -> Result<Applied, Refusal> {
    set_tangent(edit, op)
}

/// Writes a stitch.
pub(super) fn apply_stitch(edit: &mut Edit<'_>, op: Stitch, probe: &dyn TrialProbe) -> Result<Applied, Refusal> {
    stitch(edit, op, probe)
}

/// The node of the sketch `sketch`, or the refusal of a sketch gone.
fn node_laying(view: DocView<'_>, sketch: Id<SketchRec>) -> Result<&qymcad_doc::Node, Refusal> {
    qymcad_doc::node_holding(view, AnyId::Sketch(sketch)).ok_or_else(|| Refusal::gone(AnyId::Sketch(sketch)))
}

/// The check of a sketch moved into another component: the sketch and the component are there and differ from where
/// it stands, and it does not lie on a face of a body. A node reading it does not hold it back: it reads it still.
pub(super) fn check_move_sketch(view: DocView<'_>, op: MoveSketch) -> Result<(), Refusal> {
    let held = sketch_in(view, op.sketch)?;
    let node = node_laying(view, op.sketch)?;
    if view.component(op.into).is_none() {
        return Err(Refusal::gone(AnyId::Component(op.into)));
    }
    let refused = |phrase| Err(said(Phrase::new(phrase), RefusalPlace::Record(AnyId::Sketch(op.sketch))));
    if node.part == op.into {
        return refused(key!("sketch-move-same-component"));
    }
    if matches!(held.plane, qymcad_doc::SketchPlane::Face { .. }) {
        return refused(key!("sketch-move-on-face"));
    }
    Ok(())
}

/// Moves a sketch into another component: its node changes component. The sketch keeps its id, and what reads it (a
/// prism of its contours in the part it left) keeps reading it where it stands, as the released program's cut and
/// paste of a sketch did: its plane is read in the frame of the part that builds from it, through a reference to the
/// sketch of another component that the move makes for each node reading it from another part (a sketch of another
/// component is built from only where a reference holds it); a part the sketch came back into lets its reference go.
pub(super) fn apply_move_sketch(edit: &mut Edit<'_>, op: MoveSketch) -> Result<Applied, Refusal> {
    let laying = node_laying(edit.view().as_view(), op.sketch)?;
    let node = laying.id;
    let left = laying.part;
    edit.timeline().set_part(node, op.into)?;
    let view = edit.view().as_view();
    // the readers the move makes foreign: those of the part the sketch left (a reader foreign before, whose reference
    // was removed by hand, stays red: a reference is made for the node written, and the node moved is the sketch's)
    let readers: Vec<HoldAfter> = view
        .timeline()
        .in_order()
        .filter(|reader| reader.part == left)
        .filter(|reader| qymcad_doc::foreign_sketches(view, reader).contains(&op.sketch))
        .map(|reader| HoldAfter { part: reader.part, written: Some(reader.id), dropped: Vec::new() })
        .collect();
    let source = qymcad_doc::ExternalSource::Sketch { sketch: op.sketch };
    let holders: Vec<HoldAfter> = view
        .external_refs()
        .iter()
        .filter(|held| held.source == source)
        .map(|held| HoldAfter { part: held.consumer, written: None, dropped: vec![source.clone()] })
        .collect();
    let mut made = Vec::new();
    for after in readers.iter().chain(&holders) {
        made.extend(hold_edge_refs(edit, after)?);
    }
    let mut applied = Applied::in_place();
    applied.made.extend(made);
    Ok(applied)
}
