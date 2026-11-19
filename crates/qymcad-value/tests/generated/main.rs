//! GENERATED INPUTS over the whole range of the value language (ARCHITECTURE section 6, kind 4): formula trees over
//! every operator, function and constant, printed in several layouts and parsed back; names in several scripts
//! renamed and renamed back; numbers over the whole range of a float shown, stored and judged against generated
//! limits. A failing input is shrunk by proptest and printed with the failure.
//!
//! The strategies live in this crate's own tests ([`strategies`]): a development crate holding them would depend on
//! `qymcad-value`, and such a crate cannot serve the tests of `qymcad-value` itself without compiling it twice (its
//! types would then differ from the ones the tests see); no crate above needs these strategies in this form.

mod formulas;
mod numbers;
mod rename;
mod strategies;
