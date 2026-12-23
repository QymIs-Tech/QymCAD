//! A SETUP PLAYED WITHOUT A MACHINE, from the click: "Simulate" lays the stock as it is cut and the cutter over it, the
//! time goes by the buttons, by the field, by the track and by itself, and nothing of the document changes.

use qymcad_doc::ItemRef;
use qymcad_harness::{Driver, Fixture, laid_volume};
use qymcad_home::Resource as _;
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

/// The box of the first body the view lays under the tag `tag`: the table, the cutter.
fn laid_box(driver: &mut Driver, tag: &str) -> Option<qymcad_math::Span3> {
    let item = ItemRef::Laid(qymcad_doc::LaidRef::new(tag, 0));
    driver.view().expect("the view").scene.item(item).and_then(qymcad_scene::SceneItem::full_bounds)
}

/// The box of the table shown: around the stock it stands under, the cutter beside the stock not counted.
fn table(driver: &mut Driver) -> Option<qymcad_math::Span3> {
    laid_box(driver, "machining-table")
}

/// What is left of the stock shown, mm^3.
fn stock(driver: &mut Driver) -> f64 {
    laid_volume(driver, "machining-stock").expect("the stock measured")
}

/// The time the field holds, seconds.
fn time(driver: &Driver) -> f64 {
    crate::number_in_hand(driver, code!("time")).expect("the time of the tool in hand")
}

/// A button of the player pressed and the program come to rest.
fn pressed(driver: &mut Driver, word: qymcad_phrase::Key) {
    let words = driver.say(word);
    driver.press_words(&words).expect("a button of the player pressed");
    driver.settle().expect("the program comes to rest");
}

/// The block on its setup with a contour round its top, "Simulate" in hand and its run computed.
fn simulated(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    driver
}

/// THE STOCK STANDS IN PLACE OF THE PARTS AND IS CUT AS THE TIME GOES: whole at the start, less at every jump on, whole
/// again back at the start; Esc gives the parts back and the document holds no step more.
#[test]
fn a_setup_is_simulated_from_its_whole_stock_to_the_end_and_back() {
    let mut driver = simulated("machining-simulate");
    let steps = driver.undo_steps().expect("the steps");
    let whole = stock(&mut driver);
    assert!(whole > 0.0, "no stock is shown");
    assert!(laid_volume(&mut driver, "machining-cutter").expect("what is laid measured") > 0.0, "no cutter is shown");
    assert!(
        laid_volume(&mut driver, "machining").expect("what is laid measured").abs() < 1e-9,
        "the parts stand over the stock"
    );

    let stands = table(&mut driver);
    assert!(stands.is_some(), "no table under the stock");
    pressed(&mut driver, key!("cam-sim-to-end"));
    let total = time(&driver);
    let least = stock(&mut driver);
    assert!(total > 1.0 && least < whole - 1.0, "nothing is cut by the end: {total} s, {whole} -> {least}");

    let field = FieldKey::of(code!("time"));
    driver.type_field(&field, &format!("{:.1}", total / 2.0)).expect("half the time typed");
    driver.settle().expect("the program comes to rest");
    let half = stock(&mut driver);
    assert!(half < whole && half > least, "half the time leaves {half} of {whole}..{least}");
    assert_eq!(table(&mut driver), stands, "the cutter beside the stock moves the table");
    driver.escape().expect("out of the field");

    let mut left = stock(&mut driver);
    for _ in 0..3 {
        pressed(&mut driver, key!("cam-sim-move-on"));
        let now = stock(&mut driver);
        assert!(now <= left, "a move on puts material back: {left} -> {now}");
        left = now;
    }
    pressed(&mut driver, key!("cam-sim-to-start"));
    assert!((stock(&mut driver) - whole).abs() < 1e-6, "the start does not show the stock whole");

    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    assert!(stock(&mut driver).abs() < 1e-9, "the stock stays after Esc");
    assert!(laid_volume(&mut driver, "machining").expect("what is laid measured") > 0.0, "the parts do not come back");
    assert_eq!(driver.undo_steps().expect("the steps"), steps, "a simulation is a step of the document");
    driver.quit();
}

/// PLAYED, THE TIME GOES BY ITSELF AND STOPS AT THE PAUSE AND AT THE END, where "Play" starts again from the beginning.
#[test]
fn a_simulation_plays_pauses_and_stands_at_the_end() {
    let mut driver = simulated("machining-simulate-plays");
    let play = driver.say(key!("cam-sim-play"));
    let pause = driver.say(key!("cam-sim-pause"));
    driver.press_words(&play).expect("Play pressed");
    driver.frames_seen(10, |_| {});
    let early = time(&driver);
    driver.frames_seen(10, |_| {});
    let later = time(&driver);
    assert!(early > 0.0 && later > early, "the time stands while it plays: {early}, {later}");
    assert!(driver.widget(&play).is_none(), "\"Play\" is offered while it plays");
    driver.press_words(&pause).expect("Pause pressed");
    driver.settle().expect("the program comes to rest");
    let paused = time(&driver);
    driver.frames_seen(10, |_| {});
    assert!((time(&driver) - paused).abs() < 1e-9, "the time goes on after Pause");

    pressed(&mut driver, key!("cam-sim-to-end"));
    let total = time(&driver);
    driver.press_words(&play).expect("Play pressed at the end");
    driver.frames_seen(5, |_| {});
    assert!(time(&driver) < total, "Play at the end does not start again");
    driver.quit();
}

/// The block with a line of a sketch on its top, cut round by a flat end mill and engraved along the line with it: a
/// mill that does not cut at its centre goes straight down. "Simulate" in hand at the speed of a hundred.
fn with_a_plunge(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    driver.clear_selection().expect("the selection let go");
    let mill = crate::machining::cam_section(&driver).tools().next().map(|entry| entry.id).expect("the mill");
    let line = qymcad_math::Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("Engrave taken and the line clicked");
    chosen(&mut driver, ModeKey::of(code!("tool")), &format!("tool-{}", mill.raw()));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    chosen(&mut driver, ModeKey::of(code!("speed")), "x100");
    driver
}

/// The choice `choice` of the group `group` of the tool in hand taken.
fn chosen(driver: &mut Driver, group: ModeKey, choice: &str) {
    let choice = ChoiceKey::of(qymcad_value::Code::new(choice).expect("a key of a choice"));
    driver.set_mode(&ModeIs { group, choice }).expect("the choice taken");
}

/// "Play" pressed and the run played until it stands; the time it stands at.
fn played(driver: &mut Driver) -> f64 {
    let play = driver.say(key!("cam-sim-play"));
    driver.press_words(&play).expect("Play pressed");
    for _ in 0..2000 {
        driver.frames_seen(1, |_| {});
        if driver.widget(&play).is_some() {
            return time(driver);
        }
    }
    panic!("the run does not come to stand");
}

/// A RUN PLAYED STOPS WHERE SOMETHING GOES WRONG, says what, and plays on from there to the end; with "Stop at
/// problems" off it plays past. A mark pressed while it plays stands it there.
#[test]
fn a_run_played_stops_at_a_problem_and_a_mark_pressed_stands_it_there() {
    let mut driver = with_a_plunge("machining-simulate-stops");
    let wrong = driver.say(key!("cam-sim-plunge-in-stock"));
    assert!(driver.widget(&wrong).is_none(), "a problem is said before it happens");
    let stops = played(&mut driver);
    assert!(driver.widget(&wrong).is_some(), "stopped at {stops} s with nothing said");
    let total = played(&mut driver);
    assert!(total > stops, "the run does not play on from the problem");

    pressed(&mut driver, key!("cam-sim-to-start"));
    let off = SwitchIs { key: SwitchKey::of(code!("stops")), is: Lit::Off };
    driver.set_switch(&off).expect("\"Stop at problems\" let off");
    let past = played(&mut driver);
    assert!((past - total).abs() < 1e-9, "with the stop off it stands at {past} of {total}");

    chosen(&mut driver, ModeKey::of(code!("speed")), "x1");
    pressed(&mut driver, key!("cam-sim-to-start"));
    let play = driver.say(key!("cam-sim-play"));
    driver.press_words(&play).expect("Play pressed");
    let seen = driver.widget(&driver.say(key!("cam-sim-track-hint"))).expect("the track on the bar");
    let track = seen.bounds.expect("the place of the track").shrink2(egui::vec2(7.0, 0.0));
    let share = qymcad_math::single(stops / total);
    driver.click(egui::pos2(track.left() + track.width() * share, track.center().y)).expect("the mark pressed");
    driver.settle().expect("the run stands");
    assert!((time(&driver) - stops).abs() < 1e-9, "the mark at {stops} s puts the run at {}", time(&driver));
    assert!(driver.widget(&wrong).is_some(), "nothing is said at the mark");
    driver.quit();
}

/// THE TIME TYPED WHILE IT PLAYS STANDS THE RUN THERE, and a formula is worked out as in any field.
#[test]
fn a_time_typed_while_it_plays_stands_the_run_and_a_formula_is_worked_out() {
    let mut driver = simulated("machining-simulate-typed");
    let field = FieldKey::of(code!("time"));
    driver.type_field(&field, "8").expect("the time typed");
    driver.settle().expect("the program comes to rest");
    let eight = stock(&mut driver);
    pressed(&mut driver, key!("cam-sim-to-start"));
    let whole = stock(&mut driver);
    assert!(eight < whole, "nothing is cut by 8 s");
    driver.type_field(&field, "2*3+2").expect("a formula typed");
    driver.settle().expect("the program comes to rest");
    assert!((stock(&mut driver) - eight).abs() < 1e-6, "the formula stands elsewhere than its number");

    driver.press_words(&driver.say(key!("cam-sim-play"))).expect("Play pressed");
    driver.frames_seen(5, |_| {});
    driver.type_field(&field, "8").expect("the time typed while it plays");
    driver.settle().expect("the run stands");
    assert!((time(&driver) - 8.0).abs() < 1e-9, "the time typed is played over: {}", time(&driver));
    driver.quit();
}

/// The volume laid over the places cut into a part, mm^3.
fn gouged(driver: &mut Driver) -> f64 {
    laid_volume(driver, "machining-gouge").expect("what is laid measured")
}

/// A pocket `depth` deep cut in the top of the block, and "Simulate" in hand at its start.
fn pocket_simulated(driver: &mut Driver, depth: &str) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &top, command: code!("pocket"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("Cut pocket on the top");
    driver.type_field(&FieldKey::of(code!("depth")), depth).expect("the depth into the part typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
}

/// A POCKET DEEPER THAN THE PART IS CUT INTO IT: the run stops there and says so, and what it spoilt is laid apart from
/// the stock at every time after; the contour before it, down the wall of the part, says nothing.
#[test]
fn a_pocket_cut_into_the_part_stops_the_run_and_is_marked_on_the_stock() {
    let mut driver = simulated("machining-simulate-gouge");
    let wrong = driver.say(key!("cam-sim-gouge"));
    chosen(&mut driver, ModeKey::of(code!("speed")), "x1000");
    played(&mut driver);
    assert!(driver.widget(&wrong).is_none(), "the wall of the part is said to be spoilt");
    assert!(gouged(&mut driver).abs() < 1e-9, "the wall of the part is marked");
    driver.escape().expect("Esc");

    pocket_simulated(&mut driver, "3");
    chosen(&mut driver, ModeKey::of(code!("speed")), "x1000");
    assert!(gouged(&mut driver).abs() < 1e-9, "the whole stock is marked");
    let stops = played(&mut driver);
    assert!(driver.widget(&wrong).is_some(), "stopped at {stops} s with nothing said");
    pressed(&mut driver, key!("cam-sim-move-on"));
    assert!(gouged(&mut driver) > 0.0, "what the move cut into the part is not marked");
    pressed(&mut driver, key!("cam-sim-to-end"));
    assert!(gouged(&mut driver) > 100.0, "what is cut into the part is not marked");
    pressed(&mut driver, key!("cam-sim-to-start"));
    assert!(gouged(&mut driver).abs() < 1e-9, "the mark stays on a stock whole again");

    // a pocket through the part leaves nothing of it to stand red: its place is red all the same
    driver.escape().expect("Esc");
    pocket_simulated(&mut driver, &format!("{}", qymcad_tool::kit::BLOCK.height + 1.0));
    pressed(&mut driver, key!("cam-sim-to-end"));
    assert!(gouged(&mut driver) > 1.0, "what is cut through the part is not marked");
    driver.quit();
}

/// A HOLE DRILLED BY A DRILL OF ITS DIAMETER is not cut into the part, though the part is drawn by flats that stand
/// inside its round wall.
#[test]
fn a_round_hole_drilled_to_its_size_marks_nothing() {
    let mut driver = crate::start("machining-simulate-hole");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    crate::machining_drill::drill_on_the_rim(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let whole = stock(&mut driver);
    pressed(&mut driver, key!("cam-sim-to-end"));
    assert!(stock(&mut driver) < whole - 1000.0, "the hole is not drilled");
    assert!(gouged(&mut driver).abs() < 1e-9, "the wall of the hole is marked");
    driver.quit();
}

/// THE TABLE STANDS UNDER THE WHOLE STOCK even where an edge of it is cut away to the table, and what was selected
/// before the tool is selected after it.
#[test]
fn the_table_stays_where_the_edge_of_the_stock_is_cut_away_and_the_selection_comes_back() {
    let mut driver = crate::start("machining-simulate-table");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &top, command: code!("contour"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("Cut contour on the top");
    let depth = format!("{}", qymcad_tool::kit::BLOCK.height + 1.0);
    driver.type_field(&FieldKey::of(code!("depth")), &depth).expect("the depth through the stock typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    driver.click_aim(&top).expect("the copy clicked");
    driver.settle().expect("the program comes to rest");
    let selected = |driver: &Driver| driver.harness().read(|read| read.selection().items().to_vec()).expect("a read");
    let before = selected(&driver);
    assert!(!before.is_empty(), "nothing is selected");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let stands = table(&mut driver);
    let whole = stock(&mut driver);
    pressed(&mut driver, key!("cam-sim-to-end"));
    assert!(stock(&mut driver) < whole, "nothing is cut");
    assert_eq!(table(&mut driver), stands, "the table moves as the stock is cut away");
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    assert_eq!(selected(&driver), before, "the selection is lost over a simulation");
    driver.quit();
}

/// THE SETUP TAKEN BACK WITH THE TOOL IN HAND: its operation undone, then itself - the tool says what to do, and no
/// stock stands.
#[test]
fn a_setup_undone_under_the_tool_shows_no_stock_and_says_what_to_do() {
    let mut driver = simulated("machining-simulate-undone");
    for wanted in [key!("cam-sim-no-operations"), key!("cam-sim-no-setup")] {
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert!(driver.widget(&driver.say(wanted)).is_some(), "{wanted:?} is not said");
        assert!(stock(&mut driver).abs() < 1e-9, "a stock stands with nothing to cut it");
    }
    driver.quit();
}

/// THE TRACK PUTS THE TIME WHERE IT IS PRESSED AND DRAGGED TO, held to its ends.
#[test]
fn the_track_of_a_simulation_is_pressed_and_dragged() {
    let mut driver = simulated("machining-simulate-track");
    pressed(&mut driver, key!("cam-sim-to-end"));
    let total = time(&driver);
    pressed(&mut driver, key!("cam-sim-to-start"));
    let seen = driver.widget(&driver.say(key!("cam-sim-track-hint"))).expect("the track on the bar");
    let track = seen.bounds.expect("the place of the track");
    driver.click(track.center()).expect("the middle of the track pressed");
    driver.settle().expect("the program comes to rest");
    let middle = time(&driver);
    assert!((middle / total - 0.5).abs() < 0.02, "the middle of the track is {middle} of {total}");
    let path = qymcad_harness::DragPath {
        from: track.center(),
        to: egui::pos2(track.right() + 200.0, track.center().y),
        steps: Some(6),
        button: qymcad_harness::Button::Primary,
    };
    driver.drag(&path).expect("the knob dragged past the end");
    driver.settle().expect("the program comes to rest");
    assert!((time(&driver) - total).abs() < 1e-6, "the track goes past its end: {} of {total}", time(&driver));
    driver.quit();
}

/// WITH NO SETUP, AND WITH NO OPERATION, THE TOOL SAYS WHAT TO DO.
#[test]
fn a_simulation_of_nothing_says_what_to_do_first() {
    let mut driver = crate::start("machining-simulate-nothing");
    Fixture::BlockInMachining.build(&mut driver).expect("the block in the Machining");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let wanted = driver.say(key!("cam-sim-no-setup"));
    assert!(driver.harness().told().iter().any(|told| told.words == wanted), "the missing setup is not said");
    crate::applied_on_top(&mut driver, code!("setup"));
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let wanted = driver.say(key!("cam-sim-no-operations"));
    assert!(driver.widget(&wanted).is_some(), "a setup of no operation says nothing");
    let computing = driver.say(key!("cam-sim-computing"));
    assert!(driver.widget(&computing).is_none(), "it computes a setup of no operation");
    driver.quit();
}

/// The diameter of the nut of an ER11 collet the cutter of [`HELD_CUTTER`] stands in, mm.
const NUT: f64 = 19.0;

/// A library of the person's with one cutter of 6 mm standing 30 out of the nut of an ER11 collet, [`NUT`] across.
const HELD_CUTTER: &str = r#"ToolLibrary(
    format: 1,
    id: "my-cutters",
    name: Typed("My cutters"),
    tools: [
        (key: "held-6", tool: (
            name: Typed("Held six"),
            shape: FlatEnd((diameter: (mm: 6.0), flutes: 2, flute_length: (mm: 22.0))),
            made_of: Carbide,
            body: (stickout: Some((mm: 30.0))),
            holder: Some((
                name: Catalogue("cam-holder-er11-nut"),
                steps: [(height: (mm: 11.5), bottom: (mm: 19.0), top: (mm: 19.0))],
            )),
        )),
    ],
)
"#;

/// The nose of the spindle of the built-in machine `id`, as its file tells it.
fn nose_of(id: &str) -> qymcad_post::NosePut {
    let machine = qymcad_post::built_in_machines()
        .into_iter()
        .find_map(|built| qymcad_post::Machine::read(built.bytes).ok().filter(|read| read.id().as_str() == id))
        .expect("a built-in machine");
    match qymcad_post::NoseShown::of(machine.spindle_nose()) {
        qymcad_post::NoseShown::Cylinder(nose) => nose,
        other @ (qymcad_post::NoseShown::Unknown | qymcad_post::NoseShown::Steps { .. }) => {
            panic!("GUARD: {id} tells a nose of one cylinder, not {other:?}")
        }
    }
}

/// THE SPINDLE OF THE MACHINE STANDS OVER THE HOLDER IN THE SIMULATION, from the click: a contour round the top of the
/// block on its setup cut by a cutter standing in the nut of an ER11 collet, simulated for a router of any size and
/// for "Desktop router 3018 (typical)" - with the 3018 the tool is drawn as wide as its spindle and taller by it, as
/// its file tells; with no nose told, as wide as the nut. Reported behaviour: the simulation drew the nut of the
/// collet with nothing over it.
#[test]
fn the_spindle_of_the_machine_stands_over_the_holder_in_the_simulation() {
    let drawn = |machine: Option<&str>| {
        let mut driver = crate::start("machining-sim-spindle");
        crate::machining_library::my_cutters_put(&driver, HELD_CUTTER);
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        if let Some(id) = machine {
            qymcad_harness::choose_machine(&mut driver, &crate::machining::machine(id)).expect("a machine chosen");
        }
        crate::machining_tools::contour_with(&mut driver, "Held six");
        driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
        driver.settle().expect("the program comes to rest");
        let box_of = laid_box(&mut driver, "machining-cutter").expect("the cutter is drawn");
        driver.quit();
        qymcad_math::Box3::Spanned(box_of).size()
    };
    let nose = nose_of("typical-3018");
    let bare = drawn(None);
    let spindled = drawn(Some("typical-3018"));
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    assert!(near(bare.x, NUT), "GUARD: with no nose the tool is drawn as wide as its nut: {bare:?}");
    assert!(
        near(spindled.x, nose.diameter_mm) && near(spindled.y, nose.diameter_mm),
        "with the 3018 the tool is drawn {spindled:?}, not as wide as its spindle {nose:?}"
    );
    assert!(
        near(spindled.z - bare.z, nose.height_mm),
        "with the 3018 the tool is drawn {spindled:?}, {bare:?} with no nose: not taller by its spindle {nose:?}"
    );
}

/// THE ZEROS AND THE PATHS OVER A SIMULATION ARE THOSE OF THE SETUP IT PLAYS, whichever is active: the block in two
/// setups of the offsets G54 and G55, a contour in each, the second active; each played in turn shows the word of its
/// own offset and a path, and never the word of the other.
#[test]
fn a_simulation_shows_the_zero_and_the_paths_of_the_setup_it_plays_and_of_no_other() {
    let mut driver = crate::start("machining-simulate-own-marks");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    let top = Aim::Face(qymcad_math::Point3 { x: 36.0, y: 26.0, z: qymcad_tool::kit::BLOCK.height });
    let second = qymcad_harness::RunOn { aim: &top, command: code!("setup"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, second).expect("the second setup in hand");
    chosen(&mut driver, ModeKey::of(code!("offset")), "2");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    crate::applied_on_top(&mut driver, code!("contour"));
    assert_eq!(qymcad_harness::active_setup_place(&driver), Some(1), "GUARD: the setup made last is active");
    let setups: Vec<u64> = crate::machining::cam_section(&driver).setups().map(|entry| entry.id.raw()).collect();
    driver.clear_selection().expect("the selection let go");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    let words = ["G54", "G55"];
    let mut wrong = Vec::new();
    for (place, setup) in setups.iter().enumerate() {
        chosen(&mut driver, ModeKey::of(code!("setup")), &format!("setup-{setup}"));
        driver.settle().expect("the program comes to rest");
        let said = driver.harness().words_laid_over();
        let shown: Vec<bool> = words.iter().map(|word| said.iter().any(|one| one == word)).collect();
        let paths = crate::machining_tree::path_points(&driver).len();
        let own: Vec<bool> = (0..words.len()).map(|one| one == place).collect();
        if shown != own || paths == 0 {
            wrong.push(format!("setup {place}: words {said:?}, {paths} runs of a path"));
        }
    }
    driver.quit();
    assert_eq!(setups.len(), 2, "GUARD: two setups");
    assert!(wrong.is_empty(), "the marks are not of the setup played: {wrong:?}");
}
