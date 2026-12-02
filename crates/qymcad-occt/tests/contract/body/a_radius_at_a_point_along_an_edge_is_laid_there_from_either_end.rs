//! A RADIUS AT A POINT ALONG AN EDGE IS LAID THERE, FROM EITHER END: every edge of a block of 10 rounded R1 at its ends
//! and R2 at a point a quarter and a half along it, smooth and straight, lands sound and takes the share of the square
//! of the radius taken across the edge integrated along the law laid, and the same point given from the other end of the
//! edge lands the same rounding.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent, Question,
    RadiusAlong, RadiusTransition, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative};

use crate::contract::fixture::{Ask, Kernel, Lands, block_work};

/// The block.
const BODY: u64 = 1;
/// The radius at the ends of an edge, and at the point.
const END_RADIUS: f64 = 1.0;
const POINT_RADIUS: f64 = 2.0;
/// The length of an edge of the block.
const SIDE: f64 = 10.0;
/// The share of the square of a radius a rounding of a right-angled edge takes across it.
const ROUND: f64 = 1.0 - PI / 4.0;
/// How far the volume taken may stand above the sections integrated along the law, as a share of them: the kernel rolls
/// a ball whose section across the edge leans by the slope of the law, and its law runs smoothly through the points
/// laid.
const LEAN_WITHIN: f64 = 0.03;
/// How far the same rounding asked from the other end of its edge may stand off, as a share of what it takes.
const SAME_WITHIN: f64 = 1e-9;
/// How near a straight law laid stands to the sections integrated along it: 3.7e-8 measured, of the walk's fit.
const STRAIGHT_WITHIN: f64 = 1e-6;

/// One piece of a law: the radius at its two ends and its length.
#[derive(Clone, Copy)]
struct Piece {
    from: f64,
    to: f64,
    length: f64,
}

/// The sections integrated along `piece` of a law: smooth, a + (b - a)(3t^2 - 2t^3), or straight.
fn integrated(piece: Piece, transition: RadiusTransition) -> f64 {
    let Piece { from: a, to: b, length } = piece;
    let squares = match transition {
        RadiusTransition::Smooth => a * a + a * (b - a) + 13.0 / 35.0 * (b - a) * (b - a),
        RadiusTransition::Straight => (a * a + a * b + b * b) / 3.0,
    };
    ROUND * length * squares
}

/// What a rounding of the edge `edge` of the block took off, sound, or why not.
fn taken(k: &mut Kernel, out: u64, edge: qymcad_kernel_port::NameId, radius: FilletRadius) -> Result<f64, String> {
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius,
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: out, from: BODY }, work, Intent::ChangesFaces))
        .map_err(|refused| format!("refused {:?}", refused.reason))?;
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(out) });
    if !matches!(sound, Answer::Validity(Validity::Sound)) {
        return Err(format!("{sound:?}"));
    }
    Ok(k.volume(BODY) - k.volume(out))
}

#[test]
fn a_radius_at_a_point_along_every_edge_is_laid_there_from_either_end() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BODY, block_work(SIDE, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody)))
        .expect("the block");
    let mut faults = Vec::new();
    let mut out = BODY;
    for transition in [RadiusTransition::Smooth, RadiusTransition::Straight] {
        for share in [0.25, 0.5] {
            for (i, info) in k.edges(BODY).iter().enumerate() {
                let law = |from: Point3, at: f64| FilletRadius::Varied {
                    default: Length::mm(END_RADIUS),
                    at: Vec::new(),
                    along: vec![RadiusAlong {
                        edge: info.edge.name,
                        from,
                        toward: from,
                        share: Relative { share: at },
                        radius: Length::mm(POINT_RADIUS),
                    }],
                    transition,
                };
                out += 2;
                let from_start = taken(&mut k, out, info.edge.name, law(info.edge.start, share));
                let from_end = taken(&mut k, out + 1, info.edge.name, law(info.edge.end, 1.0 - share));
                let want = integrated(Piece { from: END_RADIUS, to: POINT_RADIUS, length: share * SIDE }, transition)
                    + integrated(
                        Piece { from: POINT_RADIUS, to: END_RADIUS, length: (1.0 - share) * SIDE },
                        transition,
                    );
                match (&from_start, &from_end) {
                    // a smooth law is laid by a curve through its points, its ball leaning off the sections, so it
                    // takes at least the law; a straight one is laid exactly (3.7e-8 off it)
                    (Ok(a), Ok(b))
                        if (a - b).abs() <= SAME_WITHIN * a
                            && match transition {
                                RadiusTransition::Smooth => *a >= want && (a - want) / want <= LEAN_WITHIN,
                                RadiusTransition::Straight => (a - want).abs() <= STRAIGHT_WITHIN * want,
                            } => {}
                    _ => faults.push(format!(
                        "edge {i}, {transition:?} at {share}: from its start {from_start:?}, from its end {from_end:?}, \
                         the law {want}"
                    )),
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// One way round a closed edge asked: the body the rounding lands as and the point a quarter on.
struct Way {
    out: u64,
    toward: Point3,
}

/// A half of the cylinder cut by the plane through its axis square to the way to `toward`: the side of `toward`
/// (`side` 1) or the other (-1), of the blend `of`, landed as `lands` and the next body.
#[derive(Clone, Copy)]
struct Half {
    of: u64,
    lands: u64,
    toward: Point3,
    side: f64,
}

/// Where a block keeping a half starts along an axis, and how long it is there, mm.
struct Span {
    from: f64,
    size: f64,
}

/// What the blend `half.of` took from the half of the cylinder `half` names, mm^3: the half of the cylinder less the
/// half of the blend, each kept by a block on that side of the plane through the axis (`toward` stands on an axis of
/// the plane XY, a quarter of the rim from a start on another).
fn lost_in_half(k: &mut Kernel, half: Half) -> Option<f64> {
    let Half { of, lands, toward, side } = half;
    let span = |along: f64| {
        if along.abs() < 1e-6 {
            Span { from: -30.0, size: 60.0 }
        } else if along * side > 0.0 {
            Span { from: 0.0, size: 30.0 }
        } else {
            Span { from: -30.0, size: 30.0 }
        }
    };
    let x = span(toward.x);
    let y = span(toward.y);
    let mut kept = |from: u64, at: u64| {
        let block = crate::contract::fixture::block_at(
            qymcad_math::Vec3 { x: x.size, y: y.size, z: 12.0 },
            Point3 { x: x.from, y: y.from, z: -1.0 },
            qymcad_kernel_port::Combine::Intersect,
        );
        k.apply(Ask::on(Lands { body: at, from }, block, Intent::KeepsVolumeInside)).ok().map(|_| k.volume(at))
    };
    Some(kept(BODY, lands)? - kept(of, lands + 1)?)
}

/// The top rim of a cylinder of R10 and 10 high, rounded R1 with R3 at a quarter of the rim from its start - the
/// share counted the way `toward` names, round one way or the other: the half of the cylinder on the side of the
/// point loses more than the other half, so the point lies where it was asked on a closed edge, whose ends are one
/// point. Red: on a closed edge the share was counted as the spine runs, whichever way was asked.
#[test]
fn a_radius_at_a_point_along_a_closed_edge_is_laid_on_the_side_the_share_runs_toward() {
    let mut k = Kernel::new();
    let rod = crate::contract::fixture::rod_at(
        crate::contract::fixture::Rod { radius: 10.0, height: 10.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
    let rim = k
        .edges(BODY)
        .into_iter()
        .find(|e| e.edge.middle.z > 9.0 && e.edge.start.distance(e.edge.end) < 1e-6)
        .expect("the top rim, closed");
    let start = rim.edge.start;
    // the two ways round from the start, a quarter of the rim on: across the axis from the start, turned 90 deg
    let across = Point3 { x: -start.y, y: start.x, z: start.z };
    let other = Point3 { x: start.y, y: -start.x, z: start.z };
    let mut faults = Vec::new();
    for way in [Way { out: 10, toward: across }, Way { out: 20, toward: other }] {
        let Way { out, toward } = way;
        let radius = FilletRadius::Varied {
            default: Length::mm(END_RADIUS),
            at: Vec::new(),
            along: vec![RadiusAlong {
                edge: rim.edge.name,
                from: start,
                toward,
                share: Relative { share: 0.25 },
                radius: Length::mm(3.0),
            }],
            transition: RadiusTransition::Smooth,
        };
        if let Err(said) = taken(&mut k, out, rim.edge.name, radius) {
            faults.push(format!("toward {toward:?}: {said}"));
            continue;
        }
        let near = lost_in_half(&mut k, Half { of: out, lands: out + 2, toward, side: 1.0 });
        let far = lost_in_half(&mut k, Half { of: out, lands: out + 4, toward, side: -1.0 });
        if !near.is_some_and(|n| far.is_some_and(|f| n > f)) {
            faults.push(format!("toward {toward:?}: lost near {near:?}, far {far:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A STRAIGHT LAW TAKES EXACTLY THE SECTIONS INTEGRATED ALONG IT: the top front edge of a block 40 x 30 x 10 rounded
/// R2 at its ends and R4 at its middle, straight between - the kernel lays a line between each two radii, not a curve
/// through 41 points: (1 - pi/4) 2 x 20 (4 + 8 + 16) / 3 = 80.118019 mm^3 taken, where the curve through the points
/// took 80.145780.
#[test]
fn a_straight_law_takes_exactly_the_sections_integrated_along_it() {
    let mut k = Kernel::new();
    let block = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(BODY, block)).expect("the block");
    let from = Point3 { x: 0.0, y: 0.0, z: 10.0 };
    let edge = k.edge(BODY, Point3 { x: 20.0, y: 0.0, z: 10.0 });
    let law = FilletRadius::Varied {
        default: Length::mm(2.0),
        at: Vec::new(),
        along: vec![RadiusAlong { edge, from, toward: from, share: Relative { share: 0.5 }, radius: Length::mm(4.0) }],
        transition: RadiusTransition::Straight,
    };
    let want = integrated(Piece { from: 2.0, to: 4.0, length: 20.0 }, RadiusTransition::Straight)
        + integrated(Piece { from: 4.0, to: 2.0, length: 20.0 }, RadiusTransition::Straight);
    let got = taken(&mut k, 2, edge, law);
    assert!(got.as_ref().is_ok_and(|v| (v - want).abs() < 1e-3), "taken {got:?}, the law {want}");
}
