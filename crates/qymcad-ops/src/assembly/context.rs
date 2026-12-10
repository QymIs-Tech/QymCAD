//! THE COMPONENTS OF OTHER ASSEMBLIES BROUGHT INTO THE CONTEXT OF A PART: a part worked in context shows the parts of
//! its own assembly around it; a component standing anywhere else in the project - a part of another sub-assembly a
//! boolean meets - is brought in by name and taken out again. The one job owned here: the check and the step of that.

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, ContextMember, DocView, Edit, Id, Membership, Nest, Refusal, RefusalPlace,
};
use qymcad_phrase::{Phrase, key};

use super::tree::component;
use crate::Applied;

/// Why `asked` may not be done: either component is gone; the part worked in is no part; a component brought in is
/// the part, an assembly holding it, one standing inside it, a component of its own assembly (already around it), one
/// brought in already or one standing inside one of those; a component taken out was never brought in.
pub(super) fn check(view: DocView<'_>, asked: ContextMember) -> Result<(), Refusal> {
    let ContextMember { part, other, membership } = asked;
    let worked = component(view, part)?;
    let beside = component(view, other)?;
    let at = RefusalPlace::Record(AnyId::Component(other));
    let refused = |words| Err(crate::operation::said(Phrase::new(words), at));
    if worked.kind != ComponentKind::Part {
        return refused(key!("op-refused-not-around"));
    }
    match membership {
        Membership::Removed if worked.context_hidden.adds(other) => Ok(()),
        Membership::Removed => refused(key!("op-refused-not-in-context")),
        Membership::Added
            if joins(view, Joining { worked, other: beside, around: &view.components().around(part) }) =>
        {
            Ok(())
        }
        Membership::Added => refused(key!("op-refused-in-context-already")),
    }
}

/// THE COMPONENTS THAT MAY BE BROUGHT INTO THE CONTEXT OF `part`, in the order of the store: every component but the
/// root, the part, the assemblies holding it, what stands inside it, the components of its own assembly (already
/// around it), those brought in already and what stands inside one of those - what the field of the tree offers and
/// the step accepts. Empty for a component that is no part.
#[must_use]
pub fn context_candidates(view: DocView<'_>, part: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
    let Some(worked) = view.component(part).filter(|c| c.kind == ComponentKind::Part) else { return Vec::new() };
    let around = view.components().around(part);
    view.components()
        .store()
        .iter()
        .filter(|other| joins(view, Joining { worked, other, around: &around }))
        .map(|other| other.id)
        .collect()
}

/// A component asked into the context of a part.
#[derive(Clone, Copy)]
struct Joining<'r> {
    /// The part worked in.
    worked: &'r ComponentRec,
    /// The component asked in.
    other: &'r ComponentRec,
    /// The components listed around the part ([`qymcad_doc::ComponentTree::around`]), read once.
    around: &'r [qymcad_doc::Around],
}

/// Whether `asked.other` may be brought into the context of `asked.worked` ([`context_candidates`]).
fn joins(view: DocView<'_>, asked: Joining<'_>) -> bool {
    let Joining { worked, other, around } = asked;
    let components = view.components();
    let holds_part = components.within(Nest { inner: worked.id, outer: other.id });
    let inside_part = components.within(Nest { inner: other.id, outer: worked.id });
    // around the part already - listed beside it or brought in, or inside one of those
    // ([`qymcad_doc::ComponentTree::holding`])
    let around = components.holding(around, other.id).is_some();
    other.parent.is_some() && !holds_part && !inside_part && !around
}

/// Brings a component into the context of a part, or takes it out ([`qymcad_doc::HiddenInContext::bring`]).
pub(super) fn apply(edit: &mut Edit<'_>, asked: ContextMember) -> Result<Applied, Refusal> {
    edit.components().set_context_member(asked)?;
    Ok(Applied::in_place())
}
