//! What is under the pointer on the sheet of a sketch. The one job owned here: [`pick_sheet`], the hit a hover, a
//! click and the start of a drag all take on a sheet.
//!
//! The order, each step only for what the tool takes:
//! 1. the drawn layouts (handles first, then badges, dimension lines and captions, notes), where they are drawn; a
//!    point within its reach stands over a badge, a dimension and a size caption;
//! 2. the points, the middles of lines, the quadrants of round curves and the places two curves cross where no point
//!    stands (a middle or a quadrant where a point stands is that point, for a tool that takes points), the nearest
//!    within the reach of a point; the origin yields to a point of the person's own standing within reach;
//! 3. the curves, the nearest within the reach of a curve, a construction curve yielding to geometry;
//! 4. the edges of the reference bodies laid on the sheet, the nearest within the reach of a curve, from the same list
//!    the snap reads;
//! 5. the texts, by their drawn box;
//! 6. the closed contours: one whose rim runs within the reach of a curve - inside any contour, only the rims of those
//!    the pointer stands inside ([`crate::rims::rims_taken`]) - else the smallest one around the pointer;
//! 7. the axes of the sheet.
//!
//! Distances are on the screen, in logical points. The distance to a curve is the distance to its nearest place
//! ([`Curve::nearest`]), the one geometry the drawing and every tool read; a curve is never hit by a polyline that
//! the drawing does not lay. Reported behaviour: a trimmed arc was caught where its cut half had been.

use std::cell::OnceCell;

use qymcad_curve2::{At, Contour, Curve, Meeting, Nearby, crossings_near};
use qymcad_doc::{ContourRec, EntityRec, EntityUse, Id, SketchPointRec, SketchRec, TextRec};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Best, Box2, Length, Point2, Span2, Unit2, Vec2, tol};
use qymcad_view::{ScreenPoint, ScreenRect, Sheet};

use crate::layout::{LayoutAsk, Roles, layout_hit};
use crate::rims::{ContourNear, Inside, rims_taken};
use crate::screen::to_rect;
use crate::snap::NEAR_MARGIN;
use crate::{
    Hit, HitLayout, PointerAt, Px, QuadrantSide, Reach, ReachTable, SheetAxis, SheetReference, Showing, SketchHit,
    SketchKind, WantKind, Wants,
};

/// How far a construction curve yields to geometry under the pointer, in logical points: it is taken only where it is
/// nearer by more than this. Yielding over the whole reach of a curve (8 px), the construction circle of a hexagon of
/// radius 7 mm - 0.94 mm, 5.6 px at 6 px/mm, from its sides at most - could not be clicked anywhere.
pub(crate) const CONSTRUCTION_YIELDS: f64 = 2.0;

/// What a point of the sheet is to a pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointRole {
    /// A point the person drew, or one a projection drives.
    Drawn,
    /// The origin of the sketch: a point geometry may be tied to, which yields to a drawn point in the same place.
    /// Reported behaviour: a dimension clicked at zero attached to the anchor of the frame, a point drawn nowhere that
    /// could never be clicked again. The anchor and the axis guides of the frame are never points of a sheet.
    Origin,
}

/// A point shown on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetPoint {
    /// The point.
    pub id: Id<SketchPointRec>,
    /// Where it stands, in sketch units.
    pub at: Point2,
    /// What it is to a pick.
    pub role: PointRole,
}

/// A curve shown on the sheet, as the exact curve it is.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetCurve {
    /// The curve.
    pub id: Id<EntityRec>,
    /// Its exact geometry, as its points stand.
    pub curve: Curve,
    /// Whether it is geometry or a construction aid.
    pub usage: EntityUse,
    /// The points it stands on: a drag of any of them moves the curve, and a snap leaves it alone.
    pub stands_on: Vec<Id<SketchPointRec>>,
    /// Its centre, for a circle, an arc or an ellipse: a snap to that point is a snap to a centre.
    pub centre: Option<Id<SketchPointRec>>,
}

/// A text shown on the sheet, by the box its glyph outlines take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetText {
    /// The text.
    pub id: Id<TextRec>,
    /// The box of its outlines, in sketch units.
    pub bounds: Span2,
}

/// A closed contour shown on the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetContour {
    /// The contour.
    pub id: Id<ContourRec>,
    /// Its exact outline, each edge tagged with the curve it is cut from.
    pub outline: Contour<Id<EntityRec>>,
}

/// What a sketch shows on its sheet: only what is drawn is listed, so only what is drawn is picked. Derived from the
/// document and the solve by the maker of the scene, never stored.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points shown.
    pub points: Vec<SheetPoint>,
    /// The curves shown.
    pub curves: Vec<SheetCurve>,
    /// The texts shown.
    pub texts: Vec<SheetText>,
    /// The closed contours shown.
    pub contours: Vec<SheetContour>,
    /// The edges of the reference bodies laid on the sheet: the face the sketch lies on, the neighbours a sketch in an
    /// assembly is drawn against. The snap and the pick read this one list.
    pub references: Vec<SheetReference>,
    /// Whether the axes of the sheet are drawn.
    pub axes: Showing,
}

impl SheetSketch {
    /// The points standing in the square about `near`, in the order of the list: what a pick measures its distance to.
    /// The rest are passed by comparing two numbers, with no root taken.
    pub(crate) fn points_about(&self, near: Nearby) -> impl Iterator<Item = &SheetPoint> {
        self.points.iter().filter(move |point| stands_about(point.at, near)).inspect(|_| did(WorkKind::PlaceTried, 1))
    }

    /// The curves whose box reaches into the square about `near`, in the order of the list: every curve passing within
    /// it is among them, with its middle, its quadrants and its crossings there.
    pub(crate) fn curves_about(&self, near: Nearby) -> impl Iterator<Item = &SheetCurve> {
        let window = Box2::of_points([near.at]).grown(near.within);
        self.curves
            .iter()
            .filter(move |item| item.curve.held_in().meets(window))
            .inspect(|_| did(WorkKind::PlaceTried, 1))
    }

    /// The edges of the reference bodies whose box reaches into the square about `near`, in the order of the list. A
    /// sketch on a body extruded from a drawing has every edge of it here, each a run of pieces.
    pub(crate) fn references_about(&self, near: Nearby) -> impl Iterator<Item = &SheetReference> {
        let window = Box2::of_points([near.at]).grown(near.within);
        self.references
            .iter()
            .filter(move |edge| edge.held_in().meets(window))
            .inspect(|_| did(WorkKind::PlaceTried, 1))
    }
}

/// Whether `p` stands in the square about `near`: no point outside it is within reach.
pub(crate) fn stands_about(p: Point2, near: Nearby) -> bool {
    (p.x - near.at.x).abs() <= near.within.mm && (p.y - near.at.y).abs() <= near.within.mm
}

/// A curve passing near the pointer and its place nearest to it, sought once for a pick or a snap.
pub(crate) struct NearCurve<'c> {
    pub(crate) item: &'c SheetCurve,
    pub(crate) foot: At,
}

impl SheetCurve {
    /// The curve with its place nearest `near`, where it passes within it.
    pub(crate) fn passing(&self, near: Nearby) -> Option<NearCurve<'_>> {
        Some(NearCurve { item: self, foot: self.curve.nearest_within(near.at, near.within)? })
    }
}

/// How far `within` on the screen and a margin ([`NEAR_MARGIN`]) reach on the sheet.
pub(crate) fn reach_on_sheet(sheet: &Sheet, within: Px) -> Length {
    Length::mm((within.points + NEAR_MARGIN) / sheet.scale.px_per_mm.max(tol::DIRECTION))
}

/// The sheet as it stands in one frame: the sketch shown on it, how it is laid on the screen and the layouts drawn
/// over it.
#[derive(Clone, Copy)]
pub struct SheetScene<'a> {
    /// What the sketch shows.
    pub sketch: &'a SheetSketch,
    /// How the sheet is laid on the screen.
    pub sheet: &'a Sheet,
    /// The layouts drawn over the sheet: badges, dimensions, notes, the handles of the tool in hand.
    pub layouts: &'a [&'a dyn HitLayout],
}

/// The hit the pointer takes on the sheet, for the tool's wish; `None` where nothing it takes is within reach.
///
/// The order is the released sheet's (`sketch_select_click`, `sketch_drag_start`): a handle of the tool in hand, a
/// text, a point within its reach over a mark of a constraint, then the layouts by their rank (a note, the marks of the
/// constraints, the handle of a spline), a point, a curve, an edge of a reference body, a contour, an axis. A text is
/// taken anywhere in its box, over the points and curves within it: the released sheet pressed on a text dragged the
/// text.
#[must_use]
pub fn pick_sheet(scene: &SheetScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Option<Hit> {
    let sketch = scene.sketch.sketch;
    let ask = LayoutAsk { at: at.screen, wants, reach, sketch: Some(sketch), roles: Roles::Every };
    let laid = layout_hit(scene.layouts, &ask);
    let look = Look::new(scene, at.screen, wants, reach);
    let on_sketch = |hit: SketchHit| Hit::Sketch { sketch, hit };
    if let Some(first) = look.taken_first(laid) {
        return Some(first);
    }
    let point = look.point();
    // a point within its reach stands over the marks drawn across it: the line of a diameter through a centre, the
    // badge beside a point (its box, 16 px from the point's corner, touches the point's dot)
    if let Some(hit @ SketchHit::Point(_)) = point
        && laid.as_ref().is_some_and(is_a_mark)
    {
        return Some(on_sketch(hit));
    }
    if laid.is_some() {
        return laid;
    }
    if let Some(hit) = point {
        return Some(on_sketch(hit));
    }
    if let Some(hit) = look.curve() {
        return Some(on_sketch(hit));
    }
    if let Some(hit) = look.reference() {
        return Some(hit);
    }
    if let Some(contour) = look.contour() {
        return Some(Hit::Contour { sketch, contour });
    }
    look.axis().map(on_sketch)
}

/// WHAT STANDS OVER THE SHEET at the pointer, for the tool's wish: a handle of the tool in hand, a text, a glyph, in the
/// order [`pick_sheet`] takes them; `None` where none of them is within reach. What a tool that takes places of the
/// sheet is given before the place the cursor snaps to: the points, the curves and their crossings under it are the
/// snap's to find. Measured on a drawing of 3 236 splines: the whole pick asked first, its crossings among them, took
/// 10 ms a frame of a line being drawn, and its answer gave way to the snap.
#[must_use]
pub fn pick_over_sheet(scene: &SheetScene<'_>, at: PointerAt, wants: &Wants, reach: &ReachTable) -> Option<Hit> {
    let sketch = Some(scene.sketch.sketch);
    let laid = layout_hit(scene.layouts, &LayoutAsk { at: at.screen, wants, reach, sketch, roles: Roles::Every });
    let look = Look::new(scene, at.screen, wants, reach);
    look.taken_first(laid).or_else(|| laid.filter(|hit| matches!(hit, Hit::Glyph { .. })))
}

/// Whether a layout hit is a mark of a constraint ([`SketchHit::Dimension`], [`SketchHit::Badge`],
/// [`SketchHit::SizeCaption`]): what a point within reach stands over.
fn is_a_mark(hit: &Hit) -> bool {
    matches!(
        hit,
        Hit::Sketch { sketch: _, hit: SketchHit::Dimension(_) | SketchHit::Badge(_) | SketchHit::SizeCaption(_) }
    )
}

/// One pick on a sheet.
struct Look<'s, 'a> {
    scene: &'s SheetScene<'a>,
    at: ScreenPoint,
    wants: &'s Wants,
    reach: &'s ReachTable,
    /// The curves about the pointer, found at the first step that asks them.
    about: OnceCell<Vec<&'a SheetCurve>>,
    /// Those passing within the reach of a pick, each with its nearest place.
    passing: OnceCell<Vec<NearCurve<'a>>>,
}

impl<'s, 'a> Look<'s, 'a> {
    fn new(scene: &'s SheetScene<'a>, at: ScreenPoint, wants: &'s Wants, reach: &'s ReachTable) -> Look<'s, 'a> {
        Look { scene, at, wants, reach, about: OnceCell::new(), passing: OnceCell::new() }
    }

    /// What is taken before everything drawn on the sheet: a handle among the layouts (`laid`, the element of them under
    /// the pointer), else a text.
    fn taken_first(&self, laid: Option<Hit>) -> Option<Hit> {
        let sketch = self.scene.sketch.sketch;
        laid.filter(|hit| matches!(hit, Hit::Handle { .. }))
            .or_else(|| self.text().map(|hit| Hit::Sketch { sketch, hit }))
    }

    /// The square of the sheet about the pointer that `within` reaches.
    fn nearby(&self, within: Px) -> Nearby {
        Nearby { at: self.here(), within: reach_on_sheet(self.scene.sheet, within) }
    }

    /// The square the widest reach of a pick of points and curves takes.
    fn widest(&self) -> Nearby {
        let points = self.reach.px(Reach::Point).points.max(self.reach.px(Reach::Curve).points);
        self.nearby(Px { points })
    }

    /// The curves reaching into that square.
    fn about(&self) -> &[&'a SheetCurve] {
        self.about.get_or_init(|| self.scene.sketch.curves_about(self.widest()).collect())
    }

    /// The curves passing within that reach, each with its place nearest the pointer.
    fn passing(&self) -> &[NearCurve<'a>] {
        self.passing.get_or_init(|| self.about().iter().filter_map(|item| item.passing(self.widest())).collect())
    }

    /// How far the sheet point `p` lands from the pointer.
    fn off(&self, p: Point2) -> f64 {
        self.scene.sheet.project(p).distance(self.at)
    }

    /// The sheet point under the pointer.
    fn here(&self) -> Point2 {
        self.scene.sheet.unproject(self.at)
    }

    /// A point, the middle of a line, a quadrant or a crossing of two curves within the reach of a point.
    fn point(&self) -> Option<SketchHit> {
        let within = self.reach.px(Reach::Point).points;
        let mut drawn: Best<f64, SketchHit> = Best::least();
        let mut origin: Best<f64, SketchHit> = Best::least();
        if self.wants.takes_sketch(SketchKind::Point) {
            for point in self.scene.sketch.points_about(self.nearby(self.reach.px(Reach::Point))) {
                let off = self.off(point.at);
                if off > within {
                    continue;
                }
                let slot = match point.role {
                    PointRole::Drawn => &mut drawn,
                    PointRole::Origin => &mut origin,
                };
                slot.offer(off, SketchHit::Point(point.id));
            }
        }
        for place in self.about().iter().flat_map(|item| self.places_of(item, within)) {
            drawn.offer(self.off(place.at), place.hit);
        }
        if self.wants.takes_sketch(SketchKind::Crossing) {
            // a crossing is taken only where it stands nearer than what is found already: the curves farther off than
            // that are not met. Where the splines of a drawing follow on, a point of theirs stands by the pointer
            let nearer = drawn.measure().copied().unwrap_or(within);
            for place in self.crossings(nearer) {
                let off = self.off(place.at);
                if off <= nearer {
                    drawn.offer(off, place.hit);
                }
            }
        }
        drawn.found().or(origin.found())
    }

    /// The places two curves passing within `within` of the pointer cross, where no point of the sketch stands: a
    /// point standing there is the thing the pointer takes, the ends two lines share among them.
    fn crossings(&self, within: f64) -> Vec<Place> {
        let near: Vec<&SheetCurve> =
            self.passing().iter().filter(|near| self.off(near.foot.point) <= within).map(|near| near.item).collect();
        crossings_among(&near, self.nearby(Px { points: within }))
            .into_iter()
            .filter(|found| !self.stands(found.meeting.at))
            .map(|found| {
                let at = found.meeting.at;
                Place { at, hit: SketchHit::Crossing { curve: found.first.id, with: found.second.id, at } }
            })
            .collect()
    }

    /// Whether a point of the sketch stands at `at`: the place is that point, and only the point is offered there.
    fn stands(&self, at: Point2) -> bool {
        let near = Nearby { at, within: tol::SAME_POINT };
        self.scene.sketch.points_about(near).any(|p| p.at.distance(at) <= tol::SAME_POINT.mm)
    }

    /// The middles and quadrants of a curve the tool takes within `within` of the pointer; where a point of the sketch
    /// stands, the point is offered instead to a tool that takes points. A place out of reach is dropped before the
    /// points are walked for it: walked for the middle of every line of the sheet, a frame over a grid of 2 400 lines
    /// measures five million distances.
    fn places_of(&self, item: &SheetCurve, within: f64) -> Vec<Place> {
        let mut places = Vec::new();
        if self.wants.takes_sketch(SketchKind::Midpoint) && matches!(item.curve, Curve::Line(_)) {
            let at = item.curve.half_way().point;
            places.push(Place { at, hit: SketchHit::Midpoint { line: item.id, at } });
        }
        if self.wants.takes_sketch(SketchKind::Quadrant) {
            for found in item.curve.quadrants() {
                if let Some(side) = quadrant_side(&item.curve, found.point) {
                    let at = found.point;
                    places.push(Place { at, hit: SketchHit::Quadrant { curve: item.id, side, at } });
                }
            }
        }
        places.retain(|place| self.off(place.at) <= within);
        if self.wants.takes_sketch(SketchKind::Point) {
            places.retain(|place| !self.stands(place.at));
        }
        places
    }

    /// The nearest curve within the reach of a curve, a construction curve yielding to geometry.
    fn curve(&self) -> Option<SketchHit> {
        if !self.wants.takes_sketch(SketchKind::Curve) {
            return None;
        }
        let within = self.reach.px(Reach::Curve).points;
        let mut best: Best<f64, SketchHit> = Best::least();
        for near in self.passing() {
            let at = near.foot.point;
            let off = self.off(at);
            if off > within {
                continue;
            }
            let ranked = match near.item.usage {
                EntityUse::Geometry => off,
                EntityUse::Construction => off + CONSTRUCTION_YIELDS,
            };
            best.offer(ranked, SketchHit::Curve { curve: near.item.id, at });
        }
        best.found()
    }

    /// The nearest edge of a reference body within the reach of a curve, as the edge of the body it is.
    fn reference(&self) -> Option<Hit> {
        if !self.wants.takes(WantKind::Edge) {
            return None;
        }
        let within = self.reach.px(Reach::Curve).points;
        let about = self.nearby(self.reach.px(Reach::Curve));
        let mut best: Best<f64, Hit> = Best::least();
        for reference in self.scene.sketch.references_about(about) {
            let Some(near) = reference.nearest(about.at) else { continue };
            let off = self.off(near.on_sheet);
            if off <= within {
                best.offer(off, Hit::Edge { item: reference.item, edge: reference.edge, at: near.in_world });
            }
        }
        best.found()
    }

    /// The nearest text whose drawn box the pointer is on or within the reach of a label of.
    fn text(&self) -> Option<SketchHit> {
        if !self.wants.takes_sketch(SketchKind::Text) {
            return None;
        }
        let within = self.reach.px(Reach::Label).points;
        let mut best: Best<f64, SketchHit> = Best::least();
        for text in &self.scene.sketch.texts {
            let off = to_rect(self.at, screen_rect(self.scene.sheet, text.bounds));
            if off <= within {
                best.offer(off, SketchHit::Text(text.id));
            }
        }
        best.found()
    }

    /// The contour whose rim runs nearest within the reach of a curve, of the rims a click may take
    /// ([`crate::rims::rims_taken`]), else the smallest one around the pointer.
    fn contour(&self) -> Option<Id<ContourRec>> {
        if !self.wants.takes(WantKind::Contour) {
            return None;
        }
        let within = self.reach.px(Reach::Curve).points;
        let here = self.here();
        let mut around: Best<f64, Id<ContourRec>> = Best::least();
        let mut near = Vec::new();
        let reach = reach_on_sheet(self.scene.sheet, self.reach.px(Reach::Curve));
        for contour in &self.scene.sketch.contours {
            let off = contour
                .outline
                .edges()
                .iter()
                .filter_map(|edge| edge.curve.nearest_within(here, reach))
                .map(|at| self.off(at.point))
                .fold(f64::INFINITY, f64::min);
            let inside = if contour.outline.contains(here) { Inside::In } else { Inside::Out };
            if inside == Inside::In {
                around.offer(contour.outline.signed_area().abs(), contour.id);
            }
            near.push(ContourNear { item: contour.id, rim: (off <= within).then_some(off), inside });
        }
        let mut rim: Best<f64, Id<ContourRec>> = Best::least();
        for taken in rims_taken(&near) {
            rim.offer(taken.off, taken.item);
        }
        rim.found().or_else(|| around.found())
    }

    /// The nearest axis of the sheet within the reach of a guide, when the axes are drawn.
    fn axis(&self) -> Option<SketchHit> {
        if self.scene.sketch.axes == Showing::Hidden || !self.wants.takes_sketch(SketchKind::Axis) {
            return None;
        }
        let within = self.reach.px(Reach::Guide).points;
        let here = self.here();
        let mut best: Best<f64, SketchHit> = Best::least();
        for axis in [SheetAxis::X, SheetAxis::Y] {
            // the foot of the pointer on the axis, on the screen: the view may be turned, the axis up the screen
            let foot = match axis {
                SheetAxis::X => Point2 { x: here.x, y: 0.0 },
                SheetAxis::Y => Point2 { x: 0.0, y: here.y },
            };
            let off = self.off(foot);
            if off <= within {
                best.offer(off, SketchHit::Axis(axis));
            }
        }
        best.found()
    }
}

/// A place two curves of the sheet cross.
pub(crate) struct CurveCrossing<'c> {
    /// The curve listed first.
    pub(crate) first: &'c SheetCurve,
    /// The curve it crosses, listed after it.
    pub(crate) second: &'c SheetCurve,
    /// Where they cross, with the parameter along each.
    pub(crate) meeting: Meeting,
}

/// Every place about the pointer two of the curves `near` cross by the sketch's stitch, as trim and the corners find
/// them, each pair once, in the order of the list ([`crossings_near`]).
pub(crate) fn crossings_among<'c>(near: &[&'c SheetCurve], about: Nearby) -> Vec<CurveCrossing<'c>> {
    let curves: Vec<&Curve> = near.iter().map(|c| &c.curve).collect();
    crossings_near(&curves, about)
        .into_iter()
        .filter_map(|m| {
            Some(CurveCrossing { first: near.get(m.first)?, second: near.get(m.second)?, meeting: m.meeting })
        })
        .collect()
}

/// A place of the curves a pick may take: a middle, a quadrant or a crossing.
struct Place {
    at: Point2,
    hit: SketchHit,
}

/// Which quadrant of a round curve the point `at` of it is: the end of the curve's own axis it lies along. `None` for
/// a line or a spline.
pub(crate) fn quadrant_side(curve: &Curve, at: Point2) -> Option<QuadrantSide> {
    let axes = match curve {
        Curve::Round(arc) => RoundAxes { centre: arc.centre, first: Unit2::X.get(), second: Unit2::Y.get() },
        Curve::Oval(oval) => RoundAxes { centre: oval.centre, first: oval.major, second: oval.minor },
        Curve::Line(_) | Curve::Spline(_) => return None,
    };
    let from = at - axes.centre;
    let along = from.dot(axes.first) / axes.first.length().max(f64::MIN_POSITIVE);
    let across = from.dot(axes.second) / axes.second.length().max(f64::MIN_POSITIVE);
    Some(if along.abs() >= across.abs() {
        if along >= 0.0 { QuadrantSide::First } else { QuadrantSide::FirstBack }
    } else if across >= 0.0 {
        QuadrantSide::Second
    } else {
        QuadrantSide::SecondBack
    })
}

/// The centre and the two axes of a round curve.
struct RoundAxes {
    centre: Point2,
    first: Vec2,
    second: Vec2,
}

/// The screen rectangle a box of the sheet lands on, whichever way the view is turned: the corners projected, the least
/// and the most of each taken.
pub(crate) fn screen_rect(sheet: &Sheet, bounds: Span2) -> ScreenRect {
    let one = sheet.project(bounds.min);
    let other = sheet.project(bounds.max);
    ScreenRect {
        min: ScreenPoint { x: one.x.min(other.x), y: one.y.min(other.y) },
        max: ScreenPoint { x: one.x.max(other.x), y: one.y.max(other.y) },
    }
}
