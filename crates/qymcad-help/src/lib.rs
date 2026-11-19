//! The help: articles in Markdown, one folder per language, and the pictures they share.
//!
//! - [`HelpIndex`]: every article and picture of the repository's `docs/help/`, baked into the binary
//!   ([`HelpIndex::embedded`]). Its contents, article lookup and search show the sections the workbenches register
//!   ([`WorkbenchHelp`]) and nothing else, and they share one fallback: an article a language lacks is shown from
//!   English and marked [`Presence::FromEnglish`].
//! - [`ArticleId`], [`SectionId`], [`ImagePath`]: names checked once, so a command's F1 article or a picture link
//!   cannot point outside the help.
//! - [`Generated`]: blocks the program builds from its own tables and the help places after an article's text
//!   ([`Article::blocks_with`]).
//! - [`parse`]: the Markdown subset of the articles -> [`Block`]s, a pure function; the drawing lives in the UI.
//!
//! The help has no refusals of its own: a missing article is `None`, which the window says in words.

mod generated;
mod ids;
mod index;
mod inline;
mod markdown;

pub use generated::Generated;
pub use ids::{ArticleId, ImagePath, SectionId, WorkbenchHelp};
pub use index::{
    Article, ArticleEntry, HelpContents, HelpFile, HelpIndex, HelpLanguage, HelpSection, Image, Presence, SearchForms,
    SiteUrl,
};
pub use markdown::{Block, Cell, Face, HeadingLevel, Link, Slant, Span, SpanLook, TableRow, Weight, parse};
