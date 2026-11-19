//! The outline of a text as the points a sketch writes a label by: each piece of a glyph laid as straight pieces in
//! the single precision of the font, a quadratic Bezier as 8 and a cubic as 10, the loops of every glyph one after
//! another. A label of a sketch is a loop of lines through these points, so the person picks and moves them.

use qymcad_math::Point2;
use qymcad_value::{CellSide, grid_cell};
use ttf_parser::{Face, OutlineBuilder};

use super::TextSpec;

/// How many straight pieces a quadratic Bezier of a glyph is laid as.
const QUADRATIC_PIECES: u8 = 8;

/// How many straight pieces a cubic Bezier of a glyph is laid as.
const CUBIC_PIECES: u8 = 10;

/// How far the pen moves for a space where the face has no space glyph, as a share of the em, cut to whole font units.
const SPACE_SHARE: f64 = 0.3;

/// A point in font units, in the single precision the font gives.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct FontDot {
    x: f32,
    y: f32,
}

/// The loops of one glyph as they are read.
#[derive(Default)]
struct Loops {
    done: Vec<Vec<FontDot>>,
    open: Vec<FontDot>,
    last: FontDot,
}

impl Loops {
    /// The loop being read closed off: a point repeated at once is one, and a point repeated at the seam goes. A glyf
    /// outline (TTF) closes by coming back to its start, a CFF one (OTF) does not; the point at the seam was a segment
    /// of no length, on which the kernel builds no wire. Reported behaviour: only the built-in font extruded, four
    /// fonts chosen by hand did not - each TTF loop carried exactly one such pair. A loop of fewer than three points
    /// is no loop.
    fn flush(&mut self) {
        let mut dots = core::mem::take(&mut self.open);
        dots.dedup();
        while dots.len() >= 2 && dots.first() == dots.last() {
            dots.pop();
        }
        if dots.len() >= 3 {
            self.done.push(dots);
        }
    }

    /// The points of a Bezier piece from the last point, `pieces` of them, each at `at` of its share.
    fn laid(&mut self, pieces: u8, at: &dyn Fn(f32) -> FontDot) {
        for k in 1..=pieces {
            self.open.push(at(f32::from(k) / f32::from(pieces)));
        }
    }
}

impl OutlineBuilder for Loops {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.open.push(FontDot { x, y });
        self.last = FontDot { x, y };
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.open.push(FontDot { x, y });
        self.last = FontDot { x, y };
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p = self.last;
        self.laid(QUADRATIC_PIECES, &|t| {
            let mt = 1.0 - t;
            FontDot {
                x: mt * mt * p.x + 2.0 * mt * t * x1 + t * t * x,
                y: mt * mt * p.y + 2.0 * mt * t * y1 + t * t * y,
            }
        });
        self.last = FontDot { x, y };
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p = self.last;
        self.laid(CUBIC_PIECES, &|t| {
            let mt = 1.0 - t;
            FontDot {
                x: mt * mt * mt * p.x + 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t * x,
                y: mt * mt * mt * p.y + 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t * y,
            }
        });
        self.last = FontDot { x, y };
    }

    fn close(&mut self) {
        self.flush();
    }
}

/// One loop of a glyph as the points a sketch writes a label by.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelPoints {
    /// The place of its character in the text, counted in characters.
    pub character: usize,
    /// The points of the loop, in order, the last not repeating the first.
    pub points: Vec<Point2>,
}

/// The loops of the text of `spec` as the points a sketch writes a label by: every glyph's loops (an outer loop and the
/// inner loops of letters such as O and A), the pen moving on by the advance of each glyph. A space moves it by the
/// advance of the space glyph, or three tenths of the em cut to whole font units; a character the face has no glyph
/// for is passed over, the pen staying. Bytes that are not a font, or a face not in the file, write nothing.
#[must_use]
pub fn flattened(spec: &TextSpec<'_>) -> Vec<LabelPoints> {
    let Ok(face) = Face::parse(spec.font, spec.face) else { return Vec::new() };
    let em = f64::from(face.units_per_em());
    if em <= 0.0 {
        return Vec::new();
    }
    let scale = spec.height.mm / em;
    let mut out = Vec::new();
    let mut pen = 0.0_f64;
    for (place, character) in spec.text.chars().enumerate() {
        if character == ' ' {
            pen += face
                .glyph_index(' ')
                .and_then(|g| face.glyph_hor_advance(g))
                .map_or_else(|| whole_units(em * SPACE_SHARE), f64::from);
            continue;
        }
        let Some(glyph) = face.glyph_index(character) else { continue };
        let mut loops = Loops::default();
        if face.outline_glyph(glyph, &mut loops).is_some() {
            loops.flush();
            for dots in &loops.done {
                let points: Vec<Point2> = dots
                    .iter()
                    .map(|d| Point2 {
                        x: spec.origin.x + (pen + f64::from(d.x)) * scale,
                        y: spec.origin.y + f64::from(d.y) * scale,
                    })
                    .collect();
                out.push(LabelPoints { character: place, points });
            }
        }
        pen += face.glyph_hor_advance(glyph).map_or(0.0, f64::from);
    }
    out
}

/// A number of font units cut to the whole units below it, as an advance is stored.
fn whole_units(units: f64) -> f64 {
    let Some(whole) = grid_cell(units, CellSide::UNIT) else { return 0.0 };
    i32::try_from(whole).map_or(0.0, f64::from)
}
