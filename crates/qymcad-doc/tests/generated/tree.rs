//! Generated trees of components with rigid placements of any size, then a component moved into another assembly:
//! the world placement of every component carries a point where the test's own walk up its parents carries it, its
//! ancestry is the walk up its parents, its children are the components naming it as parent in their order, and a
//! move into itself or into a part is refused and changes nothing.

use proptest::prelude::*;
use qymcad_doc::Nest;
use qymcad_doc::{ComponentKind, ComponentMove, ComponentRec, DocView, Grounding, History, Id, Name, Visibility};

use crate::strategies::{Branch, PROBES, carried, change, config, empty_history, tree};

/// The most a placement may carry a point away from the test's walk: twelve levels of turns and shifts of a
/// thousand millimetres keep their rounding far under it.
const NEAR: f64 = 1e-6;

/// A tree written into a document: its history and the ids of its components by place.
struct Grown {
    history: History,
    ids: Vec<Id<ComponentRec>>,
}

/// The tree written component by component.
fn grown(tree: &[Branch]) -> Grown {
    let mut history = empty_history();
    let ids = change(&mut history, |edit| {
        let root = edit.view().as_view().root();
        let mut ids: Vec<Id<ComponentRec>> = Vec::new();
        for (k, branch) in tree.iter().enumerate() {
            let parent = if branch.parent == 0 { root } else { ids[branch.parent - 1] };
            let holds = tree.iter().any(|other| other.parent == k + 1);
            let id = edit.new_id::<ComponentRec>();
            ids.push(edit.components().insert(ComponentRec {
                id,
                name: Name::Given(format!("c{k}")),
                kind: if holds { ComponentKind::Assembly } else { ComponentKind::Part },
                parent: Some(parent),
                order: branch.order,
                placement: branch.placement,
                visibility: Visibility::Shown,
                grounding: Grounding::Free,
                context_hidden: qymcad_doc::HiddenInContext::default(),
            })?);
        }
        Ok(ids)
    })
    .unwrap()
    .applied;
    Grown { history, ids }
}

/// Everything the tree of `view` must hold.
pub(crate) fn tree_holds(view: DocView<'_>) -> Result<(), TestCaseError> {
    let components = view.components();
    for component in components.store().iter() {
        let world = qymcad_doc::component_world(&view, component.id, &qymcad_doc::Authored);
        prop_assert!(world.is_ok(), "{:?}", world);
        let world = world.unwrap();
        for probe in PROBES {
            let off = (world.point(probe).to_vec() - carried(view, component.id, probe).to_vec()).length();
            prop_assert!(off <= NEAR, "{:?} carries a point {} off the walk", component.id, off);
        }
        let mut walk = vec![component.id];
        let mut at = component.parent;
        while let Some(parent) = at {
            walk.push(parent);
            at = view.component(parent).and_then(|c| c.parent);
        }
        prop_assert_eq!(components.ancestry(component.id), walk);
        let mut children: Vec<&ComponentRec> =
            components.store().iter().filter(|c| c.parent == Some(component.id)).collect();
        children.sort_by_key(|c| (c.order, c.id));
        let listed: Vec<Id<ComponentRec>> = components.children(component.id).map(|c| c.id).collect();
        prop_assert_eq!(listed, children.iter().map(|c| c.id).collect::<Vec<_>>());
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn every_component_stands_where_the_walk_up_its_parents_puts_it(tree in tree()) {
        let Grown { history, .. } = grown(&tree);
        prop_assert!(history.head().doc.audit().is_empty(), "{:?}", history.head().doc.audit());
        tree_holds(history.head().view())?;
    }

    #[test]
    fn a_component_moved_into_another_assembly_stands_where_its_new_parents_put_it(
        tree in tree(),
        which in any::<prop::sample::Index>(),
        into in any::<prop::sample::Index>(),
    ) {
        let Grown { mut history, ids } = grown(&tree);
        let component = ids[which.index(ids.len())];
        let target = into.index(ids.len() + 1);
        let into = if target == 0 { history.head().view().root() } else { ids[target - 1] };
        let before = history.head().key;
        let moved = change(&mut history, |edit| edit.components().reparent(ComponentMove { component, into }));
        let view = history.head().view();
        let inside = view.components().within(Nest { inner: into, outer: component });
        let part = view.component(into).is_some_and(|c| c.kind == ComponentKind::Part);
        if moved.is_ok() {
            prop_assert!(!part, "moved into a part");
            prop_assert_eq!(view.component(component).and_then(|c| c.parent), Some(into));
        } else {
            prop_assert!(inside || part, "a move into {:?} refused", into);
            prop_assert_eq!(history.head().key, before, "a refusal changes nothing");
        }
        prop_assert!(history.head().doc.audit().is_empty(), "{:?}", history.head().doc.audit());
        tree_holds(history.head().view())?;
    }
}
