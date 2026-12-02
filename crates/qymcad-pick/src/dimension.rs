//! A linear dimension of a sketch as it stands on the screen: a distance between two points (aligned, level or
//! upright), from a point to a line, between the edges of two circles, from a curve to a curve. The one job owned
//! here: lay out the line, the extension lines and the caption of a linear dimension once, as the [`DimensionLayout`]
//! the drawing paints and the pick hits.
//!
//! Reported behaviour: the line of a horizontal or a vertical distance was drawn level with (or upright beside) the
//! middle of its points, while the click looked for it square to the straight between them; the drawn line could not
//! be clicked and an undrawn one could. Here the line is laid once, by what the dimension measures.

use core::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::Segment2;
use qymcad_doc::{DimLabel, DistanceAxis, EdgeSide, LabelAlong, LabelStand};
use qymcad_math::{Angle, Length, Point2, Unit2, Vec2, tol};
use qymcad_view::{ScreenPoint, ScreenVec, Sheet};

use crate::layout::DimPart;
use crate::{
    ArrowHead, DimensionOf, HitLayout, HitShape, LabelBox, LayoutElement, LayoutId, Reach, ScreenSegment, Showing,
};

/// How far the line of an aligned dimension left at its default place stands from the straight it measures, in
/// logical points, so it does not lie on the geometry.
const DEFAULT_STAND: f64 = 16.0;

/// The length of an arrow at an end of a dimension line, in logical points.
const ARROW: f64 = 6.0;

/// The gap between the box of a caption and the line it names, in logical points, whatever way the line runs.
/// Reported behaviour: with the middle of the text 8 px off the line, the 40 px wide text of a vertical dimension lay
/// across it.
pub(crate) const TEXT_GAP: f64 = 3.0;

/// The room past an arrow before a caption carried out onto a shelf, in logical points.
const SHELF_LEAD: f64 = 4.0;

/// How the caption of a linear dimension is turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextTurn {
    /// Along the dimension line, read from left to right or from the bottom up: a level caption across a tall narrow
    /// line reads badly and takes room the sheet does not have.
    AlongLine,
    /// Level, whatever way the line runs.
    Level,
}

/// The size of a caption as the drawing measures the words it paints, in logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaptionSize {
    /// Along the text.
    pub width: f64,
    /// Across it.
    pub height: f64,
}

/// A linear dimension to lay out: a distance between two points of the sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The two points it measures between, in sketch units.
    pub between: Segment2,
    /// What it measures.
    pub axis: DistanceAxis,
    /// Where its line and caption stand.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// How its caption is turned.
    pub turn: TextTurn,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

/// A linear dimension laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionLayout {
    id: LayoutId,
    first_extension: ScreenSegment,
    second_extension: ScreenSegment,
    line: ScreenSegment,
    caption: LabelBox,
    shelf: Option<ScreenSegment>,
    elements: Vec<LayoutElement>,
}

impl DimensionLayout {
    /// The extension line from the first point to the dimension line.
    #[must_use]
    pub fn first_extension(&self) -> ScreenSegment {
        self.first_extension
    }

    /// The extension line from the second point to the dimension line.
    #[must_use]
    pub fn second_extension(&self) -> ScreenSegment {
        self.second_extension
    }

    /// The dimension line, an arrow at each end.
    #[must_use]
    pub fn line(&self) -> ScreenSegment {
        self.line
    }

    /// The box of the caption.
    #[must_use]
    pub fn caption(&self) -> LabelBox {
        self.caption
    }

    /// The shelf the caption stands on when it is carried past an arrow.
    #[must_use]
    pub fn shelf(&self) -> Option<ScreenSegment> {
        self.shelf
    }

    /// The heads of the arrows at the two ends of the line, their tips on its ends, each pointing along the line
    /// towards the other end so its strokes run back past the end it stands on (the dimension drawn as `>---<`).
    #[must_use]
    pub fn heads(&self) -> Vec<ArrowHead> {
        let run = self.line.to.since(self.line.from);
        let length = run.length();
        if length <= tol::DIRECTION {
            return Vec::new();
        }
        let way = ScreenVec { x: run.x / length, y: run.y / length };
        vec![
            ArrowHead { tip: self.line.from, way },
            ArrowHead { tip: self.line.to, way: ScreenVec { x: -way.x, y: -way.y } },
        ]
    }
}

impl HitLayout for DimensionLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl LinearDimension {
    /// The dimension laid out on `sheet`. A horizontal distance has its line level, at the middle of its points
    /// shifted by the stand of its label; a vertical one upright; an aligned one along the straight between the points,
    /// shifted square to it by the stand and a default lift off the geometry. A positive stand shifts the line down, to
    /// the right, or to the right of the way from the first point to the second, in the sketch, whichever way the view
    /// is turned, as the released program stood it
    /// (`dims.rs`): a file of the released program and a copy turned by the operations keep their side.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> DimensionLayout {
        let scale = sheet.scale.px_per_mm.max(tol::DIRECTION);
        let stand = match self.label.stand {
            LabelStand::Off(length) => length.mm,
            LabelStand::Default | LabelStand::Toward(_) => 0.0,
        };
        let away = |shift: f64| if shift.abs() > tol::SAME_POINT.mm { shift.signum() } else { 1.0 };
        let Segment2 { from, to } = self.between;
        let middle = from.lerp(to, 0.5);
        let laid = match self.axis {
            DistanceAxis::Horizontal => {
                // down the sheet, as the released program stood a horizontal dimension
                let y = middle.y - stand;
                SheetLine {
                    start: Point2 { x: from.x, y },
                    end: Point2 { x: to.x, y },
                    side: Vec2 { x: 0.0, y: -away(stand) },
                }
            }
            DistanceAxis::Vertical => {
                let x = middle.x + stand;
                SheetLine {
                    start: Point2 { x, y: from.y },
                    end: Point2 { x, y: to.y },
                    side: Vec2 { x: away(stand), y: 0.0 },
                }
            }
            DistanceAxis::Aligned => {
                // the right of the way, as the released program stood it: the corners of a rectangle go round
                // anticlockwise, so its width and height stand outside it
                let normal = -(to - from).unit().unwrap_or(Unit2::X).get().left();
                // the lift off the geometry goes the way the stand goes: a dimension standing left of its way is
                // lifted further left, not back over the line it measures
                let lift = if stand < 0.0 { -DEFAULT_STAND } else { DEFAULT_STAND };
                let shift = stand + lift / scale;
                SheetLine { start: from + normal * shift, end: to + normal * shift, side: normal * away(shift) }
            }
        };
        let laying = Laying {
            layout: self.layout,
            of: self.of,
            caption: self.caption,
            turn: self.turn,
            along: self.label.along,
            shown: self.shown,
        };
        laying.finish(sheet, &laid, self.between)
    }
}

impl Laying {
    /// The layout of the dimension line `laid` (in sketch units) whose extension lines run from the ends of `roots`.
    fn finish(&self, sheet: &Sheet, laid: &SheetLine, roots: Segment2) -> DimensionLayout {
        let line = ScreenSegment { from: sheet.project(laid.start), to: sheet.project(laid.end) };
        let side = sheet.screen_way(laid.side);
        let place = self.caption_place(line, side);
        let parts = [
            Some(DimPart { shape: HitShape::Segment(line), reach: Reach::Curve }),
            Some(DimPart { shape: HitShape::Label(place.caption), reach: Reach::Label }),
            place.shelf.map(|shelf| DimPart { shape: HitShape::Segment(shelf), reach: Reach::Curve }),
        ];
        let elements = self.of.elements(parts.into_iter().flatten(), self.shown);
        DimensionLayout {
            id: self.layout,
            first_extension: ScreenSegment { from: sheet.project(roots.from), to: line.from },
            second_extension: ScreenSegment { from: sheet.project(roots.to), to: line.to },
            line,
            caption: place.caption,
            shelf: place.shelf,
            elements,
        }
    }

    /// Where the caption stands beside `line`, on the side `side`: its box clear of the line by a gap whatever way
    /// the line runs. A caption that does not fit between the arrows is carried past the second arrow onto a shelf; one
    /// led along by hand stands where it was put, the line running on under it as a shelf past an arrow.
    fn caption_place(&self, line: ScreenSegment, side: ScreenVec) -> CaptionPlace {
        let run = line.to.since(line.from);
        let length = run.length();
        let dir = if length > tol::DIRECTION {
            ScreenVec { x: run.x / length, y: run.y / length }
        } else {
            ScreenVec { x: 1.0, y: 0.0 }
        };
        let side_length = side.length();
        let perp = if side_length > tol::DIRECTION {
            ScreenVec { x: side.x / side_length, y: side.y / side_length }
        } else {
            ScreenVec { x: -dir.y, y: dir.x }
        };
        let text = self.caption;
        let fit = match self.turn {
            TextTurn::AlongLine => Fit {
                along: text.width,
                across: 0.5 * text.height + TEXT_GAP,
                turn: Angle::radians(readable(dir.y.atan2(dir.x))),
            },
            TextTurn::Level => Fit {
                along: dir.x.abs() * text.width + dir.y.abs() * text.height,
                across: f64::midpoint(perp.x.abs() * text.width, perp.y.abs() * text.height) + TEXT_GAP,
                turn: Angle::ZERO,
            },
        };
        let along = fit.along;
        let across = fit.across;
        let at = |share: f64| ScreenPoint {
            x: line.from.x + dir.x * share + perp.x * across,
            y: line.from.y + dir.y * share + perp.y * across,
        };
        let on_line = |share: f64| ScreenPoint { x: line.from.x + dir.x * share, y: line.from.y + dir.y * share };
        let caption = |centre: ScreenPoint| LabelBox {
            centre,
            size: ScreenVec { x: text.width, y: text.height },
            turn: fit.turn,
        };
        match self.along {
            LabelAlong::Share(led) => {
                let placed = led.share * length;
                let carried = if placed > length {
                    Some(ScreenSegment { from: line.to, to: on_line(placed + 0.5 * along + TEXT_GAP) })
                } else if placed < 0.0 {
                    Some(ScreenSegment { from: line.from, to: on_line(placed - 0.5 * along - TEXT_GAP) })
                } else {
                    None
                };
                CaptionPlace { caption: caption(at(placed)), shelf: carried }
            }
            LabelAlong::Default if along + 2.0 * ARROW + SHELF_LEAD <= length => {
                CaptionPlace { caption: caption(at(0.5 * length)), shelf: None }
            }
            LabelAlong::Default => CaptionPlace {
                caption: caption(at(length + SHELF_LEAD + TEXT_GAP + 0.5 * along)),
                shelf: Some(ScreenSegment { from: line.to, to: on_line(length + along + 2.0 * TEXT_GAP + SHELF_LEAD) }),
            },
        }
    }
}

/// A distance from a point to the straight a line of the sketch lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLineDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The point, in sketch units.
    pub point: Point2,
    /// The line it is measured to, in sketch units.
    pub line: Segment2,
    /// Where its line and caption stand.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// How its caption is turned.
    pub turn: TextTurn,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

impl PointLineDimension {
    /// The dimension laid out on `sheet`: its line runs from the point square to the straight of the line, to the foot
    /// of the point on it, shifted along that straight by the stand of its label (a positive stand the way the line
    /// runs), so it never lies on the geometry it names. Its caption stands on the side it was led to.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> DimensionLayout {
        let way = (self.line.to - self.line.from).unit().unwrap_or(Unit2::X).get();
        let foot = self.line.from + way * (self.point - self.line.from).dot(way);
        let stand = match self.label.stand {
            LabelStand::Off(length) => length.mm,
            LabelStand::Default | LabelStand::Toward(_) => 0.0,
        };
        let shift = way * stand;
        let side = if stand < 0.0 { way * -1.0 } else { way };
        let laid = SheetLine { start: self.point + shift, end: foot + shift, side };
        let laying = Laying {
            layout: self.layout,
            of: self.of,
            caption: self.caption,
            turn: self.turn,
            along: self.label.along,
            shown: self.shown,
        };
        laying.finish(sheet, &laid, Segment2 { from: self.point, to: foot })
    }
}

/// One end of a distance between the edges of two circles: a centre, the radius of its circle and where on the circle
/// the distance is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeEndAt {
    /// The centre, in sketch units.
    pub centre: Point2,
    /// The radius of the circle about it.
    pub radius: Length,
    /// Where on the circle the distance is taken.
    pub side: EdgeSide,
}

/// A distance between two centres, each end taken at the centre or at the near or far edge of its circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeDistanceDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The first end.
    pub first: EdgeEndAt,
    /// The second end.
    pub second: EdgeEndAt,
    /// Where its line and caption stand.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// How its caption is turned.
    pub turn: TextTurn,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

impl EdgeDistanceDimension {
    /// The places on the two circles the distance is measured between, along the straight through the centres: the
    /// near edge of a circle towards the other centre, the far edge away from it. The residual the solver holds is
    /// `dist(c1, c2) + s1 r1 + s2 r2 - value`, with `s` -1 near, 0 centre, +1 far, and these are its two places.
    #[must_use]
    pub fn places(&self) -> Segment2 {
        let way = (self.second.centre - self.first.centre).unit().unwrap_or(Unit2::X).get();
        let reach = |end: EdgeEndAt| match end.side {
            EdgeSide::Centre => 0.0,
            EdgeSide::Near => -end.radius.mm,
            EdgeSide::Far => end.radius.mm,
        };
        Segment2 {
            from: self.first.centre - way * reach(self.first),
            to: self.second.centre + way * reach(self.second),
        }
    }

    /// The dimension laid out on `sheet`: an aligned distance between its two places.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> DimensionLayout {
        LinearDimension {
            layout: self.layout,
            of: self.of,
            between: self.places(),
            axis: DistanceAxis::Aligned,
            label: self.label,
            caption: self.caption,
            turn: self.turn,
            shown: self.shown,
        }
        .lay(sheet)
    }
}

/// A distance from a point or a curve to a curve of any kind, laid between the two places it is measured between.
/// Where a curve distance is measured (the nearest places, or where two curves run the same way) is the solver's
/// answer; the layout takes the two places as the dimension's maker read them from the solve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveDistanceDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The place on what it is measured from and the place on the curve it is measured to, in sketch units: the two
    /// nearest places the sketch solver measures the distance between (`qymcad_solver::sketch::distance_ends`), so the
    /// line drawn is the distance held. The pick finds no nearest places of its own.
    pub places: Segment2,
    /// Where its line and caption stand.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// How its caption is turned.
    pub turn: TextTurn,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

impl CurveDistanceDimension {
    /// The dimension laid out on `sheet`: an aligned distance between its two places, its line led off square to the
    /// straight between them.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> DimensionLayout {
        LinearDimension {
            layout: self.layout,
            of: self.of,
            between: self.places,
            axis: DistanceAxis::Aligned,
            label: self.label,
            caption: self.caption,
            turn: self.turn,
            shown: self.shown,
        }
        .lay(sheet)
    }
}

/// What a linear dimension is laid with besides its line: whose it is, its caption and how it is shown.
struct Laying {
    layout: LayoutId,
    of: DimensionOf,
    caption: CaptionSize,
    turn: TextTurn,
    along: LabelAlong,
    shown: Showing,
}

/// The dimension line in sketch units and the side its caption stands on.
struct SheetLine {
    start: Point2,
    end: Point2,
    side: Vec2,
}

/// How a caption of a size sits along and across its line, and its turn.
struct Fit {
    along: f64,
    across: f64,
    turn: Angle,
}

/// Where a caption stands and the shelf under it.
struct CaptionPlace {
    caption: LabelBox,
    shelf: Option<ScreenSegment>,
}

/// A turn folded into [-pi/2, pi/2), so a text laid along a line reads from left to right, and along an upright line
/// from the bottom up.
pub(crate) fn readable(angle: f64) -> f64 {
    let folded = (angle + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2;
    if folded >= FRAC_PI_2 { folded - PI } else { folded }
}
