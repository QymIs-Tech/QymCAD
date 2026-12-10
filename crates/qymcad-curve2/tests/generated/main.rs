//! GENERATED INPUTS over the whole range of the plane geometry: curves of every kind and size, splines of 2 to 40
//! nodes, star polygons, slots, discs, corners and scenes of crossing curves, each checked by an invariant it must
//! keep, a round trip, or against a brute-force search. A failing input is shrunk and printed by `proptest`.
//!
//! The strategies live in this crate's own tests: a development crate that depends on `qymcad-curve2` cannot serve
//! the tests of `qymcad-curve2` without the crate being compiled twice (its types then differ), and no crate above
//! needs these strategies in this form (a sketch above is generated as requests, not as curves).

mod arrange;
mod boolean;
mod conjugate;
mod contour;
mod corner;
mod meet;
mod nearest;
mod offset;
mod spline;
mod strategies;
mod weld;
