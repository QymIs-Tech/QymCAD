//! Every icon token has a colour in every built-in scheme, written with or without the leading `--`, an unknown token
//! has none, and the icon stroke keeps its released values: black on the dark scheme, mid grey on the light one.
//!
//! The released door returned the text `#000000`; the next door `Palette::token_colour` returns the colour, and writing
//! it as text is the icon crate's job. The fingerprint half is held by
//! `tests/file.rs::the_fingerprint_changes_with_every_field`, which walks every role, the icon stroke among them.

use qymcad_math::Rgb;
use qymcad_scheme::{Role, builtin, dark, light};

/// A token the program must not know and why.
struct Unknown {
    token: &'static str,
    why: &'static str,
}

#[test]
fn every_icon_token_has_a_colour_in_every_built_in_scheme_in_both_spellings() {
    let mut failures = Vec::new();
    for palette in builtin() {
        for token in Role::tokens() {
            let bare = palette.token_colour(token);
            let dashed = palette.token_colour(&format!("--{token}"));
            match bare {
                None => failures.push(format!("{}: {token} has no colour", palette.id())),
                Some(colour) => {
                    if dashed != bare {
                        failures.push(format!("{}: --{token} is {dashed:?}, {token} is {colour:?}", palette.id()));
                    }
                    let role = Role::from_token(token).expect("a listed token has a role");
                    if colour != palette.colour(role) {
                        failures.push(format!("{}: {token} is not the colour of {role:?}", palette.id()));
                    }
                }
            }
        }
        let unknown = [
            Unknown { token: "invalid-token", why: "no such token" },
            Unknown { token: "icon_stroke", why: "the role file name, not the token" },
            Unknown { token: "---icon-stroke", why: "three dashes" },
            Unknown { token: "", why: "empty" },
        ];
        for row in &unknown {
            if let Some(colour) = palette.token_colour(row.token) {
                failures.push(format!("{}: {:?} ({}) gave {colour:?}", palette.id(), row.token, row.why));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_icon_stroke_is_black_on_dark_and_mid_grey_on_light() {
    assert_eq!(dark().token_colour("icon-stroke"), Some(Rgb { r: 0, g: 0, b: 0 }), "#000000 in the dark scheme");
    let grey = Some(Rgb { r: 128, g: 128, b: 128 });
    assert_eq!(light().token_colour("icon-stroke"), grey, "#808080 in the light scheme");
}
