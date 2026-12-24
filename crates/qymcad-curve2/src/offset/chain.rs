//! The offset of a chain of curves: every edge offset, neighbours trimmed or run on to meet, the joint of two lines a
//! sharp corner.

use cavalier_contours::polyline::{PlineOffsetOptions, PlineSource, PlineSourceMut, PlineVertex, Polyline};

use qymcad_math::{Point2, Vec2, tol};

use super::{LineJoints, Offset, OffsetRefusal};
use crate::boolean2::{BulgeSpan, LineCorner, Sources, Trace};
use crate::{Contour, Curve, Segment2, TaggedEdge};

/// A share of `1 + distance` within which the centre of a joint arc of the offset stands on a corner of the input:
/// the library places it to the rounding of the coordinates, about 1e-9 of them; 1e-6 accepts it at every size.
const CORNER_SHARE: f64 = 1e-6;

/// How near two places of the laid offset are one. At the library's own 1e-5 the ends of the tiny fold a bend just
/// under the distance leaves are taken for one place: a quarter of an ellipse 1.57 x 3.43 in the corner of a block
/// 24 x 36, offset inwards by 0.777 past its tightest bend of 0.718, came back with nothing, and one of 1.75 x 3.09 by
/// 1.011 came back an open chain. From 3e-6 down both loops are there. Told apart so finely, the places by a fold may
/// close into a piece of their own (1e-5 mm long, by the bend of a spline offset by 2.32): a piece no longer than
/// [`tol::WELD`] is one place to everything that reads it and is left out.
const FINE_PLACES: f64 = 1e-7;

impl<T: Copy> Contour<T> {
    /// The chain laid `by.distance` to `by.side` of itself, looking along it: every edge offset, neighbours trimmed
    /// or run on to meet, the gaps at convex joints rounded by arcs about the input corner, except where two lines
    /// meet, which stay a sharp corner. Each piece carries the tag of the edge it is the offset of; a joint arc
    /// carries the tag of the edge before it. A closed chain may give several loops, an open one several pieces where
    /// it turns back on itself. A chain of one edge is that edge's [`Curve::offset`].
    ///
    /// Reported behaviour: the polyline has no fillets, and the copy is rounded. The joint of two lines therefore
    /// stays sharp.
    ///
    /// # Errors
    ///
    /// The refusals of [`Curve::offset`]; [`OffsetRefusal::CollapsesToNothing`] where nothing of the chain is left.
    pub fn offset(&self, by: Offset) -> Result<Vec<Contour<T>>, OffsetRefusal> {
        self.offset_joined(by, LineJoints::Sharp)
    }

    /// As [`Contour::offset`], the joint of two lines laid as `joints` says: run on to a sharp corner, or rounded by
    /// an arc about the input corner as every other convex joint is. The free contours of a sketch are offset with
    /// their corners rounded, as the released program offset them.
    ///
    /// # Errors
    ///
    /// The refusals of [`Contour::offset`].
    pub fn offset_joined(&self, by: Offset, joints: LineJoints) -> Result<Vec<Contour<T>>, OffsetRefusal> {
        let signed = by.signed();
        if !signed.is_finite() {
            return Err(OffsetRefusal::NotFinite);
        }
        if let [only] = self.edges() {
            return alone(only, by);
        }
        if signed.abs() <= tol::SAME_POINT.mm {
            return Ok(vec![self.clone()]);
        }
        let mut sources = Sources::default();
        let pline = sources.lay(self).ok_or(OffsetRefusal::CollapsesToNothing)?;
        // read by the sharp joints alone: every line is held against every other
        let corners = match joints {
            LineJoints::Sharp => sources.line_corners(),
            LineJoints::Rounded => Vec::new(),
        };
        let traced = sources.traced(Trace { distance: signed });
        let target = |curve: &Curve| curve.offset(by).unwrap_or_default();
        let fine = PlineOffsetOptions { pos_equal_eps: FINE_PLACES, ..PlineOffsetOptions::new() };
        let pieces = pline.parallel_offset_opt(signed, &fine);
        let pieces = if pline.is_closed() { closed_up(pieces) } else { pieces };
        let out: Vec<Contour<T>> = pieces
            .iter()
            .map(|laid| match joints {
                LineJoints::Sharp => sharpened(laid, &corners, signed),
                LineJoints::Rounded => laid.clone(),
            })
            .filter_map(|laid| sources.rebuild_onto(&laid, &traced, &target))
            .filter(|one| one.length() > tol::WELD.mm)
            .collect();
        if out.is_empty() { Err(OffsetRefusal::CollapsesToNothing) } else { Ok(out) }
    }
}

/// The offset of a contour of the one curve `only`.
fn alone<T: Copy>(only: &TaggedEdge<T>, by: Offset) -> Result<Vec<Contour<T>>, OffsetRefusal> {
    let of_curve = |curve| Contour::new(vec![TaggedEdge { curve, tag: only.tag }]).ok();
    Ok(only.curve.offset(by)?.into_iter().filter_map(of_curve).collect())
}

/// THE PIECES OF THE OFFSET OF A CLOSED CHAIN CLOSED UP: the offset of a loop is loops, so the pieces the library left
/// open are run on, the longest first, each to the start nearest its end within [`tol::OFFSET`], till the run comes
/// back to its own start. The library drops a slice of a fold of the laid spline and stitches nothing over the place:
/// of a spline with a waist of 3.18 mm offset by 2.26 the lower loop comes in three pieces 0.004 mm apart, and so do 2
/// such splines in 400. A piece that comes back by itself is a loop of its own, never run on to a loop touching it
/// there. A run with no start so near stays open; one no longer than that distance is a speck of the fold and no loop.
fn closed_up(pieces: Vec<Polyline<f64>>) -> Vec<Polyline<f64>> {
    let mut out: Vec<Polyline<f64>> = Vec::with_capacity(pieces.len());
    let mut open: Vec<Polyline<f64>> = Vec::new();
    for piece in pieces {
        if piece.is_closed() {
            out.push(piece);
        } else if comes_back(&piece) {
            out.push(closed(piece));
        } else {
            open.push(piece);
        }
    }
    open.sort_by(|a, b| a.path_length().total_cmp(&b.path_length()));
    while let Some(mut run) = open.pop() {
        while !comes_back(&run)
            && let Some(at) = nearest_start(&run, &open)
        {
            run.extend_remove_repeat(&open.remove(at), FINE_PLACES);
        }
        if comes_back(&run) {
            out.push(closed(run));
        } else if run.path_length() > tol::OFFSET.mm {
            out.push(run);
        }
    }
    out
}

/// Whether the open `run` comes back to its start within [`tol::OFFSET`], having run farther than that.
fn comes_back(run: &Polyline<f64>) -> bool {
    ends_apart(run) <= tol::OFFSET.mm && run.path_length() > tol::OFFSET.mm
}

/// How far the end of `run` stands from its start.
fn ends_apart(run: &Polyline<f64>) -> f64 {
    let (Some(start), Some(end)) = (run.get(0), run.last()) else { return f64::INFINITY };
    place_of(start).distance(place_of(end))
}

/// Of the pieces `open`, the place of the one that starts nearest the end of `run`, within [`tol::OFFSET`].
fn nearest_start(run: &Polyline<f64>, open: &[Polyline<f64>]) -> Option<usize> {
    let end = place_of(run.last()?);
    let gap = |piece: &Polyline<f64>| piece.get(0).map_or(f64::INFINITY, |start| place_of(start).distance(end));
    let nearest = open.iter().enumerate().min_by(|a, b| gap(a.1).total_cmp(&gap(b.1)))?;
    (gap(nearest.1) <= tol::OFFSET.mm).then_some(nearest.0)
}

/// The open `run` closed, its last vertex left out where it stands on the first.
fn closed(mut run: Polyline<f64>) -> Polyline<f64> {
    if ends_apart(&run) <= FINE_PLACES {
        run.remove_last();
    }
    run.set_is_closed(true);
    run
}

/// Where a vertex stands.
fn place_of(vertex: PlineVertex<f64>) -> Point2 {
    Point2 { x: vertex.x, y: vertex.y }
}

/// The vertices of a span before and after a vertex.
#[derive(Clone, Copy)]
struct Around {
    before: usize,
    after: usize,
}

/// The polyline with every arc the offset put on a convex joint of two lines taken out and the offsets of the two
/// lines run on to meet: an arc centred on a corner of two input lines, of the offset for its radius, between two
/// straight spans. A joint where an arc meets keeps its rounding: two curves do not meet in one point a line can be
/// run to.
///
/// The spans beside the arc need not be the offsets of the corner's own lines: where a short input line is swallowed
/// by the rounding, the arc runs from the offset of one line to the offset of a line farther on. The offset of each of
/// the corner's lines is then run in too, from where it meets the span beside it to where the two meet, so the sharp
/// corner stands where the offsets of its own lines cross. Reported behaviour: an 11-corner polygon of 20 mm offset
/// outward by 40 mm swallowed a side of 5.8 mm in the rounding; the two nearly parallel sides on either side of it
/// were run on to meet 100 mm past the polygon, and the copy turned back on itself there.
///
/// A sharpened corner that would turn a span against the way of its line is left rounded.
fn sharpened(pline: &Polyline<f64>, corners: &[LineCorner], signed: f64) -> Polyline<f64> {
    let spans = Spans { pline, count: pline.vertex_count() };
    let straight = |index: usize| spans.straight(index);
    let joint = Corner { signed, close: CORNER_SHARE * (1.0 + signed.abs()) };
    let mut sharp = chosen_arcs(spans, corners, joint);
    // A sharpened corner that turns a span against its way is put back, and the others are laid again: the spans of a
    // corner end where the next corner moves them.
    loop {
        let laid = lay_sharp(&Unsharp { pline, sharp: &sharp, straight: &straight });
        let wrong = turned_back(&laid, pline, joint.close);
        if wrong.is_empty() {
            return polyline_of(&laid, pline);
        }
        for owner in wrong {
            if let Some(slot) = sharp.get_mut(owner) {
                *slot = None;
            }
        }
    }
}

/// A polyline of the offset read by its vertices, an index taken round its count.
#[derive(Clone, Copy)]
struct Spans<'a> {
    pline: &'a Polyline<f64>,
    count: usize,
}

impl Spans<'_> {
    /// The vertex at `index`, round the count.
    fn vertex(self, index: usize) -> PlineVertex<f64> {
        self.pline.at(index % self.count.max(1))
    }

    /// Where the vertex at `index` stands.
    fn point(self, index: usize) -> Point2 {
        place_of(self.vertex(index))
    }

    /// The vertices of the spans before and after vertex `index`; `None` at an end of an open polyline.
    fn around(self, index: usize) -> Option<Around> {
        let count = self.count;
        if self.pline.is_closed() && count >= 3 {
            Some(Around { before: (index + count - 1) % count, after: index })
        } else if !self.pline.is_closed() && index >= 1 && index + 1 < count {
            Some(Around { before: index - 1, after: index })
        } else {
            None
        }
    }

    /// Whether the span from vertex `index` is straight.
    fn straight(self, index: usize) -> bool {
        self.vertex(index).bulge.abs() <= tol::PARALLEL.to_radians()
    }
}

/// The sharp corner an arc of the offset from vertex `arc_from` becomes: an arc between two straight spans, about a
/// corner of the input's lines at the distance of the offset; `None` for any other span.
fn arc_sharpened(spans: Spans<'_>, corners: &[LineCorner], joint: Corner, arc_from: usize) -> Option<Vec<Sharp>> {
    let arc_to = (arc_from + 1) % spans.count;
    let at_from = spans.around(arc_from)?;
    let at_to = spans.around(arc_to)?;
    if spans.straight(arc_from) || !spans.straight(at_from.before) || !spans.straight(at_to.after) {
        return None;
    }
    let start = spans.point(arc_from);
    let end = spans.point(arc_to);
    let Some(Curve::Round(arc)) = (BulgeSpan { from: start, to: end, bulge: spans.vertex(arc_from).bulge }).curve()
    else {
        return None;
    };
    if (arc.centre.distance(start) - joint.signed.abs()).abs() > joint.close {
        return None;
    }
    let beside = Beside { before: spans.point(at_from.before), start, end, after: spans.point(arc_to + 1) };
    corners
        .iter()
        .filter(|corner| corner.at.distance(arc.centre) < joint.close)
        .find_map(|corner| joint.run_on(corner, &beside))
}

/// The sharp corner chosen for each arc of the offset, by the vertex it starts from.
fn chosen_arcs(spans: Spans<'_>, corners: &[LineCorner], joint: Corner) -> Vec<Option<Vec<Sharp>>> {
    let ends = if spans.pline.is_closed() { spans.count } else { spans.count.saturating_sub(1) };
    let mut sharp: Vec<Option<Vec<Sharp>>> = vec![None; spans.count];
    for arc_from in 0..ends {
        if let Some(found) = arc_sharpened(spans, corners, joint, arc_from)
            && let Some(slot) = sharp.get_mut(arc_from)
        {
            *slot = Some(found);
        }
    }
    sharp
}

/// The arcs whose sharp corners turn a span of `laid` against the way of its line by more than `close`.
fn turned_back(laid: &[Sharp], pline: &Polyline<f64>, close: f64) -> Vec<usize> {
    let mut wrong: Vec<usize> = Vec::new();
    let ends = if pline.is_closed() { laid.len() } else { laid.len().saturating_sub(1) };
    for k in 0..ends {
        let Some(here) = laid.get(k) else { continue };
        let Some(next) = laid.get((k + 1) % laid.len().max(1)) else { continue };
        if here.way.is_some_and(|way| (next.at - here.at).dot(way) < -close) {
            wrong.extend(here.owner);
            wrong.extend(next.owner);
        }
    }
    wrong
}

/// The polyline of the vertices `laid`, closed as `like` is.
fn polyline_of(laid: &[Sharp], like: &Polyline<f64>) -> Polyline<f64> {
    let mut out = if like.is_closed() { Polyline::new_closed() } else { Polyline::new() };
    for v in laid {
        out.add(v.at.x, v.at.y, v.bulge);
    }
    out
}

/// A vertex of a sharpened polyline: where it stands, the bulge of the span from it, the way of the line that span
/// runs along (none for an arc), and the arc whose sharpening put it there (none for a vertex of the offset).
#[derive(Clone, Copy, Debug)]
struct Sharp {
    at: Point2,
    bulge: f64,
    way: Option<Vec2>,
    owner: Option<usize>,
}

/// The straight spans on either side of an arc of the offset: the span before runs from `before` to the arc's
/// `start`, the span after from the arc's `end` to `after`.
#[derive(Clone, Copy, Debug)]
struct Beside {
    before: Point2,
    start: Point2,
    end: Point2,
    after: Point2,
}

/// How a corner is run on: the signed distance of the offset and how near two points stand to be one.
#[derive(Clone, Copy, Debug)]
struct Corner {
    signed: f64,
    close: f64,
}

impl Corner {
    /// The vertices that take the place of the arc on `corner`: where the span before meets the offset of the line
    /// into the corner (where it is not that offset), where the offsets of the two lines meet, and where the offset
    /// of the line out of the corner meets the span after (where it is not that offset). `None` where two of the
    /// lines run along each other.
    fn run_on(self, corner: &LineCorner, beside: &Beside) -> Option<Vec<Sharp>> {
        let into = Ray { from: corner.at + corner.into.left() * self.signed, way: corner.into };
        let out_of = Ray { from: corner.at + corner.out_of.left() * self.signed, way: corner.out_of };
        let before = Ray { from: beside.before, way: beside.start - beside.before };
        let after = Ray { from: beside.end, way: beside.after - beside.end };
        let mut out = Vec::new();
        if beside.start.distance(into.from) > self.close {
            out.push(Sharp { at: before.meet(&into)?, bulge: 0.0, way: Some(into.way), owner: None });
        }
        out.push(Sharp { at: into.meet(&out_of)?, bulge: 0.0, way: Some(out_of.way), owner: None });
        if beside.end.distance(out_of.from) > self.close {
            out.push(Sharp { at: out_of.meet(&after)?, bulge: 0.0, way: Some(after.way), owner: None });
        }
        Some(out)
    }
}

/// A line through a point along a way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ray {
    from: Point2,
    way: Vec2,
}

impl Ray {
    /// The line the segment `side` runs along.
    pub(crate) fn of(side: Segment2) -> Ray {
        Ray { from: side.from, way: side.to - side.from }
    }

    /// Where the two lines cross; `None` where they run along each other.
    pub(crate) fn meet(&self, other: &Ray) -> Option<Point2> {
        let cross = self.way.cross(other.way);
        if cross.abs() <= tol::DIRECTION * (1.0 + self.way.length() * other.way.length()) {
            return None;
        }
        Some(self.from + self.way * ((other.from - self.from).cross(other.way) / cross))
    }
}

/// A polyline of the offset and the arcs chosen to be sharpened.
struct Unsharp<'a> {
    pline: &'a Polyline<f64>,
    /// For every vertex starting an arc that is sharpened, the vertices that take the arc's place.
    sharp: &'a [Option<Vec<Sharp>>],
    /// Whether the span from a vertex is straight.
    straight: &'a dyn Fn(usize) -> bool,
}

/// The vertices of the polyline with the chosen arcs sharpened: an arc's start replaced by the vertices that take its
/// place, its end (the start of the span after) left out.
fn lay_sharp(unsharp: &Unsharp<'_>) -> Vec<Sharp> {
    let Unsharp { pline, sharp, straight } = *unsharp;
    let count = pline.vertex_count();
    let point = |index: usize| place_of(pline.at(index % count.max(1)));
    let chosen = |index: usize| sharp.get(index).and_then(Option::as_ref);
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let before = (index + count - 1) % count;
        if (index > 0 || pline.is_closed()) && chosen(before).is_some() {
            continue;
        }
        if let Some(list) = chosen(index) {
            out.extend(list.iter().map(|v| Sharp { owner: Some(index), ..*v }));
            continue;
        }
        let v: PlineVertex<f64> = pline.at(index);
        let way = straight(index).then(|| point(index + 1) - point(index));
        out.push(Sharp { at: point(index), bulge: v.bulge, way, owner: None });
    }
    out
}
