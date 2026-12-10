//! A CHAMFER OF SETS BEVELS EACH SET AT ITS OWN SIZE: a block of 40 x 30 x 10, its top edges bevelled in sets, each
//! set its own size and form, the edges in no set at the chamfer's. Two edges apart take each its own prism off (L d^2
//! / 2 for one leg d, L a b / 2 for two legs a, b, L d^2 tan(angle) / 2 for a leg and an angle), a set of another size
//! another volume - a set is part of what the chamfer remembers by - and a set measured from a face named does too.
//! Two edges at a corner at legs of their own land sound; at a corner of three edges the bevels blend standing back,
//! and mitred they land sound, each edge at its own legs by the exact construction - more off than all at the
//! smaller leg, less than all at the larger (reported behaviour: a mitre of sets
//! was refused). A set too big for its faces is a blend not built, no one leg said. A chain
//! of tangent edges given two sizes is refused, the kernel bevelling such a chain at the size of the edge added first;
//! the chain at one size builds.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChamfer, EdgeChoice, FilletAsk,
    FilletCorner, FilletRadius, FilletSection, Intent, NameId, Question, ReferenceFace, RefusalReason, Validity, Work,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The block with its upright edge at (40, 0) rounded R5: its top front, the arc and its top right edge one chain.
const ROUNDED: u64 = 2;
/// The chamfer.
const OUT: u64 = 3;
/// The length of the block, along x.
const LENGTH: f64 = 40.0;
/// How far a volume may stand from the one worked out, mm^3.
const WITHIN: f64 = 1e-6;
/// The middles of the top front and top back edges of the block.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
const BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };
/// The middle of the top right edge of the block, and of its upright edge at (40, 0).
const RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 10.0 };
const UPRIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 5.0 };
/// The middles of the top front and top right edges of the rounded block, joined by the arc of the rounding.
const CHAIN: [Point3; 2] = [Point3 { x: 17.5, y: 0.0, z: 10.0 }, Point3 { x: 40.0, y: 17.5, z: 10.0 }];

/// The size of one leg `d`.
fn leg(d: f64) -> ChamferSize {
    ChamferSize::Equal { leg: Length::mm(d) }
}

/// The prism one leg `d` takes off an edge of the length of the block.
fn prism(d: f64) -> f64 {
    LENGTH * d * d / 2.0
}

/// The block, and the block with its upright edge at (40, 0) rounded R5.
fn bodies(k: &mut Kernel) {
    let block = block_at(Vec3 { x: LENGTH, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let upright = k.edge(BLOCK, UPRIGHT);
    let rounding = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![upright] },
        radius: FilletRadius::Constant { radius: Length::mm(5.0) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: BLOCK }, rounding, Intent::ChangesFaces)).expect("the rounded block");
}

/// A set of a chamfer: the middles of its edges and its size.
struct Set {
    at: Vec<Point3>,
    size: ChamferSize,
}

/// What a case comes to: the volume taken off, a volume between what the same edges take off all at one leg and all
/// at another, a sound body, a refusal, or a blend not built.
#[derive(Debug, PartialEq)]
enum Outcome {
    Takes(f64),
    Between { low: f64, high: f64 },
    Sound,
    Refused(RefusalReason),
    NotBuilt,
}

/// A chamfer asked: what it is, the body, the middles of its edges, its size, its sets, its corner and what it comes to.
struct Case {
    what: &'static str,
    body: u64,
    at: Vec<Point3>,
    size: ChamferSize,
    sets: Vec<Set>,
    corner: ChamferCorner,
    outcome: Outcome,
}

/// What `case` comes to on the bodies of `k`.
fn outcome(k: &mut Kernel, case: &Case) -> Outcome {
    let edges: Vec<NameId> = case.at.iter().map(|p| k.edge(case.body, *p)).collect();
    let sets = case
        .sets
        .iter()
        .map(|set| EdgeChamfer { edges: set.at.iter().map(|p| k.edge(case.body, *p)).collect(), size: set.size })
        .collect();
    let work = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        size: case.size,
        sets,
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: case.corner,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    let before = k.volume(case.body);
    match k.apply(Ask::on(Lands { body: OUT, from: case.body }, work, Intent::ChangesFaces)) {
        Err(refused) if matches!(refused.reason, RefusalReason::BlendNotBuilt { .. }) => Outcome::NotBuilt,
        Err(refused) => Outcome::Refused(refused.reason),
        Ok(_) => {
            let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
            if !matches!(sound, Answer::Validity(Validity::Sound)) {
                return Outcome::Refused(RefusalReason::BrokenSolid);
            }
            match case.outcome {
                Outcome::Takes(_) | Outcome::Between { .. } => Outcome::Takes(before - k.volume(OUT)),
                Outcome::Sound | Outcome::Refused(_) | Outcome::NotBuilt => Outcome::Sound,
            }
        }
    }
}

/// The cases: the block's top edges in sets of every form, at a corner of two and of three, a set too big, and the chain
/// of the rounded block.
fn cases(top: NameId) -> Vec<Case> {
    let apart = || vec![FRONT, BACK];
    let one = |at: Point3, size: ChamferSize| vec![Set { at: vec![at], size }];
    let two_legs = |from: ReferenceFace| ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(2.0), from };
    let at_angle =
        ChamferSize::LegAndAngle { leg: Length::mm(1.0), angle: Angle::degrees(60.0), from: ReferenceFace::FirstSide };
    let case =
        |what, body, at, size, sets, outcome| Case { what, body, at, size, sets, corner: ChamferCorner::Flat, outcome };
    let three = || vec![FRONT, RIGHT, UPRIGHT];
    vec![
        case(
            "apart, legs 1 and 2",
            BLOCK,
            apart(),
            leg(2.0),
            one(FRONT, leg(1.0)),
            Outcome::Takes(prism(1.0) + prism(2.0)),
        ),
        case("apart, no set", BLOCK, apart(), leg(2.0), Vec::new(), Outcome::Takes(2.0 * prism(2.0))),
        case(
            "apart, legs 3 and 2",
            BLOCK,
            apart(),
            leg(2.0),
            one(FRONT, leg(3.0)),
            Outcome::Takes(prism(3.0) + prism(2.0)),
        ),
        case(
            "a set of two legs",
            BLOCK,
            apart(),
            leg(1.0),
            one(BACK, two_legs(ReferenceFace::FirstSide)),
            Outcome::Takes(prism(1.0) + LENGTH),
        ),
        case(
            "a set of two legs from a face named",
            BLOCK,
            apart(),
            leg(1.0),
            one(BACK, two_legs(ReferenceFace::Face { face: top })),
            Outcome::Takes(prism(1.0) + LENGTH),
        ),
        case(
            "a set of a leg and an angle",
            BLOCK,
            apart(),
            leg(1.0),
            one(BACK, at_angle),
            Outcome::Takes(prism(1.0) + prism(1.0) * Angle::degrees(60.0).to_radians().tan()),
        ),
        case("a corner of two", BLOCK, vec![FRONT, RIGHT], leg(1.0), one(RIGHT, leg(2.0)), Outcome::Sound),
        Case {
            corner: ChamferCorner::Mitre,
            ..case(
                "a corner of three mitred",
                BLOCK,
                three(),
                leg(1.0),
                one(RIGHT, leg(1.5)),
                Outcome::Between { low: 1.0, high: 1.5 },
            )
        },
        Case {
            corner: ChamferCorner::Blend { setback: Length::mm(3.0) },
            ..case("a corner of three blended", BLOCK, three(), leg(1.0), one(RIGHT, leg(1.5)), Outcome::Sound)
        },
        case("a set too big", BLOCK, apart(), leg(1.0), one(BACK, leg(40.0)), Outcome::NotBuilt),
        // a set at the limit of its face: the leg of 10 is the whole height of the back face, 2000 + 20 mm^3
        case(
            "a set at the limit of its face",
            BLOCK,
            apart(),
            leg(1.0),
            one(BACK, leg(10.0)),
            Outcome::Takes(prism(1.0) + prism(10.0)),
        ),
        case(
            "a chain of two sizes",
            ROUNDED,
            CHAIN.to_vec(),
            leg(1.0),
            one(CHAIN[1], leg(2.0)),
            Outcome::Refused(RefusalReason::ChamferSizesAlongOneChain),
        ),
        case("a chain of one size", ROUNDED, CHAIN.to_vec(), leg(1.0), one(CHAIN[1], leg(1.0)), Outcome::Sound),
    ]
}

#[test]
fn a_chamfer_of_sets_bevels_each_set_at_its_own_size_and_refuses_two_sizes_on_one_chain() {
    let mut k = Kernel::new();
    bodies(&mut k);
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 20.0, y: 15.0, z: 10.0 });
    let mut faults = Vec::new();
    for case in cases(top) {
        let came = outcome(&mut k, &case);
        let right = match (&came, &case.outcome) {
            (Outcome::Takes(got), Outcome::Takes(want)) => (got - want).abs() < WITHIN,
            (Outcome::Takes(got), Outcome::Between { low, high }) => {
                // the same edges with no set, all at the one leg and all at the other
                let all_at = |k: &mut Kernel, d: f64| {
                    let alone = Case {
                        what: case.what,
                        body: case.body,
                        at: case.at.clone(),
                        size: leg(d),
                        sets: Vec::new(),
                        corner: case.corner,
                        outcome: Outcome::Takes(0.0),
                    };
                    outcome(k, &alone)
                };
                match (all_at(&mut k, *low), all_at(&mut k, *high)) {
                    (Outcome::Takes(least), Outcome::Takes(most)) => least + WITHIN < *got && *got + WITHIN < most,
                    (least, most) => {
                        faults.push(format!("{}: all at one leg {least:?}, all at the other {most:?}", case.what));
                        false
                    }
                }
            }
            (got, want) => got == want,
        };
        if !right {
            faults.push(format!("{}: {came:?}, not {:?}", case.what, case.outcome));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
