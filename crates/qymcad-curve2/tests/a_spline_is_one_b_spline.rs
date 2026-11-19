//! A spline of a sketch is one cubic B-spline, smooth to its curvature (C2) through its nodes: an open spline of six
//! nodes, a closed one of five, and each with the handle of a node turned. One knot stands at a plain node and two at a
//! node a handle holds; a knot inserted twice leaves the curve where it was; a piece runs where the curve runs; the
//! curve fitted to its own places on its own knots is the curve again; the curvature runs on across every plain node,
//! changes at a held one alone, and is zero at the free ends of an open spline; a piece of a loop from its very end
//! round its start stands; a handle pulled up bows a flat spline and let go leaves it flat again.

use qymcad_curve2::{BSpline, Closure, Curve, FitSample, NodeTangents, Span, SplineThrough};
use qymcad_math::{Length, Point2, Vec2};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{along, points};

/// The sag the released program laid every curve of a sketch within.
const SAG: f64 = 0.005;

/// A spline to lay: its name, its nodes, whether it closes, the node whose handle is turned and by what.
struct Case {
    name: &'static str,
    nodes: Vec<Point2>,
    closure: Closure,
    turned: Option<Held>,
}

/// A node held by a handle: its place among the nodes and the tangent it is held by, arriving and leaving alike.
#[derive(Clone, Copy)]
struct Held {
    node: usize,
    tangent: Vec2,
}

fn open_six() -> Vec<Point2> {
    points(&[[0.0, 0.0], [10.0, 6.0], [22.0, -3.0], [31.0, 8.0], [40.0, 2.0], [52.0, 10.0]])
}

fn closed_five() -> Vec<Point2> {
    points(&[[0.0, 0.0], [14.0, -4.0], [24.0, 6.0], [12.0, 17.0], [-3.0, 10.0]])
}

fn cases() -> Vec<Case> {
    vec![
        Case { name: "an open spline of six nodes", nodes: open_six(), closure: Closure::Open, turned: None },
        Case { name: "a closed spline of five nodes", nodes: closed_five(), closure: Closure::Closed, turned: None },
        Case {
            name: "an open spline with the handle of a node turned",
            nodes: open_six()[..5].to_vec(),
            closure: Closure::Open,
            turned: Some(Held { node: 2, tangent: Vec2 { x: 12.0, y: 9.0 } }),
        },
        Case {
            name: "a closed spline with the handle of a node turned",
            nodes: closed_five(),
            closure: Closure::Closed,
            turned: Some(Held { node: 2, tangent: Vec2 { x: -6.0, y: 16.0 } }),
        },
    ]
}

fn spline_of(case: &Case) -> BSpline {
    let mut handles = vec![None; case.nodes.len()];
    if let Some(held) = case.turned {
        handles[held.node] = Some(NodeTangents { arrive: held.tangent, leave: held.tangent });
    }
    BSpline::through(&SplineThrough { nodes: case.nodes.clone(), handles, closure: case.closure }).expect("a spline")
}

/// Two splines compared: the one a check made and the one it should run on.
#[derive(Clone, Copy)]
struct Compared<'a> {
    got: &'a BSpline,
    want: &'a BSpline,
}

/// The farthest the two stand apart over 2 000 places of `run`, both read at the same parameter.
fn apart(pair: Compared<'_>, run: Span) -> f64 {
    (0..=2000_u32)
        .map(|k| along(run, f64::from(k) / 2000.0))
        .map(|t| pair.got.at(t).distance(pair.want.at(t)))
        .fold(0.0, f64::max)
}

#[test]
fn a_spline_is_one_b_spline() {
    let mut failures = Vec::new();
    for case in cases() {
        let b = spline_of(&case);
        let name = case.name;
        let range = b.range();
        // one knot a node inside the curve, two at a node a handle holds
        let inner = match case.closure {
            Closure::Closed => case.nodes.len() - 1,
            Closure::Open => case.nodes.len() - 2,
        };
        let want = inner + usize::from(case.turned.is_some());
        let have = b.knots().len() - 8;
        if have != want {
            failures.push(format!("{name}: {have} inner knots, not {want}: {:?}", b.knots()));
        }
        for (k, node) in case.nodes.iter().enumerate() {
            let off = Curve::Spline(b.clone()).nearest(*node).point.distance(*node);
            if off > 1e-9 {
                failures.push(format!("{name}: node {k} stands {off:e} off the curve"));
            }
        }
        let inserted = b.inserted(along(range, 0.37), 2);
        let moved = apart(Compared { got: &inserted, want: &b }, range);
        if moved > 1e-9 {
            failures.push(format!("{name}: a knot inserted twice moved the curve by {moved:e}"));
        }
        let run = Span { from: along(range, 0.21), to: along(range, 0.83) };
        match b.piece(run) {
            Ok(piece) => {
                let off = apart(Compared { got: &piece, want: &b }, run);
                if off > 1e-9 {
                    failures.push(format!("{name}: the piece over {run:?} stands {off:e} off the curve"));
                }
            }
            Err(refusal) => failures.push(format!("{name}: no piece over {run:?}: {refusal:?}")),
        }
        if case.turned.is_none() {
            failures.extend(fit_to_its_own_places(&b).err().map(|why| format!("{name}: {why}")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The curve fitted to eight places a span of itself, on its own knots, over the run 0 to 1 the fit takes.
fn fit_to_its_own_places(b: &BSpline) -> Result<(), String> {
    let unit = b.over(Span { from: 0.0, to: 1.0 }).map_err(|r| format!("not laid over 0 to 1: {r:?}"))?;
    let inner = unit.inner_knots();
    let mut grid = vec![0.0];
    grid.extend(inner.iter().copied());
    grid.push(1.0);
    let mut samples: Vec<FitSample> = grid
        .windows(2)
        .flat_map(|w| (0..8_u32).map(move |j| w[0] + (w[1] - w[0]) * f64::from(j) / 8.0))
        .map(|t| FitSample { t, at: unit.at(t) })
        .collect();
    if unit.closure() == Closure::Open {
        samples.push(FitSample { t: 1.0, at: unit.at(1.0) });
    }
    let fit = BSpline::fit(&samples, &inner, unit.closure()).map_err(|r| format!("no fit to its own places: {r:?}"))?;
    let off = apart(Compared { got: &fit, want: &unit }, unit.range());
    if off > 1e-7 {
        return Err(format!("fitted to its own places it stands {off:e} off itself"));
    }
    Ok(())
}

/// Where a curvature is read: a little way `step` (signed) to one side of the parameter `t`.
#[derive(Clone, Copy)]
struct Reading {
    t: f64,
    step: f64,
}

/// The signed curvature of `b` where `at` says: the turn of its way per length.
fn bend(b: &BSpline, at: Reading) -> f64 {
    let d = b.derivatives(at.t + at.step);
    d.velocity.cross(d.acceleration) / d.velocity.length().powi(3)
}

#[test]
fn a_spline_bends_smoothly_through_its_nodes() {
    let mut failures = Vec::new();
    for case in cases().into_iter().filter(|c| c.closure == Closure::Closed || c.turned.is_none()) {
        let b = spline_of(&case);
        let name = case.name;
        let range = b.range();
        let h = 1e-6 * (range.to - range.from);
        for (i, t) in b.inner_knots().iter().enumerate() {
            let node = i + 1;
            let jump = (bend(&b, Reading { t: *t, step: h }) - bend(&b, Reading { t: *t, step: -h })).abs();
            let held = case.turned.is_some_and(|held| held.node == node);
            if !held && jump > 1e-4 {
                failures.push(format!("{name}: the curvature jumps by {jump:.5} at node {node}"));
            }
        }
        if case.closure == Closure::Open {
            // the start read after it, the end before it
            for at in [Reading { t: range.from, step: h }, Reading { t: range.to, step: -h }] {
                let k = bend(&b, at).abs();
                if k > 1e-4 {
                    failures.push(format!("{name}: its curvature is {k:.5} at its free end {}", at.t));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_piece_of_a_loop_from_its_end_round_its_start_stands() {
    let b = spline_of(&cases().remove(1));
    let curve = Curve::Spline(b.clone());
    let range = b.range();
    let piece = curve.piece(Span { from: range.to, to: along(range, 0.25) });
    let quarter = curve.piece(Span { from: range.from, to: along(range, 0.25) });
    let ends = piece.ends().expect("a piece of a loop has ends");
    assert!(ends.start.distance(b.at(range.from)) < 1e-6, "the piece starts at {:?}", ends.start);
    assert!(ends.end.distance(b.at(along(range, 0.25))) < 1e-6, "the piece ends at {:?}", ends.end);
    let long = piece.length();
    let want = quarter.length();
    assert!((long - want).abs() < 1e-6, "the piece is {long} long, the quarter after the start {want}");
    let piece_range = piece.range();
    let off = (0..=200_u32)
        .map(|k| piece.at(along(piece_range, f64::from(k) / 200.0)))
        .map(|q| quarter.nearest(q).point.distance(q))
        .fold(0.0, f64::max);
    assert!(off < 1e-6, "the piece from the end round to a quarter stands {off:e} off the quarter after the start");
}

#[test]
fn spline_makes_smooth_contour() {
    let curve = Curve::Spline(
        BSpline::through(&SplineThrough {
            nodes: points(&[[0.0, 0.0], [10.0, 10.0], [20.0, 0.0], [30.0, 10.0]]),
            handles: Vec::new(),
            closure: Closure::Open,
        })
        .expect("a spline"),
    );
    let laid = curve.polyline(Length::mm(SAG));
    assert!(laid.len() > 10, "the curve is laid smoothly: {} points", laid.len());
}

#[test]
fn spline_tangent_handle_changes_shape() {
    let nodes = points(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]);
    let laid = |handles: Vec<Option<NodeTangents>>| {
        let spec = SplineThrough { nodes: nodes.clone(), handles, closure: Closure::Open };
        Curve::Spline(BSpline::through(&spec).expect("a spline")).polyline(Length::mm(SAG))
    };
    let flat = laid(vec![None; 3]);
    let h0 = flat.iter().map(|q| q.y.abs()).fold(0.0, f64::max);
    assert!(h0 < 0.5, "the spline starts flat, max |y| = {h0}");
    let up = NodeTangents { arrive: Vec2 { x: 0.0, y: 15.0 }, leave: Vec2 { x: 0.0, y: 15.0 } };
    let bowed = laid(vec![None, Some(up), None]);
    let h1 = bowed.iter().map(|q| q.y).fold(f64::MIN, f64::max);
    assert!(h1 > 1.0, "the handle pulled up bows the spline upwards, max y = {h1}");
    let again = laid(vec![None; 3]);
    let h2 = again.iter().map(|q| q.y.abs()).fold(0.0, f64::max);
    assert!(h2 < 0.5, "the handle let go leaves it flat again, max |y| = {h2}");
}
