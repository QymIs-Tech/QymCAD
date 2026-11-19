//! The toolkit's look made from a scheme, more of it: a painting copy of the stock dark or light scheme starts from
//! exactly the stock look; a built-in scheme that paints the interface paints the panels, the buttons and the
//! selection in its own colours, leaves the widths of lines alone, and two built-in schemes paint.
//!
//! A module of `tests/look.rs`: it makes its painting copies by
//! that target's [`painting`].

use qymcad_scheme::Brightness;

use super::*;

/// The toolkit's stock look of the brightness of `palette`.
fn stock_of(palette: &Palette) -> Visuals {
    match palette.brightness() {
        Brightness::Dark => Visuals::dark(),
        Brightness::Light => Visuals::light(),
    }
}

/// A place of the look a scheme colours, and its name in a failure.
struct Place {
    name: &'static str,
    of: fn(&Visuals) -> Color32,
}

/// The places the released check compared a painting copy of a stock scheme over.
const PLACES: [Place; 12] = [
    Place { name: "the background of a panel", of: |v| v.panel_fill },
    Place { name: "the background of a window", of: |v| v.window_fill },
    Place { name: "an input field", of: |v| v.extreme_bg_color },
    Place { name: "the border of a window", of: |v| v.window_stroke.color },
    Place { name: "a link", of: |v| v.hyperlink_color },
    Place { name: "the selection", of: |v| v.selection.bg_fill },
    Place { name: "a button", of: |v| v.widgets.inactive.bg_fill },
    Place { name: "a button under the cursor", of: |v| v.widgets.hovered.bg_fill },
    Place { name: "a pressed button", of: |v| v.widgets.active.bg_fill },
    Place { name: "the text", of: |v| v.widgets.inactive.fg_stroke.color },
    Place { name: "the muted text", of: |v| v.widgets.noninteractive.fg_stroke.color },
    Place { name: "the text under the cursor", of: |v| v.widgets.hovered.fg_stroke.color },
];

/// A COPY OF THE STOCK DARK OR LIGHT SCHEME SET TO PAINT STARTS FROM EXACTLY WHAT WAS SEEN: its interface colours
/// are the stock ones, so "paint the interface" does not repaint at random.
#[test]
fn a_painting_copy_of_a_stock_scheme_starts_from_the_stock_look() {
    let mut failures = Vec::new();
    for base in [dark(), light()] {
        let painted = visuals_of(&painting(&base));
        let stock = stock_of(&base);
        for place in &PLACES {
            let now = (place.of)(&painted);
            let was = (place.of)(&stock);
            if now != was {
                failures.push(format!("{}: {} is {now:?}, the stock look has {was:?}", base.id(), place.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// How many built-in schemes paint the interface: Dracula and Alucard.
const PAINTING_BUILTINS: usize = 2;

/// A BUILT-IN SCHEME THAT PAINTS THE INTERFACE PAINTS IT: the panel in its window colour, the button in its control
/// colour, the selection in its accent, the panel no longer the stock one, and the width of a line the stock width.
#[test]
fn a_builtin_scheme_that_paints_the_interface_paints_it_and_leaves_the_widths() {
    let mut failures = Vec::new();
    let painting_ones: Vec<Palette> =
        builtin().into_iter().filter(|palette| palette.interface() == InterfacePaint::Painted).collect();
    for palette in &painting_ones {
        let look = visuals_of(palette);
        let stock = stock_of(palette);
        let role = |role: Role| toolkit(palette.colour(role));
        if look.panel_fill != role(Role::UiWindow) {
            failures.push(format!("{}: the panel is not painted", palette.id()));
        }
        if look.widgets.inactive.bg_fill != role(Role::UiControl) {
            failures.push(format!("{}: the button is not painted", palette.id()));
        }
        if look.selection.bg_fill != role(Role::UiAccent) {
            failures.push(format!("{}: the selection is not painted", palette.id()));
        }
        if look.panel_fill == stock.panel_fill {
            failures.push(format!("{}: paints the interface and the panel stayed stock", palette.id()));
        }
        if look.widgets.hovered.fg_stroke.width.to_bits() != stock.widgets.hovered.fg_stroke.width.to_bits() {
            failures.push(format!("{}: reached into the width of a line", palette.id()));
        }
    }
    if painting_ones.len() != PAINTING_BUILTINS {
        failures.push(format!("{} built-in schemes paint, not {PAINTING_BUILTINS}", painting_ones.len()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
