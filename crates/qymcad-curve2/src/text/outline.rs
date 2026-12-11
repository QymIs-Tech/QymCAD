//! The outline of a text as the loops a sketch writes a label by: each piece of a glyph laid exactly - a line as a
//! line, a quadratic Bezier raised to the cubic it is and a cubic Bezier as itself, each one span of a cubic B-spline -
//! and the loops of each glyph filled as the font fills them, by the non-zero rule: loops that overlap (a variable font
//! keeps the bars of a "+" and the strokes of a "1" apart, one over the other) are joined into one, and a counter
//! (the hole of an "O") is cut out where no other stroke covers it. The loops written never cross, so the sketch nests
//! them by where they stand and the kernel builds each face sound.
//!
//! The loops are laid at an em of 100 ([`WORK_EM`]), where the welds of the plane booleans are far under the smallest
//! stroke and a round piece is not laid as thousands of spans, joined only where they lie over one another, and only
//! then scaled to the height of the text.

use qymcad_math::Point2;
use qymcad_value::{CellSide, grid_cell};
use ttf_parser::{Face, OutlineBuilder};

use super::{LabelLoop, TextSpec};
use crate::boolean2::{Op, Operands, apply};
use crate::{BSpline, Closure, Contour, CubicBezier, Curve, Map2, QuadraticBezier, Segment2, TaggedEdge, Winding};

/// The height of an em a glyph is laid and combined at: 100, where the welds of the plane booleans are a
/// hundred-thousandth of the em - far under the smallest stroke - and a round piece is laid as a hundred straight
/// spans, not the thousands it is laid as at the 1000 to 2048 units of an em of the font.
const WORK_EM: f64 = 100.0;

/// How far the pen moves for a space where the face has no space glyph, as a share of the em, cut to whole font units.
const SPACE_SHARE: f64 = 0.3;

/// A point of a glyph as the font gives it, in font units.
#[derive(Clone, Copy)]
struct FontDot {
    x: f32,
    y: f32,
}

/// The loops of one glyph as they are read, the pen added, at the em of [`WORK_EM`]. The points of a font are whole
/// units or halves of them, each scaled by one factor, so two points are the same point exactly when their numbers are.
struct Loops {
    pen: f64,
    unit: f64,
    done: Vec<Vec<Curve>>,
    open: Vec<Curve>,
    start: Point2,
    last: Point2,
}

impl Loops {
    /// A glyph read with the pen at `pen` font units, each unit laid as `unit` of the em of [`WORK_EM`].
    fn at(pen: f64, unit: f64) -> Loops {
        Loops { pen, unit, done: Vec::new(), open: Vec::new(), start: Point2::ORIGIN, last: Point2::ORIGIN }
    }

    /// The point `dot` of the font, the pen added, in the em of [`WORK_EM`].
    fn dot(&self, dot: FontDot) -> Point2 {
        Point2 { x: (self.pen + f64::from(dot.x)) * self.unit, y: f64::from(dot.y) * self.unit }
    }

    /// A line from the last point to `to`; none of no length.
    fn line(&mut self, to: Point2) {
        if to != self.last {
            self.open.push(Curve::Line(Segment2 { from: self.last, to }));
        }
        self.last = to;
    }

    /// The loop being read closed off: back to its start by a line where it does not come back by itself (a glyf
    /// outline closes by coming back, a CFF one does not). A loop of fewer than two pieces is no loop.
    fn flush(&mut self) {
        let start = self.start;
        self.line(start);
        let curves = core::mem::take(&mut self.open);
        if curves.len() >= 2 {
            self.done.push(curves);
        }
    }

    /// The cubic Bezier `piece` from the last point, one span of a B-spline; a piece whose poles are one point is left
    /// out.
    fn cubic(&mut self, piece: CubicBezier) {
        let poles = [piece.start_pull, piece.end_pull, piece.end];
        if poles.iter().any(|pole| *pole != piece.start) {
            self.open.push(Curve::Spline(BSpline::bezier(piece)));
        }
        self.last = piece.end;
    }
}

impl OutlineBuilder for Loops {
    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.start = self.dot(FontDot { x, y });
        self.last = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.dot(FontDot { x, y });
        self.line(to);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let pull = self.dot(FontDot { x: x1, y: y1 });
        let end = self.dot(FontDot { x, y });
        self.cubic(CubicBezier::raised(QuadraticBezier { start: self.last, pull, end }));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let piece = CubicBezier {
            start: self.last,
            start_pull: self.dot(FontDot { x: x1, y: y1 }),
            end_pull: self.dot(FontDot { x: x2, y: y2 }),
            end: self.dot(FontDot { x, y }),
        };
        self.cubic(piece);
    }

    fn close(&mut self) {
        self.flush();
    }
}

/// A counter of a glyph and the stroke that holds the whole of it.
struct Held<'a> {
    counter: &'a Contour<()>,
    holder: usize,
}

/// THE LOOPS OF ONE GLYPH FILLED AS THE FONT FILLS THEM (the non-zero rule): the strokes - the loops that run the way
/// the largest one runs - joined where they lie over one another; each counter - a loop running the other way - cut
/// out of the smallest stroke that holds the whole of it, less what the other strokes cover of it; a counter no stroke
/// holds whole is filled itself, as the rule fills a loop wound alone. The joined strokes' own holes stay holes. The
/// loops come back outer counter-clockwise and holes clockwise, never crossing.
///
/// Only what lies over something else is combined: a stroke whose box meets no other stroke's box is taken as it is,
/// and a counter whose box meets no stroke but its holder stays its hole as it is. A font whose outlines do not overlap
/// combines nothing: a phrase of thirty letters is traced in 9.6 ms so, and in 1.9 s with every glyph combined whole,
/// every counter of "o", "e", "a" laid as thousands of straight spans.
#[must_use]
pub fn nonzero_filled(loops: &[Contour<()>]) -> Vec<Contour<()>> {
    let outer_turn = loops.iter().map(Contour::signed_area).max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0);
    let mut strokes: Vec<Contour<()>> =
        loops.iter().filter(|one| one.signed_area() * outer_turn > 0.0).cloned().collect();
    let mut held: Vec<Held<'_>> = Vec::new();
    for counter in loops.iter().filter(|one| one.signed_area() * outer_turn < 0.0) {
        let holder = strokes
            .iter()
            .enumerate()
            .filter(|(_, stroke)| stroke.bounds().meets(counter.bounds()) && stroke.holds_whole(counter))
            .min_by(|a, b| a.1.signed_area().abs().total_cmp(&b.1.signed_area().abs()))
            .map(|(at, _)| at);
        match holder {
            Some(holder) => held.push(Held { counter, holder }),
            None => strokes.push(counter.canonical(Winding::of_signed(outer_turn))),
        }
    }
    let over = |at: usize| {
        strokes.iter().enumerate().any(|(other, stroke)| other != at && stroke.bounds().meets(strokes[at].bounds()))
    };
    let lying_over: Vec<Contour<()>> =
        strokes.iter().enumerate().filter(|(at, _)| over(*at)).map(|(_, stroke)| stroke.clone()).collect();
    let mut out: Vec<Contour<()>> = strokes
        .iter()
        .enumerate()
        .filter(|(at, _)| !over(*at))
        .map(|(_, stroke)| stroke.canonical(Winding::CounterClockwise))
        .collect();
    if !lying_over.is_empty() {
        out.extend(apply(Operands { first: &lying_over, second: &[] }, Op::Union));
    }
    for Held { counter, holder } in held {
        // every other stroke over the counter covers what it lies over of it
        let others: Vec<Contour<()>> = strokes
            .iter()
            .enumerate()
            .filter(|(at, stroke)| *at != holder && stroke.bounds().meets(counter.bounds()))
            .map(|(_, stroke)| stroke.clone())
            .collect();
        if others.is_empty() {
            out.push(counter.canonical(Winding::Clockwise));
            continue;
        }
        let open = apply(Operands { first: core::slice::from_ref(counter), second: &others }, Op::Subtract);
        out.extend(
            open.into_iter().filter(|piece| piece.signed_area() > 0.0).map(|piece| piece.canonical(Winding::Clockwise)),
        );
    }
    out
}

/// The loops of the text of `spec`: every glyph's loops filled as the font fills them ([`nonzero_filled`]), the pen
/// moving on by the advance of each glyph, scaled to the height asked and moved to the origin. A space moves the pen by the
/// advance of the space glyph, or three tenths of the em cut to whole font units; a character the face has no glyph
/// for is passed over, the pen staying. Bytes that are not a font, or a face not in the file, write nothing.
pub(super) fn traced(spec: &TextSpec<'_>) -> Vec<LabelLoop> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::TextTraced, 1);
    let Ok(face) = Face::parse(spec.font, spec.face) else { return Vec::new() };
    let em = f64::from(face.units_per_em());
    if em <= 0.0 {
        return Vec::new();
    }
    let map = Map2::shift(spec.origin.to_vec());
    let unit = WORK_EM / em;
    let scale = spec.height.mm / WORK_EM;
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
        let mut loops = Loops::at(pen, unit);
        if face.outline_glyph(glyph, &mut loops).is_some() {
            loops.flush();
            let contours: Vec<Contour<()>> = loops
                .done
                .into_iter()
                .filter_map(|curves| {
                    Contour::new(curves.into_iter().map(|curve| TaggedEdge { curve, tag: () }).collect()).ok()
                })
                .filter(|contour| contour.closure() == Closure::Closed && contour.signed_area() != 0.0)
                .collect();
            for contour in nonzero_filled(&contours) {
                let curves: Vec<Curve> = contour
                    .edges()
                    .iter()
                    .filter_map(|edge| edge.curve.scaled(Point2::ORIGIN, scale))
                    .map(|curve| curve.mapped(map))
                    .collect();
                out.push(LabelLoop { character: place, curves });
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
