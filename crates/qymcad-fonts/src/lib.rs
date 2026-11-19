//! The fonts a person can write with, and the face of the view labels.
//!
//! - [`font_folders`]: where fonts lie on this system, the Flatpak and Snap sandboxes included, plus the person's own
//!   font folder of the program.
//! - [`FontShelf`]: every face found under those folders, one row per face; [`FontShelf::read_file`] for a file the
//!   person chose; [`FontShelf::fallback`] for the face a text tool writes with when none was chosen.
//! - [`FontCache`]: the bytes of the faces in use, read once and evicted past a bound.
//! - [`LABEL_FONT`]: the bundled face of the view cube, axis and dimension labels.
//! - [`bake_line`]: a line of text baked into coverage ([`BakedLine`]), the caption stretched over a face of the view
//!   cube.
//!
//! No search lives here: a search box over faces asks the words crate's one search rule about each face's name.

mod bake;
mod cache;
mod folders;
mod refusal;
mod shelf;

pub use bake::{BakedLine, bake_line};
pub use cache::{CacheLimit, Coverage, FontCache};
pub use folders::{FontPlaces, font_folders};
pub use refusal::{FontRefusal, LARGEST_FONT_FILE};
pub use shelf::{FontFace, FontShelf, FontSource, LABEL_FONT, PLAIN_STYLE};
