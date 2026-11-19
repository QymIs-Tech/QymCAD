//! GENERATED INPUTS over the whole range of the mesh: tubes of any size, wall and number of sides, placed anywhere
//! and turned any way, read as cylinders, cut by planes tilted off their axis, and measured, each checked against
//! the closed form of the tube. A failing input is shrunk and printed by `proptest`.
//!
//! The strategies live in this crate's own tests: a development crate that depends on `qymcad-mesh` cannot serve
//! the tests of `qymcad-mesh` without the crate being compiled twice (its types then differ), and no crate above
//! needs these strategies in this form.

mod cylinders;
mod normals;
mod section;
mod strategies;
