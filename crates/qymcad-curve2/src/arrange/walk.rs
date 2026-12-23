//! The faces of the planar graph walked, the spikes taken out of them, the runs along one curve joined back, and the
//! outlines of the pieces of the drawing given to the regions they stand in as holes.

use core::f64::consts::{PI, TAU};

use qymcad_math::{Box2, Point2, Vec2};

mod holes;

use super::cut::{EndNode, Graph, Piece, Round};
use super::{Contour, ContourRefusal, Curve, Length, Pieces, Region, Step, TaggedCurve, Walk};
use crate::Map2;
use crate::contour::edge_area;
use crate::{Span, Sweep, TaggedEdge, Winding};
use holes::{FacesFound, Placed, holes_of};

/// The share of a piece's parameter range the curvature of an ellipse or a spline is read over at its start: fine
/// enough to see the bend at the node, coarse enough to stay clear of rounding (a piece of 1 m is read over 1 mm).
const BEND_STEP: f64 = 1e-3;

/// The most the slack of a half-edge may be, radians (about 3 deg): the slack makes two tangents within it a tie the
/// bend decides, which only curves of different bends leaving a node along one way need (two of one bend along one way
/// would be one line or one circle, laid once, so their order is the angle's). Unbounded on a piece about as short as
/// the weld it reaches 0.6 rad, and at the tip of a triangle 0.044 mm across poking out of a square straight sides 70
/// deg apart stand in one tie. The cost: an arc leaving along a line, both under 0.02 mm and their node moved by the
/// weld more than 3 deg off, is ordered by angle rather than by bend.
const SLACK_MOST: f64 = 0.05;

/// Which way a half-edge runs along its piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Along,
    Against,
}

/// One way along a piece: the half-edges of piece `p` are `2p` (along) and `2p + 1` (against), so the twin of a
/// half-edge `h` is `h ^ 1`.
#[derive(Clone, Debug)]
struct Half {
    piece: usize,
    way: Way,
    from: usize,
    to: usize,
    shape: Curve,
    /// The angle of the tangent leaving `from`, radians.
    leave: f64,
    /// The angle of the tangent arriving at `to`, radians.
    enter: f64,
    /// The signed curvature at `from`, positive turning left.
    bend: f64,
    /// How far the tangent angle may be off from where the welding moved its node: `tolerance` over its length, at
    /// most [`SLACK_MOST`].
    slack: f64,
}

/// A face walked and kept.
#[derive(Clone, Debug)]
pub(super) struct Face<T: Copy> {
    pub(super) contour: Contour<T>,
    /// The place of the curve its walk began on.
    pub(super) start: usize,
    /// The piece of the drawing it is a face of, by the least node of the piece.
    pub(super) component: usize,
    pub(super) area: f64,
    pub(super) sample: Point2,
}

/// Whether a walk encloses area on its left (a region) or on its right (the outline of a piece of the drawing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Inner,
    Outline,
}

/// What the walk found.
pub(super) struct Faces<T: Copy> {
    pub(super) regions: Vec<Region<T>>,
    /// The region whose hole every region stands in, by its place.
    pub(super) inside: Vec<Option<usize>>,
    pub(super) outlines: Vec<Contour<T>>,
    pub(super) refused: Vec<ContourRefusal>,
    /// Every walk as walked, where they were asked for.
    pub(super) walks: Vec<Walk<T>>,
}

/// Whether the walks are kept as walked beside the regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Record {
    /// The regions alone.
    Regions,
    /// The regions and every walk.
    Walks,
}

/// THE FACES OF THE GRAPH: every closed walk without its spikes; a walk of area above `tolerance` times its length is
/// a region, below minus that an outline, between it is the walk round a piece that encloses nothing. Each outline is
/// a hole of the smallest region of another piece of the drawing that holds it.
pub(super) fn faces<T: Copy>(
    graph: &Graph,
    curves: &[TaggedCurve<T>],
    tolerance: Length,
    laid: Pieces,
    record: Record,
) -> Faces<T> {
    assembled(found(graph, curves, tolerance, laid, record))
}

/// WHAT THE WALKS OF THE GRAPH FOUND, before the outlines are given to the regions as holes: the regions and the
/// outlines in the order walked, each told by the curve its walk began on, the walks that made no contour, and the
/// circles left alone. A group of curves no other meets is walked by itself and its faces put among those of the
/// others by the curves their walks began on: the walks of the whole graph begin in the order of the curves.
#[derive(Clone, Debug)]
pub(super) struct Found<T: Copy> {
    pub(super) inner: Vec<Face<T>>,
    pub(super) outer: Vec<Face<T>>,
    pub(super) refused: Vec<Refused>,
    pub(super) alone: Vec<Alone<T>>,
    walked: Vec<Walk<T>>,
}

/// The faces of several groups put together, as [`Found`] holds them: the faces of a drawing laid out group by group.
pub(super) struct Faced<T: Copy> {
    pub(super) inner: Vec<Face<T>>,
    pub(super) outer: Vec<Face<T>>,
    pub(super) refused: Vec<Refused>,
    pub(super) alone: Vec<Alone<T>>,
}

impl<T: Copy> Found<T> {
    /// The faces of a drawing laid out group by group, no walk kept as walked.
    pub(super) fn of_groups(faced: Faced<T>) -> Found<T> {
        let Faced { inner, outer, refused, alone } = faced;
        Found { inner, outer, refused, alone, walked: Vec::new() }
    }

    /// The faces carried by `by`, no walk kept as walked: a shift changes no way round, no area and no order.
    pub(super) fn shifted(&self, by: Vec2) -> Found<T> {
        let map = Map2::shift(by);
        let face = |f: &Face<T>| Face {
            contour: f.contour.transformed(map),
            sample: f.sample + by,
            start: f.start,
            component: f.component,
            area: f.area,
        };
        let circle = |a: &Alone<T>| Alone { curve: a.curve, made: a.made.clone().map(|made| made.transformed(map)) };
        Found {
            inner: self.inner.iter().map(face).collect(),
            outer: self.outer.iter().map(face).collect(),
            refused: self.refused.clone(),
            alone: self.alone.iter().map(circle).collect(),
            walked: Vec::new(),
        }
    }
}

/// A walk that made no contour, by the curve it began on.
#[derive(Clone, Debug)]
pub(super) struct Refused {
    pub(super) start: usize,
    pub(super) refusal: ContourRefusal,
}

/// A circle left out of the graph, by its place among the curves: a region by itself, or why it is none.
#[derive(Clone, Debug)]
pub(super) struct Alone<T: Copy> {
    pub(super) curve: usize,
    pub(super) made: Result<Contour<T>, ContourRefusal>,
}

/// The faces the walks of `graph` find ([`Found`]).
pub(super) fn found<T: Copy>(
    graph: &Graph,
    curves: &[TaggedCurve<T>],
    tolerance: Length,
    laid: Pieces,
    record: Record,
) -> Found<T> {
    let halves = halves(graph, tolerance);
    let components = components(graph);
    // the ends of two pieces at one node stand within the weld of its first point each, and within the touch distance
    // of the meeting that made it
    let gap = Length::mm(2.0 * tolerance.mm + graph.touch);
    let mut inner: Vec<Face<T>> = Vec::new();
    let mut outer: Vec<Face<T>> = Vec::new();
    let mut refused = Vec::new();
    let mut walked: Vec<Walk<T>> = Vec::new();
    // a region by its place among the inner faces, before the circles left alone are put in front of them
    let mut walked_inner: Vec<Option<usize>> = Vec::new();
    let order = start_order(graph, curves, laid);
    let Walks { closed, open } = walks(graph.nodes.len(), &halves, &order);
    refused.extend(open_refused(&open, &halves, &graph.pieces));
    for walk in closed {
        if record == Record::Walks {
            walked.push(as_walked(&walk, &halves, &graph.pieces, curves));
            walked_inner.push(None);
        }
        let walked_from = walk.first().copied();
        // the curve the walk began on, spikes and all: the order the walks of the whole graph begin in
        let began_on = walked_from.and_then(|h| curve_of(h, &halves, &graph.pieces)).unwrap_or(0);
        let walk = without_spikes(walk);
        let start = if walk.first().copied() == walked_from { Start::Kept } else { Start::Spiked };
        let Some(first) = walk.first().and_then(|&h| halves.get(h)) else { continue };
        let area: f64 = walk.iter().filter_map(|&h| halves.get(h)).map(|h| edge_area(&h.shape)).sum();
        let length: f64 = walk.iter().filter_map(|&h| halves.get(h)).map(|h| h.shape.length()).sum();
        let thin = tolerance.mm * length;
        let side = if area > thin {
            Side::Inner
        } else if area < -thin {
            Side::Outline
        } else {
            continue;
        };
        let edges =
            joined_runs(&walk, &Sources { halves: &halves, pieces: &graph.pieces, curves }, Reading { laid, start });
        // a region runs counter-clockwise as walked (its area above zero); an outline is turned round
        let contour = match Contour::joined(edges, gap) {
            Ok(contour) if side == Side::Inner => contour,
            Ok(contour) => contour.canonical(Winding::CounterClockwise),
            Err(refusal) => {
                refused.push(Refused { start: began_on, refusal });
                continue;
            }
        };
        let face = Face {
            contour,
            start: began_on,
            component: components.get(first.from).copied().unwrap_or(first.from),
            area: area.abs(),
            sample: graph.nodes.get(first.from).copied().unwrap_or(Point2::ORIGIN),
        };
        match side {
            Side::Inner => {
                if let Some(slot) = walked_inner.last_mut() {
                    *slot = Some(inner.len());
                }
                inner.push(face);
            }
            Side::Outline => outer.push(face),
        }
    }
    // the circles left out of the graph first, each a region by itself, in the order of the curves
    // (`Pieces::AtMeetings`)
    let alone: Vec<Alone<T>> = graph
        .alone
        .iter()
        .filter_map(|&k| {
            curves.get(k).map(|tagged| Alone {
                curve: k,
                made: Contour::new(vec![TaggedEdge { curve: tagged.curve.clone(), tag: tagged.tag }])
                    .map(|contour| contour.canonical(Winding::CounterClockwise)),
            })
        })
        .collect();
    if record == Record::Walks {
        // the circles left alone are walks of their own, each its region, put first as their regions are
        let ahead = alone.iter().filter(|a| a.made.is_ok()).count();
        let mut first: Vec<Walk<T>> = graph
            .alone
            .iter()
            .filter_map(|&k| curves.get(k))
            .zip(0..ahead)
            .map(|(tagged, place)| Walk {
                steps: vec![Step { tag: tagged.tag, ends: tagged.curve.ends() }],
                bounds: tagged.curve.bounds(),
                region: Some(place),
            })
            .collect();
        for (walk, inner_place) in walked.iter_mut().zip(walked_inner) {
            walk.region = inner_place.map(|k| k + ahead);
        }
        first.append(&mut walked);
        walked = first;
    }
    Found { inner, outer, refused, alone, walked }
}

/// THE FACES OF THE WALKS, the outlines given to the regions as holes: the circles left alone first, each a region by
/// itself, then the regions in the order walked; the walks that made no contour, then the circles that made none.
pub(super) fn assembled<T: Copy>(found: Found<T>) -> Faces<T> {
    let Found { inner, outer, refused, alone, walked } = found;
    let Placed { holes, stands_in } = holes_of(FacesFound { inner: &inner, outer: &outer });
    let mut holes = holes.into_iter();
    let mut regions: Vec<Region<T>> = Vec::with_capacity(alone.len() + inner.len());
    let mut refused: Vec<ContourRefusal> = refused.into_iter().map(|r| r.refusal).collect();
    for circle in alone {
        match circle.made {
            Ok(contour) => regions.push(Region { outer: contour, holes: Vec::new() }),
            Err(refusal) => refused.push(refusal),
        }
    }
    // a circle left alone is no hole of the region round it, and stands in none
    let ahead = regions.len();
    let inside = vec![None; ahead].into_iter().chain(stands_in.into_iter().map(|at| at.map(|k| k + ahead))).collect();
    regions
        .extend(inner.into_iter().map(|face| Region { outer: face.contour, holes: holes.next().unwrap_or_default() }));
    Faces { regions, inside, outlines: outer.into_iter().map(|face| face.contour).collect(), refused, walks: walked }
}

/// A walk as walked, spikes and all: a step a piece, its tag and its ends in the way the walk goes along it.
fn as_walked<T: Copy>(walk: &[usize], halves: &[Half], pieces: &[Piece], curves: &[TaggedCurve<T>]) -> Walk<T> {
    let mut steps = Vec::with_capacity(walk.len());
    let mut bounds = Box2::Empty;
    for half in walk.iter().filter_map(|&h| halves.get(h)) {
        let Some(tagged) = pieces.get(half.piece).and_then(|p| curves.get(p.curve)) else { continue };
        steps.push(Step { tag: tagged.tag, ends: half.shape.ends() });
        if let Box2::Spanned(span) = half.shape.bounds() {
            bounds = bounds.with(span.min).with(span.max);
        }
    }
    Walk { steps, bounds, region: None }
}

/// The two half-edges of every piece, in the order of the pieces.
fn halves(graph: &Graph, tolerance: Length) -> Vec<Half> {
    let mut out = Vec::with_capacity(2 * graph.pieces.len());
    for (index, piece) in graph.pieces.iter().enumerate() {
        out.push(half(index, piece, Way::Along, tolerance));
        out.push(half(index, piece, Way::Against, tolerance));
    }
    out
}

/// One way along a piece, with its tangents, bend and slack.
fn half(index: usize, piece: &Piece, way: Way, tolerance: Length) -> Half {
    let shape = match way {
        Way::Along => piece.shape.clone(),
        Way::Against => piece.shape.reversed(),
    };
    let ends = match way {
        Way::Along => Link { from: piece.from, to: piece.to },
        Way::Against => Link { from: piece.to, to: piece.from },
    };
    let length = shape.length();
    Half {
        piece: index,
        way,
        from: ends.from,
        to: ends.to,
        leave: leaving(&shape).heading().to_radians(),
        enter: arriving(&shape).heading().to_radians(),
        bend: bend(&shape),
        slack: (tolerance.mm / length.max(tolerance.mm)).min(SLACK_MOST),
        shape,
    }
}

/// The two nodes of a half-edge.
#[derive(Clone, Copy, Debug)]
struct Link {
    from: usize,
    to: usize,
}

/// The direction a curve leaves its start in: its tangent, or the chord to a point a little along where it has none.
fn leaving(shape: &Curve) -> Vec2 {
    let range = shape.range();
    shape.tangent(range.from).map_or_else(
        || shape.at(range.from + (range.to - range.from) * BEND_STEP) - shape.at(range.from),
        qymcad_math::Unit2::get,
    )
}

/// The direction a curve arrives at its end in.
fn arriving(shape: &Curve) -> Vec2 {
    let range = shape.range();
    shape.tangent(range.to).map_or_else(
        || shape.at(range.to) - shape.at(range.to - (range.to - range.from) * BEND_STEP),
        qymcad_math::Unit2::get,
    )
}

/// The signed curvature at the start of a curve, positive turning left: zero for a segment, one over the radius for
/// an arc (signed by its sweep), from three points a little apart for an ellipse or a spline.
fn bend(shape: &Curve) -> f64 {
    match shape {
        Curve::Line(_) => 0.0,
        Curve::Round(arc) => {
            let left = match arc.sweep {
                Sweep::Part(sweep) => sweep.to_radians() >= 0.0,
                Sweep::Whole => true,
            };
            if left { 1.0 / arc.radius } else { -1.0 / arc.radius }
        }
        Curve::Oval(_) | Curve::Spline(_) => {
            let range = shape.range();
            let step = (range.to - range.from) * BEND_STEP;
            let start = shape.at(range.from);
            let middle = shape.at(range.from + step);
            let far = shape.at(range.from + 2.0 * step);
            let first = middle - start;
            let second = far - middle;
            let den = first.length() * second.length() * (far - start).length();
            if den > 0.0 { 2.0 * first.cross(second) / den } else { 0.0 }
        }
    }
}

/// A group of leaving tangents taken as one direction: within the slack of both of two half-edges, a tangent is a
/// tie the curvature decides.
#[derive(Clone, Copy, Debug)]
struct Group {
    angle: f64,
    slack: f64,
    /// The bend of the half-edge the group was begun by: a tie needs another bend.
    bend: f64,
}

/// A candidate for the next half-edge: its clockwise turn from the way back (the tie with the way back put first or
/// last by curvature), then the negated curvature (more bend left comes first).
#[derive(Clone, Copy, Debug)]
struct Choice {
    turn: f64,
    lean: f64,
    half: usize,
}

impl Choice {
    /// True when this candidate comes before `other`.
    fn before(&self, other: &Choice) -> bool {
        self.turn.total_cmp(&other.turn).then(self.lean.total_cmp(&other.lean)).is_lt()
    }
}

/// THE NEXT HALF-EDGE OF THE FACE after `current`: the first one clockwise after the way back round the node it
/// arrives at, which keeps the face on the left. The way back itself (the twin) only where there is nowhere else to
/// go. A tangency is a tie within what the welding moves a tangent by - a node stands up to the weld off the true
/// point, which turns the tangent by up to the weld over the piece's length - and the curvature decides it.
/// Reported behaviour: a sketch solved after an edit left the end of a fillet of radius 10 mm 4.7e-6 mm off, the
/// tangent of the arc 4.7e-7 rad off the line touching it there; taken as a turn of its own, the walk went back along
/// the arc and the face of the rounded rectangle was lost.
///
/// `groups` is room for the tangent groups at the node, cleared here: one buffer for the whole walk, not one a step.
fn next_half(halves: &[Half], leaving_node: &[Vec<usize>], current: usize, groups: &mut Vec<Group>) -> Option<usize> {
    let here = halves.get(current)?;
    let twin = current ^ 1;
    let back_half = halves.get(twin)?;
    let back = here.enter + PI;
    let turn_of = |h: &Half| (back - h.leave).rem_euclid(TAU);
    groups.clear();
    groups.push(Group { angle: turn_of(back_half), slack: back_half.slack, bend: back_half.bend });
    let mut best: Option<Choice> = None;
    for &index in leaving_node.get(here.to)? {
        if index == twin {
            continue;
        }
        let Some(candidate) = halves.get(index) else { continue };
        let raw = turn_of(candidate);
        // two halves of one bend leaving along one way would be one line or one circle, laid once: no tie, the angle
        // decides - two sides 0.015 mm long and 3.8 deg apart, each with a slack of 0.05 rad, stand in no tie; the
        // bends are compared with the sign of a nought dropped (+ 0.0), as -0.0 and 0.0 are one bend
        let found = groups.iter().position(|g| {
            let apart = (raw - g.angle).rem_euclid(TAU);
            apart.min(TAU - apart) <= candidate.slack + g.slack
                && (candidate.bend + 0.0).total_cmp(&(g.bend + 0.0)).is_ne()
        });
        let base = groups.first().map_or(0.0, |g| g.angle);
        let turn = match found {
            Some(0) => {
                if candidate.bend < back_half.bend {
                    0.0
                } else {
                    TAU
                }
            }
            Some(k) => groups.get(k).map_or(raw, |g| g.angle - base).rem_euclid(TAU),
            None => {
                groups.push(Group { angle: raw, slack: candidate.slack, bend: candidate.bend });
                (raw - base).rem_euclid(TAU)
            }
        };
        let choice = Choice { turn, lean: -candidate.bend, half: index };
        if best.is_none_or(|b| choice.before(&b)) {
            best = Some(choice);
        }
    }
    Some(best.map_or(twin, |c| c.half))
}

/// Whether a half-edge is in a walk already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Free,
    Taken,
}

/// Whether a piece is of an ellipse or a spline.
fn free_form<T>(piece: &Piece, curves: &[TaggedCurve<T>]) -> bool {
    curves.get(piece.curve).is_some_and(|c| matches!(c.curve, Curve::Oval(_) | Curve::Spline(_)))
}

/// Whether a piece of a closed curve runs over the seam of its curve, the seam inside it, not at its end.
fn over_the_seam<T>(piece: &Piece, curves: &[TaggedCurve<T>]) -> bool {
    let Some(curve) = curves.get(piece.curve).map(|c| &c.curve) else { return false };
    let range = curve.range();
    curve.is_closed() && piece.span.to < piece.span.from && piece.span.to > range.from && piece.span.from < range.to
}

/// THE ORDER THE WALKS ARE BEGUN IN: every half-edge in the order of the pieces, but for the pieces of an ellipse or a
/// spline laid at their meetings (`Pieces::AtMeetings`), where the piece of a closed one running over its seam comes
/// first of its curve. The sketch laid such a curve as the segments of its points from its seam on, and began a walk
/// at the first segment no walk had taken: the piece over the seam held the first of them.
fn start_order<T>(graph: &Graph, curves: &[TaggedCurve<T>], laid: Pieces) -> Vec<usize> {
    let count = graph.pieces.len();
    let mut order: Vec<usize> = Vec::with_capacity(2 * count);
    let mut put = vec![false; count];
    // the piece over the seam of each curve, found in one pass: looked for again for every piece, the graph of the
    // sketch of the report (26 335 loops) took 8 s a rebuild in a debug build instead of a fraction of one
    let mut seam_of: Vec<Option<usize>> = vec![None; curves.len()];
    if laid == Pieces::AtMeetings {
        for (index, piece) in graph.pieces.iter().enumerate() {
            if free_form(piece, curves)
                && over_the_seam(piece, curves)
                && let Some(slot) = seam_of.get_mut(piece.curve)
                && slot.is_none()
            {
                *slot = Some(index);
            }
        }
    }
    for (index, piece) in graph.pieces.iter().enumerate() {
        if let Some(seam) = seam_of.get(piece.curve).copied().flatten()
            && put.get(seam) == Some(&false)
        {
            order.extend([2 * seam, 2 * seam + 1]);
            if let Some(slot) = put.get_mut(seam) {
                *slot = true;
            }
        }
        if put.get(index) == Some(&false) {
            order.extend([2 * index, 2 * index + 1]);
            if let Some(slot) = put.get_mut(index) {
                *slot = true;
            }
        }
    }
    order
}

/// The curve a half-edge is a piece of; `None` for a half-edge or a piece the graph does not hold.
fn curve_of(half: usize, halves: &[Half], pieces: &[Piece]) -> Option<usize> {
    halves.get(half).and_then(|h| pieces.get(h.piece)).map(|p| p.curve)
}

/// The walks that did not come back to the half-edge they began on, each refused by the curve it began on.
fn open_refused(open: &[usize], halves: &[Half], pieces: &[Piece]) -> Vec<Refused> {
    open.iter()
        .filter_map(|&start| curve_of(start, halves, pieces))
        .map(|curve| Refused { start: curve, refusal: ContourRefusal::NotClosed { edge: curve } })
        .collect()
}

/// The walks of the graph: the closed ones, and the half-edges a walk began on that did not come back to it.
struct Walks {
    closed: Vec<Vec<usize>>,
    open: Vec<usize>,
}

/// Every walk of the graph, each half-edge in one walk, begun in `order`: a walk closes when the next half-edge is
/// the one it began on; one that meets a half-edge another walk took, or none to go on by, is open - the choice at
/// a node gave one half-edge to two walks, and the face it bounds is lost unless it is said.
fn walks(node_count: usize, halves: &[Half], order: &[usize]) -> Walks {
    let mut leaving_node: Vec<Vec<usize>> = vec![Vec::new(); node_count];
    for (index, half) in halves.iter().enumerate() {
        if let Some(list) = leaving_node.get_mut(half.from) {
            list.push(index);
        }
    }
    let mut used = vec![Use::Free; halves.len()];
    let mut out = Walks { closed: Vec::new(), open: Vec::new() };
    let mut groups: Vec<Group> = Vec::new();
    for &start in order {
        if used.get(start) != Some(&Use::Free) {
            continue;
        }
        let mut walk = Vec::new();
        let mut current = start;
        let mut closed = false;
        for _ in 0..halves.len() + 2 {
            if let Some(u) = used.get_mut(current) {
                *u = Use::Taken;
            }
            walk.push(current);
            let Some(next) = next_half(halves, &leaving_node, current, &mut groups) else { break };
            if next == start {
                closed = true;
                break;
            }
            if used.get(next) != Some(&Use::Free) {
                break;
            }
            current = next;
        }
        if closed {
            out.closed.push(walk);
        } else {
            out.open.push(start);
        }
    }
    out
}

/// A walk without the lines hanging into its face: the walk goes out along such a line and back, a half-edge and its
/// twin side by side, and the region would have a spike of no width the kernel makes no face of. Such pairs are taken
/// out, the inner first, round the end of the walk too; a bridge to an island stays, its two halves apart in the walk.
fn without_spikes(walk: Vec<usize>) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::with_capacity(walk.len());
    for half in walk {
        if kept.last().is_some_and(|&last| last ^ 1 == half) {
            kept.pop();
        } else {
            kept.push(half);
        }
    }
    while kept.len() >= 2
        && let (Some(&last), Some(&first)) = (kept.last(), kept.first())
        && last ^ 1 == first
    {
        kept.pop();
        kept.remove(0);
    }
    kept
}

/// The components of the graph: for every node, the least node it is joined to by pieces.
fn components(graph: &Graph) -> Vec<usize> {
    let mut groups = qymcad_math::Groups::new(graph.nodes.len());
    for piece in &graph.pieces {
        groups.join(qymcad_math::Joined { one: piece.from, other: piece.to });
    }
    groups.all()
}

/// THE EDGES OF A WALK, its runs along one curve joined back into one edge each: two half-edges follow one another
/// along one curve when they run the same way and one's piece is the next of the other's. A run all round a closed
/// curve is the curve itself where it is the whole walk; beside other edges its last piece stays apart, so every edge
/// has ends.
fn joined_runs<T: Copy>(walk: &[usize], from: &Sources<'_, T>, reading: Reading) -> Vec<TaggedEdge<T>> {
    let Sources { halves, pieces, curves } = *from;
    let Reading { laid, start } = reading;
    let count = walk.len();
    let follows = |k: usize| {
        let before = walk.get((k + count - 1) % count).and_then(|&h| halves.get(h));
        let here = walk.get(k).and_then(|&h| halves.get(h));
        let (Some(before), Some(here)) = (before, here) else { return false };
        let (Some(piece_before), Some(piece_here)) = (pieces.get(before.piece), pieces.get(here.piece)) else {
            return false;
        };
        // the piece that ends at the node the two share, in the running direction of their curve
        let first_along = match here.way {
            Way::Along => piece_before,
            Way::Against => piece_here,
        };
        let joins_there = match laid {
            Pieces::Joined => true,
            Pieces::AtMeetings => {
                first_along.end == EndNode::PutIn
                    || curves
                        .get(piece_here.curve)
                        .is_some_and(|c| matches!(c.curve, Curve::Oval(_) | Curve::Spline(_)))
            }
        };
        before.way == here.way
            && piece_before.curve == piece_here.curve
            && joins_there
            && match here.way {
                Way::Along => piece_before.next == Some(here.piece),
                Way::Against => piece_here.next == Some(before.piece),
            }
    };
    let any_free_form =
        walk.iter().filter_map(|&h| halves.get(h)).any(|h| pieces.get(h.piece).is_some_and(|p| free_form(p, curves)));
    let first = match laid {
        Pieces::AtMeetings if any_free_form => sketch_first(walk, from, start),
        Pieces::Joined | Pieces::AtMeetings => (0..count).find(|&k| !follows(k)).unwrap_or(0),
    };
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for k in 0..count {
        let at = (first + k) % count;
        let Some(&half) = walk.get(at) else { continue };
        match runs.last_mut() {
            Some(run) if k > 0 && follows(at) => run.push(half),
            Some(_) | None => runs.push(vec![half]),
        }
    }
    let alone = if runs.len() == 1 { RunScope::WholeWalk } else { RunScope::PartOfWalk };
    runs.iter().flat_map(|run| run_edges(run, alone, from)).collect()
}

/// Whether the walk still begins at the half-edge it was begun at, or that one went with a spike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    Kept,
    Spiked,
}

/// How the edges of a walk are read: how its pieces are laid, and where it begins.
#[derive(Clone, Copy)]
struct Reading {
    laid: Pieces,
    start: Start,
}

/// THE PLACE IN A WALK WITH A PIECE OF AN ELLIPSE OR A SPLINE ITS LOOP IS READ FROM, as the sketch read it (a walk of
/// lines and arcs alone the sketch read from where it began): the first half-edge that does not go on from the one
/// before it. A half-edge goes on from the one before when both are of one curve and the walk does not turn back
/// there: anywhere along a line, an arc or a circle (the sketch read two pieces of one line at a meeting as one run
/// for this), and from the piece before along an ellipse or a spline. A walk begun inside a piece of an ellipse or a
/// spline is read from the run after it: the sketch laid such a curve as the segments of its points and began the walk
/// at the first of them, which stands inside the walk where it runs the piece against its curve or the piece runs over
/// the seam, so the loop started with the end of that piece.
fn sketch_first<T: Copy>(walk: &[usize], from: &Sources<'_, T>, start: Start) -> usize {
    let Sources { halves, pieces, curves } = *from;
    let count = walk.len();
    let half_at = |k: usize| walk.get(k % count.max(1)).and_then(|&h| halves.get(h).map(|half| (h, half)));
    let goes_on = |k: usize| {
        let (Some((h_before, before)), Some((h_here, here))) = (half_at(k + count - 1), half_at(k)) else {
            return false;
        };
        let (Some(piece_before), Some(piece_here)) = (pieces.get(before.piece), pieces.get(here.piece)) else {
            return false;
        };
        if piece_before.curve != piece_here.curve || h_before ^ 1 == h_here {
            return false;
        }
        if !free_form(piece_here, curves) {
            return true;
        }
        before.way == here.way
            && match here.way {
                Way::Along => piece_before.next == Some(here.piece),
                Way::Against => piece_here.next == Some(before.piece),
            }
    };
    let begun_inside = start == Start::Kept
        && half_at(0).is_some_and(|(_, h)| {
            pieces
                .get(h.piece)
                .is_some_and(|p| free_form(p, curves) && (h.way == Way::Against || over_the_seam(p, curves)))
        });
    let read_from = usize::from(begun_inside);
    (read_from..count).find(|&k| !goes_on(k)).unwrap_or(0)
}

/// What a run is turned into edges from.
#[derive(Clone, Copy)]
struct Sources<'a, T> {
    halves: &'a [Half],
    pieces: &'a [Piece],
    curves: &'a [TaggedCurve<T>],
}

/// Whether a run is the whole walk or one of several runs of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunScope {
    /// The run is the whole walk: a run all round a closed curve may be that curve.
    WholeWalk,
    /// The walk has other runs.
    PartOfWalk,
}

/// The edges of one run of a walk: one edge for the pieces of the run joined. `alone` says the run is the whole walk,
/// where a run all round a closed curve may be that curve.
fn run_edges<T: Copy>(run: &[usize], alone: RunScope, from: &Sources<'_, T>) -> Vec<TaggedEdge<T>> {
    let half_at = |h: &usize| from.halves.get(*h);
    let (Some(first), Some(last)) = (run.first().and_then(half_at), run.last().and_then(half_at)) else {
        return Vec::new();
    };
    let (Some(first_piece), Some(last_piece)) = (from.pieces.get(first.piece), from.pieces.get(last.piece)) else {
        return Vec::new();
    };
    let Some(source) = from.curves.get(first_piece.curve) else { return Vec::new() };
    let tag = source.tag;
    if run.len() == 1 {
        return vec![TaggedEdge { curve: first.shape.clone(), tag }];
    }
    let whole = matches!(first_piece.round, Round::Whole { pieces } if pieces == run.len());
    if whole && alone == RunScope::PartOfWalk {
        let split = run.len() - 1;
        let mut edges = run_edges(run.get(..split).unwrap_or_default(), RunScope::PartOfWalk, from);
        edges.extend(run_edges(run.get(split..).unwrap_or_default(), RunScope::PartOfWalk, from));
        return edges;
    }
    if whole {
        let curve = match first.way {
            Way::Along => source.curve.clone(),
            Way::Against => source.curve.reversed(),
        };
        return vec![TaggedEdge { curve, tag }];
    }
    let curve = match first.way {
        Way::Along => source.curve.piece(Span { from: first_piece.span.from, to: last_piece.span.to }),
        Way::Against => source.curve.piece(Span { from: last_piece.span.from, to: first_piece.span.to }).reversed(),
    };
    vec![TaggedEdge { curve, tag }]
}
