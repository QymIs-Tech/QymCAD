//! WHAT STANDS AROUND A PART WORKED IN CONTEXT: the components listed beside it - those of the assembly it stands in,
//! and those of other assemblies it brought into its context ([`crate::HiddenInContext::added`]) - and, for any
//! component, the listed one that is it or holds it. The one reading of "around" the tree lists, the scene shows, the
//! step of bringing in refuses and the tick of visibility accepts.

use super::ComponentTree;
use crate::{ComponentRec, Id, Nest};

/// How a component listed around a part stands there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AroundHow {
    /// A component of the assembly the part stands in, beside it.
    Beside,
    /// A component of another assembly the part brought into its context.
    BroughtIn,
}

/// The component listed around a part that holds another (or is it), and how it is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    /// The component listed.
    pub listed: Id<ComponentRec>,
    /// How it is listed.
    pub how: AroundHow,
}

impl ComponentTree {
    /// THE COMPONENTS LISTED AROUND THE PART `part` worked in context: those it brought in first, in the order of their
    /// ids, then the components of its own assembly but itself, in their order - each once: one brought in that stands
    /// inside its own assembly is listed beside it, as what it stands in. Empty for a component that is no part or the
    /// root.
    #[must_use]
    pub fn around(&self, part: Id<ComponentRec>) -> Vec<Around> {
        let Some(record) = self.get(part).filter(|record| record.kind == crate::ComponentKind::Part) else {
            return Vec::new();
        };
        let Some(parent) = record.parent else { return Vec::new() };
        let brought = record
            .context_hidden
            .added()
            .filter(|listed| !self.within(Nest { inner: *listed, outer: parent }))
            .map(|listed| Around { listed, how: AroundHow::BroughtIn });
        let beside = self
            .children(parent)
            .map(|component| component.id)
            .filter(|id| *id != part)
            .map(|listed| Around { listed, how: AroundHow::Beside })
            .collect::<Vec<Around>>();
        brought.chain(beside).collect()
    }

    /// Of the components `listed` around a part ([`ComponentTree::around`]), the one that is `other` or holds it, at any
    /// depth; `None` for a component that stands around the part in no way - what may be brought in. The list is read
    /// once by the caller, however many components it asks of.
    #[must_use]
    pub fn holding(&self, listed: &[Around], other: Id<ComponentRec>) -> Option<Around> {
        listed.iter().copied().find(|around| self.within(Nest { inner: other, outer: around.listed }))
    }
}
