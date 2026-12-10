//! WHAT A COPY OF A PART OF SEVERAL BODIES READS: a clone, a mirror and a pattern of components read every body of the
//! part through one door ([`qymcad_rebuild`]'s `Ctx::other_bodies`), each built - a body not built refuses the copy, it
//! is never made of the bodies left.

use qymcad_doc::{AnyId, Combine, ComponentRec, CopiesMade, Extent, Id, Node, Value};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{AssemblyOp, CloneComponent, MirrorPartSpec, OpRequest};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Block, Rect};

/// How a copy of the part is made.
#[derive(Clone, Copy, Debug)]
enum Made {
    Clone,
    Mirror,
    Pattern,
}

/// The node that makes the bodies of a copy: the node of the part made, or the node of the pattern.
fn maker_of(bench: &Bench, made: &[AnyId]) -> Option<Id<Node>> {
    let part = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None });
    let pattern = made.iter().find_map(|id| if let AnyId::CompPattern(p) = id { Some(*p) } else { None });
    bench.doc(|doc| match pattern {
        Some(pattern) => qymcad_doc::node_holding(doc, AnyId::CompPattern(pattern)).map(|node| node.id),
        None => doc.timeline().in_order().find(|node| Some(node.part) == part).map(|node| node.id),
    })
}

/// The bodies `node` shows.
fn shown_by(bench: &Bench, node: Id<Node>) -> usize {
    bench.derived().bodies().iter().filter(|(key, body)| key.node == node && body.consumed_by.is_none()).count()
}

/// A COPY OF A PART WITH A BODY NOT BUILT IS REFUSED, NEVER MADE OF THE BODIES LEFT: a part of two blocks apart, its
/// clone, its mirror as a clone and a pattern of two of it, each holding both blocks; a side of the square the second
/// block is extruded from deleted, the second refused - each copy is refused too and shows no body, as a copy of the
/// part is all of its bodies or none.
#[test]
fn a_copy_of_a_part_with_a_body_not_built_is_refused_never_made_of_the_bodies_left() {
    let mut faults = Vec::new();
    for made in [Made::Clone, Made::Mirror, Made::Pattern] {
        let mut bench = Bench::new(&format!("copy-of-a-body-not-built-{made:?}"));
        let source: Id<ComponentRec> = bench.part();
        let _first = bench.box_primitive(Block {
            size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
            at: Vec3::ZERO,
            combine: Combine::NewBody,
        });
        let sketch = bench.sketch();
        bench.rect(sketch, Rect { centre: Point2 { x: 35.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
        let length = Extent::Length { value: Value::literal(5.0) };
        let second = bench.prism(sketch, length, Combine::NewBody);
        bench.settle();
        let root = bench.root();
        bench.in_root();
        let request = match made {
            Made::Clone => OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root })),
            Made::Mirror => {
                let plane = qymcad_math::Plane {
                    origin: qymcad_math::Point3 { x: 80.0, y: 0.0, z: 0.0 },
                    normal: qymcad_math::Unit3::X,
                };
                OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec {
                    source,
                    plane,
                    into: root,
                    made: CopiesMade::Clones,
                }))
            }
            Made::Pattern => super::patterns::along_x(source, 2.0),
        };
        let laid = bench.run(&request);
        bench.settle();
        let Some(maker) = maker_of(&bench, &laid) else {
            faults.push(format!("{made:?}: GUARD no node makes the copy"));
            continue;
        };
        let whole = shown_by(&bench, maker);
        bench.enter(source);
        // a side of the square deleted: its extrusion is refused, its contour lost
        let side = bench.sketch_held(sketch).entities.ids().next().expect("GUARD: a side of the square");
        let items = qymcad_ops::SketchItems { entities: vec![side], ..qymcad_ops::SketchItems::default() };
        let _deleted = bench.run(&crate::bench::delete_items(sketch, items));
        bench.settle();
        let second_state = bench.state(second);
        if !matches!(second_state, Some(NodeOutcome::Failed { .. })) {
            faults.push(format!("{made:?}: GUARD the second block refused: {second_state:?}"));
            continue;
        }
        let state = bench.state(maker);
        let shown = shown_by(&bench, maker);
        let refused = matches!(state, Some(NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. }));
        if whole < 2 || !refused || shown != 0 {
            faults.push(format!(
                "{made:?}: {whole} bodies built whole; the second refused, the copy {state:?} shows {shown}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
