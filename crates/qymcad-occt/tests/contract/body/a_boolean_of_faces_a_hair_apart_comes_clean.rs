//! A BOOLEAN OF FACES A HAIR APART COMES CLEAN: faces standing within the weld (1e-4) of one another are one face, the
//! gap closed, where the exact boolean leaves a crack as wide as the gap - a wall of a block cut or united 1e-6, 2e-5
//! and 9e-5 off a face of the base, and a cylinder meeting its twin tilted 1e-7 rad, which had nothing in common. A gap
//! past the weld (2e-4) is a gap and stays, and a ball sunk a hair into a block, which the exact boolean gets right,
//! is left as it makes it.

use qymcad_kernel_port::{Combine, Intent, PrimitiveAsk, PrimitiveShape, RefusalReason, Work};
use qymcad_math::{Angle, Length, Placement, Point3, Rotation3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The base body.
const BASE: u64 = 1;
/// The body the boolean lands as.
const OUT: u64 = 2;

/// The gaps within the weld that are closed, mm.
const HAIRS: [f64; 3] = [1e-6, 2e-5, 9e-5];
/// A gap past the weld, which stays, mm.
const GAP: f64 = 2e-4;
/// How far the volume of a union with its gap closed may stand off the drawing: a fifth of the strip of the least gap
/// over the face of 5 x 10 it stands along (50 x 1e-6 = 5e-5 mm^3).
const UNITED_OFF: f64 = 1e-5;
/// How far the volume of a cut with its gap closed may stand off the drawing: the faces it closes meet halfway, the
/// weld over the face of 5 x 10 they close (measured 499.99775 mm^3 of 500 for a gap of 9e-5).
const CUT_OFF: f64 = 1e-4 * 5.0 * 10.0;

/// How a tool meets the base.
#[derive(Clone, Copy, Debug)]
enum Join {
    /// The tool taken out of the base.
    Cut,
    /// The tool united with it.
    Fuse,
}

/// The block of 10 on the origin, and the wall of a block standing `gap` off its front face (y = 0) joined to it as
/// `join`: the cut takes the half x > 5 through, the union lays a block of 10 beside the half; drawn with the gap
/// closed, 500 mm^3 and 1500 mm^3.
fn wall(join: Join, gap: f64) -> Kernel {
    let mut k = Kernel::new();
    k.block(BASE, 10.0, Point3::ORIGIN);
    let ask = match join {
        Join::Cut => {
            let tool =
                block_at(Vec3 { x: 10.0, y: 11.0 - gap, z: 12.0 }, Point3 { x: 5.0, y: gap, z: -1.0 }, Combine::Cut);
            Ask::on(Lands { body: OUT, from: BASE }, tool, Intent::RemovesVolumeInside)
        }
        Join::Fuse => {
            let tool = block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3 { x: 5.0, y: gap, z: 0.0 }, Combine::Add);
            Ask::on(Lands { body: OUT, from: BASE }, tool, Intent::AddsVolume)
        }
    };
    k.apply(ask).expect("the boolean");
    k
}

#[test]
fn a_wall_a_hair_off_a_face_is_cut_and_united_with_the_gap_closed() {
    let mut faults = Vec::new();
    for gap in HAIRS {
        let cut = wall(Join::Cut, gap);
        let volume = cut.volume(OUT);
        if (volume - 500.0).abs() > CUT_OFF {
            faults.push(format!("cut {gap}: {volume} mm^3, not 500"));
        }
        if cut.faces(OUT).len() != 6 {
            faults.push(format!("cut {gap}: {} faces, not the 6 of a block", cut.faces(OUT).len()));
        }
        let united = wall(Join::Fuse, gap).volume(OUT);
        if (united - 1500.0).abs() > UNITED_OFF {
            faults.push(format!("union {gap}: {united} mm^3, not 1500"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_gap_past_the_weld_is_a_gap_and_stays() {
    let k = wall(Join::Cut, GAP);
    let volume = k.volume(OUT);
    let drawn = 500.0 + 50.0 * GAP;
    assert!((volume - drawn).abs() < 1e-6, "the wall 2e-4 off left {volume} mm^3, not {drawn}");
    assert_eq!(k.faces(OUT).len(), 8, "the wall 2e-4 off left a strip of its own");
}

#[test]
fn a_cylinder_meeting_its_twin_tilted_a_hair_has_their_half_in_common() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(BASE, rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the cylinder");
    let twin = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(10.0) },
        placement: Placement {
            rotation: Rotation3::about(Unit3::Y, Angle::radians(1e-7)),
            shift: Vec3 { x: 0.0, y: 0.0, z: 5.0 },
        },
        combine: Combine::Intersect,
    });
    match k.apply(Ask::on(Lands { body: OUT, from: BASE }, twin, Intent::KeepsVolumeInside)) {
        Ok(_) => {
            let volume = k.volume(OUT);
            let drawn = std::f64::consts::PI * 25.0 * 5.0;
            assert!((volume - drawn).abs() < 1e-4, "the common part is {volume} mm^3, not {drawn}");
        }
        Err(refused) => {
            assert!(
                !matches!(refused.reason, RefusalReason::NothingInCommon),
                "the cylinder and its twin tilted 1e-7 rad were said to have nothing in common"
            );
            panic!("the common part was refused {:?}", refused.reason);
        }
    }
}

#[test]
fn a_ball_sunk_a_hair_into_a_block_is_united_as_the_exact_boolean_makes_it() {
    let mut k = Kernel::new();
    k.block(BASE, 10.0, Point3::ORIGIN);
    let sunk = 2e-5;
    let ball = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Sphere { radius: Length::mm(3.0) },
        placement: Placement::shift(Vec3 { x: 5.0, y: 5.0, z: 13.0 - sunk }),
        combine: Combine::Add,
    });
    k.apply(Ask::on(Lands { body: OUT, from: BASE }, ball, Intent::AddsVolume)).expect("the union");
    // the cap sunk below the top: pi h^2 (3 r - h) / 3
    let cap = std::f64::consts::PI * sunk * sunk * (9.0 - sunk) / 3.0;
    let drawn = 1000.0 + 4.0 / 3.0 * std::f64::consts::PI * 27.0 - cap;
    let volume = k.volume(OUT);
    assert!((volume - drawn).abs() < 1e-6, "the ball sunk 2e-5 united to {volume} mm^3, not {drawn}");
}
