//! The length of an arc of a sketch as it stands on the screen, drawn as a drawing draws it: a dimension arc about the
//! same centre out past the arc it measures, an extension line from each end of the arc out to it, an arrow at each
//! end along it, the caption over its middle and a small arc over the caption, the mark of an arc length. The one job
//! owned here: lay all of it out once, as the [`ArcLengthLayout`] the drawing paints and the pick hits.

use qymcad_curve2::{Arc2, Ends2};
use qymcad_doc::{DimLabel, LabelStand, Turning};
use qymcad_math::{Angle, Point2, Vec2, tol};
use qymcad_value::{CellSide, grid_cell};
use qymcad_view::{ScreenPoint, ScreenVec, Sheet};

use crate::angle::unit;
use crate::layout::DimPart;
use crate::{
    ArrowHead, CaptionSize, DimensionOf, HitLayout, HitShape, LabelBox, LayoutElement, LayoutId, Reach, ScreenSegment,
    Showing,
};

/// How far the dimension arc stands out past the arc it measures before the stand of its label, in logical points.
const ARC_GAP: f64 = 14.0;

/// How far an extension line runs on past the dimension arc, in logical points.
const OVERSHOOT: f64 = 3.0;

/// The least radius of the dimension arc, as a share of the radius of the arc measured: a label stood far inwards
/// never draws the arc through the centre.
const LEAST_SHARE: f64 = 0.2;

/// How far the middle of the caption stands out past the dimension arc beyond half its height, in logical points.
const CAPTION_LIFT: f64 = 9.0;

/// How far the crown of the mark stands out past the middle of the caption beyond half its height, in logical points.
const MARK_LIFT: f64 = 4.0;

/// The widest the mark spans, in logical points, and how high it bulges.
const MARK_SPAN: f64 = 14.0;
/// See [`MARK_SPAN`].
const MARK_BULGE: f64 = 3.0;

/// The pieces the mark is laid in.
const MARK_PIECES: u32 = 8;

/// The dimension arc is laid in pieces of about this length, in logical points, at least [`ARC_LEAST`] and at most
/// [`ARC_MOST`] of them, as the arc of an angle is.
const ARC_PIECE: f64 = 4.0;
/// The fewest pieces of the dimension arc.
const ARC_LEAST: i64 = 4;
/// The most pieces of the dimension arc.
const ARC_MOST: i64 = 96;

/// The length of an arc to lay out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcLengthDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The centre of the arc, in sketch units.
    pub centre: Point2,
    /// The end the arc starts at, in sketch units.
    pub start: Point2,
    /// The end the arc finishes at, in sketch units.
    pub end: Point2,
    /// The way the arc runs from its start to its end.
    pub turning: Turning,
    /// Where its arc stands: an [`LabelStand::Off`] moves the dimension arc that far out along the radius, in sketch
    /// units, past its default gap.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

/// The length of an arc laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct ArcLengthLayout {
    id: LayoutId,
    arc: Vec<ScreenPoint>,
    extensions: Vec<ScreenSegment>,
    heads: Vec<ArrowHead>,
    caption: LabelBox,
    mark: Vec<ScreenPoint>,
    elements: Vec<LayoutElement>,
}

impl ArcLengthLayout {
    /// The dimension arc, as screen points from its first end to its second.
    #[must_use]
    pub fn arc(&self) -> &[ScreenPoint] {
        &self.arc
    }

    /// The extension lines from the ends of the arc measured out past the dimension arc.
    #[must_use]
    pub fn extensions(&self) -> &[ScreenSegment] {
        &self.extensions
    }

    /// The heads of the arrows at the ends of the dimension arc, each pointing out along it.
    #[must_use]
    pub fn heads(&self) -> &[ArrowHead] {
        &self.heads
    }

    /// The box of the caption, level.
    #[must_use]
    pub fn caption(&self) -> LabelBox {
        self.caption
    }

    /// The mark of an arc length over the caption, as screen points.
    #[must_use]
    pub fn mark(&self) -> &[ScreenPoint] {
        &self.mark
    }
}

impl HitLayout for ArcLengthLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl ArcLengthDimension {
    /// The dimension laid out on `sheet`: the dimension arc at the radius of the arc plus a gap of 14 points and the
    /// stand of its label, swept the way the arc runs; the caption out past its middle with the mark over it.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> ArcLengthLayout {
        let scale = sheet.scale.px_per_mm.max(tol::DIRECTION);
        let radius = self.start.distance(self.centre);
        let stand = match self.label.stand {
            LabelStand::Off(length) => length.mm,
            LabelStand::Default | LabelStand::Toward(_) => 0.0,
        };
        let out_to = (radius + ARC_GAP / scale + stand).max(radius * LEAST_SHARE);
        // the one arc from its ends; one of no radius is laid as a point
        let arc = Arc2::from_ends(self.centre, Ends2 { start: self.start, end: self.end }, self.turning.winding());
        let first = arc.map_or(0.0, |arc| arc.start.to_radians());
        let sweep = arc.map_or(0.0, |arc| arc.sweep.radians());
        let at = |angle: f64, reach: f64| {
            sheet.project(Point2 { x: self.centre.x + reach * angle.cos(), y: self.centre.y + reach * angle.sin() })
        };
        let pieces = grid_cell((sweep.abs() * out_to * scale / ARC_PIECE).ceil(), CellSide::UNIT)
            .unwrap_or(ARC_MOST)
            .clamp(ARC_LEAST, ARC_MOST);
        let count = u32::try_from(pieces).unwrap_or(1);
        let arc: Vec<ScreenPoint> =
            (0..=count).map(|k| at(first + sweep * f64::from(k) / f64::from(count), out_to)).collect();
        let past = out_to + OVERSHOOT / scale;
        let extensions = vec![
            ScreenSegment { from: at(first, radius), to: at(first, past) },
            ScreenSegment { from: at(first + sweep, radius), to: at(first + sweep, past) },
        ];
        let first_piece = arc.windows(2).next();
        let last_piece = arc.windows(2).last();
        let heads = first_piece
            .zip(last_piece)
            .map(|(one, other)| {
                vec![
                    ArrowHead { tip: one[0], way: unit(one[0].since(one[1])) },
                    ArrowHead { tip: other[1], way: unit(other[1].since(other[0])) },
                ]
            })
            .unwrap_or_default();
        let middle = first + 0.5 * sweep;
        // the way out of the middle in the sketch, as the view shows it: its y up the sketch, down the screen
        let out = sheet.screen_way(Vec2::at_heading(Angle::radians(middle)));
        let text = self.caption;
        let lift = 0.5 * text.height + CAPTION_LIFT;
        let centre = at(middle, out_to).moved(ScreenVec { x: out.x * lift, y: out.y * lift });
        let half = 0.5 * text.width.min(MARK_SPAN);
        let side = ScreenVec { x: out.y, y: -out.x };
        let crown_lift = 0.5 * text.height + MARK_LIFT;
        let crown = centre.moved(ScreenVec { x: out.x * crown_lift, y: out.y * crown_lift });
        let mark = (0..=MARK_PIECES)
            .map(|k| {
                let t = 2.0 * f64::from(k) / f64::from(MARK_PIECES) - 1.0;
                let bulge = (1.0 - t * t) * MARK_BULGE;
                crown.moved(ScreenVec { x: side.x * t * half + out.x * bulge, y: side.y * t * half + out.y * bulge })
            })
            .collect();
        let caption = LabelBox { centre, size: ScreenVec { x: text.width, y: text.height }, turn: Angle::ZERO };
        let parts = [
            DimPart { shape: HitShape::Polyline(arc.clone()), reach: Reach::Curve },
            DimPart { shape: HitShape::Label(caption), reach: Reach::Label },
        ];
        let elements = self.of.elements(parts, self.shown);
        ArcLengthLayout { id: self.layout, arc, extensions, heads, caption, mark, elements }
    }
}
