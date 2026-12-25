//! Where a shape a drawing tool would lay, the corners a fillet or a chamfer would cut, the copies an offset would make
//! and the piece a trim would take away stand on the sheet: the lines a tool draws over the view while the pointer
//! moves, before the click or the value that does it; and the marks of a place a break would cut at, an end an
//! extension would pull and where it would land ([`SheetMark`]). The one job owned here: a ghost is worked out by the
//! same geometry the write lays ([`super::shapes`], [`super::corner`], [`super::offset`], [`super::cut`]), so what
//! follows the pointer is what lands, and no tool works a rectangle, a circle through three points, a rounding, an
//! offset, a trim, a break or an extension out a second time.

use qymcad_curve2::{Arc2, Curve, Ends2, Span, Sweep};
use qymcad_doc::{CurveSide, DocView, SketchRec, SplineEnds};
use qymcad_math::{Angle, Length, Point2, tol};

use super::check::{Unworked, circle_at, number, polygon_sides};
use super::corner::{corners, cut_of};
use super::cut::{ExtendPlaces, TrimPlan, break_places, extend_places, extensions, trim_plan};
use super::offset::{Laid, laying, plan};
use super::shapes::{
    ArcAt, CornerAt, arc_at, ellipse_arc_at, ellipse_at, polygon_ring, rect_corners, slot_at, spot_at,
};
use super::sizes::corner_size;
use crate::{BreakAt, CornerCut, CornerTool, ExtendCurve, OffsetItems, Shape, SlotBy, Spot, TextBy, TrimAt};

/// A line of a ghost on the sheet of a sketch, in the coordinates of the sketch. A round line is told as the curves it
/// is, never as points: how finely it is laid is the view's to say, at the scale it is drawn at. Reported behaviour: the
/// circle following the pointer was drawn with corners, a polygon of 32 sides at any zoom.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetLine {
    /// Straight from point to point, in order.
    Through(Vec<Point2>),
    /// Along curves following on, in order.
    Along(Vec<Curve>),
}

impl SheetLine {
    /// A curve as a line of the sheet.
    #[must_use]
    pub fn of_curve(curve: Curve) -> SheetLine {
        SheetLine::Along(vec![curve])
    }

    /// Whether there is a line to draw: two points or a curve at the least.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        match self {
            SheetLine::Through(points) => points.len() >= 2,
            SheetLine::Along(curves) => !curves.is_empty(),
        }
    }

    /// Where the line starts and ends; `None` for one that closes on itself as one curve, and for no line.
    #[must_use]
    pub fn ends(&self) -> Option<Ends2> {
        match self {
            SheetLine::Through(points) => Some(Ends2 { start: *points.first()?, end: *points.last()? }),
            SheetLine::Along(curves) => {
                Some(Ends2 { start: curves.first()?.ends()?.start, end: curves.last()?.ends()?.end })
            }
        }
    }
}

/// The lines of `shape` as the drawing would lay it in `sketch`: the sides of a rectangle, a polygon or a slot, the
/// round of a circle, an arc or an ellipse, the outlines of a text where they stand; the nodes of a spline joined in
/// order, the curve through them being laid by the drawing. Nothing for a point, a note, or a shape of no size (the
/// drawing refuses it). A value typed as a formula is read over the document's names.
#[must_use]
pub fn shape_lines(view: DocView<'_>, sketch: &SketchRec, shape: &Shape) -> Vec<SheetLine> {
    let line = |points: Vec<Point2>| vec![SheetLine::Through(points)];
    let curve = |curve: Curve| vec![SheetLine::of_curve(curve)];
    let found = match shape {
        Shape::Point(_) | Shape::Note(_) => None,
        Shape::Line(by) => Some(through(sketch, &[by.from, by.to], SplineEnds::Open)),
        Shape::Polyline(by) => Some(through(sketch, &by.points, by.ends)),
        Shape::Rect(by) => rect_corners(sketch, *by).map(|c| line(vec![c.first, c.second, c.third, c.fourth, c.first])),
        Shape::Circle(by) => circle_at(&Unworked::of(view), sketch, by).map(|round| {
            curve(Curve::Round(Arc2 {
                centre: round.centre,
                radius: round.radius,
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }))
        }),
        Shape::Arc(by) => arc_at(sketch, *by).and_then(arc_curve).map(curve),
        Shape::Polygon(by) => polygon_sides(&Unworked::of(view), &by.sides).and_then(|sides| {
            let ring = polygon_ring(sketch, by, sides)?;
            Some(line((0..=sides).map(|k| ring.corner(CornerAt { k, sides })).collect()))
        }),
        Shape::Slot(by) => slot(view, sketch, by),
        Shape::Ellipse(by) => ellipse_at(sketch, *by).map(|oval| curve(Curve::Oval(oval))),
        Shape::EllipseArc(by) => ellipse_arc_at(sketch, *by).map(|oval| curve(Curve::Oval(oval))),
        Shape::Spline(by) => Some(spline_tail(sketch, &by.nodes, by.ends)),
        Shape::Text(by) => Some(outlines(view, by)),
    };
    found.unwrap_or_default().into_iter().filter(SheetLine::is_drawn).collect()
}

/// The lines of the corners `cut` would leave: the arc of each rounding between the places it touches its two curves,
/// the cut of each bevel between its two legs, worked out as the write works them out. Nothing for a set that names no
/// corner, or a size that does not fit: the cut refuses it, named.
#[must_use]
pub fn corner_lines(view: DocView<'_>, sketch: &SketchRec, cut: &CornerCut) -> Vec<SheetLine> {
    let Ok(size) = corner_size(&Unworked::of(view), &cut.tool) else { return Vec::new() };
    let Ok(asked) = corners(sketch, &cut.corners) else { return Vec::new() };
    asked
        .iter()
        .filter_map(|one| {
            let laid = cut_of(sketch, one, size)?;
            let straight = SheetLine::Through(vec![laid.first_at, laid.second_at]);
            Some(match laid.centre {
                Some(centre) => {
                    let from = (laid.first_at - centre).heading().to_radians();
                    let to = (laid.second_at - centre).heading().to_radians();
                    let sweep = Angle::radians(to - from).signed().to_radians();
                    if sweep.abs() <= tol::DIRECTION {
                        straight
                    } else {
                        let radius = laid.first_at.distance(centre);
                        SheetLine::of_curve(Curve::Round(Arc2 {
                            centre,
                            radius,
                            start: Angle::radians(from),
                            sweep: Sweep::Part(Angle::radians(sweep)),
                        }))
                    }
                }
                None if matches!(cut.tool, CornerTool::FilletTwo { .. }) => {
                    laid.stretched().map_or(straight, |oval| SheetLine::of_curve(Curve::Oval(oval)))
                }
                None => straight,
            })
        })
        .collect()
}

/// The lines of the copies `op` would make: each chain of the curves offset as the write lays it, a negative distance
/// to the other side, the copies of a chain meeting where their sources meet. Nothing for an offset the operation
/// refuses (towards the centre of a round curve by its radius or more, a distance that does not read).
#[must_use]
pub fn offset_lines(view: DocView<'_>, sketch: &SketchRec, op: &OffsetItems) -> Vec<SheetLine> {
    let Some(distance) = number(&Unworked::of(view), &op.distance) else { return Vec::new() };
    let laid = laying(op, distance);
    let Ok(chains) = plan(sketch, &laid.op, laid.distance) else { return Vec::new() };
    chains.iter().flat_map(Laid::curves).cloned().map(SheetLine::of_curve).collect()
}

/// The side of its curves an offset `op` is laid to so its copies lie nearer `toward`: the copies of either side are
/// laid at the size of the distance asked, as the write lays them, and the side whose copies pass nearer the place is
/// taken, so a pointer beside a chain names its side whichever way each curve of it runs. A negative distance then
/// lays the copies on the side across from the place, as it does from any side. `None` when neither side lays a copy.
#[must_use]
pub fn offset_side(view: DocView<'_>, sketch: &SketchRec, op: &OffsetItems, toward: Point2) -> Option<CurveSide> {
    let distance = number(&Unworked::of(view), &op.distance)?.abs();
    let gap = |side: CurveSide| {
        let asked = OffsetItems { side, ..op.clone() };
        let chains = plan(sketch, &asked, distance).ok()?;
        chains.iter().flat_map(Laid::curves).map(|curve| curve.nearest(toward).point.distance(toward)).reduce(f64::min)
    };
    match (gap(CurveSide::Left), gap(CurveSide::Right)) {
        (Some(left), Some(right)) => Some(if right < left { CurveSide::Right } else { CurveSide::Left }),
        (Some(_), None) => Some(CurveSide::Left),
        (None, Some(_)) => Some(CurveSide::Right),
        (None, None) => None,
    }
}

/// The line of the piece a trim `op` would take away: the curve between the crossings nearest the place on either side,
/// to its end where no crossing stands beyond the place, the whole curve where none crosses it. Nothing for a curve
/// that is not there.
#[must_use]
pub fn trim_lines(sketch: &SketchRec, op: &TrimAt) -> Vec<SheetLine> {
    let Some(curve) = sketch.entities.get(op.entity).and_then(|entity| sketch.curve(entity)) else { return Vec::new() };
    let Some(cut) = trim_plan(sketch, op.entity, op.near) else { return Vec::new() };
    let range = curve.range();
    let gone = match cut {
        TrimPlan::Whole => curve,
        TrimPlan::Head(at) => curve.piece(Span { from: range.from, to: at.t }),
        TrimPlan::Tail(at) => curve.piece(Span { from: at.t, to: range.to }),
        TrimPlan::Middle { before, after } => curve.piece(Span { from: before.t, to: after.t }),
    };
    vec![SheetLine::of_curve(gone)]
}

/// A mark a tool draws at a place of the sheet before the click that does what it marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetMark {
    /// Where it stands, in the coordinates of the sketch.
    pub at: Point2,
    /// What it marks.
    pub kind: MarkKind,
}

/// What a mark of the sheet marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkKind {
    /// A place a break cuts its curve at.
    Cut,
    /// An end an extension pulls, where it stands now.
    Pulled,
    /// Where an end an extension pulls lands.
    Lands,
}

/// The marks of the places a break `op` would cut its curve at: the place of the curve nearest the point, and on a
/// closed curve the place half way round from it too, where the write cuts it. Nothing at an end of the curve, where
/// the break is refused, or for a curve that is not there.
#[must_use]
pub fn break_marks(sketch: &SketchRec, op: &BreakAt) -> Vec<SheetMark> {
    break_places(sketch, op).into_iter().map(|at| SheetMark { at, kind: MarkKind::Cut }).collect()
}

/// The marks of an extension `op`: each end it would pull where it stands now ([`MarkKind::Pulled`]), and where each
/// end that goes would land ([`MarkKind::Lands`]), as the write lays them. An end that meets nothing or is joined to
/// another curve is marked as pulled and lands nowhere.
#[must_use]
pub fn extend_marks(sketch: &SketchRec, op: &ExtendCurve) -> Vec<SheetMark> {
    let ExtendPlaces { pulled, lands } = extend_places(sketch, *op);
    let pulled = pulled.into_iter().map(|at| SheetMark { at, kind: MarkKind::Pulled });
    pulled.chain(lands.into_iter().map(|at| SheetMark { at, kind: MarkKind::Lands })).collect()
}

/// The curves an extension `op` leaves, each stretched curve whole as the write lays it, for its dashed line over the
/// curve it lengthens. Nothing when no end
/// asked for goes.
#[must_use]
pub fn extend_lines(sketch: &SketchRec, op: &ExtendCurve) -> Vec<SheetLine> {
    extensions(sketch, *op)
        .map(|reaches| reaches.iter().map(|reach| SheetLine::of_curve(reach.curve.clone())).collect())
        .unwrap_or_default()
}

/// The arc an arc drawn stands as: counter-clockwise or clockwise from its start to its end, as it turns, read as the
/// document reads the arc it lands ([`Arc2::from_ends`]).
fn arc_curve(at: ArcAt) -> Option<Curve> {
    Arc2::from_ends(at.centre, Ends2 { start: at.start, end: at.end }, at.turning.winding()).map(Curve::Round)
}

/// THE PIECE A SPLINE IS DRAWN ON BY, from its last node to the one the pointer would lay (or back to its first, for
/// a spline the click closes): the spline through the nodes laid stands drawn already, and a line through every node
/// over it says nothing. Reported behaviour: a line ran from node to node over the spline while it was drawn.
fn spline_tail(sketch: &SketchRec, nodes: &[Spot], ends: SplineEnds) -> Vec<SheetLine> {
    let points: Vec<Point2> = nodes.iter().filter_map(|spot| spot_at(sketch, *spot)).collect();
    let from = match ends {
        SplineEnds::Closed => points.last(),
        SplineEnds::Open => points.len().checked_sub(2).and_then(|at| points.get(at)),
    };
    let to = match ends {
        SplineEnds::Closed => points.first(),
        SplineEnds::Open => points.last(),
    };
    vec![SheetLine::Through(from.into_iter().chain(to).copied().collect())]
}

/// The places a chain of lines is drawn through, joined in order, closed when asked: a line is the chain of its two
/// ends.
fn through(sketch: &SketchRec, spots: &[Spot], ends: SplineEnds) -> Vec<SheetLine> {
    let mut points: Vec<Point2> = spots.iter().filter_map(|spot| spot_at(sketch, *spot)).collect();
    if ends == SplineEnds::Closed
        && points.len() > 2
        && let Some(first) = points.first().copied()
    {
        points.push(first);
    }
    vec![SheetLine::Through(points)]
}

/// The two sides and the two end arcs of a slot, where the drawing lays them ([`slot_at`]).
fn slot(view: DocView<'_>, sketch: &SketchRec, by: &SlotBy) -> Option<Vec<SheetLine>> {
    let width = number(&Unworked::of(view), &by.width).filter(|width| *width > tol::SAME_POINT.mm)?;
    let at = slot_at(sketch, by, width)?;
    let half = |centre: Point2, start: Point2| {
        SheetLine::of_curve(Curve::Round(Arc2 {
            centre,
            radius: width / 2.0,
            start: (start - centre).heading(),
            sweep: Sweep::Part(Angle::HALF_TURN),
        }))
    };
    Some(vec![
        SheetLine::Through(vec![at.second + at.up, at.first + at.up]),
        half(at.first, at.first + at.up),
        SheetLine::Through(vec![at.first - at.up, at.second - at.up]),
        half(at.second, at.second - at.up),
    ])
}

/// The outlines of a text where they stand: each loop of a glyph written at the height and the turn of the baseline
/// from where the baseline starts ([`super::glyphs::text_lines`]).
fn outlines(view: DocView<'_>, by: &TextBy) -> Vec<SheetLine> {
    let Some(height) = number(&Unworked::of(view), &by.height).filter(|h| *h > tol::SAME_POINT.mm) else {
        return Vec::new();
    };
    let place = qymcad_curve2::text::TextPlace { height: Length::mm(height), turn: by.turn, at: by.at };
    super::glyphs::text_lines(&by.outlines, place)
}
