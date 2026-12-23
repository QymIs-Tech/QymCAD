//! A BODY MOVED WHOLE KEEPS ITS TRIANGLES: a rod and a block moved and turned land with no face laid in triangles
//! again, and what they show is what they showed, carried - as many triangles, the volume the same. An assembly read
//! from a file is mostly such copies: the 726 places of an engine of 248 shapes were meshed 726 times over. A mirrored
//! copy is laid anew, looking out of its body.

use qymcad_kernel_port::{Intent, MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, MovedNames, Work};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Placement, Plane, Point3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The bodies made and the bodies they are moved as.
const ROD: u64 = 1;
const BLOCK: u64 = 2;
const MOVED: u64 = 10;

#[test]
fn a_body_moved_whole_is_not_laid_in_triangles_again() {
    let mut k = Kernel::new();
    let made = counted(|| k.cylinder(ROD));
    assert!(made.work.of(WorkKind::FaceMeshed) >= 3, "GUARD: the faces laid in triangles are counted");
    k.block(BLOCK, 10.0, Point3 { x: 40.0, y: 0.0, z: 0.0 });
    let mut faults = Vec::new();
    for from in [ROD, BLOCK] {
        let by = Placement::shift(Vec3 { x: 5.0, y: -70.0, z: 3.0 });
        let still = k
            .apply(Ask::on(Lands { body: MOVED + from + 100, from }, moved(Placement::IDENTITY), Intent::Places))
            .expect("the body moved nowhere");
        let ask = Ask::on(Lands { body: MOVED + from, from }, moved(by), Intent::Places);
        let done = counted(|| k.apply(ask));
        let landed = done.answer.expect("the body moved");
        let meshed = done.work.of(WorkKind::FaceMeshed);
        if meshed != 0 {
            faults.push(format!("body {from}: {meshed} faces laid in triangles again"));
        }
        let (was, now) = (still.built.mesh().triangles().len(), landed.built.mesh().triangles().len());
        if now != was || now == 0 {
            faults.push(format!("body {from}: {now} triangles, not {was}"));
        }
        if (k.volume(MOVED + from) - k.volume(from)).abs() > 1e-6 {
            faults.push(format!("body {from}: another volume"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A mirrored copy is as solid as its original: its triangles enclose the volume of the body, looking out of it.
#[test]
fn a_mirrored_body_is_shown_from_its_outside() {
    let mut k = Kernel::new();
    k.cylinder(ROD);
    k.block(BLOCK, 10.0, Point3 { x: 40.0, y: 0.0, z: 0.0 });
    let plane = Plane { origin: Point3 { x: 90.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
    let mut faults = Vec::new();
    for from in [ROD, BLOCK] {
        let still = k
            .apply(Ask::on(Lands { body: MOVED + from + 100, from }, moved(Placement::IDENTITY), Intent::Places))
            .expect("the body moved nowhere");
        let was = still.built.mesh().volume();
        let of = MirrorOf::Body { keeps: MirrorKeeps::Image };
        let work = Work::Mirror(MirrorAsk { plane, of, with: Vec::new() });
        let ask = Ask::on(Lands { body: MOVED + from, from }, work, Intent::Places);
        let now = k.apply(ask).expect("the body mirrored").built.mesh().volume();
        if (now - was).abs() > 1e-6 * was {
            faults.push(format!("body {from}: the triangles enclose {now}, not {was}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The move by `by`, every name kept.
fn moved(by: Placement) -> Work {
    Work::Move(MoveAsk { by, names: MovedNames::Kept, with: Vec::new() })
}
