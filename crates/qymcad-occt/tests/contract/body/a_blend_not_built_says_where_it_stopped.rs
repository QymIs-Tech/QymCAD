//! A BLEND THE KERNEL DOES NOT BUILD SAYS WHERE IT STOPPED: every edge of a cylinder 5 x 10 rounded past what its
//! faces hold (its round faces are not measured before the build), and the top front edge of a block of 10 bevelled
//! with legs past its faces, is refused `BlendNotBuilt` with the stage the
//! kernel told (no start on the faces, a walk stopped, a twisted surface, a corner it could not join), never "the
//! kernel gave no reason" where the kernel gave one.

use qymcad_kernel_port::{
    BlendStage, ChainReach, ChamferAsk, ChamferSize, EdgeChoice, FilletAsk, FilletRadius, Intent, ReferenceFace,
    RefusalReason, Work,
};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The body every blend is asked of: a cylinder, or a block.
const ASKED: u64 = 1;
/// The body a rounding would land as.
const OUT: u64 = 2;

/// The radii tried on every edge of the cylinder of radius 5 and height 10: each past its radius, and past R8, where
/// the kernel refuses with no stage to tell.
const PAST: [f64; 3] = [12.0, 20.0, 50.0];

#[test]
fn a_rounding_the_kernel_does_not_build_says_where_it_stopped() {
    let mut faults = Vec::new();
    for radius in PAST {
        let mut k = Kernel::new();
        k.cylinder(ASKED);
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Every,
            radius: FilletRadius::Constant { radius: Length::mm(radius) },
            chain: ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        match k.apply(Ask::on(Lands { body: OUT, from: ASKED }, work, Intent::ChangesFaces)) {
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

/// The two legs of a bevel, mm.
#[derive(Clone, Copy, Debug)]
struct Legs {
    first: f64,
    second: f64,
}

/// The legs of the bevels tried on the top front edge of the block of 10: each pair past a face it lies on.
const LEGS_PAST: [Legs; 2] = [Legs { first: 12.0, second: 1.0 }, Legs { first: 30.0, second: 30.0 }];

#[test]
fn a_bevel_the_kernel_does_not_build_says_where_it_stopped() {
    let mut faults = Vec::new();
    for Legs { first, second } in LEGS_PAST {
        let mut k = Kernel::new();
        k.block(ASKED, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
        let edge = k.edge(ASKED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
        let work = Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            size: ChamferSize::TwoLegs {
                first: Length::mm(first),
                second: Length::mm(second),
                from: ReferenceFace::FirstSide,
            },
            sets: Vec::new(),
            turned: Vec::new(),
            chain: ChainReach::Tangent,
            corner: qymcad_kernel_port::ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        });
        match k.apply(Ask::on(Lands { body: OUT, from: ASKED }, work, Intent::ChangesFaces)) {
            Err(refused) => {
                if let RefusalReason::BlendNotBuilt { stage, .. } = refused.reason {
                    if stage == BlendStage::Unsaid {
                        faults.push(format!("{first} x {second}: the kernel's stage was not read"));
                    }
                } else {
                    faults.push(format!("{first} x {second}: refused {:?}, not BlendNotBuilt", refused.reason));
                }
            }
            Ok(made) => faults.push(format!("{first} x {second}: built {made:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A ROUNDING OF THE TEE ALONE LANDS SOUND OR IS A BLEND NOT BUILT, said in words: one upper edge of a tee of two
/// cylinders of R5 rounded R5 alone (the edges picked only) stops inside the chain of the tee, whose faces meet at 193
/// to 269 deg along it - cut flat across the spine where the kernel builds it, as a pro-CAD stops a blend, or refused
/// as an edge that takes no radius; never refused for the angle of its stop, never as a fault of the kernel.
#[test]
fn a_rounding_of_the_tee_alone_lands_sound_or_is_refused_as_not_built_and_never_as_a_fault() {
    let mut k = Kernel::new();
    let at = crate::contract::fixture::tee(&mut k, crate::contract::fixture::TeeAt { upright: OUT + 1, tee: ASKED });
    let edge = k.edge(ASKED, at);
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(5.0) },
        chain: ChainReach::Asked,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let got = k.apply(Ask::on(Lands { body: OUT, from: ASKED }, work, Intent::ChangesFaces));
    let sound = got.is_ok()
        && matches!(
            k.ask(&qymcad_kernel_port::Question::Validity { body: qymcad_kernel_port::BodyKey::from_bits(OUT) }),
            qymcad_kernel_port::Answer::Validity(qymcad_kernel_port::Validity::Sound)
        );
    let in_words = matches!(&got, Err(refused) if matches!(
        refused.reason,
        RefusalReason::BlendNotBuilt { .. } | RefusalReason::FilletRadiusTooBig { .. }
    ));
    assert!(
        sound || in_words,
        "the edge of the tee rounded R5 alone came to {:?}, neither sound nor refused as not built",
        got.as_ref().map(|_| ()).map_err(|refused| &refused.reason)
    );
}
