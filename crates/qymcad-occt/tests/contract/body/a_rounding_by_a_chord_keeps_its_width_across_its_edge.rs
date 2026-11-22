//! A ROUNDING BY A CHORD KEEPS ITS WIDTH ACROSS ITS EDGE: the distance between the lines where it touches its two
//! faces is the chord asked, all along the edge, whatever the angle between the faces there. On a straight edge
//! between planes the rounding is a ball rolled at c / (2 sin(phi / 2)); on the ellipse where a plane cuts a cylinder
//! at 30 deg the angle runs from 60 to 120 deg and the radius follows it, measured across the rounding in planes
//! square to the edge. Where the faces of an edge meet smoothly somewhere along it, it is refused in
//! words.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent, PieceCount, PiecesTaken, SolidIndex,
    SplitAsk, TakeSolidAsk, Work,
};
use qymcad_math::{Length, Plane, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_work, rod_at};

/// The block of 10, then the cylinder of R20 and 60 high.
const BODY: u64 = 1;
/// The cylinder split by the slanted plane.
const SPLIT: u64 = 2;
/// The cylinder with its top cut by the plane.
const CUT: u64 = 3;
/// The body rounded.
const ROUNDED: u64 = 4;
/// The radius of the cylinder.
const RADIUS: f64 = 20.0;
/// The height the slanted plane crosses the axis at.
const CROSSING: f64 = 30.0;
/// The slope of the cut from the level, degrees.
const SLOPE: f64 = 30.0;
/// The chord asked of the rounding of the cut.
const CHORD: f64 = 4.0;
/// The share of the chord the rounding of the cut keeps to: a thousandth.
const WITHIN: f64 = 1e-3;

/// The rounding of the edge of `body` nearest `at` by `chord`.
fn by_chord(k: &mut Kernel, body: u64, at: Point3, chord: f64) -> Result<(), String> {
    let edge = k.edge(body, at);
    let work = Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Chord { width: Length::mm(chord) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: body }, work, Intent::ChangesFaces))
        .map(|_| ())
        .map_err(|refusal| format!("{:?}", refusal.reason))
}

/// The point of the edge of the cut at the turn `angle` (radians) round the axis.
fn on_the_cut(angle: f64) -> Point3 {
    let x = RADIUS * angle.cos();
    Point3 { x, y: RADIUS * angle.sin(), z: CROSSING + x * SLOPE.to_radians().tan() }
}

/// Where `line` crosses `plane` near `near`, between the two of its points either side of it: the edges a body lists
/// carry their curve as points, 8 to a span of a spline.
fn crossing(line: &[Point3], plane: Plane, near: Point3) -> Option<Point3> {
    let n = plane.normal.get();
    let side = |p: Point3| (p - plane.origin).dot(n);
    line.windows(2).find_map(|pair| {
        let [a, b] = pair else { return None };
        let (da, db) = (side(*a), side(*b));
        if da * db > 0.0 || (da - db).abs() < 1e-12 || a.distance(near) > CHORD {
            return None;
        }
        let t = da / (da - db);
        Some(Point3 { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y), z: a.z + t * (b.z - a.z) })
    })
}

/// The chord of the rounding [`ROUNDED`] across the edge of the cut at the turn `angle` (radians) round the axis: the
/// distance between the lines where it touches the cut and the side - the two edges of the body the edge of the cut
/// gave way to - where they cross the plane across the edge there, square to it.
fn chord_at(k: &Kernel, angle: f64) -> Option<f64> {
    let sharp = on_the_cut(angle);
    let along = Vec3 { x: -angle.sin(), y: angle.cos(), z: -angle.sin() * SLOPE.to_radians().tan() };
    let plane = Plane { origin: sharp, normal: along.unit()? };
    let touching: Vec<Point3> = k.edges(ROUNDED).iter().filter_map(|e| crossing(&e.polyline, plane, sharp)).collect();
    match touching.as_slice() {
        [a, b] => Some(a.distance(*b)),
        _ => None,
    }
}

/// ON A STRAIGHT EDGE BETWEEN PLANES: the top front edge of a block of 10 rounded by a chord of 4 is the rounding of
/// radius 4 / sqrt 2, its volume to a millionth.
#[test]
fn a_rounding_by_a_chord_of_an_edge_between_planes_is_a_ball_rolled_at_its_radius() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BODY, block_work(10.0, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody)))
        .expect("the block");
    by_chord(&mut k, BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 }, CHORD).expect("the rounding by a chord");
    let r = CHORD / 2.0_f64.sqrt();
    let want = 1000.0 - 10.0 * r * r * (1.0 - PI / 4.0);
    let got = k.volume(ROUNDED);
    assert!((got - want).abs() < 1e-6, "the block rounded by a chord of {CHORD} left {got} mm^3, not {want}");
}

/// ON THE ELLIPSE OF A SLANTED CUT the angle between the cut and the side runs from 60 to 120 deg round the cylinder;
/// the rounding by a chord of 4 measured across it at eight turns round the axis is 4 wide to a thousandth at each.
#[test]
fn a_rounding_by_a_chord_of_the_cut_of_a_cylinder_keeps_its_width_all_round() {
    let mut k = Kernel::new();
    let rod =
        rod_at(Rod { radius: RADIUS, height: 2.0 * CROSSING }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
    k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
    let slope = SLOPE.to_radians();
    let normal = Vec3 { x: -slope.sin(), y: 0.0, z: slope.cos() }.unit().expect("the normal of the cut");
    let plane = Plane { origin: Point3 { x: 0.0, y: 0.0, z: CROSSING }, normal };
    let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
    k.apply(Ask::on(Lands { body: SPLIT, from: BODY }, Work::SplitBody(SplitAsk { plane }), intent))
        .expect("the split");
    let lower = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
    k.apply(Ask::on(Lands { body: CUT, from: SPLIT }, lower, Intent::ChangesFaces)).expect("the lower piece");
    // the ellipse of the cut, by a point of it away from the seam of the side
    by_chord(&mut k, CUT, on_the_cut(PI / 2.0), CHORD).expect("the rounding of the cut by a chord");
    let mut off = Vec::new();
    for step in 0..8 {
        let angle = (20.0 + 45.0 * f64::from(step)).to_radians();
        match chord_at(&k, angle) {
            Some(chord) if (chord - CHORD).abs() <= WITHIN * CHORD => {}
            other => off.push(format!("at {:.0} deg: {other:?}", angle.to_degrees())),
        }
    }
    assert!(
        off.is_empty(),
        "the rounding by a chord of {CHORD} is not {CHORD} wide across the cut:\n{}",
        off.join("\n")
    );
}

/// WHERE THE FACES MEET SMOOTHLY ALONG THE EDGE no rounding touches them a chord apart: the edge where two cylinders of
/// one radius cross, whose faces meet tangent at its ends, is refused in words.
#[test]
fn a_rounding_by_a_chord_of_an_edge_whose_faces_meet_smoothly_is_refused() {
    let mut k = Kernel::new();
    let rod = rod_at(Rod { radius: 5.0, height: 20.0 }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
    k.apply(Ask::new_body(BODY, rod)).expect("the upright cylinder");
    let lying = crate::contract::fixture::lying_roll(qymcad_math::Placement::IDENTITY);
    let Work::Primitive(mut across) = lying else { panic!("the lying cylinder is a primitive") };
    across.combine = qymcad_kernel_port::Combine::Add;
    k.apply(Ask::on(Lands { body: SPLIT, from: BODY }, Work::Primitive(across), Intent::AddsVolume)).expect("the tee");
    let edge = k
        .edges(SPLIT)
        .into_iter()
        .filter(|e| e.edge.middle.z > 12.0 && e.edge.middle.z < 18.0)
        .map(|e| e.edge.middle)
        .next()
        .expect("an edge where the cylinders cross");
    let got = by_chord(&mut k, SPLIT, edge, 2.0);
    assert!(
        got.as_ref().is_err_and(|reason| reason.starts_with("ChordFacesTangent")),
        "the edge of the tee rounded by a chord came to {got:?}, not refused"
    );
}
