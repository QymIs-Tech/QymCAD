//! The checks of the icon themes, one binary: the themes, the generated inputs and the case table of an SVG, and the
//! checks that call their helpers - the cascade of the themes, their discovery in a folder, the sealed packages, a
//! theme read again and the rules of an SVG; what those share beyond the three is in `kit`.

mod generated;
mod svg;
mod themes;

mod cascade;
mod discovery;
mod kit;
mod packages;
mod reload;
mod svg_policy;
