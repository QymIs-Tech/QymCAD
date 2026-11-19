//! An angle of a sketch as it stands on the screen: at a vertex between two rays, or between two lines that share no
//! vertex. The one job owned here: lay out its arc, the extension lines carrying a short side to the arc and the
//! caption once, as the [`AngleLayout`] the drawing paints and the pick hits.

use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_doc::{DimLabel, LabelAlong, LabelStand};
use qymcad_math::{Angle, Point2, tol};
use qymcad_value::{CellSide, grid_cell};
use qymcad_view::{ScreenPoint, ScreenVec, Sheet};

use crate::dimension::TEXT_GAP;
use crate::layout::DimPart;
use crate::{
    ArrowHead, CaptionSize, DimensionOf, HitLayout, HitShape, LabelBox, LayoutElement, LayoutId, Reach, ScreenSegment,
    Showing,
};

/// The radius of the arc of an angle left at its default place, in logical points: clear of the vertex mark and
/// short enough to stay inside a small corner.
const ANGLE_ARC: f64 = 24.0;

/// The least turn between the sides, radians, that holds the heads of the arrows: below 0.05 rad (about 3 deg) the two
/// heads stand on one another.
const HEADS_LEAST: f64 = 0.05;

/// How far an extension line runs past the arc, in logical points, as on a drawing.
const OVERSHOOT: f64 = 4.0;

/// The extra room between the arc and the box of its caption, in logical points, beside the gap every caption keeps.
const ARC_CLEAR: f64 = 2.0;

/// The arc is laid in pieces of about this length, in logical points, at least [`ARC_LEAST`] and at most
/// [`ARC_MOST`] of them: four points make a smooth arc on the screen, and 96 pieces bound the work of a large one.
const ARC_PIECE: f64 = 4.0;
/// The fewest pieces of an arc.
const ARC_LEAST: i64 = 4;
/// The most pieces of an arc.
const ARC_MOST: i64 = 96;

/// How long a line is drawn on past its ends to stand for the whole straight it lies on, in millimetres: past the
/// largest sheet a sketch is drawn on, so two lines meeting anywhere on the sheet are found to meet.
const WHOLE_LINE: f64 = 1e5;

/// One side of an angle: its two ends, the way from the vertex to `toward` giving its direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleSide {
    /// The end that gives the side its direction from the vertex, in sketch units.
    pub toward: Point2,
    /// The other end, in sketch units: with `toward` it says how far the side runs, for the extension lines.
    pub back: Point2,
}

/// Where the sides of an angle meet and run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleSides {
    /// Where the sides meet, in sketch units.
    pub vertex: Point2,
    /// The first side, which the angle is measured from.
    pub first: AngleSide,
    /// The second side.
    pub second: AngleSide,
}

/// Two rays out of one vertex: the angle runs from the ray to `from` to the ray to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleRays {
    /// The end of the first ray, which the angle is measured from.
    pub from: Point2,
    /// Where the rays start.
    pub vertex: Point2,
    /// The end of the second ray.
    pub to: Point2,
}

/// Two lines that share no vertex: the first, which the angle is measured from, and the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleLines {
    /// The first line, from its first end to its second.
    pub first: Segment2,
    /// The second line.
    pub second: Segment2,
}

impl AngleSides {
    /// The angle at the vertex between the two rays.
    #[must_use]
    pub fn at_vertex(rays: AngleRays) -> AngleSides {
        let AngleRays { from, vertex, to } = rays;
        AngleSides {
            vertex,
            first: AngleSide { toward: from, back: vertex },
            second: AngleSide { toward: to, back: vertex },
        }
    }

    /// The angle between two lines that share no vertex: the sides meet where their straights cross, each running
    /// from its first end to its second. A side that ends where they meet runs on past that end the way its line runs:
    /// the angle of a chamfer is measured at the end of the cut, and a side from the meeting to that same end has no
    /// length and so no direction. `None` for two parallel lines, which meet nowhere.
    #[must_use]
    pub fn of_lines(lines: AngleLines) -> Option<AngleSides> {
        let AngleLines { first, second } = lines;
        let whole = |line: Segment2| {
            let way = (line.to - line.from).unit()?.get();
            Some(Curve::Line(Segment2 { from: line.from - way * WHOLE_LINE, to: line.to + way * WHOLE_LINE }))
        };
        let meeting = whole(first)?.meet(&whole(second)?, MeetReach::Touch).into_iter().next()?;
        let vertex = meeting.at;
        let side = |line: Segment2| {
            let toward =
                if line.to.distance(vertex) <= tol::WELD.mm { vertex + (line.to - line.from) } else { line.to };
            AngleSide { toward, back: line.from }
        };
        Some(AngleSides { vertex, first: side(first), second: side(second) })
    }
}

/// An angle to lay out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// Where its sides meet and run.
    pub sides: AngleSides,
    /// Where its arc and caption stand: an [`LabelStand::Off`] is the radius of the arc, a share along is the place
    /// of the caption from the first side towards the second, past a side the arc running on to it.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

/// An angle laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct AngleLayout {
    id: LayoutId,
    arc: Vec<ScreenPoint>,
    heads: Vec<ArrowHead>,
    extensions: Vec<ScreenSegment>,
    caption: LabelBox,
    elements: Vec<LayoutElement>,
}

impl AngleLayout {
    /// The arc, as screen points from its first end to its second, an arrow at each end where it meets a side.
    #[must_use]
    pub fn arc(&self) -> &[ScreenPoint] {
        &self.arc
    }

    /// The heads of the arrows where the arc meets the two sides, each pointing at its side from inside the angle; none
    /// for an angle too narrow to hold them.
    #[must_use]
    pub fn heads(&self) -> &[ArrowHead] {
        &self.heads
    }

    /// The extension lines carrying a side shorter than the arc out to it, or one starting past it in to it.
    #[must_use]
    pub fn extensions(&self) -> &[ScreenSegment] {
        &self.extensions
    }

    /// The box of the caption, level.
    #[must_use]
    pub fn caption(&self) -> LabelBox {
        self.caption
    }
}

impl HitLayout for AngleLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl AngleDimension {
    /// The angle laid out on `sheet`: an arc about the vertex from the first side to the second the short way round, at
    /// the radius of the label (or a default distance on the screen), the caption standing wholly outside the arc on the
    /// bisector or at the share it was led to.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> AngleLayout {
        let centre = sheet.project(self.sides.vertex);
        let way_to = |p: Point2| unit(sheet.project(p).since(centre));
        let u = way_to(self.sides.first.toward);
        let v = way_to(self.sides.second.toward);
        let start = u.y.atan2(u.x);
        let sweep = Angle::radians(v.y.atan2(v.x) - start).signed().to_radians();
        let radius = match self.label.stand {
            LabelStand::Off(length) if length.mm > 0.0 => length.mm * sheet.scale.px_per_mm,
            LabelStand::Off(_) | LabelStand::Default | LabelStand::Toward(_) => ANGLE_ARC,
        };
        let share = match self.label.along {
            LabelAlong::Share(led) => led.share,
            LabelAlong::Default => 0.5,
        };
        let low = share.min(0.0);
        let high = share.max(1.0);
        let on_arc = |a: f64| ScreenPoint { x: centre.x + radius * a.cos(), y: centre.y + radius * a.sin() };
        let span = (high - low) * sweep;
        let pieces = grid_cell((span.abs() * radius / ARC_PIECE).ceil(), CellSide::UNIT)
            .unwrap_or(ARC_MOST)
            .clamp(ARC_LEAST, ARC_MOST);
        let count = u32::try_from(pieces).unwrap_or(1);
        let arc: Vec<ScreenPoint> =
            (0..=count).map(|k| on_arc(start + sweep * low + span * f64::from(k) / f64::from(count))).collect();
        let head = |at: f64, turning: f64| ArrowHead {
            tip: on_arc(at),
            way: ScreenVec { x: at.sin() * turning, y: -at.cos() * turning },
        };
        let heads = if sweep.abs() > HEADS_LEAST {
            vec![head(start, sweep.signum()), head(start + sweep, -sweep.signum())]
        } else {
            Vec::new()
        };
        let label_at = start + sweep * share;
        let toward = ScreenVec { x: label_at.cos(), y: label_at.sin() };
        let text = self.caption;
        let clear = f64::midpoint(toward.x.abs() * text.width, toward.y.abs() * text.height) + TEXT_GAP + ARC_CLEAR;
        let caption = LabelBox {
            centre: ScreenPoint {
                x: centre.x + toward.x * (radius + clear),
                y: centre.y + toward.y * (radius + clear),
            },
            size: ScreenVec { x: text.width, y: text.height },
            turn: Angle::ZERO,
        };
        let mut extensions = Vec::new();
        for SideWay { side, dir } in
            [SideWay { side: self.sides.first, dir: u }, SideWay { side: self.sides.second, dir: v }]
        {
            let along = |p: Point2| {
                let d = sheet.project(p).since(centre);
                d.x * dir.x + d.y * dir.y
            };
            let near = along(side.toward).min(along(side.back)).max(0.0);
            let far = along(side.toward).max(along(side.back));
            let point = |reach: f64| ScreenPoint { x: centre.x + dir.x * reach, y: centre.y + dir.y * reach };
            if radius > far + 1.0 {
                extensions.push(ScreenSegment { from: point(far), to: point(radius + OVERSHOOT) });
            } else if radius < near - 1.0 {
                extensions.push(ScreenSegment { from: point(radius - OVERSHOOT), to: point(near) });
            }
        }
        let parts = [
            DimPart { shape: HitShape::Polyline(arc.clone()), reach: Reach::Curve },
            DimPart { shape: HitShape::Label(caption), reach: Reach::Label },
        ];
        let elements = self.of.elements(parts, self.shown);
        AngleLayout { id: self.layout, arc, heads, extensions, caption, elements }
    }
}

/// A side of an angle and its direction on the screen from the vertex.
struct SideWay {
    side: AngleSide,
    dir: ScreenVec,
}

/// A screen direction of unit length; rightwards for none.
pub(crate) fn unit(v: ScreenVec) -> ScreenVec {
    let length = v.length();
    if length > tol::DIRECTION { ScreenVec { x: v.x / length, y: v.y / length } } else { ScreenVec { x: 1.0, y: 0.0 } }
}
