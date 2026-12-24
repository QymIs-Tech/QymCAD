//! The marks of the datums at rest and selected: a plane by its outline and its normal, an axis by a line, a point by a
//! cross in a ring. The one job owned here: how a datum of each shape is drawn in the scene.
//!
//! Reported behaviour: a datum plane inside a body is not seen, nothing tells that it is there. A plane and an axis in
//! the 3D view are drawn twice over: solid where nothing stands before it, and dashed over the bodies, so the part of
//! it behind a face or inside a body reads as a line seen through it. Where the solid line shows, the dashes lie on it
//! in its own colour.

use std::sync::Arc;

use qymcad_math::Point3;
use qymcad_raster::{Anchor, Dash, GlyphShape, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_scene::{DatumShape, Paint};
use qymcad_view::ScreenVec;

use super::{MarksView, closed};

/// The width of a datum axis, and of the normal of a datum plane, points.
const AXIS_LINE: f64 = 1.5;
/// The width of a datum axis selected, points.
const AXIS_HOT_LINE: f64 = 2.6;
/// The width of the outline of a datum plane at rest, points.
const PLANE_LINE: f64 = 1.0;
/// The width of the outline of a datum plane selected, points.
const PLANE_HOT_LINE: f64 = 2.0;
/// The length of the normal drawn from the middle of a datum plane, mm.
const NORMAL_MM: f64 = 20.0;
/// The dash of a datum plane or axis seen through a body, logical points: shorter than a construction line's
/// ([`qymcad_raster::CONSTRUCTION_DASH`], 6), so a plane inside a body and a line of a sketch read apart.
const THROUGH_DASH: f64 = 4.0;
/// How far each arm of the cross of a datum point reaches from it, points; selected.
const CROSS: f64 = 4.5;
const CROSS_HOT: f64 = 6.0;
/// The width of the arms of the cross of a datum point, points.
const CROSS_LINE: f64 = 1.6;
/// The radius of the ring of a datum point as a share of its arm.
const RING_SHARE: f64 = 0.7;

/// The marks of a datum of `shape` in the view `view`: a plane by its outline in the colour of a plane at rest with its
/// normal, an axis by a line, all of them seen through the bodies in the 3D view, a point by a cross in a ring; a datum
/// selected bolder, in the colour of the highlight.
pub(super) fn datum_marks(shape: DatumShape, paint: Paint, view: MarksView) -> Vec<Overlay> {
    let hot = paint == Paint::Hot;
    let pick = |plain: OverlayRole| if hot { OverlayRole::Highlight } else { plain };
    match shape {
        DatumShape::Square(drawn) => {
            let origin = drawn.frame.origin;
            let tip = origin + drawn.frame.normal().get() * NORMAL_MM;
            let outline = DatumLine {
                points: closed(&drawn),
                role: pick(OverlayRole::PlaneIdle),
                width: if hot { PLANE_HOT_LINE } else { PLANE_LINE },
            };
            let normal =
                DatumLine { points: Arc::from([origin, tip]), role: OverlayRole::PlaneNormal, width: AXIS_LINE };
            [outline, normal].iter().flat_map(|line| line.marks(view)).collect()
        }
        DatumShape::Piece(piece) => {
            let width = if hot { AXIS_HOT_LINE } else { AXIS_LINE };
            let points = Arc::from([piece.from, piece.to]);
            DatumLine { points, role: pick(OverlayRole::DatumAxis), width }.marks(view)
        }
        DatumShape::Dot(at) => vec![datum_point(at, pick(OverlayRole::DatumPoint), paint)],
    }
}

/// A line of a datum: the outline of a plane, its normal, or an axis.
struct DatumLine {
    points: Arc<[Point3]>,
    role: OverlayRole,
    width: f64,
}

impl DatumLine {
    /// The line hidden by the bodies before it, and in the 3D view its dashes over them. On a sheet the bodies hide it
    /// whole: what is drawn there is the sketch.
    fn marks(&self, view: MarksView) -> Vec<Overlay> {
        let line =
            |stroke| Overlay::Lines { space: Space::World, points: Arc::clone(&self.points), role: self.role, stroke };
        let solid = line(Stroke::solid(self.width));
        match view {
            MarksView::Space => {
                let dash = Dash::Dashed { length: THROUGH_DASH };
                vec![solid, line(Stroke { width: self.width, dash, depth: OverDepth::OnTop })]
            }
            MarksView::Sheet => vec![solid],
        }
    }
}

/// A datum point: a cross with a ring about it, larger when selected.
fn datum_point(at: Point3, role: OverlayRole, paint: Paint) -> Overlay {
    let arm = match paint {
        Paint::Hot => CROSS_HOT,
        Paint::Plain => CROSS,
    };
    let glyph = GlyphShape::cross(qymcad_raster::CrossLook {
        arm,
        arm_width: CROSS_LINE,
        ring: arm * RING_SHARE,
        ring_width: 1.0,
    });
    Overlay::Glyph { at: Anchor::World { at, shift: ScreenVec::ZERO }, glyph: Arc::new(glyph), role }
}
