//! A WALL TOO THICK FOR ANY BODY IS REFUSED AS NOT BUILT WHATEVER THE TOLERANCE OF ITS BODY: an open box of 10 and its
//! lid, lifted or slid by a gap g, stitched across a gap G into one solid holding 1.05 g, then walled 6 inward from its
//! bottom - the walls of the four sides cross inside a box of 10 on any body, so the refusal is `ShellNotBuilt` at every
//! g, past the ceiling of a result's tolerance (1e-3) or under it; the looseness of the body is said only where the
//! wall builds on its copy held to that ceiling. The block itself, not stitched, is refused alike.

use qymcad_kernel_port::{
    Answer, BodyKey, FaceSet, Intent, NameId, Question, RefusalReason, ShellAsk, ShellSide, StitchAsk, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The box, the block the lid is copied from, the open box, the lid, the two stitched, the wall.
const BLOCK: u64 = 1;
const LIFTED: u64 = 2;
const WALLS: u64 = 3;
const LID: u64 = 4;
const SEWN: u64 = 5;
const OUT: u64 = 6;

/// How the lid stands off the box: raised by the gap, or slid along X by it.
#[derive(Clone, Copy, Debug)]
enum Lid {
    Lifted,
    Slid,
}

/// One row: the gap g, how the lid stands off, and the gap of the stitch as a share of g.
#[derive(Clone, Copy, Debug)]
struct Row {
    gap: f64,
    lid: Lid,
    stitch: f64,
}

/// The open box and its lid stitched across the row's gaps, landed as [`SEWN`]; the tolerance it holds.
fn stitched(k: &mut Kernel, row: Row) -> Result<f64, String> {
    let g = row.gap;
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let shift = match row.lid {
        Lid::Lifted => Point3 { x: 0.0, y: 0.0, z: g },
        Lid::Slid => Point3 { x: g, y: 0.0, z: 0.0 },
    };
    k.block(LIFTED, 10.0, shift);
    let walls: Vec<NameId> = k.faces(BLOCK).into_iter().filter(|f| f.at.z < 10.0 - 1e-6).map(|f| f.name).collect();
    let copy = |faces| Work::CopyFaces(FaceSet { faces });
    k.apply(Ask::on(Lands { body: WALLS, from: BLOCK }, copy(walls), Intent::ChangesFaces))
        .map_err(|r| format!("the open box: {:?}", r.reason))?;
    let lid = k.face(LIFTED, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0 + shift.x, y: 5.0, z: 10.0 + shift.z });
    k.apply(Ask::on(Lands { body: LID, from: LIFTED }, copy(vec![lid]), Intent::ChangesFaces))
        .map_err(|r| format!("the lid: {:?}", r.reason))?;
    let sheets = vec![BodyKey::from_bits(WALLS), BodyKey::from_bits(LID)];
    let stitch = Work::Stitch(StitchAsk { sheets, gap: Length::mm(row.stitch * g) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(SEWN, stitch) })
        .map_err(|r| format!("the stitch: {:?}", r.reason))?;
    let answer = k.ask(&Question::Tolerance { body: BodyKey::from_bits(SEWN) });
    if let Answer::Tolerance(t) = answer { Ok(t.mm) } else { Err(format!("the stitched tolerance: {answer:?}")) }
}

/// The wall of 6 inward of `body`, its bottom open.
fn walled(k: &mut Kernel, body: u64) -> Result<(), RefusalReason> {
    let bottom = k.face(body, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 5.0, y: 5.0, z: 0.0 });
    let wall = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(6.0),
        side: ShellSide::Inward,
        open: vec![bottom],
    });
    k.apply(Ask::on(Lands { body: OUT, from: body }, wall, Intent::RemovesVolumeInside))
        .map(|_| ())
        .map_err(|r| r.reason)
}

#[test]
fn a_wall_too_thick_for_any_body_is_refused_as_not_built_whatever_the_tolerance_of_its_body() {
    let mut faults = Vec::new();
    // the block itself
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let tight = walled(&mut k, BLOCK);
    if !matches!(tight, Err(RefusalReason::ShellNotBuilt { .. })) {
        faults.push(format!("the block itself: {tight:?}"));
    }
    let mut rows = Vec::new();
    for gap in [5e-4, 1e-3, 1.01e-3, 1e-2, 0.1, 1.0] {
        for lid in [Lid::Lifted, Lid::Slid] {
            for stitch in [1.2, 2.0, 10.0] {
                rows.push(Row { gap, lid, stitch });
            }
        }
    }
    for row in rows {
        let mut k = Kernel::new();
        match stitched(&mut k, row) {
            Err(why) => faults.push(format!("{row:?}: {why}")),
            Ok(tolerance) => {
                // the stitch holds 1.05 g however wide its own gap
                if (tolerance - 1.05 * row.gap).abs() > 1e-9 {
                    faults.push(format!("{row:?}: the stitched box holds {tolerance}, not 1.05 g"));
                }
                let got = walled(&mut k, SEWN);
                if !matches!(got, Err(RefusalReason::ShellNotBuilt { .. })) {
                    faults.push(format!("{row:?}: the wall of 6 came to {got:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
