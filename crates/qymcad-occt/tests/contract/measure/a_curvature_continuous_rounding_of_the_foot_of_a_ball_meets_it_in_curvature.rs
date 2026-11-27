//! A CURVATURE CONTINUOUS ROUNDING OF THE FOOT OF A BALL MEETS IT IN CURVATURE: a ball R10 standing on a plate [-20,
//! 20]^2 x [-15, 0] at (9, 0, 0), united, the circle of its foot rounded R2 with a section continuous in curvature -
//! along every line where the rounding meets the ball or the plate the two faces bend alike across it, within 1e-2 of
//! 1/R (|dk| R measured 4e-8 .. 1.3e-5). The control: rounded by a circle, the rounding meets the ball with a jump of
//! curvature of some 1.2/R. A guard: it holds before any change of the kernel. The foot is two edges, and the rounding
//! two pieces along it: the lines across it where they join are no line it meets the ball or the plate on, and are not
//! read (the pieces bend along the foot 0.103/R apart there, rounded by a circle 0.159/R).

use qymcad_kernel_port::{
    Answer, BodyKey, Combine, EdgeChoice, FilletAsk, FilletRadius, FilletSection, Intent, Junction, PrimitiveAsk,
    PrimitiveShape, Question, StationCount, Work,
};
use qymcad_math::{Length, Placement, Point3, Relative, Vec3, tol};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The radius of the rounding of the foot, mm.
const R: f64 = 2.0;
/// The stations along a line, and those away from its ends where the jump is read.
const STATIONS: u32 = 200;
const AWAY: usize = 10;

/// The centre of the ball and its radius, mm.
const BALL: Point3 = Point3 { x: 9.0, y: 0.0, z: 0.0 };
const BALL_RADIUS: f64 = 10.0;

/// Whether a line whose middle stands at `p` is one the rounding meets the plate on (in its top) or the ball on.
fn meets_ball_or_plate(p: Point3) -> bool {
    let off_centre = Vec3 { x: p.x - BALL.x, y: p.y - BALL.y, z: p.z - BALL.z }.length();
    p.z.abs() < tol::SAME_POINT.mm || (off_centre - BALL_RADIUS).abs() < tol::SAME_POINT.mm
}

/// The worst jump of curvature, times R, across any smooth line where the foot rounded with `section` meets the ball or
/// the plate.
fn worst_jump(section: FilletSection) -> f64 {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(
        1,
        block_at(Vec3 { x: 40.0, y: 40.0, z: 15.0 }, Point3 { x: -20.0, y: -20.0, z: -15.0 }, Combine::NewBody),
    ))
    .expect("the plate");
    let ball = PrimitiveShape::Sphere { radius: Length::mm(BALL_RADIUS) };
    let placement = Placement::shift(Vec3 { x: BALL.x, y: BALL.y, z: BALL.z });
    let united = Work::Primitive(PrimitiveAsk { shape: ball, placement, combine: Combine::Add });
    k.apply(Ask::on(Lands { body: 2, from: 1 }, united, Intent::AddsVolume)).expect("the ball");
    let feet: Vec<_> = k
        .edges(2)
        .into_iter()
        .filter(|e| {
            e.edge.middle.z.abs() < tol::SAME_POINT.mm
                && ((e.edge.middle.x - BALL.x).hypot(e.edge.middle.y) - BALL_RADIUS).abs() < tol::SAME_POINT.mm
        })
        .map(|e| e.edge.name)
        .collect();
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: feet },
        radius: FilletRadius::Constant { radius: Length::mm(R) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section,
    });
    k.apply(Ask::on(Lands { body: 3, from: 2 }, work, Intent::ChangesFaces)).expect("the foot rounded");
    let stations = StationCount::of(STATIONS).expect("a count of stations");
    let mut worst = 0.0f64;
    for edge in k.edges(3).into_iter().filter(|e| e.junction == Junction::Smooth && meets_ball_or_plate(e.edge.middle))
    {
        let answer = k.ask(&Question::EdgeCurvature { body: BodyKey::from_bits(3), edge: edge.edge.name, stations });
        let Answer::EdgeCurvature(read) = answer else { continue };
        let inner = read.len().saturating_sub(AWAY);
        for station in read.iter().take(inner).skip(AWAY) {
            worst = worst.max((station.first.curvature - station.second.curvature).abs() * R);
        }
    }
    worst
}

#[test]
fn a_curvature_continuous_rounding_of_the_foot_of_a_ball_meets_it_in_curvature_and_a_circular_one_does_not() {
    let g2 = worst_jump(FilletSection::CurvatureContinuous { weight: Relative::of(1.0) });
    let circle = worst_jump(FilletSection::Circular);
    assert!(g2 <= 1e-2 && circle >= 0.5, "the worst jump times R: {g2} curvature continuous, {circle} circular");
}
