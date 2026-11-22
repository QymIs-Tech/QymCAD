//! THE CURVATURE ACROSS AN EDGE IS EACH FACE'S OWN: asked at stations along an edge, the normal curvature of its two
//! faces in the direction square to it is what each surface bends by that way, positive where it bends away from its
//! outward normal - nothing for a plane, 1/R for a ball of R every way, 1/R for a cylinder of R across its axis,
//! nothing along it, and between at a slant by Euler's formula. The line where a rounding of R meets a plane jumps by
//! 1/R across it - a rounding meets its faces tangent, not with their curvature - outward on a convex edge and inward
//! on a concave one. An edge with no two faces of its own answers no station.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, Combine, CurvatureStation, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent,
    Junction, NameId, PieceCount, PiecesTaken, PrimitiveAsk, PrimitiveShape, Question, SolidIndex, SplitAsk,
    StationCount, TakeSolidAsk, Work,
};
use qymcad_math::{Length, Placement, Plane, Point3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The body asked.
const BODY: u64 = 1;
/// A body between.
const BETWEEN: u64 = 2;
/// The pieces of a split.
const HALVES: u64 = 3;
/// The stations asked along an edge.
const STATIONS: u32 = 5;
/// How far a curvature measured may stand from the surface's own, 1/mm.
const WITHIN: f64 = 1e-6;

/// The curvature of the faces of the edge of `body` nearest `at` at the stations.
fn across(k: &Kernel, body: u64, at: Point3) -> Vec<CurvatureStation> {
    across_edge(k, body, k.edge(body, at))
}

/// The curvature of the faces of `edge` of `body` at the stations.
pub(crate) fn across_edge(k: &Kernel, body: u64, edge: NameId) -> Vec<CurvatureStation> {
    let stations = StationCount::of(STATIONS).expect("a count of stations");
    let answer = k.ask(&Question::EdgeCurvature { body: BodyKey::from_bits(body), edge, stations });
    let Answer::EdgeCurvature(stations) = answer else { panic!("a curvature question answered {answer:?}") };
    stations
}

/// The curvatures the two faces of an edge bend by across it, signed, in either order.
#[derive(Clone, Copy)]
struct Bends {
    /// The curvature of one face.
    one: f64,
    /// The curvature of the other.
    other: f64,
}

/// Whether at every station of `stations` the two faces bend by `want`.
fn bend(stations: &[CurvatureStation], want: Bends) -> bool {
    let Bends { one: a, other: b } = want;
    let near = |x: f64, y: f64| (x - y).abs() <= WITHIN;
    usize::try_from(STATIONS).is_ok_and(|n| n == stations.len())
        && stations.iter().all(|s| {
            let (p, q) = (s.first.curvature, s.second.curvature);
            (near(p, a) && near(q, b)) || (near(p, b) && near(q, a))
        })
}

/// The top front edge of `body` rounded `r` alone, landed as [`BODY`].
fn rounded(k: &mut Kernel, body: u64, at: Point3, r: f64) {
    let edge = k.edge(body, at);
    let work = Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(r) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
    });
    k.apply(Ask::on(Lands { body: BODY, from: body }, work, Intent::ChangesFaces)).expect("the rounding");
}

/// THE LINE WHERE A ROUNDING MEETS A PLANE: the top front edge of a block of 10 rounded R2 and R3 - the plane 0, the
/// rounding +1/R, convex; the upright inner edge of an L rounded R2 - the rounding -1/2, concave.
#[test]
fn across_the_line_of_a_rounding_the_curvature_jumps_by_one_over_its_radius_signed_by_its_side() {
    for r in [2.0, 3.0] {
        let mut k = Kernel::new();
        k.block(BETWEEN, 10.0, Point3::ORIGIN);
        rounded(&mut k, BETWEEN, Point3 { x: 5.0, y: 0.0, z: 10.0 }, r);
        let line = across(&k, BODY, Point3 { x: 5.0, y: r, z: 10.0 });
        assert!(bend(&line, Bends { one: 0.0, other: 1.0 / r }), "the line of a convex rounding of R{r}: {line:?}");
    }
    let mut k = Kernel::new();
    k.apply(Ask::new_body(HALVES, block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the block of the L");
    let quarter = block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 0.0 }, Combine::Cut);
    k.apply(Ask::on(Lands { body: BETWEEN, from: HALVES }, quarter, Intent::RemovesVolumeInside)).expect("the L");
    rounded(&mut k, BETWEEN, Point3 { x: 10.0, y: 10.0, z: 5.0 }, 2.0);
    // the rounding of the inner corner touches the wall x = 10 along the line y = 12
    let line = across(&k, BODY, Point3 { x: 10.0, y: 12.0, z: 5.0 });
    assert!(bend(&line, Bends { one: 0.0, other: -0.5 }), "the line of a concave rounding of R2: {line:?}");
}

/// THE EQUATOR OF HALF A BALL OF R5: the ball bends 1/5 every way, the plane of the cut nothing.
#[test]
fn across_the_equator_of_half_a_ball_it_bends_by_one_over_its_radius() {
    let mut k = Kernel::new();
    let ball = PrimitiveShape::Sphere { radius: Length::mm(5.0) };
    k.apply(Ask::new_body(
        BETWEEN,
        Work::Primitive(PrimitiveAsk { shape: ball, placement: Placement::IDENTITY, combine: Combine::NewBody }),
    ))
    .expect("the ball");
    let split = Work::SplitBody(SplitAsk { plane: Plane { origin: Point3::ORIGIN, normal: Unit3::Z } });
    k.apply(Ask::on(Lands { body: HALVES, from: BETWEEN }, split, Intent::SplitsInto { pieces: PieceCount::of(2) }))
        .expect("the split");
    let half = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
    k.apply(Ask::on(Lands { body: BODY, from: HALVES }, half, Intent::ChangesFaces)).expect("the half");
    let equator = across(&k, BODY, Point3 { x: 0.0, y: -5.0, z: 0.0 });
    assert!(bend(&equator, Bends { one: 0.0, other: 0.2 }), "the equator of half a ball of R5: {equator:?}");
}

/// THE RIM OF A CYLINDER: across the rim the side runs along the axis, where a cylinder does not bend, and the top is a
/// plane - nothing either side, though the side bends 1/5 round the axis.
#[test]
fn across_the_rim_of_a_cylinder_its_side_does_not_bend() {
    let mut k = Kernel::new();
    k.cylinder(BODY);
    let rim = across(&k, BODY, Point3 { x: -5.0, y: 0.0, z: 10.0 });
    assert!(bend(&rim, Bends { one: 0.0, other: 0.0 }), "the rim of a cylinder of R5: {rim:?}");
}

/// AT A SLANT: a cylinder of R5 cut by the plane z = x + 5 at 45 deg; across the ellipse of the cut the side bends by
/// Euler's formula (1/R) s^2 / (1 + s^2), s = y / R at the station - from nothing at the ends of the major axis to
/// 1/(2R) at the ends of the minor - and the plane nothing.
#[test]
fn across_a_slanted_cut_of_a_cylinder_it_bends_by_euler_s_formula() {
    let mut k = Kernel::new();
    k.cylinder(BETWEEN);
    let normal = Vec3 { x: -1.0, y: 0.0, z: 1.0 }.unit().expect("the normal of the cut");
    let split = Work::SplitBody(SplitAsk { plane: Plane { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal } });
    k.apply(Ask::on(Lands { body: HALVES, from: BETWEEN }, split, Intent::SplitsInto { pieces: PieceCount::of(2) }))
        .expect("the split");
    let lower = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
    k.apply(Ask::on(Lands { body: BODY, from: HALVES }, lower, Intent::ChangesFaces)).expect("the lower piece");
    let ellipse = across(&k, BODY, Point3 { x: 0.0, y: 5.0, z: 5.0 });
    let off: Vec<String> = ellipse
        .iter()
        .filter(|s| {
            let y = s.at.y / 5.0;
            let side = y * y / (1.0 + y * y) / 5.0;
            let (p, q) = (s.first.curvature, s.second.curvature);
            !(((p - side).abs() <= WITHIN && q.abs() <= WITHIN) || ((q - side).abs() <= WITHIN && p.abs() <= WITHIN))
        })
        .map(|s| format!("{s:?}"))
        .collect();
    assert!(
        usize::try_from(STATIONS).is_ok_and(|n| n == ellipse.len()) && off.is_empty(),
        "across the slanted cut: {} stations, off {off:#?}",
        ellipse.len()
    );
}

/// AN EDGE WITH NO TWO FACES OF ITS OWN: the seam of a cylinder, its side on both hands, answers no station; and a count
/// of stations is 1 to the most.
#[test]
fn a_seam_answers_no_station_and_a_count_of_stations_is_one_to_the_most() {
    let mut k = Kernel::new();
    k.cylinder(BODY);
    let seam = k.edges(BODY).into_iter().find(|e| e.junction == Junction::Seam).expect("the seam").edge.name;
    let stations = across_edge(&k, BODY, seam);
    assert!(stations.is_empty(), "the seam of a cylinder answered {stations:?}");
    let counts = [0, 1, StationCount::MOST, StationCount::MOST + 1].map(|n| StationCount::of(n).is_some());
    assert_eq!(counts, [false, true, true, false], "the counts of stations taken");
}
