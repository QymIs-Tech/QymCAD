//! The look of a tone and the look of the toolkit, by tables over every tone, every built-in scheme and every
//! interface role.

use egui::{Color32, Visuals};
use qymcad_math::Rgb;
use qymcad_phrase::Tone;
use qymcad_scheme::{InterfacePaint, Palette, Role, builtin, dark, light};
use qymcad_ui::{INTERFACE_ROLES, look_of, visuals_of};

#[path = "look/painted_schemes.rs"]
mod painted_schemes;

/// How a tone must look: plain words in the colour of the place, or a mark of its own in the colour of a role.
enum Wanted {
    /// No icon and no colour of its own: information and a step done read as the text around them.
    Plain,
    /// An icon no other tone has, in the colour of the role.
    Marked(Role),
}

/// A tone and how it must look.
struct ToneRow {
    tone: Tone,
    wanted: Wanted,
}

/// Every tone of the program. A tone added to the enum and not here fails the exhaustive match of `all_tones`.
fn all_tones() -> Vec<ToneRow> {
    let tones = [Tone::Info, Tone::Done, Tone::Warning, Tone::Refusal, Tone::Error];
    tones
        .into_iter()
        .map(|tone| {
            let wanted = match tone {
                Tone::Info | Tone::Done => Wanted::Plain,
                Tone::Warning => Wanted::Marked(Role::Warning),
                Tone::Refusal => Wanted::Marked(Role::ErrorMild),
                Tone::Error => Wanted::Marked(Role::Error),
            };
            ToneRow { tone, wanted }
        })
        .collect()
}

fn toolkit(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

#[test]
fn every_tone_but_plain_words_takes_its_role_colour_and_an_icon_of_its_own_in_every_builtin_scheme() {
    let mut failures = Vec::new();
    for palette in builtin() {
        let mut icons = Vec::new();
        for row in all_tones() {
            let look = look_of(row.tone, &palette);
            match row.wanted {
                Wanted::Plain => {
                    if look.colour.is_some() || look.icon.is_some() {
                        failures.push(format!("{}: {:?} is {:?}, want plain words", palette.id(), row.tone, look));
                    }
                }
                Wanted::Marked(role) => {
                    let want = toolkit(palette.colour(role));
                    if look.colour != Some(want) {
                        failures.push(format!(
                            "{}: {:?} is {:?}, want {:?}",
                            palette.id(),
                            row.tone,
                            look.colour,
                            want
                        ));
                    }
                    match look.icon {
                        Some(icon) if !icon.is_empty() && !icons.contains(&icon) => icons.push(icon),
                        _ => failures.push(format!("{}: {:?} has no icon of its own", palette.id(), row.tone)),
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_marked_tone_follows_the_scheme_a_light_and_a_dark_scheme_colour_it_differently() {
    let night = dark();
    let day = light();
    for row in all_tones() {
        if let Wanted::Marked(_) = row.wanted {
            assert_ne!(look_of(row.tone, &night).colour, look_of(row.tone, &day).colour, "{:?}", row.tone);
        }
    }
}

#[test]
fn a_stock_scheme_keeps_the_toolkit_look_exactly() {
    assert_eq!(visuals_of(&dark()), Visuals::dark());
    assert_eq!(visuals_of(&light()), Visuals::light());
}

/// A painting copy of a scheme, which the person could edit.
fn painting(of: &Palette) -> Palette {
    let mut copy = of.copy(&[], "painted").expect("a copy");
    copy.set_interface(InterfacePaint::Painted).expect("an own scheme paints");
    copy
}

/// A colour no scheme holds for a role: each channel turned over.
fn other(rgb: Rgb) -> Rgb {
    Rgb { r: 255 - rgb.r, g: rgb.g ^ 0x55, b: 255 - rgb.b }
}

#[test]
fn every_interface_role_visuals_of_claims_changes_the_look_and_a_stock_scheme_ignores_it() {
    let mut failures = Vec::new();
    for base in [dark(), light()] {
        let painted = painting(&base);
        let before = visuals_of(&painted);
        let mut stock = base.copy(&[], "stock").expect("a copy");
        stock.set_interface(InterfacePaint::Stock).expect("an own scheme");
        let stock_before = visuals_of(&stock);
        for role in INTERFACE_ROLES {
            let mut changed = painted.clone();
            changed.set_colour(role, other(painted.colour(role))).expect("an own scheme");
            if visuals_of(&changed) == before {
                failures.push(format!("{}: {role:?} is claimed and changes nothing", base.id()));
            }
            let mut stock_changed = stock.clone();
            stock_changed.set_colour(role, other(stock.colour(role))).expect("an own scheme");
            if visuals_of(&stock_changed) != stock_before {
                failures.push(format!("{}: {role:?} changes the stock look", base.id()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_role_outside_the_interface_roles_does_not_change_the_look() {
    let painted = painting(&dark());
    let before = visuals_of(&painted);
    let mut failures = Vec::new();
    for role in Role::ALL.iter().copied().filter(|role| !INTERFACE_ROLES.contains(role)) {
        let mut changed = painted.clone();
        changed.set_colour(role, other(painted.colour(role))).expect("an own scheme");
        if visuals_of(&changed) != before {
            failures.push(format!("{role:?} changes the look and is not listed among the interface roles"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
