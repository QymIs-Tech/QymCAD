//! GENERATED INPUTS over the whole range of the solvers (ARCHITECTURE section 6, kind 4): sketches made of pieces of
//! every common shape, at every scale from a micron to ten metres, started near their answer, collapsed onto a point
//! or holding a coordinate that is no number; assemblies of chains of every joint kind started anywhere, turned any
//! way, some of them asked the impossible. Each is checked by what must hold of any answer (finite numbers, the
//! verdict told by the residuals, bodies of a group that does not hold left where they stood) and by round trips
//! (a second solve changes nothing, the same answer on any thread count, a piece solved alone as in the whole). A
//! failing input is shrunk by proptest and printed with the failure.
//!
//! The strategies live in this crate's own tests ([`strategies`]): a development crate holding them would depend on
//! `qymcad-solver`, and such a crate cannot serve the tests of `qymcad-solver` itself without compiling it twice (its
//! types would then differ from the ones the tests see); no crate above needs these strategies in this form (the
//! document builds its problems through its own translator).

mod assembly;
#[path = "../common/pool.rs"]
mod pool;
mod sketch;
mod strategies;
