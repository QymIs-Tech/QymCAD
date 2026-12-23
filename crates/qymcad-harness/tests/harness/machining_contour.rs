//! THE TOOL "CUT CONTOUR" BY ITS RULES, from the click: the top of the copy of the block on its setup selected before
//! the command is taken at once and its path drawn before Enter, in the colour of a cut; Esc leaves nothing. Enter adds
//! the contour as one step - outside the top, four sides, or inside where "Inside" is ticked - its path standing in the
//! view at rest, and undo takes it back.
//! A part with no setup is said in words and Enter adds nothing.

use qymcad_cam::{CamSection, ContourSide, OperationKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::machining::{cam_section, cut_pixels};
use crate::machining_entry::{Chosen, choose};

/// The top of the copy of the block clicked, and "Cut contour" run.
fn contour_on_the_top(driver: &mut Driver) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &top, command: code!("contour"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
}

/// The contours the section holds: their sides and how many edges their chains run along; an operation of another
/// kind is a fault of these checks, which make contours only.
fn contours(section: &CamSection) -> Vec<ContourSide> {
    section
        .operations()
        .map(|entry| {
            let OperationKind::Contour(contour) = &entry.op.kind else { panic!("an operation not a contour") };
            let runs = contour.curves.iter().flat_map(|curves| &curves.runs);
            let edges: Vec<usize> = runs.map(|run| run.curves.len()).collect();
            assert_eq!(edges, vec![4], "the contour of the top of the block runs along one chain of four edges");
            contour.side
        })
        .collect()
}

#[test]
fn the_top_selected_before_cut_contour_is_taken_at_once_drawn_before_enter_and_esc_leaves_nothing() {
    let mut driver = crate::start("machining-contour-preview");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    // the axis Z of the zero of the setup is a blue near the cut's: the path is what the tool adds to it
    let before = cut_pixels(&mut driver);
    contour_on_the_top(&mut driver);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the path of the contour is not drawn before Enter: {drawn} pixels, {before} before");
    driver.escape().expect("Esc lets the picks go");
    driver.settle().expect("the program comes to rest");
    driver.escape().expect("Esc puts the tool down");
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "Esc made a contour");
    assert_eq!(cut_pixels(&mut driver), before, "the path stays drawn after Esc");
    driver.quit();
}

#[test]
fn enter_adds_the_contour_outside_or_inside_as_one_step_and_undo_takes_it_back() {
    for side in [ContourSide::Outside, ContourSide::Inside] {
        let mut driver = crate::start("machining-contour-enter");
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        let steps = driver.undo_steps().expect("the steps");
        let before = cut_pixels(&mut driver);
        contour_on_the_top(&mut driver);
        if side == ContourSide::Inside {
            choose(&mut driver, Chosen { group: code!("side"), choice: code!("inside") });
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        assert_eq!(contours(&cam_section(&driver)), vec![side], "{side:?}: one contour on that side");
        assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "{side:?}: one step");
        // the path of the contour stands in the view at rest, the tool put down
        let at_rest = cut_pixels(&mut driver);
        assert!(at_rest > before + 50, "{side:?}: the path is not drawn at rest: {at_rest} pixels, {before} before");
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert!(contours(&cam_section(&driver)).is_empty(), "{side:?}: undo left the contour");
        assert_eq!(cut_pixels(&mut driver), before, "{side:?}: the path stays drawn after undo");
        driver.quit();
    }
}

/// THE ARROW ON THE CONTOUR TURNS IT OVER: the contour of the top in hand, outside; its arrow clicked, the cutter runs
/// inside and the path is drawn anew; clicked again, outside; clicked once more and Enter, the contour is kept inside.
#[test]
fn the_arrow_on_a_contour_clicked_moves_the_cutter_to_its_other_side_and_back() {
    let mut driver = crate::start("machining-contour-side-arrow");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    contour_on_the_top(&mut driver);
    let arrow =
        Aim::Handle { handle: qymcad_tool::HandleKey::of(code!("side-arrow")), near: qymcad_tool::kit::BLOCK.top() };
    let mut drawn = vec![crate::machining_tree::points_of_paths(crate::held_overlays(&mut driver))];
    for _click in 0..3 {
        driver.click_past_box(&arrow).expect("the arrow clicked");
        driver.settle().expect("the program comes to rest");
        drawn.push(crate::machining_tree::points_of_paths(crate::held_overlays(&mut driver)));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let kept = contours(&cam_section(&driver));
    driver.quit();
    assert!(!drawn[0].is_empty(), "GUARD: the path is drawn before the arrow is clicked");
    assert_ne!(drawn[1], drawn[0], "the arrow clicked left the path on its side");
    assert_eq!(drawn[2], drawn[0], "the arrow clicked again did not bring the path back");
    assert_eq!(kept, vec![ContourSide::Inside], "the contour is not kept on the side the arrow turned it to");
}

#[test]
fn a_part_with_no_setup_is_said_and_enter_adds_nothing() {
    let mut driver = crate::start("machining-contour-no-setup");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    contour_on_the_top(&mut driver);
    let said = driver.say(key!("cam-cut-no-setup"));
    assert!(!driver.widgets(&said).is_empty(), "the part with no setup is not said on the window");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "a contour was made with no setup");
    driver.quit();
}

/// The cutter of the one contour the section holds, mm.
fn cutter_of_the_contour(driver: &Driver) -> Option<f64> {
    let section = cam_section(driver);
    let entry = section.operations().next()?;
    entry.op.kind.cut()?;
    Some(section.tool(entry.op.tool)?.diameter().mm)
}

/// A CONTOUR IS REOPENED FROM ITS ROW OF THE PLAN, CHANGED AS ONE STEP, AND TAKEN OUT BY ITS MENU: the contour of the
/// top made, its row "Contour 1" double-clicked - "Cut contour" in hand on it - the cutter typed 4 and Enter: the one
/// contour has the cutter 4, one step more; "Delete" of its row takes it out, and undo brings it back.
#[test]
fn a_contour_is_reopened_from_its_row_changed_in_one_step_and_taken_out_by_its_menu() {
    let mut driver = crate::start("machining-contour-reopened");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    contour_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cutter_of_the_contour(&driver), Some(6.0), "GUARD: the contour is made with the cutter of 6");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.double_click_words(&row).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    crate::machining::choose_typed(&mut driver);
    driver.type_field(&qymcad_tool::FieldKey::of(code!("diameter")), "4").expect("the cutter typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(contours(&cam_section(&driver)).len(), 1, "the contour reopened was made again, not changed");
    assert_eq!(cutter_of_the_contour(&driver), Some(4.0), "the cutter typed is not the contour's");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    crate::row_deleted(&mut driver, &row);
    driver.settle().expect("the program comes to rest");
    assert!(contours(&cam_section(&driver)).is_empty(), "the menu left the contour");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(contours(&cam_section(&driver)).len(), 1, "undo did not bring the contour back");
    driver.quit();
}

/// THE PROGRAM OF A CONTOUR IS WRITTEN NAMED BY ITS ROW: the contour of the top made, the project saved and the
/// programs of its setup written through the window "Programs" into the folder beside it - one file, named
/// `01_Contour 1` with the extension of the setup's controller, a program of G-code that changes the cutter in, starts
/// the spindle and cuts.
#[test]
fn the_program_of_a_contour_is_written_into_the_folder_of_programs_named_by_its_row() {
    let mut driver = crate::start("machining-contour-written");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    contour_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    let [to] = files.as_slice() else { panic!("one file for the one contour: {files:?}") };
    let name = to.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    assert!(name.starts_with(&format!("01_{row}.")), "the file of the contour is named {name}");
    let program = std::fs::read_to_string(to).expect("the program is written");
    for word in ["T1", "M3", "G1"] {
        assert!(program.contains(word), "the program has no {word}:\n{program}");
    }
    driver.quit();
}

/// THE PATH OF AN OPERATION AT REST IS COMPUTED ONCE, NOT EVERY FRAME: the contour of the top made, its path (in hand,
/// kept for the operation), the time its row says and the clashes of the path with the clamps are derived by a job once
/// each, and the path stands in the view; ten frames more draw it and compute nothing.
#[test]
fn the_path_of_a_contour_at_rest_is_computed_once_and_not_every_frame() {
    let mut driver = crate::start("machining-contour-once");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let before = cut_pixels(&mut driver);
    // the path of the tool in hand is the path of the operation it makes: counted from the take
    let made = qymcad_math::work::done_here();
    contour_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let derived = |since| qymcad_math::work::done_here().since(since).of(qymcad_math::work::WorkKind::Derived);
    assert_eq!(derived(made), 3, "the path, its time and its clashes are not derived once each from the take to rest");
    let rest = qymcad_math::work::done_here();
    driver.frames_seen(10, |_| {});
    assert_eq!(derived(rest), 0, "the path at rest is derived again over ten frames");
    let at_rest = cut_pixels(&mut driver);
    assert!(at_rest > before + 50, "the path is not drawn at rest: {at_rest} pixels, {before} before");
    driver.quit();
}

/// The top of the block standing `shift` along X, as an aim.
pub(crate) fn top_of_block(shift: f64) -> Aim {
    Aim::Face(Point3 {
        x: shift + qymcad_tool::kit::BLOCK.width / 2.0,
        y: qymcad_tool::kit::BLOCK.depth / 2.0,
        z: qymcad_tool::kit::BLOCK.height,
    })
}

/// The faces `aims` selected in their order ([`Driver::select`]), nothing selected before.
pub(crate) fn select_all(driver: &mut Driver, aims: &[Aim]) {
    driver.clear_selection().expect("the selection let go");
    driver.select(aims).expect("the faces selected");
    driver.settle().expect("the program comes to rest");
}

/// A CONTOUR RUNS ALONG THE CHAINS OF TWO PARTS, from the click: the two blocks of an assembly, 60 apart, brought in
/// and set up together; the tops of both copies selected and "Cut contour" run, Enter - one contour along the two
/// chains, the first clicked first; reopened from its row, it holds the edges of both copies.
#[test]
fn a_contour_runs_along_the_chains_of_two_parts_in_the_order_they_are_clicked() {
    let mut driver = crate::start("machining-contour-two-parts");
    let mut tops = crate::machining::two_blocks_brought_in(&mut driver);
    select_all(&mut driver, &tops);
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    tops.reverse();
    select_all(&mut driver, &tops);
    driver.run_named(qymcad::harness::MACHINING, code!("contour")).expect("Cut contour");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    // reopened from its row, it holds the edges of both copies again
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.double_click_words(&row).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    let chain = qymcad_tool::SlotKey::of(code!("curves"));
    let copies = driver.harness().held(|tool| {
        let mut copies: Vec<qymcad_doc::ItemRef> = Vec::new();
        for value in tool.state.values(&chain) {
            if let qymcad_tool::SlotValue::Item(picked) = value
                && !copies.contains(&picked.item)
            {
                copies.push(picked.item);
            }
        }
        copies.len()
    });
    driver.quit();
    assert_eq!(copies, Some(2), "the contour reopened does not hold the edges of both copies");
    let setups: Vec<usize> = section.setups().map(|entry| entry.setup.parts.len()).collect();
    assert_eq!(setups, vec![2], "GUARD: one setup of both parts");
    let entry = section.operations().next().expect("the contour");
    let OperationKind::Contour(contour) = &entry.op.kind else { panic!("not a contour") };
    let parts: Vec<_> = contour.curves.iter().map(|curves| curves.part).collect();
    let far_part = section.parts().find(|part| part.part.extent.min.x > 30.0).map(|part| part.id);
    assert_eq!(parts.len(), 2, "the contour does not run along both chains: {parts:?}");
    assert_eq!(parts.first().copied(), far_part, "the chain clicked first is not cut first");
}

/// AN OPERATION CARRIED IN THE PLAN CHANGES THE ORDER OF THE PLAN, from the click: three contours of the block
/// made,
/// the row of the third dragged onto the top edge of the row of the first - the third is cut first, as one step undo
/// takes back.
#[test]
fn an_operation_carried_above_another_in_the_plan_stands_before_it() {
    let mut driver = crate::start("machining-operation-carried");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    for _ in 0..3 {
        crate::applied_on_top(&mut driver, code!("contour"));
    }
    let before: Vec<_> = cam_section(&driver).operations().map(|entry| entry.id).collect();
    let row = |place| qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), place);
    let third = row(3);
    let first = row(1);
    let carried = qymcad_harness::RowCarried { row: &third, above: &first };
    qymcad_harness::carry_plan_row(&mut driver, carried).expect("the third row dragged onto the first");
    let after: Vec<_> = cam_section(&driver).operations().map(|entry| entry.id).collect();
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let undone: Vec<_> = cam_section(&driver).operations().map(|entry| entry.id).collect();
    driver.quit();
    assert_eq!(before.len(), 3, "GUARD: three contours");
    assert_eq!(after, vec![before[2], before[0], before[1]], "the third is not cut first");
    assert_eq!(undone, before, "undo does not take the order back");
}

/// TWO LOOPS OF ONE PART ARE CUT BY ONE CONTOUR: the rims of two holes of one part clicked and "Cut contour" run,
/// Enter - one contour along both, the one clicked first cut first.
#[test]
fn two_loops_of_one_part_picked_for_one_contour_are_both_its_loops() {
    let mut driver = crate::start("machining-contour-two-loops");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    let rim = |x: f64| Aim::Edge(Point3 { x, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    select_all(&mut driver, &[rim(32.0), rim(8.0)]);
    driver.run_named(qymcad::harness::MACHINING, code!("contour")).expect("Cut contour");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = crate::machining::cam_operations(&driver, |kind| {
        kind.cut().is_some().then(|| kind.curves().into_iter().cloned().collect::<Vec<_>>())
    });
    driver.quit();
    assert_eq!((made.len(), made.iter().flatten().count()), (1, 1), "not one contour of one part");
    let curves = &made[0][0];
    // where the rims stand in the frame of the part: the hole clicked first stands at 32
    let side = |run: &qymcad_cam::CurveRun| curves.plane.lift(run.curves[0].at(0.0)).x > 20.0;
    let sides: Vec<bool> = curves.runs.iter().map(side).collect();
    assert_eq!(sides, vec![true, false], "both rims, the loop clicked first cut first");
}
