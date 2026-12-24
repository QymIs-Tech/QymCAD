//! A BODY LIT WHOLE BY ITS PAINT. The one job owned here: which fills of faces are a whole heavy body, and the rows of
//! the look table such a fill is mixed into instead of being laid triangle by triangle.
//!
//! A relief of a million triangles is one face, and the pointer over it lays every one of them each frame: 140 ms on
//! the processor and as many corners sent to the card. Its look is a few bytes the card reads anyway, so the light of
//! the pointer goes into them, and the shape reads through it as through any tinted fill.

use qymcad_doc::{ItemRef, NameId};
use qymcad_math::Rgb;
use qymcad_scene::{GpuBlocks, PieceOf, Scene};
use qymcad_scheme::Palette;

use crate::ink::Ink;
use crate::laid::LAYOUT_DEPTH;
use crate::light::role_colour;
use crate::{Overlay, OverlayList};

/// A body of so many triangles lit whole is lit by its paint. Under it the fill is laid on the body as it is on a face
/// of it, and twenty thousand triangles are laid in 2 ms.
const LIT_BY_PAINT: usize = 20_000;

/// Faces of an item, as a fill names them.
#[derive(Clone, Copy)]
pub(crate) struct FacesOf<'a> {
    pub(crate) item: ItemRef,
    pub(crate) faces: &'a [NameId],
}

/// Whether the fill of `of` is the whole of a heavy body, lit by its paint and laid by no mark.
pub(crate) fn lit_by_paint(scene: &Scene, of: FacesOf<'_>) -> bool {
    let Some(shown) = scene.item(of.item) else { return false };
    if shown.own_triangles().len() < LIT_BY_PAINT {
        return false;
    }
    let asked: std::collections::HashSet<NameId> = of.faces.iter().copied().collect();
    shown.built().faces().iter().all(|face| asked.contains(&face.name))
}

/// What the paint of a frame is lit from.
#[derive(Clone, Copy)]
pub struct PaintLit<'a> {
    /// The marks of the frame.
    pub overlays: &'a OverlayList,
    /// The scene the blocks were made of.
    pub scene: &'a Scene,
    /// The colours of the meanings.
    pub palette: &'a Palette,
}

/// THE BODIES LIT WHOLE, LIT IN `blocks`: the colour of every fill of a whole heavy body mixed by its cover into the
/// rows of looks of that body, in the order of the marks. The marks of such a fill are not laid
/// ([`crate::lay_overlays`]).
pub fn light_whole(blocks: &mut GpuBlocks, lit: &PaintLit<'_>) {
    for overlay in &lit.overlays.items {
        light_one(blocks, lit, overlay, 0);
    }
}

/// The paint lit by one overlay, a layout followed as deep as its marks are laid.
fn light_one(blocks: &mut GpuBlocks, lit: &PaintLit<'_>, overlay: &Overlay, depth: u32) {
    match overlay {
        Overlay::Faces { item, faces, role, cover } if lit_by_paint(lit.scene, FacesOf { item: *item, faces }) => {
            let fill = Ink::covering(role_colour(*role, lit.palette), cover.share());
            let Some(piece) = blocks.pieces.iter().find(|piece| piece.of == PieceOf::Item(*item)) else { return };
            let first = usize::try_from(piece.first_row).unwrap_or(usize::MAX);
            let rows = usize::try_from(piece.rows).unwrap_or(0);
            for row in blocks.looks.iter_mut().skip(first).take(rows) {
                let pixel = fill.over(Ink::opaque(row.tint)).pixel();
                row.tint = Rgb { r: pixel.r, g: pixel.g, b: pixel.b };
            }
        }
        Overlay::Layout { layout } if depth < LAYOUT_DEPTH => {
            for mark in layout.marks() {
                light_one(blocks, lit, &mark, depth + 1);
            }
        }
        Overlay::Kept(kept) if depth < LAYOUT_DEPTH => {
            for mark in &kept.marks().items {
                light_one(blocks, lit, mark, depth + 1);
            }
        }
        Overlay::Faces { .. }
        | Overlay::Kept(_)
        | Overlay::Layout { .. }
        | Overlay::Lines { .. }
        | Overlay::Curves { .. }
        | Overlay::ScreenLines { .. }
        | Overlay::Triangles { .. }
        | Overlay::Region { .. }
        | Overlay::Glyph { .. }
        | Overlay::Text { .. } => {}
    }
}
