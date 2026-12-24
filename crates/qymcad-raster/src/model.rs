//! THE MARKS OF A KEPT LIST IN THE MODEL, for a card that projects them itself. The one job owned here: the marks a
//! card holds ([`Overlay::held_by_card`]) as straight pieces and rings of the world with the colour, the width and the
//! dash the one layout of the overlays ([`crate::lay_overlays`]) gives them, so the card draws from one buffer at any
//! camera what the layout would lay for each.

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Length, Point3, Rgb};
use qymcad_scene::Scene;
use qymcad_scheme::Palette;
use qymcad_view::ScreenVec;

use crate::laid::Carrier;
use crate::light::{LineInk, line_ink, role_colour};
use crate::{Anchor, Dash, GlyphPiece, GlyphShape, OverDepth, Overlay, Space, Stroke};

/// What the marks of a kept list are laid in the model from.
#[derive(Clone, Copy)]
pub struct ModelAsk<'a> {
    /// The list.
    pub marks: &'a [Overlay],
    /// The scene: where an item and a sketch stand.
    pub scene: &'a Scene,
    /// The colours of the meanings.
    pub palette: &'a Palette,
    /// The sag exact curves are laid with ([`qymcad_math::tol::sag_on_screen`]).
    pub sag: Length,
    /// The marks of which depth: those over everything, or the lines a body may hide.
    pub over: OverDepth,
}

/// An end of a piece: a point of the world, and how far from where it lands on the screen the end is, logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelEnd {
    /// The point of the world.
    pub at: Point3,
    /// How far from it on the screen.
    pub shift: ScreenVec,
}

/// A straight piece with round ends; one whose ends are one is a disc of its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelPiece {
    /// Where it starts.
    pub from: ModelEnd,
    /// Where it ends.
    pub to: ModelEnd,
    /// Its colour.
    pub colour: Rgb,
    /// How much of a pixel it covers, 0..1 ([`crate::MarkLine::cover`]).
    pub cover: f32,
    /// Its width, logical points.
    pub width: f64,
    /// How it is drawn.
    pub look: PieceLook,
}

/// How a piece is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceLook {
    /// Solid.
    Solid,
    /// Dashes and gaps, the first dash at the start of the polyline of the piece.
    Dashed {
        /// The length of a dash and of a gap, logical points.
        length: f64,
        /// How far along the polyline the piece starts, millimetres.
        along: f64,
    },
    /// A ring about the point, its line of the width of the piece.
    Ring {
        /// The radius, logical points.
        radius: f64,
    },
}

/// THE PIECES OF THE MARKS A CARD HOLDS, each handed to `out` in the order of the list: the path over a relief is 2.5
/// million of them, written as they come. An item or a sketch the scene does not show lays none, as it lays none on the
/// screen.
pub fn model_pieces(ask: &ModelAsk<'_>, out: &mut dyn FnMut(ModelPiece)) {
    let mut laid = 0;
    let mut put = |piece: ModelPiece| {
        laid += 1;
        out(piece);
    };
    for mark in ask.marks.iter().filter(|mark| mark.held_by_card() == Some(ask.over)) {
        match mark {
            Overlay::Lines { space, role, stroke, .. } | Overlay::Curves { space, role, stroke, .. } => {
                line(ask, mark, LineIn { space: *space, ink: line_ink(*role, ask.palette), stroke: *stroke }, &mut put);
            }
            Overlay::Glyph { at: Anchor::World { at, shift }, glyph, role } => {
                let anchor = ModelEnd { at: *at, shift: *shift };
                glyph_pieces(glyph, anchor, role_colour(*role, ask.palette), &mut put);
            }
            Overlay::Glyph { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => {}
        }
    }
    did(WorkKind::MarkLaid, laid);
}

/// The frame a line is given in and how it is drawn.
#[derive(Clone, Copy)]
struct LineIn {
    space: Space,
    ink: LineInk,
    stroke: Stroke,
}

/// The pieces of a line of the model.
fn line(ask: &ModelAsk<'_>, mark: &Overlay, look: LineIn, out: &mut dyn FnMut(ModelPiece)) {
    let (Some(points), Some(carrier)) = (mark.line_points(ask.sag), Carrier::of(ask.scene, look.space)) else {
        return;
    };
    let end = |at: Point3| ModelEnd { at, shift: ScreenVec::ZERO };
    let mut along = 0.0_f64;
    let mut last: Option<Point3> = None;
    for at in points.iter().map(|p| carrier.point(*p)) {
        if let Some(from) = last {
            let drawn = match look.stroke.dash {
                Dash::Solid => PieceLook::Solid,
                Dash::Dashed { length } => PieceLook::Dashed { length, along },
            };
            let LineInk { colour, cover } = look.ink;
            let piece =
                ModelPiece { from: end(from), to: end(at), colour, cover, width: look.stroke.width, look: drawn };
            out(piece);
            along += from.distance(at);
        }
        last = Some(at);
    }
}

/// The pieces of a glyph about `anchor`.
fn glyph_pieces(glyph: &GlyphShape, anchor: ModelEnd, colour: Rgb, out: &mut dyn FnMut(ModelPiece)) {
    let off = |v: ScreenVec| ModelEnd {
        at: anchor.at,
        shift: ScreenVec { x: anchor.shift.x + v.x, y: anchor.shift.y + v.y },
    };
    for piece in &glyph.pieces {
        match piece {
            GlyphPiece::Line { points, width } => {
                let runs = points.iter().zip(points.iter().skip(1));
                runs.map(|(from, to)| ModelPiece {
                    from: off(*from),
                    to: off(*to),
                    colour,
                    cover: 1.0,
                    width: *width,
                    look: PieceLook::Solid,
                })
                .for_each(&mut *out);
            }
            GlyphPiece::Ring { centre, radius, width } => {
                let at = off(*centre);
                let look = PieceLook::Ring { radius: *radius };
                out(ModelPiece { from: at, to: at, colour, cover: 1.0, width: *width, look });
            }
            GlyphPiece::Disc { centre, radius } => {
                let at = off(*centre);
                out(ModelPiece { from: at, to: at, colour, cover: 1.0, width: 2.0 * radius, look: PieceLook::Solid });
            }
            GlyphPiece::Fill { .. } => {}
        }
    }
}
