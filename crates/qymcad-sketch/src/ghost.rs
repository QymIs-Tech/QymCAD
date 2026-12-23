//! What the tools of a sketch draw over the view while the pointer moves: the shape a click would lay, the copy an
//! offset would make, the corners a fillet would cut, the piece a trim would take away, the trail of a fence, the
//! geometry an insert, a move or a copy would lay, the places a break cuts at and the ends an extension pulls. The one
//! job owned here: a line of the sheet becomes an overlay laid on the sheet of the sketch ([`Space::Sketch`]), in the
//! meaning and the stroke its kind of ghost is drawn with, and a mark of the sheet a glyph standing there
//! ([`Anchor::Sketch`]), in one place for every tool of the workbench; the geometry of the line or the mark is the
//! operations' ([`qymcad_ops::shape_lines`], [`qymcad_ops::corner_lines`], [`qymcad_ops::offset_lines`],
//! [`qymcad_ops::trim_lines`], [`qymcad_ops::break_marks`], [`qymcad_ops::extend_marks`]) or the curve's own
//! ([`SheetLine::of_curve`]).

use std::sync::Arc;

use qymcad_curve2::Map2;
use qymcad_curve2::text::TextPlace;
use qymcad_doc::{EntityRec, EntityUse, Id, SketchRec, TextRec};
use qymcad_math::{Point2, Point3, Vec2};
use qymcad_ops::{MarkKind, SheetLine, SheetMark};
use qymcad_raster::{
    Anchor, CrossLook, Dash, GlyphPiece, GlyphShape, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke,
};
use qymcad_view::ScreenVec;

/// The width of the line of a shape following the pointer, logical points: 1.3, the stroke the shape being drawn was
/// drawn with, thinner than the 2 of a line of the sketch so the ghost reads as not laid yet.
const SHAPE_WIDTH: f64 = 1.3;

/// The width of the line a move or a copy is carried along, from its base point to the pointer, logical points: 0.8, the
/// thin line the released move and copy drew under what they carried.
const CARRY_WIDTH: f64 = 0.8;

/// The width of the line of a corner or a copy a value would cut or make, logical points: 2, the stroke the corners of
/// a fillet were drawn with, so they stand out from the sides they cut.
const CUT_WIDTH: f64 = 2.0;

/// The width of the line of the piece a trim would take away, logical points: 3, the stroke the piece was drawn with,
/// over the 2 of the curve it is part of.
const REMOVED_WIDTH: f64 = 3.0;

/// The dot of a place a break cuts at, logical points: a disc of 4 in a ring of 7 drawn 1.5 wide, the green mark the
/// break was drawn with.
const CUT_DOT: f64 = 4.0;
/// The ring about the dot of a break, logical points.
const CUT_RING: f64 = 7.0;
/// The width of the ring about the dot of a break, logical points.
const CUT_RING_WIDTH: f64 = 1.5;
/// The ring about an end an extension pulls, logical points: 6, drawn 2 wide.
const PULLED_RING: f64 = 6.0;
/// The ring where an end an extension pulls lands, logical points: 4, drawn 2 wide, smaller than the ring of the end
/// it leaves so the two read apart.
const LANDS_RING: f64 = 4.0;
/// The width of the rings of an extension, logical points.
const EXTEND_RING_WIDTH: f64 = 2.0;

/// The ring at each end a corner is cut at, logical points: 3, drawn 1.4 wide in the colour of the corner, the two
/// small marks the released preview showed so it is seen that the sides themselves move.
const CORNER_END_RING: f64 = 3.0;
/// The width of the ring at an end a corner is cut at, logical points.
const CORNER_END_WIDTH: f64 = 1.4;

/// The stroke of the curves a copy holds while it waits for its base point, logical points: drawn over the curves
/// where they stand, thicker than them (2.2 over 1.3), so the copy is told from the drawing.
const CLIP_HELD_WIDTH: f64 = 2.2;
/// The stroke of the curves an insert, a move or a copy lays following the pointer, logical points.
const LAID_WIDTH: f64 = 1.4;
/// The cross at the pointer while a copy waits for its base point, logical points: arms of 9 at 1.6, a ring of 4 at 1.2.
const BASE_CROSS: CrossLook = CrossLook { arm: 9.0, arm_width: 1.6, ring: 4.0, ring_width: 1.2 };

/// A dot a ghost marks a point with: its meaning and its radius, logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dot {
    /// What it means.
    role: OverlayRole,
    /// Its radius.
    radius: f64,
}

/// The radius of the ring about a point standing alone a move or a copy carries, logical points.
const CARRIED_RING: f64 = 3.5;
/// The radius of the dot at the centre of a turn, logical points, and of the ring about it.
const TURN_DOT: f64 = 4.0;
/// See [`TURN_DOT`].
const TURN_RING: f64 = 9.0;
/// The radius of the dot at the base point of an insert, a move or a copy, logical points.
const BASE_DOT: f64 = 3.0;

/// The colour what follows the pointer is drawn in: of the clipboard for a copy and an insert, of the highlight for a
/// move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shade {
    /// A copy, or an insert of what was copied.
    Copied,
    /// A move.
    Moved,
}

impl Shade {
    /// The meaning it is drawn in.
    fn role(self) -> OverlayRole {
        match self {
            Shade::Copied => OverlayRole::Clip,
            Shade::Moved => OverlayRole::Highlight,
        }
    }

    /// The dot at the base point, in this shade.
    pub(crate) fn base(self) -> Dot {
        Dot { role: self.role(), radius: BASE_DOT }
    }
}

/// The width of the line of a measure, logical points: 1.5, as the released measure drew it.
const MEASURE_WIDTH: f64 = 1.5;
/// The radius of the dot at each end of a measure, logical points: 3.5, as the released measure drew them.
const MEASURE_DOT: f64 = 3.5;

impl Dot {
    /// The dot at a point clicked for a shape laid at its finish (a node of a spline being drawn), drawn as a free
    /// point of the sketch is.
    pub(crate) fn laid() -> Dot {
        Dot { role: OverlayRole::SketchPointFree, radius: BASE_DOT }
    }

    /// The dot at an end of a measure, in the colour of a measure.
    pub(crate) fn measured() -> Dot {
        Dot { role: OverlayRole::Measure, radius: MEASURE_DOT }
    }
}

/// The length of a dash of a curve an extension would leave, logical points: 6, the dash the released extension was
/// drawn with (6 on, 4 off).
const STRETCH_DASH: f64 = 6.0;

/// What a ghost is: the meaning it is drawn in and its stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ghost {
    /// A shape a click would lay: in the colour of what it will be, dashed for construction geometry.
    Shape(EntityUse),
    /// A corner or a copy the pointer names and no click has fixed yet (amber in the factory schemes).
    UnderPointer,
    /// A corner of the set or a copy whose side a click fixed (violet in the factory schemes).
    Fixed,
    /// The trail of a fence dragged across the sheet: what it crosses is cut.
    Fence,
    /// The piece of a curve a click would take away.
    Removed,
    /// A curve as an extension would leave it, dashed in the colour of what is added over the curve it lengthens.
    Stretched,
    /// The line a move or a copy is carried along, thin, in its shade.
    Carried(Shade),
    /// The curves a copy to the clipboard holds while it waits for its base point, in the colour of the clipboard.
    ClipHeld,
    /// The curves an insert, a move or a copy lays where the pointer stands, in its shade.
    Laid(Shade),
    /// The line of a measure between its two ends, dashed in the colour of a measure, 1.5 wide as the released
    /// measure drew it.
    Measured,
}

impl Ghost {
    /// The meaning and the stroke of the ghost.
    fn look(self) -> Look {
        let solid = |width| Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop };
        match self {
            Ghost::Shape(EntityUse::Geometry) => Look { role: OverlayRole::SketchLine, stroke: solid(SHAPE_WIDTH) },
            Ghost::Shape(EntityUse::Construction) => Look {
                role: OverlayRole::SketchConstruction,
                stroke: Stroke {
                    width: SHAPE_WIDTH,
                    dash: Dash::Dashed { length: qymcad_raster::CONSTRUCTION_DASH },
                    depth: OverDepth::OnTop,
                },
            },
            Ghost::UnderPointer => Look { role: OverlayRole::CornerUnderPointer, stroke: solid(CUT_WIDTH) },
            Ghost::Fixed => Look { role: OverlayRole::CornerInSet, stroke: solid(CUT_WIDTH) },
            Ghost::Fence => Look { role: OverlayRole::CutLine, stroke: solid(SHAPE_WIDTH) },
            Ghost::Removed => Look { role: OverlayRole::Remove, stroke: solid(REMOVED_WIDTH) },
            Ghost::Carried(shade) => Look { role: shade.role(), stroke: solid(CARRY_WIDTH) },
            Ghost::ClipHeld => Look { role: OverlayRole::Clip, stroke: solid(CLIP_HELD_WIDTH) },
            Ghost::Laid(shade) => Look { role: shade.role(), stroke: solid(LAID_WIDTH) },
            Ghost::Measured => Look {
                role: OverlayRole::Measure,
                stroke: Stroke {
                    width: MEASURE_WIDTH,
                    dash: Dash::Dashed { length: qymcad_raster::CONSTRUCTION_DASH },
                    depth: OverDepth::OnTop,
                },
            },
            Ghost::Stretched => Look {
                role: OverlayRole::Add,
                stroke: Stroke {
                    width: EXTEND_RING_WIDTH,
                    dash: Dash::Dashed { length: STRETCH_DASH },
                    depth: OverDepth::OnTop,
                },
            },
        }
    }
}

/// The meaning and the stroke of a ghost.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    role: OverlayRole,
    stroke: Stroke,
}

/// The lines laid on the sheet of `sketch`, drawn as `ghost`; a line of fewer than two points draws nothing.
pub(crate) fn lines(sketch: Id<SketchRec>, lines: &[SheetLine], ghost: Ghost) -> OverlayList {
    let look = ghost.look();
    let mut list = OverlayList::new();
    let Look { role, stroke } = look;
    for line in lines.iter().filter(|line| line.is_drawn()) {
        list = list.with(match line {
            SheetLine::Through(points) => Overlay::Lines {
                space: Space::Sketch(sketch),
                points: points.iter().map(|p| on_sheet(*p)).collect(),
                role,
                stroke,
            },
            SheetLine::Along(curves) => Overlay::Curves { sketch, curves: Arc::from(curves.as_slice()), role, stroke },
        });
    }
    list
}

/// The words of a note at `at` of the sheet of `sketch`, drawn as `ghost` draws its lines: what a click would lay a
/// note with, following the pointer, the person's words as typed ([`Overlay::words`]).
pub(crate) fn words(sketch: Id<SketchRec>, at: Point2, text: &str, ghost: Ghost) -> Overlay {
    Overlay::words(Anchor::Sketch { sketch, at, shift: ScreenVec::ZERO }, text, ghost.look().role)
}

/// The curves `curves` of the sketch `from` shifted `by`, laid on the sheet of `on`, drawn as `ghost`: what a move, a
/// copy or an insert would lay where the pointer stands, or what a copy holds where it stands.
pub(crate) fn shifted<'c>(
    on: Id<SketchRec>,
    from: &SketchRec,
    curves: impl IntoIterator<Item = &'c EntityRec>,
    by: Vec2,
    ghost: Ghost,
) -> OverlayList {
    let shift = Map2::shift(by);
    let mut list = OverlayList::new();
    for entity in curves {
        if let Some(curve) = from.curve(entity) {
            let line = SheetLine::of_curve(curve.mapped(shift));
            list.items.extend(lines(on, &[line], ghost).items);
        }
    }
    list
}

/// THE CROSS OF A BASE POINT TO BE CLICKED at `at` of the sheet of `sketch`, while a copy to the clipboard waits for it:
/// two arms and a ring about their crossing, in the colour of the clipboard.
pub(crate) fn base_cross(sketch: Id<SketchRec>, at: Point2) -> Overlay {
    Overlay::Glyph {
        at: Anchor::Sketch { sketch, at, shift: ScreenVec::ZERO },
        glyph: Arc::new(GlyphShape::cross(BASE_CROSS)),
        role: OverlayRole::Clip,
    }
}

/// The corners laid on the sheet of `sketch` as a cut would leave them, drawn as `ghost`: the arc or the straight cut
/// of each, and a small ring at each of its two ends, where the sides will be cut.
pub(crate) fn corners(sketch: Id<SketchRec>, cuts: &[SheetLine], ghost: Ghost) -> OverlayList {
    let mut list = lines(sketch, cuts, ghost);
    let role = ghost.look().role;
    let ring = GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: CORNER_END_RING, width: CORNER_END_WIDTH };
    let glyph = Arc::new(GlyphShape { pieces: vec![ring] });
    for ends in cuts.iter().filter(|cut| cut.is_drawn()).filter_map(SheetLine::ends) {
        for at in [ends.start, ends.end] {
            let at = Anchor::Sketch { sketch, at, shift: ScreenVec::ZERO };
            list = list.with(Overlay::Glyph { at, glyph: Arc::clone(&glyph), role });
        }
    }
    list
}

/// The marks laid on the sheet of `sketch`, each a glyph at its place in the colour of what is added: a dot in a ring
/// where a break cuts, a ring about an end an extension pulls, a smaller ring where it lands.
pub(crate) fn marks(sketch: Id<SketchRec>, marks: &[SheetMark]) -> OverlayList {
    let mut list = OverlayList::new();
    for mark in marks {
        let ring = |radius, width| GlyphPiece::Ring { centre: ScreenVec::ZERO, radius, width };
        let pieces = match mark.kind {
            MarkKind::Cut => {
                vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: CUT_DOT }, ring(CUT_RING, CUT_RING_WIDTH)]
            }
            MarkKind::Pulled => vec![ring(PULLED_RING, EXTEND_RING_WIDTH)],
            MarkKind::Lands => vec![ring(LANDS_RING, EXTEND_RING_WIDTH)],
        };
        list = list.with(Overlay::Glyph {
            at: Anchor::Sketch { sketch, at: mark.at, shift: ScreenVec::ZERO },
            glyph: Arc::new(GlyphShape { pieces }),
            role: OverlayRole::Add,
        });
    }
    list
}

/// The points at `at` of the sheet of `sketch`, each a dot as `dot` draws it: what a move or a copy lays the points it
/// carries at where the pointer stands, beside the curves it carries ([`shifted`]), or the base point of an insert.
pub(crate) fn points(sketch: Id<SketchRec>, at: &[Point2], dot: Dot) -> OverlayList {
    let mut list = OverlayList::new();
    for place in at {
        let disc = GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: dot.radius };
        list = list.with(Overlay::Glyph {
            at: Anchor::Sketch { sketch, at: *place, shift: ScreenVec::ZERO },
            glyph: Arc::new(GlyphShape { pieces: vec![disc] }),
            role: dot.role,
        });
    }
    list
}

/// Where a move or a copy carries from and to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Carried {
    /// The base point.
    pub(crate) base: Point2,
    /// Where the pointer stands.
    pub(crate) to: Point2,
}

/// THE CARRY OF A MOVE OR A COPY: a dot at its base point and a thin line from it to where the pointer stands, in its
/// shade, as the released move and copy drew them. Reported behaviour: the move and the copy did not show what they
/// carried from where.
pub(crate) fn carry(sketch: Id<SketchRec>, carried: Carried, shade: Shade) -> OverlayList {
    let Carried { base, to } = carried;
    let mut list = lines(sketch, &[SheetLine::Through(vec![base, to])], Ghost::Carried(shade));
    list.items.extend(points(sketch, &[base], shade.base()).items);
    list
}

/// THE OUTLINES OF A TEXT written at `place` shifted `by`, laid on the sheet of `sketch`, drawn as `ghost`: as a move or
/// a copy carries the text with its curves ([`qymcad_ops::text_lines`]).
pub(crate) fn text(sketch: Id<SketchRec>, text: &TextRec, place: TextPlace, by: Vec2, ghost: Ghost) -> OverlayList {
    lines(sketch, &qymcad_ops::text_lines(&text.outlines, TextPlace { at: place.at + by, ..place }), ghost)
}

/// THE CENTRE OF A TURN at `at` of the sheet of `sketch`: a dot of 4 with a ring of 9 at 0.8 about it, in the colour of
/// an axis of a preview, as the released turn marked its centre.
pub(crate) fn turn_centre(sketch: Id<SketchRec>, at: Point2) -> Overlay {
    let pieces = vec![
        GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: TURN_DOT },
        GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: TURN_RING, width: CARRY_WIDTH },
    ];
    Overlay::Glyph {
        at: Anchor::Sketch { sketch, at, shift: ScreenVec::ZERO },
        glyph: Arc::new(GlyphShape { pieces }),
        role: OverlayRole::PreviewAxis,
    }
}

/// THE POINTS STANDING ALONE A MOVE OR A COPY CARRIES, at `at` of the sheet of `sketch`: a ring about each, in its
/// shade, as the released move drew them (a ring of 3.5 at 1.4).
pub(crate) fn carried_points(sketch: Id<SketchRec>, at: &[Point2], shade: Shade) -> OverlayList {
    let mut list = OverlayList::new();
    for place in at {
        let ring = GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: CARRIED_RING, width: LAID_WIDTH };
        list = list.with(Overlay::Glyph {
            at: Anchor::Sketch { sketch, at: *place, shift: ScreenVec::ZERO },
            glyph: Arc::new(GlyphShape { pieces: vec![ring] }),
            role: shade.role(),
        });
    }
    list
}

/// A point of the sheet as a point of the sketch's own frame, on its plane.
fn on_sheet(at: Point2) -> Point3 {
    Point3 { x: at.x, y: at.y, z: 0.0 }
}
