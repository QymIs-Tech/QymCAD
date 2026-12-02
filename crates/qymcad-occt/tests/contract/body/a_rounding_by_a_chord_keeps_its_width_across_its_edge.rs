//! A ROUNDING BY A CHORD KEEPS ITS WIDTH ACROSS ITS EDGE: the distance between the lines where it touches its two
//! faces is the chord asked, all along the edge, whatever the angle between the faces there. On a straight edge
//! between planes the rounding is a ball rolled at c / (2 sin(phi / 2)); on the ellipse where a plane cuts a cylinder
//! at 30 deg the angle runs from 60 to 120 deg and the radius follows it, measured across the rounding in planes
//! square to the edge. Where the faces of an edge meet smoothly somewhere along it, it is refused in
//! words.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent, PieceCount, PiecesTaken,
    SolidIndex, SplitAsk, TakeSolidAsk, Work,
};
use qymcad_math::{Length, Plane, Point2, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, block_work, rod_at};

/// The block of 10, then the cylinder of R20 and 60 high.
const BODY: u64 = 1;
/// The cylinder split by the slanted plane.
const SPLIT: u64 = 2;
/// The cylinder with its top cut by the plane.
pub(crate) const CUT: u64 = 3;
/// The body rounded.
pub(crate) const ROUNDED: u64 = 4;
/// The radius of the cylinder.
const RADIUS: f64 = 20.0;
/// The height the slanted plane crosses the axis at.
const CROSSING: f64 = 30.0;
/// The slope of the cut from the level, degrees.
const SLOPE: f64 = 30.0;
/// The chord asked of the rounding of the cut.
pub(crate) const CHORD: f64 = 4.0;
/// The share of the chord the rounding of the cut keeps to: a thousandth.
const WITHIN: f64 = 1e-3;

/// The rounding of the edge of `body` nearest `at` by `chord`.
fn by_chord(k: &mut Kernel, body: u64, at: Point3, chord: f64) -> Result<(), String> {
    let edge = k.edge(body, at);
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Chord { width: Length::mm(chord) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: body }, work, Intent::ChangesFaces))
        .map(|_| ())
        .map_err(|refusal| format!("{:?}", refusal.reason))
}

/// The point of the edge of the cut at the turn `angle` (radians) round the axis.
pub(crate) fn on_the_cut(angle: f64) -> Point3 {
    let x = RADIUS * angle.cos();
    Point3 { x, y: RADIUS * angle.sin(), z: CROSSING + x * SLOPE.to_radians().tan() }
}

/// Where `line` crosses `plane` within [`REACH`] of `near`, between the two of its points either side of it: the edges a
/// body lists carry their curve as points, 8 to a span of a spline and 2 to a line, so the crossing, not the points, is
/// what is near.
fn crossing(line: &[Point3], plane: Plane, near: Point3) -> Option<Point3> {
    let n = plane.normal.get();
    let side = |p: Point3| (p - plane.origin).dot(n);
    line.windows(2).find_map(|pair| {
        let [a, b] = pair else { return None };
        let (da, db) = (side(*a), side(*b));
        if da * db > 0.0 || (da - db).abs() < 1e-12 {
            return None;
        }
        let t = da / (da - db);
        let at = Point3 { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y), z: a.z + t * (b.z - a.z) };
        (at.distance(near) <= REACH).then_some(at)
    })
}

/// A point of an edge before it was rounded and the direction the edge runs there.
#[derive(Clone, Copy, Debug)]
struct Station {
    /// The point of the sharp edge.
    at: Point3,
    /// The direction of the edge there.
    along: Vec3,
}

/// The station of the edge of the cut at the turn `angle` (radians) round the axis.
fn on_the_cut_at(angle: f64) -> Station {
    let along = Vec3 { x: -angle.sin(), y: angle.cos(), z: -angle.sin() * SLOPE.to_radians().tan() };
    Station { at: on_the_cut(angle), along }
}

/// The chord of the rounding [`ROUNDED`] across the edge of the cut at the turn `angle` (radians) round the axis.
fn chord_at(k: &Kernel, angle: f64) -> Option<f64> {
    chord_across(k, on_the_cut_at(angle))
}

/// How far from the sharp edge its rounding touches its faces at most: half the chord over the sine of half the angle,
/// a whole chord at the sharpest angle here (60 deg), and a tenth more for the slack - short of the edges where the
/// faces of the cut obround meet below its rounding, 5.3 from it.
const REACH: f64 = 1.1 * CHORD;

/// How near two crossings are one point: where the plane passes through a vertex, the edges meeting there cross it at
/// the vertex each.
const ONE_POINT: f64 = 1e-6;

/// The chord of the rounding [`ROUNDED`] across its edge at `station`: the distance between the lines where it touches
/// its two faces - the two edges of the body the sharp edge gave way to - where they cross the plane across the edge
/// there, square to it; the crossing of an edge leaving a line of touch at a vertex is that vertex, counted once.
fn chord_across(k: &Kernel, station: Station) -> Option<f64> {
    let sharp = station.at;
    let plane = Plane { origin: sharp, normal: station.along.unit()? };
    let mut touching: Vec<Point3> = Vec::new();
    for at in k.edges(ROUNDED).iter().filter_map(|e| crossing(&e.polyline, plane, sharp)) {
        if touching.iter().all(|seen| seen.distance(at) > ONE_POINT) {
            touching.push(at);
        }
    }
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
    k.apply(Ask::new_body(BODY, block_work(10.0, Point3::ORIGIN, Combine::NewBody))).expect("the block");
    by_chord(&mut k, BODY, Point3 { x: 5.0, y: 0.0, z: 10.0 }, CHORD).expect("the rounding by a chord");
    let r = CHORD / 2.0_f64.sqrt();
    let want = 1000.0 - 10.0 * r * r * (1.0 - PI / 4.0);
    let got = k.volume(ROUNDED);
    assert!((got - want).abs() < 1e-6, "the block rounded by a chord of {CHORD} left {got} mm^3, not {want}");
}

/// The cylinder of R20 and 60 high cut by the plane through (0, 0, 30) at 30 deg from the level, its lower piece
/// landed as [`CUT`]: the edge of the cut is an ellipse along which the angle between the cut and the side runs from 60
/// to 120 deg.
pub(crate) fn cut_cylinder(k: &mut Kernel) {
    let rod = rod_at(Rod { radius: RADIUS, height: 2.0 * CROSSING }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BODY, rod)).expect("the cylinder");
    let slope = SLOPE.to_radians();
    let normal = Vec3 { x: -slope.sin(), y: 0.0, z: slope.cos() }.unit().expect("the normal of the cut");
    let plane = Plane { origin: Point3 { x: 0.0, y: 0.0, z: CROSSING }, normal };
    let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
    k.apply(Ask::on(Lands { body: SPLIT, from: BODY }, Work::SplitBody(SplitAsk { plane }), intent))
        .expect("the split");
    let lower = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
    k.apply(Ask::on(Lands { body: CUT, from: SPLIT }, lower, Intent::ChangesFaces)).expect("the lower piece");
}

/// ON THE ELLIPSE OF A SLANTED CUT the angle between the cut and the side runs from 60 to 120 deg round the cylinder;
/// the rounding by a chord of 4 measured across it at eight turns round the axis is 4 wide to a thousandth at each.
#[test]
fn a_rounding_by_a_chord_of_the_cut_of_a_cylinder_keeps_its_width_all_round() {
    let mut k = Kernel::new();
    cut_cylinder(&mut k);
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
    let edge = crate::contract::fixture::tee(&mut k, crate::contract::fixture::TeeAt { upright: BODY, tee: SPLIT });
    let got = by_chord(&mut k, SPLIT, edge, 2.0);
    assert!(
        got.as_ref().is_err_and(|reason| reason.starts_with("ChordFacesTangent")),
        "the edge of the tee rounded by a chord came to {got:?}, not refused"
    );
}

/// The half length of the straight sides of the obround.
const OBROUND: f64 = 15.0;
/// The radius of the round ends of the obround.
const OBROUND_END: f64 = 10.0;
/// The left end of the obround with its middle.
const OBROUND_LEFT_AND_MIDDLE: u64 = 6;
/// The whole obround, before its cut.
const OBROUND_WHOLE: u64 = 7;

/// A round end of the obround: the centre of its half circle on the x axis and the turns round it its stations stand
/// at, degrees.
struct RoundEnd {
    centre: f64,
    turns: [f64; 10],
}

/// The obround of two half circles of R10 about (+-15, 0) joined by the lines y = +-10, 60 high, cut by the same plane
/// at 30 deg as the cylinder, its lower piece landed as [`CUT`]: the edge of the cut is a chain of four tangent edges -
/// two halves of ellipses and two lines - along which the angle between the cut and the side runs from 60 deg at the
/// high end (x = 25) through 90 along the lines to 120 at the low end (x = -25).
fn cut_obround(k: &mut Kernel) {
    let rod = |x: f64, combine| {
        rod_at(Rod { radius: OBROUND_END, height: 2.0 * CROSSING }, Point3 { x, y: 0.0, z: 0.0 }, combine)
    };
    k.apply(Ask::new_body(BODY, rod(-OBROUND, Combine::NewBody))).expect("the left end");
    let middle = block_at(
        Vec3 { x: 2.0 * OBROUND, y: 2.0 * OBROUND_END, z: 2.0 * CROSSING },
        Point3 { x: -OBROUND, y: -OBROUND_END, z: 0.0 },
        Combine::Add,
    );
    k.apply(Ask::on(Lands { body: OBROUND_LEFT_AND_MIDDLE, from: BODY }, middle, Intent::AddsVolume))
        .expect("the middle");
    k.apply(Ask::on(
        Lands { body: OBROUND_WHOLE, from: OBROUND_LEFT_AND_MIDDLE },
        rod(OBROUND, Combine::Add),
        Intent::AddsVolume,
    ))
    .expect("the right end");
    let slope = SLOPE.to_radians();
    let normal = Vec3 { x: -slope.sin(), y: 0.0, z: slope.cos() }.unit().expect("the normal of the cut");
    let plane = Plane { origin: Point3 { x: 0.0, y: 0.0, z: CROSSING }, normal };
    let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
    k.apply(Ask::on(Lands { body: SPLIT, from: OBROUND_WHOLE }, Work::SplitBody(SplitAsk { plane }), intent))
        .expect("the split");
    let lower = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
    k.apply(Ask::on(Lands { body: CUT, from: SPLIT }, lower, Intent::ChangesFaces)).expect("the lower piece");
}

/// The station of the edge of the cut obround at the point `plan` of its outline, the edge running along `run` in plan.
fn on_the_obround(plan: Point2, run: Vec3) -> Station {
    let Point2 { x, y } = plan;
    let tan = SLOPE.to_radians().tan();
    Station { at: Point3 { x, y, z: CROSSING + x * tan }, along: Vec3 { x: run.x, y: run.y, z: run.x * tan } }
}

/// The stations of the edge of the cut obround: on each round end three across it and four nearing each of its joins
/// (15, 5, 1 and 0.1 deg short), on each line three across it and two nearing its join with the right end, and the four
/// joins - where the law of one edge hands over to the next.
fn obround_stations() -> Vec<Station> {
    let ends = [
        RoundEnd { centre: OBROUND, turns: [-89.0, -85.0, -75.0, -60.0, 0.0, 60.0, 75.0, 85.0, 89.0, 89.9] },
        RoundEnd { centre: -OBROUND, turns: [91.0, 95.0, 105.0, 120.0, 180.0, 240.0, 255.0, 265.0, 269.0, 269.9] },
    ];
    let mut out = Vec::new();
    for end in ends {
        for deg in end.turns {
            let t: f64 = f64::to_radians(deg);
            let x = end.centre + OBROUND_END * t.cos();
            out.push(on_the_obround(Point2 { x, y: OBROUND_END * t.sin() }, Vec3 { x: -t.sin(), y: t.cos(), z: 0.0 }));
        }
    }
    for y in [-OBROUND_END, OBROUND_END] {
        for x in [-10.0, 0.0, 10.0, 14.0, 14.9, -OBROUND, OBROUND] {
            out.push(on_the_obround(Point2 { x, y }, Vec3 { x: 1.0, y: 0.0, z: 0.0 }));
        }
    }
    out
}

/// ALONG A CHAIN OF TANGENT EDGES whose angle changes: the edge of the cut obround rounded by a chord of 4 from one of
/// its lines, reaching along the chain, is 4 wide to a thousandth at every station - on its round ends, on its lines,
/// at their joins and a tenth of a millimetre to a millimetre either side of them.
#[test]
fn a_rounding_by_a_chord_along_a_chain_of_tangent_edges_keeps_its_width_all_along() {
    let mut k = Kernel::new();
    cut_obround(&mut k);
    by_chord(
        &mut k,
        CUT,
        on_the_obround(Point2 { x: 0.0, y: -OBROUND_END }, Vec3 { x: 1.0, y: 0.0, z: 0.0 }).at,
        CHORD,
    )
    .expect("the rounding of the cut obround by a chord");
    let off: Vec<String> = obround_stations()
        .into_iter()
        .filter_map(|station| match chord_across(&k, station) {
            Some(chord) if (chord - CHORD).abs() <= WITHIN * CHORD => None,
            other => Some(format!("at {:?}: {other:?}", station.at)),
        })
        .collect();
    assert!(
        off.is_empty(),
        "the rounding by a chord of {CHORD} along the chain is not {CHORD} wide:\n{}",
        off.join("\n")
    );
}
