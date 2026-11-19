//! The interference of an assembly is measured, never guessed: a rod driven through a block is caught at every depth
//! with the volume the two share, a refusal to measure is told apart from "clear", and a rod standing clear of the
//! block is a measured zero; the pair caught is the block and the rod.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use qymcad_doc::{BodyRef, Combine, FeatureKind, PrimitiveFeature, PrimitiveShape, Target, Value};
use qymcad_kernel_port::Overlap;
use qymcad_math::{Placement, Vec3};
use qymcad_ops::{AssemblyOp, ClashFacts, DerivedFacts, OpRequest, PlaceComponent};

use crate::bench::{Bench, Tolerance, Want};

/// The block: 20 x 20 x 10 mm on XY, from z = 0 to z = 10.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// The rod: radius 2 mm, 30 mm long up its own Z from its origin.
const ROD_RADIUS: f64 = 2.0;
const ROD_LENGTH: f64 = 30.0;

/// The kernel measures the shared volume on the exact shapes; its own check held 0.1 % on a clean rod.
const MEASURED: Tolerance = Tolerance { share: 0.01 };

/// How many times a measure still running is asked again.
const ASKS: u32 = 64;

/// How far the rod has gone into the block: the height of its bottom end, mm.
#[derive(Clone, Copy, Debug)]
struct Depth {
    bottom: f64,
}

impl Depth {
    /// The length of rod inside the block.
    fn inside(self) -> f64 {
        let top = self.bottom + ROD_LENGTH;
        (top.min(BLOCK.z) - self.bottom.max(0.0)).max(0.0)
    }
}

/// What the check reads of the clashes of the root.
#[derive(Debug)]
enum Read {
    /// The pair that clashes and the volume it shares.
    Shared(Clash),
    /// No pair: measured clear.
    Clear,
    /// A pair the kernel could not measure, or a refusal of the question: never taken as clear.
    NotMeasured(String),
}

/// The bodies of a pair that clash, and the volume they share, mm^3.
#[derive(Debug)]
struct Clash {
    between: BTreeSet<BodyRef>,
    mm3: f64,
}

/// The clashes of the root as the session reads them, asked again while they are still being measured.
fn clashes(bench: &mut Bench) -> Read {
    let root = bench.root();
    for _ in 0..ASKS {
        let answer = bench.session.read().facts().clashes(root);
        match answer {
            ClashFacts::Measured(pairs) => {
                return match pairs.as_slice() {
                    [] => Read::Clear,
                    [pair] => match pair.overlap {
                        Overlap::Volume { volume } => {
                            Read::Shared(Clash { between: [pair.first, pair.second].into(), mm3: volume.mm3 })
                        }
                        Overlap::Unmeasured => Read::NotMeasured(format!("{pair:?}")),
                    },
                    more => Read::NotMeasured(format!("{} pairs: {more:?}", more.len())),
                };
            }
            ClashFacts::Measuring => bench.settle(),
            other @ (ClashFacts::Refused(_) | ClashFacts::NotDerived) => {
                return Read::NotMeasured(format!("{other:?}"));
            }
        }
    }
    Read::NotMeasured("still measuring".to_owned())
}

#[test]
fn a_rod_through_a_block_is_caught_at_every_depth_and_clear_reads_zero() {
    let mut bench = Bench::new("interference");
    let block = bench.block(BLOCK);
    let rod = bench.new_part(Placement::IDENTITY);
    bench.enter(rod);
    let lit = Value::literal;
    let rod_node = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: lit(ROD_RADIUS), height: lit(ROD_LENGTH) },
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    }));
    bench.in_root();
    let pair: BTreeSet<BodyRef> = [Bench::body_ref(block), Bench::body_ref(rod_node)].into();
    let depths = [-29.5, -25.0, -20.0, -15.0, -10.0, -5.0, 0.0, 0.5, 3.0, 7.5, 9.5, 10.5, 40.0];
    let mut failures = Vec::new();
    for bottom in depths {
        let depth = Depth { bottom };
        let placement = Placement::shift(Vec3 { x: 0.0, y: 0.0, z: bottom });
        let _placed = bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: rod, placement })));
        let read = clashes(&mut bench);
        let inside = depth.inside();
        match read {
            Read::Shared(clash) if inside > 0.0 => {
                let want = Want { mm3: PI * ROD_RADIUS * ROD_RADIUS * inside, within: MEASURED };
                if !want.met_by(clash.mm3) {
                    failures.push(format!("{depth:?}: shares {:.3} mm^3, want {:.3}", clash.mm3, want.mm3));
                }
                if clash.between != pair {
                    failures.push(format!(
                        "{depth:?}: the clash is between {:?}, not the block and the rod",
                        clash.between
                    ));
                }
            }
            Read::Clear if inside <= 0.0 => {}
            Read::NotMeasured(why) => failures.push(format!("{depth:?}, {inside} mm inside: not measured, {why}")),
            other @ (Read::Shared(_) | Read::Clear) => {
                failures.push(format!("{depth:?}, {inside} mm inside: read {other:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
