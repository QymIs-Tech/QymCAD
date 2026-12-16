//! What a number the person types means: the formula language, names, limits and the display of a number.
//!
//! - [`Formula`]: formula text parsed ONCE into a private tree. Evaluation ([`Formula::eval`]), the question "is it
//!   a plain number" ([`Formula::as_literal`]), the names a formula reads ([`Formula::names`]) and renaming
//!   ([`Formula::renamed`]) all work on that tree, so no caller decides by `str::parse::<f64>` what the person meant.
//! - [`Code`]: the one grammar of a stored code (a tool, a command, a slot, a workbench, a key area, an add-on
//!   section), checked when it is made; [`code!`] checks a literal when the program is built.
//! - [`Ident`]: the one identifier rule, shared by the tokenizer, the mention search, renaming and completion
//!   ([`caret_word`]).
//! - [`ExprError`], [`IdentError`], [`LimitError`]: every refusal of a typed value, each said through
//!   [`qymcad_phrase::Said`].
//! - [`Quantity`], [`ValueSpec`], [`Range`]: what a value field takes, declared once and judged by
//!   [`ValueSpec::judge`].
//! - [`Limits`]: the table of the program's size limits, each with the reason for its value.
//! - [`format_value`]: THE display of a number by its quantity in the person's [`NumberStyle`] (unit of a length,
//!   decimals), [`plain_digits`] for a number of no quantity; a typed number may carry a unit (`1in`);
//!   [`Formula::literal`]: the stored text of a number.
//! - [`grid_cell`], [`count_of`]: the checked float -> integer casts, for a coordinate grid and for a count;
//!   [`steps_of`]: the fewest steps of a width that cover a span.

mod cells;
mod code;
mod errors;
mod formula;
mod judge;
mod lexer;
mod limits;
mod names;
mod parser;
mod shown;

pub use cells::{CellSide, CountRange, Stride, count_of, count32, grid_cell, real, steps_of};
pub use code::{CODE_LIMIT, Code, CodeError};
pub use errors::ExprError;
pub use formula::{Formula, Scope};
pub use judge::{LimitError, NumberKind, Quantity, Range, ValueSpec, ZeroRule};
pub use limits::Limits;
pub use names::{CaretWord, Ident, IdentError, Rename, caret_word};
pub use shown::{
    Decimals, DecimalsError, DisplayNumber, LengthUnit, NumberStyle, clock_digits, format_value, plain_digits,
    shown_per_stored, shown_value, unit_key,
};
