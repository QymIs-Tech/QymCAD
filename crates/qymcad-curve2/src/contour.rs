//! A chain of exact plane curves with a tag per edge: the one form a profile, a region of a sketch and a hole take.
//!
//! The exact edges are the only truth about a contour. Points, the box, the area and the winding are derived from them
//! on demand; the points laid for the box, the middle and a containment are remembered once laid ([`LaidOnce`]), and a
//! contour is never changed after it is made, so they cannot drift apart. Reported behaviour: a contour kept a polyline
//! beside its edges; a mirror flipped the polyline and left the edges, the winding was then put right from the edges,
//! and the kernel built the mirrored profile unmirrored. Here every transform goes through [`Contour::transformed`],
//! which maps the edges themselves.
//!
//! A tag is chosen by the caller (a sketch entity id, a piece key) and travels with its edge through every transform,
//! reversal and cut: the name of the face an edge makes follows the edge, not its place in the list.

use core::f64::consts::TAU;
use std::fmt;
use std::sync::{Arc, OnceLock};

use qymcad_math::{Angle, Box2, Length, Point2, Vec2, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::nearby::EdgesNear;
use crate::polygon::{Bands, Loops};
use crate::{Arc2, Curve, Ends2, Map2, Segment2, Span, Sweep};

/// An edge of a contour: an exact curve and the tag the caller gave it.
#[derive(Clone, Debug, PartialEq)]
pub struct TaggedEdge<T> {
    /// The curve, in the running direction of the contour.
    pub curve: Curve,
    /// What the caller knows the edge by.
    pub tag: T,
}

/// Whether a contour comes back to where it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closure {
    /// The end of the last edge is not the start of the first.
    Open,
    /// The end of the last edge is the start of the first (or the one edge is a whole closed curve).
    Closed,
}

/// The way a closed contour runs round what it encloses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winding {
    /// Counter-clockwise: positive area.
    CounterClockwise,
    /// Clockwise: negative area.
    Clockwise,
}

impl Winding {
    /// THE WAY A SIGNED TURN RUNS - a sweep, a signed area, the cross product of two spokes or chords:
    /// counter-clockwise for zero or more, clockwise below. The one reading of a way round off a sign.
    #[must_use]
    pub fn of_signed(turn: f64) -> Winding {
        if turn < 0.0 { Winding::Clockwise } else { Winding::CounterClockwise }
    }

    /// The other way round.
    #[must_use]
    pub fn turned_over(self) -> Winding {
        match self {
            Winding::CounterClockwise => Winding::Clockwise,
            Winding::Clockwise => Winding::CounterClockwise,
        }
    }
}

/// Why edges did not make a contour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContourRefusal {
    /// No edge was given.
    NoEdges,
    /// An edge has a number that is not finite or a size of zero.
    NotFinite {
        /// The place of the edge in the list.
        edge: usize,
    },
    /// A whole closed curve stands among other edges; it has no ends to join them by.
    WholeAmongOthers {
        /// The place of the whole curve in the list.
        edge: usize,
    },
    /// The end of an edge is not the start of the next.
    Gap {
        /// The place of the edge whose end is off.
        after: usize,
        /// How far the end stands from the next start.
        gap: Length,
    },
    /// The walk round a region from a curve did not come back to it: the curves meeting at one point were taken in an
    /// order that gave one of them to two regions.
    NotClosed {
        /// The place of the curve the walk began on.
        edge: usize,
    },
}

/// A place on a contour at a length along it ([`Contour::at_length`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// The place of its edge in the contour.
    pub edge: usize,
    /// The place on that edge.
    pub at: crate::At,
    /// The way the contour runs there; `None` where the edge has a cusp.
    pub tangent: Option<qymcad_math::Unit2>,
    /// How far along the contour it stands from its start.
    pub along: f64,
}

/// A chain of exact curves, each with a tag; open or closed. The edges are private: a contour is made only by
/// [`Contour::new`], which checks that every end meets the next start, so no contour of the program has a gap.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour<T: Copy> {
    /// Shared by its clones: a contour of a region is handed from the finder to the sketch and to the view on every
    /// frame of a drag, some hundred edges each.
    edges: Arc<[TaggedEdge<T>]>,
    closure: Closure,
    /// The points it is laid as, once laid: shared by its clones, never part of what it is.
    laid: Arc<LaidOnce>,
}

/// THE POINTS A CONTOUR IS LAID AS, each edge at the sag of its own size, remembered the first time its box, the middle
/// of its area or a containment is asked, and shared by its clones. The regions of a sketch ask each of them of one
/// region: the arrangement its box and its containments, the marks of the regions its box and its middle, the nesting
/// the containments of its holes: on the propeller example the marks laid every region again for its box and for its
/// middle, 19 % of a frame of a drag. No part of what the contour is: two contours of the same edges are equal whatever
/// either remembers.
#[derive(Default)]
struct LaidOnce {
    /// The box of the edges.
    bounds: OnceLock<Box2>,
    /// How far apart the ends of two edges joined stand at most ([`Contour::loosest`]).
    loosest: OnceLock<Option<f64>>,
    /// The area the edges sum up, an open contour not closed.
    area: OnceLock<f64>,
    points: OnceLock<Vec<Point2>>,
    /// The edges between those points sorted by height, once a containment is asked: a region a grid of cells is
    /// asked of answers hundreds of thousands of points.
    bands: OnceLock<Bands>,
    /// The edges on a grid, once how far a place stands from them is asked.
    near: OnceLock<EdgesNear>,
}

impl PartialEq for LaidOnce {
    /// What a contour remembers is no part of what it is.
    fn eq(&self, _other: &LaidOnce) -> bool {
        true
    }
}

impl fmt::Debug for LaidOnce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}

impl<T: Copy> Contour<T> {
    /// The contour of `edges` in their order. Each end must meet the next start within `tol::WELD`; the contour is
    /// closed when the end of the last meets the start of the first within the same distance, or when the one edge is
    /// a whole circle, ellipse or closed spline.
    ///
    /// # Errors
    ///
    /// [`ContourRefusal::NoEdges`] for no edges, [`ContourRefusal::NotFinite`] for an edge with a number that is not
    /// finite, [`ContourRefusal::WholeAmongOthers`] for a whole closed curve beside other edges, and
    /// [`ContourRefusal::Gap`] for an end that does not meet the next start.
    pub fn new(edges: Vec<TaggedEdge<T>>) -> Result<Contour<T>, ContourRefusal> {
        Contour::joined(edges, tol::WELD)
    }

    /// As [`Contour::new`], with ends joined within `gap`: the arrangement joins its pieces within its own weld
    /// distance, and the chaining of loose edges within twice the distance it welded their ends at.
    pub(crate) fn joined(edges: Vec<TaggedEdge<T>>, gap: Length) -> Result<Contour<T>, ContourRefusal> {
        if edges.is_empty() {
            return Err(ContourRefusal::NoEdges);
        }
        if let Some(edge) = edges.iter().position(|e| !e.curve.is_finite()) {
            return Err(ContourRefusal::NotFinite { edge });
        }
        if let [only] = edges.as_slice()
            && only.curve.ends().is_none()
        {
            return Ok(Contour { edges: edges.into(), closure: Closure::Closed, laid: Arc::default() });
        }
        if let Some(edge) = edges.iter().position(|e| e.curve.ends().is_none()) {
            return Err(ContourRefusal::WholeAmongOthers { edge });
        }
        let ends: Vec<Ends2> = edges.iter().filter_map(|e| e.curve.ends()).collect();
        for (after, pair) in ends.windows(2).enumerate() {
            if let [this, next] = pair {
                let off = this.end.distance(next.start);
                if off > gap.mm {
                    return Err(ContourRefusal::Gap { after, gap: Length::mm(off) });
                }
            }
        }
        let closure = if let (Some(first), Some(last)) = (ends.first(), ends.last())
            && last.end.distance(first.start) <= gap.mm
        {
            Closure::Closed
        } else {
            Closure::Open
        };
        Ok(Contour { edges: edges.into(), closure, laid: Arc::default() })
    }

    /// How far apart the ends of two edges joined here stand at most, the last and the first of a closed contour among
    /// them, mm; `None` for an open contour, which another distance may close.
    pub(crate) fn loosest(&self) -> Option<f64> {
        if self.closure == Closure::Open {
            return None;
        }
        *self.laid.loosest.get_or_init(|| {
            let ends: Vec<Ends2> = self.edges.iter().filter_map(|e| e.curve.ends()).collect();
            let next = ends.iter().skip(1).chain(ends.first());
            Some(ends.iter().zip(next).map(|(this, next)| this.end.distance(next.start)).fold(0.0, f64::max))
        })
    }

    /// THE CONTOUR ITS EDGES MAKE UNDER OTHER NAMES, what `name` gives for the tag of each: what [`Contour::new`] makes
    /// of them, with what this contour remembers of its laying. `None` where an edge is given no name, and where the
    /// edges were joined within more than [`tol::WELD`], which [`Contour::new`] refuses. The regions of a drawing of
    /// 3236 curves are handed from the sketch to the scene and from the scene to the sheet at every frame of a drag:
    /// made anew, each measured every joint and laid every outline again.
    #[must_use]
    pub fn renamed<U: Copy>(&self, name: &dyn Fn(T) -> Option<U>) -> Option<Contour<U>> {
        let named = |edge: &TaggedEdge<T>| Some(TaggedEdge { curve: edge.curve.clone(), tag: name(edge.tag)? });
        let edges: Vec<TaggedEdge<U>> = self.edges.iter().map(named).collect::<Option<_>>()?;
        if self.loosest().is_some_and(|off| off <= tol::WELD.mm) {
            return Some(self.laid_as_it_was(edges));
        }
        Contour::new(edges).ok()
    }

    /// The contour of `edges`, the edges of this one under other tags, laid as this one was.
    fn laid_as_it_was<U: Copy>(&self, edges: Vec<TaggedEdge<U>>) -> Contour<U> {
        Contour { edges: edges.into(), closure: self.closure, laid: Arc::clone(&self.laid) }
    }

    /// The contour said open where `closure` says so, though its ends meet: a chain stitched open, or a piece of an
    /// open answer, whose last end comes back within the weld distance of its first start stays open.
    pub(crate) fn kept(self, closure: Closure) -> Contour<T> {
        match closure {
            Closure::Open => Contour { closure: Closure::Open, ..self },
            Closure::Closed => self,
        }
    }

    /// The edges in running order.
    #[must_use]
    pub fn edges(&self) -> &[TaggedEdge<T>] {
        &self.edges
    }

    /// Whether the contour is closed.
    #[must_use]
    pub fn closure(&self) -> Closure {
        self.closure
    }

    /// The contour carried by `map`: every edge mapped as the curve it is, tags kept. A mirror reverses the winding
    /// of a closed contour, as it reverses the plane; [`Contour::canonical`] turns it back where a winding is wanted.
    #[must_use]
    pub fn transformed(&self, map: Map2) -> Contour<T> {
        Contour {
            edges: self.edges.iter().map(|e| TaggedEdge { curve: e.curve.mapped(map), tag: e.tag }).collect(),
            closure: self.closure,
            laid: Arc::default(),
        }
    }

    /// The contour gone by `by` with the points it was laid as and those of its splines, laid no more: what a frame of
    /// a drag carries, right to the rounding of a sum ([`crate::BSpline::carried`]).
    #[must_use]
    pub(crate) fn carried(&self, by: Vec2) -> Contour<T> {
        let map = Map2::shift(by);
        let gone = |curve: &Curve| match curve {
            Curve::Spline(spline) => Curve::Spline(spline.carried(by)),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => curve.mapped(map),
        };
        let points = match self.laid.points.get() {
            Some(points) => OnceLock::from(points.iter().map(|p| *p + by).collect::<Vec<Point2>>()),
            None => OnceLock::new(),
        };
        Contour {
            edges: self.edges.iter().map(|e| TaggedEdge { curve: gone(&e.curve), tag: e.tag }).collect(),
            closure: self.closure,
            laid: Arc::new(LaidOnce { points, ..LaidOnce::default() }),
        }
    }

    /// The contour with every edge told by what `name` gives for its tag, laid as it was: one of an arrangement, whose
    /// joints were judged where it was made, so they are not asked again as [`Contour::renamed`] asks them.
    #[must_use]
    pub(crate) fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> Contour<U> {
        self.laid_as_it_was(
            self.edges.iter().map(|e| TaggedEdge { curve: e.curve.clone(), tag: name(e.tag) }).collect(),
        )
    }

    /// The contour with no tags on its edges: contours of several owners are laid out together.
    #[must_use]
    pub fn untagged(&self) -> Contour<()> {
        self.tagged(&|_| ())
    }

    /// The contour running the way `winding` says: a closed contour that runs the other way is reversed (its edges in
    /// the opposite order, each run backwards, tags kept). An open contour is returned as it is. A whole circle or
    /// ellipse has no way of its own (`Sweep::Whole` runs counter-clockwise), so a contour of one stays as it is.
    #[must_use]
    pub fn canonical(&self, winding: Winding) -> Contour<T> {
        let area = self.signed_area();
        let reverse = match (self.closure, winding) {
            (Closure::Closed, Winding::CounterClockwise) => area < 0.0,
            (Closure::Closed, Winding::Clockwise) => area > 0.0,
            (Closure::Open, Winding::CounterClockwise | Winding::Clockwise) => false,
        };
        if !reverse {
            return self.clone();
        }
        Contour {
            edges: self.edges.iter().rev().map(|e| TaggedEdge { curve: e.curve.reversed(), tag: e.tag }).collect(),
            closure: self.closure,
            laid: Arc::default(),
        }
    }

    /// The signed area, in mm^2: positive for a counter-clockwise contour. Computed from the exact edges (the line
    /// integral of `x dy - y dx` over each curve in closed form; a spline over its laid points at the finest sag). An
    /// open contour is closed by the straight piece from its end to its start.
    #[must_use]
    pub fn signed_area(&self) -> f64 {
        let along = *self.laid.area.get_or_init(|| self.edges.iter().map(|e| edge_area(&e.curve)).sum());
        let closing = if self.closure == Closure::Open
            && let Some(first) = self.edges.first().and_then(|e| e.curve.ends())
            && let Some(last) = self.edges.last().and_then(|e| e.curve.ends())
        {
            0.5 * last.end.to_vec().cross(first.start.to_vec())
        } else {
            0.0
        };
        along + closing
    }

    /// True when `p` lies inside a closed contour, by the count of crossings of a ray along +X with the laid edges
    /// ([`crate::polygon::holds_all`]). Always false for an open contour. A point within the sag of the laid curve from
    /// an edge may be judged either way.
    #[must_use]
    pub fn contains(&self, p: Point2) -> bool {
        self.holds_points(&[p])
    }

    /// THE RUNS OF THE LINE OF HEIGHT `y` INSIDE a closed contour, from the lowest X on, no two of them touching but at
    /// an end: [`Contour::contains`] holds a place of the line exactly where `from <= x < to` of one of them. A grid of
    /// cells asks it once a row, not once a cell. None for an open contour.
    #[must_use]
    pub fn runs_at(&self, y: f64) -> Vec<Span> {
        let outer = self.laid();
        if self.closure == Closure::Open || outer.len() < 3 {
            return Vec::new();
        }
        let crossed = self.laid.bands.get_or_init(|| Bands::of(outer)).crossings(outer, y);
        let runs = crossed.as_chunks::<2>().0.iter().map(|[from, to]| Span { from: *from, to: *to });
        runs.filter(|run| run.from < run.to).collect()
    }

    /// WHETHER THE WHOLE OF `inner` LIES INSIDE this closed contour: every point it is laid by. A loop that crosses
    /// this one is not held, however much of it lies inside: the stroke of a letter laid over another is no hole of it.
    #[must_use]
    pub fn holds_whole<U: Copy>(&self, inner: &Contour<U>) -> bool {
        self.holds_points(inner.laid())
    }

    /// Whether every one of `inner` lies inside this closed contour, by the edges it is laid by.
    fn holds_points(&self, inner: &[Point2]) -> bool {
        let outer = self.laid();
        self.closure == Closure::Closed && self.laid.bands.get_or_init(|| Bands::of(outer)).hold(Loops { outer, inner })
    }

    /// THE PLACE OF THE SMALLEST OF `outers` THAT HOLDS THE WHOLE OF this contour ([`Contour::holds_whole`]), by the
    /// size of its area; `None` when none holds it. An outer whose box does not meet this one's is passed over without
    /// laying it: a hole of a letter is weighed only against the strokes around it.
    #[must_use]
    pub fn smallest_holder<U: Copy>(&self, outers: &[Contour<U>]) -> Option<usize> {
        let bounds = self.bounds();
        outers
            .iter()
            .enumerate()
            .filter(|(_, outer)| outer.bounds().meets(bounds) && outer.holds_whole(self))
            .min_by(|a, b| a.1.signed_area().abs().total_cmp(&b.1.signed_area().abs()))
            .map(|(at, _)| at)
    }

    /// The points of the contour laid with sag at most `sag`, in running order: each edge's laid points with the
    /// joint once. A closed contour does not repeat its first point at the end.
    #[must_use]
    pub fn points(&self, sag: Length) -> Vec<Point2> {
        self.joined_points(|curve| curve.polyline(sag))
    }

    /// THE CONTOUR LAID AS STRAIGHT LINES: each edge replaced by the chords of its points laid with sag at most `sag`,
    /// ([`Curve::polyline`]), every chord keeping the tag of its edge - what a strategy reads many times over runs on
    /// lines, its distances exact and cheap, the curves within `sag`.
    ///
    /// # Errors
    ///
    /// The refusal of [`Contour::new`] for chords that do not join: a curve laid with a sag not finite.
    pub fn as_lines(&self, sag: Length) -> Result<Contour<T>, ContourRefusal> {
        let mut chords = Vec::new();
        for edge in self.edges.iter() {
            let points = edge.curve.polyline(sag);
            chords.extend(points.windows(2).filter_map(|pair| match pair {
                [from, to] if from.distance(*to) > tol::SAME_POINT.mm => {
                    Some(TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag: edge.tag })
                }
                _ => None,
            }));
        }
        Contour::new(chords).map(|lined| lined.kept(self.closure))
    }

    /// The box of the contour: the boxes of its edges together (the box of each curve the arrangement keeps), exact for
    /// segments and arcs, within the sag of the exact box for an ellipse and a spline.
    #[must_use]
    pub fn bounds(&self) -> Box2 {
        let of_edges = || self.edges.iter().fold(Box2::Empty, |held, edge| held.union(edge.curve.bounds()));
        *self.laid.bounds.get_or_init(of_edges)
    }

    /// The length of the contour: the sum of the lengths of its edges.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.edges.iter().map(|e| e.curve.length()).sum()
    }

    /// THE PLACE `along` FROM THE START OF THE CONTOUR BY ITS LENGTH, edge after edge ([`Curve::at_length`]): the edge
    /// it lies on, the place on that edge, and the way the contour runs there. A place at a joint is the end of the
    /// edge before it. `None` when `along` stands off the contour by more than [`tol::SAME_POINT`].
    #[must_use]
    pub fn at_length(&self, along: f64) -> Option<Station> {
        let total = self.length();
        let off = tol::SAME_POINT.mm;
        if along < -off || along > total + off {
            return None;
        }
        let mut left = along.clamp(0.0, total);
        let last = self.edges.len().checked_sub(1)?;
        for (edge, tagged) in self.edges.iter().enumerate() {
            let length = tagged.curve.length();
            if left <= length || edge == last {
                let at = tagged.curve.at_length(left.min(length))?;
                return Some(Station { edge, at, tangent: tagged.curve.tangent(at.t), along: along.clamp(0.0, total) });
            }
            left -= length;
        }
        None
    }

    /// THE PLACE OF THE CONTOUR NEAREST `p` ([`Curve::nearest`] on every edge), with how far along the contour it
    /// stands; `None` for a contour of no edge.
    #[must_use]
    pub fn nearest_station(&self, p: Point2) -> Option<Station> {
        let mut best: Option<Station> = None;
        let mut gap = f64::INFINITY;
        let mut before = 0.0;
        for (edge, tagged) in self.edges.iter().enumerate() {
            let curve = &tagged.curve;
            let at = curve.nearest(p);
            let off = at.point.distance(p);
            if off < gap {
                let range = curve.range();
                let on =
                    if at.t <= range.from { 0.0 } else { curve.piece(Span { from: range.from, to: at.t }).length() };
                gap = off;
                best = Some(Station { edge, at, tangent: curve.tangent(at.t), along: before + on });
            }
            before += curve.length();
        }
        best
    }

    /// HOW FAR `p` STANDS FROM THE CONTOUR: the distance to its nearest place ([`Curve::nearest`] on every edge), with
    /// none of the work of [`Contour::nearest_station`] on where along it that place stands; `None` for a contour of
    /// no edge.
    #[must_use]
    pub fn distance_to(&self, p: Point2) -> Option<f64> {
        self.laid.near.get_or_init(|| EdgesNear::of(&self.edges)).distance(&self.edges, p)
    }

    /// The circle a closed contour is: one whole circle, or arcs of one circle (centres and radii within `tol::WELD`)
    /// that run round it once. `None` for any other contour. The answer is a whole circle starting at angle zero.
    #[must_use]
    pub fn as_circle(&self) -> Option<Arc2> {
        if self.closure == Closure::Open {
            return None;
        }
        let rounds: Vec<&Arc2> = self
            .edges
            .iter()
            .map(|e| match &e.curve {
                Curve::Round(arc) => Some(arc),
                Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_) => None,
            })
            .collect::<Option<Vec<&Arc2>>>()?;
        let first = **rounds.first()?;
        let same = rounds.iter().all(|arc| {
            arc.centre.distance(first.centre) <= tol::WELD.mm && (arc.radius - first.radius).abs() <= tol::WELD.mm
        });
        let full = core::f64::consts::PI * first.radius * first.radius;
        let once = (self.signed_area().abs() - full).abs() <= tol::WELD.mm * self.length();
        let circle = Arc2 { centre: first.centre, radius: first.radius, start: Angle::ZERO, sweep: Sweep::Whole };
        (same && once).then_some(circle)
    }

    /// The centre of the area of a closed contour, from its laid points; `None` for an open contour or one of no area
    /// (an area under `tol::WELD` times its length: thinner than the weld distance everywhere).
    #[must_use]
    pub fn centroid(&self) -> Option<Point2> {
        if self.closure == Closure::Open {
            return None;
        }
        let laid = self.laid();
        let mut twice_area = 0.0;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut before = *laid.last()?;
        for &here in laid {
            let cross = before.to_vec().cross(here.to_vec());
            twice_area += cross;
            sum_x += (before.x + here.x) * cross;
            sum_y += (before.y + here.y) * cross;
            before = here;
        }
        if (0.5 * twice_area).abs() <= tol::WELD.mm * self.length() {
            return None;
        }
        Some(Point2 { x: sum_x / (3.0 * twice_area), y: sum_y / (3.0 * twice_area) })
    }

    /// The points of the contour with each edge laid at the sag of its own size, laid the first time.
    fn laid(&self) -> &[Point2] {
        self.laid.points.get_or_init(|| self.joined_points(|curve| curve.polyline(default_sag(curve))))
    }

    /// The laid points of every edge, each joint once, the closing point of a closed contour dropped.
    fn joined_points(&self, lay: impl Fn(&Curve) -> Vec<Point2>) -> Vec<Point2> {
        let mut points: Vec<Point2> = Vec::new();
        for edge in self.edges.iter() {
            let laid = lay(&edge.curve);
            let skip = usize::from(!points.is_empty());
            points.extend(laid.into_iter().skip(skip));
        }
        if self.closure == Closure::Closed
            && points.len() > 1
            && let (Some(first), Some(last)) = (points.first().copied(), points.last().copied())
            && first.distance(last) <= tol::WELD.mm
        {
            points.pop();
        }
        points
    }
}

/// The sag a curve is laid at when the caller names none: the sag rule of `tol` for the radius of a circle as long as
/// the curve (exact for a whole circle, finer than needed for a straight piece).
pub(crate) fn default_sag(curve: &Curve) -> Length {
    tol::sag_for_radius(Length::mm(curve.length() / TAU))
}

/// The share of a curve in the signed area of a contour: half the line integral of `x dy - y dx` along it.
///
/// A segment and an arc of a circle or an ellipse in closed form: for `P(e) = c + M cos e + m sin e` the integrand is
/// `(c x m) cos e - (c x M) sin e + (M x m)`, integrated over the sweep. A spline span by span by the five-point Gauss
/// rule, exact on its polynomial of degree five.
pub(crate) fn edge_area(curve: &Curve) -> f64 {
    match curve {
        Curve::Line(segment) => 0.5 * segment.from.to_vec().cross(segment.to.to_vec()),
        Curve::Round(arc) => {
            let from = arc.start.to_radians();
            let sweep = sweep_radians(arc.sweep);
            let to = from + sweep;
            let r = arc.radius;
            let centre = arc.centre;
            f64::midpoint(
                r * centre.x * (to.sin() - from.sin()) - r * centre.y * (to.cos() - from.cos()),
                r * r * sweep,
            )
        }
        Curve::Oval(oval) => {
            let from = oval.start.to_radians();
            let sweep = sweep_radians(oval.sweep);
            let to = from + sweep;
            let centre = oval.centre.to_vec();
            0.5 * (centre.cross(oval.minor) * (to.sin() - from.sin())
                + centre.cross(oval.major) * (to.cos() - from.cos())
                + oval.major.cross(oval.minor) * sweep)
        }
        // exact: over each span the point crossed with the velocity is a polynomial of degree five, which the Gauss
        // rule integrates whole; chords laid within the least sag cut a letter's rounds by 2e-4 of its area
        Curve::Spline(spline) => spline.kept_area(|| {
            let range = spline.range();
            let mut cuts = vec![range.from];
            cuts.extend(spline.inner_knots());
            cuts.push(range.to);
            let twice: f64 = cuts
                .windows(2)
                .filter_map(|pair| match pair {
                    [from, to] => Some(crate::shapes::gauss_over(Span { from: *from, to: *to }, &|t| {
                        spline.at(t).to_vec().cross(spline.velocity(t))
                    })),
                    _ => None,
                })
                .sum();
            0.5 * twice
        }),
    }
}

/// The signed sweep of an arc in radians; a whole turn for a whole curve.
fn sweep_radians(sweep: Sweep) -> f64 {
    match sweep {
        Sweep::Whole => TAU,
        Sweep::Part(angle) => angle.to_radians(),
    }
}

impl Said for ContourRefusal {
    fn phrase(&self) -> Phrase {
        // a place in the list of edges, counted from 1 as the person counts, where the code counts from 0
        match *self {
            ContourRefusal::NoEdges => Phrase::new(key!("curve-contour-no-edges")),
            ContourRefusal::NotFinite { edge } => {
                Phrase::new(key!("curve-contour-not-finite")).with("edge", Arg::place(edge))
            }
            ContourRefusal::WholeAmongOthers { edge } => {
                Phrase::new(key!("curve-contour-whole-among-others")).with("edge", Arg::place(edge))
            }
            ContourRefusal::Gap { after, gap } => {
                Phrase::new(key!("curve-contour-gap")).with("edge", Arg::place(after)).with("gap", Arg::length(gap.mm))
            }
            ContourRefusal::NotClosed { edge } => {
                Phrase::new(key!("curve-contour-not-closed")).with("edge", Arg::place(edge))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ContourRefusal::NoEdges
            | ContourRefusal::NotFinite { .. }
            | ContourRefusal::WholeAmongOthers { .. }
            | ContourRefusal::Gap { .. }
            | ContourRefusal::NotClosed { .. } => Tone::Refusal,
        }
    }
}
