//! The names of bodies written in after a rebuild: a body built for the first time gets the name the released program
//! gave a body when it made it ([`qymcad_rebuild::first_names`]), once, so a node deleted above it later does not move
//! its number. The names go into the head without a step of their own ([`qymcad_doc::History::fill`]): they belong to
//! the step that made the bodies, and its undo takes them back. The derived data of the head stands for the head with
//! the names, so nothing is built again ([`qymcad_rebuild::Rebuilder::moved`], `Moved::Unread`): a head derived to its
//! end stays so, and a head the file held stays clean.

use std::sync::Arc;

use qymcad_doc::OpName;
use qymcad_phrase::{Phrase, key};
use qymcad_rebuild::{first_names, made_bodies};

use crate::facts::Facts;
use crate::host::SavedMark;
use crate::session::Session;

impl Session {
    /// Writes in the names of the bodies the rebuild of the head built for the first time, when the derived data is of
    /// the head and no gesture or opening runs.
    pub(crate) fn name_new_bodies(&mut self) {
        let host = &mut self.host;
        let head = host.history.head().clone();
        if host.derived.for_doc() != Some(head.rev) || host.history.gesture().is_some() || !self.loads.is_empty() {
            return;
        }
        let fresh = first_names(&head.view(), &made_bodies(&host.derived));
        if fresh.is_empty() {
            return;
        }
        let facts = Facts::new(Arc::clone(&host.derived), head.clone());
        let settle = self.settle.reading(&facts);
        let name = OpName::new(Phrase::new(key!("status-rename")));
        let filled = host.history.fill(name, &settle, &mut |edit| {
            let marks = edit.body_marks();
            for (body, name) in &fresh {
                marks.set_name(*body, name.clone());
            }
            Ok(())
        });
        let Ok(Some(named)) = filled else { return };
        if host.file.saved.key() == Some(head.key) {
            host.file.saved = SavedMark::of(named.key);
        }
        if host.computed == Some(head.key) {
            host.computed = Some(named.key);
        }
        if host.lay_for == Some(head.rev) {
            host.lay_for = Some(named.rev);
        }
        host.derived = host.rebuilder.moved(&named, qymcad_rebuild::Moved::Unread { from: head.rev });
    }
}
