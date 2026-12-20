//! Where a person's files live, and the one way every resource kind is read, saved, removed and watched.
//!
//! - [`Home`]: the one folder of the program and its typed sub-folders ([`Home::folder`] with a [`Folder`]).
//!   [`Home::under`] puts everything under a given root, so a check never writes where a person keeps their files.
//! - [`Resource`], [`ResourceShelf`]: one engine for every [`ResourceKind`] - built-in ([`BuiltIn`], embedded with
//!   `include_dir`), the person's own and the portable folder beside the program. Every file that does not read is a
//!   [`Rejected`] with its words; an id met twice is marked with a [`Conflict`], never dropped in silence.
//! - [`safe_file_stem`]: the one rule that turns a title a person typed into a file name that cannot leave its folder.
//! - [`write_atomically`]: the one write of a person's file: a whole new file or the old one, never half of either.
//! - [`Watcher`], [`Survey`]: the one watcher of resource folders; a change is decided by content, not by a clock.
//! - [`FileMark`], [`OnDisk`], [`WrittenLedger`]: how a file a program writes stands on the disk against its bytes
//!   and against what the program wrote there last, by content.
//! - [`Os`]: the one door to the operating system (open, reveal, browse, choose a file, a message box), with a
//!   [`Recording`] stand-in for runs that must not start anything on the desktop.
//! - [`ron_file`], [`ron_text`]: the one reading of a RON resource, its fault placed ([`RonFault`], [`RonWrong`]);
//!   [`with_values`], [`with_field_added`], [`with_rows`]: the one writing of a RON text again in its place, the
//!   comments kept.
//! - [`Refusal`]: what every failure of this crate and of the resource crates above it says to the person.

mod file;
mod home;
mod kind;
mod on_disk;
mod os;
mod refusal;
mod resource;
mod ron_edit;
mod ron_read;
mod scan;
mod shelf;
mod time;
mod watch;

pub use file::{
    EmptyStem, FileStem, Kept, made_folder, safe_file_stem, safe_file_stem_or, write_atomically,
    write_folder_atomically, write_keeping_previous,
};
pub use home::{APP_ID, Folder, Home, Portability, RunId};
pub use kind::{Depth, EntryRule, ResourceKind};
pub use on_disk::{FileMark, OnDisk, WrittenLedger};
pub use os::{
    Answered, Chooser, Chosen, FileAsk, FileFilter, Os, OsCommand, OsTarget, Platform, Recording, command_for,
    start_on_system,
};
pub use refusal::Refusal;
pub use resource::{
    BuiltIn, Conflict, Limits, NotAnId, Rejected, Resource, ResourceBytes, ResourceId, ResourceName, Shelved, Source,
};
pub use ron_edit::{
    NumberTurn, Put, RowIs, RowPut, quoted, ron_comments, ron_line, with_field_added, with_numbers_turned, with_rows,
    with_values,
};
pub use ron_read::{RonFault, RonPlaced, RonWrong, ron_file, ron_format, ron_text};
pub use scan::folders_of;
pub use shelf::ResourceShelf;
pub use time::UnixSecs;
pub use watch::{Change, ResourceEvent, Survey, WATCH_PACE, Wake, Watcher};
