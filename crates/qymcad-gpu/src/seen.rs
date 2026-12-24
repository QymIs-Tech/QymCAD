//! WHAT OF THE SCENE A CAMERA SEES, item by item. The one job owned here: an item whose box lies past the picture is
//! not drawn, and one so small that its coarse triangles stand within a pixel of its own is drawn by them.

use std::collections::HashMap;

use qymcad_doc::ItemRef;
use qymcad_math::{Length, Span3};
use qymcad_raster::PixelGrid;
use qymcad_scene::{PieceOf, Scene, coarse_within};
use qymcad_view::{Camera, Lens, ScreenPoint, ScreenRect};

/// How far past the picture a box still counts as in it, points: an edge is drawn half its width past the box of its
/// body, and the card rounds a corner to a single.
const MARGIN: f64 = 8.0;

/// The most a corner of a coarse triangle may stand from where it stood, pixels.
const COARSE_PIXELS: f64 = 1.0;

/// How an item is seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    /// Past the picture: nothing of it is drawn.
    Out,
    /// Small: drawn by its coarse triangles.
    Small,
    /// Drawn whole.
    Whole,
}

/// How each item of a scene is seen.
#[derive(Clone, Debug, Default)]
pub(crate) struct SeenItems {
    /// The items not drawn whole.
    less: HashMap<ItemRef, Seen>,
}

/// The picture items are looked for in.
struct Sight {
    lens: Lens,
    picture: ScreenRect,
    px_per_point: f64,
}

impl Sight {
    /// How the box `span` is seen.
    fn of(&self, span: Span3) -> Seen {
        // a box about the eye covers what its corners do not tell
        let Some(rect) = self.lens.box_on_screen(span) else { return Seen::Whole };
        if !rect.overlaps(self.picture) {
            return Seen::Out;
        }
        // a body turned lies in a box shorter than its own: no side of its own is longer than the box across
        let across = span.max.distance(span.min);
        if across <= 0.0 {
            return Seen::Whole;
        }
        // the nearest corner tells the most a millimetre of the box takes
        let most = span.corners().map(|corner| self.lens.px_per_mm_at(corner)).into_iter().fold(0.0, f64::max);
        let off = coarse_within(Length::mm(across)).mm * most * self.px_per_point;
        if off <= COARSE_PIXELS { Seen::Small } else { Seen::Whole }
    }
}

impl SeenItems {
    /// How `camera` sees the items of `scene` in a picture of `grid`.
    pub(crate) fn of(scene: &Scene, camera: &Camera, grid: PixelGrid) -> SeenItems {
        let ScreenRect { min, max } = camera.viewport;
        let picture = ScreenRect {
            min: ScreenPoint { x: min.x - MARGIN, y: min.y - MARGIN },
            max: ScreenPoint { x: max.x + MARGIN, y: max.y + MARGIN },
        };
        let sight = Sight { lens: camera.lens(), picture, px_per_point: grid.mean() };
        let told = scene.items().iter().filter_map(|item| {
            let seen = sight.of(item.bounds()?);
            (seen != Seen::Whole).then_some((item.item(), seen))
        });
        SeenItems { less: told.collect() }
    }

    /// How `item` is seen.
    pub(crate) fn item(&self, item: ItemRef) -> Seen {
        self.less.get(&item).copied().unwrap_or(Seen::Whole)
    }

    /// How the piece of `of` is seen: the caps of a section are few and always drawn.
    pub(crate) fn piece(&self, of: PieceOf) -> Seen {
        match of {
            PieceOf::Item(item) => self.item(item),
            PieceOf::Caps => Seen::Whole,
        }
    }
}
