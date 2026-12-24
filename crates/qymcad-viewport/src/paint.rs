//! The window's painting over the picture of the view. The one job owned here: the marks of the overlays the
//! renderer did not draw, from the one layout of the overlays ([`lay_overlays`]) the renderers draw from, painted with
//! the toolkit; and the box of selection.
//!
//! Over the processor's picture the window paints the captions alone; over the graphics card's it paints the marks
//! drawn over everything and the captions (the card draws the marks a body may hide, against its own depth); over no
//! picture, or a picture of the scene alone, it paints every mark, those a body would hide drawn over everything.

use egui::epaint::{CircleShape, Mesh, PathShape, PathStroke, TextShape, Vertex};
use egui::{Align2, Color32, FontId, Painter, Pos2, Shape, Stroke as EguiStroke};
use qymcad_math::Rgb;
use qymcad_pick::{BoxRule, ScreenBox};
use qymcad_raster::{
    DiscShape, LaidMark, LaidOverlays, LayAsk, Lettered, MarkDash, MarkFill, MarkLine, MarkText, MarksAsked, OverDepth,
    OverlayList, lay_overlays,
};
use qymcad_scene::Scene;
use qymcad_scheme::{Palette, Role};
use qymcad_ui::colour;
use qymcad_view::{Camera, ScreenVec};
use qymcad_words::Words;

/// The height of a person's own words over the sheet (a note), in points: the released sheet wrote a note at 14 px.
pub(crate) const WORDS_SIZE: f32 = 14.0;
/// The size the number of a point of a sketch is lettered at, in logical points: 10, as the released sheet numbered
/// them.
pub(crate) const NUMBER_SIZE: f32 = 10.0;
/// A turn of a caption below this, radians, is level: a ten-thousandth of a radian moves the end of a 100 pt caption
/// by a hundredth of a point.
const LEVEL_TURN: f64 = 1e-4;
/// How much of a selection box's colour fills it: a faint wash, 20 of 255, so what it is drawn over still reads.
const BOX_WASH: u8 = 20;
/// The width of the line of a selection box, in points.
const BOX_LINE: f32 = 1.2;
/// The dashes of a crossing box, in points: 5 drawn, 4 left.
const BOX_DASH: f32 = 5.0;
/// See [`BOX_DASH`].
const BOX_GAP: f32 = 4.0;
/// Two ends of pieces of a line closer than this, points, are one point of a polyline: the layout lays the pieces of
/// one polyline end to start exactly, so only rounding stands between them.
const SAME_END: f64 = 1e-9;

/// Which marks the window paints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Which {
    /// All of them: the picture holds none.
    All,
    /// The marks drawn over everything and the captions: the picture holds the marks a body may hide.
    OnTop,
    /// The captions alone: the picture holds the rest.
    Captions,
}

impl Which {
    /// Whether the window paints `mark`.
    fn paints(self, mark: &LaidMark) -> bool {
        match (self, mark) {
            (Which::All, _) | (Which::OnTop | Which::Captions, LaidMark::Text(_)) => true,
            (Which::OnTop, LaidMark::Line(_) | LaidMark::Fill(_) | LaidMark::Disc(_)) => {
                mark.depth() == OverDepth::OnTop
            }
            (Which::Captions, LaidMark::Line(_) | LaidMark::Fill(_) | LaidMark::Disc(_)) => false,
        }
    }
}

/// What the painting of the overlays reads.
pub(crate) struct PaintAsk<'a> {
    pub(crate) painter: &'a Painter,
    pub(crate) scene: &'a Scene,
    pub(crate) camera: &'a Camera,
    pub(crate) palette: &'a Palette,
    pub(crate) words: &'a Words,
    pub(crate) which: Which,
    /// Pixels per point of the window.
    pub(crate) px_per_point: f64,
}

/// Paints the marks of `list` the picture does not hold, in their order.
pub(crate) fn paint_overlays(ask: &PaintAsk<'_>, list: &OverlayList) {
    let laid = lay_overlays(&LayAsk {
        overlays: list,
        scene: ask.scene,
        camera: ask.camera,
        palette: ask.palette,
        px_per_point: ask.px_per_point,
        marks: match ask.which {
            Which::All => MarksAsked::All,
            Which::OnTop => MarksAsked::OnTop,
            Which::Captions => MarksAsked::Captions,
        },
    });
    paint_marks(ask, &laid);
}

/// Paints the marks of `laid` the picture does not hold: a run of solid pieces of one line end to start as one path,
/// so its corners join; a dashed piece by its dashes; a run of fills as one mesh; a disc or a ring; a caption in the
/// person's words. Reported behaviour: the rounding of a grid reopened, the window stood still - its faces lit were
/// 97 836 fills a frame, each a mesh of its own, each a draw of the graphics card.
fn paint_marks(ask: &PaintAsk<'_>, laid: &LaidOverlays) {
    let mut run: Vec<Pos2> = Vec::new();
    let mut pen: Option<Pen> = None;
    let mut fills = FillRun::default();
    for mark in laid.marks.iter().filter(|m| ask.which.paints(m)) {
        if !matches!(mark, LaidMark::Fill(_)) {
            fills.paint(ask.painter);
        }
        if let LaidMark::Line(line) = mark
            && line.dash == MarkDash::Solid
        {
            let this = Pen { colour: line.colour, cover: line.cover, width: line.width };
            let goes_on = pen == Some(this) && run.last().is_some_and(|last| joined(*last, line));
            if !goes_on {
                path(ask.painter, &run, pen);
                run.clear();
                run.push(qymcad_ui::pos_of(line.from.at));
                pen = Some(this);
            }
            run.push(qymcad_ui::pos_of(line.to.at));
            continue;
        }
        path(ask.painter, &run, pen);
        run.clear();
        pen = None;
        match mark {
            LaidMark::Line(line) => dashed(ask.painter, line),
            LaidMark::Fill(fill) => fills.add(fill),
            LaidMark::Disc(disc) => {
                let at = qymcad_ui::pos_of(disc.centre);
                let radius = qymcad_math::single(disc.radius);
                let shape = match disc.shape {
                    DiscShape::Filled => CircleShape::filled(at, radius, colour(disc.colour)),
                    DiscShape::Ring { width } => CircleShape::stroke(
                        at,
                        radius,
                        EguiStroke::new(qymcad_math::single(width), colour(disc.colour)),
                    ),
                };
                ask.painter.add(Shape::Circle(shape));
            }
            LaidMark::Text(text) => caption(ask.painter, text, ask.words),
        }
    }
    path(ask.painter, &run, pen);
    fills.paint(ask.painter);
}

/// A RUN OF FILLS laid one after another, painted as one mesh where a mark of another kind comes, so the order of the
/// marks stays.
#[derive(Default)]
struct FillRun {
    mesh: Mesh,
}

impl FillRun {
    /// `fill` laid at the end of the run, tinted by its cover.
    fn add(&mut self, fill: &MarkFill) {
        let tint = colour(fill.colour).gamma_multiply(fill.cover.clamp(0.0, 1.0));
        let first = qymcad_value::count32(self.mesh.vertices.len());
        for corner in fill.corners {
            self.mesh.vertices.push(Vertex::untextured(qymcad_ui::pos_of(corner.at), tint));
        }
        self.mesh.indices.extend([first, first.saturating_add(1), first.saturating_add(2)]);
    }

    /// The run painted, and begun afresh.
    fn paint(&mut self, painter: &Painter) {
        if !self.mesh.is_empty() {
            painter.add(Shape::mesh(std::mem::take(&mut self.mesh)));
        }
    }
}

/// Paints a caption centred on its point, turned about its middle by its turn: a level caption by its centre, a turned
/// one by the corner the text turns about, put where the turned middle lands on its point. A person's own words stand
/// level by their bottom left corner on the point.
fn caption(painter: &Painter, text: &MarkText, words: &Words) {
    let said = words.say(&text.phrase);
    let ink = colour(text.colour);
    let points = match text.lettered {
        Lettered::Words => {
            let font = FontId::proportional(WORDS_SIZE);
            painter.text(qymcad_ui::pos_of(text.centre), Align2::LEFT_BOTTOM, said, font, ink);
            return;
        }
        Lettered::Number => {
            let font = FontId::monospace(NUMBER_SIZE);
            painter.text(qymcad_ui::pos_of(text.centre), Align2::LEFT_BOTTOM, said, font, ink);
            return;
        }
        Lettered::Caption { points } => points,
    };
    let font = FontId::proportional(qymcad_math::single(points));
    let angle = text.turn.to_radians();
    if angle.abs() < LEVEL_TURN {
        painter.text(qymcad_ui::pos_of(text.centre), Align2::CENTER_CENTER, said, font, ink);
        return;
    }
    let galley = painter.layout_no_wrap(said, font, ink);
    let half = galley.size() / 2.0;
    let turn = qymcad_math::single(angle);
    let (sin, cos) = turn.sin_cos();
    let corner = qymcad_ui::pos_of(text.centre) - egui::vec2(half.x * cos - half.y * sin, half.x * sin + half.y * cos);
    painter.add(TextShape::new(corner, galley, ink).with_angle(turn));
}

/// The colour, the cover and the width of a run of solid pieces.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pen {
    colour: Rgb,
    cover: f32,
    width: f64,
}

/// Whether `line` starts where the run ends.
fn joined(last: Pos2, line: &MarkLine) -> bool {
    let start = qymcad_ui::pos_of(line.from.at);
    f64::from(last.distance(start)) <= SAME_END
}

/// Paints a run of solid pieces as one open path.
fn path(painter: &Painter, run: &[Pos2], pen: Option<Pen>) {
    let Some(pen) = pen else { return };
    if run.len() < 2 {
        return;
    }
    let stroke = EguiStroke::new(qymcad_math::single(pen.width), colour(pen.colour).gamma_multiply(pen.cover));
    painter.add(Shape::Path(PathShape {
        points: run.to_vec(),
        closed: false,
        fill: Color32::TRANSPARENT,
        stroke: PathStroke::from(stroke),
    }));
}

/// Paints the dashes of a dashed piece: a dash and a gap of the dash's length alternate along its polyline, the first
/// a dash, the raster's own rule.
fn dashed(painter: &Painter, line: &MarkLine) {
    let MarkDash::Dashed { length, start } = line.dash else { return };
    let stroke = EguiStroke::new(qymcad_math::single(line.width), colour(line.colour).gamma_multiply(line.cover));
    let from = line.from.at;
    let to = line.to.at;
    let total = from.distance(to);
    if length <= 0.0 || total <= 0.0 {
        painter.line_segment([qymcad_ui::pos_of(from), qymcad_ui::pos_of(to)], stroke);
        return;
    }
    let run = to.since(from);
    let point = |t: f64| {
        let k = t / total;
        qymcad_ui::pos_of(from.moved(ScreenVec { x: run.x * k, y: run.y * k }))
    };
    let mut at = 0.0_f64;
    while at < total {
        let cell = ((start + at) / length).floor();
        let next = ((cell + 1.0) * length - start).min(total);
        if cell.rem_euclid(2.0) < 1.0 && next > at {
            painter.line_segment([point(at), point(next)], stroke);
        }
        if next <= at {
            break;
        }
        at = next;
    }
}

/// Paints a box of selection as it is drawn, in a sketch and in the 3D view alike: a window (drawn rightwards) solid
/// in the colour of a window, a crossing (drawn leftwards) dashed in the colour of a crossing, each over a faint wash
/// of its colour.
pub(crate) fn paint_box(painter: &Painter, palette: &Palette, frame: ScreenBox) {
    let r = qymcad_ui::rect_of(frame.rect());
    let line = match frame.rule() {
        BoxRule::Window => colour(palette.colour(Role::SelectWindow)),
        BoxRule::Crossing => colour(palette.colour(Role::SelectCross)),
    };
    painter.rect_filled(r, 0.0, line.gamma_multiply_u8(BOX_WASH));
    let stroke = EguiStroke::new(BOX_LINE, line);
    match frame.rule() {
        BoxRule::Window => {
            painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
        }
        BoxRule::Crossing => {
            let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
            painter.extend(Shape::dashed_line(&ring, stroke, BOX_DASH, BOX_GAP));
        }
    }
}
