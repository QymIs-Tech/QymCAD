//! THE ONE SHELL OF THE PROGRAM: the layout, what fills its places, the dialog host and the modal stack, as state that
//! lives as long as the window and changes through [`Shell::register`], [`Shell::withdraw`] and [`Shell::request`].

use std::collections::{BTreeMap, BTreeSet};

use qymcad_settings::PanelKey;
use qymcad_settings::hotkeys::Focus;

use crate::ask::ShellRequest;
use crate::contribution::{Card, CardKey, Content, Contribution, ContributionId};
use crate::dialog::{DialogHost, DialogId, Shown};
use crate::draw::Record;
use crate::frame::LayoutNews;
use crate::layout::Layout;
use crate::modal::ModalStack;
use crate::refusal::{RegisterRefusal, ShellRefusal};

/// What fills a registered place, and whose it is.
pub(crate) struct Filled<A> {
    pub(crate) content: Content<A>,
    pub(crate) owner: ContributionId,
}

/// A registered card, and whose it is.
pub(crate) struct CardEntry<A> {
    pub(crate) key: CardKey,
    pub(crate) card: Box<dyn Card<A>>,
    pub(crate) owner: ContributionId,
}

/// THE SHELL, generic over the program's request type `A`. One instance for the life of the window: the layout is its
/// state, not rebuilt for each frame or each question.
pub struct Shell<A> {
    pub(crate) layout: Layout,
    pub(crate) contents: BTreeMap<PanelKey, Filled<A>>,
    pub(crate) cards: Vec<CardEntry<A>>,
    pub(crate) dialogs: DialogHost<A>,
    pub(crate) modals: ModalStack,
    pub(crate) contributions: Vec<ContributionId>,
    pub(crate) record: Record,
    /// The requests of a pass the toolkit discards, kept for the pass it shows: the clicks of a frame reach only its
    /// first pass, and a frame applies its requests once.
    pub(crate) held: Vec<A>,
    /// Whether a widget held the keyboard as the last frame ended.
    pub(crate) keyboard: Focus,
}

impl<A> Default for Shell<A> {
    fn default() -> Shell<A> {
        Shell {
            layout: Layout::default(),
            contents: BTreeMap::new(),
            cards: Vec::new(),
            dialogs: DialogHost::default(),
            modals: ModalStack::default(),
            contributions: Vec::new(),
            record: Record::default(),
            held: Vec::new(),
            keyboard: Focus::Free,
        }
    }
}

impl<A> Shell<A> {
    /// An empty shell: no place, no dialog, nothing held.
    #[must_use]
    pub fn new() -> Shell<A> {
        Shell::default()
    }

    /// REGISTER A CONTRIBUTION: its panels into their places, its cards, its dialogs. Whole or not at all: a key that is
    /// already taken - by another contribution or twice by this one - refuses the whole contribution.
    ///
    /// # Errors
    /// [`RegisterRefusal`] naming the first key taken.
    pub fn register(&mut self, contribution: &dyn Contribution<A>) -> Result<(), RegisterRefusal> {
        let owner = contribution.id();
        if self.contributions.contains(&owner) {
            return Err(RegisterRefusal::ContributionTaken { id: owner });
        }
        let panels = contribution.panels();
        let cards = contribution.cards();
        let dialogs = contribution.dialogs();
        let mut panel_keys = BTreeSet::new();
        for spec in &panels {
            if self.contents.contains_key(&spec.key) || !panel_keys.insert(spec.key.clone()) {
                return Err(RegisterRefusal::PanelTaken { key: spec.key.clone() });
            }
        }
        let mut card_keys = BTreeSet::new();
        for spec in &cards {
            if self.cards.iter().any(|entry| entry.key == spec.key) || !card_keys.insert(spec.key.clone()) {
                return Err(RegisterRefusal::CardTaken { key: spec.key.clone() });
            }
        }
        let mut dialog_ids = BTreeSet::new();
        for dialog in &dialogs {
            let id = dialog.id();
            if self.dialogs.has(&id) || !dialog_ids.insert(id.clone()) {
                return Err(RegisterRefusal::DialogTaken { id });
            }
        }
        for spec in panels {
            self.layout.add(spec.key.clone(), spec.place);
            self.contents.insert(spec.key, Filled { content: spec.content, owner: owner.clone() });
        }
        for spec in cards {
            self.cards.push(CardEntry { key: spec.key, card: spec.card, owner: owner.clone() });
        }
        for dialog in dialogs {
            self.dialogs.add(&owner, dialog);
        }
        self.contributions.push(owner);
        Ok(())
    }

    /// WITHDRAW A CONTRIBUTION whole - an add-on switched off: its panels, cards and dialogs leave, an open modal dialog
    /// of it leaves the modal stack. The person's layout records of its panels stay, so they come back where the person
    /// put them. Withdrawing what is not registered changes nothing.
    pub fn withdraw(&mut self, id: &ContributionId) {
        let keys: Vec<PanelKey> =
            self.contents.iter().filter(|(_, filled)| &filled.owner == id).map(|(key, _)| key.clone()).collect();
        for key in &keys {
            self.layout.remove(key);
            self.contents.remove(key);
        }
        self.cards.retain(|entry| &entry.owner != id);
        self.dialogs.withdraw(id, &mut self.modals);
        self.contributions.retain(|registered| registered != id);
    }

    /// THE ONE DOOR OF EVERY CHANGE OF THE SHELL'S STATE: the frame sends here what panels and dialogs asked, and the
    /// program sends here what it asks between frames (the file chooser it opened, the saved layout it read).
    ///
    /// # Errors
    /// [`ShellRefusal`] when the request cannot be honoured; nothing changed then.
    pub fn request(&mut self, request: ShellRequest) -> Result<LayoutNews, ShellRefusal> {
        match request {
            ShellRequest::Layout(change) => self.layout.change(change),
            ShellRequest::LayoutMode(mode) => {
                self.layout.set_mode(mode);
                Ok(LayoutNews::Unchanged)
            }
            ShellRequest::Open(id) => self.dialogs.open(&id, &mut self.modals).map(|()| LayoutNews::Unchanged),
            ShellRequest::Close(id) => self.dialogs.close(&id, &mut self.modals).map(|()| LayoutNews::Unchanged),
            ShellRequest::Toggle(id) => match self.dialogs.shown(&id) {
                Some(Shown::Open) => self.dialogs.close(&id, &mut self.modals),
                Some(Shown::Closed) | None => self.dialogs.open(&id, &mut self.modals),
            }
            .map(|()| LayoutNews::Unchanged),
            ShellRequest::Modal(change) => {
                self.modals.change(change);
                Ok(LayoutNews::Unchanged)
            }
        }
    }

    /// The layout, to read.
    #[must_use]
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// The modal stack, to read.
    #[must_use]
    pub fn modals(&self) -> &ModalStack {
        &self.modals
    }

    /// Whether a dialog is open; `None` for an id nobody registered.
    #[must_use]
    pub fn shown(&self, id: &DialogId) -> Option<Shown> {
        self.dialogs.shown(id)
    }

    /// The contributions registered, in order.
    #[must_use]
    pub fn contributions(&self) -> &[ContributionId] {
        &self.contributions
    }

    /// WHERE THE PANEL `key` STOOD in the last frame, outer edge of its container; `None` when that frame did not draw
    /// it. Kept by the shell, not in the toolkit's memory, so it is the record of the frame that drew it.
    #[must_use]
    pub fn laid_out(&self, key: &PanelKey) -> Option<egui::Rect> {
        self.record.laid(key)
    }
}
