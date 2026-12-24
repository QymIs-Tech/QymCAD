//! A BOX LAID OVER THE VIEW IS THE BOX: for any span, in a frame standing anywhere, its veil is the twelve triangles
//! of its six sides, every corner a corner of the span, drawn hidden where the model stands in front, and its lines
//! run along each of the twelve edges of the span once and along nothing else; a span no mesh holds lays nothing.

use std::collections::BTreeSet;

use proptest::prelude::*;
use qymcad_math::{Angle, Placement, Point3, Rotation3, Span3, Unit3, Vec3};
use qymcad_raster::{Cover, OverDepth, Overlay, OverlayRole, VeilLook, box_veil};

const LOOK: VeilLook =
    VeilLook { fill: OverlayRole::Stock, cover: Cover::Veil, outline: OverlayRole::Stock, width: 1.2 };

/// A box and where its frame stands.
#[derive(Clone, Copy)]
struct Stands {
    span: Span3,
    frame: Placement,
}

impl Stands {
    /// A corner of the box by the bits of its far sides, as [`Span3::corners`] numbers them.
    fn corner_of(self, point: Point3) -> Option<usize> {
        self.span.corners().iter().position(|corner| self.frame.point(*corner) == point)
    }
}

/// An edge of the box: the numbers of its two corners, the lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    low: usize,
    high: usize,
}

proptest! {
    #[test]
    fn the_veil_of_a_box_is_its_six_sides_and_its_twelve_edges_once(
        x in -500.0f64..500.0, y in -500.0f64..500.0, z in -500.0f64..500.0,
        w in 0.5f64..300.0, d in 0.5f64..300.0, h in 0.5f64..300.0,
        turn in -360.0f64..360.0, aside in -500.0f64..500.0,
    ) {
        let span = Span3 { min: Point3 { x, y, z }, max: Point3 { x: x + w, y: y + d, z: z + h } };
        let rotation = Rotation3::about(Unit3::Z, Angle::degrees(turn));
        let frame = Placement { rotation, shift: Vec3 { x: aside, y: -aside, z: aside } };
        let stands = Stands { span, frame };
        let mut triangles = 0;
        let mut edges: Vec<Edge> = Vec::new();
        for overlay in box_veil(span, frame, LOOK) {
            match overlay {
                Overlay::Triangles { triangles: laid, role, depth, .. } => {
                    prop_assert_eq!(role, OverlayRole::Stock);
                    prop_assert_eq!(depth, OverDepth::Hidden);
                    for triangle in laid.iter() {
                        for corner in triangle.corners {
                            prop_assert!(stands.corner_of(corner).is_some(), "{corner:?} is no corner");
                        }
                    }
                    triangles += laid.len();
                }
                Overlay::Lines { points, stroke, .. } => {
                    prop_assert_eq!(stroke.depth, OverDepth::Hidden);
                    for pair in points.windows(2) {
                        let a = stands.corner_of(pair[0]).expect("a corner");
                        let b = stands.corner_of(pair[1]).expect("a corner");
                        prop_assert_eq!((a ^ b).count_ones(), 1, "{} to {} crosses the box", a, b);
                        edges.push(Edge { low: a.min(b), high: a.max(b) });
                    }
                }
                other @ (Overlay::Curves { .. }
                | Overlay::ScreenLines { .. }
                | Overlay::Faces { .. }
                | Overlay::Region { .. }
                | Overlay::Glyph { .. }
                | Overlay::Text { .. }
                | Overlay::Layout { .. }
                | Overlay::Kept(_)) => prop_assert!(false, "{:?} in a veil", other),
            }
        }
        prop_assert_eq!(triangles, 12);
        let distinct: BTreeSet<Edge> = edges.iter().copied().collect();
        prop_assert_eq!(edges.len(), 12, "an edge drawn twice");
        prop_assert_eq!(distinct.len(), 12);
    }
}

#[test]
fn a_box_no_mesh_holds_lays_nothing() {
    let span = Span3 { min: Point3 { x: f64::NAN, y: 0.0, z: 0.0 }, max: Point3 { x: 1.0, y: 1.0, z: 1.0 } };
    assert_eq!(box_veil(span, Placement::IDENTITY, LOOK).len(), 0, "a veil laid of no box");
}
