//! The contract every tool of every workbench, and every plugin tool, is written against.
//!
//! - [`ToolSpec`]: a tool as data - head, flow, modes, switches, presses, pick slots ([`SlotSpec`] with the picker's
//!   [`qymcad_pick::Wants`]), value fields ([`FieldSpec`], whose range is the operation's own declaration), handles,
//!   ends, what follows Apply, what it makes, what it reopens, what it remembers, how its box is laid out
//!   ([`BoxLayout`]: sections, rows of tagged fields, a foot of options). The frame draws the bar, the box at
//!   the geometry, the plate and the handles from the spec and the state alone.
//! - [`ToolState`]: what the tool in hand holds, owned by the host; a pick is a reference or a point, never a change
//!   of the document.
//! - [`Tool`]: the hooks of a tool, pure functions of the state, the event and a read view of the document; no
//!   default bodies. [`usual`] holds what most tools do, written once. A [`Pick`] carries its [`Gesture`] (a drag
//!   is told from clicks) and its [`GrabReach`] (two places within it are one); [`ToolRead`] carries the numbers of
//!   the document's values and the fonts ([`FontDoor`]).
//! - [`ToolHost`]: the one place a tool is held and the one [`Stage`] machine: [`ToolHost::take`] and
//!   [`ToolHost::step`] answer [`HostEffect`]s the frame performs (a preview job, one request to the session, a view,
//!   a selection, words). A field asks the operation on every keystroke through `OpDoor::check`; Enter on a refused
//!   draft does nothing and says why; Esc steps back, then cancels.
//! - [`Commands`] and [`CommandRow`]: the one catalogue the bars, menus, search, keys and help read; every door runs a
//!   row through [`Commands::run`].
//! - [`Workbench`], [`Registrar`], [`Registry`]: a workbench contributes only through the registrar; an add-on
//!   switched off is not asked to register and leaves nothing on screen but its switch; its section of the document
//!   is kept byte for byte by the document, and a change of it is one request of the document
//!   ([`section_request`], checked through [`Sections`]).
//! - [`DeclaredCard`], [`DeclaredPanel`]: what a workbench shows besides its tools, as rows the interface draws;
//!   [`PathSwitches`]: the switches of the path bar as a tool reads them.
//! - [`BodyGrab`]: the tool a click or a drag on a body takes with nothing in hand (the gizmo).
//! - [`MoveGizmo`]: the one move gizmo - three arrows and three rings at a frame, snapped to the workbench's steps;
//!   a tool declares only what its numbers move ([`GizmoMoves`]).
//! - [`ToolContract`] and [`contract_points`]: the contract a tool passes, its points generated from the spec.
//! - [`LaidPictures`]: the picture of what a workbench lays, drawn by the program off the window's thread.
//!
//! No egui, no words: the frame is drawn by the interface crates from [`ToolView`].

mod bench;
mod carried;
mod code;
mod command;
mod contract;
mod copied;
mod declared;
mod expand;
mod frame_hooks;
mod gizmo;
mod grab;
mod handle;
mod host;
mod item_rows;
mod items;
mod kinds;
pub mod kit;
mod laid_picture;
mod layout;
mod live;
mod pick;
mod plays;
mod profile_row;
mod reads;
mod registry;
mod said;
mod sections;
mod spec;
mod state;
mod text_rows;
mod tool;
mod turn;
pub mod usual;
mod view_menu;
mod view_section;

pub use bench::*;
pub use carried::*;
pub use code::*;
pub use command::*;
pub use contract::*;
pub use copied::*;
pub use declared::*;
pub use expand::*;
pub use frame_hooks::*;
pub use gizmo::*;
pub use grab::*;
pub use handle::*;
pub use host::*;
pub use item_rows::{
    DrawnLine, ItemCell, ItemPlace, ItemState, ItemTick, ItemUnder, ListHeads, PictureOf, PictureRow, TickCount,
    WorkState,
};
pub use items::{ItemAt, ItemDoes, ItemEvent, ItemPick, SlotItem};
pub use kinds::*;
pub use laid_picture::{LaidPictureAsk, LaidPictureSeen, LaidPictures};
pub use layout::*;
pub use live::{LiveChoice, LiveChoices};
pub use pick::*;
pub use plays::*;
pub use profile_row::{ProfileLook, ProfilePart, ProfileRow};
pub use reads::*;
pub use registry::*;
pub use sections::*;
pub use spec::*;
pub use state::*;
pub use text_rows::*;
pub use tool::*;
pub use turn::*;
pub use view_menu::*;
pub use view_section::*;

/// The icons of the program, re-exported: a workbench names its icons without seeing the icon crate.
pub use qymcad_icons::IconId;
/// The names of actions and keys, re-exported: a workbench declares the keys of its commands without seeing the
/// settings crate.
pub use qymcad_settings::hotkeys::{ActionId, ActionSpelling, Binding};
