//! The check of a clipboard request ([`ClipRequest`]): whether what a copy or a cut names can be taken from the
//! document as it stands. The one judge of a copy: the tool that copies asks it before the click that takes the copy,
//! and the session's clipboard door asks it before it takes anything, so a copy refused at the tool is refused at the
//! menu.

use qymcad_doc::{AnyId, DocView, Refusal, RefusalPlace};
use qymcad_phrase::{Phrase, key};

use crate::operation::said;
use crate::{ClipRequest, GeomClip};

/// Why `request` may not take what it names, or `None` when it may: a component, a sketch or a node gone; no
/// component named; the root named (the released tree did not copy it); sketch geometry the copy of picked curves refuses ([`GeomClip::of`]: nothing picked, a curve the
/// sketch does not hold). Emptying the clipboard is never refused.
#[must_use]
pub fn clip_refusal(view: &DocView<'_>, request: &ClipRequest) -> Option<Refusal> {
    match request {
        ClipRequest::Clear => None,
        ClipRequest::Components { components, how: _ } => {
            if components.is_empty() {
                return Some(said(Phrase::new(key!("clip-nothing-picked")), RefusalPlace::Whole));
            }
            if components.contains(&view.root()) {
                return Some(said(Phrase::new(key!("tree-root-not-copyable")), RefusalPlace::Whole));
            }
            components
                .iter()
                .find(|component| view.components().get(**component).is_none())
                .map(|component| Refusal::gone(AnyId::Component(*component)))
        }
        ClipRequest::Sketch { sketch, how: _ } => {
            view.sketch(*sketch).is_none().then(|| Refusal::gone(AnyId::Sketch(*sketch)))
        }
        ClipRequest::Node(node) => view.node(*node).is_none().then(|| Refusal::gone(AnyId::Node(*node))),
        ClipRequest::Geometry(pick) => match view.sketch(pick.sketch) {
            None => Some(Refusal::gone(AnyId::Sketch(pick.sketch))),
            Some(sketch) => GeomClip::of(sketch, &pick.entities, pick.base).err(),
        },
    }
}
