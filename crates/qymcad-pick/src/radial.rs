//! A radius or a diameter of a circle or an arc as it stands on the screen. The one job owned here: lay out its line
//! from the centre (or across the circle) to the rim, the leader past the rim and the caption once, as the
//! [`RadialLayout`] the drawing paints and the pick hits.

use qymcad_doc::{DimLabel, LabelAlong, LabelStand, RoundSize};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};
use qymcad_view::{ScreenPoint, ScreenVec, Sheet};

use crate::dimension::{TEXT_GAP, readable};
use crate::layout::DimPart;
use crate::{
    CaptionSize, DimensionOf, HitLayout, HitShape, LabelBox, LayoutElement, LayoutId, Reach, ScreenSegment, Showing,
};

/// How far past the rim the leader of a radius runs before it breaks into the shelf its caption stands on, in logical
/// points.
const KNEE: f64 = 14.0;

/// A radius or a diameter to lay out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadialDimension {
    /// The layout it becomes.
    pub layout: LayoutId,
    /// Whose it is: a dimension the sketch holds, or the draft of one drawn alone.
    pub of: DimensionOf,
    /// The centre of the circle, in sketch units.
    pub centre: Point2,
    /// The radius of the circle.
    pub radius: Length,
    /// Whether it measures the radius or the diameter.
    pub size: RoundSize,
    /// Where its leader points and where its caption stands: a [`LabelStand::Toward`] turns the leader, a share along
    /// lays the caption on the line itself.
    pub label: DimLabel,
    /// The size of its caption.
    pub caption: CaptionSize,
    /// Whether dimensions are drawn.
    pub shown: Showing,
}

/// A radius or a diameter laid out on the screen: what the drawing paints and the pick hits.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialLayout {
    id: LayoutId,
    line: ScreenSegment,
    leader: Option<ScreenSegment>,
    caption: LabelBox,
    shelf: Option<ScreenSegment>,
    elements: Vec<LayoutElement>,
}

impl RadialLayout {
    /// The dimension line, an arrow at the rim: from the centre for a radius, across the circle for a diameter.
    #[must_use]
    pub fn line(&self) -> ScreenSegment {
        self.line
    }

    /// The leader from the rim on out to the knee, when the caption stands on the shelf.
    #[must_use]
    pub fn leader(&self) -> Option<ScreenSegment> {
        self.leader
    }

    /// The box of the caption.
    #[must_use]
    pub fn caption(&self) -> LabelBox {
        self.caption
    }

    /// The shelf the caption stands on past the knee.
    #[must_use]
    pub fn shelf(&self) -> Option<ScreenSegment> {
        self.shelf
    }
}

impl HitLayout for RadialLayout {
    fn id(&self) -> LayoutId {
        self.id
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl RadialDimension {
    /// The dimension laid out on `sheet`. The leader points the way its label turns it (along the sketch's X when
    /// left at the default, whichever way the view is turned); the caption stands on a shelf past the knee, running the way the leader points, or, led along by
    /// hand, on the line itself at the share it was led to, turned along it and kept reading from left to right.
    #[must_use]
    pub fn lay(&self, sheet: &Sheet) -> RadialLayout {
        let turn = match self.label.stand {
            LabelStand::Toward(angle) => angle,
            LabelStand::Default | LabelStand::Off(_) => Angle::ZERO,
        };
        let centre = sheet.project(self.centre);
        let r_px = (self.radius.mm * sheet.scale.px_per_mm).abs();
        // the way of the angle in the sketch, as the view shows it: its y up the sketch, down the screen
        let dir = sheet.screen_way(Vec2::at_heading(turn));
        let at = |share: f64| ScreenPoint { x: centre.x + dir.x * share, y: centre.y + dir.y * share };
        let start = match self.size {
            RoundSize::Radius => centre,
            RoundSize::Diameter => at(-r_px),
        };
        let edge = at(r_px);
        let knee = at(r_px + KNEE);
        let text = self.caption;
        let line = ScreenSegment { from: start, to: edge };
        let placed = match self.label.along {
            LabelAlong::Default => {
                let sign = if dir.x < 0.0 { -1.0 } else { 1.0 };
                let end = knee.moved(ScreenVec { x: sign * (text.width + 2.0 * TEXT_GAP), y: 0.0 });
                let middle = knee
                    .moved(ScreenVec { x: sign * (0.5 * text.width + TEXT_GAP), y: -(0.5 * text.height + TEXT_GAP) });
                let caption =
                    LabelBox { centre: middle, size: ScreenVec { x: text.width, y: text.height }, turn: Angle::ZERO };
                Placed {
                    caption,
                    leader: Some(ScreenSegment { from: edge, to: knee }),
                    shelf: Some(ScreenSegment { from: knee, to: end }),
                }
            }
            LabelAlong::Share(led) => {
                let angle = readable(dir.y.atan2(dir.x));
                let up = ScreenVec { x: angle.sin(), y: -angle.cos() };
                let run = edge.since(start);
                let on = start.moved(ScreenVec { x: run.x * led.share, y: run.y * led.share });
                let lift = 0.5 * text.height + TEXT_GAP;
                let caption = LabelBox {
                    centre: on.moved(ScreenVec { x: up.x * lift, y: up.y * lift }),
                    size: ScreenVec { x: text.width, y: text.height },
                    turn: Angle::radians(angle),
                };
                Placed { caption, leader: None, shelf: None }
            }
        };
        let Placed { caption, leader, shelf } = placed;
        let parts = [
            (r_px > tol::DIRECTION).then_some(DimPart { shape: HitShape::Segment(line), reach: Reach::Curve }),
            leader.map(|piece| DimPart { shape: HitShape::Segment(piece), reach: Reach::Curve }),
            Some(DimPart { shape: HitShape::Label(caption), reach: Reach::Label }),
            shelf.map(|piece| DimPart { shape: HitShape::Segment(piece), reach: Reach::Curve }),
        ];
        let elements = self.of.elements(parts.into_iter().flatten(), self.shown);
        RadialLayout { id: self.layout, line, leader, caption, shelf, elements }
    }
}

/// Where the caption of a radius stands, and the leader and shelf it stands on.
struct Placed {
    caption: LabelBox,
    leader: Option<ScreenSegment>,
    shelf: Option<ScreenSegment>,
}
