//! A BEVEL TURNED ON AN EDGE LAYS ITS FIRST LEG ON THE OTHER FACE of the edge, whatever way the bevel is built: the top
//! front edge of a block of 40 x 30 x 10, bevelled by legs 1 and 3 from its first side (the top, by the axes), leans
//! its bevel across from (y 1, z 10) to (y 0, z 7) - a normal of (0, -3, 1) / sqrt 10 - and turned, from (y 3, z 10) to
//! (y 0, z 9) - a normal of (0, -1, 3) / sqrt 10; the volume is the same either way. So it leans bevelled alone, in a
//! set of a size of its own, by a leg and an angle (1 at 60 deg: the leg on the first face, the bevel at 60 deg to
//! it), and mitred at the corner of three edges (40, 0, 10). One leg turned is the same bevel.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChamfer, EdgeChoice, Intent,
    NameId, Question, ReferenceFace, Work,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The bevel.
const OUT: u64 = 2;
/// The middle of the top front edge of the block.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The middles of the top right and the front right edges, meeting the top front at the corner (40, 0, 10).
const RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 10.0 };
const UPRIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 5.0 };
/// How near the normal of a bevel stands to the one worked out.
const WITHIN: f64 = 1e-6;

/// How a case is bevelled.
#[derive(Clone, Copy, Debug)]
enum Built {
    /// The chamfer's size alone.
    Alone,
    /// The top front edge in a set of a size of its own, the same legs.
    InASet,
    /// Mitred at the corner of three edges.
    Mitred,
}

/// Which way the top front edge of a case lies.
#[derive(Clone, Copy, Debug)]
enum Turn {
    /// As the side asked names its legs.
    AsAsked,
    /// Turned: the first leg on the other face.
    Turned,
}

/// A case: its words, its size, how it is built, which way the top front edge lies, and the Z of the normal of its
/// bevel worked out.
struct Case {
    what: &'static str,
    size: ChamferSize,
    built: Built,
    turn: Turn,
    lean: f64,
}

/// The Z of the normal of the bevel of the top front edge of `body`: the face looking forward and up.
fn lean_of(k: &Kernel, body: u64) -> Option<f64> {
    k.faces(body).into_iter().map(|f| f.normal.get()).find(|n| n.y < -0.1 && n.z > 0.1).map(|n| n.z)
}

#[test]
fn a_bevel_turned_on_an_edge_lays_its_first_leg_on_the_other_face_whatever_builds_it() {
    let two = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };
    let angled =
        ChamferSize::LegAndAngle { leg: Length::mm(1.0), angle: Angle::degrees(60.0), from: ReferenceFace::FirstSide };
    let one = ChamferSize::Equal { leg: Length::mm(2.0) };
    let ten = 10.0_f64.sqrt();
    // a leg of 1 on the top at 60 deg to it: the bevel rises 60 deg from the top; turned, from the front
    let at_sixty = (60.0_f64).to_radians();
    let case = |what, size, built, turn, lean| Case { what, size, built, turn, lean };
    let cases = vec![
        case("two legs alone", two, Built::Alone, Turn::AsAsked, 1.0 / ten),
        case("two legs alone, turned", two, Built::Alone, Turn::Turned, 3.0 / ten),
        case("two legs in a set", two, Built::InASet, Turn::AsAsked, 1.0 / ten),
        case("two legs in a set, turned", two, Built::InASet, Turn::Turned, 3.0 / ten),
        case("two legs mitred", two, Built::Mitred, Turn::AsAsked, 1.0 / ten),
        case("two legs mitred, turned", two, Built::Mitred, Turn::Turned, 3.0 / ten),
        case("a leg and an angle", angled, Built::Alone, Turn::AsAsked, at_sixty.cos()),
        case("a leg and an angle, turned", angled, Built::Alone, Turn::Turned, at_sixty.sin()),
        case("one leg", one, Built::Alone, Turn::AsAsked, std::f64::consts::FRAC_1_SQRT_2),
        case("one leg, turned", one, Built::Alone, Turn::Turned, std::f64::consts::FRAC_1_SQRT_2),
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut k = Kernel::new();
        let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
        k.apply(Ask::new_body(BLOCK, block)).expect("the block");
        let front = k.edge(BLOCK, FRONT);
        let mut edges: Vec<NameId> = vec![front];
        if matches!(case.built, Built::Mitred) {
            edges.extend([k.edge(BLOCK, RIGHT), k.edge(BLOCK, UPRIGHT)]);
        }
        let sets = match case.built {
            Built::InASet => vec![EdgeChamfer { edges: vec![front], size: case.size }],
            Built::Alone | Built::Mitred => Vec::new(),
        };
        let work = Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges },
            size: case.size,
            sets,
            turned: match case.turn {
                Turn::AsAsked => Vec::new(),
                Turn::Turned => vec![front],
            },
            chain: ChainReach::Tangent,
            corner: if matches!(case.built, Built::Mitred) { ChamferCorner::Mitre } else { ChamferCorner::Flat },
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        });
        match k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces)) {
            Err(refused) => faults.push(format!("{}: refused {:?}", case.what, refused.reason)),
            Ok(_) => match lean_of(&k, OUT) {
                Some(lean) if (lean - case.lean).abs() <= WITHIN => {}
                got => faults.push(format!("{}: the bevel leans {got:?}, not {}", case.what, case.lean)),
            },
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A bevel asked of one kernel: the body it lands as, the edges turned, and the Z of the normal of its bevel.
struct Asked {
    body: u64,
    turned: Vec<NameId>,
    lean: f64,
}

/// One kernel bevels the block as asked and then turned, the same edge and legs: the second is built again, not taken
/// from what the kernel holds of the first - a bevel turned is another ask.
#[test]
fn a_bevel_turned_after_the_same_bevel_as_asked_is_built_again_and_leans_the_other_way() {
    let two = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };
    let ten = 10.0_f64.sqrt();
    let mut k = Kernel::new();
    let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let front = k.edge(BLOCK, FRONT);
    let mut faults = Vec::new();
    let asks = [
        Asked { body: OUT, turned: Vec::new(), lean: 1.0 / ten },
        Asked { body: OUT + 1, turned: vec![front], lean: 3.0 / ten },
    ];
    for Asked { body, turned, lean } in asks {
        let work = Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![front] },
            size: two,
            sets: Vec::new(),
            turned,
            chain: ChainReach::Tangent,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        });
        match k.apply(Ask::on(Lands { body, from: BLOCK }, work, Intent::ChangesFaces)) {
            Err(refused) => faults.push(format!("body {body}: refused {:?}", refused.reason)),
            Ok(_) => match lean_of(&k, body) {
                Some(got) if (got - lean).abs() <= WITHIN => {}
                got => faults.push(format!("body {body}: the bevel leans {got:?}, not {lean}")),
            },
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A row of the question of the first legs: the size, whether the edge stands in a set, which way it lies, and the
/// direction from its middle into the face of its first leg - none for one leg.
struct LegCase {
    what: &'static str,
    size: ChamferSize,
    built: Built,
    turn: Turn,
    into: Option<Vec3>,
}

/// THE KERNEL SAYS WHERE THE FIRST LEG GOES AS IT BUILDS IT: of the top front edge of the block, bevelled from its
/// first side, the face of the first leg is the top - from the middle of the edge into it is +Y - and turned the front,
/// -Z; alone or in a set, two legs or a leg and an angle; an edge of one leg has no first leg and no row. The bevel the
/// build lays leans the same way (the cases above).
#[test]
fn the_kernel_says_the_face_of_the_first_leg_of_each_edge_as_its_build_lays_it() {
    let two = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };
    let angled =
        ChamferSize::LegAndAngle { leg: Length::mm(1.0), angle: Angle::degrees(60.0), from: ReferenceFace::FirstSide };
    let one = ChamferSize::Equal { leg: Length::mm(2.0) };
    let top = Some(Vec3 { x: 0.0, y: 1.0, z: 0.0 });
    let front = Some(Vec3 { x: 0.0, y: 0.0, z: -1.0 });
    let case = |what, size, built, turn, into| LegCase { what, size, built, turn, into };
    let cases = vec![
        case("two legs", two, Built::Alone, Turn::AsAsked, top),
        case("two legs, turned", two, Built::Alone, Turn::Turned, front),
        case("two legs in a set", two, Built::InASet, Turn::AsAsked, top),
        case("two legs in a set, turned", two, Built::InASet, Turn::Turned, front),
        case("a leg and an angle", angled, Built::Alone, Turn::AsAsked, top),
        case("a leg and an angle, turned", angled, Built::Alone, Turn::Turned, front),
        case("one leg", one, Built::Alone, Turn::AsAsked, None),
        case("one leg, turned", one, Built::Alone, Turn::Turned, None),
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut k = Kernel::new();
        let block = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
        k.apply(Ask::new_body(BLOCK, block)).expect("the block");
        let edge = k.edge(BLOCK, FRONT);
        // in a set the chamfer's own size is one leg: the edge takes the size of its set
        let sets = match case.built {
            Built::InASet => vec![EdgeChamfer { edges: vec![edge], size: case.size }],
            Built::Alone | Built::Mitred => Vec::new(),
        };
        let size = if sets.is_empty() { case.size } else { one };
        let turned = match case.turn {
            Turn::AsAsked => Vec::new(),
            Turn::Turned => vec![edge],
        };
        let ask = ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            size,
            sets,
            turned,
            chain: ChainReach::Tangent,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        };
        let question = Question::ChamferLegs { body: BodyKey::from_bits(BLOCK), ask };
        let Answer::ChamferLegs(rows) = k.ask(&question) else {
            faults.push(format!("{}: not answered with legs", case.what));
            continue;
        };
        let got: Vec<Vec3> = rows.iter().filter(|row| row.edge == edge).map(|row| row.into.get()).collect();
        let held = match (&case.into, got.as_slice()) {
            (None, []) => true,
            (Some(want), [one]) => (*one - *want).length() <= WITHIN,
            (Some(_) | None, _) => false,
        };
        if !held {
            faults.push(format!("{}: into {got:?}, not {:?}", case.what, case.into));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
