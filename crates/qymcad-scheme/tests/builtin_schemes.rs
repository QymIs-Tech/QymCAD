//! The built-in schemes are found by the id the settings store and only by it, and each says whether its canvas is
//! light, the mark the light rule and the toolkit look both follow.
//!
//! Adds to `tests/schemes.rs` what the released probes held and the next probes leave out:
//! `qymcad-scheme/src/tests.rs::the_light_scheme_actually_lightens_the_canvas` and
//! `qymcad/src/gui/scheme_flow.rs::the_light_scheme_actually_lightens_the_canvas` asserted that the light scheme is
//! marked light (`tests/schemes.rs::the_light_scheme_lightens_the_canvas_and_keeps_hues` measures the canvas only);
//! `qymcad/src/gui/scheme_flow.rs::an_unknown_scheme_falls_back_to_dark` needs an unknown id to name no built-in
//! scheme, after which the window takes the dark one (`qymcad/src/look.rs`, `follow`).

use std::collections::BTreeSet;

use qymcad_scheme::{Brightness, BuiltinScheme, builtin};

/// A built-in scheme and the brightness of its canvas.
struct Canvas {
    scheme: BuiltinScheme,
    brightness: Brightness,
}

#[test]
fn every_built_in_scheme_says_whether_its_canvas_is_light() {
    let rows = [
        Canvas { scheme: BuiltinScheme::Dark, brightness: Brightness::Dark },
        Canvas { scheme: BuiltinScheme::Light, brightness: Brightness::Light },
        Canvas { scheme: BuiltinScheme::Dracula, brightness: Brightness::Dark },
        Canvas { scheme: BuiltinScheme::Alucard, brightness: Brightness::Light },
    ];
    assert_eq!(rows.len(), BuiltinScheme::ALL.len(), "a built-in scheme was added: give it a row");
    for row in &rows {
        assert_eq!(row.scheme.palette().brightness(), row.brightness, "{:?}", row.scheme);
    }
}

#[test]
fn a_built_in_scheme_is_found_by_its_id_and_an_unknown_id_finds_none() {
    let mut ids = BTreeSet::new();
    for (scheme, palette) in BuiltinScheme::ALL.iter().zip(builtin()) {
        assert!(ids.insert(scheme.id()), "{:?}: the id {} is used twice", scheme, scheme.id());
        assert_eq!(BuiltinScheme::of_id(scheme.id()), Some(*scheme), "{scheme:?}: its id does not find it");
        assert_eq!(palette.id(), scheme.id(), "{scheme:?}: the palette carries another id");
        assert!(palette.is_built_in(), "{scheme:?}: the palette is not marked built in");
    }
    for unknown in ["neon-from-the-future", "Dark", "dark ", "dark-1", ""] {
        assert_eq!(BuiltinScheme::of_id(unknown), None, "{unknown:?} was taken for a built-in scheme");
    }
}
