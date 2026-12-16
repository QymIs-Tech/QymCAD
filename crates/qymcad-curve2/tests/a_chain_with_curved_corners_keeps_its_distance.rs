//! THE OFFSET OF AN OUTLINE WITH CURVED CORNERS, over generated blocks whose corners are splines or arcs of ellipses
//! met at any angle by the straight sides: whatever the distance and the side, the answer is one closed loop of few
//! edges, every point of it the distance from the outline.

use proptest::prelude::*;
use qymcad_curve2::{
    Closure, Contour, Curve, EllipseArc2, LineJoints, Offset, OffsetSide, Segment2, Sweep, TaggedEdge,
};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// What a corner of the block is.
#[derive(Clone, Copy, Debug)]
enum Corner {
    /// The two sides meet in a point.
    Sharp,
    /// A quarter of an ellipse of these half-axes, tangent to both sides.
    Oval { along: f64, up: f64 },
    /// A spline from one side to the other through a place these shares of the way from the chord to the corner and
    /// along the chord.
    Spline { along: f64, up: f64, out: f64, share: f64 },
}

/// What is offset: the corners of a block of 24 x 36, the signed distance outwards, and the joints of its lines.
#[derive(Clone, Copy, Debug)]
struct Case {
    corners: [Corner; 4],
    outwards: f64,
    joints: LineJoints,
}

/// A corner of any kind, up to 5 mm along either side.
fn corner() -> impl Strategy<Value = Corner> {
    prop_oneof![
        Just(Corner::Sharp),
        (0.5..5.0f64, 0.5..5.0f64).prop_map(|(along, up)| Corner::Oval { along, up }),
        (0.5..5.0f64, 0.5..5.0f64, 0.1..0.9f64, 0.3..0.7f64).prop_map(|(along, up, out, share)| Corner::Spline {
            along,
            up,
            out,
            share
        }),
    ]
}

/// The curves of a corner at `at`, the outline running `into` it and leaving it along `out_of`.
struct Turn {
    at: Point2,
    into: Vec2,
    out_of: Vec2,
}

/// The curve of `corner` at `turn`; none for a sharp one.
fn curve_of(corner: Corner, turn: &Turn) -> Option<Curve> {
    let Turn { at, into, out_of } = *turn;
    match corner {
        Corner::Sharp => None,
        Corner::Oval { along, up } => Some(Curve::Oval(EllipseArc2 {
            centre: at - into * along + out_of * up,
            major: out_of * -up,
            minor: into * along,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(90.0)),
        })),
        Corner::Spline { along, up, out, share } => {
            let (from, to) = (at - into * along, at + out_of * up);
            let chord = from.lerp(to, share);
            Some(kit::spline(vec![from, chord.lerp(at, out), to], Closure::Open))
        }
    }
}

/// The block of 24 x 36 with `corners`, counter-clockwise from the lower left one, the sides tagged by their places.
fn block(corners: [Corner; 4]) -> Contour<u32> {
    let places = [p!(0.0, 0.0), p!(24.0, 0.0), p!(24.0, 36.0), p!(0.0, 36.0)];
    let ways = [Vec2 { x: 1.0, y: 0.0 }, Vec2 { x: 0.0, y: 1.0 }, Vec2 { x: -1.0, y: 0.0 }, Vec2 { x: 0.0, y: -1.0 }];
    let turns: Vec<Option<Curve>> = (0..4)
        .map(|k| curve_of(corners[k], &Turn { at: places[k], into: ways[(k + 3) % 4], out_of: ways[k] }))
        .collect();
    let ends = |k: usize| turns[k].as_ref().and_then(Curve::ends);
    let mut edges = Vec::new();
    for k in 0..4 {
        if let Some(curve) = turns[k].clone() {
            edges.push(TaggedEdge { curve, tag: 10 });
        }
        let next = (k + 1) % 4;
        let from = ends(k).map_or(places[k], |e| e.end);
        let to = ends(next).map_or(places[next], |e| e.start);
        edges.push(TaggedEdge { curve: Curve::Line(Segment2 { from, to }), tag: 0 });
    }
    Contour::new(edges).expect("a closed block")
}

/// What is wrong with the offset of `outline` by `outwards`, if anything.
fn fault(outline: &Contour<u32>, outwards: f64, joints: LineJoints) -> Option<String> {
    let by = Offset { distance: Length::mm(outwards), side: OffsetSide::Right };
    let loops = match outline.offset_joined(by, joints) {
        Ok(loops) => loops,
        Err(refusal) => return Some(format!("refused: {refusal:?}")),
    };
    let [only] = loops.as_slice() else { return Some(format!("{} loops, not one", loops.len())) };
    loop_fault(&Laid { only, outline, outwards, joints })
}

/// A loop of an offset and what it is the offset of.
struct Laid<'a> {
    only: &'a Contour<u32>,
    outline: &'a Contour<u32>,
    outwards: f64,
    joints: LineJoints,
}

/// What is wrong with a loop `laid`, if anything.
fn loop_fault(laid: &Laid<'_>) -> Option<String> {
    let Laid { only, outline, outwards, joints } = *laid;
    if only.closure() != Closure::Closed {
        return Some("the loop is open".to_owned());
    }
    let most = 3 * outline.edges().len() + 4;
    if only.edges().len() > most {
        return Some(format!("{} edges, more than {most}", only.edges().len()));
    }
    let off = |q: Point2| {
        outline.edges().iter().map(|e| e.curve.nearest(q).point.distance(q)).fold(f64::MAX, f64::min) - outwards.abs()
    };
    let slack = tol::OFFSET.mm + tol::PROFILE_WELD.mm;
    let points = only.edges().iter().flat_map(|e| kit::even_points(&e.curve, 60));
    let (low, high) = points.map(off).fold((0.0, 0.0), |(low, high), o| (o.min(low), o.max(high)));
    // a sharp corner stands farther off than the sides it is the meeting of
    let reach = match joints {
        LineJoints::Rounded => slack,
        LineJoints::Sharp => outwards.abs(),
    };
    (low < -slack || high > reach).then(|| format!("its points stand from {low:.4} to {high:.4} off the distance"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn the_offset_of_a_block_with_curved_corners_is_one_loop_at_its_distance(
        case in (prop::array::uniform4(corner()), prop_oneof![-3.0..-0.05f64, 0.05..8.0f64], prop::bool::ANY)
            .prop_map(|(corners, outwards, sharp)| Case {
                corners,
                outwards,
                joints: if sharp { LineJoints::Sharp } else { LineJoints::Rounded },
            })
    ) {
        let fault = fault(&block(case.corners), case.outwards, case.joints);
        prop_assert!(fault.is_none(), "{}", fault.unwrap_or_default());
    }
}

/// A bulb: one spline from a neck round and back to it, closed by a short straight line across the neck.
#[derive(Clone, Copy, Debug)]
struct Bulb {
    neck: f64,
    wide: f64,
    tall: f64,
}

fn bulb(of: Bulb) -> Contour<u32> {
    let Bulb { neck, wide, tall } = of;
    let (from, to) = (p!(neck / 2.0, 0.0), p!(-neck / 2.0, 0.0));
    let nodes = vec![from, p!(wide / 2.0, tall / 2.0), p!(0.0, tall), p!(-wide / 2.0, tall / 2.0), to];
    let round = TaggedEdge { curve: kit::spline(nodes, Closure::Open), tag: 1 };
    let across = TaggedEdge { curve: Curve::Line(Segment2 { from: to, to: from }), tag: 0 };
    Contour::new(vec![round, across]).expect("a closed bulb")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Inwards the short line is swallowed and the loop runs on the spline alone, from where its offset crosses itself
    /// round to there again.
    #[test]
    fn the_offset_of_a_bulb_inwards_past_its_neck_is_one_loop_on_the_exact_offset_of_its_spline(
        of in (1.0..3.0f64, 10.0..16.0f64, 12.0..20.0f64).prop_map(|(neck, wide, tall)| Bulb { neck, wide, tall }),
        past in 0.2..1.0f64,
    ) {
        let outline = bulb(of);
        let fault = fault(&outline, -(of.neck / 2.0 + past), LineJoints::Rounded);
        prop_assert!(fault.is_none(), "{}", fault.unwrap_or_default());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// A spline with a waist, closed by a line across its foot, offset inwards by more than half the waist falls into two
    /// loops, and the upper one lies on the spline alone, where its exact offset keeps no piece: each stands where the
    /// outline is.
    #[test]
    fn the_offset_of_a_waisted_spline_past_its_waist_is_two_loops_at_its_distance(
        waist in 2.0..4.0f64,
        past in 0.3..1.2f64,
    ) {
        let half = waist / 2.0;
        let side = [p!(5.0, 0.0), p!(8.0, 6.0), p!(half, 13.0), p!(8.0, 20.0), p!(0.0, 27.0)];
        let mirrored = side.iter().rev().skip(1).map(|at| p!(-at.x, at.y));
        let nodes: Vec<Point2> = side.iter().copied().chain(mirrored).collect();
        let round = TaggedEdge { curve: kit::spline(nodes, Closure::Open), tag: 1 };
        let across = TaggedEdge { curve: Curve::Line(Segment2 { from: p!(-5.0, 0.0), to: p!(5.0, 0.0) }), tag: 0 };
        let outline = Contour::new(vec![round, across]).expect("a closed outline");
        let inwards = half + past;
        let by = Offset { distance: Length::mm(-inwards), side: OffsetSide::Right };
        let loops = outline.offset_joined(by, LineJoints::Rounded).expect("the offset");
        prop_assert_eq!(loops.len(), 2);
        let off = |q: Point2| outline.distance_to(q).expect("an outline") - inwards;
        let slack = tol::OFFSET.mm + tol::PROFILE_WELD.mm;
        for one in &loops {
            prop_assert_eq!(one.closure(), Closure::Closed);
            let worst = one.edges().iter().flat_map(|e| kit::even_points(&e.curve, 20)).map(|q| off(q).abs());
            let worst = worst.fold(0.0, f64::max);
            prop_assert!(worst <= slack, "a loop stands {worst} off its distance");
        }
        prop_assert!(loops.iter().any(|one| one.bounds().size().y > 5.0 && one.contains(p!(0.0, 20.0))));
        prop_assert!(loops.iter().any(|one| one.contains(p!(0.0, 6.0))));
    }
}

/// Reported behaviour: a part 24 x 36 whose two corners are splines leaving the sides at a slant was refused its
/// contour by a cutter of 6 mm, as if the cutter left nothing of it.
#[test]
fn an_outline_with_slanted_spline_corners_is_offset_by_every_distance() {
    let corner = |along: f64, up: f64| Corner::Spline { along, up, out: 0.62, share: 0.5 };
    let outline = block([corner(4.0, 1.0), Corner::Sharp, Corner::Sharp, corner(1.0, 4.0)]);
    let faults: Vec<String> = [-3.0, -0.5, 0.1, 0.5, 1.0, 3.0, 6.0]
        .into_iter()
        .filter_map(|mm| fault(&outline, mm, LineJoints::Rounded).map(|f| format!("{mm} mm outwards: {f}")))
        .collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
