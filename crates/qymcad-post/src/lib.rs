//! The writer of G-code and the controllers it writes for.
//!
//! - [`Controller`] is a dialect of G-code described as data: number formats, words, switches over the sixteen ways
//!   controllers differ, and block templates with closed placeholders ([`Placeholder`]) and calls of drilling cycles
//!   with theirs ([`CycleValue`]). It is a resource ([`qymcad_home::Resource`]): a person brings a RON file, the
//!   built-in ones ([`built_in_controllers`]) are the same files baked in. [`Controller::parse`] is the one reader; a
//!   file that does not read is refused with a [`ControllerProblem`].
//! - [`emit`] writes the program of one operation ([`Job`]: the steps of `qymcad-toolpath`, what names the program,
//!   and the words that say a name) for one controller as the text of one file ([`GCode`]), or refuses with a
//!   [`PostRefusal`]. One operation is one file.
//! - [`Machine`] is the profile of a machine tool: its controller, travels, table, spindle, rates and tool change, each
//!   "not known" said as such. A resource too, the built-in ones ([`built_in_machines`]) the `generic-*` profiles.
//! - [`NumberFormat`] is the written form of a number in a word.
//!
//! No code runs from a controller file: what data and templates cannot say (a language that is not G-code, a macro of
//! a tool changer) is out of this crate, for a WebAssembly plugin through the plugin host. Nothing here holds words
//! for the person: every refusal says itself through [`qymcad_phrase::Said`].

mod controller;
mod controller_put;
mod copy;
mod cycle;
mod emit;
mod job;
mod latin;
mod machine;
mod machine_check;
mod machine_put;
mod motion;
mod number;
mod problem;
mod schema;
mod template;
mod writer;

pub use controller::{CompensationRead, Controller, OffsetWord, built_in_controllers};
pub use controller_put::{ControllerPut, ControllerShown, LinesNumbered};
pub use copy::CopyAs;
pub use emit::{Axis, GCode, emit};
pub use job::{Job, ProgramInfo, ProgramUnits};
pub use machine::{
    AxisRates, Machine, MachineProblem, PlateSize, RpmRange, SpindleRange, Table, ToolChange, TravelBox, Travels,
    built_in_machines,
};
pub use machine_check::{MachineCheck, MachineRefusal};
pub use machine_put::{MachinePut, NosePut, NoseShown, PlatePut, RatesPut, RpmPut, TravelsPut};
pub use number::{DecimalPoint, LeadingZero, MAX_DECIMALS, NumberFormat, NumberSpec, Places, Same, Sign, Zeros};
pub use problem::{ControllerProblem, CoolantName, NumberRole, PostRefusal};
pub use schema::{ArcCentre, ArcPlane, BlockName, CommentStyle, CycleName, FirstMove, LineEnd, Spacing};
pub use template::{CycleValue, Placeholder, Template, TemplateFault};
