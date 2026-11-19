//! WALLS ON EVERY SIDE: a block of 10 opened on top, walled 2 inward, outward and centred on its surface. Inward the wall
//! holds the block less the cavity; outward it holds the skin round the block, the block its cavity, the box grown by 2
//! on every side but the open top, its walls meeting sharp; centred it holds the half of each, the box grown by 1. An
//! outward wall used to be refused as "no wall" for holding less than the block, and a centred one kept its inner half
//! alone. A wall thicker than a round of the block meets sharp behind the round.

use std::f64::consts::PI;

use qymcad_kernel_port::{Answer, BodyKey, BoxReading, Intent, Question, ShellAsk, ShellSide, Work};
use qymcad_math::{Box3, Point3, Span3, Vec3};

use super::fixture::{Ask, Kernel, Lands, Within, near};

/// The block.
const BLOCK: u64 = 1;
/// The wall.
const WALL: u64 = 2;

/// A wall as built: its volume and its box.
struct Walled {
    volume: f64,
    span: Span3,
}

/// The block of 10 at the origin walled `thickness` to `side`, opened on top.
fn walled(side: ShellSide, thickness: f64) -> Walled {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let work = Work::Shell(ShellAsk { thickness: qymcad_math::Length::mm(thickness), side, open: vec![top] });
    k.apply(Ask::on(Lands { body: WALL, from: BLOCK }, work, Intent::ChangesFaces))
        .unwrap_or_else(|r| panic!("{side:?}: the wall refused: {r:?}"));
    let Answer::Bounds(Box3::Spanned(span)) =
        k.ask(&Question::Bounds { body: BodyKey::from_bits(WALL), reading: BoxReading::Exact })
    else {
        panic!("the box of the wall")
    };
    Walled { volume: k.volume(WALL), span }
}

/// The skin of a block of 10 opened on top walled `t` outward, its walls meeting sharp as the walls of a pro-CAD shell
/// do: the box grown by `t` on every side but the top, less the block. Rounded joins held 1268.1 mm^3 at `t` = 2.
fn skin(t: f64) -> f64 {
    (10.0 + 2.0 * t) * (10.0 + 2.0 * t) * (10.0 + t) - 1000.0
}

#[test]
fn a_wall_inward_holds_the_block_less_its_cavity() {
    let Walled { volume: v, span: b } = walled(ShellSide::Inward, 2.0);
    assert!(near(v, Within { expected: 1000.0 - 6.0 * 6.0 * 8.0, tolerance: 1e-3 }), "inward 2: {v}");
    assert!(b.min.x > -1e-6 && b.max.z < 10.0 + 1e-6, "inward the box stays the block's: {b:?}");
}

#[test]
fn a_wall_outward_holds_the_skin_round_the_block() {
    let Walled { volume: v, span: b } = walled(ShellSide::Outward, 2.0);
    assert!(near(v, Within { expected: skin(2.0), tolerance: 1e-3 }), "outward 2 holds {v:.3}, not {:.3}", skin(2.0));
    assert!(
        (b.min.x + 2.0).abs() < 1e-3 && (b.min.z + 2.0).abs() < 1e-3 && b.max.z < 10.0 + 1e-3,
        "outward the box grows by 2 but at the open top: {b:?}"
    );
}

#[test]
fn a_wall_centred_holds_half_inward_and_half_outward() {
    let Walled { volume: v, span: b } = walled(ShellSide::Centred, 2.0);
    let want = 1000.0 - 8.0 * 8.0 * 9.0 + skin(1.0);
    assert!(near(v, Within { expected: want, tolerance: 1e-3 }), "centred 2 holds {v:.3}, not {want:.3}");
    assert!(
        (b.min.x + 1.0).abs() < 1e-3 && b.max.z < 10.0 + 1e-3,
        "centred the box grows by 1 but at the open top: {b:?}"
    );
}

#[test]
fn a_wall_thicker_than_a_round_meets_sharp_behind_it() {
    // the block 40 x 40 x 30 with one upright edge rounded R4, opened on top and walled 10 inward: the round is
    // swallowed by the wall, whose inner corner stands sharp - the block less the round less the cavity 20 x 20 x 20
    let mut k = Kernel::new();
    let block = super::fixture::block_at(
        Vec3 { x: 40.0, y: 40.0, z: 30.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let edge = k.edge(BLOCK, Point3 { x: 40.0, y: 40.0, z: 15.0 });
    k.apply(Ask::on(Lands { body: 3, from: BLOCK }, super::matrix::fillet(vec![edge], 4.0), Intent::ChangesFaces))
        .expect("the round");
    let top = k.face(3, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 20.0, y: 20.0, z: 30.0 });
    let work =
        Work::Shell(ShellAsk { thickness: qymcad_math::Length::mm(10.0), side: ShellSide::Inward, open: vec![top] });
    let walled = k.apply(Ask::on(Lands { body: WALL, from: 3 }, work, Intent::ChangesFaces));
    let want = 48000.0 - 30.0 * (16.0 - 4.0 * PI) - 8000.0;
    let v = walled.as_ref().map(|_| k.volume(WALL));
    assert!(
        v.as_ref().is_ok_and(|v| near(*v, Within { expected: want, tolerance: 1e-3 })),
        "walled 10: {v:?}, not {want:.3}"
    );
}
