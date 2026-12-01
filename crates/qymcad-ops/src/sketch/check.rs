//! THE CHECK of every sketch request ([`refusal`]): the field on every keystroke, the pick, the preview, Apply and the
//! write ask this one function. Records named are there and in the sketch named; typed values are judged by the spec
//! their owner declares ([`crate::Specs`]: lengths up to 10 000 mm, the opening between lines 0 < a < 180 deg, the
//! sides of a polygon, the instances of a pattern); shapes have a size; a constraint or a driving dimension adds a
//! hold the sketch does not have and argues with nothing (by the rank of its rows at a solve); an offset inward past a
//! radius, a corner set where one corner does not fit, a curve whose way on meets nothing are refused here.

mod arms;
mod drawing;
mod holds;

use arms::{
    break_check, corner_check, corner_size_check, create_check, crossing_check, driven_check, extend_check,
    found_check, label_check, note_check, offset_check, origin_check, pattern_check, power_trim_check, rename_check,
    reseat_check, transform_check, trim_check,
};

use std::ops::Deref;

use qymcad_doc::{
    AnyId, DocState, DocView, Evaluation, Id, Refusal, SketchItemKind, SketchRec, ValueInput, ValueRefusal, evaluate,
};
use qymcad_value::{CountRange, Ident, Limits, Scope, ValueSpec, count_of};

pub(super) use drawing::drawing;
pub(super) use holds::{dimension, laid_mode, misfit, standing, tie_holding};

use holds::constraint;

use super::refusals::{self as r, Foreign, input};
use super::shapes::{Round, Three, circumcircle, spot_at};
use super::solve::Independence;
use crate::scratch::ScratchFrom;
use crate::{
    CheckCtx, CircleBy, FigureSize, PatternLayout, ProjSource, SketchOp, SketchSeat, SketchSize, Specs, TrialProbe,
    sketch_item_spec, sketch_size_spec,
};

/// WHAT THE CHECK OF A SKETCH REQUEST READS: the document checked, its numbers, and the revision it shows, if it shows
/// one (a check that writes on a scratch copy starts it from there). Over a check context ([`refusal`]) the numbers are
/// the evaluation of the revision checked ([`CheckCtx::evaluation`]); the doors a tool reads without one work them out
/// once ([`over`]). The records are read through it as through the view.
#[derive(Clone, Copy)]
pub(super) struct Checked<'c> {
    /// The document checked.
    pub(super) view: DocView<'c>,
    /// Its numbers.
    pub(super) values: &'c Evaluation,
    /// The revision it shows.
    pub(super) revision: Option<&'c DocState>,
}

impl<'c> Deref for Checked<'c> {
    type Target = DocView<'c>;

    fn deref(&self) -> &DocView<'c> {
        &self.view
    }
}

impl<'c> From<Checked<'c>> for ScratchFrom<'c> {
    fn from(at: Checked<'c>) -> ScratchFrom<'c> {
        at.revision.map_or(ScratchFrom::View(at.view), ScratchFrom::Revision)
    }
}

/// THE NUMBERS OF THE DOCUMENT A VIEW SHOWS, worked out at the first name a formula reads: what a preview with no
/// check context reads its typed values by, so a number typed costs no evaluation of the document.
pub(super) struct Unworked<'v> {
    /// The document.
    view: DocView<'v>,
    /// Its numbers, once worked out.
    values: std::cell::OnceCell<Evaluation>,
}

impl<'v> Unworked<'v> {
    /// The numbers of the document `view` shows, not worked out yet.
    pub(super) fn of(view: DocView<'v>) -> Unworked<'v> {
        Unworked { view, values: std::cell::OnceCell::new() }
    }
}

impl Scope for Unworked<'_> {
    fn value_of(&self, name: &Ident) -> Option<f64> {
        self.values.get_or_init(|| evaluate(self.view.doc(), &Specs)).value_of(name)
    }
}

/// `read` over the document of `view`, its numbers worked out once: the doors a tool reads with no check context.
pub(super) fn over<R>(view: DocView<'_>, read: impl FnOnce(Checked<'_>) -> R) -> R {
    let values = evaluate(view.doc(), &Specs);
    read(Checked { view, values: &values, revision: None })
}

/// `read` over the document a check context checks, with the evaluation of the revision checked.
pub(super) fn within<R>(ctx: &CheckCtx<'_>, read: impl FnOnce(Checked<'_>) -> R) -> R {
    let values = ctx.evaluation();
    read(Checked { view: ctx.view, values: &values, revision: ctx.revision() })
}

/// The number a typed input gives, read against the numbers of the document; `None` when it gives none.
pub(super) fn number(values: &dyn Scope, input: &ValueInput) -> Option<f64> {
    input.number(values).ok()
}

/// The number a typed input gives, judged by `spec` ([`ValueInput::judged`]: its units too), refused at the input
/// `slot`.
pub(super) fn judged(
    values: &dyn Scope,
    value: &ValueInput,
    spec: ValueSpec,
    slot: &'static str,
) -> Result<f64, Refusal> {
    value.judged(&spec, values).map_err(|why: ValueRefusal| why.placed(input(slot)))
}

/// The sides of a polygon a typed count gives, judged.
pub(super) fn polygon_sides(values: &dyn Scope, sides: &ValueInput) -> Option<usize> {
    let n = number(values, sides)?;
    count_of(n, CountRange { min: 3, max: 64 }).and_then(|n| usize::try_from(n).ok())
}

/// The circle drawn `by`.
pub(super) fn circle_at(values: &dyn Scope, sketch: &SketchRec, by: &CircleBy) -> Option<Round> {
    let round = match by {
        CircleBy::Centre { centre, rim } => {
            let c = spot_at(sketch, *centre)?;
            Round { centre: c, radius: rim.distance(c) }
        }
        CircleBy::ThreePoints { first, second, third } => {
            circumcircle(Three { first: *first, second: *second, third: *third })?
        }
        CircleBy::Touching { curves, near, radius } => {
            let r = number(values, radius)?;
            let [a, b] = curves[..] else {
                return None;
            };
            let curve = |e| sketch.entities.get(e).and_then(|x| sketch.curve(x));
            let centre = curve(a)?
                .centres_touching(&curve(b)?, qymcad_math::Length::mm(r))
                .into_iter()
                .min_by(|p, q| p.distance(*near).total_cmp(&q.distance(*near)))?;
            Round { centre, radius: r }
        }
    };
    (round.radius > qymcad_math::tol::SAME_POINT.mm).then_some(round)
}

/// THE CHECK of a sketch request against the document a check context checks: `None` when it may run, else why not.
pub(super) fn refusal(op: &SketchOp, ctx: &CheckCtx<'_>) -> Option<Refusal> {
    within(ctx, |at| whole(op, at, ctx.probe).err())
}

/// The sketch `id`, or the refusal that it is gone.
fn sketch(view: Checked<'_>, id: Id<SketchRec>) -> Result<&SketchRec, Refusal> {
    view.sketch(id).ok_or_else(|| Refusal::gone(AnyId::Sketch(id)))
}

/// `Ok` when the record looked up is there, else the refusal that `id` is gone.
fn there<T>(found: Option<&T>, id: AnyId) -> Result<(), Refusal> {
    found.map(|_| ()).ok_or_else(|| Refusal::gone(id))
}

/// The check, as a result.
fn whole(op: &SketchOp, view: Checked<'_>, probe: &dyn TrialProbe) -> Result<(), Refusal> {
    match op {
        SketchOp::Create(_)
        | SketchOp::ReplaceSeat(_)
        | SketchOp::SetOrigin(_)
        | SketchOp::Rename(_)
        | SketchOp::DeleteSketch(_)
        | SketchOp::Draw(_)
        | SketchOp::Constrain(_)
        | SketchOp::Dimension(_)
        | SketchOp::SetDriven(_)
        | SketchOp::MoveLabel(_)
        | SketchOp::SetConstruction(_)
        | SketchOp::DeleteItems(_) => whole_sketch(op, view, probe),
        SketchOp::Trim(_)
        | SketchOp::Extend(_)
        | SketchOp::Break(_)
        | SketchOp::CutAtCrossing(_)
        | SketchOp::PowerTrim(_)
        | SketchOp::Corner(_)
        | SketchOp::SetCornerSize(_) => cutting(op, view),
        SketchOp::Offset(_)
        | SketchOp::Mirror(_)
        | SketchOp::Transform(_)
        | SketchOp::Pattern(_)
        | SketchOp::DeletePattern(_)
        | SketchOp::Project(_)
        | SketchOp::DimensionOnEdge(_)
        | SketchOp::ReleaseProjection(_)
        | SketchOp::RemoveProjection(_)
        | SketchOp::LayProjections(_)
        | SketchOp::DragPoints(_)
        | SketchOp::PlacePoints(_)
        | SketchOp::SetText(_)
        | SketchOp::SetNote(_)
        | SketchOp::SetFigure(_)
        | SketchOp::AcceptFoundByPlace(_) => making(op, view),
        SketchOp::ReferencePoint(at) => super::laid::check_reference(view.view, at),
        SketchOp::SwitchDimension(change) => super::laid::check_switch(view.view, change),
        SketchOp::MoveNote(note) => super::laid::check_move_note(view.view, note),
        SketchOp::SetNodeTangent(tangent) => super::laid::check_tangent(view.view, tangent),
        SketchOp::Stitch(stitch) => super::laid::check_stitch(view, *stitch, probe),
        SketchOp::MoveToComponent(moved) => super::laid::check_move_sketch(view.view, *moved),
    }
}

/// The check of the requests on a sketch as a whole, its drawing, constraints and items.
fn whole_sketch(op: &SketchOp, view: Checked<'_>, probe: &dyn TrialProbe) -> Result<(), Refusal> {
    match op {
        SketchOp::Create(new) => create_check(view, new),
        SketchOp::ReplaceSeat(change) => reseat_check(view, change),
        SketchOp::SetOrigin(origin) => origin_check(view, origin),
        SketchOp::Rename(rename) => rename_check(view, rename),
        SketchOp::DeleteSketch(delete) => sketch(view, delete.sketch).map(|_| ()),
        SketchOp::Draw(draw) => drawing(view, draw),
        SketchOp::Constrain(add) => constraint(view, add, probe),
        SketchOp::Dimension(add) => dimension(view, add, probe).map(drop),
        SketchOp::SetDriven(change) => driven_check(view, probe, change),
        SketchOp::MoveLabel(label) => label_check(view, label),
        SketchOp::SetConstruction(change) => entities(view, change.sketch, &change.entities),
        SketchOp::DeleteItems(delete) => items(view, delete),
        SketchOp::Trim(_)
        | SketchOp::Extend(_)
        | SketchOp::Break(_)
        | SketchOp::CutAtCrossing(_)
        | SketchOp::PowerTrim(_)
        | SketchOp::Corner(_)
        | SketchOp::SetCornerSize(_)
        | SketchOp::Offset(_)
        | SketchOp::Mirror(_)
        | SketchOp::Transform(_)
        | SketchOp::Pattern(_)
        | SketchOp::DeletePattern(_)
        | SketchOp::Project(_)
        | SketchOp::DimensionOnEdge(_)
        | SketchOp::ReleaseProjection(_)
        | SketchOp::RemoveProjection(_)
        | SketchOp::LayProjections(_)
        | SketchOp::DragPoints(_)
        | SketchOp::PlacePoints(_)
        | SketchOp::SetText(_)
        | SketchOp::SetNote(_)
        | SketchOp::SetFigure(_)
        | SketchOp::AcceptFoundByPlace(_)
        | SketchOp::ReferencePoint(_)
        | SketchOp::SwitchDimension(_)
        | SketchOp::MoveNote(_)
        | SketchOp::SetNodeTangent(_)
        | SketchOp::Stitch(_)
        | SketchOp::MoveToComponent(_) => Ok(()),
    }
}

/// The check of the requests that cut curves and corners.
fn cutting(op: &SketchOp, view: Checked<'_>) -> Result<(), Refusal> {
    match op {
        SketchOp::Trim(trim) => trim_check(view, trim),
        SketchOp::Extend(extend) => extend_check(view, extend),
        SketchOp::Break(at) => break_check(view, at),
        SketchOp::CutAtCrossing(at) => crossing_check(view, at),
        SketchOp::PowerTrim(path) => power_trim_check(view, path),
        SketchOp::Corner(cut) => corner_check(view, cut),
        SketchOp::SetCornerSize(size) => corner_size_check(view, size),
        SketchOp::Create(_)
        | SketchOp::ReplaceSeat(_)
        | SketchOp::SetOrigin(_)
        | SketchOp::Rename(_)
        | SketchOp::DeleteSketch(_)
        | SketchOp::Draw(_)
        | SketchOp::Constrain(_)
        | SketchOp::Dimension(_)
        | SketchOp::SetDriven(_)
        | SketchOp::MoveLabel(_)
        | SketchOp::SetConstruction(_)
        | SketchOp::DeleteItems(_)
        | SketchOp::Offset(_)
        | SketchOp::Mirror(_)
        | SketchOp::Transform(_)
        | SketchOp::Pattern(_)
        | SketchOp::DeletePattern(_)
        | SketchOp::Project(_)
        | SketchOp::DimensionOnEdge(_)
        | SketchOp::ReleaseProjection(_)
        | SketchOp::RemoveProjection(_)
        | SketchOp::LayProjections(_)
        | SketchOp::DragPoints(_)
        | SketchOp::PlacePoints(_)
        | SketchOp::SetText(_)
        | SketchOp::SetNote(_)
        | SketchOp::SetFigure(_)
        | SketchOp::AcceptFoundByPlace(_)
        | SketchOp::ReferencePoint(_)
        | SketchOp::SwitchDimension(_)
        | SketchOp::MoveNote(_)
        | SketchOp::SetNodeTangent(_)
        | SketchOp::Stitch(_)
        | SketchOp::MoveToComponent(_) => Ok(()),
    }
}

/// The check of a mirror: what it reflects is in the sketch, what about is a line or a point of it or an axis, and a
/// mirror reopened is a record of a mirror still there.
fn mirror_check(view: Checked<'_>, mirror: &crate::MirrorItems) -> Result<(), Refusal> {
    let s = sketch(view, mirror.sketch)?;
    if mirror.points.is_empty() {
        entities(view, mirror.sketch, &mirror.entities)?;
    }
    mirror.entities.iter().try_for_each(|e| there(s.entities.get(*e), AnyId::Entity(*e)))?;
    mirror.points.iter().try_for_each(|p| there(s.points.get(*p), AnyId::SketchPoint(*p)))?;
    let line = match mirror.about {
        crate::MirrorAbout::Line(line) => Some(line),
        crate::MirrorAbout::Axis(_) | crate::MirrorAbout::Point(_) => None,
    };
    if let crate::MirrorAbout::Point(point) = mirror.about {
        there(s.points.get(point), AnyId::SketchPoint(point))?;
    }
    // a mirror reopened is a record of a mirror still in the sketch, not a pattern of another layout
    if let Some(id) = mirror.mirror {
        let reopened = s.patterns.get(id).filter(|p| matches!(p.kind, qymcad_doc::PatternKind::Mirror(_)));
        there(reopened, AnyId::Pattern(id))?;
    }
    let lies = line.is_none_or(|l| matches!(s.entities.get(l).map(|e| &e.kind), Some(qymcad_doc::EntityKind::Line(_))));
    if lies { Ok(()) } else { Err(r::mirror_about(mirror.about)) }
}

/// The check of the requests that make copies, patterns and projections, and that edit items.
fn making(op: &SketchOp, view: Checked<'_>) -> Result<(), Refusal> {
    match op {
        SketchOp::Offset(offset) => offset_check(view, offset),
        SketchOp::Mirror(mirror) => mirror_check(view, mirror),
        SketchOp::Transform(transform) => transform_check(view, transform),
        SketchOp::Pattern(pattern) => pattern_check(view, pattern),
        SketchOp::DeletePattern(at) => {
            there(sketch(view, at.sketch)?.patterns.get(at.pattern), AnyId::Pattern(at.pattern))
        }
        SketchOp::Project(project) => projection(view, project),
        SketchOp::DimensionOnEdge(on) => projection(view, &super::edge_dim::projecting(on)),
        SketchOp::ReleaseProjection(at) | SketchOp::RemoveProjection(at) => {
            there(sketch(view, at.sketch)?.projections.get(at.projection), AnyId::Projection(at.projection))
        }
        SketchOp::LayProjections(lay) => sketch(view, lay.sketch).map(|_| ()),
        SketchOp::DragPoints(drag) => drag_check(view, drag),
        SketchOp::PlacePoints(place) => place_check(view, place),
        SketchOp::SetText(text) => text_check(view, text),
        SketchOp::SetNote(note) => note_check(view, note),
        SketchOp::SetFigure(figure) => figure_size(view, figure),
        SketchOp::AcceptFoundByPlace(found) => found_check(view, found),
        SketchOp::Create(_)
        | SketchOp::ReplaceSeat(_)
        | SketchOp::SetOrigin(_)
        | SketchOp::Rename(_)
        | SketchOp::DeleteSketch(_)
        | SketchOp::Draw(_)
        | SketchOp::Constrain(_)
        | SketchOp::Dimension(_)
        | SketchOp::SetDriven(_)
        | SketchOp::MoveLabel(_)
        | SketchOp::SetConstruction(_)
        | SketchOp::DeleteItems(_)
        | SketchOp::Trim(_)
        | SketchOp::Extend(_)
        | SketchOp::Break(_)
        | SketchOp::CutAtCrossing(_)
        | SketchOp::PowerTrim(_)
        | SketchOp::Corner(_)
        | SketchOp::SetCornerSize(_)
        | SketchOp::ReferencePoint(_)
        | SketchOp::SwitchDimension(_)
        | SketchOp::MoveNote(_)
        | SketchOp::SetNodeTangent(_)
        | SketchOp::Stitch(_)
        | SketchOp::MoveToComponent(_) => Ok(()),
    }
}

/// The check of points placed: some are named, each a point of the sketch and none of its frame, every place a place.
fn place_check(view: Checked<'_>, place: &crate::PlacePoints) -> Result<(), Refusal> {
    let s = sketch(view, place.sketch)?;
    if place.places.is_empty() {
        return Err(r::nothing_chosen());
    }
    for one in &place.places {
        there(s.points.get(one.point), AnyId::SketchPoint(one.point))?;
        if s.frame.holds(one.point) {
            return Err(r::frame_point(one.point));
        }
        if !one.to.is_finite() {
            return Err(r::no_size());
        }
    }
    Ok(())
}

/// The check of points dragged: some are held, none of the frame, and the place is a place.
fn drag_check(view: Checked<'_>, drag: &crate::DragPoints) -> Result<(), Refusal> {
    let s = sketch(view, drag.sketch)?;
    if drag.grip.is_empty() {
        return Err(r::nothing_chosen());
    }
    for point in &drag.grip {
        there(s.points.get(*point), AnyId::SketchPoint(*point))?;
        if s.frame.holds(*point) {
            return Err(r::frame_point(*point));
        }
    }
    if drag.to.is_finite() { Ok(()) } else { Err(r::no_size()) }
}

/// The check of a text changed: the text is there, a height given is in range, it has letters.
fn text_check(view: Checked<'_>, text: &crate::SetText) -> Result<(), Refusal> {
    there(sketch(view, text.sketch)?.texts.get(text.text), AnyId::Text(text.text))?;
    if let Some(height) = &text.height {
        judged(view.values, height, sketch_item_spec(SketchItemKind::TextHeight), "height")?;
    }
    if text.content.trim().is_empty() { Err(r::text_empty()) } else { Ok(()) }
}

/// The check of a size of a figure: the figure is there, is of the kind the size is for, and the values are in range.
fn figure_size(view: Checked<'_>, figure: &crate::SetFigure) -> Result<(), Refusal> {
    let s = sketch(view, figure.sketch)?;
    let held = s.figures.get(figure.figure).ok_or_else(|| Refusal::gone(AnyId::Figure(figure.figure)))?;
    match (&held.shape, &figure.size) {
        (qymcad_doc::FigureShape::Rectangle(_), FigureSize::Rect { width, height }) => {
            judged(view.values, width, sketch_size_spec(SketchSize::RectWidth), "width")?;
            judged(view.values, height, sketch_size_spec(SketchSize::RectHeight), "height").map(|_| ())
        }
        (qymcad_doc::FigureShape::Slot, FigureSize::Slot { length, width }) => {
            if length.is_none() && width.is_none() {
                return Err(r::figure_size());
            }
            if let Some(length) = length {
                judged(view.values, length, sketch_size_spec(SketchSize::SlotLength), "length")?;
            }
            if let Some(width) = width {
                judged(view.values, width, sketch_size_spec(SketchSize::SlotWidth), "width")?;
            }
            Ok(())
        }
        (qymcad_doc::FigureShape::Polygon(_), FigureSize::PolygonSide { side }) => {
            judged(view.values, side, sketch_size_spec(SketchSize::PolygonSide), "side").map(|_| ())
        }
        (qymcad_doc::FigureShape::Polygon(_), FigureSize::PolygonWay { .. }) => Ok(()),
        (
            qymcad_doc::FigureShape::Rectangle(_) | qymcad_doc::FigureShape::Slot | qymcad_doc::FigureShape::Polygon(_),
            FigureSize::Rect { .. } | FigureSize::Slot { .. } | FigureSize::PolygonSide { .. },
        )
        | (qymcad_doc::FigureShape::Rectangle(_) | qymcad_doc::FigureShape::Slot, FigureSize::PolygonWay { .. }) => {
            Err(r::figure_size())
        }
    }
}

/// The check of a projection: the sketch and the bodies are there, and the bodies are built before the sketch.
fn projection(view: Checked<'_>, project: &crate::ProjectInto) -> Result<(), Refusal> {
    sketch(view, project.sketch)?;
    let bodies: Vec<_> = match &project.source {
        ProjSource::Edges(edges) => edges.iter().map(|e| e.body).collect(),
        ProjSource::FaceOutline(face) => vec![face.body],
    };
    if bodies.is_empty() {
        return Err(r::nothing_chosen());
    }
    bodies.iter().try_for_each(|b| there(view.node(b.node), AnyId::Node(b.node)))?;
    let timeline = view.timeline();
    let own = qymcad_doc::node_holding(view.view, AnyId::Sketch(project.sketch)).and_then(|n| timeline.position(n.id));
    let later =
        bodies.iter().any(|b| matches!((own, timeline.position(b.node)), (Some(own), Some(body)) if body > own));
    if later { Err(r::reads_later()) } else { Ok(()) }
}

/// Whether a constraint asked holds something of its own.
fn held_alone(found: Independence) -> Result<(), Refusal> {
    match found {
        Independence::Holds | Independence::Unjudged => Ok(()),
        Independence::Redundant => Err(r::redundant()),
        Independence::Conflicts => Err(r::conflicts()),
    }
}

/// The seat of a sketch of the component `part`: a datum plane there (and built before the sketch), a face of the
/// part's own body or of another component's as asked.
fn seat(
    view: Checked<'_>,
    part: Id<qymcad_doc::ComponentRec>,
    seat: &SketchSeat,
    of: Option<Id<SketchRec>>,
) -> Result<(), Refusal> {
    match seat {
        SketchSeat::World(_) => Ok(()),
        SketchSeat::Datum(plane) => {
            there(view.plane(*plane), AnyId::Plane(*plane))?;
            let holder = qymcad_doc::node_holding(view.view, AnyId::Plane(*plane)).map(|n| n.part);
            if holder.is_some_and(|holder| holder != part) {
                return Err(r::seat_plane_of_other_part());
            }
            let reads_later = match of {
                Some(sketch) => super::seat::datum_after(view.view, sketch, *plane),
                None => qymcad_doc::node_holding(view.view, AnyId::Plane(*plane))
                    .is_some_and(|node| after_the_bar(view.view, node.id)),
            };
            if reads_later { Err(r::reads_later()) } else { Ok(()) }
        }
        SketchSeat::Face(face) | SketchSeat::ForeignFace(face) => {
            let node = view.node(face.body.node).ok_or_else(|| Refusal::gone(AnyId::Node(face.body.node)))?;
            let foreign = matches!(seat, SketchSeat::ForeignFace(_));
            match (foreign, node.part == part) {
                (true, true) => Err(r::seat_owner(Foreign::Asked)),
                (false, false) => Err(r::seat_owner(Foreign::NotAsked)),
                (true, false) | (false, true) => {
                    let timeline = view.timeline();
                    let reads_later = match of {
                        Some(sketch) => {
                            let own = qymcad_doc::node_holding(view.view, AnyId::Sketch(sketch));
                            match (own.and_then(|n| timeline.position(n.id)), timeline.position(node.id)) {
                                (Some(own), Some(body)) => body > own,
                                (Some(_) | None, _) => false,
                            }
                        }
                        None => after_the_bar(view.view, node.id),
                    };
                    if reads_later { Err(r::reads_later()) } else { Ok(()) }
                }
            }
        }
    }
}

/// Whether the node `node` stands below the rollback bar, where a node made now does not reach: a new sketch lands at
/// the bar and reads only what stands above it.
fn after_the_bar(view: DocView<'_>, node: Id<qymcad_doc::Node>) -> bool {
    let timeline = view.timeline();
    match timeline.bar() {
        qymcad_doc::RollbackBar::AtEnd => false,
        qymcad_doc::RollbackBar::AtStart => true,
        qymcad_doc::RollbackBar::After(last) => match (timeline.position(node), timeline.position(last)) {
            (Some(at), Some(last)) => at > last,
            (Some(_) | None, _) => false,
        },
    }
}

/// The curves named are there; none named is refused.
fn entities(view: Checked<'_>, id: Id<SketchRec>, list: &[Id<qymcad_doc::EntityRec>]) -> Result<(), Refusal> {
    let s = sketch(view, id)?;
    if list.is_empty() {
        return Err(r::nothing_chosen());
    }
    list.iter().try_for_each(|e| there(s.entities.get(*e), AnyId::Entity(*e)))
}

/// The items named are there; the frame is not among them.
fn items(view: Checked<'_>, delete: &crate::DeleteItems) -> Result<(), Refusal> {
    let s = sketch(view, delete.sketch)?;
    let i = &delete.items;
    if i.points.is_empty()
        && i.entities.is_empty()
        && i.constraints.is_empty()
        && i.texts.is_empty()
        && i.notes.is_empty()
    {
        return Err(r::nothing_chosen());
    }
    for point in &i.points {
        there(s.points.get(*point), AnyId::SketchPoint(*point))?;
        if s.frame.holds(*point) {
            return Err(r::frame_point(*point));
        }
    }
    i.entities.iter().try_for_each(|e| there(s.entities.get(*e), AnyId::Entity(*e)))?;
    i.constraints.iter().try_for_each(|c| there(s.constraints.get(*c), AnyId::Constraint(*c)))?;
    i.texts.iter().try_for_each(|t| there(s.texts.get(*t), AnyId::Text(*t)))?;
    i.notes.iter().try_for_each(|n| there(s.notes.get(*n), AnyId::Note(*n)))
}

/// The slots a row of a linear pattern refuses its values at.
struct RowSlots {
    count: &'static str,
    spacing: &'static str,
    angle: &'static str,
}

/// The first row's slots.
const FIRST_ROW: RowSlots = RowSlots { count: "count", spacing: "spacing", angle: "angle" };

/// The second row's slots.
const SECOND_ROW: RowSlots = RowSlots { count: "second-count", spacing: "second-spacing", angle: "second-angle" };

/// How many instances the count `value` asks, judged; one when it gives no whole count.
fn instances_of(view: Checked<'_>, value: &ValueInput, slot: &'static str) -> Result<usize, Refusal> {
    let spec = sketch_item_spec(SketchItemKind::Pattern(qymcad_doc::PatternField::Count));
    let n = judged(view.values, value, spec, slot)?;
    Ok(count_of(n, CountRange { min: 1, max: Limits::MAX_PATTERN_INSTANCES })
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1))
}

/// The values of a row of a linear pattern judged: its count, its spacing and its angle; the count answered.
fn row_judged(view: Checked<'_>, row: &crate::PatternRowBy, slots: &RowSlots) -> Result<usize, Refusal> {
    let spec = |field| sketch_item_spec(SketchItemKind::Pattern(field));
    let count = instances_of(view, &row.count, slots.count)?;
    judged(view.values, &row.spacing, spec(qymcad_doc::PatternField::Spacing), slots.spacing)?;
    judged(view.values, &row.direction.angle, spec(qymcad_doc::PatternField::Angle), slots.angle)?;
    Ok(count)
}

/// The values of a pattern layout judged, and the instances within the program's limit.
fn layout(
    view: Checked<'_>,
    layout: &PatternLayout,
    pattern: Option<Id<qymcad_doc::PatternRec>>,
) -> Result<(), Refusal> {
    let total = match layout {
        PatternLayout::Linear(linear) => {
            let first = row_judged(view, &linear.first, &FIRST_ROW)?;
            match &linear.second {
                Some(second) => first.saturating_mul(row_judged(view, second, &SECOND_ROW)?),
                None => first,
            }
        }
        PatternLayout::Path(along) => {
            let spec = sketch_item_spec(SketchItemKind::Pattern(qymcad_doc::PatternField::Spacing));
            judged(view.values, &along.spacing, spec, "spacing")?;
            instances_of(view, &along.count, "count")?
        }
        PatternLayout::Circular { count: n, total_angle, .. } => {
            let spec = sketch_item_spec(SketchItemKind::Pattern(qymcad_doc::PatternField::TotalAngle));
            judged(view.values, total_angle, spec, "angle")?;
            instances_of(view, n, "count")?
        }
    };
    let limit = usize::try_from(Limits::MAX_PATTERN_INSTANCES).unwrap_or(usize::MAX);
    if total > limit { Err(r::pattern_too_large(pattern, total)) } else { Ok(()) }
}
