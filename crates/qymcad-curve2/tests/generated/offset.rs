//! Offsets of generated curves and chains: every point of every piece stands the distance from the source, within
//! the offset's tolerance (no loop left in, nothing laid nearer the curve than asked); a line and an arc keep their
//! kind and an arc its centre; an arc offset towards its centre by its radius or more is refused; a spline's offset
//! holds a bounded number of poles; a closed chain offset stands the distance from its chain.

use proptest::prelude::{Just, prop_assert, prop_assert_eq, prop_oneof, proptest};
use qymcad_curve2::{Contour, Curve, Offset, OffsetRefusal, OffsetSide};
use qymcad_math::{Length, tol};

use crate::strategies::{config, distance_to, line, oval, places, region, round, size, spline};

/// The places along each piece the distance is checked at.
const LOOKS: u32 = 64;

/// The most poles of the offset of a spline whose bends are wider than the distance, per node of the spline: a
/// 39-node spline with 10 mm bends was laid in at most eight per node, while a run fitted round a loop it should
/// have lost took 212.
const POLES_PER_NODE: usize = 8;

/// A spline of 3 to 40 nodes 10 mm apart, turning at most 30 deg at a node: its bends stay wider than 19 mm.
fn gentle_spline() -> impl proptest::prelude::Strategy<Value = Curve> {
    use proptest::prelude::Strategy;
    proptest::collection::vec(-30.0..30.0_f64, 2..40).prop_filter_map("a spline", |turns| {
        let mut heading = 0.0_f64;
        let mut at = qymcad_math::Point2::ORIGIN;
        let mut nodes = vec![at];
        for turn in turns {
            heading += turn.to_radians();
            at += qymcad_math::Vec2::at_heading(qymcad_math::Angle::radians(heading)) * 10.0;
            nodes.push(at);
        }
        qymcad_curve2::BSpline::through(&qymcad_curve2::SplineThrough {
            nodes,
            handles: Vec::new(),
            closure: qymcad_curve2::Closure::Open,
        })
        .ok()
        .map(Curve::Spline)
    })
}

fn side() -> impl proptest::prelude::Strategy<Value = OffsetSide> {
    prop_oneof![Just(OffsetSide::Left), Just(OffsetSide::Right)]
}

/// The worst distance of the points of `pieces` from `source`, against `distance`: below zero where a point stands
/// nearer than asked, above where farther.
struct Stray {
    nearer: f64,
    farther: f64,
}

/// An offset and the curves it was laid from.
#[derive(Clone, Copy)]
struct Laid<'a> {
    pieces: &'a [Curve],
    source: &'a [Curve],
}

fn stray(laid: &Laid<'_>, distance: f64) -> Stray {
    let Laid { pieces, source } = *laid;
    let mut out = Stray { nearer: 0.0, farther: 0.0 };
    for piece in pieces {
        for t in places(piece, LOOKS) {
            let d = distance_to(source, piece.at(t)) - distance;
            out.nearer = out.nearer.min(d);
            out.farther = out.farther.max(d);
        }
    }
    out
}

/// The slack of a check on a curve of `size`: the offset's own tolerance and the rounding of the search.
fn slack(size: f64) -> f64 {
    tol::OFFSET.mm + 1e-9 * size
}

proptest! {
    #![proptest_config(config(48))]

    #[test]
    fn every_point_of_an_offset_line_or_arc_stands_the_distance_from_it(
        c in prop_oneof![line(), round()], d in size(), s in side(),
    ) {
        let by = Offset { distance: Length::mm(d), side: s };
        match (&c, c.offset(by)) {
            (Curve::Round(arc), Err(OffsetRefusal::PastRadius { radius })) => {
                let inward = matches!(s, OffsetSide::Left) == arc_runs_left(arc);
                prop_assert!(inward && d >= arc.radius - 1e-9, "refused only inward past the radius");
                prop_assert!((radius.mm - arc.radius).abs() <= 1e-9 * arc.radius.max(1.0));
            }
            (_, Err(refusal)) => prop_assert!(false, "{c:?} refused {refusal:?}"),
            (_, Ok(pieces)) => {
                prop_assert_eq!(pieces.len(), 1, "a line or an arc offsets as one curve");
                match (&c, &pieces[0]) {
                    (Curve::Line(_), Curve::Line(_)) => {}
                    (Curve::Round(a), Curve::Round(b)) => {
                        prop_assert!(a.centre.distance(b.centre) <= 1e-9 * a.centre.to_vec().length().max(1.0));
                    }
                    (got, want) => prop_assert!(false, "the kind changed: {got:?} -> {want:?}"),
                }
                let worst = stray(&Laid { pieces: &pieces, source: std::slice::from_ref(&c) }, d);
                let size = c.length().max(d).max(1.0);
                let (nearer, farther) = (worst.nearer, worst.farther);
                prop_assert!(nearer >= -slack(size) && farther <= slack(size), "{nearer}..{farther}");
            }
        }
    }

    #[test]
    fn every_point_of_an_offset_oval_or_spline_stands_the_distance_from_its_curve(
        c in prop_oneof![oval(), spline(40)], d in 0.1..20.0_f64, s in side(),
    ) {
        let by = Offset { distance: Length::mm(d), side: s };
        if let Ok(pieces) = c.offset(by) {
            let worst = stray(&Laid { pieces: &pieces, source: std::slice::from_ref(&c) }, d);
            let size = c.length().max(d).max(1.0);
            // Of an open curve another stretch may pass nearer than the distance to a point laid from this one (an S
            // whose arms stand closer than twice the distance); only a closed curve bounds what lies within it.
            if c.is_closed() {
                prop_assert!(worst.nearer >= -slack(size), "a point nearer than asked by {}", -worst.nearer);
            }
            prop_assert!(worst.farther <= slack(size), "a point farther than asked by {}", worst.farther);
        }
    }

    #[test]
    fn the_offset_of_a_long_gently_bending_spline_holds_a_few_poles_per_node(
        c in gentle_spline(), d in 0.1..5.0_f64, s in side(),
    ) {
        let Curve::Spline(source) = &c else { return Ok(()) };
        let nodes = source.spans() + 1;
        if let Ok(pieces) = c.offset(Offset { distance: Length::mm(d), side: s }) {
            let poles: usize = pieces.iter().map(|p| match p {
                Curve::Spline(b) => b.poles().len(),
                Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => 2,
            }).sum();
            prop_assert!(poles <= POLES_PER_NODE * nodes, "{poles} poles for {nodes} nodes");
        }
    }

    #[test]
    fn every_piece_of_a_closed_chain_offset_stands_the_distance_from_its_own_edge(
        r in region(), d in size(), s in side(),
    ) {
        let source: Vec<Curve> = r.contour.edges().iter().map(|e| e.curve.clone()).collect();
        let by = Offset { distance: Length::mm(d), side: s };
        let line = |k: usize| matches!(source.get(k % source.len()), Some(Curve::Line(_)));
        let smooth = !(0..source.len()).any(|k| line(k) && line(k + 1));
        if let Ok(loops) = r.contour.offset(by) {
            let size = r.contour.length().max(d).max(1.0);
            for edge in loops.iter().flat_map(Contour::edges) {
                let own = &source[usize::try_from(edge.tag).unwrap_or(0)];
                for t in places(&edge.curve, LOOKS) {
                    let q = edge.curve.at(t);
                    match (own, &edge.curve) {
                        // A line runs the distance off the whole line of its edge, run on to a sharp corner or not.
                        (Curve::Line(line), Curve::Line(_)) => {
                            let run = line.to - line.from;
                            let way = run.unit().map_or(qymcad_math::Vec2::ZERO, qymcad_math::Unit2::get);
                            let off = way.cross(q - line.from).abs();
                            prop_assert!((off - d).abs() <= slack(size), "{q:?} stands {off} off its line");
                        }
                        // An arc runs the distance off the circle of its edge.
                        (Curve::Round(arc), Curve::Round(_)) => {
                            let off = (q.distance(arc.centre) - arc.radius).abs();
                            prop_assert!((off - d).abs() <= slack(size), "{q:?} stands {off} off its circle");
                        }
                        (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => {}
                    }
                    // Where the chain turns smoothly (a disc, a slot) nothing is run on to a sharp corner, and the
                    // offset bounds what the chain does: nothing of the chain stands nearer than the distance.
                    if smooth {
                        let near = distance_to(&source, q);
                        let tag = edge.tag;
                        prop_assert!(near >= d - slack(size), "{q:?} of edge {tag} stands {near} from the chain");
                    }
                }
            }
            for l in &loops {
                prop_assert!(l.signed_area().is_finite());
            }
        }
    }
}

/// Whether an arc runs counter-clockwise (its left is its inside).
fn arc_runs_left(arc: &qymcad_curve2::Arc2) -> bool {
    match arc.sweep {
        qymcad_curve2::Sweep::Whole => true,
        qymcad_curve2::Sweep::Part(a) => a.to_radians() > 0.0,
    }
}
