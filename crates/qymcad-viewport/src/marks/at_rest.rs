//! The points and the middles of the arcs of a sketch at rest. The one job owned here: whether each is drawn, and as
//! what, so two layings are told apart without laying either.

use qymcad_math::Point3;
use qymcad_raster::{Overlay, OverlayRole};
use qymcad_scene::{CurveSource, Paint, PointStands, SceneCurve, ScenePoint, SceneSketch, SketchPointRole};
use qymcad_tool::PointsShown;

use super::{Defined, Marking, MarksView, ORIGIN_RING, POINT_DOT, PointsJudged, SHEET_POINT_DOT, defined, dot, ring};

/// The mark of a point of a sketch shown at rest: a drawn one a dot, its origin a ring in space; `None` for one not
/// drawn.
pub(super) fn point_mark(sketch: &SceneSketch, point: &ScenePoint, marking: &Marking<'_>) -> Option<PointMark> {
    if !marking.part.takes(&[point.id]) || !at_rest_shown(point, marking.points) {
        return None;
    }
    let on_sheet = marking.view == MarksView::Sheet;
    let rest = if sketch.look.paint == Paint::Hot { OverlayRole::SketchSelected } else { OverlayRole::SketchLine };
    // a point of the open sketch in the colour of how defined it is: green held, yellow still free, red while the
    // constraints argue (a harmless repeat reddens nothing)
    let role = match marking.points {
        None => rest,
        Some(judged) if judged.arguing.contains(&point.id) => OverlayRole::SketchPointArguing,
        Some(judged) if judged.free.contains(&point.id) => OverlayRole::SketchPointFree,
        Some(_) => OverlayRole::SketchPointHeld,
    };
    let at = sketch.lift(point.at);
    match point.role {
        SketchPointRole::Drawn => {
            Some(PointMark { at, role, shape: PointShape::Dot(if on_sheet { SHEET_POINT_DOT } else { POINT_DOT }) })
        }
        SketchPointRole::Origin if on_sheet => None,
        SketchPointRole::Origin => Some(PointMark { at, role: rest, shape: PointShape::Ring(ORIGIN_RING) }),
    }
}

/// How a point of a sketch at rest is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PointMark {
    at: Point3,
    role: OverlayRole,
    shape: PointShape,
}

/// What a point is drawn as, with the radius of it in points.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PointShape {
    Dot(f64),
    Ring(f64),
}

impl PointMark {
    /// The mark as an overlay.
    pub(super) fn overlay(self) -> Overlay {
        match self.shape {
            PointShape::Dot(radius) => dot(self.at, self.role, radius),
            PointShape::Ring(radius) => ring(self.at, self.role, radius),
        }
    }
}

/// How the middle of an arc of the sketch open is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MiddleLook {
    /// It is not: no arc of the person's own, or no point of its sketch is drawn.
    NotDrawn,
    /// A dot.
    Dot {
        /// Its meaning.
        role: OverlayRole,
        /// Its radius, points.
        radius: f64,
    },
}

/// THE MIDDLE OF EVERY ARC OF THE OPEN SKETCH, a dot on the curve half way between its ends, drawn always as a centre
/// is: an arc is led by it, its ends standing still and its curve through the pointer. In the colour of how defined the
/// arc is. Reported behaviour: an arc had its two ends and its centre but no point on itself to drag its radius by.
pub(super) fn middle_look(curve: &SceneCurve, marking: &Marking<'_>) -> MiddleLook {
    let qymcad_curve2::Curve::Round(arc) = &curve.curve else { return MiddleLook::NotDrawn };
    if curve.source != CurveSource::Own || arc.sweep == qymcad_curve2::Sweep::Whole {
        return MiddleLook::NotDrawn;
    }
    let role = match marking.points.map(|judged| defined(curve, judged)) {
        Some(Defined::Arguing) => OverlayRole::SketchPointArguing,
        Some(Defined::Free) => OverlayRole::SketchPointFree,
        Some(Defined::Held) => OverlayRole::SketchPointHeld,
        None => OverlayRole::SketchLine,
    };
    let radius = if marking.view == MarksView::Sheet { SHEET_POINT_DOT } else { POINT_DOT };
    MiddleLook::Dot { role, radius }
}

/// The dot of the middle of `curve` drawn as `look` says ([`middle_look`]).
pub(super) fn middle_mark(sketch: &SceneSketch, curve: &SceneCurve, look: MiddleLook) -> Option<Overlay> {
    match look {
        MiddleLook::NotDrawn => None,
        MiddleLook::Dot { role, radius } => Some(dot(sketch.lift(curve.curve.half_way().point), role, radius)),
    }
}

/// Whether `point` stands at rest: every point but a point of a curve of the open sketch while its settings show
/// those only when the curve is lit and its constraints do not argue (a point in conflict is drawn always).
fn at_rest_shown(point: &ScenePoint, judged: Option<PointsJudged<'_>>) -> bool {
    let Some(judged) = judged else { return true };
    if judged.arguing.contains(&point.id) {
        return true;
    }
    match (judged.shown, point.stands) {
        (PointsShown::OfCurvesLit, PointStands::OnCurve) => point.role == SketchPointRole::Origin,
        // a centre is drawn always: a circle or a polygon is led by it. Reported behaviour: the centres of circles and
        // polygons were gone, and the shape could not be dragged by them
        (PointsShown::Every, _) | (_, PointStands::Alone | PointStands::Centre) => true,
    }
}
