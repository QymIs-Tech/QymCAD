//! What a part shows around it while it is worked in context: the components of its assembly it hides, and the
//! components of other assemblies it brings in. The one job owned here: that choice, as the part saves it.

use serde::{Deserialize, Serialize};

use super::ComponentRec;
use crate::{Id, Visibility};

/// A component hidden or shown around a part worked in context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextVisibility {
    /// The part worked in.
    pub part: Id<ComponentRec>,
    /// The component around it.
    pub other: Id<ComponentRec>,
    /// Shown or hidden there.
    pub visibility: Visibility,
}

/// A component brought into the context of a part, or taken out of it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextMember {
    /// The part worked in.
    pub part: Id<ComponentRec>,
    /// The component of another assembly.
    pub other: Id<ComponentRec>,
    /// Brought in or taken out.
    pub membership: Membership,
}

/// Whether a component stands in the context of a part beyond the part's own assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Membership {
    /// Brought in: shown around the part, picked as a neighbour is.
    Added,
    /// Taken out again.
    Removed,
}

/// THE COMPONENTS A COMPONENT HIDES AROUND IT WHILE IT IS WORKED IN CONTEXT ([`ComponentRec::context_hidden`]), each
/// hiding its whole subtree, the part a sketch of it stands on a face of staying shown; and the components of other
/// assemblies brought into that context, each with its subtree - a part of another sub-assembly a boolean meets.
/// Reported behaviour: in context only the parts of the part's own assembly could be shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenInContext {
    components: std::collections::BTreeSet<Id<ComponentRec>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    added: std::collections::BTreeSet<Id<ComponentRec>>,
}

impl HiddenInContext {
    /// Whether it hides nothing and brings nothing in.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.components.is_empty() && self.added.is_empty()
    }

    /// Whether `component` is brought into the context from another assembly.
    #[must_use]
    pub fn adds(&self, component: Id<ComponentRec>) -> bool {
        self.added.contains(&component)
    }

    /// The components brought into the context, in the order of their ids.
    pub fn added(&self) -> impl Iterator<Item = Id<ComponentRec>> + '_ {
        self.added.iter().copied()
    }

    /// `component` brought into the context or taken out of it.
    pub fn bring(&mut self, component: Id<ComponentRec>, membership: Membership) {
        match membership {
            Membership::Added => {
                self.added.insert(component);
            }
            Membership::Removed => {
                self.added.remove(&component);
            }
        }
    }

    /// Whether `component` is hidden.
    #[must_use]
    pub fn hides(&self, component: Id<ComponentRec>) -> bool {
        self.components.contains(&component)
    }

    /// How `component` stands around the component worked in context: hidden or shown.
    #[must_use]
    pub fn visibility_of(&self, component: Id<ComponentRec>) -> Visibility {
        if self.hides(component) { Visibility::Hidden } else { Visibility::Shown }
    }

    /// `component` hidden or shown again.
    pub fn set(&mut self, component: Id<ComponentRec>, visibility: Visibility) {
        match visibility {
            Visibility::Hidden => {
                self.components.insert(component);
            }
            Visibility::Shown => {
                self.components.remove(&component);
            }
        }
    }

    /// Each component hidden handed to `each` to read or rewrite (a walk of the references of a record: ids renumbered
    /// on a paste, a merge).
    pub fn walk_each(&mut self, mut each: impl FnMut(&mut Id<ComponentRec>)) {
        let mut ids: Vec<Id<ComponentRec>> = self.components.iter().copied().collect();
        for id in &mut ids {
            each(id);
        }
        self.components = ids.into_iter().collect();
        let mut added: Vec<Id<ComponentRec>> = self.added.iter().copied().collect();
        for id in &mut added {
            each(id);
        }
        self.added = added.into_iter().collect();
    }
}
