//! The step name of every request of the assembly, read from the document as it stands before the change. A record
//! a tool makes takes the step name the released Assembly gave that tool ("Joint", "Connector", "Group", "Width",
//! "Tangent", "Relation", "Component pattern", "Mirrored copy", "Ground"); a part led by its joints "Editing the joint",
//! a part placed "Moving the component".
//!
//! An automatic name is a kind and an ordinal ([`qymcad_doc::Name::Auto`]), given by the one numbering rule of the
//! program (`crate::naming`); the words are the document's [`display_name`], so a joint made rigid and switched to
//! revolute is called a revolute here as everywhere else.

use qymcad_doc::{
    AnyId, CompPatternRec, ComponentRec, ConnectorRec, DocView, ExternalRefRec, Grounding, Id, JointRec, MateRec,
    RelationRec, Visibility, body_display_name,
};
use qymcad_phrase::{Arg, Phrase, key};

use crate::{AssemblyOp, CompPatternSpec, MateSpec, SetGrounding, SetVisibility, VisibilityTarget};

/// The step name of a request.
pub(super) fn step(op: &AssemblyOp, view: DocView<'_>) -> Phrase {
    match op {
        AssemblyOp::NewPart(_) => Phrase::new(key!("op-new-part")),
        AssemblyOp::NewAssembly(_) => Phrase::new(key!("op-new-assembly")),
        AssemblyOp::Clone(clone) => Phrase::new(key!("op-clone-component")).with("name", component(view, clone.source)),
        // the released window's words, as every delete names its step
        AssemblyOp::Delete(_) => Phrase::new(key!("status-delete-component")),
        // the released window named every drop in the tree alike
        AssemblyOp::Reparent(_) | AssemblyOp::Reorder(_) | AssemblyOp::Group(_) => Phrase::new(key!("tree-drop-step")),
        AssemblyOp::Place(_) => Phrase::new(key!("status-move-component")),
        AssemblyOp::Ground(SetGrounding { component: _, grounding: Grounding::Grounded | Grounding::Free }) => {
            Phrase::new(key!("jt-ground-btn"))
        }
        AssemblyOp::Visibility(SetVisibility { target, visibility }) => match (target, visibility) {
            (VisibilityTarget::One(id), Visibility::Shown) => {
                Phrase::new(key!("op-show-component")).with("name", component(view, *id))
            }
            (VisibilityTarget::One(id), Visibility::Hidden) => {
                Phrase::new(key!("op-hide-component")).with("name", component(view, *id))
            }
            (VisibilityTarget::All, Visibility::Shown) => Phrase::new(key!("op-show-all-components")),
            (VisibilityTarget::All, Visibility::Hidden) => Phrase::new(key!("op-hide-all-components")),
            (VisibilityTarget::Body(body), Visibility::Shown) => {
                Phrase::new(key!("op-show-component")).with("name", body_display_name(&view, *body))
            }
            (VisibilityTarget::Body(body), Visibility::Hidden) => {
                Phrase::new(key!("op-hide-component")).with("name", body_display_name(&view, *body))
            }
            (VisibilityTarget::InContext { part: _, other }, Visibility::Shown) => {
                Phrase::new(key!("op-show-in-context")).with("name", component(view, *other))
            }
            (VisibilityTarget::InContext { part: _, other }, Visibility::Hidden) => {
                Phrase::new(key!("op-hide-in-context")).with("name", component(view, *other))
            }
        },
        AssemblyOp::ContextMember(member) => {
            let words = match member.membership {
                qymcad_doc::Membership::Added => key!("op-add-to-context"),
                qymcad_doc::Membership::Removed => key!("op-remove-from-context"),
            };
            Phrase::new(words).with("name", component(view, member.other))
        }
        // the released window's words for a rename in the tree
        AssemblyOp::Rename(_) => Phrase::new(key!("status-rename")),
        AssemblyOp::AddJoint(_) => Phrase::new(key!("jt-joint-btn")),
        AssemblyOp::ChangeJoint(change) => Phrase::new(key!("op-change-joint")).with("name", joint(view, change.joint)),
        AssemblyOp::DeleteJoint(_) | AssemblyOp::DeleteMate(_) | AssemblyOp::DeleteRelation(_) => {
            Phrase::new(key!("status-delete-joint"))
        }
        AssemblyOp::AddConnector(_) => Phrase::new(key!("j-conn-made")),
        AssemblyOp::ChangeConnector(change) => {
            Phrase::new(key!("op-change-connector")).with("name", connector(view, change.connector))
        }
        AssemblyOp::DeleteConnector(id) => Phrase::new(key!("op-delete-connector")).with("name", connector(view, *id)),
        AssemblyOp::AddMate(mate) => match mate.kind {
            MateSpec::Group { .. } => Phrase::new(key!("j-group-made")),
            MateSpec::Width(_) => Phrase::new(key!("j-width-made")),
            MateSpec::Tangent(_) => Phrase::new(key!("j-tangent-made")),
        },
        AssemblyOp::ChangeMate(change) => Phrase::new(key!("op-change-mate")).with("name", mate(view, change.mate)),
        AssemblyOp::AddRelation(_) => Phrase::new(key!("j-relation-made")),
        AssemblyOp::ChangeRelation(change) => {
            Phrase::new(key!("op-change-relation")).with("name", relation(view, change.relation))
        }
        AssemblyOp::Pattern(CompPatternSpec { pattern: None, .. }) => Phrase::new(key!("f-comp-array")),
        AssemblyOp::Pattern(CompPatternSpec { pattern: Some(id), .. }) => {
            Phrase::new(key!("op-change-comp-pattern")).with("name", comp_pattern(view, *id))
        }
        AssemblyOp::DeletePattern(id) => {
            Phrase::new(key!("op-delete-comp-pattern")).with("name", comp_pattern(view, *id))
        }
        AssemblyOp::MirrorPart(_) => Phrase::new(key!("mp-title")),
        AssemblyOp::AddExternalRef(reference) => {
            Phrase::new(key!("op-add-external-ref")).with("name", component(view, reference.consumer))
        }
        // the released window's words for the break of a reference
        AssemblyOp::BreakExternalRef(_) => Phrase::new(key!("cmdname-break-ref")),
        AssemblyOp::RemoveExternalRef(id) => {
            Phrase::new(key!("op-remove-external-ref")).with("name", reference_consumer(view, *id))
        }
        AssemblyOp::Pull(_) => Phrase::new(key!("status-edit-joint")),
    }
}

/// The name of a component as a phrase argument.
fn component(view: DocView<'_>, id: Id<ComponentRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::Component(id))
}

/// The name of a joint as a phrase argument.
fn joint(view: DocView<'_>, id: Id<JointRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::Joint(id))
}

/// The name of a connector as a phrase argument.
fn connector(view: DocView<'_>, id: Id<ConnectorRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::Connector(id))
}

/// The name of a mate as a phrase argument.
fn mate(view: DocView<'_>, id: Id<MateRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::Mate(id))
}

/// The name of a relation as a phrase argument.
fn relation(view: DocView<'_>, id: Id<RelationRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::Relation(id))
}

/// The name of a pattern of components as a phrase argument.
fn comp_pattern(view: DocView<'_>, id: Id<CompPatternRec>) -> Arg {
    qymcad_doc::display_name_arg(&view, AnyId::CompPattern(id))
}

/// The name of the component that reads through a reference, as a phrase argument.
fn reference_consumer(view: DocView<'_>, id: Id<ExternalRefRec>) -> Arg {
    match view.external_ref(id) {
        Some(reference) => component(view, reference.consumer),
        None => Arg::Text(String::new()),
    }
}
