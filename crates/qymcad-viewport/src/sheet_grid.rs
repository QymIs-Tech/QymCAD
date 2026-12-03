//! THE GRID OF A SHEET: the flat view of an open sketch lies on a grid of its own plane, not on the floor of the 3D
//! view. The one job owned here: the grid lines, the sketch's X (red) and Y (green) axes across the whole view and the
//! ring of its origin, painted over the picture and under the overlays.
//!
//! The step is the snap grid, made five times coarser until its lines stand at least 8 points apart; every fifth line
//! is bolder (alpha 90 of 255 against 40), so the grid reads at any zoom without turning into a ripple.

use egui::{Painter, Pos2, Stroke};
use qymcad_math::{Point2, Vec2};
use qymcad_scheme::{Palette, Role};
use qymcad_view::Sheet;

/// The least distance between two lines of the grid, points.
const LEAST_GAP: f64 = 8.0;
/// A level of the grid five times coarser than the one under it; every fifth line is bolder.
const LEVEL_RATIO: f64 = 5.0;
/// The alpha of an ordinary line and of every fifth.
const MINOR_ALPHA: u8 = 40;
const MAJOR_ALPHA: u8 = 90;
/// More lines than this on one side: the grid is not drawn.
const MOST_LINES: f64 = 600.0;
/// The width of an axis, points.
const AXIS_WIDTH: f32 = 1.2;
/// The ring of the origin: radius and width, points.
const ORIGIN_RADIUS: f32 = 3.5;
const ORIGIN_WIDTH: f32 = 1.6;

/// What the grid of a sheet is painted with.
pub(crate) struct SheetGridAsk<'a> {
    pub painter: &'a Painter,
    pub sheet: &'a Sheet,
    pub palette: &'a Palette,
    /// The step of the snap grid, mm.
    pub step_mm: f64,
}

fn with_alpha(colour: egui::Color32, alpha: u8) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(colour.r(), colour.g(), colour.b(), alpha)
}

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

/// Paint the grid, the axes and the origin of `ask.sheet`.
pub(crate) fn paint_sheet_grid(ask: &SheetGridAsk<'_>) {
    let sheet = ask.sheet;
    let area = sheet.viewport;
    let corner_a = sheet.unproject(area.min);
    let corner_b = sheet.unproject(area.max);
    let x0 = corner_a.x.min(corner_b.x);
    let x1 = corner_a.x.max(corner_b.x);
    let y0 = corner_a.y.min(corner_b.y);
    let y1 = corner_a.y.max(corner_b.y);
    let step = drawn_step(sheet, ask.step_mm);
    let grid = qymcad_ui::colour(ask.palette.colour(Role::Grid));
    let minor = Stroke::new(1.0, with_alpha(grid, MINOR_ALPHA));
    let major = Stroke::new(1.0, with_alpha(grid, MAJOR_ALPHA));
    let painter = ask.painter;
    let kx0 = (x0 / step).floor();
    let kx1 = (x1 / step).ceil();
    let ky0 = (y0 / step).floor();
    let ky1 = (y1 / step).ceil();
    if kx1 - kx0 < MOST_LINES && ky1 - ky0 < MOST_LINES {
        let line = |k: f64| if (k % LEVEL_RATIO).abs() < 0.5 { major } else { minor };
        let mut k = kx0;
        while k <= kx1 {
            let x = k * step;
            painter.line_segment(
                [
                    qymcad_ui::pos_of(sheet.project(Point2 { x, y: y0 })),
                    qymcad_ui::pos_of(sheet.project(Point2 { x, y: y1 })),
                ],
                line(k),
            );
            k += 1.0;
        }
        let mut k = ky0;
        while k <= ky1 {
            let y = k * step;
            painter.line_segment(
                [
                    qymcad_ui::pos_of(sheet.project(Point2 { x: x0, y })),
                    qymcad_ui::pos_of(sheet.project(Point2 { x: x1, y })),
                ],
                line(k),
            );
            k += 1.0;
        }
    }
    let origin = qymcad_ui::pos_of(sheet.project(Point2 { x: 0.0, y: 0.0 }));
    let rect = painter.clip_rect();
    let axis_x = Stroke::new(AXIS_WIDTH, qymcad_ui::colour(ask.palette.colour(Role::SketchAxisX)));
    let axis_y = Stroke::new(AXIS_WIDTH, qymcad_ui::colour(ask.palette.colour(Role::SketchAxisY)));
    let across = [Pos2::new(rect.left(), origin.y), Pos2::new(rect.right(), origin.y)];
    let upright = [Pos2::new(origin.x, rect.top()), Pos2::new(origin.x, rect.bottom())];
    // the view turned by a quarter lays the sketch's X up the screen and its Y across
    let x_way = sheet.screen_way(Vec2 { x: 1.0, y: 0.0 });
    let x_across = x_way.x.abs() > x_way.y.abs();
    let x_line = if x_across { across } else { upright };
    let y_line = if x_across { upright } else { across };
    painter.line_segment(x_line, axis_x);
    painter.line_segment(y_line, axis_y);
    painter.circle_stroke(
        origin,
        ORIGIN_RADIUS,
        Stroke::new(ORIGIN_WIDTH, qymcad_ui::colour(ask.palette.colour(Role::Active))),
    );
}
