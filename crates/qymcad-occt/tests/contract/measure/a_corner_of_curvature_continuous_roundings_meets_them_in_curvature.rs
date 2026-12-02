//! A CORNER OF CURVATURE CONTINUOUS ROUNDINGS MEETS THEM IN CURVATURE: the three edges of a block of 20 at its corner
//! (20, 20, 20) rounded R2 with a section continuous in curvature, the corner as the roundings meet there and set back
//! 3 - across every smooth line of the corner (the borders of its pieces with the roundings and the planes, and the
//! seams between the pieces) the two faces bend alike: the jump of curvature within 1.5e-2 of 1/R where the corner is
//! not set back and 3.5e-2 where it is, at 200 stations from 5 to 95 % of each line. Reported behaviour: the corner
//! was a patch held in tangency alone, its curvature 813/R off a rounding beside it where it is not set back and 0.6/R
//! off the planes where it is.

use qymcad_kernel_port::{
    Answer, BodyKey, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent, Junction, Question,
    StationCount, Work,
};
use qymcad_math::{Length, Point3, Relative, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The radius of the roundings, mm.
const R: f64 = 2.0;
/// The stations along a line, and those away from its ends where the jump is not read (5 %).
const STATIONS: u32 = 200;
const AWAY: usize = 10;
/// The corner of the block.
const CORNER: Point3 = Point3 { x: 20.0, y: 20.0, z: 20.0 };

/// How the corner is laid, and the most its lines may jump in curvature times R.
#[derive(Clone, Copy, Debug)]
struct Case {
    corner: FilletCorner,
    within: f64,
}

/// The worst jump of curvature times R across the smooth lines of the corner, and how many such lines were read.
struct Jumps {
    worst: f64,
    read: usize,
}

/// The jumps of the corner laid as `case` says.
fn worst_jump(case: Case) -> Jumps {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(
        1,
        block_at(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody),
    ))
    .expect("the block");
    let at_corner = |p: Point3| {
        let d = Vec3 { x: p.x - CORNER.x, y: p.y - CORNER.y, z: p.z - CORNER.z };
        d.length()
    };
    let edges: Vec<_> = k
        .edges(1)
        .into_iter()
        .filter(|e| (at_corner(e.edge.middle) - 10.0).abs() < 1e-6)
        .map(|e| e.edge.name)
        .collect();
    assert_eq!(edges.len(), 3, "the three edges at the corner");
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::Constant { radius: Length::mm(R) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: case.corner,
        section: FilletSection::CurvatureContinuous { weight: Relative::of(1.0) },
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: 2, from: 1 }, work, Intent::ChangesFaces)).expect("the corner rounded");
    let stations = StationCount::of(STATIONS).expect("a count of stations");
    let mut worst = 0.0_f64;
    let mut read = 0;
    for edge in k.edges(2).into_iter().filter(|e| e.junction == Junction::Smooth) {
        // the lines of the corner stand within its reach of the vertex: a rounding's own lines run 20 long
        if at_corner(edge.edge.middle) > 3.0 * R + 3.0 {
            continue;
        }
        let answer = k.ask(&Question::EdgeCurvature { body: BodyKey::from_bits(2), edge: edge.edge.name, stations });
        let Answer::EdgeCurvature(along) = answer else { continue };
        read += 1;
        let inner = along.len().saturating_sub(AWAY);
        for station in along.iter().take(inner).skip(AWAY) {
            worst = worst.max((station.first.curvature - station.second.curvature).abs() * R);
        }
    }
    Jumps { worst, read }
}

#[test]
fn a_corner_of_curvature_continuous_roundings_meets_them_in_curvature() {
    let cases = [
        Case { corner: FilletCorner::Ball, within: 1.5e-2 },
        Case { corner: FilletCorner::Setback { distance: Length::mm(3.0) }, within: 3.5e-2 },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let jumps = worst_jump(case);
        // the borders of three pieces at least, and their seams
        if jumps.read < 6 || jumps.worst > case.within {
            faults.push(format!("{case:?}: {} lines read, the worst jump times R {}", jumps.read, jumps.worst));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
