//! The check of a drawing ([`crate::SketchOp::Draw`]): the points it stands on are there, its typed values are in
//! range, and the shape has a size.

use qymcad_doc::{AnyId, Refusal, SketchItemKind, SketchRec};

use super::super::refusals as r;
use super::super::shapes::{arc_at, ellipse_at, rect_corners, spot_at};
use super::{Checked, circle_at, judged, there};
use crate::{ArcBy, CircleBy, DrawShape, Shape, SketchSize, Spot, sketch_item_spec, sketch_size_spec};

/// The check of a drawing: the points it stands on are there, its typed values are in range, it has a size.
pub(in crate::sketch) fn drawing(view: Checked<'_>, draw: &DrawShape) -> Result<(), Refusal> {
    let s = view.sketch(draw.sketch).ok_or_else(|| Refusal::gone(AnyId::Sketch(draw.sketch)))?;
    let spot = |at: &Spot| spot_there(s, *at);
    match &draw.shape {
        Shape::Point(at) => {
            spot(at)?;
            // a point put on a point of the sketch lays nothing; on a point of the sheet's frame it lays a point of its
            // own held there, as the released program laid one at the origin
            match at {
                Spot::On(point) if !s.frame.holds(*point) => Err(r::no_size()),
                Spot::On(_) | Spot::At(_) => Ok(()),
            }
        }
        Shape::Line(line) => {
            spot(&line.from)?;
            spot(&line.to)?;
            let ends = spot_at(s, line.from).zip(spot_at(s, line.to));
            sized(ends.filter(|(a, b)| a.distance(*b) > qymcad_math::tol::SAME_POINT.mm))
        }
        Shape::Polyline(chain) => {
            chain.points.iter().try_for_each(spot)?;
            if chain.points.len() < 2 { Err(r::too_few_points()) } else { Ok(()) }
        }
        Shape::Rect(by) => {
            let first = match by {
                crate::RectBy::Corners { first, .. } | crate::RectBy::ThreePoints { first, .. } => first,
                crate::RectBy::Centre { centre, .. } => centre,
            };
            spot(first)?;
            sized(rect_corners(s, *by))
        }
        Shape::Circle(by) => circle_check(view, s, by),
        Shape::Arc(by) => arc_check(s, *by),
        Shape::Polygon(by) => {
            spot(&by.first)?;
            judged(view.values, &by.sides, sketch_item_spec(SketchItemKind::PolygonSides), "sides")?;
            sized(spot_at(s, by.first).filter(|c| c.distance(by.second) > qymcad_math::tol::SAME_POINT.mm))
        }
        Shape::Slot(by) => {
            spot(&by.first)?;
            judged(view.values, &by.width, sketch_size_spec(SketchSize::SlotWidth), "width")?;
            sized(spot_at(s, by.first).filter(|a| a.distance(by.second) > qymcad_math::tol::SAME_POINT.mm))
        }
        Shape::Ellipse(by) => {
            spot(&by.centre)?;
            sized(ellipse_at(s, *by))
        }
        Shape::EllipseArc(by) => {
            spot(&by.ellipse.centre)?;
            sized(ellipse_at(s, by.ellipse).filter(|_| by.start.distance(by.end) > qymcad_math::tol::SAME_POINT.mm))
        }
        Shape::Spline(by) => {
            by.nodes.iter().try_for_each(spot)?;
            if by.nodes.len() < 2 { Err(r::too_few_points()) } else { Ok(()) }
        }
        Shape::Text(by) => {
            judged(view.values, &by.height, sketch_item_spec(SketchItemKind::TextHeight), "height")?;
            if by.content.trim().is_empty() { Err(r::text_empty()) } else { Ok(()) }
        }
        Shape::Note(by) => {
            if by.content.trim().is_empty() {
                Err(r::note_empty())
            } else {
                Ok(())
            }
        }
    }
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
