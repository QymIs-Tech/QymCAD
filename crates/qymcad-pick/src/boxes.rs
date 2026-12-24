//! A box drawn on the sheet and what it takes. The one job owned here: [`in_box_sheet`], by the [`BoxRule`] the
//! direction of the box gives.
//!
//! A box drawn rightwards takes what lies wholly inside it; one drawn leftwards takes what it touches too. The rule
//! is read from the box, never chosen by the caller, so the sketch, the profiles and every other place agree. A curve
//! is judged by its exact geometry: it touches the box where it crosses an edge of the box ([`Curve::meet`], the one
//! crossing door) or where it starts inside it, and it lies wholly inside where it starts inside and crosses no edge.
//! The origin is never taken by a box: it is no geometry a person drew. Drawn layouts (dimensions, badges, notes) are
//! not taken by a box either.

use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_math::{Box2, Point2, Span2};
use qymcad_view::{ScreenPoint, ScreenRect};

use crate::sheet::screen_rect;
use crate::{Hit, PointRole, SheetScene, SketchHit, SketchKind, WantKind, Wants};

/// How a box takes what it is drawn over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BoxRule {
    /// What lies wholly inside.
    Window,
    /// What lies inside or crosses an edge.
    Crossing,
}

/// A box drawn on the screen, from where the button went down to where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenBox {
    /// Where the button went down.
    pub from: ScreenPoint,
    /// Where the pointer is.
    pub to: ScreenPoint,
}

impl ScreenBox {
    /// The rule by the direction the box is drawn in: leftwards is a crossing box, any other a window.
    #[must_use]
    pub fn rule(self) -> BoxRule {
        if self.to.x < self.from.x { BoxRule::Crossing } else { BoxRule::Window }
    }

    /// Whether the box takes the drawn rectangle `drawn` by its rule.
    fn takes_rect(self, drawn: ScreenRect) -> bool {
        let rect = self.rect();
        match self.rule() {
            BoxRule::Window => rect.contains(drawn.min) && rect.contains(drawn.max),
            BoxRule::Crossing => drawn.overlaps(rect),
        }
    }

    /// The rectangle the box covers.
    #[must_use]
    pub fn rect(self) -> ScreenRect {
        ScreenRect {
            min: ScreenPoint { x: self.from.x.min(self.to.x), y: self.from.y.min(self.to.y) },
            max: ScreenPoint { x: self.from.x.max(self.to.x), y: self.from.y.max(self.to.y) },
        }
    }
}

/// What a box on the sheet takes, for the tool's wish: the points, the curves, the texts and the closed contours, in
/// the order the sketch lists them.
#[must_use]
pub fn in_box_sheet(scene: &SheetScene<'_>, frame: ScreenBox, wants: &Wants) -> Vec<Hit> {
    let sketch = scene.sketch.sketch;
    let rule = frame.rule();
    let rect = frame.rect();
    let area = SheetBox::of(scene, rect);
    let mut taken = Vec::new();
    let mut take = |hit: SketchHit| taken.push(Hit::Sketch { sketch, hit });
    if wants.takes_sketch(SketchKind::Point) {
        for point in scene.sketch.points.iter().filter(|p| p.role == PointRole::Drawn) {
            if rect.contains(scene.sheet.project(point.at)) {
                take(SketchHit::Point(point.id));
            }
        }
    }
    if wants.takes_sketch(SketchKind::Curve) {
        for item in &scene.sketch.curves {
            if area.takes(&item.curve, rule) {
                take(SketchHit::Curve { curve: item.id, at: item.curve.at(item.curve.range().from) });
            }
        }
    }
    if wants.takes_sketch(SketchKind::Text) {
        for text in &scene.sketch.texts {
            let drawn = screen_rect(scene.sheet, text.bounds);
            if frame.takes_rect(drawn) {
                take(SketchHit::Text(text.id));
            }
        }
    }
    if wants.takes(WantKind::Contour) {
        for contour in &scene.sketch.contours {
            let edges = contour.outline.edges();
            let inside = !edges.is_empty() && edges.iter().all(|edge| area.takes(&edge.curve, BoxRule::Window));
            let touched = edges.iter().any(|edge| area.takes(&edge.curve, BoxRule::Crossing));
            let took = match rule {
                BoxRule::Window => inside,
                BoxRule::Crossing => touched,
            };
            if took {
                taken.push(Hit::Contour { sketch, contour: contour.id });
            }
        }
    }
    taken
}

/// Where a box lies against another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lies {
    /// Wholly inside it, clear of its edges.
    Inside,
    /// Wholly outside it.
    Outside,
    /// Across its edges, or up to them.
    Across,
}

/// The box laid on the sheet: its area and its four edges as curves.
struct SheetBox {
    area: Span2,
    edges: Vec<Curve>,
}

impl SheetBox {
    /// The box covering the screen rectangle `rect`. The sheet is seen square on, so the box stays a box.
    fn of(scene: &SheetScene<'_>, rect: ScreenRect) -> SheetBox {
        let one = scene.sheet.unproject(rect.min);
        let other = scene.sheet.unproject(rect.max);
        let area = Span2 {
            min: Point2 { x: one.x.min(other.x), y: one.y.min(other.y) },
            max: Point2 { x: one.x.max(other.x), y: one.y.max(other.y) },
        };
        let corners = area.corners();
        let edges = (0..corners.len())
            .map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % corners.len()] }))
            .collect();
        SheetBox { area, edges }
    }

    /// Whether `p` lies inside the box, edges included.
    fn holds(&self, p: Point2) -> bool {
        p.x >= self.area.min.x && p.x <= self.area.max.x && p.y >= self.area.min.y && p.y <= self.area.max.y
    }

    /// Where the box `held` lies against this one.
    fn lies(&self, held: Box2) -> Lies {
        let Box2::Spanned(held) = held else { return Lies::Across };
        let (min, max) = (self.area.min, self.area.max);
        if held.min.x > min.x && held.max.x < max.x && held.min.y > min.y && held.max.y < max.y {
            Lies::Inside
        } else if held.min.x > max.x || held.max.x < min.x || held.min.y > max.y || held.max.y < min.y {
            Lies::Outside
        } else {
            Lies::Across
        }
    }

    /// Whether the box takes `curve` by `rule`.
    fn takes(&self, curve: &Curve, rule: BoxRule) -> bool {
        // a curve told by the box it cannot leave is not crossed with the edges: a box over a drawing of 3236 curves
        // took 390 ms to let go
        match self.lies(curve.held_in()) {
            Lies::Inside => return true,
            Lies::Outside => return false,
            Lies::Across => {}
        }
        let starts_inside = self.holds(curve.at(curve.range().from));
        let crosses = self.edges.iter().any(|edge| !curve.meet(edge, MeetReach::Touch).is_empty());
        match rule {
            BoxRule::Window => starts_inside && !crosses,
            BoxRule::Crossing => starts_inside || crosses,
        }
    }
}
