//! THE INTERFACE SHELL: it knows KINDS OF PLACES, never a list of panels, and it is generic over the request type of
//! the program.
//!
//! The shell owns the places and a contribution REGISTERS into them ([`Contribution`]): a panel says the kind of
//! place it wants and the shape of its container ([`Place`]); the shell opens the container and hands the panel a
//! `Ui` bounded by it. The panel reads the program through a [`PanelView`] the program implements and answers with
//! requests of the program's own type `A`; it holds nothing mutable of the program, and its requests are never dropped:
//! the frame collects them and applies them after drawing, in one place.
//!
//! THE LAYOUT ([`Layout`]). At each edge of the window the panels stand in STRIPS, counted from the edge inward; in a
//! strip they stand one after another ALONG the edge with a border between them that is dragged. A panel may be
//! hidden; one at the top or the bottom may stand over the view instead of beside it. The menu and the middle are not
//! in the layout. The layout is state of the one [`Shell`] and changes only through a [`ShellChange`]; only what the
//! person changed is kept ([`SavedLayout`]), written into the settings record of the layout.
//!
//! ONE WINDOW HOST, ONE MODAL STACK. Every dialog is a [`Dialog`] hosted by the shell; a dialog opens another only by
//! returning a request ([`ShellRequest::Open`]), so a window drawn inside another cannot be written. Every reason that
//! holds the person's input - a modal dialog, the file chooser of the system, the capture of a key, a loud rebuild -
//! is one [`ModalReason`] on one [`ModalStack`]; with any of them open no input reaches anything but the top one.
//!
//! THE FRAME ([`Shell::frame`]) runs in fixed phases ([`Phase::ORDER`]); the program supplies what is its own through a
//! [`FrameHost`].
//!
//! Two drawing helpers keep what the old windows got wrong out of every panel: [`status_line`] reserves the room of
//! its badges before the message and elides the message, and a panel's content always takes the size of its container
//! (no pixel heights). [`plan_bar`] lays a bar of buttons by its place; [`path_bar`] lays the steps of a path.

mod ask;
mod bar;
mod contribution;
mod dialog;
mod dock;
mod draw;
mod frame;
mod layout;
mod line;
mod modal;
mod path;
mod place;
mod refusal;
mod saved;
mod shell;
mod under;

pub use ask::{Route, ShellAsk, ShellRequest};
pub use bar::{
    BUTTON_GAP, BarCaption, BarGeometry, BarItem, BarPlace, BarPlan, CAPTION_HEIGHT, GROUP_GAP, MoreSlot, plan_bar,
};
pub use contribution::{
    Card, CardKey, CardSpec, Content, Contribution, ContributionId, Live, Panel, PanelSpec, PanelView,
};
pub use dialog::{Dialog, DialogId, DialogOutcome, DialogWidth, Modality, Shown};
pub use draw::{clear_view_of, edge_of};
pub use frame::{FrameHost, FrameReport, KeysTo, LayoutNews, Phase};
pub use layout::{Layout, LayoutMode, PanelPlace, Resize, ShellChange, Strip, Tabs, Target};
pub use line::{LineWords, StatusLine, status_line, status_line_beside};
pub use modal::{ModalChange, ModalReason, ModalStack, ModalWait};
pub use path::{Crumb, Leave, PathAsk, PathBar, Step, path_bar};
pub use place::{ContentSize, Edge, FrameKind, Hiding, Opacity, Over, Pin, Place, Seen, Separator, Size, Slot};
pub use refusal::{RegisterRefusal, ShellRefusal};
pub use saved::SavedLayout;
pub use shell::Shell;
