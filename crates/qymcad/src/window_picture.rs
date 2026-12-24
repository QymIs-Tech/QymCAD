//! A PICTURE OF THE WHOLE WINDOW, drawn on the processor from what egui laid out for the frame: the meshes it
//! tessellated and the textures it uploaded (the font atlas, the icons, the 3D view's picture). It is how a check - and
//! the person building the program - looks at the window without a screen: the 3D view's picture alone shows nothing
//! of the bars, panels and boxes, and those are where a missing Apply button or a clipped caption lives.
//!
//! The meshes are drawn in order with the blend egui asks of every backend: premultiplied colour, the source over the
//! destination. A texture is sampled at the nearest texel; a mesh painted by a callback (a GPU view) is counted, not
//! drawn, so a picture that left one out says so.

use std::collections::HashMap;
use std::sync::Arc;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageData, ImageDelta, Primitive, TextureId, Vertex};
use egui::{Color32, ColorImage, Rect, TextureOptions};
use qymcad_value::{CellSide, grid_cell};

/// The images of the textures egui uploaded, kept across frames as a backend keeps them; an image is shared with the
/// toolkit until a patch changes it.
#[derive(Default)]
pub(crate) struct WindowTextures {
    images: HashMap<TextureId, Uploaded>,
}

/// A texture as egui uploaded it.
struct Uploaded {
    image: Arc<ColorImage>,
    options: TextureOptions,
}

impl WindowTextures {
    /// Takes the uploads and the frees of one frame.
    pub(crate) fn apply(&mut self, delta: &TexturesDelta) {
        self.take(delta);
        self.forget(delta);
    }

    /// Takes the uploads of one frame: a patch goes into the image it names at its place.
    pub(crate) fn take(&mut self, delta: &TexturesDelta) {
        for (id, change) in &delta.set {
            let ImageData::Color(image) = &change.image;
            match change.pos {
                None => {
                    self.images.insert(*id, Uploaded { image: Arc::clone(image), options: change.options });
                }
                Some(pos) => {
                    if let Some(target) = self.images.get_mut(id) {
                        patch(Arc::make_mut(&mut target.image), image, Place { x: pos[0], y: pos[1] });
                    }
                }
            }
        }
    }

    /// Lets go of what a frame frees, once it is drawn.
    pub(crate) fn forget(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.images.remove(id);
        }
    }

    /// Makes the uploads of `delta` every texture held, whole, for a backend that holds none.
    pub(crate) fn bring(&self, delta: &mut TexturesDelta) {
        let whole = |held: &Uploaded| ImageDelta::full(ImageData::Color(Arc::clone(&held.image)), held.options);
        delta.set = self.images.iter().map(|(id, held)| (*id, whole(held))).collect();
    }
}

/// A place in pixels of an image.
#[derive(Clone, Copy)]
struct Place {
    x: usize,
    y: usize,
}

/// Copies `from` into `into` with its top-left corner at `at`; what falls outside `into` is left out.
fn patch(into: &mut ColorImage, from: &ColorImage, at: Place) {
    let [width, height] = from.size;
    for row in 0..height {
        for column in 0..width {
            let x = at.x.saturating_add(column);
            let y = at.y.saturating_add(row);
            if x < into.size[0] && y < into.size[1] {
                into.pixels[y * into.size[0] + x] = from.pixels[row * width + column];
            }
        }
    }
}

/// What the picture is drawn of and at.
pub(crate) struct WindowFrame<'a> {
    /// The tessellated frame.
    pub primitives: &'a [ClippedPrimitive],
    /// The textures it samples.
    pub textures: &'a WindowTextures,
    /// Pixels across and down.
    pub size: [usize; 2],
    /// Pixels per point.
    pub pixels_per_point: f32,
}

/// The picture, and how many meshes painted by a callback it could not draw.
pub(crate) struct WindowPicture {
    /// The pixels.
    pub image: ColorImage,
    /// Meshes left out: a GPU view's callback has nothing to draw on the processor.
    pub callbacks_left_out: u32,
}

/// Draws the frame over a black ground (the window's own panels cover it).
pub(crate) fn draw(frame: &WindowFrame<'_>) -> WindowPicture {
    let mut image = ColorImage::filled(frame.size, Color32::BLACK);
    let mut callbacks_left_out = 0_u32;
    for primitive in frame.primitives {
        match &primitive.primitive {
            Primitive::Mesh(mesh) => {
                let texture = frame.textures.images.get(&mesh.texture_id).map(|held| held.image.as_ref());
                let clip = scaled(primitive.clip_rect, frame.pixels_per_point);
                for triangle in mesh.indices.as_chunks::<3>().0 {
                    let corners =
                        triangle.map(|index| usize::try_from(index).ok().and_then(|at| mesh.vertices.get(at)).copied());
                    let [Some(a), Some(b), Some(c)] = corners else { continue };
                    let paint = Paint { clip, texture, pixels_per_point: frame.pixels_per_point };
                    fill(&mut image, Triangle { a, b, c }, &paint);
                }
            }
            Primitive::Callback(_) => callbacks_left_out = callbacks_left_out.saturating_add(1),
        }
    }
    WindowPicture { image, callbacks_left_out }
}

/// Three corners of a mesh.
#[derive(Clone, Copy)]
struct Triangle {
    a: Vertex,
    b: Vertex,
    c: Vertex,
}

/// How a triangle is painted: its clip in pixels, its texture, the scale from points.
struct Paint<'a> {
    clip: Rect,
    texture: Option<&'a ColorImage>,
    pixels_per_point: f32,
}

fn scaled(rect: Rect, by: f32) -> Rect {
    Rect::from_min_max(rect.min * by, rect.max * by)
}

/// The whole pixel a coordinate falls in, or `None` past the range a picture can have.
fn cell(coordinate: f32) -> Option<i64> {
    grid_cell(f64::from(coordinate), CellSide::UNIT)
}

/// A pixel index as a float, for the centre of a pixel.
fn centre(index: i64) -> f32 {
    // A window is far below 2^24 pixels across, where f32 counts every whole number exactly.
    let small = i32::try_from(index).unwrap_or(i32::MAX);
    f32::from(i16::try_from(small).unwrap_or(i16::MAX)) + 0.5
}

/// Fills one triangle: every pixel whose centre lies inside it and inside the clip takes the interpolated colour
/// times the texture, blended over what is there.
fn fill(image: &mut ColorImage, triangle: Triangle, paint: &Paint<'_>) {
    let p = |v: Vertex| v.pos * paint.pixels_per_point;
    let (pa, pb, pc) = (p(triangle.a), p(triangle.b), p(triangle.c));
    let area = (pb - pa).x * (pc - pa).y - (pb - pa).y * (pc - pa).x;
    if area.abs() < f32::EPSILON {
        return;
    }
    let width = i64::try_from(image.size[0]).unwrap_or(0);
    let height = i64::try_from(image.size[1]).unwrap_or(0);
    let left = pa.x.min(pb.x).min(pc.x).max(paint.clip.min.x);
    let right = pa.x.max(pb.x).max(pc.x).min(paint.clip.max.x);
    let top = pa.y.min(pb.y).min(pc.y).max(paint.clip.min.y);
    let bottom = pa.y.max(pb.y).max(pc.y).min(paint.clip.max.y);
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (cell(left), cell(right), cell(top), cell(bottom)) else { return };
    for y in y0.max(0)..=y1.min(height - 1) {
        for x in x0.max(0)..=x1.min(width - 1) {
            let at = egui::pos2(centre(x), centre(y));
            if !paint.clip.contains(at) {
                continue;
            }
            let wa = ((pb - at).x * (pc - at).y - (pb - at).y * (pc - at).x) / area;
            let wb = ((pc - at).x * (pa - at).y - (pc - at).y * (pa - at).x) / area;
            let wc = 1.0 - wa - wb;
            if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                continue;
            }
            let weights = Weights { a: wa, b: wb, c: wc };
            let colour = shade(triangle, weights, paint.texture);
            let (Ok(column), Ok(row)) = (usize::try_from(x), usize::try_from(y)) else { continue };
            let index = row * image.size[0] + column;
            image.pixels[index] = over(Layers { top: colour, under: image.pixels[index] });
        }
    }
}

/// The weights of the three corners at a pixel.
#[derive(Clone, Copy)]
struct Weights {
    a: f32,
    b: f32,
    c: f32,
}

/// The colour at a pixel: the corners' colours and texture places mixed by `w`, times the texel there.
fn shade(t: Triangle, w: Weights, texture: Option<&ColorImage>) -> Color32 {
    let rgba = |c: Color32| c.to_array().map(f32::from);
    let [ca, cb, cc] = [rgba(t.a.color), rgba(t.b.color), rgba(t.c.color)];
    let colour = [0, 1, 2, 3].map(|i| ca[i] * w.a + cb[i] * w.b + cc[i] * w.c);
    let texel = texture.map_or([255.0; 4], |image| {
        let u = t.a.uv.x * w.a + t.b.uv.x * w.b + t.c.uv.x * w.c;
        let v = t.a.uv.y * w.a + t.b.uv.y * w.b + t.c.uv.y * w.c;
        let texel = sample(image, egui::pos2(u, v));
        [texel.r(), texel.g(), texel.b(), texel.a()].map(f32::from)
    });
    let channel = |i: usize| byte(colour[i] * texel[i] / 255.0);
    Color32::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3))
}

/// The texel nearest the texture place `uv` (0..1 across the image).
fn sample(image: &ColorImage, uv: egui::Pos2) -> Color32 {
    let [width, height] = image.size;
    let across = |n: usize| qymcad_math::single(qymcad_value::real(n));
    let column = cell(uv.x * across(width)).and_then(|c| usize::try_from(c).ok()).unwrap_or(0).min(width - 1);
    let row = cell(uv.y * across(height)).and_then(|r| usize::try_from(r).ok()).unwrap_or(0).min(height - 1);
    image.pixels[row * width + column]
}

/// A channel value 0..255 from a float, rounded and held in range.
fn byte(value: f32) -> u8 {
    cell(value.clamp(0.0, 255.0) + 0.5).and_then(|v| u8::try_from(v).ok()).unwrap_or(u8::MAX)
}

/// Two colours laid one over the other, both premultiplied.
#[derive(Clone, Copy)]
struct Layers {
    /// The colour laid on.
    top: Color32,
    /// The colour under it.
    under: Color32,
}

/// The top colour laid over the one under it.
fn over(layers: Layers) -> Color32 {
    let Layers { top, under } = layers;
    let keep = 255 - u16::from(top.a());
    let mix = |t: u8, u: u8| u8::try_from(u16::from(t) + (u16::from(u) * keep + 127) / 255).unwrap_or(u8::MAX);
    Color32::from_rgba_premultiplied(
        mix(top.r(), under.r()),
        mix(top.g(), under.g()),
        mix(top.b(), under.b()),
        mix(top.a(), under.a()),
    )
}
