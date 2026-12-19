//! THE X OF A SETUP SET DOWN BY A FACE: picked along a way, it runs along the part of that way square to the face, the
//! spindle over the side the face turns from; the way reversed turns X round and keeps Z; a way along the normal lays
//! no X and is refused; a face with X picked reads back from its bytes as written, and one with X by the world writes
//! no word of X, as a file written before X could be picked.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, span};

use proptest::prelude::*;
use qymcad_cam::{
    CamOp, FaceAsk, FaceDown, Made, PartCopyId, RecordOp, Setup, SetupAsk, SetupSide, XAlong, apply, read_section,
    write_section,
};
use qymcad_math::{Point3, Unit3, Vec3, tol};

/// The six faces of a box, by their outward normals.
fn normals() -> [Unit3; 6] {
    [Unit3::X, Unit3::X.reversed(), Unit3::Y, Unit3::Y.reversed(), Unit3::Z, Unit3::Z.reversed()]
}

/// A direction got and the one wanted.
#[derive(Clone, Copy)]
struct Ways {
    got: Unit3,
    wanted: Unit3,
}

/// Whether the direction got is the one wanted.
fn same_way(ways: Ways) -> bool {
    (ways.got.get() - ways.wanted.get()).length() <= tol::SAME_WAY
}

prop_compose! {
    /// A displacement drawn over the whole sphere: by its height and its turn about Z.
    fn on_sphere()(height in -1.0..=1.0_f64, turn in -180.0..180.0_f64) -> Vec3 {
        let across = (1.0 - height * height).max(0.0).sqrt();
        let turn = turn.to_radians();
        Vec3 { x: across * turn.cos(), y: across * turn.sin(), z: height }
    }
}

/// A way in the world drawn over the whole sphere.
fn way() -> impl Strategy<Value = Unit3> {
    on_sphere().prop_filter_map("a way of some length", Vec3::unit)
}

/// The face of `part` whose outward normal is `normal`, its X along `along`.
fn face(part: PartCopyId, normal: Unit3, along: XAlong) -> Option<FaceDown> {
    FaceDown::new(FaceAsk { part, normal, x: along })
}

/// A section of one block 40 x 30 x 10 and its copy.
fn section_of_one() -> Brought {
    brought(&[span(Point3::ORIGIN, Vec3 { x: 40.0, y: 30.0, z: 10.0 })])
}

/// The bytes of a section of one setup of `part` set down on `face`.
fn written_with(brought: &Brought, face: FaceDown) -> Vec<u8> {
    let setup = Setup { side: SetupSide::OnFace(face), ..Setup::of(vec![brought.parts[0]]) };
    let ask = SetupAsk::plain(setup);
    let applied = apply(&brought.section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup made");
    let Made::Setup(id) = applied.made else { panic!("a setup made") };
    assert_eq!(applied.section.setup(id).map(|made| made.side), Some(SetupSide::OnFace(face)));
    let bytes = write_section(&applied.section).expect("written");
    assert_eq!(read_section(&bytes), Ok(applied.section), "the face does not read back as written");
    bytes
}

proptest! {
    /// ANY WAY PICKED FOR X ON ANY FACE: the setup's Z is the reverse of the normal, its X the part of the way square
    /// to Z; the way reversed turns X round and keeps Z; a way within the angle of tangency of the normal is refused.
    #[test]
    fn the_x_of_a_face_set_down_runs_along_the_edge_picked_square_to_the_face(
        normal in prop::sample::select(normals().to_vec()),
        along in way(),
    ) {
        let part = section_of_one().parts[0];
        let up = normal.reversed();
        let square = along.get() - up.get() * along.get().dot(up.get());
        let Some(made) = face(part, normal, XAlong::Picked(along)) else {
            prop_assert!(square.length() <= tol::TANGENT.to_radians(), "{along:?} on {normal:?} refused");
            return Ok(());
        };
        let wanted = square.unit().expect("a way off the normal");
        let turn = SetupSide::OnFace(made).turn();
        prop_assert!(same_way(Ways { got: turn.apply_unit(Unit3::Z), wanted: up }), "Z of {along:?} on {normal:?}");
        prop_assert!(same_way(Ways { got: turn.apply_unit(Unit3::X), wanted }), "X of {along:?} on {normal:?}");
        prop_assert_eq!(made.x(), XAlong::Picked(along));
        let flipped = face(part, normal, XAlong::Picked(along.reversed())).expect("the way reversed lays a frame as well");
        let back = SetupSide::OnFace(flipped).turn();
        prop_assert!(same_way(Ways { got: back.apply_unit(Unit3::Z), wanted: up }), "Z flipped of {along:?} on {normal:?}");
        prop_assert!(same_way(Ways { got: back.apply_unit(Unit3::X), wanted: wanted.reversed() }), "X flipped of {along:?} on {normal:?}");
    }
}

/// A WAY ALONG THE NORMAL, either way, lays no X: every face refuses it.
#[test]
fn a_way_along_the_normal_of_the_face_lays_no_x() {
    let part = section_of_one().parts[0];
    for normal in normals() {
        assert_eq!(face(part, normal, XAlong::Picked(normal)), None, "{normal:?} along itself");
        assert_eq!(face(part, normal, XAlong::Picked(normal.reversed())), None, "{normal:?} against itself");
    }
}

/// ROUND TRIP: a face with X picked, on every face either way, reads back from its bytes as written; one with X by the
/// world writes no word of X, as a file written before X could be picked.
#[test]
fn a_face_with_x_picked_reads_back_and_one_by_the_world_writes_no_word_of_x() {
    let brought = section_of_one();
    let part = brought.parts[0];
    for normal in normals() {
        let world = FaceDown::new(FaceAsk { part, normal, x: XAlong::World }).expect("a face of the box lays a frame");
        let text = String::from_utf8(written_with(&brought, world)).expect("text");
        assert!(!text.contains("World") && !text.contains("Picked"), "{normal:?}: X by the world written");
        let lying = normals().into_iter().filter(|way| way.get().dot(normal.get()).abs() <= tol::SAME_WAY);
        for along in lying {
            let picked = face(part, normal, XAlong::Picked(along)).expect("a way along the face lays a frame");
            let text = String::from_utf8(written_with(&brought, picked)).expect("text");
            assert!(text.contains("Picked"), "{normal:?}: X along {along:?} not written");
        }
    }
}
