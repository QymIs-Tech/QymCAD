//! THE STOCK CHANGED UNDER A CUT, through the window as a person does it: the margin over the top typed anew in the
//! setup, the floor of a pocket and the bottom of a contour stay where they were in the part - with the depth typed and
//! with the depth the tool offers - and the cutter goes into nothing of it.

use qymcad_cam::{OperationInput, OperationParts, operation_path};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, laid_volume};
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::BlockSize;
use qymcad_tool::{Aim, Code, FieldKey, code};

/// The lowest point of the path of the one operation of the section, in the world.
pub(crate) fn lowest(driver: &Driver) -> f64 {
    let section = crate::machining::cam_section(driver);
    let one = section.operations().next().expect("the operation");
    let setup = section.measured(section.setup(one.op.setup).expect("its setup")).expect("the setup measured");
    let tool = section.tool(one.op.tool).expect("its tool");
    let parts = OperationParts::of(&section, &one.op.kind);
    let path = operation_path(OperationInput { kind: &one.op.kind, tool, setup, parts: &parts }).expect("its path");
    let runs = path.drawn(Length::mm(0.01));
    runs.iter().flat_map(|run| &run.points).map(|at| path.frame.point(*at).z).fold(f64::INFINITY, f64::min)
}

/// The row named by `row` reopened, `text` typed in its field `field` and applied.
fn retyped(driver: &mut Driver, row: Key, field: &FieldKey, text: &str) {
    reopened(driver, row);
    driver.type_field(field, text).expect("the value typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
}

/// The first row named by `row` reopened by a double click.
fn reopened(driver: &mut Driver, row: Key) {
    let words = qymcad_harness::plan_row_words(driver, row, 1);
    driver.double_click_words(&words).expect("the row double-clicked");
    driver.settle().expect("the program comes to rest");
}

/// A cut to make: its command, its row, the depth typed - none for the one offered - and the height its bottom stands
/// at in the part.
struct Cut {
    name: &'static str,
    command: Code,
    row: Key,
    depth: Option<&'static str>,
    bottom: f64,
}

/// THE MARGIN OVER THE TOP CHANGED MOVES NO BOTTOM OF A CUT: up, down and to nothing, the path ends at the same height
/// of the part; reopened, the cut shows its depth from the stock as it stands now, and Enter leaves it there.
#[test]
fn a_margin_changed_leaves_the_bottom_of_every_cut_where_it_was_in_the_part() {
    let height = qymcad_tool::kit::BLOCK.height;
    let cuts = [
        Cut {
            name: "pocket-offered",
            command: code!("pocket"),
            row: key!("cam-plan-pocket-row"),
            depth: None,
            bottom: height,
        },
        Cut {
            name: "pocket-typed",
            command: code!("pocket"),
            row: key!("cam-plan-pocket-row"),
            depth: Some("3"),
            bottom: height - 2.0,
        },
        Cut {
            name: "contour-offered",
            command: code!("contour"),
            row: key!("cam-plan-contour-row"),
            depth: None,
            bottom: height,
        },
        Cut {
            name: "contour-typed",
            command: code!("contour"),
            row: key!("cam-plan-contour-row"),
            depth: Some("6"),
            bottom: height - 5.0,
        },
    ];
    for cut in cuts {
        let mut driver = crate::start(&format!("machining-margins-{}", cut.name));
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        let aim = Aim::Face(qymcad_tool::kit::BLOCK.top());
        qymcad_harness::run_on(&mut driver, RunOn { aim: &aim, command: cut.command, ends: RunEnds::InHand })
            .expect("the command run on the top");
        if let Some(depth) = cut.depth {
            driver.type_field(&FieldKey::of(code!("depth")), depth).expect("the depth typed");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        driver.clear_selection().expect("the selection let go");
        let near = |a: f64, b: f64| (a - b).abs() <= tol::WELD.mm;
        assert!(near(lowest(&driver), cut.bottom), "GUARD: {} ends at {}", cut.name, lowest(&driver));
        // the margin of a fresh setup is 1 mm
        for top in ["4", "0.25"] {
            retyped(&mut driver, key!("cam-plan-setup-row"), &FieldKey::of(code!("top")), top);
            let now = lowest(&driver);
            assert!(near(now, cut.bottom), "{}: a margin of {top} moves its bottom {} -> {now}", cut.name, cut.bottom);
            reopened(&mut driver, cut.row);
            let margin: f64 = top.parse().expect("a number");
            let shown = crate::number_in_hand(&driver, code!("depth")).expect("the depth of the tool in hand");
            assert!(near(shown, height + margin - cut.bottom), "{}: under {top} it shows {shown}", cut.name);
            driver.enter().expect("Enter");
            driver.settle().expect("the program comes to rest");
            driver.clear_selection().expect("the selection let go");
            assert!(near(lowest(&driver), cut.bottom), "{}: Enter on it reopened moves its bottom", cut.name);
        }
        driver.quit();
    }
}

/// THE MARGIN MADE THINNER SENDS NO CUTTER INTO THE PART: the top cleared as the tool offers, under a margin less than
/// the one it was made under, spoils nothing.
#[test]
fn the_top_cleared_under_a_margin_made_thinner_is_not_cut_into_the_part() {
    let mut driver = crate::start("machining-margins-thinner");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("pocket"));
    retyped(&mut driver, key!("cam-plan-setup-row"), &FieldKey::of(code!("top")), "0.25");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    driver.press_words(&driver.say(key!("cam-sim-to-end"))).expect("the end of the run");
    driver.settle().expect("the program comes to rest");
    let spoilt = laid_volume(&mut driver, "machining-gouge").expect("what is laid measured");
    assert!(spoilt.abs() < 1e-9, "the cutter goes into the part: {spoilt} mm^3 of it marked");
    assert!(laid_volume(&mut driver, "machining-stock").expect("the stock measured") > 0.0, "GUARD: no stock is shown");
    driver.quit();
}

/// The part changed in the CAD by `change`, the Machining worked in again after.
fn changed_in_the_cad(driver: &mut Driver, change: impl FnOnce(&mut Driver)) {
    qymcad_harness::press_machining(driver).expect("the CAD worked in");
    change(driver);
    driver.put_down().expect("nothing in hand");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::press_machining(driver).expect("the Machining worked in");
}

/// The part changed in the CAD by `change`, and brought into the Machining again.
fn changed_and_brought_again(driver: &mut Driver, change: impl FnOnce(&mut Driver)) {
    changed_in_the_cad(driver, change);
    crate::machining::press_part_entry(driver, key!("cam-reimport-hint"));
    driver.settle().expect("the part brought in again");
}

/// The block made 15 high in the CAD.
fn made_higher(driver: &mut Driver) {
    let of_kind = |read: qymcad_session::SessionView<'_>| {
        let prism = |node: &qymcad_doc::Node| node.kind.code() == qymcad_doc::FeatureCode::Prism;
        read.doc().timeline().in_order().find(|node| prism(node)).map(|node| node.id)
    };
    let block = driver.harness().read(of_kind).flatten().expect("the extrusion of the block");
    driver.open_row(qymcad_doc::AnyId::Node(block)).expect("the extrusion reopened");
    driver.type_field(&FieldKey::of(code!("length")), &format!("{GROWN}")).expect("the block made higher");
    driver.enter().expect("Enter");
}

/// How high the block is made, mm.
const GROWN: f64 = 15.0;

/// A CUT TAKEN AGAIN ON A PART GROWN SINCE STANDS AS IT STOOD AGAINST ITS FACE: cleared down to the top, down to the
/// new top; 2 mm under the top, 2 mm under the new one.
#[test]
fn a_cut_taken_again_on_a_part_grown_since_keeps_its_place_against_its_face() {
    let cuts = [
        AgainCut { name: "offered", depth: None, under: 0.0 },
        AgainCut { name: "typed", depth: Some("3"), under: 2.0 },
    ];
    for cut in cuts {
        let mut driver = crate::start(&format!("machining-margins-grown-{}", cut.name));
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        let aim = Aim::Face(qymcad_tool::kit::BLOCK.top());
        qymcad_harness::run_on(&mut driver, RunOn { aim: &aim, command: code!("pocket"), ends: RunEnds::InHand })
            .expect("the command run on the top");
        if let Some(depth) = cut.depth {
            driver.type_field(&FieldKey::of(code!("depth")), depth).expect("the depth typed");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        driver.clear_selection().expect("the selection let go");
        changed_and_brought_again(&mut driver, made_higher);
        reopened(&mut driver, key!("cam-plan-pocket-row"));
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let now = lowest(&driver);
        assert!((now - (GROWN - cut.under)).abs() <= tol::WELD.mm, "{}: its bottom stands at {now}", cut.name);
        driver.quit();
    }
}

/// A pocket taken again: the depth typed, and how far its bottom stands under the face it clears.
struct AgainCut {
    name: &'static str,
    depth: Option<&'static str>,
    under: f64,
}

/// THE DEPTH TYPED OUTLIVES THE EDGES IT WAS TYPED ON: a corner of the part rounded in the CAD, the edges of the pocket
/// close no chain any more; reopened, it shows the depth it was made with, and made on the face picked anew it ends
/// where it did.
#[test]
fn a_cut_whose_edges_are_gone_reopens_with_the_depth_it_was_made_with() {
    let mut driver = crate::start("machining-margins-edges-gone");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let BlockSize { width, depth, .. } = qymcad_tool::kit::BLOCK;
    let rim = |at: Point2| Aim::Edge(qymcad_tool::kit::BLOCK.on_top(at));
    let first = rim(Point2 { x: width * 0.5, y: 0.0 });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &first, command: code!("pocket"), ends: RunEnds::InHand })
        .expect("the command run on an edge of the top");
    let others =
        [Point2 { x: width, y: depth * 0.5 }, Point2 { x: width * 0.5, y: depth }, Point2 { x: 0.0, y: depth * 0.5 }];
    for edge in others {
        driver.click_aim(&rim(edge)).expect("an edge of the top picked");
    }
    driver.type_field(&FieldKey::of(code!("depth")), "3").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    let made = lowest(&driver);
    changed_and_brought_again(&mut driver, |driver| {
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        let upright = Aim::Edge(Point3 { x: 0.0, y: 0.0, z: 5.0 });
        let radius = qymcad_harness::Typed::number(code!("radius"), 3.0);
        driver
            .use_tool(&qymcad_harness::ToolUse::of(fillet, vec![upright], vec![radius]))
            .expect("the corner rounded in the CAD");
    });
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    let shown = crate::number_in_hand(&driver, code!("depth"));
    let picked = qymcad_phrase::Phrase::new(key!("opt-selected-n")).with("n", qymcad_phrase::Arg::Count(4));
    let cross = driver.slot_reset(&driver.harness().say(&picked)).map(|cross| cross.center());
    driver.click(cross.expect("the cross of the edges picked")).expect("the edges let go");
    driver.click_aim(&top).expect("the top picked anew");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let now = lowest(&driver);
    driver.quit();
    assert_eq!(shown, Some(3.0), "the depth typed is lost with the edges");
    assert!((now - made).abs() <= tol::WELD.mm, "made anew on the face it ends at {now}, not at {made}");
}

/// A CUT OPEN IN HAND OUTLIVES ITS PART BROUGHT IN AGAIN: while the copy is drawn anew the cut cannot be reopened,
/// which is no word that it is gone - the tool stays in hand with what was typed in it.
#[test]
fn a_cut_open_while_its_part_is_brought_in_again_stays_in_hand_with_what_was_typed() {
    let mut driver = crate::start("machining-margins-in-hand");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("pocket"), ends: RunEnds::InHand })
        .expect("the command run on the top");
    driver.type_field(&FieldKey::of(code!("depth")), "3").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    changed_in_the_cad(&mut driver, made_higher);
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("a stepover typed");
    crate::machining::press_part_entry(&mut driver, key!("cam-reimport-hint"));
    driver.settle().expect("the part brought in again");
    let typed = crate::number_in_hand(&driver, code!("stepover"));
    driver.quit();
    assert_eq!(typed, Some(1.5), "the tool in hand is put down, or what was typed in it is lost");
}
