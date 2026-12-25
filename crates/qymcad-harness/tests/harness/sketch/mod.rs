//! The sketch worked by hand through the window: each module a class of what a person does in an open sketch, checked
//! on the real program, its document read back through the session's read view.

mod arc_ways;
mod argues;
mod at_rest;
mod badges;
mod bar;
mod bar_said;
mod box_life;
pub(crate) mod card;
mod carried;
mod chain;
mod constrain;
mod constraints_selected;
mod corner_box;
mod corner_esc;
mod corner_two;
mod corners;
mod dim_box;
mod dim_clear;
mod dim_labels;
mod dim_pairs;
mod dims;
mod dragged;
mod edges;
mod extend;
mod held_rebuild;
pub(crate) mod kit;
mod level;
mod line;
mod measure;
mod menu;
mod mirror;
mod offset;
mod path_pattern;
mod pattern_ways;
mod patterns;
mod point_on_top;
mod polygon;
mod projection;
mod put_down;
mod rect;
mod refs;
mod reopen;
mod round_sign;
mod said;
mod same_twice;
mod selection;
mod shapes;
mod shown_sketches;
mod side_by_side;
mod sizes;
mod sweep;
mod text_font;
mod ties;
mod trim;
mod turn_view;
mod turned;
mod withdrawn;
mod words;

use qymcad_doc::{ConstraintKind, ConstraintRec, EntityKind, Id, RoundSize, SketchRec, ValueInput};
use qymcad_harness::Driver;
use qymcad_math::Point2;

/// A text of `words` laid at `at` of the sheet by the text tool, the tool put down by its own placing.
pub(crate) fn lay_text(driver: &mut Driver, words: &str, at: Point2) {
    let tool = driver.tool("sketch", qymcad_tool::code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    place_words(driver, words, at);
}

/// The text "OI" 10 mm high laid at `at` by the text tool, the tool put down: three loops, the outside and the hole of
/// the "O" and the "I".
pub(crate) fn lay_letters(driver: &mut Driver, at: Point2) {
    let tool = driver.tool("sketch", qymcad_tool::code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("height")), "10").expect("the height typed");
    place_words(driver, "OI", at);
}

/// `words` typed in the text tool in hand and placed at `at`, the tool put down.
fn place_words(driver: &mut Driver, words: &str, at: Point2) {
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("words")), words).expect("the words typed");
    driver.click_aim(&qymcad_tool::Aim::Sheet(at)).expect("the words placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
}

/// The switch "Note" of the text tool turned on: the words laid are a note, not geometry.
pub(crate) fn note_on() -> qymcad_tool::SwitchIs {
    qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(qymcad_tool::code!("note")), is: qymcad_tool::Lit::On }
}
/// The sketch open in the view.
pub(crate) fn open_sketch(driver: &mut Driver) -> Id<SketchRec> {
    driver.view().expect("the view").sketch.expect("a sketch open")
}

/// The ends of every line of the open sketch, in the order the sketch holds them.
pub(crate) fn line_ends(driver: &mut Driver) -> Vec<[Point2; 2]> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let at = |id| held.point_at(id).expect("an end held");
            held.entities
                .iter()
                .filter_map(|entity| match &entity.kind {
                    EntityKind::Line(line) => Some([at(line.start), at(line.end)]),
                    EntityKind::Arc(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
                .collect()
        })
        .expect("the program runs")
}

/// The words a frame painted with the size of their letters, the corner of their box and their turn, as painted.
#[derive(Debug)]
pub(crate) struct Painted {
    pub(crate) words: String,
    pub(crate) size: f32,
    pub(crate) left: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
    /// The turn of the words, radians: 0 level.
    pub(crate) angle: f32,
    /// The lines the words were laid in: more than one where they wrapped.
    pub(crate) lines: usize,
}

/// Every filled rectangle the last frame painted round `inside`: the frames of the boxes and panels it stands in.
pub(crate) fn frames_round(driver: &Driver, inside: egui::Rect) -> Vec<egui::Rect> {
    fn gather(shape: &egui::Shape, inside: egui::Rect, into: &mut Vec<egui::Rect>) {
        if let egui::Shape::Rect(rect) = shape {
            if rect.rect.contains_rect(inside) && rect.rect != inside {
                into.push(rect.rect);
            }
        } else if let egui::Shape::Vec(shapes) = shape {
            for inner in shapes {
                gather(inner, inside, into);
            }
        }
    }
    let mut found = Vec::new();
    for clipped in &driver.harness().seen().shapes {
        gather(&clipped.shape, inside, &mut found);
    }
    found
}

/// Every run of words the last frame painted.
pub(crate) fn painted(driver: &Driver) -> Vec<Painted> {
    fn gather(shape: &egui::Shape, into: &mut Vec<Painted>) {
        if let egui::Shape::Text(text) = shape {
            let size = text.galley.job.sections.first().map_or(0.0, |section| section.format.font_id.size);
            let bottom = text.pos.y + text.galley.size().y;
            into.push(Painted {
                words: text.galley.text().to_owned(),
                size,
                left: text.pos.x,
                right: text.pos.x + text.galley.size().x,
                bottom,
                angle: text.angle,
                lines: text.galley.rows.len(),
            });
        } else if let egui::Shape::Vec(shapes) = shape {
            for inner in shapes {
                gather(inner, into);
            }
        }
    }
    let mut found = Vec::new();
    for clipped in &driver.harness().seen().shapes {
        gather(&clipped.shape, &mut found);
    }
    found
}

/// The runs of words the last frame painted over the sheet: a panel beside the view may show the same words.
pub(crate) fn painted_on_sheet(driver: &mut Driver) -> Vec<Painted> {
    let view = driver.view().expect("the view").clear;
    let on_sheet = |run: &Painted| view.contains(qymcad_ui::screen_of(egui::pos2(run.left, run.bottom)));
    painted(driver).into_iter().filter(on_sheet).collect()
}

/// Every run of words the last frame painted, in the order painted.
pub(crate) fn words_drawn(driver: &Driver) -> Vec<String> {
    painted(driver).into_iter().map(|run| run.words).collect()
}

/// The dimensions of the open sketch that hold a round curve: the size each keeps (diameter or radius) and its
/// number as typed.
pub(crate) fn round_sizes(driver: &mut Driver) -> Vec<RoundHeld> {
    sizes_laid(driver, |_, laid| {
        let ConstraintKind::Diameter { size, .. } = &laid.constraint.kind else { return None };
        Some(RoundHeld { size: *size, number: laid.number })
    })
}

/// A dimension whose value is a number: the constraint holding it and the number.
pub(crate) struct SizeLaid<'s> {
    /// The constraint the dimension stands on.
    pub(crate) constraint: &'s ConstraintRec,
    /// Its number, as typed or measured.
    pub(crate) number: f64,
}

/// What `read` makes of every dimension of the open sketch whose value is a number, in the order laid.
pub(crate) fn sizes_laid<T>(
    driver: &mut Driver,
    mut read: impl FnMut(&SketchRec, SizeLaid<'_>) -> Option<T>,
) -> Vec<T> {
    let sketch = open_sketch(driver);
    let sizes = driver.harness().read(|program| {
        let held = program.doc().sketch(sketch).expect("the sketch held");
        let mut sizes = Vec::new();
        for constraint in held.constraints.iter() {
            if let Some(ValueInput::Literal(number)) = constraint.dimension().map(|dimension| dimension.value.input()) {
                sizes.extend(read(held, SizeLaid { constraint, number: *number }));
            }
        }
        sizes
    });
    sizes.expect("the program runs")
}

/// A dimension holding a round curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundHeld {
    /// The size it keeps.
    pub(crate) size: RoundSize,
    /// Its number.
    pub(crate) number: f64,
}

/// An arc of the open sketch as it stands.
pub(crate) struct ArcSeen {
    /// Its centre.
    pub(crate) centre: Point2,
    /// Its radius.
    pub(crate) radius: f64,
    /// Where it starts.
    pub(crate) start: Point2,
    /// Where it ends.
    pub(crate) end: Point2,
}

/// Every arc of the open sketch.
pub(crate) fn arcs(driver: &mut Driver) -> Vec<ArcSeen> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let at = |id| held.point_at(id).expect("a point held");
            held.entities
                .iter()
                .filter_map(|entity| match &entity.kind {
                    EntityKind::Arc(arc) => Some(ArcSeen {
                        centre: at(arc.centre),
                        radius: at(arc.centre).distance(at(arc.start)),
                        start: at(arc.start),
                        end: at(arc.end),
                    }),
                    EntityKind::Line(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
                .collect()
        })
        .expect("the program runs")
}

/// The radius of every arc of the open sketch.
pub(crate) fn arc_radii(driver: &mut Driver) -> Vec<f64> {
    arcs(driver).into_iter().map(|arc| arc.radius).collect()
}

/// How many curves the open sketch holds.
pub(crate) fn curve_count(driver: &mut Driver) -> usize {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.entities.len()))
        .flatten()
        .expect("the program runs")
}

/// Whether the bar of the tool in hand stands with Apply: a box of values open.
pub(crate) fn box_stands(driver: &Driver) -> bool {
    driver.harness().held(|held| held.ends() == qymcad_tool::Ends::ApplyCancel).unwrap_or_default()
}

/// A value as typed: a number, or the text of a formula.
fn input_text(input: &ValueInput) -> String {
    match input {
        ValueInput::Literal(number) => format!("{number}"),
        ValueInput::Formula(formula) => formula.text().to_owned(),
    }
}

/// THE INPUTS OF THE DIMENSIONS OF THE OPEN SKETCH, as typed: a number, or the text of a formula.
pub(crate) fn dimension_inputs(driver: &mut Driver) -> Vec<String> {
    let sketch = open_sketch(driver);
    let inputs = driver.harness().read(|read| {
        let held = read.doc().sketch(sketch).expect("the sketch");
        held.constraints.iter().filter_map(|c| Some(input_text(c.dimension()?.value.input()))).collect()
    });
    inputs.unwrap_or_default()
}

/// The input of the dimension the document names `name`, as typed: a number, or the text of a formula; `None` for a
/// name of no dimension.
pub(crate) fn named_input(driver: &Driver, name: &str) -> Option<String> {
    let input = driver.harness().read(|read| {
        let doc = read.doc();
        let named = doc.names().all().find(|named| named.name.as_str() == name)?;
        let qymcad_doc::ValueKey::Dimension(dimension) = named.key else { return None };
        let held = doc.sketch(dimension.sketch)?.constraints.get(dimension.constraint)?;
        Some(input_text(held.dimension()?.value.input()))
    });
    input.flatten()
}

/// The sketch tool `code` taken, the sheet clicked at each of `points`, then the tool put down.
fn clicked_through(driver: &mut Driver, code: qymcad_tool::Code, points: &[Point2]) {
    let tool = driver.tool("sketch", code).expect("the tool");
    driver.take(&tool).expect("taken");
    for at in points {
        driver.click_aim(&qymcad_tool::Aim::Sheet(*at)).expect("a node");
    }
    driver.put_down().expect("put down");
}

/// A chain of the line tool through `points`, then the tool put down.
pub(crate) fn chain(driver: &mut Driver, points: &[Point2]) {
    clicked_through(driver, qymcad_tool::code!("line"), points);
}

/// An open spline of the spline tool through the nodes `nodes`, then the tool put down.
pub(crate) fn spline(driver: &mut Driver, nodes: &[Point2]) {
    clicked_through(driver, qymcad_tool::code!("spline"), nodes);
}

/// Two pictures of the window, before and after something changed.
pub(crate) struct Shots<'a> {
    /// Before.
    pub(crate) before: &'a qymcad_raster::Picture,
    /// After.
    pub(crate) after: &'a qymcad_raster::Picture,
}

/// How many pixels of the room `clear` differ between two pictures of the window (one pixel a point).
pub(crate) fn changed_in(shots: &Shots<'_>, clear: qymcad_view::ScreenRect) -> usize {
    let Shots { before, after } = shots;
    let size = before.size();
    let mut changed = 0;
    for row in 0..size.height {
        for column in 0..size.width {
            let inside = (clear.min.x..clear.max.x).contains(&f64::from(column))
                && (clear.min.y..clear.max.y).contains(&f64::from(row));
            let pixel = qymcad_raster::PixelAt { column, row };
            if inside && before.at(pixel) != after.at(pixel) {
                changed += 1;
            }
        }
    }
    changed
}

/// How many pixels of the room `clear` light up when the pointer comes to rest at `at` from the corner of the window,
/// off the view, where the hover lights nothing.
pub(crate) fn lit_at_rest(driver: &mut Driver, at: egui::Pos2, clear: qymcad_view::ScreenRect) -> usize {
    driver.rest_over(egui::pos2(2.0, 2.0));
    driver.calm_frames();
    let before = driver.harness().window_picture().expect("a picture").picture;
    driver.rest_over(at);
    driver.calm_frames();
    let after = driver.harness().window_picture().expect("a picture").picture;
    changed_in(&Shots { before: &before, after: &after }, clear)
}

/// How many pixels of the window differ between the two shots within `reach` pixels of `at` (a point of the window,
/// one pixel a point: the harness draws at one pixel a point).
pub(crate) fn changed_near(shots: &Shots<'_>, at: egui::Pos2, reach: f64) -> usize {
    let size = shots.before.size();
    let mut changed = 0;
    for row in 0..size.height {
        if (f64::from(row) - f64::from(at.y)).abs() > reach {
            continue;
        }
        for column in 0..size.width {
            if (f64::from(column) - f64::from(at.x)).abs() > reach {
                continue;
            }
            let pixel = qymcad_raster::PixelAt { column, row };
            if shots.before.at(pixel) != shots.after.at(pixel) {
                changed += 1;
            }
        }
    }
    changed
}

/// A square band about a place of the window, pixels from it across or down, whichever is more: `0 ..= r` a square,
/// `4 ..= 6` the outline of the square of a point's snap mark (half size 5) and not the dot of a hover.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Band {
    /// The least.
    pub(crate) inner: f64,
    /// The most.
    pub(crate) outer: f64,
}

/// How many pixels in `band` about `at` (a point of the window, one pixel a point) the second shot paints in `colour`
/// over the first: a blend of at least half `colour` over what the first shot shows there, each channel within 24 of
/// the blend - the strokes of a mark, their smoothed rims and what stands under them aside.
pub(crate) fn painted_near(shots: &Shots<'_>, at: egui::Pos2, band: Band, colour: egui::Color32) -> usize {
    let size = shots.after.size();
    let mut count = 0;
    for row in 0..size.height {
        let down = (f64::from(row) - f64::from(at.y)).abs();
        if down > band.outer {
            continue;
        }
        for column in 0..size.width {
            let across = (f64::from(column) - f64::from(at.x)).abs();
            if across > band.outer || across.max(down) < band.inner {
                continue;
            }
            let pixel = qymcad_raster::PixelAt { column, row };
            if let (Some(under), Some(over)) = (shots.before.at(pixel), shots.after.at(pixel))
                && blended(Blend { under: [under.r, under.g, under.b], over: [over.r, over.g, over.b] }, colour)
            {
                count += 1;
            }
        }
    }
    count
}

/// A pixel before and after something was painted over it.
#[derive(Clone, Copy)]
struct Blend {
    under: [u8; 3],
    over: [u8; 3],
}

/// Whether `blend.over` is `colour` laid at least half over `blend.under`.
fn blended(blend: Blend, colour: egui::Color32) -> bool {
    let wanted = [colour.r(), colour.g(), colour.b()].map(f64::from);
    let under = blend.under.map(f64::from);
    let over = blend.over.map(f64::from);
    let Some(widest) = (0..3).max_by(|a, b| (wanted[*a] - under[*a]).abs().total_cmp(&(wanted[*b] - under[*b]).abs()))
    else {
        return false;
    };
    let span = wanted[widest] - under[widest];
    if span.abs() < 30.0 {
        return false;
    }
    let share = (over[widest] - under[widest]) / span;
    share >= 0.5 && (0..3).all(|c| (under[c] + share * (wanted[c] - under[c]) - over[c]).abs() <= 24.0)
}

/// The picture of the window with the pointer resting at `at`.
pub(crate) fn resting_at(driver: &mut Driver, at: egui::Pos2) -> qymcad_raster::Picture {
    driver.rest_over(at);
    driver.settle().expect("settled");
    driver.harness().window_picture().expect("a picture of the window").picture
}
