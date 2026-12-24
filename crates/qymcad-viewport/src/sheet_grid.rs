//! THE GRID OF A SHEET: the flat view of an open sketch lies on a grid of its own plane, not on the floor of the 3D
//! view. The one job owned here: the grid lines, the sketch's X (red) and Y (green) axes across the whole view and the
//! ring of its origin, as the first kept list of the frame - over the bodies and under every line of the drawing,
//! whoever draws them ([`qymcad_raster::KeptList`]).
//!
//! The step is the snap grid, made five times coarser until its lines stand at least 8 points apart; every fifth line
//! is bolder ([`OverlayRole::SheetGridFifth`]).

use std::sync::Arc;

use qymcad_math::Point3;
use qymcad_raster::{
    Anchor, Dash, GlyphPiece, GlyphShape, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke,
};
use qymcad_view::{ScreenVec, Sheet};

/// The least distance between two lines of the grid, points.
const LEAST_GAP: f64 = 8.0;
/// A level of the grid five times coarser than the one under it; every fifth line is bolder.
const LEVEL_RATIO: f64 = 5.0;
/// More lines than this on one side: the grid is not drawn.
const MOST_LINES: f64 = 600.0;
/// The width of a line of the grid and of an axis, points.
const LINE_WIDTH: f64 = 1.0;
/// See [`LINE_WIDTH`].
const AXIS_WIDTH: f64 = 1.2;
/// The ring of the origin: radius and width, points.
const ORIGIN_RADIUS: f64 = 3.5;
/// See [`ORIGIN_RADIUS`].
const ORIGIN_WIDTH: f64 = 1.6;

/// THE STEP OF THE GRID A SHEET IS DRAWN WITH, mm: the snap grid's `step_mm`, five times coarser until its lines stand
/// at least 8 points apart - one cell of the grid the person sees, what the readout of the place names as the scale.
#[must_use]
pub fn drawn_step(sheet: &Sheet, step_mm: f64) -> f64 {
    let scale = sheet.scale.px_per_mm.max(f64::MIN_POSITIVE);
    let mut step = step_mm.max(0.1);
    while step * scale < LEAST_GAP {
        step *= LEVEL_RATIO;
    }
    step
}

/// The part of a sheet the view shows along one of its axes, mm.
#[derive(Clone, Copy)]
struct Shown {
    from: f64,
    to: f64,
}

impl Shown {
    /// The lines of the grid of `step` across it, by their number from the origin; `None` where they are too many.
    fn lines(self, step: f64) -> Option<impl Iterator<Item = f64>> {
        let first = (self.from / step).floor();
        let last = (self.to / step).ceil();
        (last - first < MOST_LINES)
            .then(|| std::iter::successors(Some(first), |k| Some(k + 1.0)).take_while(move |k| *k <= last))
    }
}

/// THE GRID, THE AXES AND THE ORIGIN of `sheet`, its snap grid of `step_mm`, as a kept list.
pub(crate) fn sheet_grid(sheet: &Sheet, step_mm: f64) -> Overlay {
    let area = sheet.viewport;
    let (one, other) = (sheet.unproject(area.min), sheet.unproject(area.max));
    let across = Shown { from: one.x.min(other.x), to: one.x.max(other.x) };
    let up = Shown { from: one.y.min(other.y), to: one.y.max(other.y) };
    let step = drawn_step(sheet, step_mm);
    let line = |ends: [Point3; 2], role: OverlayRole, width: f64| Overlay::Lines {
        space: Space::Sheet(sheet.frame),
        points: ends.into_iter().collect(),
        role,
        stroke: Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop },
    };
    let upright = |x: f64| [Point3 { x, y: up.from, z: 0.0 }, Point3 { x, y: up.to, z: 0.0 }];
    let level = |y: f64| [Point3 { x: across.from, y, z: 0.0 }, Point3 { x: across.to, y, z: 0.0 }];
    let role = |k: f64| {
        if (k % LEVEL_RATIO).abs() < 0.5 { OverlayRole::SheetGridFifth } else { OverlayRole::SheetGrid }
    };
    let mut items = Vec::new();
    if let (Some(columns), Some(rows)) = (across.lines(step), up.lines(step)) {
        items.extend(columns.map(|k| line(upright(k * step), role(k), LINE_WIDTH)));
        items.extend(rows.map(|k| line(level(k * step), role(k), LINE_WIDTH)));
    }
    items.push(line(level(0.0), OverlayRole::SheetAxisX, AXIS_WIDTH));
    items.push(line(upright(0.0), OverlayRole::SheetAxisY, AXIS_WIDTH));
    let ring = GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: ORIGIN_RADIUS, width: ORIGIN_WIDTH };
    items.push(Overlay::Glyph {
        at: Anchor::World { at: sheet.frame.origin, shift: ScreenVec::ZERO },
        glyph: Arc::new(GlyphShape { pieces: vec![ring] }),
        role: OverlayRole::Active,
    });
    Overlay::standing(&Arc::new(OverlayList { items }))
}
