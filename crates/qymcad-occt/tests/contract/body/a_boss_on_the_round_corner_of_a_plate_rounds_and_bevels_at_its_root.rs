//! A BOSS ON THE ROUND CORNER OF A PLATE ROUNDS AND BEVELS AT ITS ROOT, the part `examples/test_fillet_new.qcad` built
//! again: a plate 5 thick whose outline is three circles R5 about (0, 30), (-15, 0), (15, 0) joined by the lines
//! touching them, and a boss R5 10 high united on each corner about the same centre. The wall of a boss and the round
//! corner of the plate under it are one cylinder; the edge where each boss meets the top of the plate is an arc whose
//! ends stand where that cylinder runs on, tangent, into the flat sides of the plate. The union stays within the
//! tolerance held; the roots round at R0.5 to R3 and bevel at 0.5 to 2, and the part shells 2 from the top of each boss,
//! the part turned every 30 deg about the origin so that the seams of the bosses stand on every share of their roots,
//! the body sound, the blend ending against the sides.

use std::f64::consts::TAU;

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Arc2, Curve, Map2, Segment2, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, ChamferAsk, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, NameId, PrismAsk,
    PrismReach, Profiles, Question, ShellAsk, ShellSide, ToolEnds, ToolSpan, Validity, Work,
};
use qymcad_math::{Angle, Frame3, Length, Point2, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The plate, then the plate with each boss.
const PLATE: u64 = 1;
const BOSSED: [u64; 3] = [2, 3, 4];
/// The blend.
const OUT: u64 = 9;
/// The radius of the corners and of the bosses.
const R: f64 = 5.0;
/// The centres of the corners, counterclockwise, the part not turned.
const CENTRES: [Point2; 3] = [Point2 { x: -15.0, y: 0.0 }, Point2 { x: 15.0, y: 0.0 }, Point2 { x: 0.0, y: 30.0 }];

/// The centres of the corners of the part turned by `turn` about the origin: the circles of the bosses start along X
/// whatever the turn, so the seams of their walls stand elsewhere on the roots at every turn.
fn centres(turn: Angle) -> [Point2; 3] {
    let map = Map2::turn(Point2 { x: 0.0, y: 0.0 }, turn);
    CENTRES.map(|c| map.point(c))
}

/// The outline of the plate: the line touching each two corners on the outside, then the arc of the next corner.
fn outline(centres: &[Point2; 3]) -> ProfileWire {
    let normal = |i: usize| {
        let a = centres[i];
        let b = centres[(i + 1) % 3];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = dx.hypot(dy);
        Point2 { x: dy / len, y: -dx / len }
    };
    let mut curves = Vec::new();
    for i in 0..3 {
        let n = normal(i);
        let a = centres[i];
        let b = centres[(i + 1) % 3];
        curves.push(Curve::Line(Segment2 {
            from: Point2 { x: a.x + R * n.x, y: a.y + R * n.y },
            to: Point2 { x: b.x + R * n.x, y: b.y + R * n.y },
        }));
        let next = normal((i + 1) % 3);
        let start = n.y.atan2(n.x);
        let sweep = (next.y.atan2(next.x) - start).rem_euclid(TAU);
        curves.push(Curve::Round(Arc2 {
            centre: b,
            radius: R,
            start: Angle::radians(start),
            sweep: Sweep::Part(Angle::radians(sweep)),
        }));
    }
    encode_curves(&curves)
}

/// The part built in `k`: the plate, and the bosses united on it one after the other.
fn part(k: &mut Kernel, centres: &[Point2; 3]) {
    let plate = Work::Prism(PrismAsk {
        profiles: Profiles { plane: Frame3::WORLD, regions: vec![outline(centres)] },
        reach: PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(5.0), ends: ToolEnds::Kept }),
        combine: Combine::NewBody,
    });
    k.apply(Ask::new_body(PLATE, plate)).expect("the plate");
    // each boss the circle of its corner pushed 10 up, as a sketch on the plane of the plate pushes it
    let mut from = PLATE;
    for (centre, body) in centres.iter().zip(BOSSED) {
        let circle = encode_curves(&[Curve::Round(Arc2 {
            centre: *centre,
            radius: R,
            start: Angle::radians(0.0),
            sweep: Sweep::Whole,
        })]);
        let boss = Work::Prism(PrismAsk {
            profiles: Profiles { plane: Frame3::WORLD, regions: vec![circle] },
            reach: PrismReach::Span(ToolSpan {
                start: Length::mm(0.0),
                length: Length::mm(10.0),
                ends: ToolEnds::Kept,
            }),
            combine: Combine::Add,
        });
        k.apply(Ask::on(Lands { body, from }, boss, Intent::AddsVolume)).expect("a boss");
        from = body;
    }
}

/// The edges where the bosses meet the top of the plate: round, at z = 5, 5 from a centre.
fn roots(k: &Kernel, centres: &[Point2; 3]) -> Vec<NameId> {
    k.edges(BOSSED[2])
        .into_iter()
        .filter(|e| {
            let m = e.edge.middle;
            (m.z - 5.0).abs() < 1e-6
                && e.junction.is_sharp()
                && centres.iter().any(|c| ((m.x - c.x).hypot(m.y - c.y) - R).abs() < 1e-6)
        })
        .map(|e| e.edge.name)
        .collect()
}

/// A blend of the roots, or a shell, and what it is told by.
struct Blend {
    name: &'static str,
    work: Work,
}

/// What went wrong with the part turned by `turn`: none when every body is held and every blend and shell sound.
fn faults_of(turn: Angle) -> Vec<String> {
    let centres = centres(turn);
    let mut k = Kernel::new();
    part(&mut k, &centres);
    let mut faults = Vec::new();
    for body in [PLATE, BOSSED[0], BOSSED[1], BOSSED[2]] {
        let tolerance = k.ask(&Question::Tolerance { body: BodyKey::from_bits(body) });
        let volume = k.volume(body);
        if !matches!(tolerance, Answer::Tolerance(t) if t.mm <= qymcad_math::tol::HELD.mm) {
            faults.push(format!("body {body}: {volume} mm^3, tolerance {tolerance:?}"));
        }
    }
    let edges = roots(&k, &centres);
    // a root may come in two pieces where the seam of its cylinder crosses it
    if edges.len() < 3 {
        faults.push(format!("{} edges where the bosses meet the plate, not 3 or more", edges.len()));
    }
    let mut blends = Vec::new();
    for radius in [0.5, 1.0, 2.0, 3.0] {
        blends.push(Blend {
            name: "rounded",
            work: Work::Fillet(FilletAsk {
                spans: Vec::new(),
                partial: qymcad_kernel_port::FilletPartial::Whole,
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: edges.clone() },
                radius: FilletRadius::Constant { radius: Length::mm(radius) },
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::FilletCorner::Ball,
                section: qymcad_kernel_port::FilletSection::Circular,
            }),
        });
    }
    for leg in [0.5, 1.0, 2.0] {
        blends.push(Blend {
            name: "bevelled",
            work: Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: edges.clone() },
                size: ChamferSize::Equal { leg: Length::mm(leg) },
                sets: Vec::new(),
                turned: Vec::new(),
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: qymcad_kernel_port::ChamferCorner::Flat,
            }),
        });
    }
    // and the part shelled 2 from the top of each boss in turn
    for centre in centres {
        let top = k.face(BOSSED[2], Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: centre.x, y: centre.y, z: 10.0 });
        blends.push(Blend {
            name: "shelled 2 from the top of a boss",
            work: Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: Length::mm(2.0),
                side: ShellSide::Inward,
                open: vec![top],
            }),
        });
    }
    for (at, Blend { name, work }) in blends.into_iter().enumerate() {
        match k.apply(Ask::on(Lands { body: OUT, from: BOSSED[2] }, work, Intent::ChangesFaces)) {
            Err(refused) => faults.push(format!("{name} #{at}: refused {:?}; noted {:?}", refused.reason, k.notes())),
            Ok(landed) => {
                let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
                if !matches!(sound, Answer::Validity(Validity::Sound)) || !landed.notes.is_empty() {
                    faults.push(format!("{name} #{at}: {sound:?}, notes {:?}", landed.notes));
                }
            }
        }
    }
    faults.into_iter().map(|f| format!("turned {:.0} deg: {f}", turn.to_degrees())).collect()
}

#[test]
fn a_boss_on_the_round_corner_of_a_plate_is_one_face_with_it_rounds_and_bevels_at_its_root_and_shells() {
    // the part turned every 30 deg: the seams of the bosses on every share of their roots
    let faults: Vec<String> = (0..12_u32).flat_map(|i| faults_of(Angle::degrees(30.0 * f64::from(i)))).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}
