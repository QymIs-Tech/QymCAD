//! A clone of a part and its mirror repeat every body of the part, not its last alone, and follow each as it changes.

use qymcad_doc::{AnyId, Combine, ComponentRec, CopiesMade, FeatureField, FeatureValue, Id, ValueInput, ValueKey};
use qymcad_math::Vec3;
use qymcad_math::work::WorkKind;
use qymcad_ops::{AssemblyOp, CloneComponent, MirrorPartSpec, OpRequest};

use crate::bench::{Bench, Block, work_of};

/// The volume of every body `part` owns, each to the mm^3, in the order of their keys.
fn volumes_of(bench: &Bench, part: Id<ComponentRec>) -> Vec<i64> {
    let mut volumes: Vec<i64> = bench
        .derived()
        .bodies()
        .values()
        .filter(|body| body.owner == part && body.consumed_by.is_none())
        .map(|body| {
            qymcad_value::grid_cell(body.built.mesh().volume() + 0.5, qymcad_value::CellSide::UNIT).unwrap_or(-1)
        })
        .collect();
    volumes.sort_unstable();
    volumes
}

/// The component `made` holds.
fn component_of(made: &[AnyId]) -> Option<Id<ComponentRec>> {
    made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None })
}

/// A CLONE OF A PART AND ITS MIRROR HOLD EVERY BODY OF IT: a part of two blocks apart, 10 x 10 x 10 and 10 x 10 x 5,
/// cloned and mirrored as a clone - each holds two bodies, 500 and 1000 mm^3; the first block made 20 high, each
/// holds 500 and 2000. Reported behaviour: a mirror of a part with "Create clones" copied the last body of the part
/// alone.
#[test]
fn a_clone_and_a_mirror_of_a_part_of_two_bodies_hold_both_and_follow_them() {
    let mut bench = Bench::new("clones-of-two-bodies");
    let source = bench.part();
    let first = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let _second = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 5.0 },
        at: Vec3 { x: 30.0, y: 0.0, z: 0.0 },
        combine: Combine::NewBody,
    });
    bench.settle();
    let root = bench.root();
    bench.in_root();
    let cloned =
        component_of(&bench.run(&OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root }))));
    let plane =
        qymcad_math::Plane { origin: qymcad_math::Point3 { x: 80.0, y: 0.0, z: 0.0 }, normal: qymcad_math::Unit3::X };
    let mirrored = component_of(&bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec {
        source,
        plane,
        into: root,
        made: CopiesMade::Clones,
    }))));
    bench.settle();
    let copies = [Copy { name: "clone", part: cloned }, Copy { name: "mirror", part: mirrored }];
    let mut faults = Vec::new();
    for copy in &copies {
        let held = copy.part.map(|part| volumes_of(&bench, part));
        if held.as_deref() != Some(&[500, 1000][..]) {
            faults.push(format!("the {} holds {held:?}, not [500, 1000]", copy.name));
        }
    }
    bench.enter(source);
    let height = ValueKey::Feature(FeatureValue { node: first, field: FeatureField::Height });
    let _taller = bench.set(height, ValueInput::Literal(20.0));
    bench.settle();
    for copy in &copies {
        let held = copy.part.map(|part| volumes_of(&bench, part));
        if held.as_deref() != Some(&[500, 2000][..]) {
            faults.push(format!("the first block 20 high, the {} holds {held:?}, not [500, 2000]", copy.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART STANDING MANY TIMES IS BUILT ONCE: seven clones of a block with a round edge copy no body, lay no face in
/// triangles and draw what their source draws - the same triangles in memory; the source made higher, each follows, the
/// work of the seven still that of the source alone. Reported behaviour: an engine of 248 shapes in 1295 places was
/// rebuilt for over ten minutes, each place a body of its own.
#[test]
fn seven_clones_of_a_part_cost_no_body_of_their_own() {
    let built = |clones: usize| {
        let mut bench = Bench::new(&format!("clones-cost-{clones}"));
        let source = bench.part();
        let block = bench.block(Vec3 { x: 20.0, y: 10.0, z: 5.0 });
        let root = bench.root();
        bench.in_root();
        let of_clones = work_of(|| {
            for _ in 0..clones {
                let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root })));
            }
            bench.settle();
        });
        bench.enter(source);
        let higher = work_of(|| {
            bench.height(block, 8.0);
            bench.settle();
        });
        Cloned { bench, of_clones, higher }
    };
    let alone = built(0);
    let many = built(7);
    let meshed = [&alone.higher, &many.higher].map(|work| work.of(WorkKind::FaceMeshed));
    assert!(meshed[0] >= 6, "GUARD: the faces laid in triangles are counted");
    assert_eq!(meshed[1], meshed[0], "the faces meshed as the source grew");
    let own = [WorkKind::BodyCopied, WorkKind::FaceMeshed].map(|kind| many.of_clones.of(kind));
    assert_eq!(own, [0, 0], "bodies copied and faces meshed for the clones");
    let bodies: Vec<_> = many.bench.derived().bodies().values().collect();
    assert_eq!(bodies.len(), 8, "the part and its clones");
    let drawn = |body: &qymcad_rebuild::BodyDerived| body.built.mesh().triangles().as_ptr();
    for body in &bodies {
        assert!((body.built.mesh().volume() - 1600.0).abs() < 1e-6, "a clone did not follow its source");
        assert_eq!(drawn(body), drawn(bodies[0]), "a clone holds triangles of its own");
    }
}

/// A part cloned: the work of its clones and the work of an edit of the source after.
struct Cloned {
    bench: Bench,
    of_clones: qymcad_math::work::WorkDone,
    higher: qymcad_math::work::WorkDone,
}

/// A copy of the part and what it is called in a fault.
struct Copy {
    name: &'static str,
    part: Option<Id<ComponentRec>>,
}
