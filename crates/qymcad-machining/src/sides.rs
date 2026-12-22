//! THE SIDES OF A BOX IN WORDS, "40 x 30 x 15 mm": the one job owned here, for the window that brings a part in, the
//! setup sheet and the tool "Compare with the CAD".

use qymcad_math::Vec3;
use qymcad_phrase::{Arg, LengthArg, Phrase, UnitWritten, key};

/// THE SIDES `sides`, mm along X, Y and Z, IN WORDS: the unit is written once, after the last.
pub(crate) fn sides_said(sides: Vec3) -> Phrase {
    let side = |mm: f64, unit| Arg::Length(LengthArg { mm, unit });
    Phrase::new(key!("cam-size-sides"))
        .with("x", side(sides.x, UnitWritten::Left))
        .with("y", side(sides.y, UnitWritten::Left))
        .with("z", side(sides.z, UnitWritten::After))
}
