//! A DRAWING SMALL ON A ROW: the lines of [`qymcad_tool::PictureOf::Drawing`] fitted whole into the square of the
//! picture. The one job owned here: the painting of such a drawing.

use egui::{Rect, Shape, Stroke, Ui};
use qymcad_math::{Box2, Point2};
use qymcad_tool::DrawnLine;
use qymcad_view::ScreenPoint;

use crate::{pos_of, screen_rect_of};

/// The share of the side of the square left empty on each side of the drawing.
const MARGIN: f32 = 0.08;
/// The width of its lines, points.
const LINE: f32 = 1.0;

/// THE DRAWING `lines` in `rect`: its box in the middle, scaled alike both ways, Y up. A drawing of no extent draws
/// nothing.
pub(crate) fn drawing(ui: &Ui, rect: Rect, lines: &[DrawnLine]) {
    let Box2::Spanned(span) = Box2::of_points(lines.iter().flat_map(|line| line.points.iter().copied())) else {
        return;
    };
    let room = screen_rect_of(rect.shrink(rect.width() * MARGIN));
    let widest = (span.max.x - span.min.x).max(span.max.y - span.min.y);
    if widest <= 0.0 {
        return;
    }
    let scale = (room.max.x - room.min.x) / widest;
    let middle = span.min.lerp(span.max, 0.5);
    let centre = ScreenPoint { x: f64::midpoint(room.min.x, room.max.x), y: f64::midpoint(room.min.y, room.max.y) };
    let on_screen = |at: &Point2| {
        pos_of(ScreenPoint { x: centre.x + (at.x - middle.x) * scale, y: centre.y - (at.y - middle.y) * scale })
    };
    let stroke = Stroke::new(LINE, ui.visuals().text_color());
    let painter = ui.painter_at(rect);
    for line in lines {
        painter.add(Shape::line(line.points.iter().map(on_screen).collect(), stroke));
    }
}
