//! EVERY CLASS OF BODY SHELLS SOUND OR IS REFUSED IN WORDS: a table of the bodies a shell meets - a block of 20 with
//! every edge rounded R2 (cylinders and corner balls), bevelled 2 (planes, corners of three), bevelled by two legs 1
//! and 2 (unequal bevels meeting at corners), rounded R2 by the curve continuous in curvature (B-spline faces), and a
//! cylinder R10 with its rims rounded R2 (tori) - each opened at its top and walled 0.5, 1, 2 and 3, inward and
//! outward: every point lands sound and holds a wall (inward less than the body, outward more than nothing), or is
//! refused in words - never a fault of the kernel with no words, never a body handed back unsound; and a wall of 0.5 or
//! 1, thinner than every rounding and bevel of the class, is built on every class, either way. The measure every step
//! of the shell plan is held to.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletCorner,
    FilletRadius, FilletSection, Intent, Question, ReferenceFace, RefusalReason, ShellAsk, ShellSide, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The bare body, the body dressed, its wall.
const BARE: u64 = 1;
const DRESSED: u64 = 2;
const WALL: u64 = 3;

/// A class of the table.
#[derive(Clone, Copy, Debug)]
enum Class {
    RoundedR2,
    BevelledEqual,
    BevelledTwoLegs,
    RoundedG2,
    CylinderRimsRounded,
}

/// The dressing of every edge of the bare body for `class`.
fn dressing(class: Class) -> Work {
    let fillet = |section| {
        Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Every,
            radius: FilletRadius::Constant { radius: Length::mm(2.0) },
            chain: ChainReach::Tangent,
            corner: FilletCorner::Ball,
            section,
            turned: Vec::new(),
        })
    };
    let chamfer = |size| {
        Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Every,
            size,
            sets: Vec::new(),
            turned: Vec::new(),
            chain: ChainReach::Tangent,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        })
    };
    match class {
        Class::RoundedR2 | Class::CylinderRimsRounded => fillet(FilletSection::Circular),
        Class::RoundedG2 => fillet(FilletSection::CurvatureContinuous { weight: Relative { share: 1.0 } }),
        Class::BevelledEqual => chamfer(ChamferSize::Equal { leg: Length::mm(2.0) }),
        Class::BevelledTwoLegs => chamfer(ChamferSize::TwoLegs {
            first: Length::mm(1.0),
            second: Length::mm(2.0),
            from: ReferenceFace::FirstSide,
        }),
    }
}

/// The body of `class` dressed as `DRESSED`, and the middle of its top.
fn dressed(k: &mut Kernel, class: Class) -> Point3 {
    let round = matches!(class, Class::CylinderRimsRounded);
    let bare = if round {
        rod_at(Rod { radius: 10.0, height: 20.0 }, Point3::ORIGIN, Combine::NewBody)
    } else {
        block_at(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN, Combine::NewBody)
    };
    k.apply(Ask::new_body(BARE, bare)).expect("the bare body");
    k.apply(Ask::on(Lands { body: DRESSED, from: BARE }, dressing(class), Intent::ChangesFaces)).expect("dressed");
    if round { Point3 { x: 0.0, y: 0.0, z: 20.0 } } else { Point3 { x: 10.0, y: 10.0, z: 20.0 } }
}

#[test]
fn every_class_of_body_shells_sound_or_refused_in_words() {
    let classes =
        [Class::RoundedR2, Class::BevelledEqual, Class::BevelledTwoLegs, Class::RoundedG2, Class::CylinderRimsRounded];
    let mut faults = Vec::new();
    let mut built = 0_usize;
    for class in classes {
        for side in [ShellSide::Inward, ShellSide::Outward] {
            for thickness in [0.5, 1.0, 2.0, 3.0] {
                let what = format!("{class:?} {side:?} {thickness}");
                let mut k = Kernel::new();
                let top_at = dressed(&mut k, class);
                let top = k.face(DRESSED, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, top_at);
                let work = Work::Shell(ShellAsk {
                    reach: ChainReach::Asked,
                    thickness: Length::mm(thickness),
                    side,
                    open: vec![top],
                });
                match k.apply(Ask::on(Lands { body: WALL, from: DRESSED }, work, Intent::ChangesFaces)) {
                    Ok(_) => {
                        let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(WALL) });
                        let body = k.volume(DRESSED);
                        let wall = k.volume(WALL);
                        let holds = match side {
                            ShellSide::Inward => wall > 0.0 && wall < body,
                            ShellSide::Outward | ShellSide::Centred => wall > 0.0,
                        };
                        if !matches!(sound, Answer::Validity(Validity::Sound)) || !holds {
                            faults.push(format!("{what}: {sound:?}, wall {wall} of {body}"));
                        } else {
                            built += 1;
                        }
                    }
                    Err(refused) if matches!(refused.reason, RefusalReason::KernelFault) => {
                        faults.push(format!("{what}: refused with no words"));
                    }
                    // a wall thinner than every rounding and bevel of the class is built by a pro-CAD shell
                    Err(refused) if thickness <= 1.0 => faults.push(format!("{what}: refused {:?}", refused.reason)),
                    Err(_) => {}
                }
            }
        }
    }
    assert!(faults.is_empty(), "{built} of 40 built; {faults:#?}");
}
