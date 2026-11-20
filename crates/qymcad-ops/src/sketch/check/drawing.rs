//! The check of a drawing ([`crate::SketchOp::Draw`]): the points it stands on are there, its typed values are in
//! range, and the shape has a size.

use qymcad_doc::{AnyId, Refusal, SketchItemKind, SketchRec};

use super::super::refusals as r;
use super::super::shapes::{arc_at, ellipse_at, rect_corners, spot_at};
use super::{Checked, circle_at, judged, there};
use crate::{
    ArcBy, CircleBy, DrawShape, EllipseArcBy, LineBy, PolygonBy, RectBy, Shape, SketchSize, SlotBy, Spot,
    sketch_item_spec, sketch_size_spec,
};

/// The check of a drawing: the points it stands on are there, its typed values are in range, it has a size.
pub(in crate::sketch) fn drawing(view: Checked<'_>, draw: &DrawShape) -> Result<(), Refusal> {
    let s = view.sketch(draw.sketch).ok_or_else(|| Refusal::gone(AnyId::Sketch(draw.sketch)))?;
    match &draw.shape {
        Shape::Point(at) => point_check(s, *at),
        Shape::Line(line) => line_check(s, line),
        Shape::Polyline(chain) => chain_check(s, &chain.points),
        Shape::Rect(by) => rect_check(s, *by),
        Shape::Circle(by) => circle_check(view, s, by),
        Shape::Arc(by) => arc_check(s, *by),
        Shape::Polygon(by) => polygon_check(view, s, by),
        Shape::Slot(by) => slot_check(view, s, by),
        Shape::Ellipse(by) => {
            spot_there(s, by.centre)?;
            sized(ellipse_at(s, *by))
        }
        Shape::EllipseArc(by) => ellipse_arc_check(s, by),
        Shape::Spline(by) => chain_check(s, &by.nodes),
        Shape::Text(by) => {
            judged(view.values, &by.height, sketch_item_spec(SketchItemKind::TextHeight), "height")?;
            written(&by.content, r::text_empty)
        }
        Shape::Note(by) => written(&by.content, r::note_empty),
    }
}

/// The check of a point: it stands on a point of the sketch or at a place. A point put on a point of the sketch lays
/// nothing; on a point of the sheet's frame it lays a point of its own held there, as the released program laid one
/// at the origin.
fn point_check(s: &SketchRec, at: Spot) -> Result<(), Refusal> {
    spot_there(s, at)?;
    match at {
        Spot::On(point) if !s.frame.holds(point) => Err(r::no_size()),
        Spot::On(_) | Spot::At(_) => Ok(()),
    }
}

/// The check of a line: its ends are there and apart.
fn line_check(s: &SketchRec, line: &LineBy) -> Result<(), Refusal> {
    spot_there(s, line.from)?;
    spot_there(s, line.to)?;
    let ends = spot_at(s, line.from).zip(spot_at(s, line.to));
    sized(ends.filter(|(a, b)| a.distance(*b) > qymcad_math::tol::SAME_POINT.mm))
}

/// The check of a chain of spots (a polyline, a spline): each is there, and there are two at least.
fn chain_check(s: &SketchRec, spots: &[Spot]) -> Result<(), Refusal> {
    spots.iter().try_for_each(|at| spot_there(s, *at))?;
    if spots.len() < 2 { Err(r::too_few_points()) } else { Ok(()) }
}

/// The check of a rectangle: its first spot is there and it has a size.
fn rect_check(s: &SketchRec, by: RectBy) -> Result<(), Refusal> {
    let first = match by {
        RectBy::Corners { first, .. } | RectBy::ThreePoints { first, .. } => first,
        RectBy::Centre { centre, .. } => centre,
    };
    spot_there(s, first)?;
    sized(rect_corners(s, by))
}

/// The check of a polygon: its first spot is there, its count of sides in range, its size not nil.
fn polygon_check(view: Checked<'_>, s: &SketchRec, by: &PolygonBy) -> Result<(), Refusal> {
    spot_there(s, by.first)?;
    judged(view.values, &by.sides, sketch_item_spec(SketchItemKind::PolygonSides), "sides")?;
    sized(spot_at(s, by.first).filter(|c| c.distance(by.second) > qymcad_math::tol::SAME_POINT.mm))
}

/// The check of a slot: its first spot is there, its width in range, its size not nil.
fn slot_check(view: Checked<'_>, s: &SketchRec, by: &SlotBy) -> Result<(), Refusal> {
    spot_there(s, by.first)?;
    judged(view.values, &by.width, sketch_size_spec(SketchSize::SlotWidth), "width")?;
    sized(spot_at(s, by.first).filter(|a| a.distance(by.second) > qymcad_math::tol::SAME_POINT.mm))
}

/// The check of an arc of an ellipse: its centre is there, the ellipse has a size and the arc a length.
fn ellipse_arc_check(s: &SketchRec, by: &EllipseArcBy) -> Result<(), Refusal> {
    spot_there(s, by.ellipse.centre)?;
    sized(ellipse_at(s, by.ellipse).filter(|_| by.start.distance(by.end) > qymcad_math::tol::SAME_POINT.mm))
}

/// `Ok` for a content with more than spaces in it, else the refusal `empty` gives.
fn written(content: &str, empty: fn() -> Refusal) -> Result<(), Refusal> {
    if content.trim().is_empty() { Err(empty()) } else { Ok(()) }
}

/// `Ok` when a shape has a size (the shape worked out is there), else the refusal that it has none.
fn sized<T>(found: Option<T>) -> Result<(), Refusal> {
    found.map(|_| ()).ok_or_else(r::no_size)
}

/// A spot of a drawing is a point of the sketch, or a place given in numbers.
fn spot_there(s: &SketchRec, spot: Spot) -> Result<(), Refusal> {
    match spot {
        Spot::On(point) => there(s.points.get(point), AnyId::SketchPoint(point)),
        Spot::At(at) => sized(at.is_finite().then_some(())),
    }
}

/// The check of a circle: its centre is there, a circle touching curves touches two of the sketch at a radius in
/// range, and it has a size.
fn circle_check(view: Checked<'_>, s: &SketchRec, by: &CircleBy) -> Result<(), Refusal> {
    if let CircleBy::Centre { centre, .. } = by {
        spot_there(s, *centre)?;
    }
    if let CircleBy::Touching { curves, radius, .. } = by {
        if curves.len() != 2 {
            return Err(r::touching_two());
        }
        curves.iter().try_for_each(|c| there(s.entities.get(*c), AnyId::Entity(*c)))?;
        judged(view.values, radius, sketch_size_spec(SketchSize::TouchingRadius), "radius")?;
    }
    circle_at(view.values, s, by).map(|_| ()).ok_or_else(|| r::circle_no_size(by))
}

/// The check of an arc: its points are there, an arc drawn on leaves from an end of its curve, and it has a size.
fn arc_check(s: &SketchRec, by: ArcBy) -> Result<(), Refusal> {
    match by {
        ArcBy::Centre { centre, start, .. } => {
            spot_there(s, centre)?;
            spot_there(s, start)?;
        }
        ArcBy::ThreePoints { start, end, .. } => {
            spot_there(s, start)?;
            spot_there(s, end)?;
        }
        ArcBy::Tangent { from, at, .. } => {
            let entity = s.entities.get(from).ok_or_else(|| Refusal::gone(AnyId::Entity(from)))?;
            let ends = super::super::geometry::ends_of(&entity.kind);
            if !ends.is_some_and(|e| e.start == at || e.end == at) {
                return Err(r::not_an_end());
            }
        }
    }
    arc_at(s, by).map(|_| ()).ok_or_else(|| r::arc_no_size(&by))
}
