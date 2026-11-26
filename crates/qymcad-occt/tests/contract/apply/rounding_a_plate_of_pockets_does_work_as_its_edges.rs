//! ROUNDING EVERY TOP EDGE OF A PLATE OF POCKETS DOES WORK AS ITS EDGES: a plate (8 n)^2 x 10 with n x n pockets 4 wide
//! and 3 deep on a pitch of 8, every edge of its top rounded R0.5, at n = 4 and n = 8 - its edges grow 3.82 times, and
//! no kind of the blend's work (the pairs of stripes the kernel looked at, the curves it hatched, the faces it read)
//! grows more than 6 times: the work goes as the edges, not as their pairs (15 times). Both plates land at their
//! volumes.

use qymcad_kernel_port::{Combine, EdgeChoice, Intent, NameId};
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::fillet;
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The plate, and the plate rounded.
const PLATE: u64 = 1;
const ROUNDED: u64 = 2;
/// The bodies the pockets are cut through.
const CUT: u64 = 3;

/// How many times a kind of the blend's work may grow from the plate of 4 x 4 pockets to the plate of 8 x 8.
const AT_MOST: u64 = 6;

/// One plate of the probe: its pockets a side, and the volume it keeps rounded.
struct Plate {
    n: u32,
    kept: f64,
}

/// The work of rounding every top edge of the plate of `n` x `n` pockets, and the volume it keeps.
fn rounded(k: &mut Kernel, n: u32) -> WorkDone {
    let side = 8.0 * f64::from(n);
    k.apply(Ask::new_body(CUT, block_at(Vec3 { x: side, y: side, z: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the plate");
    let mut from = CUT;
    for i in 0..n {
        for j in 0..n {
            let at = Point3 { x: 8.0 * f64::from(i) + 2.0, y: 8.0 * f64::from(j) + 2.0, z: 7.0 };
            let pocket = block_at(Vec3 { x: 4.0, y: 4.0, z: 4.0 }, at, Combine::Cut);
            let into = if from == CUT { PLATE } else { CUT };
            k.apply(Ask::on(Lands { body: into, from }, pocket, Intent::RemovesVolumeInside)).expect("a pocket");
            from = into;
        }
    }
    let top: Vec<NameId> =
        k.edges(from).into_iter().filter(|e| (e.edge.middle.z - 10.0).abs() < 1e-7).map(|e| e.edge.name).collect();
    let ask =
        Ask::on(Lands { body: ROUNDED, from }, fillet(EdgeChoice::Named { edges: top }, 0.5), Intent::ChangesFaces);
    let done = counted(|| k.apply(ask).map(|_| ()));
    done.answer.expect("the plate rounded");
    done.work
}

#[test]
fn rounding_every_top_edge_of_a_plate_of_pockets_does_work_as_its_edges() {
    let plates = [Plate { n: 4, kept: 9_450.679_196 }, Plate { n: 8, kept: 37_816.307_497 }];
    let mut works = Vec::new();
    let mut faults = Vec::new();
    for plate in &plates {
        let mut k = Kernel::new();
        works.push(rounded(&mut k, plate.n));
        let volume = k.volume(ROUNDED);
        if (volume - plate.kept).abs() > 1e-5 {
            faults.push(format!("{} x {}: keeps {volume:.6}, not {:.6}", plate.n, plate.n, plate.kept));
        }
    }
    if let [small, large] = works.as_slice() {
        let blend = [WorkKind::BlendPairMet, WorkKind::BlendCurveWalked, WorkKind::BlendFaceRead];
        for kind in blend {
            if small.of(kind) == 0 {
                faults.push(format!("{kind:?}: counted none on the small plate"));
            }
        }
        let grown: Vec<_> = large.grown_past(*small, AT_MOST).into_iter().filter(|g| blend.contains(&g.work)).collect();
        if !grown.is_empty() {
            faults.push(format!("grown past {AT_MOST} times: {grown:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
