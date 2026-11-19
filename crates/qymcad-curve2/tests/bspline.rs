//! The contract of the B-spline: malformed knots and poles are refused with their reason, a spline through nodes
//! passes through them and is read back the same, knot insertion and removal, pieces, Bezier pieces and joins
//! leave the curve where it was, and a fit or an approximation stays within its tolerance.

use qymcad_curve2::{
    Approximation, BSpline, Closure, CubicBezier, Curve, EllipseArc2, FitSample, NodeTangents, Span, SplineRefusal,
    SplineThrough, Sweep,
};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};
use qymcad_phrase::{Arg, MessageKey, Said, Tone};

/// The places along a range the contract is checked at, as shares of it.
const LOOKS: u32 = 200;

fn looks(range: Span) -> impl Iterator<Item = f64> {
    (0..=LOOKS).map(move |k| range.from + (range.to - range.from) * f64::from(k) / f64::from(LOOKS))
}

/// Two values compared: the one a check read and the one it should be.
#[derive(Clone, Copy, Debug)]
struct Pair<T> {
    got: T,
    want: T,
}

fn same(pair: Pair<Point2>) -> bool {
    pair.got.distance(pair.want) <= tol::SAME_POINT.mm
}

fn nodes() -> Vec<Point2> {
    vec![
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 3.0, y: 2.0 },
        Point2 { x: 6.0, y: -1.0 },
        Point2 { x: 9.0, y: 1.5 },
        Point2 { x: 12.0, y: 0.0 },
        Point2 { x: 14.0, y: 3.0 },
    ]
}

fn through(closure: Closure) -> BSpline {
    BSpline::through(&SplineThrough { nodes: nodes(), handles: Vec::new(), closure }).expect("a spline")
}

/// True when two splines run over the same points at the same parameters of `range`.
fn same_curve(curves: Pair<&BSpline>, range: Span) -> bool {
    looks(range).all(|t| same(Pair { got: curves.got.at(t), want: curves.want.at(t) }))
}

/// A row of malformed input and the refusal it must give.
struct Malformed {
    name: &'static str,
    knots: Vec<f64>,
    poles: Vec<Point2>,
    closure: Closure,
    refusal: SplineRefusal,
}

fn four_poles() -> Vec<Point2> {
    vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 1.0, y: 1.0 }, Point2 { x: 2.0, y: 1.0 }, Point2 { x: 3.0, y: 0.0 }]
}

fn five_poles() -> Vec<Point2> {
    let mut poles = four_poles();
    poles.push(Point2 { x: 4.0, y: -1.0 });
    poles
}

#[test]
fn malformed_splines_are_refused_with_their_reason() {
    let rows = vec![
        Malformed {
            name: "three poles",
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            poles: four_poles()[..3].to_vec(),
            closure: Closure::Open,
            refusal: SplineRefusal::TooFewPoles { poles: 3 },
        },
        Malformed {
            name: "a knot short",
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            poles: four_poles(),
            closure: Closure::Open,
            refusal: SplineRefusal::KnotCount { knots: 7 },
        },
        Malformed {
            name: "not a number",
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            poles: vec![
                Point2 { x: 0.0, y: 0.0 },
                Point2 { x: f64::NAN, y: 1.0 },
                Point2 { x: 2.0, y: 1.0 },
                Point2 { x: 3.0, y: 0.0 },
            ],
            closure: Closure::Open,
            refusal: SplineRefusal::NotFinite,
        },
        Malformed {
            name: "infinite knot",
            knots: vec![0.0, 0.0, 0.0, 0.0, f64::INFINITY, 1.0, 1.0, 1.0, 1.0],
            poles: five_poles(),
            closure: Closure::Open,
            refusal: SplineRefusal::NotFinite,
        },
        Malformed {
            name: "decreasing",
            knots: vec![0.0, 0.0, 0.0, 0.0, 0.7, 0.5, 1.0, 1.0, 1.0],
            poles: five_poles(),
            closure: Closure::Open,
            refusal: SplineRefusal::Decreasing { at: 5 },
        },
        Malformed {
            name: "open start",
            knots: vec![0.0, 0.0, 0.0, 0.2, 0.5, 1.0, 1.0, 1.0, 1.0],
            poles: five_poles(),
            closure: Closure::Open,
            refusal: SplineRefusal::Unclamped,
        },
        Malformed {
            name: "no range",
            knots: vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
            poles: four_poles(),
            closure: Closure::Open,
            refusal: SplineRefusal::Unclamped,
        },
        Malformed {
            name: "closed with its ends apart",
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            poles: four_poles(),
            closure: Closure::Closed,
            refusal: SplineRefusal::NotClosed,
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        match BSpline::new(row.knots, row.poles, row.closure) {
            Ok(_) => failures.push(format!("{}: accepted", row.name)),
            Err(refusal) if refusal != row.refusal => {
                failures.push(format!("{}: refused as {refusal:?}, not {:?}", row.name, row.refusal));
            }
            Err(_) => {}
        }
    }
    let mut inner = vec![0.0; 4];
    inner.extend([0.5; 4]);
    inner.extend([1.0; 4]);
    let eight: Vec<Point2> = (0..8).map(|k| Point2 { x: f64::from(k), y: 0.0 }).collect();
    match BSpline::new(inner, eight, Closure::Open) {
        Err(SplineRefusal::InnerKnotRepeated { .. }) => {}
        other => failures.push(format!("an inner knot four times: {other:?}")),
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(
        BSpline::through(&SplineThrough { nodes: vec![Point2::ORIGIN], handles: Vec::new(), closure: Closure::Open }),
        Err(SplineRefusal::TooFewNodes { nodes: 1 })
    );
}

#[test]
fn every_refusal_has_its_own_phrase_and_a_tone() {
    let all = [
        SplineRefusal::TooFewPoles { poles: 3 },
        SplineRefusal::KnotCount { knots: 7 },
        SplineRefusal::NotFinite,
        SplineRefusal::Decreasing { at: 5 },
        SplineRefusal::Unclamped,
        SplineRefusal::InnerKnotRepeated { at: 4 },
        SplineRefusal::TooFewNodes { nodes: 1 },
        SplineRefusal::NotClosed,
        SplineRefusal::EmptyPiece,
        SplineRefusal::NoFit,
    ];
    let mut keys = Vec::new();
    for refusal in all {
        let MessageKey::Builtin(key) = refusal.phrase().key else { panic!("{refusal:?} speaks a plugin's words") };
        assert!(key.as_str().starts_with("curve-spline-"), "{refusal:?}: key {}", key.as_str());
        assert!(matches!(refusal.tone(), Tone::Refusal | Tone::Error), "{refusal:?} is not a refusal");
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), all.len(), "two refusals share a phrase");
}

#[test]
fn a_spline_through_nodes_passes_through_every_node() {
    for closure in [Closure::Open, Closure::Closed] {
        let b = through(closure);
        assert_eq!(b.closure(), closure);
        let read = b.hermite();
        assert_eq!(read.nodes.len(), nodes().len(), "{closure:?}: a node was lost");
        for (given, found) in nodes().iter().zip(&read.nodes) {
            assert!(same(Pair { got: *given, want: *found }), "{closure:?}: node {given:?} read back at {found:?}");
        }
        let range = b.range();
        assert!(same(Pair { got: b.at(range.from), want: nodes()[0] }));
    }
}

#[test]
fn closure_is_kept_as_made_not_read_off_the_poles() {
    let mut meeting = nodes();
    meeting.push(meeting[0]);
    let open = BSpline::through(&SplineThrough { nodes: meeting, handles: Vec::new(), closure: Closure::Open })
        .expect("an open spline whose ends meet");
    assert_eq!(open.closure(), Closure::Open, "an open spline whose ends meet became closed");
    let closed = through(Closure::Closed);
    let range = closed.range();
    let width = range.to - range.from;
    let span = Span { from: range.from + 0.2 * width, to: range.from + 0.6 * width };
    assert_eq!(closed.piece(span).expect("a piece").closure(), Closure::Open, "a piece of a loop is open");
    assert_eq!(closed.reversed().closure(), Closure::Closed, "a loop run backwards is still a loop");
    let joined = closed
        .piece(Span { from: range.from, to: span.to })
        .expect("first")
        .joined(&closed.piece(Span { from: span.to, to: range.to }).expect("second"));
    assert_eq!(joined.closure(), Closure::Open, "a join is open unless said closed");
    assert_eq!(joined.closed(Closure::Closed).expect("the loop again").closure(), Closure::Closed);
    let quarter = BSpline::bezier(CubicBezier {
        start: Point2 { x: 0.0, y: 0.0 },
        start_pull: Point2 { x: 1.0, y: 1.0 },
        end_pull: Point2 { x: 2.0, y: 1.0 },
        end: Point2 { x: 3.0, y: 0.0 },
    });
    assert_eq!(quarter.closed(Closure::Closed), Err(SplineRefusal::NotClosed));
}

#[test]
fn a_spline_read_back_as_nodes_is_the_same_spline() {
    for closure in [Closure::Open, Closure::Closed] {
        let b = through(closure);
        let again = BSpline::through(&b.hermite()).expect("the spline again");
        assert!(
            same_curve(Pair { got: &b, want: &again }, b.range()),
            "{closure:?}: read back and drawn again it moved"
        );
    }
}

#[test]
fn a_held_handle_holds_its_node() {
    let held = NodeTangents { arrive: Vec2 { x: 0.0, y: 4.0 }, leave: Vec2 { x: 0.0, y: 4.0 } };
    let mut handles = vec![None; nodes().len()];
    handles[2] = Some(held);
    let b = BSpline::through(&SplineThrough { nodes: nodes(), handles, closure: Closure::Open }).expect("a spline");
    let read = b.hermite();
    let found = read.handles[2].expect("every node is read back held");
    assert!((found.arrive - held.arrive).length() <= tol::SAME_POINT.mm, "arrive {:?}", found.arrive);
    assert!((found.leave - held.leave).length() <= tol::SAME_POINT.mm, "leave {:?}", found.leave);
    let free = through(Closure::Open).hermite().handles[2].expect("held");
    assert!((free.leave - held.leave).length() > tol::WELD.mm, "the handle changed nothing");
}

#[test]
fn inserting_and_removing_a_knot_leaves_the_curve_unchanged() {
    let b = through(Closure::Open);
    let range = b.range();
    let u = range.from + 0.37 * (range.to - range.from);
    for times in 1..=3 {
        let more = b.inserted(u, times);
        assert_eq!(more.poles().len(), b.poles().len() + times, "{times} insertions");
        assert!(same_curve(Pair { got: &b, want: &more }, range), "{times} insertions moved the curve");
        let back = more.without_knot(u);
        assert_eq!(back.poles().len(), b.poles().len(), "the inserted knot did not all go");
        assert!(same_curve(Pair { got: &b, want: &back }, range), "removing the knot moved the curve");
    }
    let full = b.inserted(u, 7);
    assert_eq!(full.poles().len(), b.poles().len() + 3, "a knot stands three times at the most");
    let node_knot = b.inner_knots()[1];
    let kept = b.without_knot(node_knot);
    assert_eq!(kept.poles().len(), b.poles().len(), "a node knot where the curvature turns was taken away");
}

#[test]
fn a_piece_runs_over_the_same_points_and_a_join_rebuilds_the_whole() {
    for closure in [Closure::Open, Closure::Closed] {
        let b = through(closure);
        let range = b.range();
        let at = |share: f64| range.from + share * (range.to - range.from);
        let span = Span { from: at(0.15), to: at(0.8) };
        let piece = b.piece(span).expect("a piece");
        assert_eq!(piece.range(), span);
        assert!(same_curve(Pair { got: &b, want: &piece }, span), "{closure:?}: the piece moved");
        assert!(
            same(Pair { got: piece.at(span.from), want: b.at(span.from) })
                && same(Pair { got: piece.at(span.to), want: b.at(span.to) })
        );
        let back = b.piece(Span { from: span.to, to: span.from }).expect("a piece run backwards");
        assert!(
            same_curve(Pair { got: &back, want: &piece.reversed() }, span),
            "{closure:?}: backwards is not the piece reversed"
        );
        let middle = at(0.5);
        let joined = b
            .piece(Span { from: span.from, to: middle })
            .expect("first half")
            .joined(&b.piece(Span { from: middle, to: span.to }).expect("second half"));
        assert!(same_curve(Pair { got: &joined, want: &piece }, span), "{closure:?}: the join moved the curve");
        assert_eq!(joined.poles().len(), piece.poles().len(), "{closure:?}: the joint knot stayed");
        assert_eq!(b.piece(Span { from: middle, to: middle }), Err(SplineRefusal::EmptyPiece));
        assert_eq!(b.piece(Span { from: range.to + 1.0, to: range.to + 2.0 }), Err(SplineRefusal::EmptyPiece));
    }
}

#[test]
fn bezier_pieces_rebuild_the_curve() {
    let b = through(Closure::Open);
    let range = b.range();
    let mut grid = vec![range.from];
    grid.extend(b.inner_knots());
    grid.push(range.to);
    let pieces: Vec<CubicBezier> = b.beziers();
    assert_eq!(pieces.len(), b.spans());
    for (piece, run) in pieces.iter().zip(grid.windows(2)) {
        let one = BSpline::bezier(*piece);
        for k in 0..=10 {
            let s = f64::from(k) / 10.0;
            let t = run[0] + s * (run[1] - run[0]);
            assert!(same(Pair { got: one.at(s), want: b.at(t) }), "a Bezier piece strays at {t}");
        }
    }
}

#[test]
fn reversed_and_mapped_splines_keep_their_points() {
    let b = through(Closure::Open);
    let range = b.range();
    let back = b.reversed();
    assert_eq!(back.range(), range);
    for t in looks(range) {
        assert!(same(Pair { got: back.at(range.from + range.to - t), want: b.at(t) }));
    }
    let map = qymcad_curve2::Map2::turn(Point2 { x: 1.0, y: 1.0 }, Angle::degrees(50.0));
    let moved = b.mapped(map);
    for t in looks(range) {
        assert!(same(Pair { got: moved.at(t), want: map.point(b.at(t)) }));
    }
}

#[test]
fn a_fit_to_samples_of_a_spline_finds_that_spline() {
    let inner = [0.25, 0.5, 0.75];
    let mut knots = vec![0.0; 4];
    knots.extend(inner);
    knots.extend([1.0; 4]);
    let poles = vec![
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 1.0, y: 3.0 },
        Point2 { x: 4.0, y: 4.0 },
        Point2 { x: 6.0, y: -2.0 },
        Point2 { x: 8.0, y: 1.0 },
        Point2 { x: 9.0, y: 0.0 },
        Point2 { x: 11.0, y: 2.0 },
    ];
    let known = BSpline::new(knots, poles, Closure::Open).expect("a spline");
    let samples: Vec<FitSample> = looks(known.range()).map(|t| FitSample { t, at: known.at(t) }).collect();
    let fitted = BSpline::fit(&samples, &inner, Closure::Open).expect("a fit");
    assert!(
        same_curve(Pair { got: &known, want: &fitted }, known.range()),
        "the fit missed the curve its samples came from"
    );
}

#[test]
fn approximate_holds_its_tolerance_on_open_and_closed_curves() {
    let oval = EllipseArc2 {
        centre: Point2 { x: 2.0, y: -1.0 },
        major: Vec2 { x: 8.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 2.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    };
    let arc = EllipseArc2 { sweep: Sweep::Part(Angle::degrees(250.0)), start: Angle::degrees(20.0), ..oval };
    for (closure, shape) in [(Closure::Closed, Curve::Oval(oval)), (Closure::Open, Curve::Oval(arc))] {
        let at = |t: f64| shape.at(t);
        let off = |p: Point2, _t: f64| shape.nearest(p).point.distance(p);
        let curve = Approximation { at: &at, bends: &[], closure, off: &off, tolerance: tol::OFFSET, through: None };
        let fitted = BSpline::approximate(&curve).expect("an approximation");
        assert_eq!(fitted.closure(), closure);
        let worst = looks(fitted.range()).map(|t| off(fitted.at(t), t)).fold(0.0, f64::max);
        assert!(worst <= tol::OFFSET.mm, "{closure:?}: the approximation strays {worst} mm");
        if let Some(ends) = shape.ends() {
            let range = fitted.range();
            assert!(
                same(Pair { got: fitted.at(range.from), want: ends.start })
                    && same(Pair { got: fitted.at(range.to), want: ends.end })
            );
        }
    }
}

#[test]
fn the_knot_a_spline_refusal_names_is_said_counted_from_one_and_its_developer_form_is_not_the_key() {
    for at in [0_usize, 1, 9, usize::MAX] {
        for refusal in [SplineRefusal::Decreasing { at }, SplineRefusal::InnerKnotRepeated { at }] {
            let phrase = refusal.phrase();
            let said = phrase.args.iter().find(|a| a.name == "at").map(|a| a.value.clone());
            let want = i64::try_from(at.saturating_add(1)).unwrap_or(i64::MAX);
            assert_eq!(said, Some(Arg::Count(want)), "{refusal:?} names another knot");
            let MessageKey::Builtin(key) = phrase.key else { panic!("{refusal:?} speaks a plugin's words") };
            assert_ne!(refusal.to_string(), key.as_str(), "the developer form of {refusal:?} is its bare key");
        }
    }
}

/// What a spline remembers of how it is laid is no part of it: laid again, through a clone, and as a fresh spline of
/// the same knots and poles, it lays the same points and has the same length to the bit, and a spline remembering
/// its points equals one that remembers nothing.
#[test]
fn a_spline_laid_again_lays_the_same_points_as_a_fresh_one() {
    let spline = through(Closure::Open);
    let curve = Curve::Spline(spline.clone());
    let sag = tol::SAG_MIN;
    let first = (curve.polyline(sag), curve.length());
    let clone = curve.clone();
    let again = (clone.polyline(sag), clone.length());
    let fresh = Curve::Spline(
        BSpline::new(spline.knots().to_vec(), spline.poles().to_vec(), spline.closure()).expect("the same spline"),
    );
    assert_eq!(curve, fresh, "a spline remembering its points equals one remembering nothing");
    let anew = (fresh.polyline(sag), fresh.length());
    assert_eq!(first.0, again.0);
    assert_eq!(first.0, anew.0);
    assert_eq!(first.1.to_bits(), again.1.to_bits());
    assert_eq!(first.1.to_bits(), anew.1.to_bits());
    let coarse = curve.polyline(Length::mm(tol::SAG_MIN.mm * 10.0));
    assert_eq!(coarse, fresh.polyline(Length::mm(tol::SAG_MIN.mm * 10.0)), "a sag of its own is laid of its own");
    assert!(coarse.len() < first.0.len());
}

#[test]
fn a_spline_put_over_another_run_keeps_its_points_at_the_same_shares() {
    for closure in [Closure::Open, Closure::Closed] {
        let b = through(closure);
        let piece = b.piece(Span { from: 0.2, to: 0.7 }).expect("a piece");
        let run = Span { from: 3.0, to: 5.5 };
        let over = piece.over(run).expect("the piece over another run");
        assert_eq!(over.range(), run, "{closure:?}: the ends of the run");
        assert_eq!(over.closure(), piece.closure());
        let shares = looks(Span { from: 0.0, to: 1.0 });
        let moved = shares.map(|s| over.at(run.from + s * 2.5).distance(piece.at(0.2 + s * 0.5))).fold(0.0, f64::max);
        assert!(moved <= 1e-12, "{closure:?}: put over another run it moved {moved:.2e}");
        assert_eq!(piece.over(Span { from: 1.0, to: 1.0 }), Err(SplineRefusal::Unclamped));
        assert_eq!(piece.over(Span { from: 0.0, to: f64::NAN }), Err(SplineRefusal::NotFinite));
    }
}

#[test]
fn the_tangents_a_spline_is_laid_by_are_its_tangents_at_its_nodes() {
    let held = NodeTangents { arrive: Vec2 { x: 0.0, y: 4.0 }, leave: Vec2 { x: 1.0, y: 4.0 } };
    for closure in [Closure::Open, Closure::Closed] {
        let mut handles = vec![None; nodes().len()];
        handles[2] = Some(held);
        let spec = SplineThrough { nodes: nodes(), handles, closure };
        let tangents = BSpline::tangents_through(&spec).expect("the tangents");
        let read = BSpline::through(&spec).expect("a spline").hermite();
        assert_eq!(tangents.len(), nodes().len(), "{closure:?}: a tangent a node");
        assert_eq!(tangents[2], held, "{closure:?}: the held node keeps its handle");
        for (k, (laid, read)) in tangents.iter().zip(&read.handles).enumerate() {
            let read = read.expect("every node is read back held");
            let off = (laid.leave - read.leave).length().max((laid.arrive - read.arrive).length());
            assert!(off <= 1e-9, "{closure:?}: node {k} laid by {laid:?}, read back {read:?}");
        }
    }
    let one = SplineThrough { nodes: vec![Point2 { x: 0.0, y: 0.0 }], handles: Vec::new(), closure: Closure::Open };
    assert_eq!(BSpline::tangents_through(&one), Err(SplineRefusal::TooFewNodes { nodes: 1 }));
}

/// A CUBIC WHOSE ENDS ARE FREE, CLAMPED OVER ITS RANGE (`BSpline::clamped_over`), is the same curve: a uniform net of
/// six poles over the knots 0 to 9 runs from 3 to 6, and the clamped spline stands within 1e-9 of it at every tenth
/// of that range (the free curve read by the basis functions of `qymcad_math::basis`). A net with a knot missing is
/// refused.
#[test]
fn a_free_cubic_clamped_over_its_range_is_the_same_curve() {
    let knots: Vec<f64> = (0..10).map(f64::from).collect();
    let poles = vec![
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 10.0, y: 15.0 },
        Point2 { x: 25.0, y: -5.0 },
        Point2 { x: 40.0, y: 20.0 },
        Point2 { x: 55.0, y: 0.0 },
        Point2 { x: 70.0, y: 12.0 },
    ];
    let range = Span { from: 3.0, to: 6.0 };
    let clamped = BSpline::clamped_over(knots.clone(), poles.clone(), range).expect("the free cubic clamps");
    let free_at = |t: f64| {
        let span = (3..6).rev().find(|s| knots[*s] <= t).unwrap_or(3);
        let weights = qymcad_math::basis::functions(&knots, qymcad_math::basis::SpanAt { span, t }, 3);
        weights.iter().enumerate().fold(Vec2::ZERO, |sum, (j, w)| sum + poles[span - 3 + j].to_vec() * *w)
    };
    let curve = Curve::Spline(clamped);
    let mut faults = Vec::new();
    for k in 0..=10 {
        let t = 3.0 + 0.3 * f64::from(k);
        let (got, want) = (curve.at(t), Point2::ORIGIN + free_at(t));
        if got.distance(want) > 1e-9 {
            faults.push(format!("at {t}: {got:?}, the free curve {want:?}"));
        }
    }
    if BSpline::clamped_over(knots[1..].to_vec(), poles, range).is_ok() {
        faults.push("a net with a knot missing was clamped".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
