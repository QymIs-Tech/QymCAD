//! THE TOOL "CLEAR POCKET" BY ITS RULES, from the click: the top of the copy of the block drilled through, selected
//! before the command, is taken at once - its outline the wall, its hole passed over - and the path drawn before
//! Enter; Enter adds the pocket as one step and undo takes it back. A boss standing on the floor is its island, and
//! stays one when the pocket is reopened and changed. Its row "Pocket 1" double-clicked
//! reopens "Clear pocket" - not "Cut contour" - on it: the stepover typed changes the pocket as one step.

use qymcad_cam::PocketRecord;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_section, cut_pixels, pockets};

/// The top of the copy of the block clicked clear of its hole or boss, and "Clear pocket" run, left in hand.
fn pocket_on_the_top(driver: &mut Driver) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("pocket"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
}

#[test]
fn the_top_with_a_hole_selected_before_clear_pocket_is_cleared_over_the_hole_as_one_step() {
    let mut driver = crate::start("machining-pocket-enter");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = cut_pixels(&mut driver);
    pocket_on_the_top(&mut driver);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the path of the pocket is not drawn before Enter: {drawn} pixels, {before} before");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "one pocket is made");
    assert_eq!(made[0].curves[0].runs.len(), 1, "a hole going down leaves a column of material over it");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the pocket is not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(pockets(&driver).is_empty(), "undo left the pocket");
    driver.quit();
}

#[test]
fn a_pocket_is_reopened_from_its_row_by_its_own_tool_and_its_stepover_changed_in_one_step() {
    let mut driver = crate::start("machining-pocket-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    pocket_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    // the stepover is a field of "Clear pocket" alone: "Cut contour" reopened on the pocket has none
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "the pocket reopened was made again or lost, not changed");
    assert!((made[0].stepover.mm - 1.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover typed is not kept");
    assert_eq!(cam_section(&driver).operations().count(), 1, "another operation was made");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}

/// A BOSS STANDING ON THE FLOOR IS THE ISLAND OF ITS POCKET, AND STAYS ONE THROUGH A CHANGE: what the edges of the
/// record put back in the slot make is the same region.
#[test]
fn a_boss_on_the_floor_is_an_island_and_stays_one_when_the_pocket_is_changed() {
    let mut driver = crate::start("machining-pocket-boss");
    Fixture::BlockWithBossAndBore.build(&mut driver).expect("the block with a boss");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    let floor = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::bring_in_at(&mut driver, &floor).expect("the part brought in");
    let setup = qymcad_harness::RunOn { aim: &floor, command: code!("setup"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the part set up");
    pocket_on_the_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = pockets(&driver);
    assert_eq!(made.len(), 1, "one pocket is made");
    // the loops of the pocket, the outline first, and how many regions they bound
    let loops = |pocket: &PocketRecord| {
        let plane = pocket.curves[0].plane;
        let corner = |curve: &qymcad_curve2::Curve| plane.lift(curve.at(0.0));
        pocket.curves[0].runs.iter().map(|run| run.curves.iter().map(corner).collect()).collect::<Vec<Vec<Point3>>>()
    };
    let before = loops(&made[0]);
    let holes = |pocket: &PocketRecord| {
        let regions = pocket.curves[0].regions().expect("the regions of the pocket");
        regions.iter().map(|region| region.holes.len()).collect::<Vec<_>>()
    };
    assert_eq!(before.iter().map(Vec::len).collect::<Vec<_>>(), vec![4, 4], "the boss is not taken");
    assert_eq!(holes(&made[0]), vec![1], "the boss is not the island");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let changed = pockets(&driver);
    assert!((changed[0].stepover.mm - 1.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover is not changed");
    let after = loops(&changed[0]);
    let same = |a: &Vec<Point3>| {
        before.iter().any(|b| a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| p.distance(*q) < 1e-9)))
    };
    assert!(after.len() == 2 && after.iter().all(same), "the pocket changed lost its island: {after:?}, {before:?}");
    driver.quit();
}

/// ONE POCKET OF TWO PARTS, from the click: the tops of the two blocks of an assembly selected and "Clear pocket" run,
/// Enter - one pocket inside both, the first clicked first; reopened and changed, it stays of both.
#[test]
fn a_pocket_clears_the_tops_of_two_parts_and_stays_of_both_when_it_is_changed() {
    let mut driver = crate::start("machining-pocket-two-parts");
    let mut tops = crate::machining::two_blocks_brought_in(&mut driver);
    crate::machining_contour::select_all(&mut driver, &tops);
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    tops.reverse();
    crate::machining_contour::select_all(&mut driver, &tops);
    driver.run_named(qymcad::harness::MACHINING, code!("pocket")).expect("Clear pocket");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let parts = |made: &[PocketRecord]| -> Vec<Vec<qymcad_cam::PartCopyId>> {
        made.iter().map(|pocket| pocket.curves.iter().map(|curves| curves.part).collect()).collect()
    };
    let made = parts(&pockets(&driver));
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let changed = pockets(&driver);
    let after = parts(&changed);
    let section = cam_section(&driver);
    driver.quit();
    let far = section
        .parts()
        .find(|part| matches!(part.part.extent, qymcad_cam::PartExtent::Measured(span) if span.min.x > 30.0))
        .map(|part| part.id);
    assert_eq!(made.iter().map(Vec::len).collect::<Vec<_>>(), vec![2], "one pocket inside both tops: {made:?}");
    assert_eq!(made[0].first().copied(), far, "the top clicked first is not cleared first");
    assert!((changed[0].stepover.mm - 1.5).abs() <= qymcad_math::tol::SAME_POINT.mm, "the stepover is not changed");
    assert_eq!(after, made, "the pocket changed lost a part");
}

/// A PIECE CUT OUT BEFORE IT IS WORKED IS TOLD, before Enter and on its row: the outline of the block cut through with
/// no tabs, then a pocket inside it; the outline carried under the pocket, the word is gone.
#[test]
fn a_pocket_in_a_part_already_cut_out_says_nothing_holds_it_until_the_outline_is_carried_after_it() {
    let mut driver = crate::machining::block_in_hand("machining-pocket-let-go", code!("contour"));
    let through = 2.0 * qymcad_tool::kit::BLOCK.height;
    driver.type_field(&FieldKey::of(code!("depth")), &format!("{through}")).expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    pocket_on_the_top(&mut driver);
    let cut = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    let pocket = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 2);
    let words = qymcad_phrase::Phrase::new(key!("cam-piece-let-go")).with("cut", qymcad_phrase::Arg::Text(cut.clone()));
    let words = driver.harness().say(&words);
    let shown = |driver: &Driver| {
        let nodes = &driver.harness().seen().nodes;
        nodes.iter().filter_map(qymcad_harness::words_of).any(|seen| seen.contains(&words))
    };
    let in_hand = shown(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.put_down().expect("the tool put down");
    driver.settle().expect("the program comes to rest");
    let asked = crate::machining_engrave::MarkAsked { row: &pocket, says: &words };
    let marked = crate::machining_engrave::row_marked(&mut driver, &asked);
    let carried = qymcad_harness::RowCarried { row: &pocket, above: &cut };
    qymcad_harness::carry_plan_row(&mut driver, carried).expect("the pocket carried above the outline");
    let pocket = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&pocket).expect("the row of the pocket double-clicked");
    driver.settle().expect("the program comes to rest");
    let first = shown(&driver);
    driver.quit();
    assert!(in_hand, "a pocket in a part nothing holds says nothing before Enter");
    assert!(marked, "the row of the pocket says nothing of it");
    assert!(!first, "a pocket cut before the outline says nothing holds its part");
}

/// A point of a path drawn and the kind of run it lies on.
#[derive(Clone, Copy, Debug)]
struct Passed {
    kind: qymcad_toolpath::RunKind,
    at: Point3,
}

/// The points of the runs `runs`, each with its kind, moved so the least corner of the points that cut stands at the
/// origin.
fn from_least_corner(runs: &[qymcad_toolpath::DrawnRun]) -> Vec<Passed> {
    let cut = runs.iter().filter(|run| run.kind == qymcad_toolpath::RunKind::Cut).flat_map(|run| run.points.iter());
    let qymcad_math::Box3::Spanned(span) = qymcad_math::Box3::of_points(cut.copied()) else {
        panic!("the path cuts nothing")
    };
    let least = span.min;
    let moved = move |p: &Point3| Point3 { x: p.x - least.x, y: p.y - least.y, z: p.z };
    runs.iter().flat_map(|run| run.points.iter().map(move |p| Passed { kind: run.kind, at: moved(p) })).collect()
}

/// Reported behaviour: two pockets of one part, alike in size, cut by one cutter with one set of values, were cut
/// along different paths - one went down by a slope round a ring the other had not. On the reporter's document, from
/// its file: the path of each, moved to the least corner of its own cut, is the path of the other.
#[test]
fn two_alike_pockets_cut_by_one_cutter_with_one_set_of_values_are_cut_along_one_path() {
    let Some(sample) = crate::private_samples::sample("cam/two-alike-pockets.qcad") else {
        eprintln!("PASSED OVER: cam/two-alike-pockets.qcad is not among the private samples");
        return;
    };
    let mut driver = crate::start("machining-two-alike-pockets");
    driver.open(&sample).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    driver.quit();
    let pockets: Vec<Vec<Passed>> = section
        .operations()
        .filter(|entry| matches!(entry.op.kind, qymcad_cam::OperationKind::Pocket(_)))
        .map(|entry| from_least_corner(&crate::machining::path_in_world(&section, entry)))
        .collect();
    assert_eq!(pockets.len(), 2, "the document holds two pockets");
    let first = &pockets[0];
    let second = &pockets[1];
    assert_eq!(first.len(), second.len(), "the pockets are cut by different counts of points");
    for index in 0..first.len() {
        let one = first[index];
        let other = second[index];
        assert_eq!(one.kind, other.kind, "a run of another kind at point {index}");
        let apart = one.at.distance(other.at);
        assert!(apart < qymcad_math::tol::SHARED_VERTEX.mm, "the paths part at point {index} by {apart} mm");
    }
}
