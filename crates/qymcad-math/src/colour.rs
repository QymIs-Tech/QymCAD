//! The one colour type of the program: a colour a file gives, a face colour the person picked, a role of a colour
//! scheme. Plain bytes in the standard RGB space; the conversion to the screen's colour type lives in the UI crates.

use serde::{Deserialize, Serialize};

/// A colour in the standard RGB space, one byte a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}
