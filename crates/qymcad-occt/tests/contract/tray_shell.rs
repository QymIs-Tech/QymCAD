//! A tray whose shell the kernel cut through: a block of 20 whose top is a half round R10 over its whole width,
//! its front edges bevelled, shelled 2 inward with the half round opened. Reported behaviour: the shell was built with
//! its front wall cut through above the axis of the half round.

use qymcad_kernel_port::{
    BodyBlob, BodyBlobs, BodyKey, ChainReach, Intent, RefusalReason, ShapeBytes, ShellAsk, ShellSide, SurfaceKind, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use super::fixture::{Ask, Kernel, Lands};

/// The tray before its shell.
const TRAY: u64 = 393_216;

/// The height of the floor of the tray's inside, 2 over its bottom at z = -7.91.
const FLOOR: f64 = -5.91;

/// THE SHELL OF A TRAY KEEPS ITS FRONT WALL OR IS REFUSED: built, it is sound and no flat face of it looks up
/// above the floor of its inside - the front wall cut through leaves a shelf at the height of the axis of the half
/// round (z = 2.09); refused, it is refused as a shell not built.
#[test]
fn the_shell_of_a_tray_keeps_its_front_wall_or_is_refused() {
    let Some(file) = crate::private_samples::sample(&format!("derived/obolochka_test/{TRAY}.qymb")) else { return };
    let bytes = std::fs::read(&file).expect("the body of the sample reads");
    let mut k = Kernel::new();
    let blobs = BodyBlobs { blobs: vec![BodyBlob { body: BodyKey::from_bits(TRAY), shape: ShapeBytes::new(bytes) }] };
    k.session().load_bodies(&blobs).expect("the body loads");
    let open = k.face(TRAY, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 2.12, y: -9.25, z: 12.09 });
    let shell = Work::Shell(ShellAsk {
        reach: ChainReach::Asked,
        thickness: Length::mm(2.0),
        side: ShellSide::Inward,
        open: vec![open],
    });
    let walled = TRAY + 7;
    if let Err(refused) = k.apply(Ask::on(Lands { body: walled, from: TRAY }, shell, Intent::RemovesVolumeInside)) {
        assert!(matches!(refused.reason, RefusalReason::ShellNotBuilt { .. }), "{:?}", refused.reason);
        return;
    }
    assert!(k.sound(walled), "the shell is not sound");
    let shelves: Vec<Point3> = k
        .faces(walled)
        .into_iter()
        .filter(|f| f.kind == SurfaceKind::Plane && f.normal.get().z > 0.99 && f.at.z > FLOOR + 0.5)
        .map(|f| f.at)
        .collect();
    assert!(shelves.is_empty(), "flat faces looking up above the floor: {shelves:?}");
}
