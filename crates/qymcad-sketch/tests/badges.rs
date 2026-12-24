//! The badge of every tie ([`qymcad_sketch::badge`]): its square first, in the colour of a tie that holds, then the
//! drawing of the tie over it at the same place, each drawing its own and lying on its square.

use qymcad_pick::BadgeGlyph;
use qymcad_raster::{Anchor, GlyphPiece, GlyphShape, Overlay, OverlayRole};
use qymcad_sketch::{BadgeLook, badge};
use qymcad_view::{ScreenPoint, ScreenVec};

/// Every drawing a badge shows.
const EVERY_GLYPH: [BadgeGlyph; 14] = [
    BadgeGlyph::Horizontal,
    BadgeGlyph::Vertical,
    BadgeGlyph::Coincident,
    BadgeGlyph::Parallel,
    BadgeGlyph::Perpendicular,
    BadgeGlyph::Equal,
    BadgeGlyph::Collinear,
    BadgeGlyph::Tangent,
    BadgeGlyph::Symmetric,
    BadgeGlyph::Fixed,
    BadgeGlyph::PointOnLine,
    BadgeGlyph::Midpoint,
    BadgeGlyph::PointOnCurve,
    BadgeGlyph::Concentric,
];

/// How far a drawing may stand over the edge of its square, logical points: the ring of a point on a curve stands its
/// stroke over the bottom edge, as the glyph was drawn (0.3 on a tie, 0.65 on a constraint).
const OVER_EDGE: f64 = 1.0;

/// The box of a drawing about its anchor, logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    least: ScreenVec,
    most: ScreenVec,
}

impl Reach {
    /// Nothing reached yet.
    const NONE: Reach = Reach {
        least: ScreenVec { x: f64::INFINITY, y: f64::INFINITY },
        most: ScreenVec { x: f64::NEG_INFINITY, y: f64::NEG_INFINITY },
    };

    /// The box grown to hold a disc about `at` of `radius`.
    fn with(self, at: ScreenVec, radius: f64) -> Reach {
        Reach {
            least: ScreenVec { x: self.least.x.min(at.x - radius), y: self.least.y.min(at.y - radius) },
            most: ScreenVec { x: self.most.x.max(at.x + radius), y: self.most.y.max(at.y + radius) },
        }
    }

    /// Whether `other` lies inside this box.
    /// The box grown by `by` on every side.
    fn grown(self, by: f64) -> Reach {
        Reach {
            least: ScreenVec { x: self.least.x - by, y: self.least.y - by },
            most: ScreenVec { x: self.most.x + by, y: self.most.y + by },
        }
    }

    fn holds(self, other: Reach) -> bool {
        other.least.x >= self.least.x
            && other.least.y >= self.least.y
            && other.most.x <= self.most.x
            && other.most.y <= self.most.y
    }
}

/// How far a drawing reaches, its strokes' widths counted.
fn reach(shape: &GlyphShape) -> Reach {
    shape.pieces.iter().fold(Reach::NONE, |box_, piece| match piece {
        GlyphPiece::Line { points, width } => points.iter().fold(box_, |b, p| b.with(*p, 0.5 * width)),
        GlyphPiece::Fill { corners } => corners.iter().fold(box_, |b, p| b.with(*p, 0.0)),
        GlyphPiece::Ring { centre, radius, width } => box_.with(*centre, radius + 0.5 * width),
        GlyphPiece::Disc { centre, radius } => box_.with(*centre, *radius),
    })
}

/// A glyph of a badge: where it stands, its drawing and its meaning.
struct Drawn<'o> {
    at: Anchor,
    shape: &'o GlyphShape,
    role: OverlayRole,
}

/// The glyphs of a badge in the order drawn; anything else is a fault of the badge.
fn glyphs(overlays: &[Overlay]) -> Vec<Drawn<'_>> {
    overlays
        .iter()
        .map(|overlay| match overlay {
            Overlay::Glyph { at, glyph, role } => Drawn { at: *at, shape: glyph.as_ref(), role: *role },
            Overlay::Lines { .. }
            | Overlay::Curves { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => panic!("a badge is drawn of glyphs only: {overlay:?}"),
        })
        .collect()
}

#[test]
fn every_tie_has_a_badge_of_its_own_drawn_on_its_square() {
    let at = Anchor::Screen(ScreenPoint { x: 40.0, y: 30.0 });
    let mut seen: Vec<GlyphShape> = Vec::new();
    for glyph in EVERY_GLYPH {
        let list = badge(at, BadgeLook::tie(glyph));
        let drawn = glyphs(&list.items);
        assert_eq!(drawn.len(), 2, "{glyph:?}: a square and a drawing");
        let (square, mark) = (&drawn[0], &drawn[1]);
        assert_eq!(square.role, OverlayRole::Badge, "{glyph:?}: the square first");
        assert_eq!(mark.role, OverlayRole::BadgeMark, "{glyph:?}: the drawing over it");
        assert!(square.at == at && mark.at == at, "{glyph:?}: both at the place given");
        assert!(!mark.shape.pieces.is_empty(), "{glyph:?}: the drawing draws something");
        assert!(
            reach(square.shape).grown(OVER_EDGE).holds(reach(mark.shape)),
            "{glyph:?}: the drawing lies on its square"
        );
        assert!(!seen.contains(mark.shape), "{glyph:?}: a drawing no other tie shows");
        seen.push(mark.shape.clone());
    }
}
