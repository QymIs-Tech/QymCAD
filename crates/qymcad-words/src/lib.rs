//! The words of the program: the catalogue and the one door that turns a [`Phrase`] into text.
//!
//! - [`Catalogue`]: every language of the repository's `i18n/<code>/*.ftl`, baked into the binary
//!   ([`Catalogue::embedded`]) or built from given texts ([`Catalogue::from_sources`]). Adding a language is adding a
//!   folder: the list of languages and each language's own name (key `language-name`) come from the files, so a
//!   language cannot be forgotten in a menu. [`Catalogue::entries`] and [`Catalogue::problems`] are what the contract
//!   test over the whole catalogue reads; no other parser of the catalogue exists.
//! - [`Words`]: the catalogue in one language with one key style. It is a value held by the UI root and passed down,
//!   never a global, so two languages live side by side in one process. [`Words::say`] is the only render of a
//!   phrase: the person's language, else English (the reference every language is measured against), else the key
//!   itself, which a screenshot then shows.
//! - [`KeyStyle`]: how a key is written on screen; the stored and translated spelling is the portable `Ctrl+Shift+W`.
//! - [`Query`], [`Match`]: the one search rule of every search box, the shown language and then English.
//!
//! [`Phrase`]: qymcad_phrase::Phrase

mod catalogue;
mod keys;
mod language;
mod search;
mod words;

pub use catalogue::{Catalogue, CatalogueEntry, CatalogueProblem, FtlFile, LanguageSource, ProblemKind};
pub use keys::KeyStyle;
pub use language::{LanguageEntry, SystemLocale};
pub use search::{Forms, Found, Match, Query};
pub use words::Words;
