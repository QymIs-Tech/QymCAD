//! THE MACHINE BEFORE ANYTHING ELSE, from the click: entering the Machining for the first time asks for the machine
//! and the controller, the table of the one chosen stands in the view at once, and the choice is remembered - the
//! next start and the next document are not asked again and are written for it. Over that table a part is brought in,
//! moved and turned, every setup in a place of its own, and what goes past the table or the travels is said in words.

use std::path::Path;

use qymcad_harness::{CheckHome, Driver, Fixture, Machine, RunEnds, RunOn};
use qymcad_home::Resource as _;
use qymcad_math::{Angle, Length, Point3, Span3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_post::{Machine as Profile, Table, Travels};
use qymcad_tool::kit::BLOCK;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, copy_and_table, copy_item, laid, machine, says};

/// The code of the tool in hand.
fn in_hand(driver: &Driver) -> Option<String> {
    driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned())
}

/// The button of the Machining on the path bar pressed, and nothing more.
fn entered(driver: &mut Driver) {
    driver.press_words(&driver.say(key!("wb-machining"))).expect("the Machining on the path bar");
    driver.settle().expect("the program comes to rest");
}

/// The one table standing alone in the view.
fn table_alone(driver: &mut Driver) -> Span3 {
    let seen = laid(driver);
    assert_eq!(seen.laid.len(), 1, "the table stands alone");
    seen.laid[0].whole
}

/// The words of the machine named `name` in the plan.
fn machine_row(driver: &Driver, name: &str) -> String {
    driver.harness().say(&Phrase::new(key!("cam-plan-machine-row")).with("name", Arg::Text(name.to_owned())))
}

#[test]
fn entering_asks_for_the_machine_once_and_the_next_start_is_written_for_it_with_no_question() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-once").expect("a home");
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    entered(&mut driver);
    assert_eq!(in_hand(&driver).as_deref(), Some("machine"), "the Machining entered does not ask for the machine");
    driver.set_mode(&machine("typical-hobby")).expect("a machine chosen on the bar");
    driver.settle().expect("the program comes to rest");
    let shown = table_alone(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(in_hand(&driver), None, "the machine chosen, its tool stays in hand");
    assert_eq!(table_alone(&mut driver), shown, "the table shown before Enter is not the one standing after it");
    assert_eq!(
        cam_section(&driver).project_kit().kit.machine().map(|id| id.as_str().to_owned()).as_deref(),
        Some("typical-hobby")
    );

    // the program started again, a new document: not asked, the table stands, and the first setup takes the machine
    let home = driver.quit_keeping_home();
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts again");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    entered(&mut driver);
    assert_eq!(in_hand(&driver), None, "a machine chosen once is asked for again");
    assert_eq!(table_alone(&mut driver), shown, "the machine chosen before does not stand in the next document");
    let named = machine_row(&driver, &driver.say(key!("cam-machine-typical-hobby")));
    assert!(driver.widget(&named).is_some(), "the plan does not name the machine: {named}");
    assert!(cam_section(&driver).kit().is_none(), "a document entered is changed before any work is done in it");
    driver.quit();
}

/// Esc leaves the question for the next time: nothing is chosen for the person, and the plan keeps the step.
#[test]
fn the_question_left_by_esc_is_asked_again_and_stands_first_in_the_plan() {
    let mut driver = crate::start("machining-machine-esc");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    for _entry in 0..2 {
        entered(&mut driver);
        assert_eq!(in_hand(&driver).as_deref(), Some("machine"), "the machine is not asked for");
        driver.escape().expect("Esc");
        driver.settle().expect("the program comes to rest");
        assert!(
            driver.widget(&driver.say(key!("cam-lead-machine"))).is_some(),
            "the plan does not lead to the machine"
        );
        entered(&mut driver);
    }
    driver.quit();
}

/// THE TABLE OF EVERY MACHINE OF THE SHELF IS DRAWN AT ITS OWN SIZE. Reported behaviour: whatever machine was chosen,
/// the table was drawn around the part. Each built-in one chosen in turn over the block: as large as its maker says,
/// else as far as its axes travel and said so, else around the block and said so; the block stands on the top of
/// every one, and the whole of the table is in the view while it is chosen.
#[test]
fn every_machine_chosen_draws_the_table_of_its_size_and_says_one_that_is_not_known() {
    struct Wanted {
        x: f64,
        y: f64,
    }
    let mut driver = crate::start("machining-machine-tables");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    let mut faults = Vec::new();
    for built in qymcad_post::built_in_machines() {
        let profile = Profile::read(built.bytes).expect("a built-in machine reads");
        let id = profile.id().as_str().to_owned();
        driver.set_mode(&machine(&id)).unwrap_or_else(|why| panic!("{id} chosen on the bar: {why:?}"));
        driver.settle().expect("the program comes to rest");
        let seen = laid(&mut driver);
        let on = copy_and_table(&seen);
        let table = on.table.whole;
        let (wanted, word) = match (profile.table(), profile.travels()) {
            (Table::Plate(size), _) => (Some(Wanted { x: size.width().mm, y: size.depth().mm }), None),
            (Table::Unknown, Travels::Known(along)) => {
                (Some(Wanted { x: along.x().mm, y: along.y().mm }), Some(key!("cam-table-by-travels")))
            }
            (Table::Unknown, Travels::Unknown) => (None, Some(key!("cam-table-unknown"))),
        };
        let wide = Wanted { x: table.max.x - table.min.x, y: table.max.y - table.min.y };
        let wanted = wanted.unwrap_or(Wanted { x: BLOCK.width * 1.4, y: BLOCK.depth * 1.4 });
        if (wide.x - wanted.x).abs() > tol::WELD.mm || (wide.y - wanted.y).abs() > tol::WELD.mm {
            faults.push(format!("{id}: the table is {} x {}, not {} x {}", wide.x, wide.y, wanted.x, wanted.y));
        }
        if !stands_whole_in_view(&mut driver, table) {
            faults.push(format!("{id}: the table chosen reaches out of the view"));
        }
        if (table.max.z - on.copy.whole.min.z).abs() > tol::WELD.mm {
            faults.push(format!("{id}: the block does not stand on the table"));
        }
        for said in [key!("cam-table-by-travels"), key!("cam-table-unknown")] {
            if says(&driver, &driver.say(said)) != (word == Some(said)) {
                faults.push(format!("{id}: `{}` is said wrongly", driver.say(said)));
            }
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE VIEW STAYS ON THE TABLE OF THE MACHINE CHOSEN: a machine chosen over the block, its table whole in the view;
/// Enter, the camera is where it was and the table still whole in it.
#[test]
fn a_machine_applied_leaves_the_view_on_the_whole_of_its_table() {
    let mut driver = crate::start("machining-machine-view-stays");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    driver.set_mode(&machine("typical-hobby")).expect("a machine chosen");
    driver.settle().expect("the program comes to rest");
    let table = copy_and_table(&laid(&mut driver)).table.whole;
    let whole = stands_whole_in_view(&mut driver, table);
    let camera = driver.view().expect("the view").camera;
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let after = driver.view().expect("the view").camera;
    let still = stands_whole_in_view(&mut driver, table);
    driver.quit();
    assert!(whole, "GUARD: the table of the machine being chosen is whole in the view");
    assert_eq!(after, camera, "the view moved off the table once the machine was applied");
    assert!(still, "the table of the machine applied reaches out of the view");
}

/// THE MACHINE OF THE PROJECT TAKEN AGAIN SHOWS ITS WHOLE TABLE, and let go gives the view back to the parts: the view
/// drawn close, "Choose machine" frames the very table that stands there; another machine chosen and the first again,
/// Esc brings the view off the table.
#[test]
fn the_machine_taken_again_shows_its_whole_table_and_let_go_gives_the_view_back_to_the_parts() {
    let mut driver = crate::start("machining-machine-view-again");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    let table = copy_and_table(&laid(&mut driver)).table.whole;
    drawn_close(&mut driver);
    let close = !stands_whole_in_view(&mut driver, table);
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    let taken = stands_whole_in_view(&mut driver, table);
    for name in ["tormach-24r", "typical-hobby"] {
        driver.set_mode(&machine(name)).expect("a machine chosen");
        driver.settle().expect("the program comes to rest");
    }
    let back = stands_whole_in_view(&mut driver, table);
    driver.put_down().expect("the tool let go by Esc");
    driver.settle().expect("the program comes to rest");
    let let_go = !stands_whole_in_view(&mut driver, table);
    driver.quit();
    assert!(close, "GUARD: the view drawn close shows the whole table");
    assert!(taken, "the machine of the project taken again does not show its whole table");
    assert!(back, "the first machine chosen again does not show its whole table");
    assert!(let_go, "the view stays on the whole table with the tool let go");
}

/// A STEP TAKEN BACK WHILE THE MACHINE IS CHOSEN IS NO MACHINE APPLIED: undone with the tool in hand and the tool let go
/// by Esc, the view comes back onto the parts.
#[test]
fn an_undo_while_the_machine_is_chosen_and_esc_give_the_view_back_to_the_parts() {
    let mut driver = crate::start("machining-machine-view-undo");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    let table = copy_and_table(&laid(&mut driver)).table.whole;
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    driver.undo().expect("the choice undone");
    driver.settle().expect("the program comes to rest");
    let undone = driver.undo_steps().expect("the steps");
    let held = in_hand(&driver);
    let whole = stands_whole_in_view(&mut driver, table);
    driver.put_down().expect("the tool let go by Esc");
    driver.settle().expect("the program comes to rest");
    let let_go = !stands_whole_in_view(&mut driver, table);
    driver.quit();
    assert!(undone < steps && held.is_some() && whole, "GUARD: undone with the tool in hand, the table whole");
    assert!(let_go, "the view stays on the whole table with the tool let go");
}

/// A CONTROLLER APPLIED LEAVES THE VIEW ON THE TABLE: the machine of the project taken again and only its controller
/// changed, the table that stands is as large as the one before; Enter, the camera stays where it was.
#[test]
fn another_controller_of_the_same_machine_applied_leaves_the_view_on_its_table() {
    let mut driver = crate::start("machining-machine-controller-stays");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    let table = copy_and_table(&laid(&mut driver)).table.whole;
    drawn_close(&mut driver);
    let before = cam_section(&driver).project_kit().kit.controller().clone();
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    let mach = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code!("mach3")) };
    driver.set_mode(&mach).expect("a controller chosen");
    driver.settle().expect("the program comes to rest");
    let whole = stands_whole_in_view(&mut driver, table);
    let camera = driver.view().expect("the view").camera;
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let after = driver.view().expect("the view").camera;
    let written_for = cam_section(&driver).project_kit().kit.controller().clone();
    driver.quit();
    assert!(whole, "GUARD: the table of the machine taken again is whole in the view");
    assert_ne!(written_for, before, "GUARD: the controller was changed");
    assert_eq!(after, camera, "the view moved off the table once the controller was applied");
}

/// The view drawn close by the wheel over its middle.
pub(crate) fn drawn_close(driver: &mut Driver) {
    let middle = qymcad_ui::pos_of(driver.view().expect("the view").clear.centre());
    for _ in 0..CLOSE {
        driver.wheel(middle, 5.0).expect("the wheel turned");
    }
    driver.settle().expect("the program comes to rest");
}

/// How many turns of the wheel draw the view close.
const CLOSE: usize = 8;

/// Whether every corner of `table` is seen in the view.
pub(crate) fn stands_whole_in_view(driver: &mut Driver, table: Span3) -> bool {
    let view = driver.view().expect("the view");
    let inside = |at: Point3| {
        let seen = view.camera.project(at).screen;
        let held = |value: f64, least: f64, most: f64| (least..=most).contains(&value);
        held(seen.x, view.clear.min.x, view.clear.max.x) && held(seen.y, view.clear.min.y, view.clear.max.y)
    };
    [table.min.x, table.max.x]
        .into_iter()
        .all(|x| [table.min.y, table.max.y].into_iter().all(|y| inside(Point3 { x, y, z: table.max.z })))
}

/// WHAT THE PLAN SHOWS IS WHAT THE PROGRAMS ARE WRITTEN FOR. A block set up with no machine ever chosen, one chosen and
/// undone: the person chose it last, yet the setup is written for none, and the plan names none. Chosen again, another
/// machine brings the controller it names, whatever was chosen with the one before; and Enter over what the project
/// holds already keeps it for the next document as any Enter does.
#[test]
fn the_plan_names_the_machine_the_setups_are_written_for_and_another_machine_brings_its_own_controller() {
    let mut driver = crate::start("machining-machine-written-for");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let named = machine_row(&driver, &driver.say(key!("cam-machine-typical-hobby")));
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    assert!(driver.widget(&named).is_some(), "the plan does not name the machine chosen: {named}");
    driver.undo().expect("the choice undone");
    driver.settle().expect("the program comes to rest");
    assert!(cam_section(&driver).kit().is_none(), "undo left the machine");
    assert!(driver.widget(&named).is_none(), "the setup is written for no machine, the plan names {named}");

    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    let group = ModeKey::of(code!("controller"));
    let mach = ModeIs { group: group.clone(), choice: ChoiceKey::of(code!("mach3")) };
    driver.set_mode(&mach).expect("a controller chosen");
    driver.set_mode(&machine("tormach-24r")).expect("a machine chosen");
    driver.settle().expect("the program comes to rest");
    let stands = driver.harness().held(|tool| tool.state.choice(&group).cloned()).flatten();
    assert_eq!(stands, Some(ChoiceKey::of(code!("usual"))), "the machine chosen keeps the controller of no machine");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let profile = qymcad_post::built_in_machines()
        .into_iter()
        .find_map(|built| Profile::read(built.bytes).ok().filter(|read| read.id().as_str() == "tormach-24r"))
        .expect("a built-in machine");
    let held = cam_section(&driver).project_kit();
    assert_eq!(held.kit.controller(), profile.controller(), "the project is written for another controller");

    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("the tool taken");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter over what stands");
    driver.settle().expect("the program comes to rest");
    assert_eq!(in_hand(&driver), None, "Enter over the machine held leaves the tool in hand");
    driver.quit();
}

/// The place of a setup typed into its fields.
#[derive(Clone, Copy)]
struct Typed {
    x: &'static str,
    y: &'static str,
    turn: &'static str,
}

/// `typed` put into the fields of the setup in hand.
fn place_typed(driver: &mut Driver, typed: Typed) {
    for (field, text) in [(code!("move-x"), typed.x), (code!("move-y"), typed.y), (code!("turn-z"), typed.turn)] {
        driver.type_field(&FieldKey::of(field), text).expect("the number typed");
    }
    driver.settle().expect("the program comes to rest");
}

/// A PART IS MOVED AND TURNED ON THE TABLE IN ITS SETUP. Reported behaviour: the setup could not move or turn the
/// part on the table. The block on the table of a hobby router, its setup moved 120 right, 60 to the front and turned
/// a quarter: seen from the machine it lies there before Enter and after, along Y where it lay along X, in the same
/// place of the view; the setup reopened stands on the numbers typed; a second setup of the block lies in the middle,
/// as it did.
#[test]
fn a_part_is_moved_and_turned_on_the_table_by_its_setup_and_each_setup_keeps_its_own_place() {
    let mut driver = crate::start("machining-machine-place");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    let top = Aim::Face(BLOCK.top());
    let set_up = |driver: &mut Driver, ends| {
        qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("setup"), ends }).expect("the setup");
    };
    set_up(&mut driver, RunEnds::InHand);
    place_typed(&mut driver, Typed { x: "120", y: "-60", turn: "90" });
    let in_hand = laid(&mut driver);
    let before = copy_and_table(&in_hand).table.whole;
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let seen = laid(&mut driver);
    let on = copy_and_table(&seen);
    assert_eq!(on.table.whole, before, "the table moves as Enter is pressed");
    let section = cam_section(&driver);
    let entry = section.setups().next().expect("the setup");
    let place = qymcad_cam::TablePlace { x: Length::mm(120.0), y: Length::mm(-60.0), turn: Angle::degrees(90.0) };
    assert_eq!(entry.setup.place, place, "the setup keeps another place");
    let laid_now = section.measured(entry.setup).expect("measured");
    let on_table = |at: Point3| laid_now.table().inverse().point(at);
    let (one, far) = (on_table(on.copy.whole.min), on_table(on.copy.whole.max));
    let middle = one.lerp(far, 0.5);
    assert!((middle.x - 120.0).abs() < 1e-6 && (middle.y + 60.0).abs() < 1e-6, "the block lies at {middle:?}");
    let along = Wide { x: (far.x - one.x).abs(), y: (far.y - one.y).abs() };
    assert!(
        (along.x - BLOCK.depth).abs() < 1e-6 && (along.y - BLOCK.width).abs() < 1e-6,
        "turned a quarter the block is {} x {} on the table",
        along.x,
        along.y
    );
    // in the view the X of the table runs to the right of the screen still: the block is seen moved right on it
    let table_middle = laid_now.table().point(Point3::ORIGIN);
    let camera = driver.view().expect("the view").camera;
    let seen_at = |at: Point3| camera.project(at).screen;
    assert!(
        seen_at(on.copy.whole.centre()).x > seen_at(table_middle).x,
        "moved right the block is not to the right of the middle of the table"
    );

    // reopened, the fields hold the place
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&row).expect("the row double-clicked");
    driver.settle().expect("the program comes to rest");
    let texts: Vec<String> =
        ["move-x", "move-y", "turn-z"].iter().filter_map(|field| driver.field_text(field)).collect();
    let numbers: Vec<f64> =
        texts.iter().filter_map(|text| text.split_whitespace().next()?.replace(',', ".").parse().ok()).collect();
    assert_eq!(numbers, vec![120.0, -60.0, 90.0], "the setup reopened stands on {texts:?}");
    driver.escape().expect("the setup let be");
    driver.settle().expect("the program comes to rest");

    // a second setup of the block in the middle of the table, the first where it was
    set_up(&mut driver, RunEnds::Applied);
    let places: Vec<_> = cam_section(&driver).setups().map(|entry| entry.setup.place).collect();
    assert_eq!(places, vec![place, qymcad_cam::TablePlace::default()], "the setups share one place");
    driver.quit();
}

/// How wide a box lies along X and Y.
struct Wide {
    x: f64,
    y: f64,
}

/// WHAT GOES PAST THE TABLE OR THE TRAVELS IS SAID before Enter and does not stop the setup: the block moved to the
/// edge of a desktop router of known travels says by how much, moved back it says nothing.
#[test]
fn a_stock_past_the_table_is_said_in_words_and_moved_back_it_is_not() {
    let mut driver = crate::start("machining-machine-past");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    qymcad_harness::choose_machine(&mut driver, &machine("foxalien-4040-xe")).expect("a machine chosen");
    let top = Aim::Face(BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("the setup");
    // the stock is the block with a margin of 1 on every side: 42 along X, its axis travelling 200 either way
    let section = cam_section(&driver);
    let part = section.parts().next().expect("the part").id;
    let stock = section.measured(&qymcad_cam::Setup::of(vec![part])).expect("measured").on_table();
    place_typed(&mut driver, Typed { x: "190", y: "0", turn: "0" });
    let by = 190.0 + stock.max.x - 200.0;
    let beyond = Phrase::new(key!("cam-table-past-travels")).with("by", Arg::length(by));
    let words = driver.harness().say(&beyond);
    assert!(says(&driver, &words), "nothing says `{words}`");
    driver.type_field(&FieldKey::of(code!("move-x")), "100").expect("moved back");
    driver.settle().expect("the program comes to rest");
    assert!(!says(&driver, &words), "moved back on the table it is still said");
    driver.quit();
}

/// PARTS BROUGHT IN OVER ONE ANOTHER STAND BESIDE EACH OTHER ON THE TABLE: the block and a piece split off its bottom,
/// which hangs in the CAD under it - two copies, neither in the other, both on the top of the table.
#[test]
fn a_second_part_over_the_first_is_laid_beside_it_on_the_table() {
    let mut driver = crate::start("machining-machine-beside");
    Fixture::Block.build(&mut driver).expect("the block");
    let split = driver.tool("part", code!("split-body")).expect("the tool");
    let below = qymcad_harness::Typed::number(code!("offset"), -5.0);
    let top = Aim::Face(BLOCK.top());
    driver.use_tool(&qymcad_harness::ToolUse::of(split, vec![top.clone()], vec![below])).expect("the block split");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    let lower = Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 });
    for piece in [&top, &lower] {
        qymcad_harness::bring_in_at(&mut driver, piece).expect("a piece brought in");
    }
    let ids: Vec<_> = cam_section(&driver).parts().map(|entry| entry.id).collect();
    let scene = driver.view().expect("the view").scene;
    let spans: Vec<Span3> =
        ids.iter().filter_map(|id| scene.item(copy_item(*id)).and_then(qymcad_scene::SceneItem::full_bounds)).collect();
    driver.quit();
    let [first, second] = spans.as_slice() else { panic!("two copies are laid: {spans:?}") };
    assert!(second.min.x > first.max.x, "the second stands in the first: {first:?}, {second:?}");
    assert!(
        (second.min.z - first.min.z).abs() <= tol::WELD.mm,
        "the second hangs off the table: {first:?}, {second:?}"
    );
}

/// THE TABLE IS NEVER LIT UNDER THE POINTER: with nothing in hand the pointer rested on the copy of the part lights
/// it, rested on the table beside it lights nothing. Reported behaviour: the table was lit as a body under the
/// pointer, the whole view flashing as the pointer crossed the edges of the part on it.
#[test]
fn the_pointer_rested_on_the_table_lights_nothing_while_on_the_part_it_lights_the_part() {
    let mut driver = crate::start("machining-table-not-lit");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let seen = laid(&mut driver);
    let on = copy_and_table(&seen);
    let copy = on.copy.whole;
    let table = on.table.whole;
    let on_copy = Point3 { x: copy.min.x.midpoint(copy.max.x), y: copy.min.y.midpoint(copy.max.y), z: copy.max.z };
    let beside = Point3 { x: copy.max.x.midpoint(table.max.x), y: on_copy.y, z: table.max.z };
    assert!(beside.x < table.max.x, "GUARD: the place beside the block stands on the table");
    let clear = driver.view().expect("the view").clear;
    let lit = |driver: &mut Driver, at: Point3| {
        let at = driver.on_screen(at).expect("the place on screen");
        crate::sketch::lit_at_rest(driver, at, clear)
    };
    let lit_copy = lit(&mut driver, on_copy);
    let lit_table = lit(&mut driver, beside);
    driver.quit();
    assert!(lit_copy > 0, "GUARD: the pointer rested on the copy lights it");
    assert_eq!(lit_table, 0, "the pointer rested on the table lit {lit_table} pixels");
}

/// Frames with no input the probe of reading watches.
const WATCHED_FRAMES: u32 = 5;

/// The machines and the controllers read while `driver` lays `WATCHED_FRAMES` frames with no input.
fn kits_read_by_frames(driver: &mut Driver) -> u64 {
    let before = qymcad_math::work::done_here();
    driver.frames_seen(WATCHED_FRAMES, |_| {});
    qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::KitRead)
}

#[test]
fn frames_with_a_machine_chosen_its_bar_in_hand_and_the_tab_of_the_machines_open_read_no_machine_again() {
    let mut driver = crate::start("machining-kit-read-once");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    qymcad_harness::choose_machine(&mut driver, &machine("typical-hobby")).expect("a machine chosen");
    assert!(cam_section(&driver).kit().is_some(), "GUARD: the project keeps no machine");
    let plan = kits_read_by_frames(&mut driver);
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("Choose machine taken again");
    driver.settle().expect("the program comes to rest");
    let bar = kits_read_by_frames(&mut driver);
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    driver.run_named(qymcad::harness::MACHINING, code!("kits")).expect("the command of the window");
    driver.settle().expect("the program comes to rest");
    driver.press(key!("cam-kits-machines")).expect("the tab of the machines");
    driver.settle().expect("the program comes to rest");
    let window = kits_read_by_frames(&mut driver);
    driver.quit();
    assert_eq!(plan, 0, "frames of the plan read the machine of the setup again");
    assert_eq!(bar, 0, "frames of the bar of Choose machine read the machine and the controller again");
    assert_eq!(window, 0, "frames of the tab of the machines read a machine again");
}

/// A TABLE WITH ITS ONE SETUP UNTICKED STANDS UNDER THE MIDDLE OF THE PARTS SHOWN: two blocks brought in, the first set
/// up, the tick of the row of its setup taken off; the table stands under the middle of the copies the view lays, not
/// under the stock of the setup hidden. Reported behaviour: a part brought in with the one setup unticked stood at the
/// edge of the table.
#[test]
fn a_table_with_its_setup_unticked_stands_under_the_middle_of_the_parts_shown() {
    let mut driver = crate::start("machining-table-unticked");
    let tops = crate::machining::two_blocks_brought_in(&mut driver);
    let setup = RunOn { aim: &tops[0], command: code!("setup"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the first block set up");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    driver.press_row_tick(&row).expect("the tick pressed");
    let seen = laid(&mut driver);
    driver.quit();
    let crate::machining::Spread { table, copies } = crate::machining::spread(&seen);
    let parts: Vec<Span3> = copies.iter().map(|one| one.whole).collect();
    assert!(!parts.is_empty(), "GUARD: no copy is laid over the table");
    let all = parts.iter().skip(1).fold(parts[0], |all, one| all.union(*one));
    let near = |a: f64, b: f64| (a - b).abs() <= tol::WELD.mm;
    let under = table.whole.centre();
    let middle = all.centre();
    assert!(
        near(under.x, middle.x) && near(under.y, middle.y),
        "the table does not stand under the middle of the parts shown: {:?} under {all:?}",
        table.whole
    );
}

/// THE LAST PART TAKEN OUT AGAIN LEAVES THE TABLE WHOLE IN THE VIEW: the block brought in and framed, then Ctrl+Z; the
/// table standing alone is seen whole, and Ctrl+Y frames the block again as it was - with no machine chosen, whose
/// table is drawn round the part, and with one, whose table is the same with a part on it and with none. Reported
/// behaviour: after the undo the view stood inside the outline of the empty table, one grey sheet from edge to edge.
#[test]
fn the_part_brought_in_undone_leaves_the_table_whole_in_the_view_and_redone_is_framed_again() {
    let mut faults = Vec::new();
    for of_machine in [None, Some("typical-hobby")] {
        let mut driver = crate::start("machining-undone-view");
        Fixture::Block.build(&mut driver).expect("a block");
        qymcad_harness::machining_on(&mut driver).expect("the Machining on");
        // the machine chosen before the part comes lies under it the same: the plate is not another as the part leaves
        let known = of_machine.map(|id| {
            qymcad_harness::press_machining(&mut driver).expect("the Machining worked in");
            qymcad_harness::choose_machine(&mut driver, &machine(id)).expect("a machine chosen");
            table_alone(&mut driver)
        });
        qymcad_harness::bring_in_at(&mut driver, &Aim::Face(BLOCK.top())).expect("the block brought in");
        let framed = driver.view().expect("the view").camera;
        // a table larger than the view the block is framed in, or the row says nothing
        if let Some(known) = known.filter(|known| stands_whole_in_view(&mut driver, *known)) {
            faults.push(format!("GUARD: {of_machine:?}: the table is whole in the view already: {known:?}"));
        }
        driver.undo().expect("the block taken out again");
        driver.settle().expect("the program comes to rest");
        let table = table_alone(&mut driver);
        if known.is_some_and(|known| known != table) {
            faults.push(format!("GUARD: {of_machine:?}: the table of the machine is another without the part"));
        }
        if !stands_whole_in_view(&mut driver, table) {
            faults.push(format!("{of_machine:?}: the table left alone is not whole in the view: {table:?}"));
        }
        driver.redo().expect("the block brought in again");
        driver.settle().expect("the program comes to rest");
        if driver.view().expect("the view").camera != framed {
            faults.push(format!("{of_machine:?}: brought in again, the block is not framed as it was"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
