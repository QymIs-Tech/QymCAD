//! A ROUNDING THE KERNEL DOES NOT BUILD SAYS WHERE IT STOPPED: every edge of a block of 10 rounded past what its faces
//! hold is refused `BlendNotBuilt` with the stage the kernel told (no start on the faces, a walk stopped, a twisted
//! surface, a corner it could not join), never "the kernel gave no reason" where the kernel gave one.

use qymcad_kernel_port::{BlendStage, EdgeChoice, FilletAsk, FilletRadius, Intent, RefusalReason, Work};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The block every rounding is asked of.
const BLOCK: u64 = 1;
/// The body a rounding would land as.
const OUT: u64 = 2;

/// The radii tried on every edge of the block of 10: each past half its side, the most its faces hold.
const PAST: [f64; 3] = [8.0, 20.0, 50.0];

#[test]
fn a_rounding_the_kernel_does_not_build_says_where_it_stopped() {
    let mut faults = Vec::new();
    for radius in PAST {
        let mut k = Kernel::new();
        k.block(BLOCK, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
        let work = Work::Fillet(FilletAsk {
            edges: EdgeChoice::Every,
            radius: FilletRadius::Constant { radius: Length::mm(radius) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
        });
        match k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces)) {
            Err(refused) => {
                if let RefusalReason::BlendNotBuilt { stage, .. } = refused.reason {
                    if stage == BlendStage::Unsaid {
                        faults.push(format!("R{radius}: the kernel's stage was not read"));
                    }
                } else {
                    faults.push(format!("R{radius}: refused {:?}, not BlendNotBuilt", refused.reason));
                }
            }
            Ok(made) => faults.push(format!("R{radius}: built {made:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
