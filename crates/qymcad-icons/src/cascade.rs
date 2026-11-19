//! The cascade: the active themes in the person's order, then the default theme; the first theme that draws an icon
//! gives it, and its colour tokens are painted in the scheme's colours.

use std::sync::Arc;

use qymcad_home::{Conflict, ResourceId, ResourceShelf};
use qymcad_math::Rgb;
use qymcad_scheme::{Palette, Role};

use crate::id::IconId;
use crate::theme::IconTheme;

/// The id of the default theme, the last of every cascade.
pub const DEFAULT_THEME: &str = "default";

/// The deepest nesting of `var()` fallbacks that is painted; the checker refuses deeper ones already.
const MAX_PAINT_DEPTH: usize = 10;

/// The drawing of last resort: a square outline in the stroke colour, so a missing icon is a visible box and not a
/// gap in a toolbar.
const FALLBACK_SVG: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><rect width=\"24\" \
height=\"24\" fill=\"none\" stroke=\"currentColor\"/></svg>";

/// The themes to look icons up in, highest first, ending with the default theme by construction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconCascade {
    themes: Vec<ResourceId>,
}

impl IconCascade {
    /// A cascade of the active themes in the person's order. The default theme and repeated ids are dropped from
    /// `active` and the default theme closes the cascade.
    #[must_use]
    pub fn new(active: &[ResourceId]) -> IconCascade {
        let mut themes: Vec<ResourceId> = Vec::new();
        for id in active {
            if id.as_str() != DEFAULT_THEME && !themes.contains(id) {
                themes.push(id.clone());
            }
        }
        themes.push(ResourceId::declared(DEFAULT_THEME));
        IconCascade { themes }
    }

    /// Every theme of the cascade, highest first, the default last.
    #[must_use]
    pub fn themes(&self) -> &[ResourceId] {
        &self.themes
    }

    /// The themes the person activated, without the default.
    #[must_use]
    pub fn active(&self) -> &[ResourceId] {
        self.themes.split_last().map_or(&[], |(_default, active)| active)
    }
}

/// Where a resolved icon came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconSource {
    /// A theme of the cascade.
    Theme(ResourceId),
    /// No theme drew it: the square outline.
    Fallback,
}

/// An icon ready to draw: its SVG with the tokens painted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedIcon {
    /// The SVG bytes.
    pub svg: Arc<[u8]>,
    /// The theme that gave it.
    pub from: IconSource,
}

/// The theme of an id on the shelf, unless it is in conflict with another of the same id: a conflicting theme is
/// shown in the manager with its conflict and never drawn from.
fn theme_of<'a>(shelf: &'a ResourceShelf<IconTheme>, id: &ResourceId) -> Option<&'a IconTheme> {
    shelf
        .items
        .iter()
        .find(|shelved| shelved.item.manifest().id() == id.as_str() && matches!(shelved.conflict, Conflict::None))
        .map(|shelved| &shelved.item)
}

/// The icon as the cascade gives it, painted in the palette.
#[must_use]
pub fn resolve(cascade: &IconCascade, shelf: &ResourceShelf<IconTheme>, id: IconId, palette: &Palette) -> ResolvedIcon {
    for theme_id in cascade.themes() {
        if let Some(svg) = theme_of(shelf, theme_id).and_then(|theme| theme.svg(id)) {
            return ResolvedIcon {
                svg: Arc::from(paint_tokens(&svg, palette)),
                from: IconSource::Theme(theme_id.clone()),
            };
        }
    }
    ResolvedIcon { svg: Arc::from(paint_tokens(FALLBACK_SVG, palette)), from: IconSource::Fallback }
}

/// A colour as `#RRGGBB`.
fn hex(colour: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", colour.r, colour.g, colour.b)
}

/// The SVG with every `var(--token, fallback)` replaced by the palette's colour of the token (or the fallback, for a
/// token the program does not know), and `currentColor` in a colour place replaced by the stroke colour.
///
/// `currentColor` is replaced only where it is a colour (`fill="currentColor"`, `stroke: currentColor;`, the fallback
/// of a `var()`), never in an id, a class or text that happens to contain the word.
#[must_use]
pub fn paint_tokens(svg: &[u8], palette: &Palette) -> Vec<u8> {
    let has_var = svg.windows(4).any(|window| window == b"var(");
    let has_current = svg.windows(12).any(|window| window.eq_ignore_ascii_case(b"currentcolor"));
    if !has_var && !has_current {
        return svg.to_vec();
    }
    let Ok(text) = std::str::from_utf8(svg) else { return svg.to_vec() };
    let painted = if has_var { paint_vars(text, palette, 0) } else { text.to_owned() };
    paint_current_colour(&painted, palette.colour(Role::IconStroke)).into_bytes()
}

/// `var()` expressions replaced, fallbacks followed `depth` levels down.
fn paint_vars(text: &str, palette: &Palette, depth: usize) -> String {
    if depth > MAX_PAINT_DEPTH || !text.contains("var(") {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("var(") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 4..];
        let Some(end) = crate::svg::rules::closing(after, 0) else {
            out.push_str("var(");
            rest = after;
            continue;
        };
        let inside = &after[..end];
        let colour = match inside.split_once(',') {
            Some(parts) => {
                palette.token_colour(parts.0.trim()).map_or_else(|| paint_vars(parts.1.trim(), palette, depth + 1), hex)
            }
            None => hex(palette.token_colour(inside.trim()).unwrap_or_else(|| palette.colour(Role::IconStroke))),
        };
        out.push_str(&colour);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The attributes and CSS properties that take a colour.
const COLOUR_PLACES: &[&str] =
    &["fill", "stroke", "stop-color", "flood-color", "lighting-color", "color", "outline-color", "border-color"];

/// `currentColor` replaced by `stroke` wherever it stands as a colour.
fn paint_current_colour(text: &str, stroke: Rgb) -> String {
    const WORD: &str = "currentcolor";
    let stroke = hex(stroke);
    let lower = text.to_ascii_lowercase();
    if !lower.contains(WORD) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(relative) = lower[from..].find(WORD) {
        let start = from + relative;
        let end = start + WORD.len();
        out.push_str(&text[from..start]);
        if is_colour_place(Around { before: &text[..start], after: &text[end..] }) {
            out.push_str(&stroke);
        } else {
            out.push_str(&text[start..end]);
        }
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// The text before and after a word.
#[derive(Clone, Copy)]
struct Around<'a> {
    before: &'a str,
    after: &'a str,
}

/// Whether the word between `before` and `after` stands as a colour: the value of a colour attribute, of a colour CSS
/// property, or the fallback of a `var()`.
fn is_colour_place(around: Around<'_>) -> bool {
    let Around { before, after } = around;
    let next = after.chars().next();
    if !matches!(next, None | Some('"' | '\'' | ';' | ')' | '}' | '>' | '/' | '!' | ' ' | '\t' | '\r' | '\n')) {
        return false;
    }
    let before = before.trim_end();
    let quote = before.chars().last().filter(|c| matches!(c, '"' | '\''));
    let unquoted = quote.map_or(before, |q| before.strip_suffix(q).unwrap_or(before)).trim_end();
    if let Some(name) = unquoted.strip_suffix('=') {
        let attribute = name.trim_end().rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != ':').next();
        let local = attribute.unwrap_or_default().rsplit(':').next().unwrap_or_default().to_ascii_lowercase();
        let closes = quote.is_none_or(|q| after.trim_start().starts_with(q));
        return COLOUR_PLACES.contains(&local.as_str()) && closes;
    }
    if let Some(name) = before.strip_suffix(':') {
        let property = name.trim_end().rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '-').next();
        return COLOUR_PLACES.contains(&property.unwrap_or_default().to_ascii_lowercase().as_str());
    }
    before.ends_with(',') && after.trim_start().starts_with(')')
}
