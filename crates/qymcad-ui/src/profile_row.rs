//! THE FIGURE OF A PROFILE ROW drawn: each part mirrored about the upright axis, the whole scaled to stand in the
//! panel, its bottom at the bottom. The one job owned here: drawing a [`ProfileRow`].
//!
//! A part is filled as a stack of bands between neighbouring points of its outline, each mirrored into a trapezoid
//! about the axis: a trapezoid is convex, so a part narrower in its middle - a counterbore over its pilot - is filled
//! as it is, where one convex polygon of the whole outline would bridge the waist.

use egui::{Color32, Mesh, Pos2, Sense, Shape, Stroke, Ui, Vec2};
use qymcad_math::Point2;
use qymcad_tool::{ProfileLook, ProfileRow};
use qymcad_view::ScreenPoint;

use crate::{pos_of, screen_rect_of};

/// The height of the figure, points: a cutter in its holder read at a glance, the first fields of its card under it
/// still in a window of 600 points.
const HEIGHT: f32 = 150.0;

/// The room kept round the figure, points.
const MARGIN: f32 = 6.0;

/// The width of the lines of the outline, points.
const LINE: f32 = 1.0;

/// The length of a dash of the axis, points: a centre line as a drawing marks it.
const DASH: f32 = 6.0;
/// The gap between two dashes of the axis, points.
const GAP: f32 = 4.0;

/// Where the figure stands on the screen: the middle of its bottom, and the points one millimetre takes.
#[derive(Clone, Copy)]
struct Placed {
    foot: ScreenPoint,
    scale: f64,
}

/// A side of the axis.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

impl Placed {
    /// The point `at` of the figure, on the side `side` of the axis, on the screen.
    fn screen(self, at: Point2, side: Side) -> Pos2 {
        let across = match side {
            Side::Left => -at.x,
            Side::Right => at.x,
        };
        pos_of(ScreenPoint { x: self.foot.x + across * self.scale, y: self.foot.y - at.y * self.scale })
    }
}

/// Draws the figure `row`, as wide as the panel gives and [`HEIGHT`] tall; nothing in its room for a figure with no
/// width or height.
pub(crate) fn profile_row(ui: &mut Ui, row: &ProfileRow) {
    let (rect, _hover) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEIGHT), Sense::hover());
    let points = || row.parts.iter().flat_map(|part| part.outline.iter());
    let wide = points().map(|at| at.x).fold(0.0, f64::max);
    let tall = points().map(|at| at.y).fold(0.0, f64::max);
    if wide <= 0.0 || tall <= 0.0 {
        return;
    }
    let room = screen_rect_of(rect.shrink(MARGIN));
    let scale = ((room.max.x - room.min.x) / (2.0 * wide)).min((room.max.y - room.min.y) / tall);
    let placed = Placed { foot: ScreenPoint { x: f64::midpoint(room.min.x, room.max.x), y: room.max.y }, scale };
    let visuals = ui.visuals();
    let line = Stroke::new(LINE, visuals.widgets.noninteractive.fg_stroke.color);
    let painter = ui.painter_at(rect);
    for part in &row.parts {
        let fill = match part.look {
            ProfileLook::Working => visuals.selection.bg_fill,
            ProfileLook::Plain => visuals.widgets.inactive.bg_fill,
            ProfileLook::Holding => visuals.widgets.active.bg_fill,
        };
        painter.add(Shape::mesh(filled(&part.outline, placed, fill)));
        let right = part.outline.iter().map(|at| placed.screen(*at, Side::Right));
        let left = part.outline.iter().rev().map(|at| placed.screen(*at, Side::Left));
        painter.add(Shape::closed_line(right.chain(left).collect(), line));
    }
    let axis =
        [placed.screen(Point2 { x: 0.0, y: 0.0 }, Side::Right), placed.screen(Point2 { x: 0.0, y: tall }, Side::Right)];
    painter.add(Shape::dashed_line(&axis, Stroke::new(LINE, visuals.weak_text_color()), DASH, GAP));
}

/// The fill of the outline `outline`: a trapezoid mirrored about the axis between every two neighbouring points.
fn filled(outline: &[Point2], placed: Placed, fill: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut first: u32 = 0;
    for pair in outline.windows(2) {
        let [low, high] = pair else { continue };
        for corner in
            [placed.screen(*low, Side::Left), placed.screen(*low, Side::Right), placed.screen(*high, Side::Right)]
        {
            mesh.colored_vertex(corner, fill);
        }
        mesh.colored_vertex(placed.screen(*high, Side::Left), fill);
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
        first += 4;
    }
    mesh
}
