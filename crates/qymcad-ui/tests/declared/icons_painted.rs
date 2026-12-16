//! EVERY ICON OF THE DEFAULT THEME IS DRAWN ON A BUTTON AS A PICTURE: the theme gives each icon of the program its
//! SVG, painted in the scheme, and a button of it, drawn through the toolkit's loaders, paints an image - not an
//! empty square, not a gap - and the picture it sends to the screen holds visible pixels.
//!
//! A module of `tests/declared.rs`: it takes the words of that target ([`words`]).

use std::sync::Arc;

use qymcad_icons::{IconId, IconSource, ResolvedIcon, builtin_themes, paint_tokens};
use qymcad_ui::{ButtonIcon, ButtonState, ButtonTip, IconButton, ThemeIcon, icon_button, install_loaders};

use super::*;
use egui::TextureId;
use egui::epaint::Shape;

/// The size of an icon of a bar of buttons, in points.
const ICON: f32 = 24.0;

#[test]
fn every_icon_of_the_default_theme_is_drawn_on_a_button_as_a_picture() {
    let themes = builtin_themes().expect("the built-in themes read");
    let default = themes.first().expect("the default theme leads");
    let palette = dark();
    let mut failures = Vec::new();
    for id in IconId::ALL.iter().copied() {
        let Some(svg) = default.svg(id) else {
            failures.push(format!("{id:?}: the default theme has no picture of it"));
            continue;
        };
        let icon = painted(&svg, &palette);
        let Frames { pictures, seen, cover: _ } = drawn_twice(id, &icon, ButtonState::Idle);
        if pictures == 0 {
            failures.push(format!("{id:?}: the button painted no picture"));
        }
        if !seen.iter().any(|picture| picture.size > 0 && picture.pixels.iter().any(|p| p.a() > 0)) {
            failures.push(format!("{id:?}: no picture of visible pixels went to the screen"));
        }
    }
    assert!(failures.is_empty(), "{} icons failed:\n{}", failures.len(), failures.join("\n"));
}

/// A picture a frame sent to the screen: how many pixels it holds, and the pixels.
struct Uploaded {
    size: usize,
    pixels: Vec<egui::Color32>,
}

/// The pictures `delta` sends to the screen whole or in part.
fn uploaded(delta: &egui::TexturesDelta) -> Vec<Uploaded> {
    delta
        .set
        .iter()
        .map(|set| match &set.1.image {
            egui::ImageData::Color(image) => {
                Uploaded { size: image.size[0] * image.size[1], pixels: image.pixels.clone() }
            }
        })
        .collect()
}

/// How opaque, of 255, each picture in `shape` is laid - an image a loader made, not a glyph of the font, whose atlas
/// is the default texture.
fn covers_in(shape: &Shape) -> Vec<u8> {
    match shape {
        Shape::Mesh(mesh) if mesh.texture_id != TextureId::default() => {
            mesh.vertices.iter().map(|vertex| vertex.color.a()).max().into_iter().collect()
        }
        // an image is a rectangle filled from its texture
        Shape::Rect(rect) if rect.fill_texture_id() != TextureId::default() => vec![rect.fill.a()],
        Shape::Vec(inner) => inner.iter().flat_map(covers_in).collect(),
        Shape::Noop
        | Shape::Circle(_)
        | Shape::Ellipse(_)
        | Shape::LineSegment { .. }
        | Shape::Path(_)
        | Shape::Rect(_)
        | Shape::Mesh(_)
        | Shape::Text(_)
        | Shape::QuadraticBezier(_)
        | Shape::CubicBezier(_)
        | Shape::Callback(_) => Vec::new(),
    }
}

/// What a button of an icon painted in two frames: the pieces painted from a picture in the last, and the pictures
/// both sent to the screen. The loader takes the bytes in the first frame; the second paints what it made of them.
struct Frames {
    pictures: usize,
    /// How opaque the picture is laid, of 255.
    cover: u8,
    seen: Vec<Uploaded>,
}

fn drawn_twice(id: IconId, icon: &ResolvedIcon, state: ButtonState) -> Frames {
    let words = words();
    let tip = Phrase::new(key!("card-title"));
    let ctx = Context::default();
    install_loaders(&ctx);
    let mut frames = Frames { pictures: 0, cover: 0, seen: Vec::new() };
    for _drawn in 0..2 {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..RawInput::default() };
        let output = ctx.run_ui(input, |ui| {
            let button = IconButton {
                icon: ButtonIcon::Theme(ThemeIcon { id, icon }),
                tip: ButtonTip::Words(&tip),
                state,
                size: ICON,
                words: &words,
            };
            let _pressed = icon_button(ui, &button);
        });
        let covers: Vec<u8> = output.shapes.iter().flat_map(|clipped| covers_in(&clipped.shape)).collect();
        frames.pictures = covers.len();
        frames.cover = covers.into_iter().max().unwrap_or(0);
        frames.seen.extend(uploaded(&output.textures_delta));
    }
    frames
}

/// The icon `svg` of the default theme painted in `palette`, as the theme hands it to a button.
fn painted(svg: &[u8], palette: &Palette) -> ResolvedIcon {
    let themes = builtin_themes().expect("the built-in themes read");
    let default = themes.first().expect("the default theme leads");
    ResolvedIcon {
        svg: Arc::from(paint_tokens(svg, palette)),
        from: IconSource::Theme(default.manifest().resource_id().clone()),
    }
}

/// The pixels a button of the icon `id` of `svg` painted in `palette` sends to the screen.
fn pixels_of(id: IconId, svg: &[u8], palette: &Palette) -> Vec<egui::Color32> {
    drawn_twice(id, &painted(svg, palette), ButtonState::Idle)
        .seen
        .into_iter()
        .flat_map(|picture| picture.pixels)
        .collect()
}

/// AN ICON DRAWN IS THE ONE PAINTED IN THE SCHEME IT WAS GIVEN: the line icon of the default theme painted in the light
/// scheme and drawn on a button sends other pixels to the screen than the same icon painted in the dark one - the
/// picture drawn is the one handed to the button, not a default one the first drawing kept.
#[test]
fn an_icon_drawn_is_the_one_painted_in_the_scheme_it_was_given() {
    let themes = builtin_themes().expect("the built-in themes read");
    let default = themes.first().expect("the default theme leads");
    let svg = default.svg(IconId::SketchLine).expect("the line icon of the default theme");
    let light = pixels_of(IconId::SketchLine, &svg, &qymcad_scheme::light());
    let dark = pixels_of(IconId::SketchLine, &svg, &dark());
    assert!(!light.is_empty() && !dark.is_empty(), "GUARD: both buttons sent a picture");
    assert_ne!(light, dark, "the icon painted in the light scheme was drawn as the dark one");
}

#[test]
fn a_button_with_nothing_to_work_on_is_drawn_faded() {
    let themes = builtin_themes().expect("the built-in themes read");
    let default = themes.first().expect("the default theme leads");
    let icon = painted(&default.svg(IconId::SketchLine).expect("the line icon of the default theme"), &dark());
    let cover = |state| drawn_twice(IconId::SketchLine, &icon, state).cover;
    let idle = cover(ButtonState::Idle);
    let lacking = cover(ButtonState::Lacking);
    assert!(lacking > 0 && lacking < idle, "the picture is laid at {lacking} of 255, at rest at {idle}");
}
