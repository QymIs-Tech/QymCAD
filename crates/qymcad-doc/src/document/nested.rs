//! THE TREE OF THE COMPONENTS AS A LIST: every component under one, each right before those standing in it. The one job
//! owned here: that walk, for whoever lists a project whole or copies a piece of it.

use std::collections::BTreeMap;

use super::ComponentTree;
use crate::Id;
use crate::records::ComponentRec;

/// A component of the whole tree ([`ComponentTree::nested`]) and how many assemblies of it it stands in.
#[derive(Clone, Copy, Debug)]
pub struct NestedComponent<'a> {
    /// The component.
    pub component: &'a ComponentRec,
    /// How many components it stands under: 0 for the root.
    pub depth: u16,
}

/// The place of a component among its siblings: by its number, two of one number by their ids.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SiblingPlace {
    order: u32,
    id: Id<ComponentRec>,
}

impl SiblingPlace {
    /// The place of `component`.
    pub(super) fn of(component: &ComponentRec) -> SiblingPlace {
        SiblingPlace { order: component.order, id: component.id }
    }
}

impl ComponentTree {
    /// EVERY COMPONENT UNDER `root` AND IT, as a tree lists them: each right before those standing in it, siblings in
    /// their order ([`ComponentTree::children`]). Each is listed once, so a damaged tree with a loop ends.
    #[must_use]
    pub fn nested(&self, root: Id<ComponentRec>) -> Vec<NestedComponent<'_>> {
        let mut under: BTreeMap<Id<ComponentRec>, Vec<&ComponentRec>> = BTreeMap::new();
        for component in self.store.iter() {
            if let Some(parent) = component.parent {
                under.entry(parent).or_default().push(component);
            }
        }
        let mut waiting: Vec<NestedComponent<'_>> =
            self.store.get(root).map(|component| NestedComponent { component, depth: 0 }).into_iter().collect();
        let mut listed = Vec::new();
        while let Some(next) = waiting.pop() {
            let mut children = under.remove(&next.component.id).unwrap_or_default();
            children.retain(|child| child.id != root);
            // the last sibling first, as the next listed is taken from the end
            children.sort_by_key(|child| std::cmp::Reverse(SiblingPlace::of(child)));
            let depth = next.depth.saturating_add(1);
            waiting.extend(children.into_iter().map(|component| NestedComponent { component, depth }));
            listed.push(next);
        }
        listed
    }
}
