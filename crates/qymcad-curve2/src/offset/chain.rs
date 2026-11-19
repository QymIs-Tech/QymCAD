//! The offset of a chain of curves: every edge offset, neighbours trimmed or run on to meet, the joint of two lines a
//! sharp corner.

use cavalier_contours::polyline::{PlineSource, PlineSourceMut, PlineVertex, Polyline};

use qymcad_math::{Point2, Vec2, tol};

use super::{LineJoints, Offset, OffsetRefusal};
use crate::boolean2::{BulgeSpan, LineCorner, Sources, Trace};
use crate::{Contour, Curve, TaggedEdge};

/// A share of `1 + distance` within which the centre of a joint arc of the offset stands on a corner of the input:
/// the library places it to the rounding of the coordinates, about 1e-9 of them; 1e-6 accepts it at every size.
const CORNER_SHARE: f64 = 1e-6;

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
            let tag = only.tag;
            return Ok(only
                .curve
                .offset(by)?
                .into_iter()
                .filter_map(|curve| Contour::new(vec![TaggedEdge { curve, tag }]).ok())
                .collect());
        }
        if signed.abs() <= tol::SAME_POINT.mm {
            return Ok(vec![self.clone()]);
        }
        let mut sources = Sources::default();
        let pline = sources.lay(self).ok_or(OffsetRefusal::CollapsesToNothing)?;
        let corners = sources.line_corners();
        let target = |curve: &Curve| curve.offset(by).unwrap_or_default();
        let out: Vec<Contour<T>> = pline
            .parallel_offset(signed)
            .iter()
            .map(|laid| match joints {
                LineJoints::Sharp => sharpened(laid, &corners, signed),
                LineJoints::Rounded => laid.clone(),
            })
            .filter_map(|laid| sources.rebuild_onto(&laid, Trace { distance: signed }, &target))
            .collect();
        if out.is_empty() { Err(OffsetRefusal::CollapsesToNothing) } else { Ok(out) }
    }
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
    let closed = pline.is_closed();
    let count = pline.vertex_count();
    let vertex = |index: usize| -> PlineVertex<f64> { pline.at(index % count.max(1)) };
    let point = |index: usize| {
        let at = vertex(index);
        Point2 { x: at.x, y: at.y }
    };
    let around = |index: usize| -> Option<Around> {
        if closed && count >= 3 {
            Some(Around { before: (index + count - 1) % count, after: index })
        } else if !closed && index >= 1 && index + 1 < count {
            Some(Around { before: index - 1, after: index })
        } else {
            None
        }
    };
    let straight = |index: usize| vertex(index).bulge.abs() <= tol::PARALLEL.to_radians();
    let distance = signed.abs();
    let close = CORNER_SHARE * (1.0 + distance);
    let spans = if closed { count } else { count.saturating_sub(1) };
    let mut sharp: Vec<Option<Vec<Sharp>>> = vec![None; count];
    for arc_from in 0..spans {
        let arc_to = (arc_from + 1) % count;
        let (Some(at_from), Some(at_to)) = (around(arc_from), around(arc_to)) else { continue };
        if straight(arc_from) || !straight(at_from.before) || !straight(at_to.after) {
            continue;
        }
        let (start, end) = (point(arc_from), point(arc_to));
        let Some(Curve::Round(arc)) = (BulgeSpan { from: start, to: end, bulge: vertex(arc_from).bulge }).curve()
        else {
            continue;
        };
        if (arc.centre.distance(start) - distance).abs() > close {
            continue;
        }
        let beside = Beside { before: point(at_from.before), start, end, after: point(arc_to + 1) };
        let laid = Corner { signed, close };
        let found = corners
            .iter()
            .filter(|corner| corner.at.distance(arc.centre) < close)
            .find_map(|corner| laid.run_on(corner, &beside));
        if let (Some(slot), Some(found)) = (sharp.get_mut(arc_from), found) {
            *slot = Some(found);
        }
    }
    // A sharpened corner that turns a span against its way is put back, and the others are laid again: the spans of a
    // corner end where the next corner moves them.
    loop {
        let laid = lay_sharp(&Unsharp { pline, sharp: &sharp, straight: &straight });
        let mut wrong: Vec<usize> = Vec::new();
        let ends = if closed { laid.len() } else { laid.len().saturating_sub(1) };
        for k in 0..ends {
            let (Some(here), Some(next)) = (laid.get(k), laid.get((k + 1) % laid.len().max(1))) else { continue };
            if here.way.is_some_and(|way| (next.at - here.at).dot(way) < -close) {
                wrong.extend(here.owner);
                wrong.extend(next.owner);
            }
        }
        if wrong.is_empty() {
            let mut out = if closed { Polyline::new_closed() } else { Polyline::new() };
            for v in laid {
                out.add(v.at.x, v.at.y, v.bulge);
            }
            return out;
        }
        for owner in wrong {
            if let Some(slot) = sharp.get_mut(owner) {
                *slot = None;
            }
        }
    }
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
struct Ray {
    from: Point2,
    way: Vec2,
}

impl Ray {
    /// Where the two lines cross; `None` where they run along each other.
    fn meet(&self, other: &Ray) -> Option<Point2> {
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
    let point = |index: usize| {
        let at: PlineVertex<f64> = pline.at(index % count.max(1));
        Point2 { x: at.x, y: at.y }
    };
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
