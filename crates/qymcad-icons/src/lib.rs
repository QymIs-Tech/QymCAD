//! The icons of the program and the themes that draw them.
//!
//! - [`IconId`]: every icon, with the path of its file in a theme; [`IconCategory`] for the gallery.
//! - [`check_svg`], [`clean_svg`]: one SVG policy; the cleaner removes exactly what the checker refuses.
//! - [`IconManifest`]: a theme's manifest, checked when made, read or packaged.
//! - [`IconTheme`]: a theme read from a folder or a sealed package by [`IconTheme::from_files`], the validator the
//!   shelf ([`qymcad_home::Resource`]), the packager and the checks share; [`ThemeReport`] lists what it could not use.
//! - [`IconCascade`], [`resolve`], [`paint_tokens`]: the active themes then the default; the first that draws an icon
//!   gives it, its colour tokens painted in the scheme.
//! - [`package()`], [`clean_folder`]: a folder made into a sealed package, a folder's icons cleaned in place.
//! - [`builtin_sources`], [`builtin_themes`]: the themes compiled in from `themes/`.
//!
//! Every glyph that is not a tool icon comes from the toolkit's icon font in the UI crate; this crate knows no screen.

mod archive;
mod builtin;
mod cascade;
mod id;
mod manifest;
mod package;
mod svg;
mod theme;

pub use archive::{ArchiveProblem, MAX_ENTRIES, MAX_ENTRY_BYTES, MAX_PACKAGE_BYTES, Trailer, pack, trailer_of, unpack};
pub use builtin::{BuiltinTheme, builtin_sources, builtin_themes, format_readme};
pub use cascade::{DEFAULT_THEME, IconCascade, IconSource, ResolvedIcon, paint_tokens, resolve};
pub use id::{ICONS_FOLDER, IconCategory, IconId};
pub use manifest::{
    IconManifest, MAX_AUTHOR_CHARS, MAX_DESCRIPTION_CHARS, MAX_ID_CHARS, MAX_LICENSE_CHARS, MAX_LOCALE_CHARS,
    MAX_NAME_CHARS, MAX_TRANSLATIONS, MAX_VERSION_CHARS, ManifestField, ManifestFields, ManifestProblem, ThemeText,
};
pub use package::{CleanFailure, CleanReport, Packaged, clean_failure_phrase, clean_folder, package, read_folder};
pub use svg::{SvgFault, SvgProblem, SvgUse, check_svg, clean_svg};
pub use theme::{
    Coverage, FileFault, IconTheme, MANIFEST_FILE, PACK_ICON_FILE, Preview, PreviewFormat, Readme, RejectedFile,
    ThemeProblem, ThemeReport,
};
