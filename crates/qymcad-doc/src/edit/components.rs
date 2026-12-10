//! The write guard of the component tree. The tree has one root, an assembly without a parent; every other
//! component stands in an assembly; no component stands inside itself. The guard holds all three by construction:
//! there is no `&mut ComponentRec` to change a parent behind its back, only setters that check.

use crate::Nest;
use qymcad_math::Placement;

use super::{ComponentRec, Id, IdTaken, Mark, Refusal};

use crate::records::{ComponentKind, Grounding, Visibility};
use crate::{AnyId, ComponentTree, Name, StructureRefusal};

/// A component and the assembly it is to stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ComponentMove {
    /// The component moved.
    pub component: Id<ComponentRec>,
    /// The assembly it goes into.
    pub into: Id<ComponentRec>,
}

/// A write guard over the component tree of a draft.
pub struct ComponentEdit<'e> {
    tree: &'e mut ComponentTree,
    mark: Mark<'e>,
}

impl<'e> ComponentEdit<'e> {
    pub(super) fn new(tree: &'e mut ComponentTree, mark: Mark<'e>) -> ComponentEdit<'e> {
        ComponentEdit { tree, mark }
    }

    /// Puts `component` over the component of its id; nothing for a component the tree does not hold.
    pub(crate) fn put(&mut self, component: ComponentRec) {
        if self.tree.store.contains(component.id) {
            self.mark.hit();
            self.tree.store.map_mut().insert(component.id, component);
        }
    }

    /// The tree as it stands in the draft.
    #[must_use]
    pub fn tree(&self) -> &ComponentTree {
        self.tree
    }

    /// Adds a component under the parent it names.
    ///
    /// # Errors
    ///
    /// [`IdTaken`] (as a [`Refusal`]) when a component with that id exists; [`StructureRefusal::Root`] when it names no
    /// parent (the document has one root); [`StructureRefusal::Gone`] when the parent does not exist;
    /// [`StructureRefusal::PartTarget`] when the parent is a part. Its placement is held as a file reads it back, as
    /// [`ComponentEdit::set_placement`] holds one.
    pub fn insert(&mut self, mut component: ComponentRec) -> Result<Id<ComponentRec>, Refusal> {
        component.placement = Placement::from_rows(component.placement.rows());
        let id = component.id;
        if self.tree.store.contains(id) {
            return Err(IdTaken { raw: id.raw() }.into());
        }
        let parent =
            component.parent.ok_or_else(|| Refusal::structure(StructureRefusal::Root, AnyId::Component(id)))?;
        self.assembly(parent)?;
        self.mark.hit();
        self.tree.store.map_mut().insert(id, component);
        Ok(id)
    }

    /// Renames a component.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component.
    pub fn set_name(&mut self, id: Id<ComponentRec>, name: Name) -> Result<(), Refusal> {
        self.record(id)?.name = name;
        Ok(())
    }

    /// Makes a component a part or an assembly.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component; [`StructureRefusal::Root`] when the root is to
    /// become a part; [`StructureRefusal::InUse`] when an assembly that holds components is to become a part.
    pub fn set_kind(&mut self, id: Id<ComponentRec>, kind: ComponentKind) -> Result<(), Refusal> {
        if kind == ComponentKind::Part {
            if id == self.tree.root {
                return Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(id)));
            }
            let users: Vec<AnyId> = self.tree.children(id).map(|c| AnyId::Component(c.id)).collect();
            if !users.is_empty() {
                return Err(Refusal::structure(StructureRefusal::InUse { users }, AnyId::Component(id)));
            }
        }
        self.record(id)?.kind = kind;
        Ok(())
    }

    /// Moves a component into another assembly.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Root`] for the root; [`StructureRefusal::Gone`] when either does not exist;
    /// [`StructureRefusal::PartTarget`] when the new parent is a part; [`StructureRefusal::Cycle`] when the new parent
    /// stands inside the component.
    pub fn reparent(&mut self, change: ComponentMove) -> Result<(), Refusal> {
        let ComponentMove { component: id, into: parent } = change;
        if id == self.tree.root {
            return Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(id)));
        }
        if !self.tree.store.contains(id) {
            return Err(Refusal::gone(AnyId::Component(id)));
        }
        self.assembly(parent)?;
        if self.tree.within(Nest { inner: parent, outer: id }) {
            return Err(Refusal::structure(StructureRefusal::Cycle, AnyId::Component(id)));
        }
        self.record(id)?.parent = Some(parent);
        Ok(())
    }

    /// Sets a component's place among the components of its parent ([`ComponentRec::order`]).
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component.
    pub fn set_order(&mut self, id: Id<ComponentRec>, order: u32) -> Result<(), Refusal> {
        self.record(id)?.order = order;
        Ok(())
    }

    /// Places a component in its parent. The placement is held as a file reads it back ([`Placement::from_rows`]): a
    /// rotation drifted off orthonormal by a chain of products (a few units of the last place per product) is repaired
    /// here rather than at the next open, so the document saved and opened is the document held.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component.
    pub fn set_placement(&mut self, id: Id<ComponentRec>, placement: Placement) -> Result<(), Refusal> {
        self.record(id)?.placement = Placement::from_rows(placement.rows());
        Ok(())
    }

    /// Shows or hides a component.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component.
    pub fn set_visibility(&mut self, id: Id<ComponentRec>, visibility: Visibility) -> Result<(), Refusal> {
        self.record(id)?.visibility = visibility;
        Ok(())
    }

    /// Grounds a component or frees it.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when there is no such component.
    pub fn set_grounding(&mut self, id: Id<ComponentRec>, grounding: Grounding) -> Result<(), Refusal> {
        self.record(id)?.grounding = grounding;
        Ok(())
    }

    /// Takes a component out of the tree and answers it. Only a component holding nothing comes out: the delete
    /// operation takes the content first, by one policy for every record.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Root`] for the root; [`StructureRefusal::Gone`] when there is no such component;
    /// [`StructureRefusal::InUse`] when components stand in it.
    pub fn remove(&mut self, id: Id<ComponentRec>) -> Result<ComponentRec, Refusal> {
        if id == self.tree.root {
            return Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(id)));
        }
        let users: Vec<AnyId> = self.tree.children(id).map(|c| AnyId::Component(c.id)).collect();
        if !users.is_empty() {
            return Err(Refusal::structure(StructureRefusal::InUse { users }, AnyId::Component(id)));
        }
        if !self.tree.store.contains(id) {
            return Err(Refusal::gone(AnyId::Component(id)));
        }
        self.mark.hit();
        // the parts that hid it in their context forget it: no reference to a component gone is left
        for other in self.tree.store.map_mut().values_mut() {
            other.context_hidden.set(id, Visibility::Shown);
            other.context_hidden.bring(id, crate::Membership::Removed);
        }
        self.tree.store.map_mut().remove(&id).ok_or_else(|| Refusal::gone(AnyId::Component(id)))
    }

    /// A component hidden or shown again around a part while the part is worked in context
    /// ([`crate::HiddenInContext`]).
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when either component is gone.
    pub fn set_context_visibility(&mut self, change: crate::ContextVisibility) -> Result<(), Refusal> {
        if !self.tree.store.contains(change.other) {
            return Err(Refusal::gone(AnyId::Component(change.other)));
        }
        self.record(change.part)?.context_hidden.set(change.other, change.visibility);
        Ok(())
    }

    /// A component of another assembly brought into the context of a part, or taken out again
    /// ([`crate::HiddenInContext::bring`]). Which component may come in is the operation's to judge.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Gone`] when either component is gone.
    pub fn set_context_member(&mut self, change: crate::ContextMember) -> Result<(), Refusal> {
        if !self.tree.store.contains(change.other) {
            return Err(Refusal::gone(AnyId::Component(change.other)));
        }
        self.record(change.part)?.context_hidden.bring(change.other, change.membership);
        Ok(())
    }

    /// Refuses unless `id` is an assembly of the tree.
    fn assembly(&self, id: Id<ComponentRec>) -> Result<(), Refusal> {
        match self.tree.store.get(id).map(|c| c.kind) {
            Some(ComponentKind::Assembly) => Ok(()),
            Some(ComponentKind::Part) => Err(Refusal::structure(StructureRefusal::PartTarget, AnyId::Component(id))),
            None => Err(Refusal::gone(AnyId::Component(id))),
        }
    }

    fn record(&mut self, id: Id<ComponentRec>) -> Result<&mut ComponentRec, Refusal> {
        if !self.tree.store.contains(id) {
            return Err(Refusal::gone(AnyId::Component(id)));
        }
        self.mark.hit();
        self.tree.store.map_mut_at(id).get_mut(&id).ok_or_else(|| Refusal::gone(AnyId::Component(id)))
    }
}
