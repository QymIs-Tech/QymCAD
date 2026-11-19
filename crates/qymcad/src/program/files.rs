//! THE RECENT FILES AND THE WHOLE SELECTION, wired: a file of the recent list opened through the settings' door that
//! tells a file gone from the disk ([`qymcad_settings::SettingsStore::open_recent`]) and the session's files door; a
//! file the session opened or saved remembered by the same store; everything of what is open selected.

use std::path::Path;

use qymcad_doc::{AnyId, ItemRef};
use qymcad_notice::{Notice, Source};
use qymcad_select::{Picked, SelectionChange, SelectionOp};
use qymcad_session::FileRequest;
use qymcad_settings::RecentOpen;

use super::Program;
use crate::panels::tree;

impl Program {
    /// A FILE OF THE RECENT LIST: opened when it is there; gone, it is said and leaves the list.
    pub(crate) fn open_recent(&mut self, path: &Path) {
        match self.world.store.open_recent(path) {
            RecentOpen::There(path) => self.file(FileRequest::Open(path)),
            RecentOpen::Gone(gone) => self.say(Notice::of(&gone), Source::File),
        }
    }

    /// THE RECENT LIST EMPTIED.
    pub(crate) fn clear_recent(&mut self) {
        if let qymcad_settings::Saved::NotWritten(refusal) = self.world.store.remember(|machine| machine.recent.clear())
        {
            self.say(Notice::of(&refusal), Source::Window);
        }
    }

    /// THE FILE OF THE DOCUMENT REMEMBERED among the recent files once the session holds it: a file opened, or saved
    /// under a new name. Read every frame; the store writes only when the list changes.
    pub(crate) fn remember_file(&mut self) {
        let Some(path) = self.world.session.read().file().path.clone() else { return };
        if self.hand.remembered.as_ref() == Some(&path) {
            return;
        }
        self.hand.remembered = Some(path.clone());
        if let qymcad_settings::Saved::NotWritten(refusal) = self.world.store.remember_opened(&path) {
            self.say(Notice::of(&refusal), Source::Window);
        }
    }

    /// EVERYTHING OF WHAT IS OPEN SELECTED: the curves of the open sketch and its lone points (no curve stands on
    /// them, the frame's left out), else every row of the tree.
    pub(crate) fn select_all(&mut self) {
        let rows = tree::order(&self.world);
        let items: Vec<Picked> = match self.world.sketch() {
            Some(sketch) => {
                let read = self.world.session.read();
                read.doc()
                    .sketch(sketch)
                    .map(|record| {
                        let curves = record.entities.ids().map(|entity| ItemRef::Record(AnyId::Entity(entity)));
                        let lone = record.lone_points().map(|point| ItemRef::Record(AnyId::SketchPoint(point.id)));
                        curves.chain(lone).map(Picked::whole).collect()
                    })
                    .unwrap_or_default()
            }
            None => qymcad_select::RowOrder::rows(&rows).to_vec(),
        };
        self.world.session.select(SelectionChange::of(SelectionOp::Replace, items), &rows);
    }
}
