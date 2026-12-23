//! THE MACHINING OF THE CHAIN OF REAL USE: the Machining switched on on the page of the add-ons, chosen on the path
//! bar, the side of the housing clicked and brought in, its copy found in the Machining's section of the document, a
//! setup made of the copy, its rim chamfered and the chamfer undone, a contour cut inside its floor along its inner
//! wall, its floor cleared as an adaptive pocket, its sketch selected in the CAD, engraved, V-carved and the carving
//! undone, and the window given back to the CAD.
//! On a project of their own the holes of two parts are drilled by one command (`drill_steps`).
//! The one job owned here: the steps of the Machining.

use qymcad_cam::{OpCopies, OpZero};
use qymcad_doc::AnyId;
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, Said as _, key};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};
use qymcad_toolpath::{Coolant, SpindleTurn};

use super::{HOUSING_DEPTH, HOUSING_TALLER, HOUSING_WIDTH};

mod chosen;
mod drill_steps;
mod lay_steps;
mod setup_steps;
mod surface_steps;

pub(super) use drill_steps::holes_of_two_parts;

use chosen::{cleared_adaptive, faced_from_its_feed_height, faced_staying_down, led_in_by_an_arc};
use surface_steps::{colour_by_what_is_left, cut_over_and_undo};

/// The floor of the housing shelled 2 from its top: its bottom stands 2 thick.
const FLOOR: f64 = 2.0;
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::machining::{
    ProgramsInto, RowCarried, RunEnds, RunOn, SketchRun, active_setup_place, bring_in_at, carry_plan_row,
    choose_machine, choose_setup, laid_volume, machining_on, machining_section, manual_step, number_tool,
    plan_row_words, press_machining, programs_written, run_on, run_on_sketch, tool_row_words,
};
use crate::person::RowEntry;

/// THE HOUSING BROUGHT INTO THE MACHINING AND SET UP: switched on, chosen, the side of the housing selected and brought
/// in as one step, the copy measured as the housing, its copy in the section; its copy clicked and a setup made of it,
/// one record more; the inner wall cut as a contour inside its floor, one record more; the CAD worked in again after.
pub(super) fn bring_the_housing_in(driver: &mut Driver, watch: &mut Watch, housing: Option<AnyId>) {
    let on = machining_on(driver).map(|()| StepKind::Look);
    watch.step(driver, "the Machining switched on", on);
    // the right side of the housing, which the view stands facing: its front has holes the lid behind them shows
    // through, and a click there picks the lid
    let side = Aim::Face(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_TALLER / 2.0 });
    let brought = bring_in_at(driver, &side).and_then(|()| the_housing_brought(driver));
    watch.step(driver, "the housing brought into the Machining", brought);
    if let Some(housing) = housing {
        let chosen = bring_another_by_the_window(driver, housing);
        watch.step(driver, "another part brought in from the window of the parts", chosen);
        let undone = driver.undo().and_then(|()| holds(driver, 1));
        watch.step(driver, "that part taken out again by an undo", undone.map(|_| StepKind::Undo));
    }
    lay_steps::laid_and_undone(driver, watch, &side);
    let set_up = run_on(driver, RunOn { aim: &side, command: code!("setup"), ends: RunEnds::Applied })
        .and_then(|()| holds(driver, 2));
    watch.step(driver, "a setup made of the copy of the housing", set_up);
    setup_steps::change_and_set_down(driver, watch, &side);
    compare_and_clamp(driver, watch, &side);
    activate_the_first_of_two(driver, watch, &side);
    face_and_undo(driver, watch);
    let chamfered = chamfer_the_rim(driver).and_then(|()| holds(driver, 3));
    watch.step(
        driver,
        "the edges of the rim of the housing chamfered by a cone, outside and round its opening",
        chamfered,
    );
    let unchamfered = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the chamfer undone", unchamfered.map(|_| StepKind::Undo));
    let by_an_arc = ModeIs { group: ModeKey::of(code!("lead-in")), choice: ChoiceKey::of(code!("arc")) };
    let contour = Cut {
        command: code!("contour"),
        switch: Some(key!("cam-contour-inside")),
        tool: None,
        choice: Some(by_an_arc),
    };
    let contoured =
        cut_the_floor(driver, &contour).and_then(|()| led_in_by_an_arc(driver)).and_then(|()| holds(driver, 3));
    watch.step(
        driver,
        "the inner wall of the housing's copy cut as a contour inside its floor, 10 deep, led in by an arc",
        contoured,
    );
    pattern_and_undo(driver, watch);
    let contours = first_tool(driver).map(|id| format!("tool-{}", id.raw()));
    let adaptive = ModeIs { group: ModeKey::of(code!("clearing")), choice: ChoiceKey::of(code!("adaptive")) };
    let pocket = Cut { command: code!("pocket"), switch: None, tool: contours.as_deref(), choice: Some(adaptive) };
    let cleared = cut_the_floor(driver, &pocket)
        .and_then(|()| cleared_adaptive(driver))
        .and_then(|()| holds(driver, 4))
        .and_then(|kind| one_tool(driver, kind));
    watch.step(
        driver,
        "the floor of the housing's copy cleared as an adaptive pocket, 10 deep, by the tool of the contour",
        cleared,
    );
    let kept = put_the_pocket_in_its_setup(driver);
    watch.step(
        driver,
        "the pocket reopened, put in the housing's setup, cooled by a flood, its spindle turned counter-clockwise, its Z zero as set",
        kept,
    );
    let carried = carry_the_pocket_first(driver);
    watch.step(driver, "the row of the pocket dragged above the contour: the pocket cut first, one step", carried);
    let named = name_the_pocket(driver);
    watch.step(driver, "the pocket named over its row of the plan, one step", named);
    let unnamed = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 4));
    watch.step(driver, "the name undone", unnamed.map(|_| StepKind::Undo));
    let ticked = setup_steps::hide_and_show_the_setup(driver);
    watch.step(driver, "the tick of the setup taken off and put on again: its paths go and come back", ticked);
    number_and_template(driver, watch);
    let none_from_top = no_holes_from_the_top(driver).and_then(|()| holds(driver, 4));
    watch.step(
        driver,
        "holes sought on the housing: its front holes run along Y, none is drilled from the top",
        none_from_top,
    );
    if let Some(housing) = housing {
        work_the_sketch(driver, watch, housing);
        cut_over_and_undo(driver, watch, &side);
    }
    let machine = choose_the_machine(driver, if housing.is_some() { 5 } else { 4 });
    watch.step(driver, "the project written for the router of any size, chosen on the bar of the machine", machine);
    let records = if housing.is_some() { 6 } else { 5 };
    let typed = manual_step(driver, BY_HAND).and_then(|()| holds_files(driver, SectionHeld { sides: 3, records }));
    watch.step(driver, "a manual step typed, standing last in the plan", typed);
    let led = carry_the_step_first(driver);
    watch.step(driver, "the manual step dragged above the first operation, which keeps its name", led);
    let played = play_the_setup(driver);
    watch.step(driver, "the setup simulated to its end: less of the stock is left, the document untouched", played);
    let coloured = colour_by_what_is_left(driver);
    watch.step(driver, "the setup simulated again, its stock coloured by what is left on the part", coloured);
    copy_into_the_libraries(driver, watch);
    let written = write_the_setup(driver);
    watch.step(driver, "the programs of the setup written into a folder, one for each operation", written);
    let back_to_cad = press_machining(driver).map(|()| StepKind::Look);
    watch.step(driver, "the CAD worked in again", back_to_cad);
}

/// THE SKETCH UNDER THE HOUSING WORKED: a slot along it out of reach of the flutes said and not made; the centre of
/// its rectangle drilled through the housing and undone; the sketch selected by its row in the CAD and engraved, one
/// record more; selected again and V-carved, one more, and undone.
fn work_the_sketch(driver: &mut Driver, watch: &mut Watch, housing: AnyId) {
    let too_deep = slot_out_of_reach(driver, housing);
    watch.step(
        driver,
        "a slot along the sketch under the housing, out of reach of the flutes: said, not made",
        too_deep,
    );
    // the lone point of the sketch, the centre of its rectangle, drilled through the housing
    let drilled = run_on_the_sketch(driver, housing, code!("drill")).and_then(|()| holds(driver, 5));
    watch.step(driver, "the sketch of the housing drilled at the centre of its rectangle", drilled);
    let undrilled = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 4));
    watch.step(driver, "the drilling of the sketch undone", undrilled.map(|_| StepKind::Undo));
    let engraved = run_on_the_sketch(driver, housing, code!("engrave")).and_then(|()| holds(driver, 5));
    watch.step(driver, "the sketch of the housing selected by its row in the CAD and engraved", engraved);
    let carved = run_on_the_sketch(driver, housing, code!("v-carve")).and_then(|()| holds(driver, 6));
    watch.step(driver, "the sketch of the housing selected again and V-carved, its floor cleared by the cone", carved);
    let uncarved = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 5));
    watch.step(driver, "the V-carving undone", uncarved.map(|_| StepKind::Undo));
    let projected = run_on_the_sketch(driver, housing, code!("project")).and_then(|()| holds(driver, 6));
    watch.step(driver, "the sketch of the housing selected again and cut into its surface from above", projected);
    let taken_back = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 5));
    watch.step(driver, "the drawing on the surface undone", taken_back.map(|_| StepKind::Undo));
}

/// ANOTHER PART THAN `housing` BROUGHT IN FROM THE WINDOW OF THE PARTS: the command with nothing selected opens it, the
/// row of the part double-clicked brings the part in as one step, and Esc closes the window.
fn bring_another_by_the_window(driver: &mut Driver, housing: AnyId) -> Result<StepKind, DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in"))?;
    driver.settle()?;
    let title = driver.say(key!("cam-import-title"));
    let window = driver.window(&title).ok_or(DriverError::NoSuchWords { words: title })?;
    let others = driver.harness().read(|read| {
        let parts = read.doc().components().store().iter();
        let parts = parts.filter(|part| part.kind == qymcad_doc::ComponentKind::Part);
        parts.map(|part| AnyId::Component(part.id)).filter(|id| *id != housing).collect::<Vec<_>>()
    });
    let names = others.unwrap_or_default().into_iter().filter_map(|part| driver.row_words(part).ok());
    let in_window = |words: &String| {
        let shown = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
        shown.into_iter().find(|rect| window.contains(rect.center()))
    };
    let row = names.into_iter().find_map(|name| in_window(&name));
    let row = row.ok_or_else(|| DriverError::NoSuchWords { words: "another part in the window".to_owned() })?;
    driver.double_click(row.center())?;
    holds_files(driver, SectionHeld { sides: 2, records: 2 })?;
    driver.escape()?;
    driver.settle()?;
    Ok(StepKind::Edit)
}

/// THE WINDOW OF THE LIBRARIES WORKED: a controller copied as the person's own and deleted, a built-in cutter copied,
/// written, deleted and written again.
fn copy_into_the_libraries(driver: &mut Driver, watch: &mut Watch) {
    let edited = copy_the_controller(driver);
    watch.step(driver, "a controller copied as the person's own on the tab of the controllers", edited);
    let cutter = copy_a_cutter(driver);
    watch.step(
        driver,
        "a built-in cutter copied into the person's library, written, deleted and written again",
        cutter,
    );
}

/// THE CONTROLLER GRBL COPIED AS THE PERSON'S OWN on the tab of the controllers of the window of the libraries and
/// the copy deleted after the question: the shelf holds it, then does not, the document untouched.
fn copy_the_controller(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("kits"))?;
    driver.settle()?;
    driver.press(key!("cam-kits-controllers"))?;
    driver.settle()?;
    driver.press_words("GRBL 1.1")?;
    driver.press(key!("cam-kit-copy"))?;
    driver.settle()?;
    driver.press_words("GRBL 1.1 (copy)")?;
    driver.press(key!("cam-kit-delete"))?;
    driver.settle()?;
    driver.press(key!("confirm-yes"))?;
    driver.settle()?;
    if driver.widget("GRBL 1.1 (copy)").is_some() {
        return Err(DriverError::StillShown { words: "GRBL 1.1 (copy)".to_owned() });
    }
    // the window leaves with the workbench
    press_machining(driver)?;
    press_machining(driver).map(|()| StepKind::Look)
}

/// A BUILT-IN CUTTER COPIED AS THE PERSON'S OWN on the tab of the cutters of the window of the libraries and written:
/// the person's folder holds it; the copy deleted and written again leaves none there, the document untouched.
fn copy_a_cutter(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("kits"))?;
    driver.settle()?;
    driver.press(key!("cam-lib-cutters"))?;
    driver.settle()?;
    driver.press_words("Flat end mill 8 mm, 2 flutes")?;
    driver.settle()?;
    driver.press(key!("cam-kit-copy"))?;
    driver.settle()?;
    driver.press(key!("cam-kit-save"))?;
    driver.settle()?;
    let copied = own_cutters(driver);
    driver.press(key!("cam-kit-delete"))?;
    driver.settle()?;
    driver.press(key!("cam-kit-save"))?;
    driver.settle()?;
    let left = own_cutters(driver);
    if copied != 1 || left != 0 {
        // the window is closed first, so the steps after this one start where they would have
        press_machining(driver)?;
        press_machining(driver)?;
        return Err(DriverError::OwnRecordsHeld { copied, left });
    }
    // the window leaves with the workbench
    press_machining(driver)?;
    press_machining(driver).map(|()| StepKind::Look)
}

/// How many cutters the libraries of cutters of the person's folder hold, read by the shelf.
fn own_cutters(driver: &Driver) -> usize {
    let home = qymcad_home::Home::under(driver.home().path().to_path_buf());
    let shelf = qymcad_home::ResourceShelf::<qymcad_tooling::ToolLibrary>::load(&home, &[]);
    shelf.items.iter().map(|shelved| shelved.item.records().len()).sum()
}

/// A cut of the floor of the housing: its command, the switch ticked where one is named, the tool chosen on its bar
/// by its key where one is named, a choice of its box made where one is named.
struct Cut<'a> {
    command: qymcad_value::Code,
    switch: Option<qymcad_phrase::Key>,
    tool: Option<&'a str>,
    choice: Option<ModeIs>,
}

/// THE STOCK OVER THE HOUSING FACED, its rows one way, staying down between levels, and undone.
fn face_and_undo(driver: &mut Driver, watch: &mut Watch) {
    let stay_down = ModeIs { group: ModeKey::of(code!("between")), choice: ChoiceKey::of(code!("stay-down")) };
    let faced = cut_the_floor(
        driver,
        &Cut { command: code!("face"), switch: Some(key!("cam-face-one-way")), tool: None, choice: Some(stay_down) },
    )
    .and_then(|()| faced_staying_down(driver))
    .and_then(|()| faced_from_its_feed_height(driver))
    .and_then(|()| holds(driver, 3));
    watch.step(
        driver,
        "the stock over the housing faced 10 deep, its rows one way, staying down between levels",
        faced,
    );
    let unfaced = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the facing undone", unfaced.map(|_| StepKind::Undo));
}

/// The first tool of the table of the Machining's section.
fn first_tool(driver: &Driver) -> Option<qymcad_cam::CamToolId> {
    machining_section(driver)?.tools().next().map(|entry| entry.id)
}

/// Whether the table of tools holds one tool: the pocket cut with the tool of the contour put none in.
fn one_tool(driver: &Driver, kind: StepKind) -> Result<StepKind, DriverError> {
    let count = machining_section(driver).map_or(0, |section| section.tools().count());
    if count == 1 { Ok(kind) } else { Err(DriverError::ToolsHeld { count }) }
}

/// THE SETUP OF THE POCKET CHOSEN ON ITS BAR: its row double-clicked, the setup of the housing chosen in the group
/// "Setup", the flood in the group "Coolant" and counter-clockwise in "Spindle turn", Enter - the pocket stands in it,
/// no record more, cooled, turned and touched off so by itself, still adaptive.
fn put_the_pocket_in_its_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let words = plan_row_words(driver, key!("cam-plan-pocket-row"), 2);
    driver.double_click_words(&words)?;
    driver.settle()?;
    choose_setup(driver, 1)?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("coolant")), choice: ChoiceKey::of(code!("flood")) })?;
    let counter = ModeIs { group: ModeKey::of(code!("spindle-turn")), choice: ChoiceKey::of(code!("counter")) };
    driver.set_mode(&counter)?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("op-zero")), choice: ChoiceKey::of(code!("as-set")) })?;
    driver.enter()?;
    driver.settle()?;
    let found: Vec<Coolant> = machining_section(driver)
        .map_or_else(Vec::new, |section| section.operations().map(|entry| entry.op.coolant).collect());
    if found != [Coolant::Off, Coolant::Flood] {
        return Err(DriverError::NotCooled { found });
    }
    let turns: Vec<SpindleTurn> = machining_section(driver)
        .map_or_else(Vec::new, |section| section.operations().map(|entry| entry.op.turn).collect());
    if turns != [SpindleTurn::Clockwise, SpindleTurn::CounterClockwise] {
        return Err(DriverError::NotTurned { found: turns });
    }
    let zeros: Vec<OpZero> = machining_section(driver)
        .map_or_else(Vec::new, |section| section.operations().map(|entry| entry.op.zero).collect());
    if zeros != [OpZero::AsSetup, OpZero::AsSet] {
        return Err(DriverError::NotTouchedOff { found: zeros });
    }
    cleared_adaptive(driver).and_then(|()| holds(driver, 4))
}

/// THE ORDER OF THE OPERATIONS CHANGED IN THE PLAN: the row of the pocket, second, dragged onto the top edge of the row
/// of the contour - the pocket is cut first, as one step.
fn carry_the_pocket_first(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let order = |driver: &Driver| -> Vec<u64> {
        machining_section(driver)
            .map_or_else(Vec::new, |section| section.operations().map(|entry| entry.id.raw()).collect())
    };
    let before = order(driver);
    let pocket = plan_row_words(driver, key!("cam-plan-pocket-row"), 2);
    let contour = plan_row_words(driver, key!("cam-plan-contour-row"), 1);
    carry_plan_row(driver, RowCarried { row: &pocket, above: &contour })?;
    let carried = order(driver);
    let first_carried = before.len() == 2 && carried == vec![before[1], before[0]];
    if first_carried { Ok(StepKind::Edit) } else { Err(DriverError::OrderNotCarried { before, carried }) }
}

/// THE PANEL "TOOLS" LISTS THE TOOL OF THE TABLE by its number and its cutter ("T1 Flat end mill 6 mm, 2 flutes").
fn tool_listed(driver: &Driver) -> Result<StepKind, DriverError> {
    let section = machining_section(driver).ok_or(DriverError::ToolsHeld { count: 0 })?;
    let tool = section.tools().next().ok_or(DriverError::ToolsHeld { count: 0 })?;
    let words = tool_row_words(driver, tool.tool);
    if driver.widget(&words).is_some() { Ok(StepKind::Look) } else { Err(DriverError::NoSuchWords { words }) }
}

/// The feed the floor of the housing is cut at, mm/min.
const CUT_FEED: &str = "650";
/// How long the flutes of the end mill a slot is offered are, mm.
const FLUTES: f64 = 22.0;
/// The number typed on the card of the tool.
const CHANGER_PLACE: &str = "5";

/// THE TOOL OF THE TABLE GIVEN ANOTHER NUMBER on its card: the contour and the pocket cut with it as before.
fn number_the_tool(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let first = |driver: &Driver| {
        machining_section(driver).and_then(|section| section.tools().next().map(|entry| entry.tool.clone()))
    };
    let tool = first(driver).ok_or(DriverError::ToolsHeld { count: 0 })?;
    number_tool(driver, &tool, CHANGER_PLACE)?;
    let words = tool_row_words(driver, &first(driver).ok_or(DriverError::ToolsHeld { count: 0 })?);
    if words.contains(&format!("T{CHANGER_PLACE}")) {
        holds(driver, 4)
    } else {
        Err(DriverError::NoSuchWords { words })
    }
}

/// THE FLOOR OF THE HOUSING CUT by the command of `cut`, the view turned to look down into it - its walls hide its
/// floor from the home view, and its rim, 2 mm wide, is taken by its edges at a click: the floor of its copy clicked,
/// the command run on it, its switch ticked, its tool and its choice taken where they are named, the depth typed 10
/// from the top of the stock (the floor lies deeper than the 22 mm the cutter cuts with) and the feed [`CUT_FEED`],
/// Enter; the view turned home after.
fn cut_the_floor(driver: &mut Driver, cut: &Cut<'_>) -> Result<(), DriverError> {
    driver.looking_from(qymcad_view::StandardView::Top, |driver| {
        let floor = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: FLOOR });
        run_on(driver, RunOn { aim: &floor, command: cut.command.clone(), ends: RunEnds::InHand })?;
        if let Some(switch) = cut.switch {
            driver.press(switch)?;
            driver.settle()?;
        }
        if let Some(tool) = cut.tool {
            let choice = qymcad_value::Code::new(tool).map_err(|_| DriverError::NotACode { code: "tool" })?;
            let group = ModeKey::of(code!("tool"));
            driver.set_mode(&ModeIs { group, choice: ChoiceKey::of(choice) })?;
        }
        if let Some(choice) = &cut.choice {
            driver.set_mode(choice)?;
        }
        driver.type_field(&FieldKey::of(code!("depth")), "10")?;
        driver.type_field(&FieldKey::of(code!("feed-height")), "2")?;
        driver.type_field(&FieldKey::of(code!("feed")), CUT_FEED)?;
        driver.enter()?;
        driver.settle()?;
        driver.clear_selection()?;
        driver.settle()
    })
}

/// THE RIM OF THE HOUSING CHAMFERED: its top clicked from above at the back, where it stands 2 wide between the
/// outside and the opening, "Chamfer" run on it and Enter: a cone along its outline outside and round its opening.
fn chamfer_the_rim(driver: &mut Driver) -> Result<(), DriverError> {
    driver.looking_from(qymcad_view::StandardView::Top, |driver| {
        let rim = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH - 1.0, z: HOUSING_TALLER });
        zoomed_onto_the_rim(driver)?;
        run_on(driver, RunOn { aim: &rim, command: code!("chamfer"), ends: RunEnds::InHand })?;
        driver.enter()?;
        driver.settle()?;
        driver.clear_selection()?;
        driver.settle()
    })
}

/// How wide the rim of the housing stands on the screen before it is clicked, logical points: wide enough that a click
/// in its middle picks its face, not one of its edges.
const RIM_SEEN: f32 = 16.0;
/// The most turns of the wheel the rim is zoomed onto by.
const RIM_ZOOMS: u32 = 40;

/// THE VIEW ZOOMED ONTO THE RIM by the wheel over it, as a person does to click a band 2 wide on a table seen whole,
/// until the band stands [`RIM_SEEN`] wide on the screen.
fn zoomed_onto_the_rim(driver: &mut Driver) -> Result<(), DriverError> {
    let at = |y: f64| Point3 { x: HOUSING_WIDTH / 2.0, y, z: HOUSING_TALLER };
    for _ in 0..RIM_ZOOMS {
        let unseen = |p: Point3| DriverError::NotInView { aim: Aim::Face(p) };
        let outer = driver.on_screen(at(HOUSING_DEPTH)).ok_or_else(|| unseen(at(HOUSING_DEPTH)))?;
        let inner = driver.on_screen(at(HOUSING_DEPTH - 2.0)).ok_or_else(|| unseen(at(HOUSING_DEPTH - 2.0)))?;
        if outer.distance(inner) >= RIM_SEEN {
            return Ok(());
        }
        driver.wheel(outer.lerp(inner, 0.5), 1.0)?;
    }
    Ok(())
}

/// HOLES SOUGHT ON THE HOUSING FROM THE TOP OF ITS SETUP: its side clicked, "Find holes" run - its holes go through the
/// front, along Y, so none is drilled from the top: that is said and Enter adds nothing; Esc puts the tool down.
fn no_holes_from_the_top(driver: &mut Driver) -> Result<(), DriverError> {
    let side = Aim::Face(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_TALLER / 2.0 });
    run_on(driver, RunOn { aim: &side, command: code!("find-holes"), ends: RunEnds::InHand })?;
    let said = driver.say(key!("cam-find-holes-none"));
    if driver.widgets(&said).is_empty() {
        return Err(DriverError::NoSuchWords { words: said });
    }
    driver.enter()?;
    driver.settle()?;
    driver.escape()?;
    driver.settle()?;
    driver.escape()?;
    driver.settle()?;
    driver.clear_selection()?;
    driver.settle()
}

/// THE SKETCH OF THE HOUSING CUT ALONG BY `command`, SELECTED BEFORE IT: the CAD worked in, the housing stepped into
/// and the sketch it was extruded from - on XY, level in the setup - selected by its row of the tree, the Machining
/// chosen again, the command taken - it takes the sketch at once, every run of its curves - and Enter.
fn run_on_the_sketch(driver: &mut Driver, housing: AnyId, command: qymcad_value::Code) -> Result<(), DriverError> {
    press_machining(driver)?;
    let AnyId::Component(part) = housing else { return Err(DriverError::NoOpenSketch) };
    run_on_sketch(driver, SketchRun { part, command, ends: RunEnds::Applied })
}

/// A SLOT ASKED ALONG THE SKETCH OF THE HOUSING, which lies at the table, 3 under it: the top of the stock stands
/// higher over that bottom than the flutes of the cutter are long - said in words, and Enter makes none.
fn slot_out_of_reach(driver: &mut Driver, housing: AnyId) -> Result<StepKind, DriverError> {
    run_on_the_sketch(driver, housing, code!("slot"))?;
    // the stock one over the housing, down to 3 under the table
    let depth = qymcad_math::Length::mm(HOUSING_TALLER + 1.0 + 3.0);
    let flute_length = qymcad_math::Length::mm(FLUTES);
    let said = driver.harness().say(&qymcad_toolpath::InputRefusal::DeeperThanFlutes { depth, flute_length }.phrase());
    let shown = !driver.widgets(&said).is_empty();
    driver.escape()?;
    driver.settle()?;
    if shown { holds(driver, 4).map(|_| StepKind::Look) } else { Err(DriverError::NoSuchWords { words: said }) }
}

/// "COMPARE WITH THE CAD" ON THE HOUSING AS IT CAME IN: taken on its copy, the bar says the part has not changed; Esc
/// puts the tool down and the section holds what it held.
fn compare_the_housing(driver: &mut Driver, side: &Aim) -> Result<StepKind, DriverError> {
    run_on(driver, RunOn { aim: side, command: code!("compare"), ends: RunEnds::InHand })?;
    let same = driver.say(key!("cam-compare-same"));
    if driver.widget(&same).is_none() {
        return Err(DriverError::NoSuchWords { words: same });
    }
    driver.escape()?;
    driver.settle()?;
    holds(driver, 2).map(|_| StepKind::Look)
}

/// What a strap of the chain is put on.
#[derive(Clone, Copy)]
enum StrapOn {
    /// As a strap stands: on the stock, by its edge.
    ItsKind,
    /// "Face clicked" chosen on the bar and [`FACE_OVER`] typed as the height of the face.
    FaceOver,
}

/// How high over the table the face a strap is put on stands, mm: over the top of the housing, as the top of a riser
/// block a strap is laid on.
const FACE_OVER: f64 = 200.0;

/// A STRAP PUT BY THE STOCK OF THE ACTIVE SETUP: "Clamp" taken with nothing selected, "Strap" chosen on its bar, what
/// it stands on chosen as `on` asks, Enter.
fn put_a_strap(driver: &mut Driver, on: StrapOn) -> Result<(), DriverError> {
    driver.clear_selection()?;
    driver.run_named(qymcad::harness::MACHINING, code!("fixture"))?;
    driver.settle()?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("fixture-kind")), choice: ChoiceKey::of(code!("strap")) })?;
    if let StrapOn::FaceOver = on {
        let face = ModeIs { group: ModeKey::of(code!("fixture-stands")), choice: ChoiceKey::of(code!("face")) };
        driver.set_mode(&face)?;
        driver.settle()?;
        driver.type_field(&FieldKey::of(code!("fixture-over")), &format!("{FACE_OVER}"))?;
    }
    driver.enter()?;
    driver.settle()
}

/// How far the second copy of the contour stands from the first along X, mm: clear of the housing.
const COPY_STEP: f64 = HOUSING_WIDTH + 10.0;

/// THE CONTOUR CUT AGAIN AT A SECOND COPY: its row selected, "Pattern" taken - the contour in hand at once - "In a
/// row" chosen, 2 typed as the count and [`COPY_STEP`] as the step along X, Enter - the contour is cut at two copies.
fn pattern_the_contour(driver: &mut Driver) -> Result<(), DriverError> {
    let row = plan_row_words(driver, key!("cam-plan-contour-row"), 1);
    driver.press_words(&row)?;
    driver.settle()?;
    driver.run_named(qymcad::harness::MACHINING, code!("pattern"))?;
    driver.settle()?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("row")) })?;
    driver.type_field(&FieldKey::of(code!("count")), "2")?;
    driver.type_field(&FieldKey::of(code!("step-x")), &format!("{COPY_STEP}"))?;
    driver.type_field(&FieldKey::of(code!("step-y")), "0")?;
    driver.enter()?;
    driver.settle()?;
    let found: Vec<OpCopies> = machining_section(driver)
        .map_or_else(Vec::new, |section| section.operations().map(|entry| entry.op.copies).collect());
    let two = OpCopies::Laid(qymcad_doc::PatternNumbers::Linear {
        first: qymcad_doc::RowNumbers { count: 2, step: qymcad_math::Vec2 { x: COPY_STEP, y: 0.0 } },
        second: None,
    });
    let copied = found.iter().filter(|copies| **copies == two).count() == 1;
    if copied { Ok(()) } else { Err(DriverError::NotCopied { found }) }
}

/// THE CONTOUR KEPT AS A TEMPLATE AND LAID AGAIN: "Save as template" of the menu of its row, then, looking down into
/// the housing, its floor clicked, "Apply template" taken and the template chosen on its bar by its name, Enter.
fn lay_the_contour_as_a_template(driver: &mut Driver) -> Result<(), DriverError> {
    let contour = plan_row_words(driver, key!("cam-plan-contour-row"), 2);
    driver.row_menu(RowEntry { words: &contour, entry: key!("cam-menu-save-template") })?;
    let name =
        Phrase::new(key!("cam-template-named")).with("first", Arg::Text(contour)).with("count", Arg::count(1_u32));
    let name = driver.harness().say(&name);
    driver.looking_from(qymcad_view::StandardView::Top, |driver| {
        driver.clear_selection()?;
        let floor = Aim::Face(Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: FLOOR });
        driver.click_aim(&floor)?;
        driver.settle()?;
        driver.run_named(qymcad::harness::MACHINING, code!("apply-template"))?;
        driver.settle()?;
        let template = driver
            .mode_named(&ModeKey::of(code!("template")), &name)
            .ok_or_else(|| DriverError::NoSuchWords { words: name.clone() })?;
        driver.set_mode(&template)?;
        driver.enter()?;
        driver.settle()
    })
}

/// The housing as it came in compared with the CAD, then a strap put by its stock and undone.
fn compare_and_clamp(driver: &mut Driver, watch: &mut Watch, side: &Aim) {
    let compared = compare_the_housing(driver, side);
    watch.step(
        driver,
        "Compare with the CAD taken on the copy of the housing: unchanged said, Esc changes nothing",
        compared,
    );
    let clamped = put_a_strap(driver, StrapOn::ItsKind).and_then(|()| holds(driver, 3));
    watch.step(driver, "a strap put by the stock of the setup of the housing, one record more", clamped);
    let unclamped = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the strap undone", unclamped.map(|_| StepKind::Undo));
    let on_face = put_a_strap(driver, StrapOn::FaceOver).and_then(|()| holds(driver, 3));
    watch.step(driver, "a strap put on a face 200 mm over the table, one record more", on_face);
    let off_face = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the strap on the face undone", off_face.map(|_| StepKind::Undo));
}

/// The contour cut again at a second copy by the pattern, and undone.
fn pattern_and_undo(driver: &mut Driver, watch: &mut Watch) {
    let patterned = pattern_the_contour(driver).and_then(|()| holds(driver, 3));
    watch.step(
        driver,
        "the contour cut again at a second copy beside the housing by the pattern, no record more",
        patterned,
    );
    let unpatterned = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 3));
    watch.step(driver, "the copy of the contour undone", unpatterned.map(|_| StepKind::Undo));
}

/// The tool of the contour listed and numbered, the contour kept as a template and laid again, and undone.
fn number_and_template(driver: &mut Driver, watch: &mut Watch) {
    let listed = tool_listed(driver);
    watch.step(driver, "the panel of the tools lists the tool of the contour and the pocket", listed);
    let numbered = number_the_tool(driver);
    watch.step(driver, "the number of the tool typed 5 on its card: its place in the changer", numbered);
    let templated = lay_the_contour_as_a_template(driver).and_then(|()| holds(driver, 5));
    watch.step(
        driver,
        "the contour kept as a template and laid again on the floor of the housing, one record more",
        templated,
    );
    let untemplated = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 4));
    watch.step(driver, "the contour laid by the template undone", untemplated.map(|_| StepKind::Undo));
}

/// THE FIRST OF TWO SETUPS MADE ACTIVE BY THE MENU OF ITS ROW: a second setup of the copy under `side` made, which new
/// work goes into, the entry "Make active" of the first - new work goes into it - and both steps undone, one at a time.
fn activate_the_first_of_two(driver: &mut Driver, watch: &mut Watch, side: &Aim) {
    let second = run_on(driver, RunOn { aim: side, command: code!("setup"), ends: RunEnds::Applied })
        .and_then(|()| active_is(driver, 1));
    watch.step(driver, "a second setup made: new work goes into it", second.map(|()| StepKind::Edit));
    let words = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    let entry = RowEntry { words: &words, entry: key!("cam-menu-activate") };
    let first = driver.row_menu(entry).and_then(|()| active_is(driver, 0));
    watch.step(
        driver,
        "the first setup made active by its menu: new work goes into it",
        first.map(|()| StepKind::Edit),
    );
    let back = driver.undo().and_then(|()| driver.settle()).and_then(|()| active_is(driver, 1));
    watch.step(driver, "that undone: the second setup takes new work again", back.map(|()| StepKind::Undo));
    let alone = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the second setup undone", alone.map(|_| StepKind::Undo));
}

/// THE POCKET GIVEN A NAME: its row clicked, F2, the name typed in place of its words, Enter - the row shows it.
fn name_the_pocket(driver: &mut Driver) -> Result<StepKind, DriverError> {
    const NAME: &str = "Floor";
    let row = plan_row_words(driver, key!("cam-plan-pocket-row"), 1);
    driver.press_words(&row)?;
    driver.settle()?;
    driver.key(egui::Key::F2)?;
    driver.replace_text(NAME)?;
    driver.enter()?;
    driver.settle()?;
    let shown = driver.widget(NAME).is_some();
    if shown { Ok(StepKind::Edit) } else { Err(DriverError::NoSuchWords { words: NAME.to_owned() }) }
}

/// Whether the setup new work goes into is the one at `place` among the setups, from 0.
fn active_is(driver: &Driver, place: usize) -> Result<(), DriverError> {
    let found = active_setup_place(driver);
    if found == Some(place) { Ok(()) } else { Err(DriverError::SetupNotActive { found }) }
}

/// THE MACHINE CHOSEN FOR THE PROJECT: the router of any size chosen on the bar of "Choose machine", Enter - the
/// project keeps a copy of the machine and of its controller, two side files more, `records` records.
fn choose_the_machine(driver: &mut Driver, records: u32) -> Result<StepKind, DriverError> {
    let router = qymcad_value::Code::new("generic-router").map_err(|_| DriverError::NotACode { code: "machine" })?;
    let group = ModeKey::of(code!("machine"));
    choose_machine(driver, &ModeIs { group, choice: ChoiceKey::of(router) })?;
    match machining_section(driver).map(|section| section.project_kit().kit) {
        Some(qymcad_cam::SetupKit::Copied(copy)) if copy.machine.as_str() == "generic-router" => {
            holds_files(driver, SectionHeld { sides: 3, records })
        }
        other => Err(DriverError::MachineNotKept { kit: format!("{other:?}") }),
    }
}

/// The words of the manual step of the chain.
const BY_HAND: &str = "Check the jaws";

/// THE MANUAL STEP DRAGGED ABOVE THE POCKET, the first operation: it leads the plan, and the pocket is still the first
/// operation by its name.
fn carry_the_step_first(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let first = plan_row_words(driver, key!("cam-plan-pocket-row"), 1);
    carry_plan_row(driver, RowCarried { row: BY_HAND, above: &first })?;
    let section = machining_section(driver);
    let lead = section.as_ref().and_then(|section| section.rows().next()).and_then(|entry| entry.row.manual());
    let leads = lead.is_some_and(|step| step.words.as_str() == BY_HAND);
    let words = if leads { first } else { BY_HAND.to_owned() };
    if leads && driver.widget(&words).is_some() { Ok(StepKind::Edit) } else { Err(DriverError::NoSuchWords { words }) }
}

/// THE SETUP PLAYED WITHOUT A MACHINE: "Simulate" taken, the stock whole, "To end" pressed - less of it is left - and
/// Esc gives the copies back.
fn play_the_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.run_named(qymcad::harness::MACHINING, code!("simulate"))?;
    driver.settle()?;
    let whole = laid_volume(driver, "machining-stock")?;
    driver.press_words(&driver.say(key!("cam-sim-to-end")))?;
    driver.settle()?;
    let left = laid_volume(driver, "machining-stock")?;
    driver.escape()?;
    driver.settle()?;
    if left > 0.0 && left < whole { Ok(StepKind::Look) } else { Err(DriverError::NothingCut { whole, left }) }
}

/// THE PROGRAMS OF THE SETUP WRITTEN: "Write the program" of the menu of its row opens the window "Programs", "Write"
/// asks for a folder beside the saved project - kept in it as one step - and writes there: a file for every operation,
/// the first with the tool under the number typed and the feed typed.
fn write_the_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let folder = driver.home().file("programs");
    // the chooser of folders offers folders that stand: the person makes one beside the project first
    std::fs::create_dir_all(&folder)
        .map_err(|error| DriverError::Folder { path: folder.clone(), kind: error.kind() })?;
    let names = programs_written(driver, ProgramsInto { setup: 1, folder: &folder })?;
    let operations = machining_section(driver).map_or(0, |section| section.operations().count());
    if names.len() != operations {
        return Err(DriverError::ProgramsWritten { files: names.len(), operations });
    }
    let paths: Vec<std::path::PathBuf> = names.iter().map(|name| folder.join(name)).collect();
    let first = paths.first().and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    let missing = [format!("T{CHANGER_PLACE}"), format!("F{CUT_FEED}")]
        .into_iter()
        .find(|word| !first.split_whitespace().any(|said| said == word));
    match missing {
        Some(words) => Err(DriverError::NoSuchWords { words }),
        // the folder chosen is kept in the project: one step of undo
        None => Ok(StepKind::Edit),
    }
}

/// Whether the one part brought in is the housing - its copy as wide, deep and tall as the housing - and the section
/// holds it alone.
fn the_housing_brought(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let kind = holds(driver, 1)?;
    let extent = machining_section(driver).and_then(|section| match section.parts().next()?.part.extent {
        qymcad_cam::PartExtent::Measured(span) => Some(span),
        qymcad_cam::PartExtent::Unmeasured => None,
    });
    let wanted = Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH, z: HOUSING_TALLER };
    let size = extent.map(|span| span.max - span.min);
    let fits = size.is_some_and(|size| {
        Point3 { x: size.x, y: size.y, z: size.z }.distance(wanted) <= qymcad_math::tol::SAME_POINT.mm
    });
    if fits { Ok(kind) } else { Err(DriverError::CopyOfAnother { size }) }
}

/// Whether the Machining's section holds the one copy and `records` records (the part, then its setup).
fn holds(driver: &mut Driver, records: u32) -> Result<StepKind, DriverError> {
    holds_files(driver, SectionHeld { sides: 1, records })
}

/// What the Machining's section holds after a step: its side files and its records.
#[derive(Clone, Copy)]
struct SectionHeld {
    /// The side files: the copies of the parts and of the machines.
    sides: u32,
    /// The records, as the Machining counts them.
    records: u32,
}

/// Whether the Machining's section holds `held`.
fn holds_files(driver: &mut Driver, held: SectionHeld) -> Result<StepKind, DriverError> {
    let want = qymcad_tool::Outcome::Section(qymcad_tool::SectionOutcome {
        code: qymcad::harness::MACHINING.to_owned(),
        sides: held.sides,
        records: held.records,
    });
    match crate::measure::measure_like(driver, &want) {
        Some(found) if found == want => Ok(StepKind::Edit),
        Some(qymcad_tool::Outcome::Section(found)) => {
            Err(DriverError::SectionHolds { code: found.code, sides: found.sides, records: found.records })
        }
        Some(_) | None => {
            Err(DriverError::SectionHolds { code: qymcad::harness::MACHINING.to_owned(), sides: 0, records: 0 })
        }
    }
}
