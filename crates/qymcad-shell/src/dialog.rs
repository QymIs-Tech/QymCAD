//! THE ONE WINDOW HOST. Every dialog of the program is a [`Dialog`] registered by a contribution; whether it is open
//! is one state kept here by its id; it opens and closes only by a request ([`crate::ShellRequest`]) or by its own
//! outcome. A dialog is never drawn by another dialog, so a window living inside another's code cannot be written.

use crate::contribution::{ContributionId, PanelView};
use crate::modal::{ModalReason, ModalStack};
use crate::refusal::ShellRefusal;

/// THE ID OF A DIALOG, unique over every contribution. The window's identity in the toolkit is made from it, never from
/// its title, so a dialog keeps its place and size across languages.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DialogId(String);

impl DialogId {
    /// A dialog id.
    #[must_use]
    pub fn new(code: &str) -> DialogId {
        DialogId(code.to_owned())
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Does a dialog hold the person's input while it is open?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modality {
    /// A window among the others; the rest of the program still answers.
    Modeless,
    /// On the modal stack: nothing but it answers until it closes.
    Modal,
}

/// Is a dialog open?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shown {
    /// Open: drawn every frame.
    Open,
    /// Closed.
    Closed,
}

/// WHAT A DIALOG SAYS AFTER A FRAME: whether it stays open, and the requests of this frame. A dialog that wants
/// another dialog opened returns [`crate::ShellRequest::Open`] among them.
#[derive(Debug, PartialEq)]
pub enum DialogOutcome<A> {
    /// It stays open.
    Open(Vec<A>),
    /// It closes after this frame.
    Closed(Vec<A>),
}

/// A DIALOG. Its window - frame, title bar, close button, barrier when modal - is the shell's; it fills the inside.
pub trait Dialog<A> {
    /// Its id.
    fn id(&self) -> DialogId;
    /// Whether it holds the person's input.
    fn modality(&self) -> Modality;
    /// The words of its title, said by the program in the person's language.
    fn title(&self, view: &dyn PanelView) -> String;
    /// The size it starts at, in points.
    fn size(&self) -> egui::Vec2 {
        egui::vec2(DEFAULT_WIDTH, DEFAULT_HEIGHT)
    }
    /// Whether its width is its own or follows what it holds: a window whose content lays itself out by the width it
    /// is given (a table of keys, rows of settings) keeps the width it starts at, or it widens itself each frame.
    fn width(&self) -> DialogWidth {
        DialogWidth::Follows
    }
    /// Draw the inside of the window.
    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<A>;
    /// What the window asks when the cross of its title closes it: by default nothing. A window whose closing is an
    /// answer (a notice marked read) asks the same as its own Close, so both ways of closing it mean one thing.
    fn crossed(&mut self, _view: &dyn PanelView) -> Vec<A> {
        Vec::new()
    }
}

/// THE WIDTH OF A DIALOG: its own, the width it starts at kept and only its height dragged; or following what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogWidth {
    /// The width it starts at, kept.
    Kept,
    /// What it holds takes, the window dragged to any width.
    Follows,
}

/// The width a dialog starts at when it does not say: room for a line of a form and its field.
const DEFAULT_WIDTH: f32 = 420.0;

/// The height a dialog starts at when it does not say.
const DEFAULT_HEIGHT: f32 = 300.0;

/// A dialog in the host.
pub(crate) struct Hosted<A> {
    pub(crate) id: DialogId,
    pub(crate) modality: Modality,
    pub(crate) owner: ContributionId,
    pub(crate) shown: Shown,
    pub(crate) dialog: Box<dyn Dialog<A>>,
}

/// THE HOST: every registered dialog and whether it is open.
pub(crate) struct DialogHost<A> {
    pub(crate) dialogs: Vec<Hosted<A>>,
}

impl<A> Default for DialogHost<A> {
    fn default() -> DialogHost<A> {
        DialogHost { dialogs: Vec::new() }
    }
}

impl<A> DialogHost<A> {
    pub(crate) fn has(&self, id: &DialogId) -> bool {
        self.dialogs.iter().any(|hosted| &hosted.id == id)
    }

    pub(crate) fn add(&mut self, owner: &ContributionId, dialog: Box<dyn Dialog<A>>) {
        let id = dialog.id();
        let modality = dialog.modality();
        self.dialogs.push(Hosted { id, modality, owner: owner.clone(), shown: Shown::Closed, dialog });
    }

    /// Take away every dialog of a contribution; an open modal one leaves the stack.
    pub(crate) fn withdraw(&mut self, owner: &ContributionId, modals: &mut ModalStack) {
        for hosted in self.dialogs.iter().filter(|hosted| &hosted.owner == owner) {
            modals.remove(&ModalReason::Dialog(hosted.id.clone()));
        }
        self.dialogs.retain(|hosted| &hosted.owner != owner);
    }

    pub(crate) fn shown(&self, id: &DialogId) -> Option<Shown> {
        self.dialogs.iter().find(|hosted| &hosted.id == id).map(|hosted| hosted.shown)
    }

    /// Open a dialog: a modal one goes on top of the stack (once).
    pub(crate) fn open(&mut self, id: &DialogId, modals: &mut ModalStack) -> Result<(), ShellRefusal> {
        let hosted = self.find(id)?;
        hosted.shown = Shown::Open;
        if hosted.modality == Modality::Modal {
            modals.push(ModalReason::Dialog(id.clone()));
        }
        Ok(())
    }

    /// Close a dialog: a modal one leaves the stack wherever it stands in it.
    pub(crate) fn close(&mut self, id: &DialogId, modals: &mut ModalStack) -> Result<(), ShellRefusal> {
        let hosted = self.find(id)?;
        hosted.shown = Shown::Closed;
        modals.remove(&ModalReason::Dialog(id.clone()));
        Ok(())
    }

    /// Close a dialog the frame just drew, which is therefore registered: by its own outcome or its close button.
    pub(crate) fn close_known(&mut self, id: &DialogId, modals: &mut ModalStack) {
        for hosted in self.dialogs.iter_mut().filter(|hosted| &hosted.id == id) {
            hosted.shown = Shown::Closed;
        }
        modals.remove(&ModalReason::Dialog(id.clone()));
    }

    fn find(&mut self, id: &DialogId) -> Result<&mut Hosted<A>, ShellRefusal> {
        self.dialogs
            .iter_mut()
            .find(|hosted| &hosted.id == id)
            .ok_or_else(|| ShellRefusal::UnknownDialog { id: id.clone() })
    }
}
