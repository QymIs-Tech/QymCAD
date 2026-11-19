//! The colours of the program, named by meaning.
//!
//! Reported behaviour: the light theme left the viewport and the sketcher black and the bar of the tool in hand dark,
//! because the viewport was filled with a grey literal and the bar was built by a function that could not see the
//! theme. While a colour is a number at the place that draws it, a theme lags behind every new tool; so the code asks
//! for a meaning and the scheme answers with a colour.
//!
//! - [`Role`]: the one list of colour roles. Editor groups ([`RoleGroup`]), catalogue keys ([`Role::key`]) and icon
//!   tokens ([`Role::token`]) come from it, so they cannot drift apart.
//! - [`Palette`]: a scheme - id, name, every role's colour, [`Shading`] - read and written as one `.ron` file through
//!   [`qymcad_home::Resource`]. [`Palette::fingerprint`] keys the render caches.
//! - [`BuiltinScheme`], [`builtin()`]: dark (the program's own look, transcribed), light (derived by
//!   [`toward_light`]), Dracula and Alucard.
//! - [`lit`], [`brighten`], [`tint`], [`luminance`], [`Hsl`]: the colour arithmetic a scheme decides.
//!
//! The conversion of a palette to the toolkit's look lives in the UI crate; this crate knows no screen.

mod builtin;
mod palette;
mod problem;
mod role;
mod shade;

pub use builtin::{BuiltinScheme, alucard, builtin, dark, dracula, light};
pub use palette::{Brightness, InterfacePaint, Palette, SchemeName, Shading};
pub use problem::{SchemeProblem, ShadingPart};
pub use role::{Role, RoleGroup, RoleSection};
pub use shade::{Hsl, Lift, Lighting, brighten, lit, luminance, tint, toward_light};
