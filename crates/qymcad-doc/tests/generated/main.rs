//! GENERATED INPUTS over the document (ARCHITECTURE section 6, kind 4): tables of parameters in any row order with
//! chains and circles among them, trees of components with rigid placements of any size, the same records written in
//! different orders, parts put into another document with the parameters they read, and chains of edits through the
//! document's own doors (parameters added, set, renamed and removed,
//! components added, moved, placed and taken out, undo, redo, save and open). Each is checked by the invariants after
//! every step (the audit, one undo step per run, a refusal changes nothing, no id given out twice, the evaluation
//! as a reading of the formulas by the test finds it) and by round trips (undo and redo of every step, evaluate twice,
//! the file written and read back). A failing input is shrunk by proptest and printed with the failure.
//!
//! The strategies live in this crate's own tests ([`strategies`]): a development crate holding them would depend on
//! `qymcad-doc`, and such a crate cannot serve the tests of `qymcad-doc` itself without compiling it twice (its types
//! would then differ from the ones the tests see). The edit chains above the document (operations, the rebuild) are
//! generated in the tests of those crates through their own requests.

mod chains;
mod evaluate;
mod graft_values;
mod key;
mod strategies;
mod tree;
#[path = "../common/wide.rs"]
mod wide;
