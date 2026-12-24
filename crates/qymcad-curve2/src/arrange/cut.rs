//! The curves cut at their meetings into exact pieces between welded nodes: the edges of the planar graph.

use rustc_hash::{FxHashMap, FxHashSet};

use qymcad_math::{Box2, Point2, Span2};
use qymcad_threads::ThreadBudget;

use super::kept::curve_bits;
use super::worked::{BothWays, Numbered, PiecesOf, Worked};
use super::{BoxPair, Curve, LeftCurve, LeftReason, Length, Pieces, TaggedCurve, meeting_boxes, tol};
use crate::Span;
use crate::contour::default_sag;
use crate::meet::{bend_radius, within_reach};
use crate::weld::Grid;

/// A piece of a curve between two nodes of the graph, as it runs along its curve.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    /// The place of its curve in the list given to the arrangement.
    pub(super) curve: usize,
    /// The parameters of its ends along the curve; on a closed curve `to < from` runs through the seam.
    pub(super) span: Span,
    /// The piece as a curve, in the running direction of its curve.
    pub(super) shape: Curve,
    /// The piece run the other way.
    pub(super) back: Curve,
    /// The point half way along it, by its parameter.
    mid: Point2,
    /// How near the middle of a piece between the same nodes stands when it lies on top of this one, mm.
    reach: f64,
    /// The node it starts at.
    pub(super) from: usize,
    /// The node it ends at.
    pub(super) to: usize,
    /// The piece of the same curve that follows it, where that one is in the graph.
    pub(super) next: Option<usize>,
    /// Whether it is one of the pieces of a closed curve all of whose pieces are in the graph.
    pub(super) round: Round,
    /// What the node it ends at is to its curve: where something met it, or a node put in.
    pub(super) end: EndNode,
}

/// The point half way along a piece by its parameter, and how near the middle of another between the same nodes
/// stands when the two lie on top of each other, mm.
#[derive(Clone, Copy, Debug)]
struct Middle {
    at: Point2,
    reach: f64,
}

impl Piece {
    /// Whether a piece between the same two nodes, shaped `shape` with its middle at `middle`, lies on top of this one:
    /// their middles stand together, or, as two splines over one way may run along it at different paces, the middle of
    /// each stands on the other. Reported behaviour: an outline drawn twice was brought in cut at its corners, the
    /// second also where it began; its pieces lay on the first ones with their middles elsewhere, both were kept, and
    /// the shape bounded no region.
    fn lies_under(&self, shape: &Curve, middle: Middle) -> bool {
        let reach = middle.reach.min(self.reach);
        if self.mid.distance(middle.at) <= reach {
            return true;
        }
        let paced = |curve: &Curve| matches!(curve, Curve::Oval(_) | Curve::Spline(_));
        let reach = Length::mm(reach);
        (paced(&self.shape) || paced(shape))
            && self.shape.nearest_within(middle.at, reach).is_some()
            && shape.nearest_within(self.mid, reach).is_some()
    }
}

/// What the node a piece ends at is to the piece's curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EndNode {
    /// An end of the curve, or a place another curve (or the curve itself) meets it.
    Met,
    /// A node the arrangement put in itself: the seam of a closed curve nothing meets, or the place half way between
    /// two marks that welded to one node.
    PutIn,
}

/// Whether the pieces of a closed curve go all the way round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Round {
    /// A piece of an open curve, or of a closed curve one of whose pieces lies on top of another curve's.
    Part,
    /// One of `pieces` pieces that together are the whole closed curve.
    Whole {
        /// How many pieces the curve was cut into.
        pieces: usize,
    },
}

/// The planar graph: the nodes where pieces end, and the pieces.
pub(super) struct Graph {
    /// The welded nodes.
    pub(super) nodes: Vec<Point2>,
    /// The pieces.
    pub(super) pieces: Vec<Piece>,
    /// The touch distance the curves were cut with ([`greatest_touch`]), mm: two pieces meeting at a node may end that
    /// far apart.
    pub(super) touch: f64,
    /// The circles met at fewer than two places, by their place in the list given, left out of the graph as regions by
    /// themselves ([`Pieces::AtMeetings`]).
    pub(super) alone: Vec<usize>,
    /// The curves, by their place in the list given, every piece of which lies on a piece laid before ([`Laid`]).
    pub(super) covered: Vec<usize>,
}

/// Why a parameter of a curve became a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkKind {
    /// An end of an open curve: kept where a meeting falls on it.
    End,
    /// A meeting with another curve, or with the curve itself.
    Cut,
    /// A node put in: the seam of a closed curve nothing meets, or one put half way to keep a piece from starting and
    /// ending at one node.
    PutIn,
}

/// A place a curve is cut at: its parameter, where it stands, and why.
#[derive(Clone, Copy, Debug)]
struct Mark {
    t: f64,
    at: Point2,
    kind: MarkKind,
}

/// A mark welded to its node.
#[derive(Clone, Copy, Debug)]
struct WeldedMark {
    t: f64,
    node: usize,
    kind: MarkKind,
}

/// The two nodes of a piece, the lower first: pieces between the same two nodes may lie on top of each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct NodePair {
    low: usize,
    high: usize,
}

/// How a cut is asked: the weld, how the pieces are laid, and the touch distance its boxes and its walk read.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cutting<'t> {
    pub(super) tolerance: Length,
    pub(super) laid: Pieces,
    pub(super) touch: Touch,
    /// The threads the pairs are met on; `None` for the calling thread alone. What is found does not depend on it.
    pub(super) threads: Option<&'t ThreadBudget>,
    /// Where the pairs of curves to meet come from.
    pub(super) pairs: Pairs<'t>,
}

/// The pairs of curves whose boxes of reach meet, as a cut is given them.
#[derive(Clone, Copy, Debug)]
pub(super) enum Pairs<'t> {
    /// Looked for among the boxes of the curves cut.
    OfTheBoxes,
    /// Known to the groups the curves were taken from, by their places among the curves cut, in the order of
    /// [`meeting_boxes`], with the number each curve is known by. Every curve given is one the cut admits.
    Given {
        /// The pairs.
        pairs: &'t [BoxPair],
        /// The numbers of the curves, in their order.
        numbers: &'t [u64],
    },
}

/// The greatest touch distance a cut reads, mm: two pieces meeting at a node may end that far apart, and two curves
/// whose boxes are that far apart may still touch.
#[derive(Clone, Copy, Debug)]
pub(super) enum Touch {
    /// The greatest of the curves cut.
    OfTheCurves,
    /// The greatest of a whole drawing a group of its curves is cut out of: what the cut of the whole reads, so the
    /// group is cut as the whole cuts it.
    Given(f64),
}

/// The curves of a cut that can be cut, which of them repeat an earlier one, and the box each reaches.
struct Kept<'a> {
    curves: &'a [&'a Curve],
    repeats: &'a [Repeat],
    boxes: &'a [Box2],
}

impl Kept<'_> {
    /// Whether the curve at `place` repeats an earlier one.
    fn repeated(&self, place: usize) -> bool {
        self.repeats.get(place).is_some_and(|is| *is == Repeat::OfAnEarlier)
    }
}

/// The places every one of the curves `kept` is cut at: its meetings with itself and with those whose boxes it reaches,
/// those not known to `worked` worked out.
fn marks_of(kept: &Kept<'_>, asked: Cutting<'_>, numbers: &[u64], worked: &mut Worked) -> Vec<Vec<Mark>> {
    let Cutting { laid, threads, pairs, .. } = asked;
    let places: Vec<usize> = (0..kept.curves.len()).filter(|place| !kept.repeated(*place)).collect();
    let pairs = match pairs {
        Pairs::OfTheBoxes => meeting_boxes(kept.boxes),
        // a curve that repeats an earlier one has no box in a cut: it is met with nothing
        Pairs::Given { pairs, .. } => {
            pairs.iter().copied().filter(|p| !kept.repeated(p.first) && !kept.repeated(p.second)).collect()
        }
    };
    let among = Numbered { curves: kept.curves, numbers };
    worked.meet(among, &places, &pairs, threads);
    let mut marks: Vec<Vec<Mark>> = vec![Vec::new(); kept.curves.len()];
    for place in places {
        let (Some(number), Some(list)) = (numbers.get(place), marks.get_mut(place)) else { continue };
        // a spline crossing itself is cut at both of its parameters there, as two curves are at their meeting
        let own = worked.own(*number).iter();
        list.extend(own.flat_map(|m| [m.on_first, m.on_second].map(|t| Mark { t, at: m.at, kind: MarkKind::Cut })));
    }
    for pair in pairs {
        let BoxPair { first, second } = pair;
        let met = among.pair(pair).map_or(&[][..], |numbers| worked.met(numbers));
        let (Some(one), Some(other)) = (kept.curves.get(first), kept.curves.get(second)) else { continue };
        for m in met {
            let on_first =
                seam_side(SeamAsk { round: one, partner: other, t: m.on_first, on_partner: m.on_second }, laid);
            let on_second =
                seam_side(SeamAsk { round: other, partner: one, t: m.on_second, on_partner: m.on_first }, laid);
            if let Some(list) = marks.get_mut(first) {
                list.push(Mark { t: on_first, at: m.at, kind: MarkKind::Cut });
            }
            if let Some(list) = marks.get_mut(second) {
                list.push(Mark { t: on_second, at: m.at, kind: MarkKind::Cut });
            }
        }
    }
    marks
}

/// THE GRAPH OF THE CURVES: every curve that can be cut is cut at its meetings with the others, and its pieces are
/// laid between welded nodes; the curves that cannot are put in `left`. Pieces of two curves that lie on top of each
/// other (two rectangles sharing a side) are kept once, or the walk would find two ways along one place. What `worked`
/// knows of the curves is taken from it, and what is worked out is put there.
pub(super) fn cut<T: Copy>(
    curves: &[TaggedCurve<T>],
    asked: Cutting<'_>,
    left: &mut Vec<LeftCurve>,
    worked: &mut Worked,
) -> Graph {
    let Cutting { tolerance, laid, touch, .. } = asked;
    qymcad_math::work::did(qymcad_math::work::WorkKind::CurveArranged, curves.len());
    let admitted = admit(curves, left);
    let kept: Vec<&Curve> = admitted.iter().filter_map(|&k| curves.get(k)).map(|c| &c.curve).collect();
    let touch = match touch {
        Touch::OfTheCurves => greatest_touch(&kept),
        Touch::Given(touch) => touch,
    };
    let margin = Length::mm(tolerance.mm + touch);
    let repeats = repeats(&kept, tolerance);
    let repeated = |place: usize| repeats.get(place).is_some_and(|is| *is == Repeat::OfAnEarlier);
    let boxes: Vec<Box2> = kept
        .iter()
        .enumerate()
        .map(|(place, c)| if c.is_finite() && !repeated(place) { reach_box(c, margin) } else { Box2::Empty })
        .collect();
    let numbers: Vec<u64> = match asked.pairs {
        Pairs::OfTheBoxes => (0..).take(kept.len()).collect(),
        Pairs::Given { numbers, .. } => numbers.to_vec(),
    };
    let marks = marks_of(&Kept { curves: &kept, repeats: &repeats, boxes: &boxes }, asked, &numbers, worked);
    let mut grid = Grid::new(tolerance);
    let mut pieces: Vec<Piece> = Vec::new();
    let mut seen: FxHashMap<NodePair, Vec<usize>> = FxHashMap::default();
    let mut alone = Vec::new();
    let mut covered = Vec::new();
    for (place, own) in marks.into_iter().enumerate() {
        let Some(&index) = admitted.get(place) else { continue };
        let Some(tagged) = curves.get(index) else { continue };
        if repeated(place) {
            covered.push(index);
            continue;
        }
        if laid == Pieces::AtMeetings && met_fewer_than_twice(&tagged.curve, &own) {
            alone.push(index);
            continue;
        }
        let Some(&number) = numbers.get(place) else { continue };
        let mut cut = worked.pieces(&tagged.curve, number);
        match nodes_of(&mut cut, own, &mut grid, tolerance) {
            Ok(nodes) => {
                // Two pieces lie on top of each other within the touch distance of their own curves, never of the
                // largest curve of the drawing: with the largest, a circle of 18.5 mm inside a circle of 50 m lost its
                // region, as the touch distance of the large one (50 mm) took the two halves of the small one for one
                // piece laid twice and the second half was left out.
                let touch = tol::touch_for_radius(Length::mm(bend_radius(&tagged.curve))).mm;
                let mut laid = Laying { index, cut: &mut cut, reach: tolerance.mm + touch + tol::WELD.mm };
                if lay_pieces(&mut laid, &nodes, &mut pieces, &mut seen) == Laid::OnOthers {
                    covered.push(index);
                }
            }
            Err(reason) => left.push(LeftCurve { index, reason }),
        }
        worked.cut(cut);
    }
    Graph { nodes: grid.points().to_vec(), pieces, touch, alone, covered }
}

/// Whether a curve of a drawing is drawn in it before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Repeat {
    /// It is the first on its place.
    First,
    /// An earlier curve runs over the same place: its pieces lie on the pieces of that one.
    OfAnEarlier,
}

/// WHICH OF `curves` REPEAT AN EARLIER ONE: a spline number for number (its meetings are searched for, and a drawing
/// holding each outline several times asks for the square of the copies), and a closed curve by the way it runs, within
/// `tolerance`, wherever it begins and whichever way round it goes. Two closed curves on one place have no single place
/// they meet at, so nothing else of the arrangement tells them for one. Reported behaviour: a drawing held each inner
/// outline twice, the second begun at another point; the two bounded two regions on one place, one a hole of the
/// other, and the shape could not be extruded.
fn repeats(curves: &[&Curve], tolerance: Length) -> Vec<Repeat> {
    let mut seen: FxHashSet<Vec<u64>> = FxHashSet::default();
    let mut is: Vec<Repeat> = curves
        .iter()
        .map(|curve| {
            let Curve::Spline(_) = curve else { return Repeat::First };
            let mut bits = Vec::new();
            curve_bits(curve, &mut bits);
            if seen.insert(bits) { Repeat::First } else { Repeat::OfAnEarlier }
        })
        .collect();
    // two curves on one place have one box: each is asked against those whose box begins where its own does alone
    let mut loops: Vec<ClosedLoop<'_>> = curves
        .iter()
        .enumerate()
        .filter(|(place, curve)| is.get(*place) == Some(&Repeat::First) && curve.is_closed())
        .filter_map(|(place, curve)| match curve.bounds() {
            Box2::Spanned(span) => Some(ClosedLoop { place, curve, span }),
            Box2::Empty => None,
        })
        .collect();
    loops.sort_by(|a, b| a.span.min.x.total_cmp(&b.span.min.x).then(a.place.cmp(&b.place)));
    for (k, one) in loops.iter().enumerate() {
        for other in loops.iter().skip(k + 1).take_while(|other| other.span.min.x - one.span.min.x <= BOX_OFF.mm) {
            let later = one.place.max(other.place);
            if is.get(later) == Some(&Repeat::First)
                && one.runs_over(other, tolerance)
                && let Some(slot) = is.get_mut(later)
            {
                *slot = Repeat::OfAnEarlier;
            }
        }
    }
    is
}

/// A closed curve of a drawing: its place in the list and its box.
struct ClosedLoop<'a> {
    place: usize,
    curve: &'a Curve,
    span: Span2,
}

impl ClosedLoop<'_> {
    /// Whether this loop and `other` run over one place: their boxes are one, they are as long as each other to
    /// [`AS_LONG`], and every place `other` is laid at stands on this one.
    fn runs_over(&self, other: &ClosedLoop<'_>, tolerance: Length) -> bool {
        if self.span.min.distance(other.span.min) > BOX_OFF.mm || self.span.max.distance(other.span.max) > BOX_OFF.mm {
            return false;
        }
        let long = self.curve.length();
        (other.curve.length() - long).abs() <= AS_LONG * long
            && other
                .curve
                .places(default_sag(other.curve))
                .into_iter()
                .all(|t| self.curve.nearest_within(other.curve.at(t), tolerance).is_some())
    }
}

/// How far apart the boxes of two loops on one place may stand: the box of an ellipse or a spline is read off the
/// points it is laid at, which stand elsewhere from another start.
const BOX_OFF: Length = Length::mm(2.0 * tol::SAG_MAX.mm);

/// How far apart, as a share, the lengths of two loops on one place may stand: a loop that runs twice over the way of
/// another is twice as long, and the length of one ellipse is summed a little otherwise from another start.
const AS_LONG: f64 = 0.01;

/// A meeting on a whole circle whose seam side is asked: the circle, the curve meeting it, the parameter on each.
#[derive(Clone, Copy)]
struct SeamAsk<'a> {
    round: &'a Curve,
    partner: &'a Curve,
    t: f64,
    on_partner: f64,
}

/// THE PARAMETER OF A MEETING ON A WHOLE CIRCLE as the pieces of the circle are ordered by (`Pieces::AtMeetings`): a
/// circle met by a segment, at the angle about its centre of the segment's own point there, from its start round to
/// below a whole turn. The pieces of a circle run from its smallest angle, and a meeting at the seam is the first piece
/// or the last by the sign of a rounding: a segment touching a circle at the angle 0 met it 4e-15 below the axis on the
/// segment, and the sketch put that piece last; the middle of the two curves' points (`Meeting::at`) stands on the axis
/// and put it first, which turned the order of the regions round the circle and the names of the faces built from
/// them (`samples/vacuumCleaner.qcad`, two picks of a rounding lost). Any other meeting keeps its parameter.
fn seam_side(ask: SeamAsk<'_>, laid: Pieces) -> f64 {
    let SeamAsk { round, partner, t, on_partner } = ask;
    let (Pieces::AtMeetings, Curve::Round(arc), Curve::Line(line)) = (laid, round, partner) else { return t };
    if arc.sweep != crate::Sweep::Whole {
        return t;
    }
    let p = line_point(line, arc, on_partner);
    arc.share_of(p).min(1.0 - f64::EPSILON)
}

/// THE POINT OF A SEGMENT WHERE IT MEETS A CIRCLE, from the segment's start along its direction by the roots of the
/// segment's line and the circle: the point of the line nearest the centre where that stands within the touch
/// distance of the rim (a touch), else the root nearest the parameter `near` the meeting was found at.
fn line_point(line: &crate::Segment2, arc: &crate::Arc2, near: f64) -> Point2 {
    let (a, b, c) = (line.from, line.to, arc.centre);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (fx, fy) = (a.x - c.x, a.y - c.y);
    let aa = dx * dx + dy * dy;
    let at = |t: f64| Point2 { x: a.x + dx * t, y: a.y + dy * t };
    if aa <= 0.0 {
        return a;
    }
    let bb = 2.0 * (fx * dx + fy * dy);
    let t_near = -bb / (2.0 * aa);
    let foot = at(t_near);
    let gap = ((foot - c).length() - arc.radius).abs();
    if gap <= tol::touch_for_radius(Length::mm(arc.radius)).mm {
        return foot;
    }
    let cc = fx * fx + fy * fy - arc.radius * arc.radius;
    let disc = (bb * bb - 4.0 * aa * cc).max(0.0).sqrt();
    let roots = [(-bb - disc) / (2.0 * aa), (-bb + disc) / (2.0 * aa)];
    at(if (roots[0] - near).abs() <= (roots[1] - near).abs() { roots[0] } else { roots[1] })
}

/// How far apart, in radians round the circle, two meetings are one place.
const SAME_TURN: f64 = 1e-6;

/// True when `curve` is a whole circle and `marks` hold fewer than two places of it more than [`SAME_TURN`] apart: a
/// lone touch does not divide a circle.
fn met_fewer_than_twice(curve: &Curve, marks: &[Mark]) -> bool {
    let Curve::Round(arc) = curve else { return false };
    if arc.sweep != crate::Sweep::Whole {
        return false;
    }
    let mut turns: Vec<f64> =
        marks.iter().map(|m| (m.t * core::f64::consts::TAU).rem_euclid(core::f64::consts::TAU)).collect();
    turns.sort_by(f64::total_cmp);
    turns.dedup_by(|later, earlier| (*later - *earlier).abs() < SAME_TURN);
    turns.len() < 2
}

/// The places of the curves the arrangement can take: finite, and within `tol::MAX_COORD` (no point of a curve stands
/// farther from its start than its length). The others go to `left`.
pub(super) fn admit<T: Copy>(curves: &[TaggedCurve<T>], left: &mut Vec<LeftCurve>) -> Vec<usize> {
    let mut admitted = Vec::with_capacity(curves.len());
    for (index, tagged) in curves.iter().enumerate() {
        let curve = &tagged.curve;
        if !curve.is_finite() {
            left.push(LeftCurve { index, reason: LeftReason::NotFinite });
            continue;
        }
        if !within_reach(curve) {
            left.push(LeftCurve { index, reason: LeftReason::OutOfRange });
            continue;
        }
        admitted.push(index);
    }
    admitted
}

/// THE GROUPS OF `curves` NO OTHER MEETS: two curves whose boxes of reach meet ([`reach_boxes`]) are of one group,
/// closed over that. Curves of different groups neither meet nor weld in the arrangement.
pub(super) fn groups_of(curves: &[&Curve], tolerance: Length) -> qymcad_math::Groups {
    let mut groups = qymcad_math::Groups::new(curves.len());
    for BoxPair { first, second } in meeting_boxes(&reach_boxes(curves, tolerance)) {
        groups.join(qymcad_math::Joined { one: first, other: second });
    }
    groups
}

/// THE PLACES OF THE CURVES TIED TO `seeds` in the arrangement of `curves`, ascending: every curve whose box of reach
/// (as [`cut`] reads it, with the greatest touch distance of all the curves) meets the box of a curve of the group, the
/// group closed over that. Curves of different groups neither meet nor weld, so the regions of a group are the regions
/// the whole arrangement finds bounded by its curves; which region of another group holds one of them it cannot tell.
pub(super) fn tied<T: Copy>(curves: &[TaggedCurve<T>], seeds: &[usize], tolerance: Length) -> Vec<usize> {
    let mut groups = groups_of(&curves.iter().map(|c| &c.curve).collect::<Vec<_>>(), tolerance);
    let seeded: Vec<usize> = seeds.iter().map(|s| groups.group(*s)).collect();
    (0..curves.len()).filter(|k| seeded.contains(&groups.group(*k))).collect()
}

/// THE BOXES OF REACH OF `curves`, in their order, as the arrangement reads them: the box of each
/// ([`Curve::bounds`]) grown by `tolerance` and the greatest touch distance of all of them (a touch is
/// reported up to that far off either curve), so two curves that meet have boxes that meet; a curve that is not finite
/// has none. The one reckoning of the cut of the arrangement and of the curves tied to a group.
#[must_use]
pub fn reach_boxes(curves: &[&Curve], tolerance: Length) -> Vec<Box2> {
    let margin = Length::mm(tolerance.mm + greatest_touch(curves));
    curves.iter().map(|c| if c.is_finite() { reach_box(c, margin) } else { Box2::Empty }).collect()
}

/// How far off either of the finite ones of `curves` a touch is reported at most, mm: the greatest touch distance of
/// them taken up to the next of a row of steps, each twice the one before, from the least touch distance there is. It
/// is a margin of the boxes and of the ends at a node, so more of it finds the same meetings; a step holds while one
/// curve is stretched. Read to the bit, the longest curve of a drawing dragged by a node laid the boxes and the groups
/// of all 3 236 curves anew on every frame.
pub(super) fn greatest_touch(curves: &[&Curve]) -> f64 {
    let radius = curves.iter().filter(|c| c.is_finite()).map(|c| bend_radius(c)).fold(0.0, f64::max);
    let greatest = tol::touch_for_radius(Length::mm(radius)).mm;
    let mut step = tol::touch_for_radius(Length::mm(0.0)).mm;
    while step < greatest {
        step *= 2.0;
    }
    step
}

/// The box a meeting of the curve may lie in: its box ([`Curve::bounds`]) grown by `margin` (the weld distance
/// and the greatest touch distance: a touch is reported up to that far off either curve).
pub(super) fn reach_box(curve: &Curve, margin: Length) -> Box2 {
    curve.bounds().grown(margin)
}

/// The node a point is welded to.
fn weld_at(grid: &mut Grid, p: Point2) -> Result<usize, LeftReason> {
    grid.weld(p).map(crate::weld::PointSlot::index).map_err(|refusal| LeftReason::Weld { refusal })
}

/// How many times the weld a chord is past which a piece is not measured: twice leaves the error of the measure of a
/// length far behind.
const CHORD_CLEAR: f64 = 2.0;

/// True when the piece of the curve `cut` over `span` is shorter than `tolerance`; a span of no width is.
fn short(cut: &mut PiecesOf<'_>, span: Span, tolerance: Length) -> bool {
    let curve = cut.curve;
    if (span.to - span.from).abs() <= 0.0 {
        return true;
    }
    // no curve is shorter than its chord: only a piece whose ends stand near is cut out and measured
    if curve.at(span.from).distance(curve.at(span.to)) > CHORD_CLEAR * tolerance.mm {
        return false;
    }
    cut.length(span) <= tolerance.mm
}

/// The parameter half way along the span from `from` to `to`; on a closed curve a span with `to <= from` runs
/// through the seam (the whole curve where they are equal).
fn middle(curve: &Curve, span: Span) -> f64 {
    let Span { from, to } = span;
    if to > from {
        return f64::midpoint(from, to);
    }
    if !curve.is_closed() {
        return from;
    }
    let range = curve.range();
    let width = range.to - range.from;
    let mid = 0.5 * (from + to + width);
    if mid >= range.to { mid - width } else { mid }
}

/// THE NODES OF ONE CURVE in the order of its parameter: its ends (an open curve) and its meetings, welded, the marks
/// that fall on one node within a piece shorter than the weld, or on one place of the curve, taken as one (an end
/// kept over a meeting on it). Where
/// two consecutive nodes are one node with a long piece between (a closed curve met once or not at all, an open curve
/// whose ends meet), a node is put half way, so no piece starts and ends at one node: the walk tells the two ways
/// along a piece apart by its ends.
fn nodes_of(
    cut: &mut PiecesOf<'_>,
    marks: Vec<Mark>,
    grid: &mut Grid,
    tolerance: Length,
) -> Result<Vec<WeldedMark>, LeftReason> {
    let curve = cut.curve;
    let marks = seated(curve, marks);
    let mut kept = welded_marks(cut, marks, grid, tolerance)?;
    if curve.is_closed() {
        close_seam(cut, &mut kept, grid, tolerance)?;
    }
    let full = halves(curve, &kept, grid)?;
    if full.len() < 2 {
        return Err(LeftReason::TooSmall);
    }
    Ok(full)
}

/// The marks of a curve in the order of its parameter: the ends of an open curve added; on a closed one a meeting at
/// the seam read at its start, as the end of the range of a closed curve is its start, so two meetings there, one
/// read at each end, are one node and not a piece of no length round the seam.
fn seated(curve: &Curve, mut marks: Vec<Mark>) -> Vec<Mark> {
    let range = curve.range();
    if curve.is_closed() {
        let width = range.to - range.from;
        for mark in &mut marks {
            if mark.t >= range.to {
                mark.t -= width;
            }
        }
    } else {
        marks.push(Mark { t: range.from, at: curve.at(range.from), kind: MarkKind::End });
        marks.push(Mark { t: range.to, at: curve.at(range.to), kind: MarkKind::End });
    }
    marks.sort_by(|x, y| x.t.total_cmp(&y.t));
    marks
}

/// The marks welded into nodes, those that fall on one node within a piece shorter than the weld, or on one place of
/// the curve, taken as one (an end kept over a meeting on it).
fn welded_marks(
    cut: &mut PiecesOf<'_>,
    marks: Vec<Mark>,
    grid: &mut Grid,
    tolerance: Length,
) -> Result<Vec<WeldedMark>, LeftReason> {
    let mut kept: Vec<WeldedMark> = Vec::with_capacity(marks.len());
    for mark in marks {
        let here = WeldedMark { t: mark.t, node: weld_at(grid, mark.at)?, kind: mark.kind };
        // Two marks on one place of the curve are one node even where their points welded apart: a touch read at an
        // end of a line names the end's parameter and a point half way to the other curve. Reported behaviour: a
        // circle passing 0.02 mm outside a corner of a square, inside the touch distance, met one side at its end
        // 0.011 mm from the corner; the side was cut there into a piece of no length and the walk round it was
        // refused.
        let span = Span { from: kept.last().map_or(here.t, |last| last.t), to: here.t };
        if let Some(last) = kept.last_mut()
            && ((last.node == here.node && short(cut, span, tolerance)) || short(cut, span, tol::SAME_POINT))
        {
            if here.kind == MarkKind::End {
                *last = here;
            }
            continue;
        }
        kept.push(here);
    }
    Ok(kept)
}

/// The seam of a closed curve closed: a last node that is the first one across a short piece goes, and a curve met
/// nowhere takes a node at its start.
fn close_seam(
    cut: &mut PiecesOf<'_>,
    kept: &mut Vec<WeldedMark>,
    grid: &mut Grid,
    tolerance: Length,
) -> Result<(), LeftReason> {
    let curve = cut.curve;
    if kept.len() >= 2
        && let Some(first) = kept.first().copied()
        && let Some(last) = kept.last().copied()
        && first.node == last.node
        && short(cut, Span { from: last.t, to: first.t }, tolerance)
    {
        kept.pop();
    }
    if kept.is_empty() {
        let range = curve.range();
        kept.push(WeldedMark { t: range.from, node: weld_at(grid, curve.at(range.from))?, kind: MarkKind::PutIn });
    }
    Ok(())
}

/// The nodes with a node put half way where two consecutive nodes are one node with a long piece between (a closed
/// curve met once or not at all, an open curve whose ends meet), so no piece starts and ends at one node.
fn halves(curve: &Curve, kept: &[WeldedMark], grid: &mut Grid) -> Result<Vec<WeldedMark>, LeftReason> {
    let closed = curve.is_closed();
    let mut full: Vec<WeldedMark> = Vec::with_capacity(kept.len() + 1);
    for (k, here) in kept.iter().enumerate() {
        full.push(*here);
        let next = match kept.get(k + 1) {
            Some(next) => Some(*next),
            None if closed => kept.first().copied(),
            None => None,
        };
        if let Some(next) = next
            && next.node == here.node
        {
            let t = middle(curve, Span { from: here.t, to: next.t });
            let node = weld_at(grid, curve.at(t))?;
            if node == here.node {
                return Err(LeftReason::TooSmall);
            }
            full.push(WeldedMark { t, node, kind: MarkKind::PutIn });
        }
    }
    full.sort_by(|x, y| x.t.total_cmp(&y.t));
    Ok(full)
}

/// What laying the pieces of one curve needs to know of it.
struct Laying<'a, 'c> {
    index: usize,
    cut: &'a mut PiecesOf<'c>,
    /// How near the middles of two pieces between the same nodes stand when they lie on top of each other, mm.
    reach: f64,
}

/// The pieces of one curve between its consecutive nodes (and from the last round to the first on a closed curve),
/// added to `pieces`; a piece lying on top of one already there (the same two nodes, the middles within reach) is
/// left out. The pieces kept are linked to the one that follows each along the curve. Answers whether the curve laid
/// a piece of its own.
fn lay_pieces(
    laid: &mut Laying<'_, '_>,
    nodes: &[WeldedMark],
    pieces: &mut Vec<Piece>,
    seen: &mut FxHashMap<NodePair, Vec<usize>>,
) -> Laid {
    let curve = laid.cut.curve;
    let closed = curve.is_closed();
    let mut ends: Vec<PieceEnds> = nodes
        .windows(2)
        .filter_map(|pair| match pair {
            [from, to] => Some(PieceEnds { from: *from, to: *to }),
            _ => None,
        })
        .collect();
    if closed && let (Some(last), Some(first)) = (nodes.last(), nodes.first()) {
        ends.push(PieceEnds { from: *last, to: *first });
    }
    let reach = laid.reach;
    let mut own: Vec<Option<usize>> = Vec::with_capacity(ends.len());
    let mut on_others = 0_usize;
    for end in &ends {
        if end.from.node == end.to.node {
            own.push(None);
            continue;
        }
        let span = Span { from: end.from.t, to: end.to.t };
        let mid = curve.at(middle(curve, span));
        let key = NodePair { low: end.from.node.min(end.to.node), high: end.from.node.max(end.to.node) };
        let BothWays { along: shape, back } = laid.cut.over(span);
        let on_top = seen.get(&key).is_some_and(|list| {
            list.iter().filter_map(|&p| pieces.get(p)).any(|p| p.lies_under(&shape, Middle { at: mid, reach }))
        });
        if on_top {
            on_others += 1;
            own.push(None);
            continue;
        }
        let index = pieces.len();
        pieces.push(Piece {
            curve: laid.index,
            span,
            shape,
            back,
            mid,
            reach,
            from: end.from.node,
            to: end.to.node,
            next: None,
            round: Round::Part,
            end: if end.to.kind == MarkKind::PutIn { EndNode::PutIn } else { EndNode::Met },
        });
        seen.entry(key).or_default().push(index);
        own.push(Some(index));
    }
    for (k, here) in own.iter().enumerate() {
        let next = match own.get(k + 1) {
            Some(next) => *next,
            None if closed => own.first().copied().flatten(),
            None => None,
        };
        if let (Some(here), Some(next)) = (*here, next)
            && let Some(piece) = pieces.get_mut(here)
        {
            piece.next = Some(next);
        }
    }
    if closed && own.iter().all(Option::is_some) {
        for &index in own.iter().flatten() {
            if let Some(piece) = pieces.get_mut(index) {
                piece.round = Round::Whole { pieces: own.len() };
            }
        }
    }
    if on_others > 0 && own.iter().all(Option::is_none) { Laid::OnOthers } else { Laid::Own }
}

/// What a curve laid of its pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Laid {
    /// A piece of its own, or nothing at all (a curve of one node).
    Own,
    /// Every piece lay on a piece of a curve laid before it: the curve is drawn again on top of others.
    OnOthers,
}

/// The two nodes a piece runs between, in the running direction of its curve.
#[derive(Clone, Copy, Debug)]
struct PieceEnds {
    from: WeldedMark,
    to: WeldedMark,
}
