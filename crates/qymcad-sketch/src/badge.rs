//! The badges of the ties of a sketch: the drawing of each kind of tie on its square, and the badges of the ties a
//! drawing would lay, standing beside their places on the sheet while the pointer moves. The one job owned here: a
//! badge of a tie is drawn by one table (the square, then the drawing of its [`BadgeGlyph`] over it), so every badge
//! of a tie draws its kind alike, a tie a drawing would lay and a constraint of the sketch alike; which ties a drawing
//! lays and where their badges stand are the operations' ([`qymcad_ops::draw_ties`]), which constraints show a badge
//! and where it stands are [`crate::SketchBadges`]'.
//!
//! The sizes are the ones the badges were drawn with: a tie a line would lay on a square of 14 logical points, the
//! drawing 8 across, 11 right of and 11 above the place it names; a constraint of the sketch on a square of 15, the
//! drawing 9 across. Both squares have their corners rounded by 2; the strokes are 1.4 wide (1 for the ticks), the
//! offsets of the strokes from the middle the same at both sizes, only the half size of the drawing grows.

use std::sync::Arc;

use qymcad_doc::{Id, SketchRec};
use qymcad_math::{Point2, tol};
use qymcad_ops::{TieKind, TieMark};
use qymcad_pick::BadgeGlyph;
use qymcad_raster::{Anchor, GlyphPiece, GlyphShape, Overlay, OverlayList, OverlayRole};
use qymcad_view::ScreenVec;

/// Half the side of the square of the badge of a tie a drawing would lay, logical points.
const TIE_HALF_SIDE: f64 = 7.0;

/// Half the side of the square of the badge of a constraint of the sketch, logical points: a point wider than a tie's,
/// so a constraint laid reads apart from one the pointer offers.
const CONSTRAINT_HALF_SIDE: f64 = 7.5;

/// Where a badge stands off the place it names, logical points: right and up, clear of the point or the line there.
const BESIDE: ScreenVec = ScreenVec { x: 11.0, y: -11.0 };

/// How far a second badge of one place stands right of the first, logical points: the side of a square and a gap of
/// 2, so the badges of one place read as a row.
const NEXT: f64 = 16.0;

/// Half the size of the drawing on the badge of a tie a drawing would lay, logical points.
const TIE_HALF_DRAWING: f64 = 4.0;

/// Half the size of the drawing on the badge of a constraint of the sketch, logical points.
const CONSTRAINT_HALF_DRAWING: f64 = 4.5;

/// The width of the strokes of a drawing, logical points.
const STROKE: f64 = 1.4;

/// The width of the ticks and the thin strokes of a drawing, logical points.
const THIN: f64 = 1.0;

/// The radius of a dot of a drawing (a point on a line or a curve), logical points.
const DOT: f64 = 2.0;

/// The radius of the small dot of a drawing (the middle of a pin, of a line through), logical points.
const SMALL_DOT: f64 = 1.6;

/// The radius of the dots of the two sides of a symmetry, logical points.
const SIDE_DOT: f64 = 1.8;

/// The radius the corners of the square of a badge are rounded by, logical points.
const ROUNDING: f64 = 2.0;

/// How many strokes the rounding of one corner of the square is drawn in: 45 deg each, a step of 0.6 points from the
/// arc at a rounding of 2, under a pixel.
const ROUNDING_STEPS: u8 = 2;

/// A point of a drawing, from the middle of its badge.
#[derive(Clone, Copy)]
struct At {
    /// Right.
    x: f64,
    /// Down.
    y: f64,
}

impl At {
    /// The point as a shift of the screen.
    fn vec(self) -> ScreenVec {
        ScreenVec { x: self.x, y: self.y }
    }
}

/// A straight stroke of a drawing, from one point to another.
#[derive(Clone, Copy)]
struct Run {
    /// Where it starts.
    from: At,
    /// Where it ends.
    to: At,
}

/// A stroke of a drawing `width` wide.
fn stroke(run: Run, width: f64) -> GlyphPiece {
    GlyphPiece::Line { points: vec![run.from.vec(), run.to.vec()], width }
}

/// A ring of a drawing, in the width of its strokes or thin.
#[derive(Clone, Copy)]
struct Circle {
    /// Its middle.
    centre: At,
    /// Its radius, logical points.
    radius: f64,
}

/// A ring of a drawing `width` wide.
fn ring(circle: Circle, width: f64) -> GlyphPiece {
    GlyphPiece::Ring { centre: circle.centre.vec(), radius: circle.radius, width }
}

/// A dot of a drawing.
fn dot(circle: Circle) -> GlyphPiece {
    GlyphPiece::Disc { centre: circle.centre.vec(), radius: circle.radius }
}

/// The middle of a drawing.
const MIDDLE: At = At { x: 0.0, y: 0.0 };

/// The level line through the middle of a drawing `2 h` across, the base of several.
fn level(h: f64) -> GlyphPiece {
    stroke(Run { from: At { x: -h, y: 0.0 }, to: At { x: h, y: 0.0 } }, STROKE)
}

/// The drawing of a tie: what each kind of tie shows on the square of its badge, `2 h` across.
fn drawing(glyph: BadgeGlyph, h: f64) -> Vec<GlyphPiece> {
    let at = |x, y| At { x, y };
    match glyph {
        BadgeGlyph::Horizontal => vec![
            level(h),
            stroke(Run { from: at(-h, -3.0), to: at(-h, 3.0) }, THIN),
            stroke(Run { from: at(h, -3.0), to: at(h, 3.0) }, THIN),
        ],
        BadgeGlyph::Vertical => vec![
            stroke(Run { from: at(0.0, -h), to: at(0.0, h) }, STROKE),
            stroke(Run { from: at(-3.0, -h), to: at(3.0, -h) }, THIN),
            stroke(Run { from: at(-3.0, h), to: at(3.0, h) }, THIN),
        ],
        BadgeGlyph::Coincident => vec![
            ring(Circle { centre: at(-2.0, 0.0), radius: 0.6 * h }, STROKE),
            ring(Circle { centre: at(2.0, 0.0), radius: 0.6 * h }, STROKE),
        ],
        BadgeGlyph::Parallel => {
            vec![
                stroke(Run { from: at(-3.0, -h), to: at(-1.0, h) }, STROKE),
                stroke(Run { from: at(3.0, -h), to: at(5.0, h) }, STROKE),
            ]
        }
        BadgeGlyph::Perpendicular => {
            vec![
                stroke(Run { from: at(0.0, -h), to: at(0.0, h) }, STROKE),
                stroke(Run { from: at(-h, h), to: at(h, h) }, STROKE),
            ]
        }
        BadgeGlyph::Equal => {
            vec![
                stroke(Run { from: at(-h, -2.5), to: at(h, -2.5) }, STROKE),
                stroke(Run { from: at(-h, 2.5), to: at(h, 2.5) }, STROKE),
            ]
        }
        BadgeGlyph::Collinear => vec![level(h), dot(Circle { centre: MIDDLE, radius: SMALL_DOT })],
        BadgeGlyph::Tangent => vec![
            ring(Circle { centre: at(0.0, 2.0), radius: 0.7 * h }, STROKE),
            stroke(Run { from: at(-h, -0.6 * h), to: at(h, -0.6 * h) }, STROKE),
        ],
        BadgeGlyph::Symmetric => vec![
            // the axis dashed: two dashes of 2 with a gap of 2
            stroke(Run { from: at(0.0, -h), to: at(0.0, -2.0) }, THIN),
            stroke(Run { from: MIDDLE, to: at(0.0, 2.0) }, THIN),
            dot(Circle { centre: at(-0.7 * h, 0.0), radius: SIDE_DOT }),
            dot(Circle { centre: at(0.7 * h, 0.0), radius: SIDE_DOT }),
            stroke(Run { from: at(-0.7 * h, 0.0), to: at(-2.0, 0.0) }, THIN),
            stroke(Run { from: at(2.0, 0.0), to: at(0.7 * h, 0.0) }, THIN),
        ],
        BadgeGlyph::Fixed => {
            let s = 0.75 * h;
            let corners = [at(-s, -s), at(s, -s), at(s, s), at(-s, s), at(-s, -s)];
            vec![
                GlyphPiece::Line { points: corners.iter().map(|c| c.vec()).collect(), width: STROKE },
                dot(Circle { centre: MIDDLE, radius: SMALL_DOT }),
            ]
        }
        BadgeGlyph::PointOnLine => vec![level(h), dot(Circle { centre: MIDDLE, radius: DOT })],
        BadgeGlyph::Midpoint => vec![level(h), stroke(Run { from: at(0.0, -0.6 * h), to: at(0.0, 0.6 * h) }, STROKE)],
        BadgeGlyph::PointOnCurve => vec![
            ring(Circle { centre: at(0.0, 0.7 * h), radius: h }, THIN),
            dot(Circle { centre: at(0.0, -0.3 * h), radius: DOT }),
        ],
        BadgeGlyph::Concentric => vec![
            ring(Circle { centre: MIDDLE, radius: h }, STROKE),
            ring(Circle { centre: MIDDLE, radius: 0.5 * h }, STROKE),
        ],
    }
}

/// How big a badge is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeSize {
    /// The badge of a tie a drawing would lay, shown before the click: a square of 14 points, the drawing 8 across.
    Tie,
    /// The badge of a constraint of the sketch: a square of 15 points, the drawing 9 across.
    Constraint,
}

impl BadgeSize {
    /// Half the side of the square, logical points.
    fn half_side(self) -> f64 {
        match self {
            BadgeSize::Tie => TIE_HALF_SIDE,
            BadgeSize::Constraint => CONSTRAINT_HALF_SIDE,
        }
    }

    /// Half the size of the drawing, logical points.
    fn half_drawing(self) -> f64 {
        match self {
            BadgeSize::Tie => TIE_HALF_DRAWING,
            BadgeSize::Constraint => CONSTRAINT_HALF_DRAWING,
        }
    }
}

/// What the colour of the square of a badge says of its constraint, in the order one outranks the next: a badge
/// selected is shown selected whatever else it is, one under the pointer as under it, then an argument, then a repeat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BadgeTone {
    /// It holds with the others (green in the factory schemes); every tie a drawing would lay is shown so.
    Holds,
    /// It is selected (amber).
    Picked,
    /// It is under the pointer (blue).
    UnderPointer,
    /// It argues with the others: they cannot all hold (red, the colour of an error).
    Conflict,
    /// The others hold it already, so it could be deleted (orange-yellow, the colour of a warning).
    Redundant,
}

impl BadgeTone {
    /// The meaning the square is drawn in.
    #[must_use]
    pub fn role(self) -> OverlayRole {
        match self {
            BadgeTone::Holds => OverlayRole::Badge,
            BadgeTone::Picked => OverlayRole::BadgePicked,
            BadgeTone::UnderPointer => OverlayRole::BadgeUnderPointer,
            BadgeTone::Conflict => OverlayRole::BadgeArguing,
            BadgeTone::Redundant => OverlayRole::Warning,
        }
    }
}

/// How one badge looks: what it shows, the colour of its square and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BadgeLook {
    /// The drawing on it.
    pub glyph: BadgeGlyph,
    /// The colour of its square.
    pub tone: BadgeTone,
    /// Its size.
    pub size: BadgeSize,
}

impl BadgeLook {
    /// The look of a tie a drawing would lay: in the colour of a tie that holds, at the size of a tie.
    #[must_use]
    pub fn tie(glyph: BadgeGlyph) -> BadgeLook {
        BadgeLook { glyph, tone: BadgeTone::Holds, size: BadgeSize::Tie }
    }
}

/// THE BADGE of a tie standing at `at`: its square in the meaning of its tone ([`BadgeTone::role`]), then the drawing of
/// its glyph over it ([`OverlayRole::BadgeMark`]), both at its size: what a tie a drawing would lay and a constraint of
/// the sketch are shown by.
#[must_use]
pub fn badge(at: Anchor, look: BadgeLook) -> OverlayList {
    let square = GlyphShape { pieces: vec![GlyphPiece::Fill { corners: rounded_square(look.size.half_side()) }] };
    let mark = GlyphShape { pieces: drawing(look.glyph, look.size.half_drawing()) };
    OverlayList::new()
        .with(Overlay::Glyph { at, glyph: Arc::new(square), role: look.tone.role() })
        .with(Overlay::Glyph { at, glyph: Arc::new(mark), role: OverlayRole::BadgeMark })
}

/// The corners of the square of a badge `2 half_side` across, its corners rounded by [`ROUNDING`], clockwise on the
/// screen from the top left.
fn rounded_square(half_side: f64) -> Vec<ScreenVec> {
    let inner = half_side - ROUNDING;
    let middles = [
        At { x: -inner, y: -inner },
        At { x: inner, y: -inner },
        At { x: inner, y: inner },
        At { x: -inner, y: inner },
    ];
    let quarter = std::f64::consts::FRAC_PI_2;
    let mut corners = Vec::new();
    // the corner of the top left starts pointing left (pi, the y of the screen down) and turns a quarter to point up
    for (turned, middle) in (2_u8..).zip(middles) {
        for step in 0..=ROUNDING_STEPS {
            let angle = quarter * (f64::from(turned) + f64::from(step) / f64::from(ROUNDING_STEPS));
            corners.push(ScreenVec { x: middle.x + ROUNDING * angle.cos(), y: middle.y + ROUNDING * angle.sin() });
        }
    }
    corners
}

/// The badge a tie a drawing lays shows: the constraint the tie is.
fn glyph_of(tie: TieKind) -> BadgeGlyph {
    match tie {
        TieKind::Horizontal => BadgeGlyph::Horizontal,
        TieKind::Vertical => BadgeGlyph::Vertical,
        TieKind::Perpendicular => BadgeGlyph::Perpendicular,
        TieKind::Parallel => BadgeGlyph::Parallel,
        TieKind::Equal => BadgeGlyph::Equal,
        TieKind::Midpoint => BadgeGlyph::Midpoint,
        TieKind::OnCurve => BadgeGlyph::PointOnCurve,
        TieKind::Tangent => BadgeGlyph::Tangent,
    }
}

/// The badges of the ties a drawing would lay, on the sheet of `sketch` turned by `turn`, each beside its place; the
/// badges of one place stand in a row.
pub(crate) fn tie_badges(sketch: Id<SketchRec>, marks: &[TieMark], turn: qymcad_view::SheetTurn) -> OverlayList {
    let mut list = OverlayList::new();
    let mut placed: Vec<Point2> = Vec::new();
    for mark in marks {
        let before = placed.iter().filter(|at| at.distance(mark.at) <= tol::SAME_POINT.mm).count();
        placed.push(mark.at);
        let along = qymcad_value::real(before) * NEXT;
        let shift = ScreenVec { x: BESIDE.x + along, y: BESIDE.y };
        list.items.extend(
            badge(Anchor::Sketch { sketch, at: mark.at, shift }, BadgeLook::tie(glyph_of(mark.tie).as_seen(turn)))
                .items,
        );
    }
    list
}
