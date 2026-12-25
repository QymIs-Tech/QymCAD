//! The fixtures of the Machining: a part brought into it, worked in. The one job owned here: the gestures that turn the
//! Machining on, choose it and bring the selection in - the ones the chain of real use takes too - and what the checks
//! read back of it: its section and the words of a row of its table of tools.

use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{Aim, ModeIs, code};

use super::Setup;
use super::steps::{Corners, Round, block_part, cylinder, holed_block_part, part_in_assembly};
use crate::driver::Driver;
use crate::error::DriverError;

/// THE MACHINING TURNED ON: ticked on the page of the add-ons when it is off, the settings closed again; nothing when
/// it is on already, as the tick turns it off again.
///
/// # Errors
/// The first gesture that could not be made.
pub fn machining_on(driver: &mut Driver) -> Result<(), DriverError> {
    let code = qymcad_settings::WorkbenchCode::new(qymcad::harness::MACHINING)
        .ok_or(DriverError::NotACode { code: qymcad::harness::MACHINING })?;
    let on = driver.harness().settings().and_then(|settings| settings.add_ons.of(&code));
    if on == Some(qymcad_settings::Switched::On) {
        return Ok(());
    }
    driver.settings_page(key!("settings-sec-addons"))?;
    driver.press_words(&driver.say(key!("wb-machining")))?;
    driver.settle()?;
    driver.close_settings_if_open()?;
    driver.settle()
}

/// The button of the Machining on the path bar pressed: the Machining chosen from the CAD, or the CAD given back from
/// the Machining. Entered with no machine ever chosen it asks for one first: let be, the work goes on with none.
///
/// # Errors
/// The button could not be pressed.
pub fn press_machining(driver: &mut Driver) -> Result<(), DriverError> {
    driver.press_words(&driver.say(key!("wb-machining")))?;
    driver.settle()?;
    if driver.tool_in_hand().is_some_and(|tool| tool.tool == code!("machine")) {
        driver.escape()?;
        driver.settle()?;
    }
    Ok(())
}

/// THE MACHINE OR THE CONTROLLER `chosen` CHOSEN FOR THE PROJECT: "Choose machine" taken, the choice made on its bar,
/// Enter; the view, left on the whole of its table, framed on the parts from the menu of the view.
///
/// # Errors
/// The first gesture that could not be made.
pub fn choose_machine(driver: &mut Driver, chosen: &ModeIs) -> Result<(), DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("machine"))?;
    driver.settle()?;
    driver.set_mode(chosen)?;
    driver.enter()?;
    driver.settle()?;
    driver.menu(&[key!("menu-view"), key!("menu-fit-view")])?;
    driver.settle()
}

/// The body at `aim` selected in the CAD, the Machining chosen, "Bring part in" run on it: the Machining worked in.
/// Started from the Machining, the CAD is chosen first, where the body is clicked.
///
/// # Errors
/// The first gesture that could not be made.
pub fn bring_in_at(driver: &mut Driver, aim: &Aim) -> Result<(), DriverError> {
    leave_machining(driver)?;
    driver.clear_selection()?;
    driver.click_aim(aim)?;
    driver.settle()?;
    press_machining(driver)?;
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in"))?;
    driver.settle()?;
    driver.clear_selection()?;
    driver.settle()
}

/// THE PART AS IT STANDS SET UP: the Machining turned on, the body at `aim` brought in, "Set up" run on it there.
///
/// # Errors
/// The first gesture that could not be made.
pub fn part_set_up(driver: &mut Driver, aim: &Aim) -> Result<(), DriverError> {
    machining_on(driver)?;
    bring_in_at(driver, aim)?;
    run_on(driver, RunOn { aim, command: code!("setup"), ends: RunEnds::Applied })
}

/// THE CAD WORKED IN: the Machining left by its button on the path bar when it is chosen. The Machining stays chosen
/// over a new document, and a fixture is built in the CAD.
///
/// # Errors
/// The button could not be pressed.
pub(crate) fn leave_machining(driver: &mut Driver) -> Result<(), DriverError> {
    let worked_in = driver.harness().bench().is_some_and(|bench| bench.code().as_str() == qymcad::harness::MACHINING);
    if worked_in { press_machining(driver) } else { Ok(()) }
}

/// Where a command of the Machining run on a pick ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnds {
    /// The tool stays in hand, holding the pick.
    InHand,
    /// Enter applied what the tool offers, the selection let go.
    Applied,
}

/// A command of the Machining run on what a click at `aim` selects.
#[derive(Clone, Debug)]
pub struct RunOn<'a> {
    /// Where the click selects.
    pub aim: &'a Aim,
    /// The command.
    pub command: qymcad_value::Code,
    /// Where it ends.
    pub ends: RunEnds,
}

/// A COMMAND OF THE MACHINING RUN ON A PICK, as a person runs it: the selection let go, the click at the aim, the
/// command taken - its tool takes what is selected at once - and, where asked, Enter applying what it offers.
///
/// # Errors
/// The first gesture that could not be made.
pub fn run_on(driver: &mut Driver, run: RunOn<'_>) -> Result<(), DriverError> {
    driver.clear_selection()?;
    driver.click_aim(run.aim)?;
    driver.settle()?;
    driver.run_named(qymcad::harness::MACHINING, run.command)?;
    driver.settle()?;
    ended(driver, run.ends)
}

/// The tool taken left in hand, or Enter pressed and the selection let go, as `ends` asks.
fn ended(driver: &mut Driver, ends: RunEnds) -> Result<(), DriverError> {
    match ends {
        RunEnds::InHand => Ok(()),
        RunEnds::Applied => {
            driver.enter()?;
            driver.settle()?;
            driver.clear_selection()?;
            driver.settle()
        }
    }
}

/// A command of the Machining run on the sketch of a part.
#[derive(Clone, Debug)]
pub(crate) struct SketchRun {
    /// The part: its first sketch is run on.
    pub(crate) part: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    /// The command.
    pub(crate) command: qymcad_value::Code,
    /// Where it ends.
    pub(crate) ends: RunEnds,
}

/// A COMMAND OF THE MACHINING RUN ON THE SKETCH OF A PART, SELECTED BEFORE IT: the part stepped into by its row of the
/// tree - its sketch is listed under it - the sketch the part holds selected by its row, the Machining chosen again,
/// the command taken - it takes the sketch at once - and, where asked, Enter.
///
/// # Errors
/// The part holds no sketch; the first gesture that could not be made.
pub(crate) fn run_on_sketch(driver: &mut Driver, run: SketchRun) -> Result<(), DriverError> {
    let SketchRun { part, command, ends } = run;
    let sketch = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let of_part = |sketch: &&qymcad_doc::SketchRec| {
                let item = qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Sketch(sketch.id));
                qymcad_doc::item_owner(doc, item).ok() == Some(part)
            };
            doc.sketches().iter().find(of_part).map(|sketch| sketch.id)
        })
        .flatten()
        .ok_or(DriverError::NoOpenSketch)?;
    driver.open_row(qymcad_doc::AnyId::Component(part))?;
    driver.settle()?;
    driver.select_row(qymcad_doc::AnyId::Sketch(sketch))?;
    driver.settle()?;
    press_machining(driver)?;
    driver.run_named(qymcad::harness::MACHINING, command)?;
    driver.settle()?;
    ended(driver, ends)
}

/// THE BLOCK ON A SETUP: the block brought into the Machining, the top of its copy clicked, "Set up" run on it and
/// Enter pressed - the setup as the tool offers it; nothing selected.
pub(super) fn block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_in_machining(driver, setup)?;
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
}

/// How much taller the block is made in the CAD after it was brought in, mm: the change "Compare with the CAD" finds.
pub const TALLER: f64 = 5.0;

/// THE BLOCK MADE TALLER IN THE CAD after it was brought in: the CAD worked in, the extrusion of the block reopened
/// from its row, its length typed [`TALLER`] more, Enter, and the Machining worked in again.
///
/// # Errors
/// The first gesture that could not be made.
pub fn made_taller(driver: &mut Driver) -> Result<(), DriverError> {
    press_machining(driver)?;
    block_as_high_as(driver, BlockOf::Last, qymcad_tool::kit::BLOCK.height + TALLER)?;
    press_machining(driver)
}

/// Which of the blocks extruded in the CAD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockOf {
    /// The one extruded first: the block itself, whatever is cut into it after.
    First,
    /// The one extruded last.
    Last,
}

/// THE BLOCK `which` OF THE CAD MADE `height` HIGH by reopening its extrusion, the CAD worked in.
///
/// # Errors
/// The first gesture that could not be made.
pub fn block_as_high_as(driver: &mut Driver, which: BlockOf, height: f64) -> Result<(), DriverError> {
    let node = match which {
        BlockOf::First => driver.first_node(qymcad_doc::FeatureCode::Prism)?,
        BlockOf::Last => driver.last_node(Some(qymcad_doc::FeatureCode::Prism))?,
    };
    driver.open_row(node)?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), &format!("{height}"))?;
    driver.enter()
}

/// THE BLOCK ON A SETUP, MADE TALLER IN THE CAD after: [`block_on_setup`], then [`made_taller`]; nothing selected.
pub(super) fn changed_block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_on_setup(driver, setup)?;
    made_taller(driver)?;
    driver.clear_selection()
}

/// THE BLOCK ON A SETUP WITH A CONTOUR: [`block_on_setup`], then "Contour" run on the top of its copy and applied - the
/// first operation of the plan, "Contour 1"; nothing selected.
pub(super) fn contour_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_on_setup(driver, setup)?;
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    run_on(driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
}

/// THE BLOCK ON A SETUP WITH ITS CONTOUR KEPT AS A TEMPLATE AND CHOSEN: [`contour_on_setup`]; the row of the contour
/// kept by "Save as template" of its menu unless the person's library lists that template already, so a second build
/// over the same folder adds none; "Apply template" taken on the top, the template chosen on its bar by its name and
/// the tool let go by Esc - it keeps the choice for its next take, as it does for a person; nothing selected.
pub(super) fn template_chosen_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    contour_on_setup(driver, setup)?;
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let apply = RunOn { aim: &top, command: code!("apply-template"), ends: RunEnds::InHand };
    run_on(driver, apply.clone())?;
    let template = kept_template(driver, apply)?;
    driver.set_mode(&template)?;
    driver.settle()?;
    driver.escape()?;
    driver.settle()?;
    driver.clear_selection()
}

/// THE TEMPLATE OF THE FIRST CONTOUR on the bar of "Apply template" in hand: the one the library lists already, else
/// the row of the contour kept by "Save as template" of its menu and the tool taken again by `apply`.
fn kept_template(driver: &mut Driver, apply: RunOn<'_>) -> Result<ModeIs, DriverError> {
    let contour = plan_row_words(driver, key!("cam-plan-contour-row"), 1);
    let name = Phrase::new(key!("cam-template-named"))
        .with("first", Arg::Text(contour.clone()))
        .with("count", Arg::count(1_u32));
    let name = driver.harness().say(&name);
    let group = qymcad_tool::ModeKey::of(code!("template"));
    if let Some(template) = driver.mode_named(&group, &name) {
        return Ok(template);
    }
    driver.escape()?;
    driver.settle()?;
    driver.row_menu(crate::RowEntry { words: &contour, entry: key!("cam-menu-save-template") })?;
    driver.settle()?;
    run_on(driver, apply)?;
    driver.mode_named(&group, &name).ok_or(DriverError::NoSuchWords { words: name })
}

/// THE BLOCK WITH A HOLE ON A SETUP: the block drilled through at (20, 15), 20 across, brought into the Machining and
/// set up, both by a click on its top at (5, 5), clear of the hole; nothing selected.
pub(super) fn hole_block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    super::part::block_with_hole(driver, setup)?;
    machining_on(driver)?;
    let top = Aim::Face(qymcad_math::Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    bring_in_at(driver, &top)?;
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
}

/// TWO BLOCKS WITH A HOLE ON ONE SETUP: two parts of an assembly, blocks 40 x 30 x 10 standing 60 apart along X, each
/// drilled through at (20, 15) of its own, 20 across; both brought into the Machining and set up together by clicks
/// on their tops at (5, 5) of each, clear of the holes; nothing selected.
pub(super) fn two_holed_blocks_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    super::assembly::empty_assembly(driver, setup)?;
    let height = qymcad_tool::kit::BLOCK.height;
    let mut tops: Vec<Aim> = Vec::new();
    for along in [0.0, super::assembly::BLOCK_STEP] {
        holed_block_part(driver, along)?;
        tops.push(Aim::Face(qymcad_math::Point3 { x: along + 5.0, y: 5.0, z: height }));
    }
    machining_on(driver)?;
    for top in &tops {
        bring_in_at(driver, top)?;
    }
    // the Machining left and entered again: it frames what it lays, both copies
    press_machining(driver)?;
    press_machining(driver)?;
    driver.clear_selection()?;
    driver.select(&tops)?;
    driver.run_named(qymcad::harness::MACHINING, code!("setup"))?;
    driver.enter()?;
    driver.settle()?;
    driver.clear_selection()
}

/// THE BLOCK WITH HOLES OF TWO DIAMETERS ON A SETUP: the block with holes from its top and one into its front, brought
/// into the Machining and set up, both by a click on its top at (36, 26), clear of the holes; nothing selected.
pub(super) fn holes_block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    super::part::block_with_holes(driver, setup)?;
    machining_on(driver)?;
    let top = Aim::Face(qymcad_math::Point3 { x: 36.0, y: 26.0, z: qymcad_tool::kit::BLOCK.height });
    bring_in_at(driver, &top)?;
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
}

/// THE COMMAND `command` TAKEN AND A CURVE CLICKED at `at` in the world - the sketches of the parts brought in shown
/// while it is in hand - the tool left in hand.
///
/// # Errors
/// The first gesture that could not be made.
pub fn run_on_line(
    driver: &mut Driver,
    command: qymcad_value::Code,
    at: qymcad_math::Point3,
) -> Result<(), DriverError> {
    driver.run_named(qymcad::harness::MACHINING, command)?;
    driver.settle()?;
    driver.click_aim(&Aim::Edge(at))?;
    driver.settle()
}

/// Where `at` of the sheet of the last sketch of the document stands in the world, as the rebuild seated the sketch.
///
/// # Errors
/// [`DriverError::NoOpenSketch`] for no sketch, or one not seated.
pub fn seen_on_last_sketch(driver: &Driver, at: qymcad_math::Point2) -> Result<qymcad_math::Point3, DriverError> {
    use qymcad_ops::DerivedFacts as _;
    let sketch = driver.harness().read(|read| read.doc().sketches().iter().last().map(|sketch| sketch.id)).flatten();
    let seen = |read: qymcad_session::SessionView<'_>| {
        sketch.and_then(|sketch| read.facts().sketch_plane(sketch)).map(|plane| plane.lift(at))
    };
    driver.harness().read(seen).flatten().ok_or(DriverError::NoOpenSketch)
}

/// What a sketch on the top of the block holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    /// A line from (5, 5) to (25, 5): what an engraving runs along.
    Line,
    /// A rectangle from (5, 3) to (25, 7): a stroke 4 mm wide a V-carving carves.
    Stroke,
    /// A circle of radius 3 about (10, 10) and a lone point at (30, 20): places of holes a drilling drills.
    Spots,
    /// An arc of radius 10 about (15, 15) from (5, 15) by (15, 5) to (21, 7).
    Arc,
    /// A circle of radius 10 about (15, 15).
    Circle,
    /// An ellipse about (15, 12), its major radius 10 along X and its minor 7.
    Ellipse,
    /// A spline through (5, 4.4), (10, 4), (20, 6) and (25, 5.6), bent gently enough for a cutter to be led onto it.
    Spline,
}

/// The centre of the circle of [`Drawn::Spots`], on the sheet of its sketch.
pub const SPOT_CIRCLE: qymcad_math::Point2 = qymcad_math::Point2 { x: 10.0, y: 10.0 };
/// The radius of that circle.
pub const SPOT_RADIUS: f64 = 3.0;
/// The lone point of [`Drawn::Spots`], on the sheet of its sketch.
pub const LONE_SPOT: qymcad_math::Point2 = qymcad_math::Point2 { x: 30.0, y: 20.0 };

/// THE BLOCK WITH A LINE OF A SKETCH ON A SETUP: [`sketched_block_on_setup`] of [`Drawn::Line`].
pub(super) fn lined_block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    sketched_block_on_setup(driver, setup, Drawn::Line)
}

/// THE BLOCK WITH A SKETCH ON A SETUP: the block brought into the Machining by a click on its top, the CAD worked in
/// again to draw a sketch on its top holding `drawn`, the Machining chosen again and a setup made by a click on the top
/// of the copy at (35, 25); nothing selected. The sketch is the part's, in the CAD.
pub(super) fn sketched_block_on_setup(driver: &mut Driver, setup: Setup, drawn: Drawn) -> Result<(), DriverError> {
    block_in_machining(driver, setup)?;
    leave_machining(driver)?;
    super::steps::sketch_on(driver, Aim::Face(qymcad_tool::kit::BLOCK.top()))?;
    let at = |x: f64, y: f64| qymcad_math::Point2 { x, y };
    match drawn {
        Drawn::Line => super::steps::lines(driver, &[at(5.0, 5.0), at(25.0, 5.0)])?,
        Drawn::Stroke => {
            super::steps::rectangle(driver, Corners { from: at(5.0, 3.0), to: at(25.0, 7.0) })?;
        }
        Drawn::Spots => {
            super::steps::circle(driver, SPOT_CIRCLE, SPOT_RADIUS)?;
            super::steps::point(driver, LONE_SPOT)?;
        }
        Drawn::Arc => clicked(driver, code!("arc"), &[at(15.0, 15.0), at(5.0, 15.0), at(21.0, 7.0)])?,
        Drawn::Circle => super::steps::circle(driver, at(15.0, 15.0), 10.0)?,
        Drawn::Ellipse => clicked(driver, code!("ellipse"), &[at(15.0, 12.0), at(25.0, 12.0), at(15.0, 19.0)])?,
        Drawn::Spline => {
            clicked(driver, code!("spline"), &[at(5.0, 4.4), at(10.0, 4.0), at(20.0, 6.0), at(25.0, 5.6)])?;
        }
    }
    driver.finish_open()?;
    driver.clear_selection()?;
    driver.settle()?;
    press_machining(driver)?;
    driver.settle()?;
    let top = Aim::Face(qymcad_math::Point3 { x: 35.0, y: 25.0, z: qymcad_tool::kit::BLOCK.height });
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
}

/// A shape of the sketch drawn by the clicks of its tool `code`.
fn clicked(driver: &mut Driver, code: qymcad_tool::Code, at: &[qymcad_math::Point2]) -> Result<(), DriverError> {
    let tool = driver.tool(super::steps::SKETCH, code)?;
    driver.use_tool(&crate::person::ToolUse::drawn(tool, at.iter().copied().map(Aim::Sheet).collect()))
}

/// THE BLOCK WITH ITS SKETCH SELECTED ON A SETUP: [`lined_block_on_setup`], the CAD worked in, the sketch of the line
/// selected by its row of the tree, and the Machining chosen again holding it selected.
pub(super) fn line_selected_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    sketch_selected_on_setup(driver, setup, Drawn::Line)
}

/// THE BLOCK WITH ITS SKETCH SELECTED ON A SETUP: [`sketched_block_on_setup`] of `drawn`, the CAD worked in, the sketch
/// selected by its row of the tree, and the Machining chosen again holding it selected.
pub(super) fn sketch_selected_on_setup(driver: &mut Driver, setup: Setup, drawn: Drawn) -> Result<(), DriverError> {
    sketched_block_on_setup(driver, setup, drawn)?;
    leave_machining(driver)?;
    let sketch = driver.harness().read(|read| read.doc().sketches().iter().last().map(|sketch| sketch.id)).flatten();
    driver.select_row(qymcad_doc::AnyId::Sketch(sketch.ok_or(DriverError::NoOpenSketch)?))?;
    driver.settle()?;
    press_machining(driver)
}

/// THE BLOCK AND A ROUND BODY ROUND IT, BOTH BROUGHT INTO THE MACHINING, as a person makes them: an assembly, the
/// block a part of it brought in by its top; back in the CAD a second part, [`qymcad_tool::kit::DRUM`] round the
/// block, brought in by its top - its copy laid beside the block on the table, as it stands round it in the CAD; the
/// Machining worked in with nothing selected.
pub(super) fn block_and_drum_in_machining(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    let drum = qymcad_tool::kit::DRUM;
    super::assembly::empty_assembly(driver, setup)?;
    block_part(driver, 0.0)?;
    machining_on(driver)?;
    bring_in_at(driver, &Aim::Face(qymcad_tool::kit::BLOCK.top()))?;
    leave_machining(driver)?;
    let round = Round { centre: drum.centre, radius: drum.radius };
    part_in_assembly(driver, |driver| cylinder(driver, round, drum.height))?;
    bring_in_at(driver, &Aim::Face(drum.top()))
}

/// THE BLOCK IN A ROUND BODY ON A SETUP: [`block_and_drum_in_machining`]; back in the CAD the block's sketch selected
/// by its row - the block is hidden in the drum there - and "Set up" run on it, "Body" chosen for the stock and the
/// copy of the drum clicked where it lies on the table, Enter.
pub(super) fn block_in_drum_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_and_drum_in_machining(driver, setup)?;
    leave_machining(driver)?;
    // the block is the part of the copy brought in first, and its sketch the one that part holds
    let not_made = || DriverError::SetupNotMade { said: None };
    let inner = machining_section(driver)
        .and_then(|section| section.parts().next().map(|entry| entry.part.source.component))
        .ok_or_else(not_made)?;
    run_on_sketch(driver, SketchRun { part: inner, command: code!("setup"), ends: RunEnds::InHand })?;
    let body =
        ModeIs { group: qymcad_tool::ModeKey::of(code!("stock")), choice: qymcad_tool::ChoiceKey::of(code!("body")) };
    driver.set_mode(&body)?;
    driver.settle()?;
    // the copy of the drum is laid aside on the table: its top is clicked where it lies
    let drum_copy = machining_section(driver).and_then(|section| section.parts().nth(1).map(|entry| entry.part.placed));
    driver.click_aim(&Aim::Face(drum_copy.ok_or_else(not_made)?.point(qymcad_tool::kit::DRUM.top())))?;
    driver.settle()?;
    driver.enter()?;
    driver.settle()?;
    if machining_section(driver).is_none_or(|section| section.setups().next().is_none()) {
        let said = driver.harness().told().last().map(|told| told.words.clone());
        return Err(DriverError::SetupNotMade { said });
    }
    driver.clear_selection()?;
    driver.settle()
}

/// THE BLOCK BROUGHT INTO THE MACHINING: the block built, the Machining turned on, its top clicked and brought in, the
/// Machining worked in with nothing selected.
pub(super) fn block_in_machining(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    super::part::block_fixture(driver, setup)?;
    machining_on(driver)?;
    bring_in_at(driver, &Aim::Face(qymcad_tool::kit::BLOCK.top()))
}

/// THE DATA OF THE MACHINING the document holds now: empty while it holds none, `None` while its bytes do not read.
#[must_use]
pub fn machining_section(driver: &Driver) -> Option<qymcad_cam::CamSection> {
    let code = qymcad_value::Code::new(qymcad::harness::MACHINING).ok()?;
    let section = driver.harness().read(|read| read.doc().section(&code).cloned()).flatten();
    section.map_or_else(|| Some(qymcad_cam::CamSection::default()), |held| qymcad_cam::read_section(held.main()).ok())
}

/// THE BOX OF THE FIRST COPY OF A PART the Machining holds, where it lies on the table; `None` with no copy, or one
/// never measured.
#[must_use]
pub fn first_copy_box(driver: &Driver) -> Option<qymcad_math::Span3> {
    let section = machining_section(driver)?;
    Some(section.parts().next()?.part.extent)
}

/// THE PLACE OF THE SETUP NEW WORK GOES INTO among the setups, from 0; `None` with no setup made.
#[must_use]
pub fn active_setup_place(driver: &Driver) -> Option<usize> {
    let section = machining_section(driver)?;
    let active = section.active_setup()?.id;
    section.setups().position(|entry| entry.id == active)
}

/// THE WORDS OF A ROW OF THE "WORK PLAN": the `place`-th (from 1) of the records named by `row` ("Contour 2").
#[must_use]
pub fn plan_row_words(driver: &Driver, row: Key, place: u32) -> String {
    driver.harness().say(&Phrase::new(row).with("number", Arg::count(place)))
}

/// The presses of "Write" the files still being made are waited for by, at most: a press while they are made says so
/// and writes nothing, and each press comes after the program came to rest.
const WRITE_TRIES: usize = 5;

/// The setup whose programs are written, by its place in the "Work plan" from 1, and the folder of programs beside the
/// saved project the person chooses for them.
#[derive(Clone, Copy, Debug)]
pub struct ProgramsInto<'a> {
    /// The place of the setup in the plan, from 1.
    pub setup: u32,
    /// The folder of programs, beside the saved project.
    pub folder: &'a std::path::Path,
}

/// THE PROGRAMS OF A SETUP WRITTEN AS A PERSON WRITES THEM: "Write the program" of the menu of its row opens the window
/// "Programs" on it; "Write" with no folder asks for one - answered with the folder - and is pressed again, as again
/// while the files are still being made; the window is closed by its cross so the plan stands uncovered. The names of
/// the files of the folder, in order.
///
/// # Errors
///
/// The first gesture that could not be made; [`DriverError::ProgramsWritten`] when no file stands in the folder after
/// every press.
pub fn programs_written(driver: &mut Driver, into: ProgramsInto<'_>) -> Result<Vec<String>, DriverError> {
    let row = plan_row_words(driver, key!("cam-plan-setup-row"), into.setup);
    driver.row_menu(crate::RowEntry { words: &row, entry: key!("cam-menu-write") })?;
    driver.settle()?;
    let title = driver.say(key!("cam-programs-title"));
    let making = driver.say(key!("cam-programs-making"));
    for _ in 0..WRITE_TRIES {
        if write_pressed(driver, into.folder, &making)? == Pressed::Done {
            break;
        }
    }
    let names = files_in(into.folder);
    driver.close_window(&title)?;
    driver.settle()?;
    if names.is_empty() {
        let operations = machining_section(driver).map_or(0, |section| section.operations().count());
        return Err(DriverError::ProgramsWritten { files: 0, operations });
    }
    Ok(names)
}

/// What a press of "Write" asks next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    /// The press is made again: the folder was asked for, or the files were still being made.
    Again,
    /// It wrote, or was refused in words.
    Done,
}

/// "WRITE" PRESSED IN THE WINDOW "PROGRAMS" ONCE: a folder asked for is answered with `folder`; whether the press is
/// made again - the folder was asked for, or the files were still being made (`making` said).
fn write_pressed(driver: &mut Driver, folder: &std::path::Path, making: &str) -> Result<Pressed, DriverError> {
    let asked = driver.harness().os().asked().len();
    let said = driver.harness().told_count();
    driver.press(key!("cam-program-write"))?;
    driver.settle()?;
    if driver.harness().os().asked().len() > asked {
        driver.answer_file(folder)?;
        driver.settle()?;
        return Ok(Pressed::Again);
    }
    let made = driver.harness().words_since(said).iter().all(|words| words != making);
    Ok(if made { Pressed::Done } else { Pressed::Again })
}

/// THE NAMES OF THE FILES OF `folder` A PERSON SEES, in order: a hidden one - the ledger of the files the program
/// wrote there - left out; none for a folder that does not read.
#[must_use]
pub fn files_in(folder: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok);
    let mut names: Vec<String> = entries
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// THE SETUP STANDING `place`-th (from 1) IN THE "WORK PLAN" CHOSEN in the group "Setup" of the bar of the operation or
/// the manual step in hand.
///
/// # Errors
///
/// No setup of that place; the choice is not on the bar.
pub fn choose_setup(driver: &mut Driver, place: u32) -> Result<(), DriverError> {
    let absent = || DriverError::NotACode { code: "setup" };
    let at = usize::try_from(place).ok().and_then(|place| place.checked_sub(1)).ok_or_else(absent)?;
    let section = machining_section(driver).ok_or_else(absent)?;
    let setup = section.setups().nth(at).ok_or_else(absent)?.id;
    let choice = qymcad_tool::ChoiceKey::new(&format!("setup-{}", setup.raw())).map_err(|_| absent())?;
    let group = qymcad_tool::ModeKey::of(code!("setup"));
    driver.set_mode(&ModeIs { group, choice })
}

/// A row of the "Work plan" carried above another: the words of each.
#[derive(Clone, Copy, Debug)]
pub struct RowCarried<'a> {
    /// The words of the row carried.
    pub row: &'a str,
    /// The words of the row it is let go above.
    pub above: &'a str,
}

/// A ROW OF THE "WORK PLAN" DRAGGED onto the top edge of another, the program let come to rest: it stands before it.
///
/// # Errors
/// [`DriverError::NoSuchWords`] for a row not shown; a drag that could not be made.
pub fn carry_plan_row(driver: &mut Driver, carried: RowCarried<'_>) -> Result<(), DriverError> {
    let place = |driver: &Driver, words: &str| {
        let bounds = driver.widget(words).and_then(|node| node.bounds);
        bounds.ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })
    };
    let row = place(driver, carried.row)?;
    let above = place(driver, carried.above)?;
    let path = crate::driver::DragPath {
        from: row.center(),
        to: egui::pos2(above.center().x, above.top() + 2.0),
        button: crate::driver::Button::Primary,
        steps: None,
    };
    driver.drag(&path)?;
    driver.settle()
}

/// A MANUAL STEP PUT AFTER THE LAST ROW OF THE PLAN: its tool taken, `words` typed, Enter.
///
/// # Errors
/// The first gesture that could not be made.
pub fn manual_step(driver: &mut Driver, words: &str) -> Result<(), DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("manual"))?;
    driver.settle()?;
    driver.type_field(&qymcad_tool::FieldKey::of(code!("words")), words)?;
    driver.enter()?;
    driver.settle()
}

/// THE WORDS OF THE ROW OF `tool` in the panel of the tools: its number and its cutter ("T1 Flat end mill 6 mm, 2
/// flutes").
#[must_use]
pub fn tool_row_words(driver: &Driver, tool: &qymcad_cam::CamTool) -> String {
    let name = qymcad_tooling::shown_tool(&tool.record);
    let row = Phrase::new(key!("cam-tool-row")).with("number", Arg::count(tool.number)).with("name", Arg::from(name));
    driver.harness().say(&row)
}

/// THE NUMBER OF A TOOL TYPED ON ITS CARD in the panel "Tools", its card unfolded first where it is folded, Enter.
///
/// # Errors
///
/// The panel shows no card of `tool`, or its card no field of the number.
pub fn number_tool(driver: &mut Driver, tool: &qymcad_cam::CamTool, number: &str) -> Result<(), DriverError> {
    let words = driver.say(key!("cam-tool-card-number"));
    let caption = on_tool_card(driver, tool, &words)?;
    // the field stands after its caption: a click on the caption gives nothing the keyboard
    let field = driver.field_beside(caption, |_| true).and_then(|node| node.bounds);
    driver.click(field.ok_or(DriverError::NoSuchWords { words })?.center())?;
    driver.replace_text(number)?;
    driver.enter()?;
    driver.settle()
}

/// THE BUTTON `key` OF THE CARD OF `tool` in the panel "Tools" pressed, its card unfolded first where it is folded.
///
/// # Errors
///
/// The panel shows no card of `tool`, or its card no such button.
pub fn press_on_tool_card(driver: &mut Driver, tool: &qymcad_cam::CamTool, key: Key) -> Result<(), DriverError> {
    let words = driver.say(key);
    let button = on_tool_card(driver, tool, &words)?;
    driver.click(button.center())?;
    driver.settle()
}

/// Where `words` stand on the card of `tool`: the first such words between its title and the title of the card under
/// it, the card unfolded by a click on its title where none stand there. A title is the lowest widget of its words:
/// the live list of a bar in hand names a tool the same way, above the panels.
fn on_tool_card(driver: &mut Driver, tool: &qymcad_cam::CamTool, words: &str) -> Result<egui::Rect, DriverError> {
    let title_of = |driver: &Driver, of: &qymcad_cam::CamTool| {
        let found = driver.widgets(&tool_row_words(driver, of)).into_iter().filter_map(|node| node.bounds);
        found.max_by(|a, b| a.top().total_cmp(&b.top()))
    };
    let within = |driver: &Driver| -> Result<Option<egui::Rect>, DriverError> {
        let name = tool_row_words(driver, tool);
        let title = title_of(driver, tool).ok_or(DriverError::NoSuchWords { words: name })?;
        let others = machining_section(driver).map(|section| {
            let titles =
                section.tools().filter(|entry| entry.tool != tool).filter_map(|entry| title_of(driver, entry.tool));
            titles.map(|at| at.top()).filter(|top| *top > title.top()).fold(f32::INFINITY, f32::min)
        });
        let below = others.unwrap_or(f32::INFINITY);
        let found = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
        let found = found.filter(|at| at.top() > title.top() && at.top() < below);
        Ok(found.min_by(|a, b| a.top().total_cmp(&b.top())))
    };
    if within(driver)?.is_none() {
        let name = tool_row_words(driver, tool);
        let title = title_of(driver, tool).ok_or(DriverError::NoSuchWords { words: name })?;
        driver.click(title.center())?;
        driver.settle()?;
    }
    within(driver)?.ok_or_else(|| DriverError::NoSuchWords { words: words.to_owned() })
}

/// The volume of what the view shows laid by the Machining under `tag`, mm^3: what a person sees of the stock of a
/// simulation, of its cutter, or of the copies.
///
/// # Errors
/// The view is not laid yet.
pub fn laid_volume(driver: &mut Driver, tag: &str) -> Result<f64, DriverError> {
    let view = driver.view()?;
    let laid = |item: &qymcad_scene::SceneItem| match item.item() {
        qymcad_doc::ItemRef::Laid(laid) => laid.kind() == qymcad_doc::LaidKind::of(tag),
        qymcad_doc::ItemRef::Record(_) | qymcad_doc::ItemRef::Body(_) => false,
    };
    Ok(view.scene.items().iter().filter(|item| laid(item)).map(|item| item.built().mesh().volume()).sum())
}
