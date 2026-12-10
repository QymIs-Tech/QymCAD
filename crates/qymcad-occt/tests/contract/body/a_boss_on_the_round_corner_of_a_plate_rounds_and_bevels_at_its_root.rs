//! A BOSS ON THE ROUND CORNER OF A PLATE ROUNDS AND BEVELS AT ITS ROOT, the part `examples/test_fillet_new.qcad` built
//! again: a plate 5 thick whose outline is three circles R5 about (0, 30), (-15, 0), (15, 0) joined by the lines
//! touching them, and a boss R5 10 high united on each corner about the same centre. The wall of a boss and the round
//! corner of the plate under it are one cylinder; the edge where each boss meets the top of the plate is an arc whose
//! ends stand where that cylinder runs on, tangent, into the flat sides of the plate. The union stays within the
//! tolerance held; the roots round at R0.5 to R3 and bevel at 0.5 to 2, and the part shells 2 from the top of each
//! boss, the part turned every 30 deg about the origin so that the seams of the bosses stand on every share of their
//! roots, the body sound, a rounding kept on its edge running out along the top edges of the sides tangent to it, a
//! bevel ending against them.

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

/// A blend of the roots, or a shell, and what it is told by; the volume a bevel of the concave roots adds, where it is
/// worked out, or the row its body is to hold the volume of.
struct Blend {
    name: &'static str,
    work: Work,
    added: Option<f64>,
    like: Like,
}

/// The row a blend's body is to hold the volume of: none, or the rounding of the roots at the same radius - a rounding
/// by its chord R sqrt 2 across the right angle of a root is that rounding, and so is one whose corners stand back,
/// the roots meeting at no corner of three.
#[derive(Clone, Copy)]
enum Like {
    Own,
    Row { at: usize },
}

/// How far two volumes a root's roundings come to may stand apart, mm^3: the same rounding built two ways, the faces
/// where it runs out along the top edge of a side laid within 0.008 mm of the envelope of the balls each time - a
/// rounding by its chord stands up to 0.0103 off the row `rounded` at R1, turned 0 deg.
const LIKE_WITHIN: f64 = 0.02;

/// How far the volume a bevel adds may stand off the one worked out, mm^3: the sum integrated by Simpson's rule.
const ADDED_WITHIN: f64 = 0.05;

/// One kind of bevel of the roots: its size, whether every root is turned, its corner, and the volume it adds - a
/// bevel of legs a on the top and b on the boss, ended against the sides of the plate, adds at each root
/// `int_5^(5+a) b (1 - (rho - 5)/a) rho (pi + theta - 2 acos(5/rho)) d rho`, theta the angle of the corner (63.435,
/// 63.435, 53.130 deg).
struct Bevel {
    name: &'static str,
    size: ChamferSize,
    turned: Turned,
    corner: qymcad_kernel_port::ChamferCorner,
    added: f64,
}

/// Whether every root of a bevel is turned, its first leg on the other face.
#[derive(Clone, Copy)]
enum Turned {
    None,
    Every,
}

/// The kinds of bevel of the roots, a corner of no three edges: a mitre and a blend come out as the flat corner.
fn bevels() -> Vec<Bevel> {
    let leg = |mm: f64| Length::mm(mm);
    let first = qymcad_kernel_port::ReferenceFace::FirstSide;
    let second = qymcad_kernel_port::ReferenceFace::SecondSide;
    let flat = qymcad_kernel_port::ChamferCorner::Flat;
    let angle = Angle::degrees(60.0);
    vec![
        Bevel {
            name: "equal 0.5",
            size: ChamferSize::Equal { leg: leg(0.5) },
            turned: Turned::None,
            corner: flat,
            added: 7.19930,
        },
        Bevel {
            name: "equal 1",
            size: ChamferSize::Equal { leg: leg(1.0) },
            turned: Turned::None,
            corner: flat,
            added: 28.20442,
        },
        Bevel {
            name: "equal 2",
            size: ChamferSize::Equal { leg: leg(2.0) },
            turned: Turned::None,
            corner: flat,
            added: 111.07926,
        },
        Bevel {
            name: "two legs 1 and 2 from the top",
            size: ChamferSize::TwoLegs { first: leg(1.0), second: leg(2.0), from: first },
            turned: Turned::None,
            corner: flat,
            added: 56.40884,
        },
        Bevel {
            name: "two legs 1 and 2 from the boss",
            size: ChamferSize::TwoLegs { first: leg(1.0), second: leg(2.0), from: second },
            turned: Turned::None,
            corner: flat,
            added: 55.53963,
        },
        Bevel {
            name: "two legs 1 and 2 from the top, every root turned",
            size: ChamferSize::TwoLegs { first: leg(1.0), second: leg(2.0), from: first },
            turned: Turned::Every,
            corner: flat,
            added: 55.53963,
        },
        Bevel {
            name: "a leg 1 at 60 deg from the top",
            size: ChamferSize::LegAndAngle { leg: leg(1.0), angle, from: first },
            turned: Turned::None,
            corner: flat,
            added: 48.85149,
        },
        Bevel {
            name: "a leg 1 at 60 deg from the boss",
            size: ChamferSize::LegAndAngle { leg: leg(1.0), angle, from: second },
            turned: Turned::None,
            corner: flat,
            added: 48.20904,
        },
        Bevel {
            name: "equal 1 mitred",
            size: ChamferSize::Equal { leg: leg(1.0) },
            turned: Turned::None,
            corner: qymcad_kernel_port::ChamferCorner::Mitre,
            added: 28.20442,
        },
        Bevel {
            name: "equal 1 blended set back 2",
            size: ChamferSize::Equal { leg: leg(1.0) },
            turned: Turned::None,
            corner: qymcad_kernel_port::ChamferCorner::Blend { setback: leg(2.0) },
            added: 28.20442,
        },
    ]
}

/// The blends of the roots `edges` of the part turned with its corners at `centres`, and the shells from the top of
/// each boss.
fn blends_of(k: &Kernel, edges: &[NameId], centres: &[Point2; 3]) -> Vec<Blend> {
    let mut blends = Vec::new();
    let rounding = |radius: FilletRadius, corner: qymcad_kernel_port::FilletCorner| {
        Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: edges.to_vec() },
            radius,
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        })
    };
    for radius in [0.5, 1.0, 2.0, 3.0] {
        let at = blends.len();
        let ball = qymcad_kernel_port::FilletCorner::Ball;
        blends.push(Blend {
            name: "rounded",
            added: None,
            like: Like::Own,
            work: rounding(FilletRadius::Constant { radius: Length::mm(radius) }, ball),
        });
        blends.push(Blend {
            name: "rounded by its chord",
            added: None,
            like: Like::Row { at },
            work: rounding(FilletRadius::Chord { width: Length::mm(radius * std::f64::consts::SQRT_2) }, ball),
        });
        blends.push(Blend {
            name: "rounded, its corners set back 2",
            added: None,
            like: Like::Row { at },
            work: rounding(
                FilletRadius::Constant { radius: Length::mm(radius) },
                qymcad_kernel_port::FilletCorner::Setback { distance: Length::mm(2.0) },
            ),
        });
    }
    for bevel in bevels() {
        let turned = match bevel.turned {
            Turned::None => Vec::new(),
            Turned::Every => edges.to_vec(),
        };
        blends.push(Blend {
            name: bevel.name,
            work: Work::Chamfer(ChamferAsk {
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: edges.to_vec() },
                size: bevel.size,
                sets: Vec::new(),
                turned,
                chain: qymcad_kernel_port::ChainReach::Tangent,
                corner: bevel.corner,
                partial: qymcad_kernel_port::FilletPartial::Whole,
                spans: Vec::new(),
            }),
            added: Some(bevel.added),
            like: Like::Own,
        });
    }
    // and the part shelled 2 from the top of each boss in turn
    for centre in centres {
        let top = k.face(BOSSED[2], Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: centre.x, y: centre.y, z: 10.0 });
        blends.push(Blend {
            name: "shelled 2 from the top of a boss",
            added: None,
            like: Like::Own,
            work: Work::Shell(ShellAsk {
                reach: qymcad_kernel_port::ChainReach::Asked,
                thickness: Length::mm(2.0),
                side: ShellSide::Inward,
                open: vec![top],
            }),
        });
    }
    blends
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
    let blends = blends_of(&k, &edges, &centres);
    let bossed = k.volume(BOSSED[2]);
    let mut volumes: Vec<Option<f64>> = Vec::new();
    for (at, Blend { name, work, added, like }) in blends.into_iter().enumerate() {
        volumes.push(None);
        match k.apply(Ask::on(Lands { body: OUT, from: BOSSED[2] }, work, Intent::ChangesFaces)) {
            Err(refused) => faults.push(format!("{name} #{at}: refused {:?}; noted {:?}", refused.reason, k.notes())),
            Ok(landed) => {
                let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
                if !matches!(sound, Answer::Validity(Validity::Sound)) || !landed.notes.is_empty() {
                    faults.push(format!("{name} #{at}: {sound:?}, notes {:?}", landed.notes));
                }
                let got = k.volume(OUT) - bossed;
                if added.is_some_and(|want| (got - want).abs() > ADDED_WITHIN) {
                    faults.push(format!("{name} #{at}: added {got:.5} mm^3, not {added:?}"));
                }
                if let Like::Row { at: row } = like
                    && let Some(Some(want)) = volumes.get(row)
                    && (got - want).abs() > LIKE_WITHIN
                {
                    faults.push(format!("{name} #{at}: added {got:.5} mm^3, not the {want:.5} of row #{row}"));
                }
                if let Some(slot) = volumes.get_mut(at) {
                    *slot = Some(got);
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
