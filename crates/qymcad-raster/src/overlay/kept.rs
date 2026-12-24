//! A DISPLAY LIST KEPT FROM FRAME TO FRAME, drawn moved. The one job owned here: a list shared by the frames that draw
//! it, where it is drawn from where its marks stand, and which of its marks a graphics card holds in a buffer of the
//! model, so a frame that only moves the list or the camera lays none of them again.

use std::sync::Arc;

use qymcad_math::Placement;

use super::{Anchor, GlyphPiece, OverDepth, Overlay, OverlayList};

/// A display list kept from frame to frame and the placement it is drawn by in the world.
#[derive(Clone, Debug)]
pub struct KeptList {
    marks: Arc<OverlayList>,
    by: Placement,
}

impl KeptList {
    /// `marks` drawn placed by `by`: a shift, or a turn as well. A mark sized on the screen (a point, a letter) keeps
    /// its own upright.
    #[must_use]
    pub fn new(marks: Arc<OverlayList>, by: Placement) -> KeptList {
        KeptList { marks, by }
    }

    /// `marks` drawn where they stand.
    #[must_use]
    pub fn standing(marks: &Arc<OverlayList>) -> KeptList {
        KeptList::new(Arc::clone(marks), Placement::IDENTITY)
    }

    /// The marks, where they stand unmoved.
    #[must_use]
    pub fn marks(&self) -> &Arc<OverlayList> {
        &self.marks
    }

    /// The placement they are drawn by.
    #[must_use]
    pub fn by(&self) -> Placement {
        self.by
    }
}

/// A kept list as a card draws it ([`OverlayList::held_lists`]).
#[derive(Clone, Copy, Debug)]
pub struct HeldList<'a> {
    /// The list.
    pub list: &'a KeptList,
    /// What of it.
    pub of: HeldOf,
}

/// What of a kept list a card draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldOf {
    /// The lines a body may hide and the marks over everything.
    Whole,
    /// The lines a body may hide: the window paints over the picture first, and the rest of the list after.
    HiddenAlone,
}

/// Two kept lists are one when they hold the same marks moved alike: the same list is told by where it is held, so no
/// frame walks the marks of a drawing that stands; one laid again is read mark by mark.
impl PartialEq for KeptList {
    fn eq(&self, other: &KeptList) -> bool {
        self.by == other.by && (Arc::ptr_eq(&self.marks, &other.marks) || self.marks == other.marks)
    }
}

impl OverlayList {
    /// HOW MANY OF THE FIRST OVERLAYS OF THE LIST A CARD DRAWS OR LAYS UNDER WHAT IT DRAWS: one past its last kept list
    /// with nothing before it the window paints over everything, 0 with none. The window paints over the picture of the
    /// card, so a kept list after a mark of the window is left to the window: the picks a tool holds lie over the fill
    /// of its preview.
    #[must_use]
    pub fn held_to(&self) -> usize {
        let of_the_window = self.items.iter().position(Overlay::painted_by_window).unwrap_or(self.items.len());
        let mut before = self.items.iter().take(of_the_window);
        before.rposition(|overlay| matches!(overlay, Overlay::Kept(_))).map_or(0, |last| last.saturating_add(1))
    }

    /// The kept lists a card draws from its buffers, in their order, each with what of it: the lines a body may hide of
    /// every one, tested against its own depth whatever comes before them, the marks over everything of those
    /// [`OverlayList::held_to`] counts.
    pub fn held_lists(&self) -> impl Iterator<Item = HeldList<'_>> {
        let held_to = self.held_to();
        self.items.iter().enumerate().filter_map(move |(at, overlay)| {
            let of = if at < held_to { HeldOf::Whole } else { HeldOf::HiddenAlone };
            if let Overlay::Kept(list) = overlay { Some(HeldList { list, of }) } else { None }
        })
    }
}

impl Overlay {
    /// The list `marks` kept, drawn where its marks stand.
    #[must_use]
    pub fn standing(marks: &Arc<OverlayList>) -> Overlay {
        Overlay::Kept(KeptList::standing(marks))
    }

    /// Whether the window beside a card paints this overlay over everything: not a region, a kept list or a caption,
    /// which lie as the card's lists let them.
    fn painted_by_window(&self) -> bool {
        match self {
            Overlay::Lines { stroke, .. } | Overlay::Curves { stroke, .. } => stroke.depth == OverDepth::OnTop,
            Overlay::Triangles { depth, .. } => *depth == OverDepth::OnTop,
            Overlay::ScreenLines { .. } | Overlay::Glyph { .. } | Overlay::Layout { .. } => true,
            Overlay::Faces { .. } | Overlay::Region { .. } | Overlay::Text { .. } | Overlay::Kept(_) => false,
        }
    }

    /// Whether this mark fills what it lies on - faces of an item, a region of a sheet, triangles a body may hide - and
    /// would hide a line laid there before it; a kept list holding such a mark fills too. Triangles over everything are
    /// the window's to paint.
    #[must_use]
    pub fn is_fill(&self) -> bool {
        match self {
            Overlay::Faces { .. } | Overlay::Region { .. } => true,
            Overlay::Triangles { depth, .. } => *depth == OverDepth::Hidden,
            Overlay::Kept(list) => list.marks().items.iter().any(Overlay::is_fill),
            Overlay::Lines { .. }
            | Overlay::Curves { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Glyph { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. } => false,
        }
    }

    /// AT WHICH DEPTH A CARD HOLDS THIS MARK OF A KEPT LIST in the model ([`crate::model_pieces`]): a line of the
    /// model, drawn over everything or hidden by the bodies in front of it, and a glyph of lines, rings and discs about
    /// a point of the world, over everything. `None` for any other mark: it is laid for each frame as it is outside of
    /// a list.
    #[must_use]
    pub fn held_by_card(&self) -> Option<OverDepth> {
        match self {
            Overlay::Lines { stroke, .. } | Overlay::Curves { stroke, .. } => Some(stroke.depth),
            Overlay::Glyph { at: Anchor::World { .. }, glyph, role: _ } => {
                let held = glyph.pieces.iter().all(|piece| match piece {
                    GlyphPiece::Line { .. } | GlyphPiece::Ring { .. } | GlyphPiece::Disc { .. } => true,
                    GlyphPiece::Fill { .. } => false,
                });
                held.then_some(OverDepth::OnTop)
            }
            Overlay::Glyph { at: Anchor::Item { .. } | Anchor::Sketch { .. } | Anchor::Screen(_), .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => None,
        }
    }
}
