//! The look of the program in the toolkit's terms: the one conversion of a scheme colour into a toolkit colour, the
//! toolkit's look made from a scheme ([`visuals_of`]), and the colour and icon of a tone ([`look_of`],
//! [`tone_colour_in`]).
//!
//! Reported behaviour: before one place owned the look of a tone, every place that said "this failed" chose its colour
//! and icon itself - the scheme's error colour in 13 places, its milder error colour in 23, its warning colour in 10,
//! the toolkit's copies of the same two colours in 34, and a hard-coded red and green in one dialog - and one refusal
//! was coloured two ways in two panels. Here a tone has one look per scheme, and nothing else turns a scheme colour
//! into a toolkit colour.

use egui::{Color32, Visuals};
use egui_phosphor::regular as ph;
use qymcad_math::Rgb;
use qymcad_phrase::Tone;
use qymcad_scheme::{Brightness, InterfacePaint, Palette, Role};
use qymcad_tool::WorkState;

/// How a tone looks: the colour its words and mark are drawn in, and the icon of its mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// The colour of the words and of the mark; `None` keeps the colour of the place the words are put in, as the
    /// plain text around them.
    pub colour: Option<Color32>,
    /// The icon of the mark, a glyph of the toolkit's icon font; `None` for words said as plain text.
    pub icon: Option<&'static str>,
}

/// The look of `tone` in `palette`: the only place a tone picks its colour and its icon.
///
/// | tone      | colour role            | icon           |
/// |-----------|------------------------|----------------|
/// | `Info`    | the place's (none)     | none           |
/// | `Done`    | the place's (none)     | none           |
/// | `Warning` | `Warning`              | `WARNING`      |
/// | `Refusal` | `ErrorMild`            | `X`            |
/// | `Error`   | `Error`                | `X_CIRCLE`     |
///
/// A refusal takes the milder red: a value or a pick was not taken and nothing broke; an error is the full red of
/// something that did not build. Information and a step done read as the text around them, with no mark: the status
/// line and the plate say "what happened, what to do next" in the plain text colour of the window (in the stock dark
/// look a grey of 140, where the scheme's `UiText` is 180), and a mark is kept for what needs a look.
#[must_use]
pub fn look_of(tone: Tone, palette: &Palette) -> Look {
    let marked = |role: Role, icon: &'static str| Look { colour: Some(colour(palette.colour(role))), icon: Some(icon) };
    match tone {
        Tone::Info | Tone::Done => Look { colour: None, icon: None },
        Tone::Warning => marked(Role::Warning, ph::WARNING),
        Tone::Refusal => marked(Role::ErrorMild, ph::X),
        Tone::Error => marked(Role::Error, ph::X_CIRCLE),
    }
}

/// The look of the state of a piece of work: one refused looks as a notice of an error, one outdated or warned of
/// as one of a warning, one done, being computed or left out wears a mark of its own in the colour of the place.
#[must_use]
pub fn work_look(state: WorkState, palette: &Palette) -> Look {
    let plain = |icon| Look { colour: None, icon: Some(icon) };
    match state {
        WorkState::Ready => plain(ph::CHECK),
        WorkState::Computing => plain(ph::CIRCLE_NOTCH),
        WorkState::Warned | WorkState::Outdated => look_of(Tone::Warning, palette),
        WorkState::Refused => look_of(Tone::Error, palette),
        WorkState::Suppressed => plain(ph::PROHIBIT),
    }
}

/// The words of a thing left out or not built: grey and slanted, in a tree of the document and in a list alike.
#[must_use]
pub fn left_out(words: egui::RichText) -> egui::RichText {
    words.weak().italics()
}

/// The colour of a tone where a colour must be drawn (a frame round a field, a mark alone): the tone's own, or the
/// plain text colour of `ui` for a tone said as plain text.
#[must_use]
pub fn tone_colour_in(tone: Tone, palette: &Palette, ui: &egui::Ui) -> Color32 {
    look_of(tone, palette).colour.unwrap_or_else(|| ui.visuals().text_color())
}

/// Every role [`visuals_of`] lays over the toolkit's look when a scheme paints the interface. A role listed here
/// changes the look; a check walks the list and changes each role alone.
pub const INTERFACE_ROLES: [Role; 14] = [
    Role::UiWindow,
    Role::UiField,
    Role::UiStripe,
    Role::UiOutline,
    Role::UiControl,
    Role::UiControlHover,
    Role::UiControlActive,
    Role::UiAccent,
    Role::UiText,
    Role::UiTextDim,
    Role::UiTextStrong,
    Role::UiLink,
    Role::Warning,
    Role::Error,
];

/// The toolkit's look made from a scheme.
///
/// A scheme that keeps the stock look ([`InterfacePaint::Stock`]) gets the toolkit's own dark or light look exactly
/// as it is: the built-in dark and light schemes must not change as a side effect of schemes being able to paint. A
/// scheme that paints ([`InterfacePaint::Painted`]) lays the colours of [`INTERFACE_ROLES`] over the places of the
/// look. Line widths and rounding are left alone: a scheme is about colour, not shape. The look has four times as
/// many colours as the scheme has interface roles, so some are shared (the text on a pressed button is the text
/// under the cursor).
#[must_use]
pub fn visuals_of(palette: &Palette) -> Visuals {
    let mut visuals = match palette.brightness() {
        Brightness::Dark => Visuals::dark(),
        Brightness::Light => Visuals::light(),
    };
    match palette.interface() {
        InterfacePaint::Stock => visuals,
        InterfacePaint::Painted => {
            paint(&mut visuals, palette);
            visuals
        }
    }
}

/// The colours of a painting scheme laid over the toolkit's look.
fn paint(visuals: &mut Visuals, palette: &Palette) {
    let role = |role: Role| colour(palette.colour(role));
    let window = role(Role::UiWindow);
    let field = role(Role::UiField);
    let outline = role(Role::UiOutline);
    let text = role(Role::UiText);
    let dim = role(Role::UiTextDim);
    let strong = role(Role::UiTextStrong);
    let control = role(Role::UiControl);
    let hover = role(Role::UiControlHover);
    let active = role(Role::UiControlActive);
    let accent = role(Role::UiAccent);

    visuals.panel_fill = window;
    visuals.window_fill = window;
    visuals.extreme_bg_color = field;
    visuals.code_bg_color = field;
    visuals.faint_bg_color = role(Role::UiStripe);
    visuals.window_stroke.color = outline;
    visuals.hyperlink_color = role(Role::UiLink);
    visuals.selection.bg_fill = accent;
    visuals.selection.stroke.color = strong;
    // The scheme has a warning and an error colour already; the toolkit's own warnings take them.
    visuals.warn_fg_color = role(Role::Warning);
    visuals.error_fg_color = role(Role::Error);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = window;
    widgets.noninteractive.weak_bg_fill = window;
    widgets.noninteractive.bg_stroke.color = outline;
    widgets.noninteractive.fg_stroke.color = dim;
    widgets.inactive.bg_fill = control;
    widgets.inactive.weak_bg_fill = control;
    widgets.inactive.fg_stroke.color = text;
    widgets.hovered.bg_fill = hover;
    widgets.hovered.weak_bg_fill = hover;
    widgets.hovered.bg_stroke.color = outline;
    widgets.hovered.fg_stroke.color = strong;
    widgets.active.bg_fill = active;
    widgets.active.weak_bg_fill = active;
    widgets.active.bg_stroke.color = accent;
    widgets.active.fg_stroke.color = strong;
    widgets.open.bg_fill = active;
    widgets.open.weak_bg_fill = active;
    widgets.open.bg_stroke.color = outline;
    widgets.open.fg_stroke.color = strong;
}

/// A scheme colour as a toolkit colour: THE ONE conversion of the program. Every widget of this crate and the 3D area
/// (`qymcad-viewport`) that draws a colour of the scheme goes through it.
#[must_use]
pub fn colour(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}

/// The colour of a role of `palette`, in the toolkit's terms.
pub(crate) fn role_colour(palette: &Palette, role: Role) -> Color32 {
    colour(palette.colour(role))
}
