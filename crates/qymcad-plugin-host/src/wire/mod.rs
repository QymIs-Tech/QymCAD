//! The one translation between the package's shapes and the program's types, both ways. The one job owned here:
//! every value that crosses the boundary is turned into the program's own type by one function here, checked as the
//! program checks it (a code by the code grammar, an id by its kind, a phrase by its nesting, a formula by the one
//! parser), so nothing past the adapters holds a value of the package.
//!
//! A value of a plugin that does not translate is the plugin's fault and answers `None` (or an [`AnswerFault`]); a
//! value of the program the package does not carry answers `None` and the caller says what it does instead.

/// Writes both directions of an enum whose cases are named alike on both sides, or (`in`) the plugin's to the
/// program's only.
macro_rules! same_cases {
    (in $in:ident, $rust:ty, $wit:ty, [$($case:ident),+ $(,)?]) => {
        pub(crate) fn $in(value: $wit) -> $rust {
            type Ours = $rust;
            type Theirs = $wit;
            match value {
                $(Theirs::$case => Ours::$case,)+
            }
        }
    };
    ($out:ident, $in:ident, $rust:ty, $wit:ty, [$($case:ident),+ $(,)?]) => {
        pub(crate) fn $out(value: $rust) -> $wit {
            type Ours = $rust;
            type Theirs = $wit;
            match value {
                $(Ours::$case => Theirs::$case,)+
            }
        }

        pub(crate) fn $in(value: $wit) -> $rust {
            type Ours = $rust;
            type Theirs = $wit;
            match value {
                $(Theirs::$case => Ours::$case,)+
            }
        }
    };
}

mod bench;
mod hooks;
mod ids;
mod requests;
mod spec;
mod values;
mod words;

pub(crate) use bench::*;
pub(crate) use hooks::*;
pub(crate) use ids::*;
pub(crate) use requests::*;
pub(crate) use spec::*;
pub(crate) use values::*;
pub(crate) use words::*;

use qymcad_phrase::PluginId;
use qymcad_tool::{Code, WorkbenchId};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::WordsDoor;

/// A value through its serde form: the public way to build a program type the program builds only from its own
/// records or a file (an id from its number, a topological name from its hash). `None` when the form of `value` is
/// not one of `B`.
pub(crate) fn cast<A: Serialize, B: DeserializeOwned>(value: &A) -> Option<B> {
    ron::from_str(&ron::to_string(value).ok()?).ok()
}

/// What a translation of a plugin's values reads besides the values: whose they are (a key of its catalogue, an
/// icon of its archive, a bench it registered are its own) and the program's catalogue (a builtin key must be one).
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    /// The plugin.
    pub(crate) plugin: &'a PluginId,
    /// The program's words.
    pub(crate) words: &'a dyn WordsDoor,
}

impl Scope<'_> {
    /// The workbench a plugin's bench code names: `vendor--name--bench`, so two plugins never clash and no plugin
    /// names a built-in workbench.
    pub(crate) fn bench(&self, code: &str) -> Option<WorkbenchId> {
        Code::new(code).ok()?;
        let (vendor, name) = self.plugin.0.split_once('.')?;
        WorkbenchId::new(&format!("{vendor}--{name}--{code}")).ok()
    }
}

/// The plugin's own code of one of its workbenches: what follows `vendor--name--`.
pub(crate) fn bench_code<'a>(plugin: &PluginId, bench: &'a WorkbenchId) -> Option<&'a str> {
    let (vendor, name) = plugin.0.split_once('.')?;
    bench.as_str().strip_prefix(vendor)?.strip_prefix("--")?.strip_prefix(name)?.strip_prefix("--")
}
