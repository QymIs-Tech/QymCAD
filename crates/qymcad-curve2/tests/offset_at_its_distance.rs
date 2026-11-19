//! An offset stands at its distance and stays light: every kind a sketch lays offset 0.4 one way and 0.2 the other is
//! one curve, exact for a line and an arc, within `tol::OFFSET` (0.01 mm) for an ellipse and a spline, on the side
//! asked; an offset past the bend of a spline has its loop cut away and its pieces meet end to end; a closed blob of
//! seven nodes and a closed spline of 39 nodes some 650 mm across are offset in a few poles a node, well under a
//! second; a spline turning back on itself is offset in well under a second; the offset of a chain of a line and a
//! spline going on from it is one chain whichever way the spline turns, and after a node of it is moved; a square of
//! 10 offset 2 inwards is 6 by 6, outwards larger than itself; a bulge of a quarter turn lies on its circle.

use core::f64::consts::FRAC_1_SQRT_2;
use std::time::{Duration, Instant};

use qymcad_curve2::{Bulge, Closure, Contour, Curve, Offset, OffsetSide, Segment2, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{left, points, share_of, spline};
#[path = "common/kinds.rs"]
mod kinds;
use kinds::{kind_of, kinds};

/// The poles of an offset piece: a spline's own, two for a line or an arc.
fn poles(curve: &Curve) -> usize {
    match curve {
        Curve::Spline(b) => b.poles().len(),
        Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => 2,
    }
}

#[test]
fn every_kind_offset_stands_at_its_distance() {
    let mut failures = Vec::new();
    for k in kinds() {
        // less than the least radius of curvature of any kind inwards: the tips of the flat closed spline bend at
        // 0.25 mm, and an offset past that folds into a loop, cut away into pieces
        for d in [0.4, -0.2] {
            let label = format!("{} offset {d}", k.name);
            let offsets = match k.curve.offset(left(d)) {
                Ok(pieces) => pieces,
                Err(refusal) => {
                    failures.push(format!("{label}: refused {refusal:?}"));
                    continue;
                }
            };
            let [off] = offsets.as_slice() else {
                failures.push(format!("{label}: {} offsets, not one", offsets.len()));
                continue;
            };
            let exact = matches!(k.curve, Curve::Line(_) | Curve::Round(_));
            let want_kind = if exact { kind_of(&k.curve) } else { "spline" };
            if kind_of(off) != want_kind || off.is_closed() != k.curve.is_closed() {
                failures.push(format!("{label}: {off:?} came out"));
            }
            let slack = if exact { 1e-9 } else { tol::OFFSET.mm };
            let worst = kit::even_points(off, 300)
                .into_iter()
                .map(|q| (k.curve.nearest(q).point.distance(q) - d.abs()).abs())
                .fold(0.0, f64::max);
            let t = share_of(&k.curve, 0.5);
            let q = k.curve.at(t);
            let normal = k.curve.tangent(t).expect("a tangent").left().get();
            let side = (off.nearest(q).point - q).dot(normal);
            if worst > slack || side * d <= 0.0 {
                failures.push(format!("{label}: a point stands {worst:e} off, or it lies on the other side ({side})"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn an_offset_past_the_bend_of_a_spline_has_its_loop_cut_away() {
    // the S of the matrix: its bends are tighter than 3 mm, where an offset of 3 folds into a loop
    let s_curve = spline(points(&[[-8.0, 0.0], [-3.0, 4.0], [3.0, -4.0], [8.0, 1.0]]), Closure::Open);
    for d in [3.0, -3.0] {
        let pieces = s_curve.offset(left(d)).expect("an offset");
        assert!(pieces.len() >= 2, "offset {d}: the loop was not cut - {} piece", pieces.len());
        for w in pieces.windows(2) {
            let gap = w[0].ends().expect("ends").end.distance(w[1].ends().expect("ends").start);
            assert!(gap < 1e-9, "offset {d}: the pieces stand {gap:e} apart at their corner");
        }
        let nearest = pieces
            .iter()
            .flat_map(|c| kit::even_points(c, 200))
            .map(|q| s_curve.nearest(q).point.distance(q))
            .fold(f64::MAX, f64::min);
        assert!(nearest > d.abs() - tol::OFFSET.mm, "offset {d}: a point of it stands {nearest:.3} from the curve");
    }
}

/// The worst miss of the distance over `count + 1` places of every piece.
fn worst_miss(source: &Curve, pieces: &[Curve], distance: f64, count: u32) -> f64 {
    pieces
        .iter()
        .flat_map(|c| kit::even_points(c, count))
        .map(|q| (source.nearest(q).point.distance(q) - distance).abs())
        .fold(0.0, f64::max)
}

/// The offset of a closed spline is a spline of few nodes. Reported behaviour: the offset of a closed spline came out
/// a spline of hundreds of nodes - 1038 degrees of freedom - and the program hung.
#[test]
fn the_offset_of_a_closed_spline_is_a_spline_of_few_nodes() {
    let blob =
        points(&[[-22.0, 6.0], [-14.0, 14.0], [-3.0, 7.0], [7.0, 25.0], [21.0, 9.0], [10.0, -9.0], [-17.0, -14.0]]);
    let most = 8 * blob.len();
    let curve = spline(blob, Closure::Closed);
    let mut failures = Vec::new();
    // offset 4: the notch of the blob bends tighter than that, its loop is cut away and what is left is in pieces
    let cut = curve.offset(left(4.0)).expect("an offset");
    let total: usize = cut.iter().map(poles).sum();
    let worst = worst_miss(&curve, &cut, 4.0, 500);
    if total == 0 || total > most || worst > tol::OFFSET.mm {
        failures.push(format!("offset 4, its loop cut away: {total} poles in all, {worst:.4} mm off at worst"));
    }
    for d in [1.5, -1.5] {
        let offsets = curve.offset(left(d)).expect("an offset");
        let [off] = offsets.as_slice() else {
            failures.push(format!("offset {d}: {} pieces, not one", offsets.len()));
            continue;
        };
        let count = poles(off);
        let worst = worst_miss(&curve, &offsets, d.abs(), 2000);
        if count == 0 || count > most || worst > tol::OFFSET.mm || !off.is_closed() {
            failures.push(format!("offset {d}: {count} poles, closed {}, {worst:.4} mm off at worst", off.is_closed()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Reported behaviour: a side of the offset of a spline of 39 nodes picked, the program hung for minutes, and the copy
/// came out a spline of 7 184 nodes, every frame after it slow.
#[test]
fn an_offset_of_a_large_spline_is_laid_light_and_true() {
    let nodes = points(&[
        [-62.0, 202.0],
        [-125.0, 161.0],
        [-159.0, 115.0],
        [-85.0, 98.0],
        [-163.0, 58.0],
        [-256.0, 59.0],
        [-228.0, -7.0],
        [-139.0, 39.0],
        [-136.0, -32.0],
        [-167.0, -95.0],
        [-83.0, -127.0],
        [-66.0, -64.0],
        [-26.0, -117.0],
        [88.0, -88.0],
        [48.0, -52.0],
        [131.0, -41.0],
        [158.0, -85.0],
        [229.0, -24.0],
        [132.0, 18.0],
        [181.0, 55.0],
        [112.0, 147.0],
        [62.0, 105.0],
        [60.0, 164.0],
        [155.0, 186.0],
        [83.0, 231.0],
        [27.0, 182.0],
        [21.0, 238.0],
        [-58.0, 240.0],
        [-174.0, 267.0],
        [-299.0, 247.0],
        [-422.0, 161.0],
        [-378.0, 85.0],
        [-304.0, 161.0],
        [-284.0, 212.0],
        [-197.0, 177.0],
        [-277.0, 112.0],
        [-196.0, 123.0],
        [-169.0, 191.0],
        [-98.0, 215.0],
    ]);
    let large = spline(nodes, Closure::Closed);
    let mut failures = Vec::new();
    for d in [3.0, -3.0] {
        let started = Instant::now();
        let pieces = large.offset(left(d)).expect("an offset");
        let took = started.elapsed();
        let total: usize = pieces.iter().map(poles).sum();
        let worst = worst_miss(&large, &pieces, 3.0, 2000);
        let late = qymcad_math::work::measures_time() && took > Duration::from_secs(1);
        if pieces.is_empty() || total > 1000 || late || worst > tol::OFFSET.mm * 1.1 {
            failures.push(format!(
                "offset by {d}: {} pieces of {total} poles in all, laid in {took:?}, up to {worst:.4} off the distance",
                pieces.len()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Reported behaviour: every corner of a spline from (20, 0) to (10, 10) and back rounded, the frame took 15 s - the
/// fit of the offset cut its spans at the turn again and again.
#[test]
fn an_offset_of_a_spline_turning_back_is_laid_light() {
    let back = spline(points(&[[20.0, 0.0], [10.0, 10.0], [20.0, 0.0]]), Closure::Open);
    let mut failures = Vec::new();
    for d in [3.0, -3.0] {
        let started = Instant::now();
        let pieces = back.offset(left(d));
        let took = started.elapsed();
        if !pieces.as_ref().is_ok_and(|p| !p.is_empty())
            || (qymcad_math::work::measures_time() && took > Duration::from_secs(1))
        {
            failures.push(format!("offset by {d}: {pieces:?}, laid in {took:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A joint of the chain: what it is, and the nodes of the spline going on from the end of the line at (10, 0).
struct Joint {
    name: &'static str,
    spline: [[f64; 2]; 3],
}

const JOINTS: [Joint; 3] = [
    Joint { name: "smooth", spline: [[10.0, 0.0], [20.0, 0.0], [28.0, 6.0]] },
    // turning right: the copies to the left of the chain part
    Joint { name: "turning away from the copy", spline: [[10.0, 0.0], [16.0, -8.0], [20.0, -18.0]] },
    // turning left: the copies to the left of the chain cross
    Joint { name: "turning towards the copy", spline: [[10.0, 0.0], [16.0, 8.0], [20.0, 18.0]] },
];

/// What is wrong with the offset 2 to the left of the line from the origin to (10, 0) and the spline through `nodes`.
fn chain_faults(nodes: &[[f64; 2]]) -> Option<String> {
    let edges = vec![
        TaggedEdge { curve: line!(p!(0.0, 0.0) => p!(10.0, 0.0)), tag: 0_u32 },
        TaggedEdge { curve: spline(points(nodes), Closure::Open), tag: 1 },
    ];
    let chain = Contour::new(edges).expect("a chain");
    let copies = match chain.offset(left(2.0)) {
        Ok(copies) => copies,
        Err(refusal) => return Some(format!("not offset: {refusal:?}")),
    };
    let [copy] = copies.as_slice() else {
        return Some(format!("{} chains, not one: {copies:?}", copies.len()));
    };
    for w in copy.edges().windows(2) {
        let gap = w[0].curve.ends().expect("ends").end.distance(w[1].curve.ends().expect("ends").start);
        if gap > 1e-6 {
            return Some(format!("the copies stand {gap:e} apart at a joint: {copy:?}"));
        }
    }
    None
}

#[test]
fn the_copies_of_a_chain_of_a_line_and_a_spline_meet() {
    let mut failures = Vec::new();
    for Joint { name, spline: nodes } in JOINTS {
        failures.extend(chain_faults(&nodes).map(|why| format!("{name}: {why}")));
        // the last node of the spline moved 2 up: the copies meet still
        let mut moved = nodes;
        moved[2][1] += 2.0;
        failures.extend(chain_faults(&moved).map(|why| format!("{name}, its last node moved up: {why}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The square [0, 10] x [0, 10], counter-clockwise.
fn square() -> Contour<u32> {
    let c = [p!(0.0, 0.0), p!(10.0, 0.0), p!(10.0, 10.0), p!(0.0, 10.0)];
    let edges =
        (0..4_u32).zip(0..4_usize).map(|(tag, k)| TaggedEdge { curve: line!(c[k] => c[(k + 1) % 4]), tag }).collect();
    Contour::new(edges).expect("a square")
}

#[test]
fn offset_square_outward_inward() {
    let out = square().offset(Offset { distance: Length::mm(2.0), side: OffsetSide::Right }).expect("outwards");
    assert!(!out.is_empty() && out[0].signed_area().abs() > 100.0, "the area grew outwards: {out:?}");
    let inside = square().offset(left(2.0)).expect("inwards");
    assert!(!inside.is_empty(), "an inward offset exists");
    let area = inside[0].signed_area().abs();
    assert!((area - 36.0).abs() < 1.0, "the inner square is 6 by 6, 36, not {area}");
}

#[test]
fn bulge_quarter_circle() {
    // from (1, 0) to (0, 1) by a bulge of tan(22.5 deg): an arc of the unit circle about the origin
    let bulge = Angle::degrees(22.5).sin() / Angle::degrees(22.5).cos();
    let vertices = [Bulge { at: p!(1.0, 0.0), bulge }, Bulge { at: p!(0.0, 1.0), bulge: 0.0 }];
    let quarter = Contour::of_bulges(&vertices, Closure::Open).expect("an arc");
    let laid = quarter.points(Length::mm(0.001));
    assert!(laid.len() >= 3, "{laid:?}");
    for q in &laid {
        assert!((q.to_vec().length() - 1.0).abs() < 1e-2, "the point is not on the circle: {q:?}");
    }
    let mid = laid[laid.len() / 2];
    assert!((mid.x - FRAC_1_SQRT_2).abs() < 0.05 && (mid.y - FRAC_1_SQRT_2).abs() < 0.05, "the middle is at {mid:?}");
}
