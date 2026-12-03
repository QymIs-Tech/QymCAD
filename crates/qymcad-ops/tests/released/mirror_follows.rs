//! A NODE WORKS ON THE BODY OF ITS OWN PART, AND A MIRRORED PART FOLLOWS ITS SOURCE: a pocket in the first of two
//! parts cuts the first part's block and leaves the second's whole, though the second's block was made later; a part
//! mirrored from a block stands after the block in the order of building, holds the block's volume, and once the
//! source grows by a second box it holds the grown volume and still stands after every node of the source.

use qymcad_doc::{AnyId, BodyRef, BodySlot, Combine, CopiesMade, FeatureKind, Id, Node, Target};
use qymcad_math::{Length, Placement, Plane, Point3, Unit3, Vec3};
use qymcad_ops::{AssemblyOp, MirrorPartSpec, OpRequest};

use crate::bench::{Bench, Block, Pocket};

#[test]
fn a_pocket_in_the_first_of_two_parts_cuts_the_first_parts_block_alone() {
    let mut bench = Bench::new("ported-mirror-own-part");
    let first = bench.part();
    let near = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let _far = bench.block_in(second, Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    bench.enter(first);
    let _pocket = bench.pocket(near, Pocket { half: 3.0, depth: Length::mm(4.0) });
    bench.settle();
    let mut faults = Vec::new();
    if (bench.part_volume(first) - (4000.0 - 36.0 * 4.0)).abs() > 1e-6 {
        faults.push(format!("the first part holds {}, not its block less the pocket", bench.part_volume(first)));
    }
    if (bench.part_volume(second) - 4000.0).abs() > 1e-6 {
        faults.push(format!("the second part holds {}, not its block whole", bench.part_volume(second)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The node of `part` that makes its mirrored body.
fn mirror_node(bench: &Bench, part: Id<qymcad_doc::ComponentRec>) -> Id<Node> {
    bench.doc(|doc| {
        doc.timeline()
            .in_order()
            .find(|n| n.part == part && matches!(n.kind, FeatureKind::MirrorPart(_)))
            .map(|n| n.id)
            .expect("the node of the mirror")
    })
}

/// Whether `node` stands after every node of `part` in the order of building.
fn after_every_node_of(bench: &Bench, node: Id<Node>, part: Id<qymcad_doc::ComponentRec>) -> bool {
    bench.doc(|doc| {
        let order = doc.timeline().build_order();
        let own = |n: Id<Node>| order.of(BodyRef { node: n, slot: BodySlot::OWN });
        doc.timeline().in_order().filter(|n| n.part == part).all(|n| own(n.id) < own(node))
    })
}

#[test]
fn a_mirrored_part_follows_its_source_and_stands_after_it() {
    let mut bench = Bench::new("ported-mirror-follows");
    let source = bench.part();
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let root = bench.root();
    bench.in_root();
    let plane = Plane { origin: Point3 { x: 50.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec {
        source,
        plane,
        into: root,
        made: CopiesMade::Clones,
    })));
    let mirrored = made
        .iter()
        .find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None })
        .expect("the mirrored part");
    bench.settle();
    let node = mirror_node(&bench, mirrored);
    let mut faults = Vec::new();
    if !after_every_node_of(&bench, node, source) {
        faults.push("the mirror stands before a node of its source in the order of building".to_owned());
    }
    if (bench.part_volume(mirrored) - 2000.0).abs() > 1e-6 {
        faults.push(format!("the mirror holds {}, not the block's 2000", bench.part_volume(mirrored)));
    }
    bench.enter(source);
    let _grown = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 5.0 },
        // against the block's side at x 10: the block and the box stand on XY about where they are put
        at: Vec3 { x: 15.0, y: 0.0, z: 0.0 },
        combine: Combine::Add(Target::PartBody),
    });
    bench.settle();
    let grown = bench.part_volume(source);
    if (grown - 2500.0).abs() > 1e-6 {
        faults.push(format!("setup: the source grown holds {grown}, not 2500"));
    }
    if (bench.part_volume(mirrored) - grown).abs() > 1e-6
        || bench.state(node).is_some_and(|o| !matches!(o, qymcad_rebuild::NodeOutcome::Built))
    {
        faults.push(format!(
            "the source grown to {grown}, the mirror holds {} ({:?})",
            bench.part_volume(mirrored),
            bench.state(node)
        ));
    }
    if !after_every_node_of(&bench, node, source) {
        faults.push("the source grown, the mirror stands before a node of it in the order of building".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
