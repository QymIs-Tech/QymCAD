//! The rules, one module each. Every rule is a unit struct implementing [`crate::Rule`]; its test in `tests/` runs it
//! over the whole tree.

mod build_inputs;
mod catalogue;
mod colours;
mod declarations;
mod deps;
mod keys;
mod length;
mod names_minted;
mod one_door;
mod own_tools;
mod panics;
mod params;
mod phrase_args;
mod rooted_walk;
mod russian;
mod test_hooks;
mod threads;
mod tuples;
mod unsafety;
mod work_documents;

pub use build_inputs::BuildWatchesItsInputs;
pub use colours::NoColourAsANumber;
pub use declarations::OneDeclaration;
pub use deps::DependencyTable;
pub use keys::CatalogueKeys;
pub use length::FileLength;
pub use names_minted::MintSites;
pub use one_door::OneDoorForChecks;
pub use own_tools::OwnTools;
pub use panics::NoPanics;
pub use params::NamedParameters;
pub use phrase_args::PhraseArguments;
pub use rooted_walk::NoRootedWalk;
pub use russian::NoRussianLiterals;
pub use test_hooks::NoTestHooks;
pub use threads::OneThreadBudget;
pub use tuples::NoTuples;
pub use unsafety::UnsafeInItsPlace;
pub use work_documents::NoWorkDocuments;
