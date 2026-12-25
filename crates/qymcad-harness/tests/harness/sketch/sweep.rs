//! A SWEEP OVER THE SKETCH: every scene built by hand, then a point of it dragged, and what must hold before and
//! after - the numbers (finite places, no reference to a record that is gone, the freedom counted and every part
//! solved, a sketch held whole not following the pointer, a free one coming nearer it), the marks (nothing argues or
//! repeats where nothing should) and the sheet (a badge by the geometry it holds, no two equal badges on one spot, a
//! figure showing no badge of its own sides, no caption of a dimension over a point).
//!
//! One scene serves every check, so the marks are judged on the very sketch the numbers were read from.

use std::collections::BTreeSet;

use qymcad_doc::{ConstraintKind, ConstraintRec, DimMode, Id, SketchPointRec, SketchRec};
use qymcad_harness::{Button, DragPath, Driver, ToolUse, Typed};
use qymcad_math::Point2;
use qymcad_ops::{ConstraintStanding, FreedomAnswer, SketchStandings, sketch_freedom, sketch_standings};
use qymcad_pick::{ElementRole, HitShape, LabelBox, ScreenSegment, Showing};
use qymcad_tool::{Aim, ChoiceKey, Code, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};
use qymcad_view::ScreenPoint;

use super::kit::{empty_sketch, held_sketch};
use super::open_sketch;

/// One step of building a scene, as a person makes it.
enum Build {
    /// A drawing tool laid by its clicks and put down.
    Drawn { tool: Code, clicks: Vec<Point2> },
    /// A tool given its clicks and one number, applied by Enter.
    Typed { tool: Code, clicks: Vec<Point2>, field: Code, value: f64 },
    /// A tool given a tick, its clicks and one number, applied by Enter.
    Ticked { tool: Code, switch: Code, clicks: Vec<Point2>, field: Code, value: f64 },
    /// A drawing tool laid by its clicks in a mode of its bar.
    InMode { tool: Code, mode: Code, choice: Code, clicks: Vec<Point2> },
    /// The curves under `picks` selected, then the command `command` run.
    Tie { command: Code, picks: Vec<Point2> },
}

/// What the marks of a scene are meant to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meant {
    /// Nothing argues and nothing repeats.
    Clean,
    /// The last dimension measures what the others hold already: the tool lays it as a reference, and nothing argues or
    /// repeats after it (the released scene pushed it driving and wanted it marked repeated; by hand the released tool
    /// laid it as a reference too, `auto_driven`).
    LastIsReference,
}

/// A scene of the sweep: how it is built, the point dragged and where to, what its marks mean.
struct Scene {
    name: &'static str,
    build: Vec<Build>,
    /// The drawn point nearest this place is pressed.
    press: Point2,
    /// And led here.
    to: Point2,
    meant: Meant,
    /// Whether the scene is a figure whose own equal sides show no badge.
    badges: Badges,
}

/// What badges a scene may show of its sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Badges {
    /// Whatever its constraints show.
    Plain,
    /// A figure: its sides held equal by the figure show no badge of that, as the sides of a rectangle show none.
    FigureSides,
}

/// Where a dimension is laid: on what stands at `on`, its label put at `label`.
#[derive(Clone, Copy)]
struct DimAt {
    on: Point2,
    label: Point2,
}

/// A dimension laid where `at` says, the value typed.
fn dim(at: DimAt, value: f64) -> Build {
    Build::Typed { tool: code!("dim"), clicks: vec![at.on, at.label], field: code!("value"), value }
}

/// Every scene of the released sweep that a hand can build. The scene `12-conflicting-dimensions` (two lengths for one
/// side) is not here: the dimension tool lays the second one as a reference, so no hand makes the conflict.
#[expect(clippy::too_many_lines, reason = "one table: a row per scene of the released sweep")]
fn scenes() -> Vec<Scene> {
    let rect = |from: Point2, to: Point2| Build::Drawn { tool: code!("rect"), clicks: vec![from, to] };
    let clean = Meant::Clean;
    vec![
        Scene {
            name: "01-rect-free",
            build: vec![rect(Point2 { x: -30.0, y: -20.0 }, Point2 { x: 30.0, y: 20.0 })],
            press: Point2 { x: 30.0, y: 20.0 },
            to: Point2 { x: 45.0, y: 34.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "02-rect-fully-dimensioned",
            build: vec![
                rect(Point2 { x: 0.0, y: 0.0 }, Point2 { x: 40.0, y: 25.0 }),
                dim(DimAt { on: Point2 { x: 20.0, y: 0.0 }, label: Point2 { x: 20.0, y: -8.0 } }, 40.0),
                dim(DimAt { on: Point2 { x: 40.0, y: 12.5 }, label: Point2 { x: 48.0, y: 12.5 } }, 25.0),
            ],
            press: Point2 { x: 40.0, y: 25.0 },
            to: Point2 { x: 80.0, y: 60.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "03-fillet-corner",
            build: vec![
                rect(Point2 { x: -25.0, y: -16.0 }, Point2 { x: 25.0, y: 16.0 }),
                Build::Ticked {
                    tool: code!("corner"),
                    switch: code!("all-corners"),
                    clicks: vec![Point2 { x: 0.0, y: -16.0 }],
                    field: code!("radius"),
                    value: 6.0,
                },
            ],
            press: Point2 { x: -25.0, y: -16.0 },
            to: Point2 { x: -34.0, y: -22.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "04-circle-with-radius",
            build: vec![Build::Drawn {
                tool: code!("circle"),
                clicks: vec![Point2 { x: 10.0, y: 5.0 }, Point2 { x: 22.0, y: 5.0 }],
            }],
            press: Point2 { x: 10.0, y: 5.0 },
            to: Point2 { x: 25.0, y: 18.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "05-slot",
            build: vec![Build::Drawn {
                tool: code!("slot"),
                clicks: vec![Point2 { x: -18.0, y: 0.0 }, Point2 { x: 18.0, y: 0.0 }, Point2 { x: 0.0, y: 7.0 }],
            }],
            press: Point2 { x: 18.0, y: 0.0 },
            to: Point2 { x: 30.0, y: 9.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "06-polygon",
            build: vec![Build::Typed {
                tool: code!("polygon"),
                clicks: vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }],
                field: code!("count"),
                value: 6.0,
            }],
            press: Point2 { x: 20.0, y: 0.0 },
            to: Point2 { x: 28.0, y: 8.0 },
            meant: clean,
            badges: Badges::FigureSides,
        },
        Scene {
            // turned: the leader of the radius goes into a gap at any turn, not only with the first corner to the right
            name: "06b-polygon-rotated",
            build: vec![Build::Typed {
                tool: code!("polygon"),
                clicks: vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 14.0, y: 14.0 }],
                field: code!("count"),
                value: 5.0,
            }],
            press: Point2 { x: 14.0, y: 14.0 },
            to: Point2 { x: 22.0, y: 16.0 },
            meant: clean,
            badges: Badges::FigureSides,
        },
        Scene {
            // the centre away from the origin: a press at (0, 0) would take the origin, which does not move
            name: "07-ellipse",
            build: vec![Build::Drawn {
                tool: code!("ellipse"),
                clicks: vec![Point2 { x: 14.0, y: 8.0 }, Point2 { x: 38.0, y: 8.0 }, Point2 { x: 14.0, y: 20.0 }],
            }],
            press: Point2 { x: 14.0, y: 8.0 },
            to: Point2 { x: 26.0, y: 18.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "08-arc-and-lines",
            build: vec![
                Build::Drawn {
                    tool: code!("line"),
                    clicks: vec![Point2 { x: -30.0, y: -10.0 }, Point2 { x: 0.0, y: -10.0 }],
                },
                Build::InMode {
                    tool: code!("arc"),
                    mode: code!("mode"),
                    choice: code!("centre"),
                    clicks: vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: -10.0 }, Point2 { x: 10.0, y: 0.0 }],
                },
                Build::Drawn {
                    tool: code!("line"),
                    clicks: vec![Point2 { x: 10.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 }],
                },
            ],
            press: Point2 { x: -30.0, y: -10.0 },
            to: Point2 { x: -40.0, y: -18.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            // the second line leans, so the ties laid while drawing make no upright the square would repeat
            name: "09-perpendicular-and-equal",
            build: vec![
                Build::Drawn {
                    tool: code!("line"),
                    clicks: vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 }, Point2 { x: 33.0, y: 20.0 }],
                },
                Build::Tie {
                    command: code!("con-perpendicular"),
                    picks: vec![Point2 { x: 15.0, y: 0.0 }, Point2 { x: 31.5, y: 10.0 }],
                },
                Build::Tie {
                    command: code!("con-equal"),
                    picks: vec![Point2 { x: 15.0, y: 0.0 }, Point2 { x: 32.25, y: 15.0 }],
                },
            ],
            press: Point2 { x: 30.0, y: 30.0 },
            to: Point2 { x: 44.0, y: 30.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "10-two-rects-mirrored",
            build: vec![
                rect(Point2 { x: 6.0, y: -10.0 }, Point2 { x: 26.0, y: 10.0 }),
                rect(Point2 { x: -26.0, y: -10.0 }, Point2 { x: -6.0, y: 10.0 }),
            ],
            press: Point2 { x: 26.0, y: 10.0 },
            to: Point2 { x: 36.0, y: 18.0 },
            meant: clean,
            badges: Badges::Plain,
        },
        Scene {
            name: "11-redundant-dimension",
            build: vec![
                rect(Point2 { x: 0.0, y: 0.0 }, Point2 { x: 40.0, y: 25.0 }),
                dim(DimAt { on: Point2 { x: 20.0, y: 0.0 }, label: Point2 { x: 20.0, y: -8.0 } }, 40.0),
                dim(DimAt { on: Point2 { x: 40.0, y: 12.5 }, label: Point2 { x: 48.0, y: 12.5 } }, 25.0),
                // the same width along the top, held already by the rectangle
                dim(DimAt { on: Point2 { x: 20.0, y: 25.0 }, label: Point2 { x: 20.0, y: 33.0 } }, 40.0),
            ],
            press: Point2 { x: 40.0, y: 25.0 },
            to: Point2 { x: 60.0, y: 40.0 },
            meant: Meant::LastIsReference,
            badges: Badges::Plain,
        },
    ]
}

/// Builds `step` in the open sketch.
fn build(driver: &mut Driver, step: &Build) -> Result<(), String> {
    let sheet = |clicks: &[Point2]| clicks.iter().map(|p| Aim::Sheet(*p)).collect::<Vec<Aim>>();
    let tool = |driver: &Driver, code: &Code| driver.tool("sketch", code.clone()).map_err(|e| format!("{e}"));
    let used = match step {
        Build::Drawn { tool: code, clicks } => {
            let id = tool(&*driver, code)?;
            driver.use_tool(&ToolUse::drawn(id, sheet(clicks)))
        }
        Build::Typed { tool: code, clicks, field, value } => {
            let id = tool(&*driver, code)?;
            driver.use_tool(&ToolUse::of(id, sheet(clicks), vec![Typed::number(field.clone(), *value)]))
        }
        Build::Ticked { tool: code, switch, clicks, field, value } => {
            let id = tool(&*driver, code)?;
            let switches = vec![SwitchIs { key: SwitchKey::of(switch.clone()), is: Lit::On }];
            let values = vec![Typed::number(field.clone(), *value)];
            driver.use_tool(&ToolUse { switches, ..ToolUse::of(id, sheet(clicks), values) })
        }
        Build::InMode { tool: code, mode, choice, clicks } => {
            let id = tool(&*driver, code)?;
            let modes = vec![ModeIs { group: ModeKey::of(mode.clone()), choice: ChoiceKey::of(choice.clone()) }];
            driver.use_tool(&ToolUse { modes, ..ToolUse::drawn(id, sheet(clicks)) })
        }
        Build::Tie { command, picks } => {
            driver.select(&sheet(picks)).and_then(|()| driver.run_named("sketch", command.clone()))
        }
    };
    used.map_err(|e| format!("{e}"))?;
    driver.settle().map_err(|e| format!("{e}"))?;
    driver.clear_selection().map_err(|e| format!("{e}"))
}

/// What the solve judged of the open sketch, and what the audit of the document found.
pub(super) struct Judged {
    pub(super) sketch: SketchRec,
    /// The freedom left; `None` when no solve answered.
    pub(super) free: Option<u32>,
    pub(super) redundant_rows: u32,
    pub(super) unsolved: u32,
    pub(super) conflicts: BTreeSet<Id<ConstraintRec>>,
    pub(super) repeated: BTreeSet<Id<ConstraintRec>>,
    pub(super) audit: usize,
}

/// The sketch open and what its rows say of it.
pub(super) fn judged(driver: &mut Driver) -> Judged {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let rec = read.doc().sketch(sketch).cloned().expect("the sketch held");
            let evaluation = &read.head().evaluation;
            let trials = read.trials();
            let mut out = Judged {
                sketch: rec.clone(),
                free: None,
                redundant_rows: 0,
                unsolved: 0,
                conflicts: BTreeSet::new(),
                repeated: BTreeSet::new(),
                audit: read.state().doc.audit().len(),
            };
            if let FreedomAnswer::Counted(counted) = sketch_freedom(&rec, evaluation, &trials) {
                out.free = Some(counted.free);
                out.redundant_rows = counted.redundant;
                out.unsolved = counted.unsolved;
            }
            if let SketchStandings::Judged(standings) = sketch_standings(&rec, evaluation, &trials) {
                for one in standings.iter() {
                    match one.standing {
                        ConstraintStanding::Conflict => out.conflicts.insert(one.constraint),
                        ConstraintStanding::Redundant => out.repeated.insert(one.constraint),
                        ConstraintStanding::Holds => false,
                    };
                }
            }
            out
        })
        .expect("the program runs")
}

/// WHAT MUST HOLD ALWAYS, before the drag and after it.
fn invariants(scene: &Scene, when: &str, judged: &Judged, faults: &mut Vec<String>) {
    let name = scene.name;
    if judged.sketch.points.iter().any(|p| !p.at.x.is_finite() || !p.at.y.is_finite()) {
        faults.push(format!("{name} ({when}): a point stands at no number"));
    }
    // a constraint on a point that is gone draws nothing and feeds the solve rubbish: the audit names it
    if judged.audit > 0 {
        faults.push(format!("{name} ({when}): the audit of the document finds {} faults", judged.audit));
    }
    if judged.free.is_none() {
        faults.push(format!("{name} ({when}): the freedom of the sketch was not counted"));
    }
    if judged.unsolved > 0 {
        faults.push(format!("{name} ({when}): {} parts of the sketch are left unsolved", judged.unsolved));
    }
}

/// A drawn point a press takes, and where it stands.
struct Pressed {
    id: Id<SketchPointRec>,
    at: Point2,
}

/// The drawn point of `sketch` nearest `to`, the points of its frame left out: a press there takes it.
fn nearest_point(sketch: &SketchRec, to: Point2) -> Option<Pressed> {
    sketch
        .points
        .iter()
        .filter(|p| !sketch.frame.holds(p.id))
        .min_by(|a, b| a.at.distance(to).total_cmp(&b.at.distance(to)))
        .map(|p| Pressed { id: p.id, at: p.at })
}

/// Where a point of the sheet stands on the screen.
fn screen(driver: &mut Driver, at: Point2) -> Option<ScreenPoint> {
    driver.sheet_on_screen(at).ok().flatten().map(|p| ScreenPoint { x: f64::from(p.x), y: f64::from(p.y) })
}

/// Whether `p` stands inside the turned box of a caption.
pub(super) fn inside(label: &LabelBox, p: ScreenPoint) -> bool {
    let turn = label.turn.to_radians();
    let dx = p.x - label.centre.x;
    let dy = p.y - label.centre.y;
    let along = dx * turn.cos() + dy * turn.sin();
    let across = -dx * turn.sin() + dy * turn.cos();
    along.abs() <= label.size.x / 2.0 && across.abs() <= label.size.y / 2.0
}

/// A badge shown on the sheet: its constraint, its kind and the middle of its square.
struct BadgeSeen {
    constraint: Id<ConstraintRec>,
    kind: std::mem::Discriminant<ConstraintKind>,
    middle: ScreenPoint,
}

/// How far a badge may stand from the geometry it holds, in points: the spread of the badges about one spot plus the
/// offset of the first. The five equal badges laid in a row in empty space that started the check stood past 70.
const BADGE_REACH: f64 = 60.0;

/// Two badges of one kind nearer than this, in points, are drawn on top of each other.
const ONE_SPOT: f64 = 6.0;

/// THE SHEET: every badge by the geometry it holds, no two equal badges on one spot, no badge of a figure's own equal
/// sides, no caption of a dimension over a point of the sketch.
fn sheet(driver: &mut Driver, scene: &Scene, sketch: &SketchRec, faults: &mut Vec<String>) {
    let name = scene.name;
    let elements = driver.harness().laid_over();
    let mut badges = Vec::new();
    for element in elements.iter().filter(|e| e.shown == Showing::Shown) {
        let ElementRole::Badge(constraint) = element.role else { continue };
        let middle = match &element.shape {
            HitShape::Dot(p) => *p,
            HitShape::Box(rect) => rect.centre(),
            HitShape::Segment(_) | HitShape::Polyline(_) | HitShape::Label(_) => continue,
        };
        let Some(record) = sketch.constraints.get(constraint) else {
            faults.push(format!("{name}: a badge of constraint {constraint:?}, which the sketch does not hold"));
            continue;
        };
        badges.push(BadgeSeen { constraint, kind: std::mem::discriminant(&record.kind), middle });
    }
    for badge in &badges {
        let mut ties = Vec::new();
        if let Some(record) = sketch.constraints.get(badge.constraint) {
            record.kind.each_point(&mut |p| ties.push(p));
        }
        let mut on = Vec::new();
        for point in ties {
            if let Some(place) = sketch.point_at(point)
                && let Some(seen) = screen(driver, place)
            {
                on.push(seen);
            }
        }
        // the measure goes to the pieces between the points held: a level badge stands over the middle of a side,
        // half a side from either end
        let near = on
            .iter()
            .enumerate()
            .flat_map(|(i, a)| on[i..].iter().map(|b| ScreenSegment { from: *a, to: *b }.distance_to(badge.middle)))
            .fold(f64::INFINITY, f64::min);
        if near.is_finite() && near > BADGE_REACH {
            let held = badge.constraint;
            faults.push(format!("{name}: the badge of {held:?} stands {near:.0} points from what it holds"));
        }
    }
    for (i, a) in badges.iter().enumerate() {
        for b in &badges[i + 1..] {
            if a.kind == b.kind && a.middle.distance(b.middle) < ONE_SPOT {
                faults.push(format!("{name}: two equal badges on one spot ({:?}, {:?})", a.constraint, b.constraint));
            }
        }
    }
    if scene.badges == Badges::FigureSides {
        let equal = |b: &&BadgeSeen| {
            sketch.constraints.get(b.constraint).is_some_and(|c| matches!(c.kind, ConstraintKind::Equal { .. }))
        };
        let shown = badges.iter().filter(equal).count();
        if shown > 0 {
            faults.push(format!("{name}: a figure shows {shown} badges of its own equal sides"));
        }
    }
    let mut points = Vec::new();
    for p in sketch.points.iter() {
        if let Some(seen) = screen(driver, p.at) {
            points.push(seen);
        }
    }
    for element in elements.iter().filter(|e| e.shown == Showing::Shown) {
        let ElementRole::Dimension(constraint) = element.role else { continue };
        let HitShape::Label(label) = &element.shape else { continue };
        // a caption is a box of text, not a point: "R20.0" fourteen points from a corner covers it all the same
        if points.iter().any(|p| inside(label, *p)) {
            faults.push(format!("{name}: the caption of {constraint:?} covers a point of the sketch"));
        }
    }
}

/// THE MARKS: nothing argues and nothing repeats; the scene that measures a held width again holds it as a reference.
fn marks(scene: &Scene, judged: &Judged, faults: &mut Vec<String>) {
    let name = scene.name;
    if !judged.conflicts.is_empty() {
        faults.push(format!("{name}: {} constraints marked arguing where nothing argues", judged.conflicts.len()));
    }
    if !judged.repeated.is_empty() {
        faults.push(format!("{name}: {} constraints marked repeated: {:?}", judged.repeated.len(), judged.repeated));
    }
    let references =
        judged.sketch.constraints.iter().filter(|c| c.dimension().is_some_and(|d| d.mode == DimMode::Driven)).count();
    let wanted = match scene.meant {
        Meant::Clean => 0,
        Meant::LastIsReference => 1,
    };
    if references != wanted {
        faults.push(format!("{name}: {references} dimensions laid as references, {wanted} meant"));
    }
}

/// How near a point held whole may go after the pointer, mm: the solve is numerical, half a millimetre is less than a
/// line on the screen. With the former weight of the pointer a held corner went 52 mm.
const HELD_STILL: f64 = 0.5;

/// THE DRAG as a person makes it: the point pressed with nothing in hand and led in six frames, let go there.
fn drag(driver: &mut Driver, scene: &Scene, faults: &mut Vec<String>) -> Option<Judged> {
    let name = scene.name;
    let before = judged(driver);
    let Some(Pressed { id: point, at: from }) = nearest_point(&before.sketch, scene.press) else {
        faults.push(format!("{name}: the sketch holds no point to press"));
        return None;
    };
    let curves = before.sketch.entities.len();
    let Ok(press) = driver.aim(&Aim::Sheet(from)) else {
        faults.push(format!("{name}: the point pressed is off the view"));
        return None;
    };
    let Ok(lead) = driver.aim(&Aim::Sheet(scene.to)) else {
        faults.push(format!("{name}: the place the point is led to is off the view"));
        return None;
    };
    if let Err(error) = driver.drag(&DragPath { from: press, to: lead, button: Button::Primary, steps: Some(6) }) {
        faults.push(format!("{name}: the drag: {error}"));
        return None;
    }
    driver.settle().expect("settled");
    let after = judged(driver);
    if after.sketch.entities.len() != curves {
        let now = after.sketch.entities.len();
        faults.push(format!("{name}: the drag changed the number of curves ({curves} -> {now})"));
    }
    let Some(now) = after.sketch.point_at(point) else {
        faults.push(format!("{name}: the point dragged is gone"));
        return Some(after);
    };
    let moved = now.distance(from);
    if before.free == Some(0) && before.redundant_rows == 0 {
        if moved > HELD_STILL {
            faults.push(format!("{name}: a sketch held whole followed the pointer {moved:.2} mm"));
        }
    } else if now.distance(scene.to) > from.distance(scene.to) + 1e-6 {
        faults.push(format!(
            "{name}: the point went away from the pointer ({:.1} -> {:.1} mm, {:?} freedoms)",
            from.distance(scene.to),
            now.distance(scene.to),
            before.free
        ));
    }
    Some(after)
}

/// A SKETCH SURVIVES BEING BUILT AND BEING DRAGGED, AND MARKS AND DRAWS ONLY WHAT IS SO: every scene, every fault of
/// every scene reported together.
#[test]
fn every_scene_built_and_dragged_holds_its_numbers_its_marks_and_its_sheet() {
    let mut faults = Vec::new();
    for scene in scenes() {
        let mut driver = empty_sketch(&format!("sweep-{}", scene.name));
        let built = scene.build.iter().try_for_each(|step| build(&mut driver, step));
        if let Err(error) = built {
            faults.push(format!("{}: the scene was not built: {error}", scene.name));
            driver.quit();
            continue;
        }
        let made = judged(&mut driver);
        invariants(&scene, "built", &made, &mut faults);
        marks(&scene, &made, &mut faults);
        let sketch = held_sketch(&mut driver);
        sheet(&mut driver, &scene, &sketch, &mut faults);
        if let Some(after) = drag(&mut driver, &scene, &mut faults) {
            invariants(&scene, "dragged", &after, &mut faults);
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "the sweep over the sketch ({}):\n{}", faults.len(), faults.join("\n"));
}
