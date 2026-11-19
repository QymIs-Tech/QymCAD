//! GENERATED INPUTS over the whole range of the algebra: rotations, placements, frames of any normal, packed
//! directions and sparse matrices of any rank, each checked by an identity it must keep or against a dense
//! reference. A failing input is shrunk and printed by `proptest`.
//!
//! The strategies live in this crate's own tests: a development crate that depends on `qymcad-math` cannot serve
//! the tests of `qymcad-math` without the crate being compiled twice (its types then differ), and no crate above
//! needs these strategies in this form.

mod drawn_rank;
mod frames;
mod pack;
mod placements;
mod rank;
mod strategies;

#[path = "../common/numbers.rs"]
mod numbers;
#[path = "../common/sparse.rs"]
mod sparse;
