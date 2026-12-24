//! When two overlays are one: the comparison a view makes before it draws its picture again.

use std::sync::Arc;

use super::Overlay;

/// Two overlays are one when they draw the same: a layout is compared by its marks, so the handles of a tool laid anew
/// each frame at the same place are the same overlay and the view's picture is not drawn again for them.
impl PartialEq for Overlay {
    fn eq(&self, other: &Overlay) -> bool {
        match (self, other) {
            (
                Overlay::Lines { space, points, role, stroke },
                Overlay::Lines { space: s2, points: p2, role: r2, stroke: k2 },
            ) => space == s2 && (Arc::ptr_eq(points, p2) || points == p2) && role == r2 && stroke == k2,
            (
                Overlay::Curves { space, line, role, stroke },
                Overlay::Curves { space: s2, line: l2, role: r2, stroke: k2 },
            ) => space == s2 && (Arc::ptr_eq(line, l2) || line == l2) && role == r2 && stroke == k2,
            (
                Overlay::ScreenLines { points, role, stroke },
                Overlay::ScreenLines { points: p2, role: r2, stroke: k2 },
            ) => points == p2 && role == r2 && stroke == k2,
            (
                Overlay::Faces { item, faces, role, cover },
                Overlay::Faces { item: i2, faces: f2, role: r2, cover: c2 },
            ) => item == i2 && faces == f2 && role == r2 && cover == c2,
            (
                Overlay::Triangles { space, triangles, role, cover, depth },
                Overlay::Triangles { space: s2, triangles: t2, role: r2, cover: c2, depth: d2 },
            ) => {
                space == s2
                    && (Arc::ptr_eq(triangles, t2) || triangles == t2)
                    && role == r2
                    && cover == c2
                    && depth == d2
            }
            (Overlay::Region { sketch, contour, fill }, Overlay::Region { sketch: s2, contour: c2, fill: f2 }) => {
                sketch == s2 && contour == c2 && fill == f2
            }
            (Overlay::Glyph { at, glyph, role }, Overlay::Glyph { at: a2, glyph: g2, role: r2 }) => {
                at == a2 && glyph == g2 && role == r2
            }
            (
                Overlay::Text { at, phrase, role, turn, lettered },
                Overlay::Text { at: a2, phrase: p2, role: r2, turn: t2, lettered: l2 },
            ) => at == a2 && phrase == p2 && role == r2 && turn == t2 && lettered == l2,
            (Overlay::Layout { layout }, Overlay::Layout { layout: l2 }) => {
                Arc::ptr_eq(layout, l2) || layout.marks() == l2.marks()
            }
            (Overlay::Kept(kept), Overlay::Kept(other)) => kept == other,
            _ => false,
        }
    }
}
