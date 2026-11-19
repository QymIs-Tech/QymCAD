//! The constraint solvers of the program: one for sketches, one for assemblies.
//!
//! - [`sketch`]: points and circle radii of a sketch placed so that its constraints hold ([`sketch::solve`]), and the
//!   freedom left, the redundant and the contradictory constraints ([`sketch::diagnose`]).
//! - [`assembly`]: bodies placed so that their joints hold ([`assembly::solve`]), the one table of joint kinds and
//!   their slots ([`assembly::JointKind`]), and the freedom of the bodies of a group ([`assembly::group_freedoms`]).
//!
//! Neither solver knows a document type. A problem is built by a translator elsewhere and carries opaque keys
//! ([`sketch::PointKey`], [`sketch::ConstraintKey`], [`assembly::BodyKey`], [`assembly::MateKey`]) that come back in
//! the answer unchanged. An answer is a solution together with a verdict; the solved geometry is reached only through
//! the verdict, so a caller cannot apply an answer without having been told whether it holds.
//!
//! Both drive the one Levenberg-Marquardt engine ([`qymcad_math::lm::minimise`]): the assembly solver with curvature
//! damping, the sketch solver with the pivoted step ([`qymcad_math::lm::Damping::Pivoted`]), whose elimination refuses
//! a pivot under 1e-12 and so keeps the free motions of an under-constrained sketch where the settle left them. Both judge freedom by the one rank elimination ([`qymcad_math::linalg::rank_with`]), each with its own
//! cuts. Time is the caller's [`qymcad_math::lm::Clock`]; the
//! threads come from the one [`qymcad_threads::ThreadBudget`] the request carries. The same request gives the same bits on any number of threads,
//! because every independent part is solved alone and the answers are put together in the order of the parts.

mod parallel;

pub mod assembly;
pub mod sketch;
