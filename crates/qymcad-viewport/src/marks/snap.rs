//! The mark of where the cursor snapped on the sheet of a sketch, by the kind of the snap.

use super::{
    Anchor, Arc, GlyphPiece, GlyphShape, Id, Overlay, OverlayList, OverlayRole, Point2, Point3, Scene, ScreenVec,
    SketchRec, SnapKind, Snapped, tol,
};

/// THE MARK OF WHERE THE CURSOR SNAPPED on the sheet of `sketch`, while a tool lays places of it, by the kind of the
/// snap: a point of the sketch and an end of an edge of the body under the
/// sketch a square, a centre a ring with its dot (4), the middle of a line a triangle (3), a place two
/// curves cross or an edge crosses a curve, an axis or a centre line a diagonal cross (5), a place on a curve or an
/// edge a diamond (6), an axis of the sheet a large cross (2), a node of the grid a small grey cross (1) - each in the
/// colour of its kind. The pointer itself lays nothing.
#[must_use]
pub fn snap_overlays(scene: &Scene, sketch: Id<SketchRec>, snapped: &Snapped) -> OverlayList {
    let mut list = OverlayList::new();
    let Some(shown) = scene.sketch(sketch) else { return list };
    let found = match snapped.kind {
        SnapKind::End(point) => {
            let centre = shown.points.iter().find(|p| p.id == point).is_some_and(|point| {
                shown
                    .curves
                    .iter()
                    .any(|c| round_centre(&c.curve).is_some_and(|at| at.distance(point.at) <= tol::SAME_POINT.mm))
            });
            Some(if centre { SnapMark::Centre } else { SnapMark::End })
        }
        SnapKind::Centre(_) => Some(SnapMark::Centre),
        SnapKind::ReferenceEnd { edge: _ } | SnapKind::Closing => Some(SnapMark::End),
        SnapKind::Middle { line: _ } => Some(SnapMark::Middle),
        SnapKind::Crossing { curve: _, with: _ } | SnapKind::ReferenceCrossing { edge: _, with: _ } => {
            Some(SnapMark::Crossing)
        }
        SnapKind::Quadrant { curve: _ }
        | SnapKind::Touch { curve: _ }
        | SnapKind::HalfWay { curve: _ }
        | SnapKind::GridOnLine { line: _ }
        | SnapKind::OnCurve { curve: _ }
        | SnapKind::GridOnReference { edge: _ }
        | SnapKind::OnReference { edge: _ }
        | SnapKind::OnCentreLine { circle: _ } => Some(SnapMark::OnCurve),
        SnapKind::Axis(_) => Some(SnapMark::Axis),
        SnapKind::Grid => Some(SnapMark::Grid),
        SnapKind::Free => None,
    };
    list.items.extend(found.map(|mark| Overlay::Glyph {
        at: Anchor::Sketch { sketch, at: snapped.point, shift: ScreenVec::ZERO },
        glyph: Arc::new(GlyphShape { pieces: mark.pieces() }),
        role: mark.role(),
    }));
    list
}

/// THE MARK OF THE MIDDLE OF A LINE at `at` of the world: the triangle a snap to a middle draws, in its colour, as the
/// released view marked a middle under the pointer with nothing in hand.
pub(super) fn middle_mark(at: Point3) -> Overlay {
    let mark = SnapMark::Middle;
    Overlay::Glyph {
        at: Anchor::World { at, shift: ScreenVec::ZERO },
        glyph: Arc::new(GlyphShape { pieces: mark.pieces() }),
        role: mark.role(),
    }
}

/// The centre of a round curve or an ellipse.
fn round_centre(curve: &qymcad_curve2::Curve) -> Option<Point2> {
    match curve {
        qymcad_curve2::Curve::Round(arc) => Some(arc.centre),
        qymcad_curve2::Curve::Oval(oval) => Some(oval.centre),
        qymcad_curve2::Curve::Line(_) | qymcad_curve2::Curve::Spline(_) => None,
    }
}

/// The kinds of the marks of a snap.
#[derive(Clone, Copy)]
enum SnapMark {
    End,
    Centre,
    Middle,
    Crossing,
    OnCurve,
    Axis,
    Grid,
}

/// The half size of a snap mark of a point, points: a square of 10.
const SNAP_HALF: f64 = 5.0;
/// The width of the line of a snap mark, points.
const SNAP_LINE: f64 = 1.5;
/// The half size of the cross of an axis, points.
const AXIS_HALF: f64 = 7.0;

impl SnapMark {
    /// The pieces of the mark, about the place snapped to.
    fn pieces(self) -> Vec<GlyphPiece> {
        let v = |x: f64, y: f64| ScreenVec { x, y };
        let line = |points: Vec<ScreenVec>| GlyphPiece::Line { points, width: SNAP_LINE };
        let r = SNAP_HALF;
        match self {
            SnapMark::End => vec![line(vec![v(-r, -r), v(r, -r), v(r, r), v(-r, r), v(-r, -r)])],
            SnapMark::Centre => vec![
                GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: r + 0.5, width: SNAP_LINE },
                GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: 1.3 },
            ],
            SnapMark::Middle => {
                let t = r + 1.0;
                vec![line(vec![v(0.0, -t), v(t * 0.87, t * 0.5), v(-t * 0.87, t * 0.5), v(0.0, -t)])]
            }
            SnapMark::Crossing => {
                let c = r + 1.0;
                vec![line(vec![v(-c, -c), v(c, c)]), line(vec![v(-c, c), v(c, -c)])]
            }
            SnapMark::OnCurve => vec![line(vec![v(0.0, -r), v(r, 0.0), v(0.0, r), v(-r, 0.0), v(0.0, -r)])],
            SnapMark::Axis => {
                let a = AXIS_HALF;
                vec![line(vec![v(-a, 0.0), v(a, 0.0)]), line(vec![v(0.0, -a), v(0.0, a)])]
            }
            SnapMark::Grid => {
                let g = r - 1.0;
                vec![line(vec![v(-g, 0.0), v(g, 0.0)]), line(vec![v(0.0, -g), v(0.0, g)])]
            }
        }
    }

    /// The meaning its colour is read from.
    fn role(self) -> OverlayRole {
        match self {
            SnapMark::End | SnapMark::Centre | SnapMark::Middle => OverlayRole::SnapEnd,
            SnapMark::Crossing => OverlayRole::SnapCrossing,
            SnapMark::OnCurve => OverlayRole::SnapOnCurve,
            SnapMark::Axis => OverlayRole::SnapAxis,
            SnapMark::Grid => OverlayRole::SnapGrid,
        }
    }
}
