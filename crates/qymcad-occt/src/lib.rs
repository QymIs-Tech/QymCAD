//! The only kernel: the one implementation of [`qymcad_kernel_port`] over OCCT (Open CASCADE Technology).
//!
//! [`OcctFactory`] is the crate's one door: [`OcctFactory::bound_heaps`] first thing in `main`, before any thread starts;
//! then [`OcctFactory::start`] sets the process up once (OCCT's signal handlers chained, its pool
//! sized from [`qymcad_threads::ThreadBudget::occt_share`], the build checked) and opens a
//! [`qymcad_kernel_port::KernelSession`] per document. [`StartRefusal`] is its one refusal, said to the person when the
//! OCCT of the machine would fail silently. Everything else is private:
//!
//! - `session`: the session, owning its shapes by [`qymcad_kernel_port::BodyKey`], the doors of the port.
//! - `door`: THE build door every operation goes through: the work at its size, the exact limiting construction and
//!   the step back, the cleaning of the result, the intent judged by [`qymcad_kernel_port::judge_intent`], the
//!   tessellation, the naming; `trial` runs the same and lands nothing.
//! - `ops`: one module per group of [`qymcad_kernel_port::Work`] variants, each turning its ask record into the
//!   calls of the bridge.
//! - `naming`: the naming engine: role labels and the facts of a shape turned into names, returned as
//!   [`qymcad_kernel_port::NamedAfter`]; it reads the document's names and never writes them.
//! - `exchange`: the exact files: the tree read, the tree written, ISO 10303-21 spelling of names.
//! - `recognise`: a mesh recognised by `qymcad_meshfit` and built into faces.
//! - `memo`: the factory's memory of blend outcomes, keyed by the state of the source body and what was asked, checked
//!   byte for byte on a hit.
//! - `bridge`: one safe wrapper module per family of C++ entries, the only code besides `ffi` that holds a raw
//!   pointer of the bridge; each owns its `unsafe` with a `SAFETY` comment on every block.
//! - `ffi`: the `extern "C"` blocks of the program (the questions' entries in `ffi::ask_calls`) and their records,
//!   checked for layout when the crate compiles.
//!
//! The contract of the bridge, entry by entry, with the C++ file that implements each entry and the reason table, is
//! `docs/FFI.md` in this crate.

mod bridge;
mod door;
mod exchange;
mod factory;
mod ffi;
mod memo;
mod naming;
mod ops;
mod recognise;
mod session;

pub use factory::{OcctFactory, StartRefusal};
