//! Generated trees of components with rigid placements of any size, then a component moved into another assembly:
//! the world placement of every component carries a point where the test's own walk up its parents carries it, its
//! ancestry is the walk up its parents, its children are the components naming it as parent in their order, the tree
//! walked whole lists each right before what stands in it, and a move into itself or into a part is refused and
//! changes nothing. The world placements kept for every component ([`qymcad_doc::WorldPoses`]), caught up after a
//! placement written and after a move, stand where the walk puts them, and a placement written composes again only the
//! component written and what it holds.

use proptest::prelude::*;
use qymcad_doc::Nest;
use qymcad_doc::{ComponentKind, ComponentMove, ComponentRec, DocView, Grounding, History, Id, Name, Visibility};

use qymcad_doc::{Authored, WorldAsk, WorldPoses};
use qymcad_math::work::{WorkKind, done_here};

use crate::strategies::{Branch, PROBES, carried, change, config, empty_history, placement, tree};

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
        let world = qymcad_doc::component_world(&view, component.id, &Authored);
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
        // the walk from here: itself, then the walk from each child in their order, one deeper
        let walked: Vec<Id<ComponentRec>> = components.nested(component.id).iter().map(|n| n.component.id).collect();
        let mut wanted = vec![component.id];
        for child in children {
            wanted.extend(components.nested(child.id).iter().map(|n| n.component.id));
        }
        prop_assert_eq!(walked, wanted, "the walk of the tree");
    }
    for nested in components.nested(view.root()) {
        let above = components.ancestry(nested.component.id).len() - 1;
        prop_assert_eq!(usize::from(nested.depth), above, "the depth of {:?}", nested.component.id);
    }
    prop_assert_eq!(components.nested(view.root()).len(), components.store().iter().count());
    Ok(())
}

/// Every component of `view` kept by `poses` where the test's own walk up its parents carries a point.
fn kept_where_walked(poses: &WorldPoses, view: DocView<'_>) -> Result<(), TestCaseError> {
    for component in view.components().store().iter() {
        let world = poses.world(&view, component.id);
        prop_assert!(world.is_some(), "{:?} not kept", component.id);
        let world = world.unwrap();
        for probe in PROBES {
            let off = (world.point(probe).to_vec() - carried(view, component.id, probe).to_vec()).length();
            prop_assert!(off <= NEAR, "{:?} kept a point {} off the walk", component.id, off);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn the_world_poses_kept_and_caught_up_stand_where_the_walk_puts_them_and_compose_only_what_moved(
        tree in tree(),
        which in any::<prop::sample::Index>(),
        into in any::<prop::sample::Index>(),
        to in placement(1000.0),
    ) {
        let Grown { mut history, ids } = grown(&tree);
        let none = std::collections::BTreeSet::new();
        let first = WorldPoses::of(WorldAsk { view: history.head().view(), placements: &Authored, moved: &none });
        kept_where_walked(&first, history.head().view())?;
        let component = ids[which.index(ids.len())];
        change(&mut history, |edit| edit.components().set_placement(component, to)).unwrap();
        let view = history.head().view();
        let before = done_here();
        let placed = WorldPoses::caught_up(&first, WorldAsk { view, placements: &Authored, moved: &none });
        let composed = done_here().since(before).of(WorkKind::PoseComposed);
        kept_where_walked(&placed, view)?;
        let held = view.components().store().iter().filter(|c| {
            view.components().within(Nest { inner: c.id, outer: component })
        }).count();
        prop_assert_eq!(composed, u64::try_from(held).unwrap(), "composed again past the component written");
        let target = into.index(ids.len() + 1);
        let into = if target == 0 { view.root() } else { ids[target - 1] };
        let _moved = change(&mut history, |edit| edit.components().reparent(ComponentMove { component, into }));
        let view = history.head().view();
        let moved = WorldPoses::caught_up(&placed, WorldAsk { view, placements: &Authored, moved: &none });
        kept_where_walked(&moved, view)?;
    }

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
