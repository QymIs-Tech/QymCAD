//! THE WAY A LINEAR PATTERN OF A SKETCH RUNS, set in its box: measured from the X axis, the Y axis or a line of the
//! sketch picked in it, turned by its angle, run the other way by its switch, and a grid by the second direction. A
//! row measured from a line turns with the line, lives through reopen, save, undo and a delete of its line, and a fresh
//! take with nothing selected takes what it copies first.

use qymcad_doc::{PatternKind, RowFrom};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, Lit, ModeIs, ModeKey, SlotKey, SwitchIs, SwitchKey, code};

use super::line_ends;
use crate::start;

/// Where the source of the fixture starts: the picked line from (10, 5) to (30, 25).
const SOURCE_START: Point2 = Point2 { x: 10.0, y: 5.0 };

/// The spacing every case types.
const SPACING: f64 = 10.0;

/// How near a copy stands to where it is due: the solve holds an image within 1e-6 mm.
const NEAR: f64 = 1e-6;

/// What a direction is measured from, as its box offers it.
#[derive(Clone, Copy, Debug)]
enum Measured {
    /// The sketch's X axis.
    AxisX,
    /// The sketch's Y axis.
    AxisY,
    /// The upright line of the fixture, from (0, -20) to (0, 20), picked in the sketch.
    Upright,
}

/// Which way a direction runs.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// As measured.
    Along,
    /// Its switch on.
    Flipped,
}

/// Whether the second direction is on.
#[derive(Clone, Copy, Debug)]
enum Grid {
    /// A row.
    Row,
    /// A grid of two by two, the second direction square to the X axis.
    TwoByTwo,
}

/// One case of the table.
#[derive(Clone, Copy, Debug)]
struct Case {
    from: Measured,
    angle: f64,
    way: Way,
    grid: Grid,
}

impl Case {
    /// The step of the first direction the case lays.
    fn step(self) -> Vec2 {
        let base = match self.from {
            Measured::AxisX => 0.0,
            Measured::AxisY | Measured::Upright => 90.0,
        };
        let along = Vec2::at_heading(Angle::degrees(base + self.angle)) * SPACING;
        match self.way {
            Way::Along => along,
            Way::Flipped => -along,
        }
    }

    /// Where the copies of the source start, the source left out.
    fn due(self) -> Vec<Point2> {
        let first = self.step();
        match self.grid {
            Grid::Row => vec![SOURCE_START + first],
            Grid::TwoByTwo => {
                let second = Vec2 { x: 0.0, y: SPACING };
                vec![SOURCE_START + first, SOURCE_START + second, SOURCE_START + first + second]
            }
        }
    }
}

/// Takes the linear pattern with the line of the fixture picked and sets its box by `case`; nothing laid yet.
fn set(driver: &mut Driver, case: Case) {
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    let field = |name: &str| FieldKey::new(name).expect("a field code");
    let from = ModeKey::new("from").expect("a mode code");
    let choice = match case.from {
        Measured::AxisX => "x",
        Measured::AxisY => "y",
        Measured::Upright => "line",
    };
    driver
        .set_mode(&ModeIs { group: from, choice: ChoiceKey::new(choice).expect("a choice code") })
        .expect("what the direction is measured from");
    if let Measured::Upright = case.from {
        driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 12.0 })).expect("the upright line picked");
    }
    driver.type_field(&field("count"), "2").expect("the count");
    driver.type_field(&field("spacing"), &SPACING.to_string()).expect("the spacing");
    driver.type_field(&field("angle"), &case.angle.to_string()).expect("the angle");
    if let Way::Flipped = case.way {
        let flip = SwitchKey::new("flip").expect("a switch code");
        driver.set_switch(&SwitchIs { key: flip, is: Lit::On }).expect("the way flipped");
    }
    if let Grid::TwoByTwo = case.grid {
        let second = SwitchKey::new("second-direction").expect("a switch code");
        driver.set_switch(&SwitchIs { key: second, is: Lit::On }).expect("the second direction on");
        driver.type_field(&field("second-count"), "2").expect("the second count");
        driver.type_field(&field("second-spacing"), &SPACING.to_string()).expect("the second spacing");
    }
}

/// Where the copies of the source start: every line of the sketch running as the source does, but the source.
fn copies(driver: &mut Driver) -> Vec<Point2> {
    let along = |[from, to]: [Point2; 2]| (to - from).cross(Vec2 { x: 1.0, y: 1.0 }).abs() < NEAR;
    line_ends(driver)
        .into_iter()
        .filter(|ends| along(*ends))
        .map(|[from, _]| from)
        .filter(|from| from.distance(SOURCE_START) > NEAR)
        .collect()
}

/// Whether the copies `found` start where `case` puts them, in any order.
fn as_due(found: &[Point2], case: Case) -> bool {
    let due = case.due();
    found.len() == due.len() && due.iter().all(|d| found.iter().any(|f| f.distance(*d) < NEAR))
}

/// EVERY WAY OF A ROW LAYS ITS COPIES WHERE IT POINTS: a table over what the direction is measured from (the X axis,
/// the Y axis, a line picked in the sketch), its angle, its way and the second direction. Red before: the box had
/// a step along X and a step along Y only, no reference, angle or way.
#[test]
fn every_way_of_a_linear_pattern_lays_its_copies_where_it_points() {
    let cases = [
        Case { from: Measured::AxisX, angle: 0.0, way: Way::Along, grid: Grid::Row },
        Case { from: Measured::AxisX, angle: 30.0, way: Way::Along, grid: Grid::Row },
        Case { from: Measured::AxisX, angle: 30.0, way: Way::Flipped, grid: Grid::Row },
        Case { from: Measured::AxisY, angle: 0.0, way: Way::Along, grid: Grid::Row },
        Case { from: Measured::AxisY, angle: -45.0, way: Way::Flipped, grid: Grid::Row },
        Case { from: Measured::Upright, angle: 30.0, way: Way::Along, grid: Grid::Row },
        Case { from: Measured::Upright, angle: 0.0, way: Way::Flipped, grid: Grid::Row },
        Case { from: Measured::AxisX, angle: 0.0, way: Way::Along, grid: Grid::TwoByTwo },
        Case { from: Measured::Upright, angle: -90.0, way: Way::Flipped, grid: Grid::TwoByTwo },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start("pattern-way");
        Fixture::LineAndAxisPicked.build(&mut driver).expect("the line picked");
        set(&mut driver, case);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let found = copies(&mut driver);
        driver.quit();
        if !as_due(&found, case) {
            faults.push(format!("{case:?}: copies start at {found:?}, due at {:?}", case.due()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether, of the lines but the upright one, one is the source ending near `end` and the other its copy one spacing
/// along the source as it runs now.
fn copy_follows(lines: &[[Point2; 2]], end: Point2) -> bool {
    let upright = |[from, to]: &[Point2; 2]| (from.x.abs() < NEAR) && (to.x.abs() < NEAR);
    let led: Vec<[Point2; 2]> = lines.iter().filter(|line| !upright(line)).copied().collect();
    let &[one, other] = led.as_slice() else { return false };
    let follows = |[start, stop]: [Point2; 2], [copy_start, copy_stop]: [Point2; 2]| {
        let Some(unit) = (stop - start).unit() else { return false };
        let step = unit.get() * SPACING;
        stop.distance(end) < LED && copy_start.distance(start + step) < NEAR && copy_stop.distance(stop + step) < NEAR
    };
    follows(one, other) || follows(other, one)
}

/// How near the led end of the source stands to where the pointer let it go: the solve moves the whole free line
/// with its end, 2.1 mm off the place at most over the three leads measured; the copy stands 10 off it.
const LED: f64 = 3.0;

/// A ROW MEASURED FROM A LINE TURNS WITH THE LINE: the source patterned along itself (the line from (10, 5) to
/// (30, 25) picked as its own direction), its end led to three places one after another - after every lead the copy
/// stands one spacing along the line as it now runs, wherever the solve put the whole line. Red before: a row ran
/// along the axes alone.
#[test]
fn a_row_measured_from_a_line_turns_with_the_line() {
    let mut driver = start("pattern-turns-with-line");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("the line picked");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    let from = ModeKey::new("from").expect("a mode code");
    driver
        .set_mode(&ModeIs { group: from, choice: ChoiceKey::new("line").expect("a choice code") })
        .expect("measured from a line");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 15.0 })).expect("the source picked as the direction");
    driver.type_field(&FieldKey::new("count").expect("a field code"), "2").expect("the count");
    driver.type_field(&FieldKey::new("spacing").expect("a field code"), &SPACING.to_string()).expect("the spacing");
    driver.type_field(&FieldKey::new("angle").expect("a field code"), "0").expect("the angle");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let ends = [
        Point2 { x: 30.0, y: 25.0 },
        Point2 { x: 35.0, y: 5.0 },
        Point2 { x: 10.0, y: 30.0 },
        Point2 { x: -10.0, y: 15.0 },
    ];
    let mut faults = Vec::new();
    for pair in ends.windows(2) {
        let &[was, now] = pair else { continue };
        let from = driver.aim(&Aim::Sheet(was)).expect("on screen");
        let to = driver.aim(&Aim::Sheet(now)).expect("on screen");
        driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the end led");
        driver.settle().expect("settled");
        let lines = line_ends(&mut driver);
        if !copy_follows(&lines, now) {
            faults.push(format!("after the end led to {now:?} the copy stands off the source: {lines:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the first row of the one linear pattern of the open sketch is measured from, and the starts of the lines
/// running as the source does, the source left out.
struct Standing {
    from: Option<RowFrom>,
    copies: Vec<Point2>,
}

/// The pattern of the open sketch as it stands.
fn standing(driver: &mut Driver) -> Standing {
    let sketch = super::open_sketch(driver);
    let from = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.patterns.iter().find_map(|p| match &p.kind {
                PatternKind::Linear(linear) => Some(linear.first.direction.from),
                PatternKind::Circular(_) | PatternKind::Path(_) | PatternKind::Mirror(_) => None,
            })
        })
        .flatten();
    Standing { from, copies: copies(driver) }
}

/// Lays the source along the upright line, 2 copies 10 apart: the copy 10 up.
fn laid_along_the_upright(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    let from = ModeKey::new("from").expect("a mode code");
    driver
        .set_mode(&ModeIs { group: from, choice: ChoiceKey::new("line").expect("a choice code") })
        .expect("measured from a line");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 12.0 })).expect("the upright line picked");
    driver.type_field(&FieldKey::new("count").expect("a field code"), "2").expect("the count");
    driver.type_field(&FieldKey::new("spacing").expect("a field code"), "10").expect("the spacing");
    driver.type_field(&FieldKey::new("angle").expect("a field code"), "0").expect("the angle");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
}

/// Whether the copies start at `due`, in any order.
fn copies_at(standing: &Standing, due: &[Point2]) -> bool {
    standing.copies.len() == due.len() && due.iter().all(|d| standing.copies.iter().any(|c| c.distance(*d) < NEAR))
}

/// A ROW MEASURED FROM A LINE LIVES THROUGH REOPEN, SAVE, DELETE AND UNDO: the source laid along the upright line;
/// a copy double-clicked and 3 typed for the count - two copies 10 and 20 up; saved and opened - the row still
/// measured from the line; the upright line deleted - the row measured from the X axis instead, its copies where they
/// stood; Ctrl+Z - the row on the line again. Red before: a row ran along the axes alone.
#[test]
fn a_row_measured_from_a_line_lives_through_reopen_save_delete_and_undo() {
    let up = |by: f64| Point2 { x: SOURCE_START.x, y: SOURCE_START.y + by };
    let mut driver = start("pattern-line-lives");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("the line picked");
    laid_along_the_upright(&mut driver);
    let mut faults = Vec::new();
    let copy = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 25.0 })).expect("the copy on screen");
    driver.double_click(copy).expect("the copy double-clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::new("count").expect("a field code"), "3").expect("the count");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let reopened = standing(&mut driver);
    if !copies_at(&reopened, &[up(10.0), up(20.0)]) {
        faults.push(format!("reopened with 3: copies at {:?}", reopened.copies));
    }
    let sketch = super::open_sketch(&mut driver);
    let file = driver.home().file("row.qcad");
    driver.save_as(&file).expect("saved");
    driver.settle().expect("written");
    driver.open(&file).expect("opened");
    driver.settle().expect("read");
    // a project opens out of every sketch: the sketch is opened again as a person opens it, by its row
    driver.open_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch opened again");
    driver.settle().expect("settled");
    let opened = standing(&mut driver);
    if !matches!(opened.from, Some(RowFrom::Line(_))) || !copies_at(&opened, &[up(10.0), up(20.0)]) {
        faults.push(format!("opened again: from {:?}, copies at {:?}", opened.from, opened.copies));
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: -15.0 })).expect("the upright line clicked");
    driver.key(egui::Key::Delete).expect("deleted");
    driver.settle().expect("settled");
    let deleted = standing(&mut driver);
    if deleted.from != Some(RowFrom::AxisX) || !copies_at(&deleted, &[up(10.0), up(20.0)]) {
        faults.push(format!("the line deleted: from {:?}, copies at {:?}", deleted.from, deleted.copies));
    }
    driver.undo().expect("undone");
    driver.settle().expect("settled");
    let undone = standing(&mut driver);
    if !matches!(undone.from, Some(RowFrom::Line(_))) {
        faults.push(format!("the delete undone: from {:?}", undone.from));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FRESH TAKE ON A LINE TAKES WHAT IT COPIES FIRST: the source laid along the upright line, the pattern taken again
/// with nothing selected - it opens measured from a line, as its last use left it - and the upright line clicked: the
/// line is what it copies, not its direction, as the tool asks first for what to copy.
#[test]
fn a_fresh_take_measured_from_a_line_takes_what_it_copies_first() {
    let mut driver = start("pattern-line-fresh");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("the line picked");
    laid_along_the_upright(&mut driver);
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken again");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: -15.0 })).expect("the upright line clicked");
    driver.settle().expect("settled");
    let source = SlotKey::new("source").expect("a slot code");
    let line = SlotKey::new("line").expect("a slot code");
    let held = driver
        .harness()
        .held(|tool| [tool.state.values(&source).len(), tool.state.values(&line).len()])
        .unwrap_or_default();
    driver.quit();
    assert_eq!(held, [1, 0], "what the click went into: [copied, direction]");
}
