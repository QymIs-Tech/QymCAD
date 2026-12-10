//! The rows under "In context": what the part brought in from other assemblies first, then its neighbours.

use super::*;

/// WHAT A PART BRINGS INTO ITS CONTEXT STANDS FIRST: a part worked in context inside a sub-assembly of the root, a
/// neighbour beside it there, and a part of a second sub-assembly brought into its context - the rows of the context
/// are the part brought in, then the neighbour. Reported behaviour: what the field added stood at the end of the list,
/// under the neighbours.
#[test]
fn what_a_part_brings_into_its_context_stands_first_under_the_heading() {
    let mut start = start();
    let root = start.root;
    let held = run(&mut start.history, &mut |edit| {
        let home = component(edit, root, auto(NameKind::Assembly))?;
        edit.components().set_kind(home, ComponentKind::Assembly)?;
        let worked = component(edit, home, auto(NameKind::Part))?;
        let beside = component(edit, home, auto(NameKind::Part))?;
        let other = component(edit, root, auto(NameKind::Assembly))?;
        edit.components().set_kind(other, ComponentKind::Assembly)?;
        let far = component(edit, other, auto(NameKind::Part))?;
        let member = qymcad_doc::ContextMember { part: worked, other: far, membership: qymcad_doc::Membership::Added };
        edit.components().set_context_member(member)?;
        Ok(Brought { worked, beside, far })
    });
    let now = start.history.head();
    let input = TreeInput {
        doc: now.view(),
        numbers: &now.evaluation,
        facts: &Facts::default(),
        context: held.worked,
        around: qymcad_scene::Neighbours::Ghosted,
    };
    let around: Vec<AnyId> =
        rows(&input).into_iter().filter(|row| row.group == Group::Context).map(|row| row.id).collect();
    assert_eq!(around, [held.far, held.beside].map(AnyId::Component));
}

/// The part worked in context, its neighbour in its sub-assembly, and the part of another sub-assembly it brought in.
struct Brought {
    worked: Id<ComponentRec>,
    beside: Id<ComponentRec>,
    far: Id<ComponentRec>,
}
