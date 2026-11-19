//! WHAT A CONTRIBUTION BRINGS: panels for the places, cards for the place that holds cards, dialogs for the host. The
//! shell registers them whole and never learns what they draw; a panel reads the program through a [`PanelView`] and
//! answers with requests of the program's type.

use std::any::Any;

use qymcad_settings::PanelKey;

use crate::dialog::Dialog;
use crate::place::Place;

/// THE READ VIEW OF THE PROGRAM a panel draws from. The program implements it on its own view type; the shell passes it
/// through without reading it and so never sees the document.
///
/// It is `Any`: a panel written by the program reaches the program's own view type with
/// `(view as &dyn Any).downcast_ref::<TheView>()`. Nothing a panel can reach through it is mutable - a panel changes
/// the program only by the requests it returns.
pub trait PanelView: Any {}

/// Is a panel or a card wanted this frame? An empty container still takes a strip of the window, so the question is
/// asked before the container is opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Live {
    /// Drawn.
    Wanted,
    /// Not drawn; its place is not opened.
    Absent,
}

/// A PANEL: what stands in one place. It is given a `Ui` bounded by its container - the whole container, so a list
/// in it reaches the container's end and no panel writes a height of its own - and returns what the person asked.
pub trait Panel<A> {
    /// Draw into the container and return the requests of this frame.
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<A>;

    /// Is the panel wanted this frame? A bar of a command exists only while its command runs.
    fn live(&self, view: &dyn PanelView) -> Live {
        let _ = view;
        Live::Wanted
    }
}

/// A CARD: a part of the place that holds cards, shown when what the person picked calls for it.
pub trait Card<A> {
    /// Is the card shown this frame?
    fn wanted(&self, view: &dyn PanelView) -> Live;

    /// Draw the card and return the requests of this frame.
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<A>;
}

/// THE KEY OF A CARD, unique over every contribution.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardKey(String);

impl CardKey {
    /// A card key.
    #[must_use]
    pub fn new(code: &str) -> CardKey {
        CardKey(code.to_owned())
    }

    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// THE ID OF A CONTRIBUTION: what withdraws it whole when an add-on is switched off.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContributionId(String);

impl ContributionId {
    /// A contribution id.
    #[must_use]
    pub fn new(code: &str) -> ContributionId {
        ContributionId(code.to_owned())
    }

    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// WHAT FILLS A PLACE.
pub enum Content<A> {
    /// A panel of the contribution.
    Panel(Box<dyn Panel<A>>),
    /// The cards of every contribution that are wanted this frame, one under another in a list that scrolls.
    Cards,
}

/// A PANEL REGISTERED INTO A PLACE: its key, the place it asks for and what fills it.
pub struct PanelSpec<A> {
    /// The key, unique over every contribution; the saved layout is kept by it.
    pub key: PanelKey,
    /// The kind of place and the shape of its container.
    pub place: Place,
    /// What fills it.
    pub content: Content<A>,
}

/// A CARD REGISTERED for the place that holds cards.
pub struct CardSpec<A> {
    /// The key, unique over every contribution.
    pub key: CardKey,
    /// The card.
    pub card: Box<dyn Card<A>>,
}

/// WHAT A WORKBENCH, AN ADD-ON OR THE PROGRAM ITSELF BRINGS TO THE SHELL. Asked once, when it is registered.
pub trait Contribution<A> {
    /// The id it is registered and withdrawn by.
    fn id(&self) -> ContributionId;
    /// Its panels.
    fn panels(&self) -> Vec<PanelSpec<A>>;
    /// Its cards.
    fn cards(&self) -> Vec<CardSpec<A>>;
    /// Its dialogs.
    fn dialogs(&self) -> Vec<Box<dyn Dialog<A>>>;
}
