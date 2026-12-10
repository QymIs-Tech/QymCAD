//! A button showing an icon: a glyph of the toolkit's icon font, or a tool icon an icon theme resolved
//! ([`qymcad_icons::resolve`]). Its words are its hover, in the person's language: a button without words is a puzzle.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use egui::load::Bytes;
use egui::{Button, Context, Image, Response, RichText, Ui};
use qymcad_icons::{IconId, ResolvedIcon};
use qymcad_phrase::Phrase;
use qymcad_tool::Lit;
use qymcad_words::Words;

/// What a button shows.
#[derive(Clone, Copy)]
pub enum ButtonIcon<'a> {
    /// A glyph of the toolkit's icon font (`egui_phosphor::regular::*`).
    Glyph(&'static str),
    /// A tool icon as the icon themes drew it.
    Theme(ThemeIcon<'a>),
}

/// A tool icon resolved by the icon themes, with the id it was resolved for.
#[derive(Clone, Copy)]
pub struct ThemeIcon<'a> {
    /// Which icon.
    pub id: IconId,
    /// Its picture, painted in the scheme.
    pub icon: &'a ResolvedIcon,
}

/// Whether a button is shown pressed in: the tool in hand, the mode switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonState {
    /// At rest.
    Idle,
    /// Pressed in.
    Selected,
}

/// What an icon button is drawn from.
pub struct IconButton<'a> {
    /// What it shows.
    pub icon: ButtonIcon<'a>,
    /// What it does, shown on hover.
    pub tip: &'a Phrase,
    /// Whether it is pressed in.
    pub state: ButtonState,
    /// The size of the icon, in points.
    pub size: f32,
    /// The words of the person's language.
    pub words: &'a Words,
}

/// Draws an icon button; the response says whether it was clicked.
///
/// A theme icon is handed to the toolkit's image loader under an address made of the icon's file and a digest of its
/// painted bytes, so a change of scheme or theme is a new picture, never a stale one from the cache. The SVG loader
/// must be installed once per context ([`install_loaders`]).
pub fn icon_button(ui: &mut Ui, button: &IconButton<'_>) -> Response {
    let selected = button.state == ButtonState::Selected;
    let response = match button.icon {
        ButtonIcon::Glyph(glyph) => ui.add(Button::new(RichText::new(glyph).size(button.size)).selected(selected)),
        ButtonIcon::Theme(theme) => {
            let image = Image::from_bytes(address_of(theme), Bytes::Shared(theme.icon.svg.clone()))
                .fit_to_exact_size(egui::vec2(button.size, button.size));
            ui.add(Button::image(image).selected(selected))
        }
    };
    response.on_hover_text(button.words.say(button.tip))
}

/// Draws an icon alone, not a button: the head of a tool's bar, a row of the list of a bar's buttons. The same address
/// as [`icon_button`], so the picture is the one the button shows. A glyph takes the square a theme's icon takes, its
/// middle at the square's: a label of the glyph stands a line of the font high, taller than the square, and a bar
/// headed by a glyph pushed everything under it down.
pub fn icon_widget(ui: &mut Ui, icon: ButtonIcon<'_>, size: f32) -> Response {
    match icon {
        ButtonIcon::Glyph(glyph) => {
            let (rect, shown) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
            // painted, the glyph would stand out of the tree of what the window shows: it is named there by itself
            shown.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, glyph));
            let colour = ui.visuals().text_color();
            let _drawn = ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                egui::FontId::proportional(size),
                colour,
            );
            shown
        }
        ButtonIcon::Theme(theme) => {
            let image = Image::from_bytes(address_of(theme), Bytes::Shared(theme.icon.svg.clone()))
                .fit_to_exact_size(egui::vec2(size, size));
            ui.add(image)
        }
    }
}

/// THE TEXT OF A BUTTON, AN ITEM OR A TITLE WITH ITS GLYPH: the glyph of the font of icons, one space, the words. The
/// one way every place of the window joins a glyph to its words: one space or two had stood between them place by
/// place.
#[must_use]
pub fn glyph_words(glyph: &'static str, words: &str) -> String {
    format!("{glyph} {words}")
}

/// Draws a button with an icon before its words: a declared button of a workbench. With no icon it is a button of
/// words alone. The same address as [`icon_button`], so the picture is the one every button of that icon shows.
pub(crate) fn worded_button(ui: &mut Ui, icon: Option<ButtonIcon<'_>>, words: String, shape: Shape) -> Response {
    let Shape { size, lit } = shape;
    let button = match icon {
        None => Button::new(words),
        Some(ButtonIcon::Glyph(glyph)) => Button::new(glyph_words(glyph, &words)),
        Some(ButtonIcon::Theme(theme)) => {
            let image = Image::from_bytes(address_of(theme), Bytes::Shared(theme.icon.svg.clone()))
                .fit_to_exact_size(egui::vec2(size, size));
            Button::image_and_text(image, words)
        }
    };
    ui.add(button.selected(lit == Lit::On))
}

/// How a worded button stands: the size of its icon, and whether it is drawn pressed in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    /// The size of its icon, points.
    pub(crate) size: f32,
    /// Pressed in: a pick that is going on.
    pub(crate) lit: Lit,
}

/// Installs the toolkit's image loaders (SVG among them) into a context: the theme icons of [`icon_button`] are SVG.
pub fn install_loaders(ctx: &Context) {
    egui_extras::install_image_loaders(ctx);
}

/// The loader address of a resolved icon: its file and a digest of its bytes.
fn address_of(theme: ThemeIcon<'_>) -> String {
    let mut hasher = DefaultHasher::new();
    theme.icon.svg.hash(&mut hasher);
    format!("bytes://qymcad-icon/{}/{:016x}.svg", theme.id.file(), hasher.finish())
}
