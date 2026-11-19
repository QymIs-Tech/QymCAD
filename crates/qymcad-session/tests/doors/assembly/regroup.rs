//! The tree of an assembly changed by hand: a component moved among its siblings only, grouped with siblings of one
//! parent only, moved into another assembly where it stands in the world, never into what it holds.

use qymcad_doc::Name;
use qymcad_math::{Point3, Vec3};
use qymcad_ops::{GroupInto, ReorderComponent, Reparent, SiblingPlace};

use super::*;

/// The origin of `component` in the world, as authored.
fn world_origin(bench: &Bench, component: Id<ComponentRec>) -> Point3 {
    let read = bench.session.read();
    let item = qymcad_doc::ItemRef::Record(AnyId::Component(component));
    let world = qymcad_doc::world_by(&read.doc(), item, &qymcad_doc::Authored).expect("a component placed");
    world.point(Point3::ORIGIN)
}

/// The words `request` is refused in, check and run alike.
fn refused_with(bench: &mut Bench, request: &OpRequest) -> String {
    format!("{:?}", bench.refused(request).phrase())
}

/// The ids of the components standing in `parent`, in their order.
fn children_of(bench: &Bench, parent: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
    bench.session.read().doc().components().children(parent).map(|c| c.id).collect()
}

/// A COMPONENT MOVES AMONG ITS SIBLINGS ONLY: three parts of the root; the last put after the first stands second;
/// one put after itself, or after a part of a subassembly, is refused in its words and nothing moves.
#[test]
fn a_component_moves_among_its_siblings_only() {
    let mut bench = Bench::new("tree-reorder");
    let root = bench.root();
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    let third = bench.new_part(Placement::IDENTITY);
    let sub = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent { parent: root, placement: Placement::IDENTITY })),
    );
    let inner = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: sub, placement: Placement::IDENTITY })),
    );
    bench.in_root();
    let reorder = |component, place| OpRequest::Assembly(AssemblyOp::Reorder(ReorderComponent { component, place }));
    let _moved = bench.run(&reorder(third, SiblingPlace::After(first)));
    let order = children_of(&bench, root);
    let mut failures = Vec::new();
    if order.iter().position(|c| *c == third) != Some(1) || order.iter().position(|c| *c == second) != Some(2) {
        failures.push(format!("the last put after the first: {order:?}"));
    }
    let itself = refused_with(&mut bench, &reorder(second, SiblingPlace::After(second)));
    if !itself.contains("component-after-itself") {
        failures.push(format!("after itself: {itself}"));
    }
    let across = refused_with(&mut bench, &reorder(second, SiblingPlace::After(inner)));
    if !across.contains("component-not-sibling") {
        failures.push(format!("after a part of a subassembly: {across}"));
    }
    if children_of(&bench, root) != order {
        failures.push(format!("a refused move changed the order: {:?}", children_of(&bench, root)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A GROUP IS OF SIBLINGS, TWO AT LEAST: a group of one part is refused and leaves no empty assembly behind; a part of
/// the root and one of a subassembly are refused together; two parts of the root grouped stand in a new subassembly
/// and where they stood in the world.
#[test]
fn a_group_takes_two_siblings_or_more_and_keeps_them_in_place() {
    let mut bench = Bench::new("tree-group");
    let root = bench.root();
    let first = bench.part();
    let second = bench.new_part(Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    let sub = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent { parent: root, placement: Placement::IDENTITY })),
    );
    let inner = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: sub, placement: Placement::IDENTITY })),
    );
    bench.in_root();
    let group = |members| {
        OpRequest::Assembly(AssemblyOp::Group(GroupInto { members, name: Name::Given(String::from("Group")) }))
    };
    let mut failures = Vec::new();
    let count = |bench: &Bench| bench.session.read().doc().components().store().len();
    let before = count(&bench);
    let one = refused_with(&mut bench, &group(vec![first]));
    if !one.contains("group-too-few") || count(&bench) != before {
        failures.push(format!("a group of one: {one}, {} components after {before}", count(&bench)));
    }
    let apart = refused_with(&mut bench, &group(vec![first, inner]));
    if !apart.contains("group-parents-differ") {
        failures.push(format!("a group of two parents: {apart}"));
    }
    let was = world_origin(&bench, second);
    let _grouped = bench.run(&group(vec![first, second]));
    let parents: Vec<Option<Id<ComponentRec>>> = {
        let read = bench.session.read();
        let components = read.doc().components();
        [first, second].iter().map(|c| components.get(*c).and_then(|rec| rec.parent)).collect()
    };
    let one_new = parents[0].is_some_and(|p| p != root) && parents[0] == parents[1];
    if !one_new {
        failures.push(format!("the grouped parts stand in {parents:?}, not one new subassembly"));
    }
    if world_origin(&bench, second).distance(was) > 1e-9 {
        failures.push(format!("the second part moved from {was:?} to {:?}", world_origin(&bench, second)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A COMPONENT MOVED INTO ANOTHER ASSEMBLY STAYS WHERE IT STANDS: a part at x = 50 moved into a subassembly standing at
/// x = 10 still stands at 50 in the world; the subassembly moved into its own part is refused.
#[test]
fn a_component_moved_into_another_assembly_stays_where_it_stands() {
    let mut bench = Bench::new("tree-reparent");
    let root = bench.root();
    let part = bench.new_part(Placement::shift(Vec3 { x: 50.0, y: 0.0, z: 0.0 }));
    let sub = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent {
            parent: root,
            placement: Placement::shift(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        })),
    );
    bench.in_root();
    let was = world_origin(&bench, part);
    let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Reparent(Reparent { component: part, into: sub })));
    let mut failures = Vec::new();
    let parent = bench.session.read().doc().components().get(part).and_then(|c| c.parent);
    if parent != Some(sub) {
        failures.push(format!("the part stands in {parent:?}, not the subassembly"));
    }
    if world_origin(&bench, part).distance(was) > 1e-9 {
        failures.push(format!("the part moved from {was:?} to {:?}", world_origin(&bench, part)));
    }
    let inner = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent { parent: sub, placement: Placement::IDENTITY })),
    );
    bench.in_root();
    let cycle =
        refused_with(&mut bench, &OpRequest::Assembly(AssemblyOp::Reparent(Reparent { component: sub, into: inner })));
    if !cycle.contains("structure-cycle") {
        failures.push(format!("the subassembly moved into what it holds: {cycle}"));
    }
    let parent = bench.session.read().doc().components().get(sub).and_then(|c| c.parent);
    if parent != Some(root) {
        failures.push(format!("a refused move left the subassembly in {parent:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
