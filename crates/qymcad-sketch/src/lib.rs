//! The Sketch workbench: drawing curves, editing them, dimensioning and constraining them, inside an open sketch.
//!
//! - [`SketchBench`]: the [`qymcad_tool::Workbench`] the program lists; it claims the context while a sketch is open
//!   and contributes its tools, its command rows, its card, its path-bar switches and its help section through the
//!   registrar.
//! - [`SketchTool`], [`ConstraintChoice`]: the names of its tools and of the twelve constraints the one constraint
//!   tool lays; the command rows and the tools are written against them.
//! - [`SketchPrefs`]: the workbench's own record of the settings, with its factory values.
//! - [`badge`]: the badge of a tie of a sketch (a constraint, or a tie a drawing would lay) as it is drawn over the view,
//!   its look ([`BadgeLook`]: the glyph, the [`BadgeTone`] of its square, its [`BadgeSize`]).
//! - [`SketchBadges`]: the badges of the constraints of the open sketch laid on its sheet, one value the pick hits and
//!   the view draws ([`CONSTRAINT_BADGES`]), from the rows [`badge_rows`] builds and the "show constraints" switch of
//!   the path bar ([`shown_constraints`]).
//! - [`SketchDims`]: the dimensions of the open sketch laid on its sheet ([`DIMENSIONS`]), drawn and hit from one
//!   value, with the dimension the tool in hand would lay and a label it leads where they will stand.
//! - [`SketchNotes`]: the notes of the open sketch laid on its sheet ([`NOTES`]), drawn and hit from one value.
//! - [`SketchHandles`]: the tangent handles of the splines picked in the open sketch ([`SPLINE_HANDLES`]), drawn and hit
//!   from one value.
//! - The tools by group, one module each, and `common`, what two groups share: `draw` (the shapes and the snaps they share), `edit` (what changes curves
//!   already drawn), `measure` (dimensions, constraints, projection, measuring).
//!
//! A tool asks for a change only through an [`qymcad_ops::OpRequest`]; nothing here writes the document.

mod badge;
mod bench;
mod card;
mod closed;
mod commands;
mod common;
mod constraint_badges;
mod contour_card;
mod curves;
mod dimension_marks;
mod drag;
mod draw;
mod edit;
mod ghost;
mod handle_marks;
mod measure;
mod menu;
mod names;
mod note_marks;
mod point_numbers;
mod prefs;
mod reading;

pub use badge::{BadgeLook, BadgeSize, BadgeTone, badge};
pub use bench::SketchBench;
pub use constraint_badges::{
    BadgesAsk, CONSTRAINT_BADGES, Judged, Marked, SketchBadges, Standings, badge_rows, shown_constraints,
};
pub use dimension_marks::{DIMENSIONS, DimsAsk, SketchDims};
pub use drag::takes_press;
pub use handle_marks::{HandlesAsk, SPLINE_HANDLES, SketchHandles};
pub use names::{CONSTRAINT_MODE, ConstraintChoice, SketchTool};
pub use note_marks::{NOTES, SketchNotes};
pub use point_numbers::{POINT_NUMBERS, SketchPointNumbers};
pub use prefs::{PrefField, SketchPrefs, settings_rows};

/// The tools of one group and their contracts, as the group's module gives them to the workbench.
pub(crate) type ToolGroup = qymcad_tool::kit::ToolGroup<qymcad_tool::kit::KitFault>;
