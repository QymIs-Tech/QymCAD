//! The fixtures of the Machining: a part brought into it, worked in. The one job owned here: the gestures that turn the
//! Machining on, choose it and bring the selection in - the ones the chain of real use takes too - and what the checks
//! read back of it: its section and the words of a row of its table of tools.

use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ModeIs, code};

use super::Setup;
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
/// Enter.
///
/// # Errors
/// The first gesture that could not be made.
pub fn choose_machine(driver: &mut Driver, chosen: &ModeIs) -> Result<(), DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("machine"))?;
    driver.settle()?;
    driver.set_mode(chosen)?;
    driver.enter()?;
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
    match run.ends {
        RunEnds::InHand => Ok(()),
        RunEnds::Applied => {
            driver.enter()?;
            driver.settle()?;
            driver.clear_selection()?;
            driver.settle()
        }
    }
}

/// THE BLOCK ON A SETUP: the block brought into the Machining, the top of its copy clicked, "Set up" run on it and
/// Enter pressed - the setup as the tool offers it; nothing selected.
pub(super) fn block_on_setup(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_in_machining(driver, setup)?;
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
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
            super::steps::rectangle(driver, super::steps::Corners { from: at(5.0, 3.0), to: at(25.0, 7.0) })?;
        }
        Drawn::Spots => {
            super::steps::circle(driver, SPOT_CIRCLE, SPOT_RADIUS)?;
            super::steps::point(driver, LONE_SPOT)?;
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

/// THE PLACE OF THE SETUP NEW WORK GOES INTO among the setups, from 0; `None` with no setup made.
#[must_use]
pub fn active_setup_place(driver: &Driver) -> Option<usize> {
    let section = machining_section(driver)?;
    let active = section.active_setup()?.id;
    section.setups().position(|entry| entry.id == active)
}

/// THE WORDS OF A ROW OF THE "WORK PLAN": the `place`-th (from 1) of the records named by `row` ("Contour 2").
#[must_use]
pub fn plan_row_words(driver: &Driver, row: qymcad_phrase::Key, place: u32) -> String {
    driver.harness().say(&Phrase::new(row).with("number", Arg::count(place)))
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
    let caption = driver.say(key!("cam-tool-card-number"));
    if driver.field_in_panels(&caption).is_none() {
        // the title of the card is the name its row of the list shows, under the list
        let words = tool_row_words(driver, tool);
        let title = driver.widgets(&words).into_iter().filter_map(|node| node.bounds);
        let title = title.max_by(|a, b| a.top().total_cmp(&b.top()));
        driver.click(title.ok_or(DriverError::NoSuchWords { words })?.center())?;
        driver.settle()?;
    }
    let field = driver.field_in_panels(&caption).and_then(|node| node.bounds);
    driver.click(field.ok_or(DriverError::NoSuchWords { words: caption })?.center())?;
    driver.replace_text(number)?;
    driver.enter()?;
    driver.settle()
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
