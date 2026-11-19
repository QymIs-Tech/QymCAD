//! THE SOURCE OF EVERY PIECE OF A CURVE a profile runs along: the sketch curve, and - a curve cut by its neighbours
//! giving several pieces, each the side of a face of its own - which piece. A piece is told by what cut it off: the
//! curve crossing it at its start along the curve, the smallest by its id, over every region of the sketch (what
//! crosses a piece is there whether or not the region beyond the crossing is picked); the piece holding the start of
//! its curve has none. It is numbered among the pieces of its curve cut off by the same curve, in their order along
//! the curve. This is the rule the released program named the walls of a profile by, so a wall of a document it saved
//! is named alike here: told by the neighbour before it in the loop and only for a curve giving the picked regions two
//! edges or more, the walls of the propeller example cut by the curves of its hub took names the document does not
//! hold, and a blend found none of its 8 edges.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use qymcad_curve2::arrange::Region;
use qymcad_curve2::arrange::TaggedCurve;
use qymcad_curve2::{Contour, Curve, Segment2, Sweep, TaggedEdge};
use qymcad_doc::{EntityRec, Id};
use qymcad_kernel_port::{ProfileFrom, SideSource};
use qymcad_math::Point2;
use qymcad_value::{CellSide, grid_cell};

/// Points are told apart to a millionth of a millimetre: the ends of two pieces meeting at a crossing are one point.
const SPOT_STEP: f64 = 1e-6;
/// A line stands upright when its run in X is below this share of its length: a vertical line of a solved sketch
/// comes with X differing by 2e-14 between its ends, and the sign of that difference turned the way along it.
const UPRIGHT: f64 = 1e-9;
/// Along a spline its pieces are ordered by X, then by Y at this weight.
const SPLINE_Y: f64 = 1e-6;

/// A point rounded to [`SPOT_STEPS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Spot {
    x: i64,
    y: i64,
}

impl Spot {
    /// The spot of `p`: each coordinate to the nearest step; a coordinate past any of the program stands at zero.
    fn of(p: Point2) -> Spot {
        let step = |v: f64| CellSide::new(SPOT_STEP).and_then(|cell| grid_cell(v + SPOT_STEP * 0.5, cell)).unwrap_or(0);
        Spot { x: step(p.x), y: step(p.y) }
    }
}

/// A piece of a curve, by its source and the spot of its middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PieceKey {
    entity: Id<EntityRec>,
    middle: Spot,
}

/// A piece as the rule orders it.
struct PieceAt {
    middle: Spot,
    along: f64,
    cut: Option<Id<EntityRec>>,
}

/// The sources of the pieces of a profile, by piece.
pub(crate) struct PieceSources {
    sources: BTreeMap<PieceKey, SideSource>,
}

impl PieceSources {
    /// The source of the piece `edge` is of the curve `entity`; a piece the rule was not asked of stands as its curve.
    pub(crate) fn of(&self, entity: Id<EntityRec>, edge: &TaggedEdge<impl Copy>) -> SideSource {
        let key = PieceKey { entity, middle: Spot::of(middle(&edge.curve)) };
        self.sources.get(&key).copied().unwrap_or(SideSource {
            from: ProfileFrom::Sketch(entity.key()),
            piece: 0,
            cut_by: None,
        })
    }
}

/// The middle of a piece: what tells it from the other pieces of its curve. A whole circle by its point at angle 0.
fn middle(curve: &Curve) -> Point2 {
    match curve {
        Curve::Round(arc) if matches!(arc.sweep, Sweep::Whole) => {
            Point2 { x: arc.centre.x + arc.radius, y: arc.centre.y }
        }
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => {
            let span = curve.range();
            curve.at(f64::midpoint(span.from, span.to))
        }
    }
}

/// The way along a line, one way for both of its orientations: towards growing X, or growing Y where it stands
/// upright.
fn along_line(line: &Segment2) -> Point2 {
    let dx = line.to.x - line.from.x;
    let dy = line.to.y - line.from.y;
    let len = (dx * dx + dy * dy).sqrt().max(f64::MIN_POSITIVE);
    let flip = if dx.abs() <= UPRIGHT * len { dy < 0.0 } else { dx < 0.0 };
    let s = if flip { -1.0 / len } else { 1.0 / len };
    Point2 { x: dx * s, y: dy * s }
}

/// Where along its curve a piece stands, as the pieces of one curve are ordered: along a line by its middle, along an
/// arc or an ellipse by the angle of its middle, along a spline by X then Y.
fn along(curve: &Curve) -> f64 {
    let m = middle(curve);
    match curve {
        Curve::Line(s) => {
            let way = along_line(s);
            m.x * way.x + m.y * way.y
        }
        Curve::Round(arc) => match arc.sweep {
            Sweep::Whole => 0.0,
            Sweep::Part(_) => (m - arc.centre).heading().to_radians().rem_euclid(core::f64::consts::TAU),
        },
        Curve::Oval(oval) => oval.eccentric_of(m).to_radians().rem_euclid(core::f64::consts::TAU),
        Curve::Spline(_) => m.x + m.y * SPLINE_Y,
    }
}

/// Where a piece begins along its curve, as [`along`] measures: its end lower along the curve - or none where the
/// piece holds the start of the curve itself (an arc over the angle 0 of its circle, a whole circle or ellipse).
fn start(curve: &Curve) -> Option<Point2> {
    let tau = core::f64::consts::TAU;
    match curve {
        Curve::Line(s) => {
            let way = along_line(s);
            let at = |p: Point2| p.x * way.x + p.y * way.y;
            Some(if at(s.from) <= at(s.to) { s.from } else { s.to })
        }
        Curve::Round(arc) => {
            let Sweep::Part(sweep) = arc.sweep else { return None };
            let ends = curve.ends()?;
            let angle = |q: Point2| (q - arc.centre).heading().to_radians().rem_euclid(tau);
            // counter-clockwise from its first end to its second
            let (first, second) =
                if sweep.to_radians() > 0.0 { (ends.start, ends.end) } else { (ends.end, ends.start) };
            (angle(second) >= angle(first)).then_some(first)
        }
        Curve::Oval(oval) => {
            let Sweep::Part(sweep) = oval.sweep else { return None };
            let ends = curve.ends()?;
            let run = sweep.to_radians();
            let low = if run >= 0.0 { oval.start.to_radians() } else { oval.start.to_radians() + run };
            (low.rem_euclid(tau) + run.abs() <= tau).then_some(if run >= 0.0 { ends.start } else { ends.end })
        }
        Curve::Spline(_) => {
            let ends = curve.ends()?;
            let at = |q: Point2| q.x + q.y * SPLINE_Y;
            Some(if at(ends.start) <= at(ends.end) { ends.start } else { ends.end })
        }
    }
}

/// The edges of a region, outer loop and holes.
fn edges_of<T: Copy>(region: &Region<T>) -> impl Iterator<Item = &TaggedEdge<T>> {
    core::iter::once(&region.outer).chain(&region.holes).flat_map(Contour::edges)
}

/// THE SOURCES OF THE PIECES of the curves `picked` runs along (the edges of the picked loops, each with its curve),
/// told by the curves meeting at their starts over every region of the sketch (`all`) and the ends of the whole curves
/// (`curves`).
pub(crate) fn piece_sources<'e>(
    all: &[Region<Id<EntityRec>>],
    curves: &[TaggedCurve<Id<EntityRec>>],
    picked: impl Iterator<Item = &'e TaggedEdge<Id<EntityRec>>>,
) -> PieceSources {
    // the curves meeting at every end of every piece of the sketch, and the pieces of each there
    let mut meeting: HashMap<Spot, BTreeMap<Id<EntityRec>, BTreeSet<Spot>>> = HashMap::new();
    for edge in all.iter().flat_map(edges_of) {
        let Some(ends) = edge.curve.ends() else { continue };
        let middle = Spot::of(middle(&edge.curve));
        for end in [ends.start, ends.end] {
            meeting.entry(Spot::of(end)).or_default().entry(edge.tag).or_default().insert(middle);
        }
    }
    let ends_of: HashMap<Id<EntityRec>, Vec<Spot>> = curves
        .iter()
        .map(|c| (c.tag, c.curve.ends().map_or_else(Vec::new, |e| vec![Spot::of(e.start), Spot::of(e.end)])))
        .collect();
    let mut pieces: BTreeMap<Id<EntityRec>, Vec<PieceAt>> = BTreeMap::new();
    for edge in picked {
        let src = edge.tag;
        let middle = Spot::of(middle(&edge.curve));
        // what cuts the piece off at its start, the smallest by its id: inside its curve, any other curve meeting it
        // there; at an end of its curve, only one running on through that point (pieces on both sides of it) - a
        // curve only ending there is the corner the two meet at, and the piece keeps the name it always had
        let cut = start(&edge.curve).and_then(|at| {
            let spot = Spot::of(at);
            let at_its_end = ends_of.get(&src).is_some_and(|e| e.contains(&spot));
            meeting
                .get(&spot)?
                .iter()
                .find(|(other, there)| **other != src && (!at_its_end || there.len() >= 2))
                .map(|(other, _)| *other)
        });
        let of = pieces.entry(src).or_default();
        if !of.iter().any(|p| p.middle == middle) {
            of.push(PieceAt { middle, along: along(&edge.curve), cut });
        }
    }
    let mut sources = BTreeMap::new();
    for (src, mut of) in pieces {
        of.sort_by(|a, b| a.along.total_cmp(&b.along).then(a.middle.cmp(&b.middle)));
        let mut counted: HashMap<Option<Id<EntityRec>>, u16> = HashMap::new();
        for p in of {
            let split = counted.entry(p.cut).or_insert(0);
            let source = SideSource {
                from: ProfileFrom::Sketch(src.key()),
                piece: *split,
                cut_by: p.cut.map(Id::<EntityRec>::key),
            };
            *split = split.saturating_add(1);
            sources.insert(PieceKey { entity: src, middle: p.middle }, source);
        }
    }
    PieceSources { sources }
}
