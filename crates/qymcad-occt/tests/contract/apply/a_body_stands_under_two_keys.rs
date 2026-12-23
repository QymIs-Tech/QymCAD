//! A BODY HELD AGAIN UNDER ANOTHER KEY IS THE SAME SHAPE AND A BODY OF ITS OWN ([`KernelSession::hold_again`]): nothing
//! is copied, no face is laid in triangles, the names, the faces and the volume are those of its source; a body
//! changed, moved or let go leaves the other as it stood, whichever of the two it was; a body not held is refused.
//!
//! [`KernelSession::hold_again`]: qymcad_kernel_port::KernelSession::hold_again

use qymcad_kernel_port::{BodyKey, Combine, HeldAgain, Intent, MoveAsk, MovedNames, Work};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Placement, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_work};

const FIRST: u64 = 1;
const SECOND: u64 = 2;

/// `FIRST` of a side of 10 at the origin, held again as `SECOND`.
fn two() -> Kernel {
    let mut k = Kernel::new();
    k.block(FIRST, 10.0, Point3::ORIGIN);
    k.session().hold_again(again(FIRST)).expect("the block held again");
    k
}

/// Body `of` to be held again as `SECOND`.
fn again(of: u64) -> HeldAgain {
    HeldAgain { body: BodyKey::from_bits(SECOND), of: BodyKey::from_bits(of) }
}

#[test]
fn a_body_held_again_is_the_same_body_at_no_cost() {
    let mut k = Kernel::new();
    k.block(FIRST, 10.0, Point3::ORIGIN);
    let held = counted(|| k.session().hold_again(again(FIRST)));
    held.answer.expect("the block held again");
    let cost = [WorkKind::BodyCopied, WorkKind::FaceMeshed].map(|kind| held.work.of(kind));
    assert_eq!(cost, [0; 2], "bodies copied, faces meshed");
    assert_eq!(k.faces(SECOND), k.faces(FIRST), "the faces");
    assert_eq!(k.edges(SECOND), k.edges(FIRST), "the edges");
    assert!((k.volume(SECOND) - 1000.0).abs() < 1e-6, "the volume");
}

/// Each of the two worked on, turned into another body or let go: the other keeps its faces and its volume of 1000.
#[test]
fn what_is_done_to_one_of_the_two_leaves_the_other() {
    let mut faults = Vec::new();
    for (changed, other) in [(FIRST, SECOND), (SECOND, FIRST)] {
        for step in ["cut", "moved", "let go"] {
            let mut k = two();
            let stood = k.faces(other);
            let onto = Lands { body: changed, from: changed };
            match step {
                "cut" => {
                    let tool = block_work(5.0, Point3 { x: 5.0, y: 5.0, z: 5.0 }, Combine::Cut);
                    let _cut = k.apply(Ask::on(onto, tool, Intent::RemovesVolumeInside)).expect("the cut");
                    if (k.volume(changed) - 875.0).abs() > 1e-6 {
                        faults.push(format!("GUARD {changed} {step}: {} mm^3", k.volume(changed)));
                    }
                }
                "moved" => {
                    let by = Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 });
                    let moved = Work::Move(MoveAsk { by, names: MovedNames::Kept, with: Vec::new() });
                    let _moved = k.apply(Ask::on(onto, moved, Intent::Places)).expect("the move");
                }
                _ => k.session().drop_body(BodyKey::from_bits(changed)),
            }
            if k.faces(other) != stood || (k.volume(other) - 1000.0).abs() > 1e-6 || !k.sound(other) {
                faults.push(format!("{changed} {step}: {other} changed with it"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The two saved give one run of bytes, written once, and load back as two bodies.
#[test]
fn the_two_are_saved_once_and_loaded_as_two() {
    let mut k = two();
    let keys = [BodyKey::from_bits(FIRST), BodyKey::from_bits(SECOND)];
    let blobs = k.session().save_bodies(&keys).expect("saved");
    let at: Vec<*const u8> = blobs.blobs.iter().map(|b| b.shape.bytes().as_ptr()).collect();
    assert!(at.len() == 2 && at[0] == at[1], "the two do not share their bytes: {at:?}");
    let mut loaded = k.beside();
    loaded.session().load_bodies(&blobs).expect("loaded");
    for body in [FIRST, SECOND] {
        assert_eq!(loaded.faces(body), k.faces(body), "body {body}");
    }
}

#[test]
fn a_body_not_held_is_not_held_again() {
    let mut k = two();
    assert!(k.session().hold_again(again(6)).is_err(), "a body nobody holds stood a second time");
    assert!((k.volume(FIRST) - 1000.0).abs() < 1e-6, "the bodies held changed");
}
