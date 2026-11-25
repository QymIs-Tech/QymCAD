//! THE MOVES OF A GENERATED STEP: each step done as a person does it through the driver, the moves before its last
//! checked as steps of their own, the last answered with its kind for the caller to check.

use std::time::Duration;

use qymcad::harness::{Busy, SeenNode};
use qymcad_doc::EntityKind;
use qymcad_home::{Answered, Chosen};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, ModeIs, ModeKey, Runs, Stage, ToolContract, code};

use super::{Chain, Drawn, EditStep, Ending, Hurry, Tie};
use crate::check::StepKind;
use crate::driver::{Button, Driver};
use crate::error::DriverError;
use crate::fixture::Fixture;
use crate::fixture::steps::{
    ASSEMBLY, Corners, HoleSize, PART, SKETCH, circle, extrude, height_dimension, hole, lines, plane_xy, rectangle,
    sketch_on, width_dimension,
};
use crate::person::{NewDoc, ToolUse, Typed};
use crate::user_case::applied;

/// The rectangle a generated block is drawn as before its dimensions give it its sizes: 40 x 30 from the origin, in
/// the view of a new part, so a size past every range is typed, never clicked.
const DRAWN: Corners = Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 30.0 } };

/// How far beside a curve a dimension is laid, mm: as the fixtures lay theirs, clear of the curve by more than the
/// reach of a pick.
const DIMENSION_CLEAR: f64 = 8.0;

/// The most frames an edit applied in a hurry is waited for to land in the document (the rebuild it starts is not
/// waited for): ten seconds of a 60 Hz display with the workers given a few milliseconds a frame, longer than any
/// check before an Apply the contracts declare.
const LANDING_FRAMES: u32 = 600;

/// How long the workers run between two frames of that wait.
const LANDING_GAP: Duration = Duration::from_millis(5);

/// The corners of the box of the lines of the open sketch: the rectangle of a block as its dimensions left it. A width
/// typed moves the right side off where it was drawn, and its height is laid on that side where it stands. `None`
/// with no sketch open or no line in it.
fn standing_rectangle(driver: &mut Driver) -> Option<Corners> {
    let sketch = driver.view().ok()?.sketch?;
    let ends: Vec<Point2> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let at = |id| held.point_at(id);
            let lines = held.entities.iter().filter_map(|entity| match &entity.kind {
                EntityKind::Line(line) => Some([at(line.start)?, at(line.end)?]),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            });
            Some(lines.flatten().collect())
        })
        .flatten()?;
    let low = |pick: fn(Point2) -> f64| ends.iter().map(|p| pick(*p)).reduce(f64::min);
    let high = |pick: fn(Point2) -> f64| ends.iter().map(|p| pick(*p)).reduce(f64::max);
    Some(Corners {
        from: Point2 { x: low(|p| p.x)?, y: low(|p| p.y)? },
        to: Point2 { x: high(|p| p.x)?, y: high(|p| p.y)? },
    })
}

/// THE MOVES OF A STEP: the moves before its last checked as steps of their own; the last done and answered with its
/// kind, for the caller to check.
pub(super) fn last_move(driver: &mut Driver, chain: &mut Chain, step: &EditStep) -> Result<StepKind, DriverError> {
    match step {
        EditStep::Block { width, depth, height } => {
            in_a_part(driver, chain);
            let opened = sketch_on(driver, plane_xy()).map(|()| StepKind::Edit);
            chain.step(driver, "a block: a sketch on XY", opened);
            let drawn = rectangle(driver, DRAWN).map(|()| StepKind::Edit);
            chain.step(driver, "a block: a rectangle drawn", drawn);
            let wide = width_dimension(driver, DRAWN, *width).map(|()| StepKind::Edit);
            chain.step(driver, "a block: its width typed", wide);
            // the side is clicked where the width typed left it, as a person sees it
            let standing = standing_rectangle(driver).unwrap_or(DRAWN);
            let deep = height_dimension(driver, standing, *depth).map(|()| StepKind::Edit);
            chain.step(driver, "a block: its depth typed", deep);
            let finished = driver.finish_open().map(|()| StepKind::Edit);
            chain.step(driver, "a block: the sketch finished", finished);
            extrude(driver, *height)?;
            Ok(StepKind::Edit)
        }
        EditStep::Hole { diameter } => {
            in_a_part(driver, chain);
            if refused_with_no_body(driver, code!("hole"))? {
                return Ok(StepKind::Look);
            }
            hole(driver, qymcad_tool::kit::BLOCK.top(), HoleSize { diameter: *diameter, depth: 1e3 })?;
            Ok(StepKind::Edit)
        }
        EditStep::Fillet { radius } => {
            in_a_part(driver, chain);
            if refused_with_no_body(driver, code!("fillet"))? {
                return Ok(StepKind::Look);
            }
            fillet_step(driver, *radius)
        }
        EditStep::Sketched { shape, tie, size } => {
            in_a_part(driver, chain);
            sketched(driver, chain, *shape, *tie, *size)
        }
        EditStep::Contract { tool, mode, scale, ending } => {
            contract_used(driver, chain, &ContractUse { tool: *tool, mode: *mode, scale: *scale, ending: *ending })
        }
        EditStep::Joint { kind } => joint(driver, chain, *kind),
        EditStep::TakeAndLetGo { tool } => {
            // A tool of the workbench worked in: a tool of another one (a sketch's, in a part) is not on its bar.
            let bench = driver.harness().bench();
            let contracts: Vec<ToolContract> = taken_by_command(driver)
                .into_iter()
                .filter(|contract| bench.as_ref() == Some(&contract.tool.bench))
                .collect();
            if let Some(contract) = contracts.get(tool % contracts.len().max(1))
                && taken_unless_no_body(driver, &contract.tool)?
            {
                driver.put_down()?;
            }
            Ok(StepKind::Look)
        }
        EditStep::Click { across, down } => {
            driver.put_down()?;
            let viewport = driver.view()?.camera.viewport;
            let x = viewport.min.x + (viewport.max.x - viewport.min.x) * across;
            let y = viewport.min.y + (viewport.max.y - viewport.min.y) * down;
            driver.click(qymcad_ui::pos_of(qymcad_view::ScreenPoint { x, y }))?;
            Ok(StepKind::Look)
        }
        EditStep::Undo => {
            driver.put_down()?;
            driver.undo()?;
            Ok(StepKind::Undo)
        }
        EditStep::Redo => {
            driver.put_down()?;
            driver.redo()?;
            Ok(StepKind::Redo)
        }
        EditStep::Retype { value } => retyped(driver, &format!("{value}")),
        EditStep::TypedRefused { text } => retyped(driver, text),
        EditStep::Hurried { value, then } => hurried(driver, chain, *value, *then),
        EditStep::SaveOpen => {
            let path = driver.home().file("chain.qcad");
            let saved = driver.save_as(&path).map(|()| StepKind::Look);
            chain.step(driver, "saved", saved);
            let opened = driver.open(&path).map(|()| StepKind::File);
            chain.step(driver, "opened", opened);
            chain.restarted();
            Ok(StepKind::Look)
        }
    }
}

/// A STEP OF A PART stands in a part: where the chain has left a document worked in at an assembly (a joint's, a
/// contract's), a new part is made first, a step of its own that starts the history again.
fn in_a_part(driver: &mut Driver, chain: &mut Chain) {
    if driver.harness().bench().is_some_and(|bench| bench.to_string() == PART) {
        return;
    }
    let _down = driver.put_down();
    let made = driver.new_document(NewDoc::Part).map(|()| StepKind::File);
    chain.step(driver, "a new part for a step of a part", made);
    chain.restarted();
}

/// THE TOP FRONT EDGE OF THE BLOCK ROUNDED `radius`. A block of the sizes generated may stand nowhere near the edge
/// aimed at: a click on nothing picks no edge, and the step is a look, the tool put down.
fn fillet_step(driver: &mut Driver, radius: f64) -> Result<StepKind, DriverError> {
    let tool = driver.tool(PART, code!("fillet"))?;
    let edge = Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 });
    driver.take(&tool)?;
    driver.click_aim(&edge)?;
    let picked = driver.held_count("edges");
    driver.put_down()?;
    if picked == 0 {
        return Ok(StepKind::Look);
    }
    driver.use_tool(&ToolUse::of(tool, vec![edge], vec![Typed::number(code!("radius"), radius)]))?;
    Ok(StepKind::Edit)
}

/// A TOOL OF THE PART THAT WORKS A BODY, taken in a part that holds none: the released Part refused it in words and
/// opened nothing (`start_body_cmd`: `msg-no-body`), so the step is a look. `false` when the tool came into hand (it
/// is put down, and the step goes on to use it).
fn refused_with_no_body(driver: &mut Driver, code: qymcad_tool::Code) -> Result<bool, DriverError> {
    let tool = driver.tool(PART, code)?;
    let taken = taken_unless_no_body(driver, &tool)?;
    if taken {
        driver.put_down()?;
    }
    Ok(!taken)
}

/// THE TOOL TAKEN, or refused in the words of a part with no body (`msg-no-body`, `msg-no-cylinder`): whether it is
/// in hand.
fn taken_unless_no_body(driver: &mut Driver, tool: &qymcad_tool::ToolId) -> Result<bool, DriverError> {
    match driver.take(tool) {
        Ok(()) => Ok(true),
        Err(DriverError::NotTaken { tool }) => {
            let words = [key!("msg-no-body"), key!("msg-no-cylinder")].map(qymcad_phrase::MessageKey::Builtin);
            let said = driver
                .harness()
                .read(|read| read.board().history().last().map(|told| told.notice.phrase.key.clone()))
                .flatten();
            if said.is_some_and(|said| words.contains(&said)) { Ok(false) } else { Err(DriverError::NotTaken { tool }) }
        }
        Err(error) => Err(error),
    }
}

/// THE LAST NODE REOPENED by a double click on its row, `text` typed into its first field, Enter, the tool put down.
/// A part with no node has nothing to reopen: the step is a look at nothing.
fn retyped(driver: &mut Driver, text: &str) -> Result<StepKind, DriverError> {
    let Some(field) = reopened_field(driver)? else { return Ok(StepKind::Look) };
    driver.type_field(&field, text)?;
    driver.enter()?;
    driver.put_down()?;
    Ok(StepKind::Edit)
}

/// The last node reopened, and the first field its tool shows; none when there is no node or its tool shows no
/// field (the tool is put down then).
fn reopened_field(driver: &mut Driver) -> Result<Option<FieldKey>, DriverError> {
    let Ok(node) = driver.last_node(None) else { return Ok(None) };
    driver.open_row(node)?;
    let field = driver.harness().held(|tool| tool.shown_fields().first().map(|field| field.key.clone())).flatten();
    if field.is_none() {
        driver.put_down()?;
        // The last node a sketch: its double click opened it, and it is finished again as it was.
        if driver.harness().bench().is_some_and(|bench| bench.to_string() == SKETCH) {
            driver.finish_open()?;
        }
    }
    Ok(field)
}

/// A SKETCH STEP: a sketch opened on XY, the shape drawn by its tool, the constraint laid by its command, a dimension
/// of the shape typed, the sketch finished; each a step of its own.
fn sketched(
    driver: &mut Driver,
    chain: &mut Chain,
    shape: Drawn,
    tie: Tie,
    size: f64,
) -> Result<StepKind, DriverError> {
    let opened = sketch_on(driver, plane_xy()).map(|()| StepKind::Edit);
    chain.step(driver, "a sketch: opened on XY", opened);
    let drawn = match shape {
        Drawn::Line { from, to } => lines(driver, &[from, to]),
        Drawn::Circle { centre, radius } => circle(driver, centre, radius),
        Drawn::Rectangle { from, to } => rectangle(driver, Corners { from, to }),
    };
    chain.step(driver, "a sketch: its shape drawn", drawn.map(|()| StepKind::Edit));
    let marks = Marks::of(shape);
    if tie != Tie::Nothing {
        let tied = tied(driver, tie, marks).map(|()| StepKind::Edit);
        chain.step(driver, "a sketch: a constraint laid", tied);
    }
    let sized = dimension(driver, marks.on, size).map(|()| StepKind::Edit);
    chain.step(driver, "a sketch: a dimension typed", sized);
    driver.finish_open()?;
    Ok(StepKind::Edit)
}

/// Where a sketch step clicks its shape: a point of its first curve, and a point of a second curve when it has one.
#[derive(Clone, Copy)]
struct Marks {
    on: Point2,
    second: Point2,
}

impl Marks {
    /// The marks of a shape: the middle of a line; the rim of a circle where it was drawn; the middles of the bottom
    /// and the left side of a rectangle.
    fn of(shape: Drawn) -> Marks {
        match shape {
            Drawn::Line { from, to } => {
                let middle = Point2 { x: f64::midpoint(from.x, to.x), y: f64::midpoint(from.y, to.y) };
                Marks { on: middle, second: middle }
            }
            Drawn::Circle { centre, radius } => {
                let rim = Point2 { x: centre.x + radius, y: centre.y };
                Marks { on: rim, second: rim }
            }
            Drawn::Rectangle { from, to } => Marks {
                on: Point2 { x: f64::midpoint(from.x, to.x), y: from.y.min(to.y) },
                second: Point2 { x: from.x.min(to.x), y: f64::midpoint(from.y, to.y) },
            },
        }
    }
}

/// The constraint laid by its own command of the bar, on the marks of the shape; the tool put down after.
fn tied(driver: &mut Driver, tie: Tie, marks: Marks) -> Result<(), DriverError> {
    let (command, picks) = match tie {
        Tie::Nothing => return Ok(()),
        Tie::Horizontal => (code!("con-horizontal"), vec![marks.on]),
        Tie::Vertical => (code!("con-vertical"), vec![marks.on]),
        Tie::Fix => (code!("con-fix"), vec![marks.on]),
        Tie::Equal => (code!("con-equal"), vec![marks.on, marks.second]),
    };
    driver.run_named(SKETCH, command)?;
    for pick in picks {
        driver.click_aim(&Aim::Sheet(pick))?;
    }
    driver.put_down()
}

/// A DIMENSION of the curve through `on`, laid below it and given `size` when the tool asks for one; a click on
/// nothing (a shape of no size) leaves the tool with no field, and it is put down.
fn dimension(driver: &mut Driver, on: Point2, size: f64) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("dim"))?;
    driver.take(&tool)?;
    driver.click_aim(&Aim::Sheet(on))?;
    driver.click_aim(&Aim::Sheet(Point2 { x: on.x, y: on.y - DIMENSION_CLEAR }))?;
    let value = FieldKey::of(code!("value"));
    let asks =
        driver.harness().held(|tool| tool.shown_fields().iter().any(|field| field.key == value)).unwrap_or(false);
    if asks {
        driver.type_field(&value, &format!("{size}"))?;
        driver.enter()?;
    }
    driver.put_down()
}

/// The contracts of the tools a command takes, in the registry's order: a tool taken only by a grab on the view (the
/// drag of a body, a connector laid by the joint tool) has no command to take it by, and a step leaves it out.
fn taken_by_command(driver: &Driver) -> Vec<ToolContract> {
    let commands = driver.harness().commands();
    driver
        .harness()
        .contracts()
        .into_iter()
        .filter(|contract| commands.iter().any(|row| matches!(&row.runs, Runs::Tool(run) if run.tool == contract.tool)))
        .collect()
}

/// How a contract's tool is used by a generated step.
struct ContractUse {
    tool: usize,
    mode: usize,
    scale: f64,
    ending: Ending,
}

/// A TOOL ON ITS CONTRACT'S DOCUMENT: the document built afresh, the tool taken, a mode chosen, its clicks made and
/// its typical numbers scaled and typed, each a step of its own; applied the way it applies, or let go by Esc after
/// some of its clicks.
fn contract_used(driver: &mut Driver, chain: &mut Chain, used: &ContractUse) -> Result<StepKind, DriverError> {
    let contracts = taken_by_command(driver);
    let Some(contract) = contracts.get(used.tool % contracts.len().max(1)) else { return Ok(StepKind::Look) };
    // A document of a plugin's archive is not built by the harness; the step is a look at nothing.
    let Some(fixture) = Fixture::of(&contract.fixture) else { return Ok(StepKind::Look) };
    let name = format!("{:?}", contract.tool);
    let built = driver.put_down().and_then(|()| fixture.build(driver)).map(|()| StepKind::File);
    let failed = built.is_err();
    chain.step(driver, &format!("{name}: its document built"), built);
    chain.restarted();
    if failed {
        return Ok(StepKind::Look);
    }
    let at_take = driver.harness().read(|read| read.state().key).ok_or(DriverError::NotRunning)?;
    driver.take(&contract.tool)?;
    let chosen = contract_mode(contract, used.mode);
    if let Some(mode) = &chosen {
        let set = choose_mode(driver, mode).map(|()| StepKind::Edit);
        chain.step(driver, &format!("{name}: a mode chosen"), set);
    }
    let clicks = match used.ending {
        Ending::Applied => contract.picks.len(),
        Ending::EscAfter { clicks } => clicks % (contract.picks.len() + 1),
    };
    for (number, aim) in contract.picks.iter().take(clicks).enumerate() {
        let clicked = driver.click_aim(aim).map(|()| StepKind::Edit);
        chain.step(driver, &format!("{name}: click {}", number + 1), clicked);
    }
    for case in &contract.typical {
        let shown = driver
            .harness()
            .held(|tool| tool.shown_fields().iter().any(|field| field.key == case.field))
            .unwrap_or(false);
        if shown {
            let typed =
                driver.type_field(&case.field, &format!("{}", case.typical * used.scale)).map(|()| StepKind::Edit);
            chain.step(driver, &format!("{name}: a number typed"), typed);
        }
    }
    match used.ending {
        Ending::Applied => applied(driver, at_take),
        Ending::EscAfter { .. } => {
            driver.put_down()?;
            Ok(StepKind::Edit)
        }
    }
}

/// The mode of a contract a step chooses: one of its mode cases by place, wrapped round with one place past them for
/// none.
fn contract_mode(contract: &ToolContract, place: usize) -> Option<ModeIs> {
    contract.modes.get(place % (contract.modes.len() + 1)).map(|case| case.mode.clone())
}

/// CHOOSE A MODE on the bar of the tool in hand: pressed among the choices shown, or, for a group drawn as a list, the
/// list opened (the list showing the choice now, else the list after the group's caption) and the mode pressed in it.
fn choose_mode(driver: &mut Driver, mode: &ModeIs) -> Result<(), DriverError> {
    if driver.set_mode(mode).is_ok() {
        return Ok(());
    }
    let missing = || DriverError::NoSuchWords { words: format!("{mode:?}") };
    let group = driver.harness().held(|tool| {
        let group = tool.spec.modes.iter().find(|group| group.key == mode.group)?;
        let chosen = tool.state.modes.get(&mode.group).unwrap_or(&group.default);
        let now = group.choices.iter().find(|choice| choice.key == *chosen)?;
        Some(ListOf { now: tool.derived.choice_words(&group.key, now).word, caption: group.caption.clone() })
    });
    let group = group.flatten().ok_or_else(missing)?;
    let now = driver.harness().say(&group.now);
    let caption = group.caption.map(|caption| driver.say_message(&caption));
    let nodes = driver.harness().seen().nodes.clone();
    let lists: Vec<&SeenNode> = nodes.iter().filter(|node| node.role == LIST && node.bounds.is_some()).collect();
    let showing = lists.iter().find(|node| [&node.label, &node.value].into_iter().flatten().any(|said| *said == now));
    let after = caption.and_then(|caption| driver.place_of(&caption).ok());
    let beside = after.and_then(|at| {
        lists
            .iter()
            .filter_map(|node| node.bounds)
            .filter(|bounds| bounds.left() >= at.x)
            .min_by(|a, b| a.left().total_cmp(&b.left()))
    });
    let list = showing.and_then(|node| node.bounds).or(beside).ok_or_else(missing)?;
    driver.click(list.center())?;
    driver.set_mode(mode)
}

/// The role the accessibility tree gives a list of choices.
const LIST: &str = "ComboBox";

/// A mode group drawn as a list: the words of its choice now and its caption.
struct ListOf {
    now: qymcad_phrase::Phrase,
    caption: Option<qymcad_phrase::MessageKey>,
}

/// A JOINT OF A KIND the joint tool offers: two blocks of an assembly built afresh (the joint's own contract's
/// document), the kind chosen among the tool's choices by place, the joint's clicks made, applied.
fn joint(driver: &mut Driver, chain: &mut Chain, kind: usize) -> Result<StepKind, DriverError> {
    let tool = driver.tool(ASSEMBLY, code!("joint"))?;
    let contract = driver.harness().contracts().into_iter().find(|contract| contract.tool == tool);
    let Some(contract) = contract else { return Ok(StepKind::Look) };
    let Some(fixture) = Fixture::of(&contract.fixture) else { return Ok(StepKind::Look) };
    let built = driver.put_down().and_then(|()| fixture.build(driver)).map(|()| StepKind::File);
    chain.step(driver, "a joint: two blocks of an assembly built", built);
    chain.restarted();
    let kinds = driver.harness().spec(&tool).and_then(|spec| {
        let group = spec.modes.into_iter().find(|group| group.key == ModeKey::of(code!("kind")))?;
        let choice = group.choices.get(kind % group.choices.len().max(1))?;
        Some(ModeIs { group: group.key, choice: choice.key.clone() })
    });
    let modes: Vec<ModeIs> = kinds.into_iter().collect();
    driver.take(&tool)?;
    for mode in &modes {
        let set = choose_mode(driver, mode).map(|()| StepKind::Edit);
        chain.step(driver, "a joint: its kind chosen", set);
    }
    driver.use_tool(&ToolUse::of(tool, contract.picks, Vec::new()))?;
    Ok(StepKind::Edit)
}

/// AN EDIT IN A HURRY: the last node reopened and given `value`, applied by Enter; once the edit is in the document
/// (the rebuild it starts not waited for) the tool let go and `then` done while the rebuild runs. Each a step of its
/// own; the last, the program left to come to rest, is a look, after which the derived data must be of the head.
fn hurried(driver: &mut Driver, chain: &mut Chain, value: f64, then: Hurry) -> Result<StepKind, DriverError> {
    let Some(field) = reopened_field(driver)? else { return Ok(StepKind::Look) };
    driver.type_field(&field, &format!("{value}"))?;
    let before = driver.harness().read(|read| read.head().key).ok_or(DriverError::NotRunning)?;
    driver.key_now(egui::Key::Enter, egui::Modifiers::NONE);
    landed(driver, |driver| driver.harness().read(|read| read.head().key != before).unwrap_or(false));
    put_down_now(driver);
    chain.step(driver, "in a hurry: an edit applied", Ok(StepKind::Edit));
    match then {
        Hurry::Undo => {
            let undo = driver.undo_steps().unwrap_or(0);
            driver.key_now(egui::Key::Z, egui::Modifiers::COMMAND);
            landed(driver, |driver| driver.undo_steps().is_ok_and(|now| now != undo));
            chain.step(driver, "in a hurry: undone while the rebuild runs", Ok(StepKind::Undo));
        }
        Hurry::Save => {
            let saved = save_now(driver).map(|()| StepKind::Look);
            chain.step(driver, "in a hurry: saved while the rebuild runs", saved);
        }
    }
    driver.settle()?;
    Ok(StepKind::Look)
}

/// Frames until `done` holds, or the program comes to rest, or the most frames of a landing have run; nothing else
/// is waited for.
fn landed(driver: &mut Driver, done: impl Fn(&Driver) -> bool) {
    for _ in 0..LANDING_FRAMES {
        if done(driver) {
            return;
        }
        let waits = driver
            .harness()
            .held(|tool| matches!(tool.stage, Stage::Checking { .. } | Stage::Applying { .. }))
            .unwrap_or(false);
        if driver.harness().busy() == Busy::Idle && !waits {
            return;
        }
        driver.frame(Vec::new());
        std::thread::sleep(LANDING_GAP);
    }
}

/// The tool in hand put down by Esc, the program not waited for.
fn put_down_now(driver: &mut Driver) {
    for _ in 0..PUT_DOWN_NOW {
        if driver.tool_in_hand().is_none() {
            return;
        }
        driver.key_now(egui::Key::Escape, egui::Modifiers::NONE);
    }
}

/// The most Esc a tool is put down with in a hurry, as [`Driver::put_down`] tries.
const PUT_DOWN_NOW: u32 = 6;

/// SAVE while a job runs: File, Save, each a click the program is not waited for; a document with no file yet asks
/// for one, and the chooser is answered with a file of the check.
fn save_now(driver: &mut Driver) -> Result<(), DriverError> {
    let file = driver.say(key!("menu-file"));
    let at = driver.place_of(&file)?;
    driver.click_now(at, Button::Primary);
    driver.frame(Vec::new());
    let save = driver.say(key!("file-save"));
    let at = driver.place_of(&save)?;
    driver.click_now(at, Button::Primary);
    driver.frame(Vec::new());
    let path = driver.home().file("hurried.qcad");
    match driver.harness().os().answer(Chosen::Path(path)) {
        Answered::Sent | Answered::NobodyAsked => Ok(()),
    }
}
