//! THE TOOL "CLEAR FLAT AREAS" BY ITS RULES, from the click: one click on a block with a recess, a deeper corner in it
//! and a window through it finds its level areas, each with its own height, and Enter adds them as one step; the corner
//! no cutter of 6 mm gets into is told and left. The path keeps the cutter in the recess and off the walls round it.
//! With "Only the selected" on, the face clicked alone is taken; the operation reopened stands as it was made.

use qymcad_cam::{FlatPasses, FlatsOf, FlatsRecord, OperationKind};
use qymcad_harness::{Corners, Driver, FaceDrawn, Fixture, RunEnds, RunOn};
use qymcad_math::{Length, Point2, Point3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, Lit, SwitchIs, SwitchKey, code, kit::BLOCK};

use crate::machining::{cam_operations, cam_section, cut_pixels, says};
use crate::machining_margins::{GROWN, changed_and_brought_again, made_higher};
use crate::machining_windows::{RECESS, the_top, windowed};

/// The flat areas the section holds.
fn flats(driver: &Driver) -> Vec<FlatsRecord> {
    cam_operations(driver, |kind| if let OperationKind::Flats(one) = kind { Some(one.clone()) } else { None })
}

/// "Clear flat areas" run on the face at `on`, ending as `ends` says.
fn clear(driver: &mut Driver, on: Point3, ends: RunEnds) {
    let ask = RunOn { aim: &Aim::Face(on), command: code!("flats"), ends };
    qymcad_harness::run_on(driver, ask).expect("Clear flat areas run");
}

/// A place of the floor of the recess clear of its deeper corner.
pub(crate) fn floor() -> Point3 {
    Point3 { x: 27.0, y: 19.0, z: BLOCK.height - RECESS }
}

/// How high each area of `record` lies in its part.
fn levels(record: &FlatsRecord) -> Vec<f64> {
    record.areas.iter().map(|area| (area.curves.plane.origin.z * 1e3).round() / 1e3).collect()
}

#[test]
fn one_click_takes_every_level_area_at_its_height_and_the_path_keeps_off_the_walls() {
    let mut driver = windowed("machining-flats");
    let steps = driver.undo_steps().expect("the steps");
    let before = cut_pixels(&mut driver);
    clear(&mut driver, Point3 { x: 20.0, y: 4.0, z: BLOCK.height }, RunEnds::InHand);
    let drawn = cut_pixels(&mut driver);
    assert!(drawn > before + 50, "the path is not drawn before Enter: {drawn} pixels, {before} before");
    let narrow = driver.harness().say(&Phrase::new(key!("cam-flats-unreached")).with("count", Arg::count(1_u32)));
    assert!(says(&driver, &narrow), "the corner too narrow for the cutter is not told");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = crate::machining::the_one(flats(&driver));
    assert_eq!(made.of, FlatsOf::Every);
    assert_eq!(levels(&made), [BLOCK.height, BLOCK.height - RECESS, BLOCK.height - 8.0], "the areas of the block");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the areas are not one step");

    let section = cam_section(&driver);
    let entry = section.operations().next().expect("the operation");
    let tool = section.tool(entry.op.tool).expect("its tool");
    let part = section.part(made.areas[0].curves.part).expect("the part").placed.inverse();
    let runs = crate::machining::path_in_world(&section, entry).into_iter();
    let cut = runs.filter(|run| run.kind == qymcad_toolpath::RunKind::Cut);
    let cuts: Vec<Point3> = cut.flat_map(|run| run.points).map(|p| part.point(p)).collect();
    let radius = tool.radius().mm;
    let under_top: Vec<&Point3> = cuts.iter().filter(|p| p.z < BLOCK.height - tol::HELD.mm).collect();
    assert!(!under_top.is_empty(), "the recess is not cut");
    for p in under_top {
        let off = [p.x - 25.0, 35.0 - p.x, p.y - 8.0, 22.0 - p.y].into_iter().fold(f64::INFINITY, f64::min);
        assert!(off >= radius - 0.02, "{p:?} stands {off} from the walls of the recess");
        assert!(p.z >= BLOCK.height - RECESS - tol::HELD.mm, "{p:?} goes under the floor of the recess");
    }
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(flats(&driver).is_empty(), "undo left the areas");
    driver.quit();
}

#[test]
fn only_the_selected_face_is_taken_where_asked_and_the_operation_reopens_as_it_was_made() {
    let mut driver = windowed("machining-flats-picked");
    clear(&mut driver, floor(), RunEnds::InHand);
    for switch in [code!("only-picked"), code!("last-pass")] {
        driver.set_switch(&SwitchIs { key: SwitchKey::of(switch), is: Lit::On }).expect("switched on");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = crate::machining::the_one(flats(&driver));
    assert_eq!(levels(&made), [BLOCK.height - RECESS], "the floor alone");
    assert_eq!(made.passes, FlatPasses::Last, "one pass is asked");
    crate::machining::reopened(&mut driver, key!("cam-plan-flats-row"));
    driver.type_field(&qymcad_tool::FieldKey::of(code!("stock-to-leave")), "0.3").expect("the stock typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let again = crate::machining::the_one(flats(&driver));
    let wanted = FlatsRecord { stock_to_leave: Length::mm(0.3), rates: again.rates, ..made };
    assert_eq!(again, wanted, "the operation reopened is another");
    driver.quit();
}

#[test]
fn the_leads_of_flat_areas_are_kept_as_chosen_and_shown_again() {
    use crate::machining_entry::{Chosen, choose};
    use qymcad_cam::{OpLead, OpLeads};
    let mut driver = windowed("machining-flats-leads");
    clear(&mut driver, floor(), RunEnds::InHand);
    choose(&mut driver, Chosen { group: code!("lead-out"), choice: code!("arc") });
    driver.type_field(&qymcad_tool::FieldKey::of(code!("lead-out-size")), "2").expect("the radius typed");
    crate::machining::enter(&mut driver);
    let made = crate::machining::the_one(flats(&driver));
    let two = |radius: Length| (radius.mm - 2.0).abs() < tol::HELD.mm;
    let kept =
        matches!(made.leads, OpLeads { lead_in: OpLead::Direct, lead_out: OpLead::Arc { radius } } if two(radius));
    assert!(kept, "{:?}", made.leads);
    crate::machining::reopened(&mut driver, key!("cam-plan-flats-row"));
    choose(&mut driver, Chosen { group: code!("lead-in"), choice: code!("arc") });
    crate::machining::enter(&mut driver);
    let again = crate::machining::the_one(flats(&driver));
    assert!(matches!(again.leads.lead_in, OpLead::Arc { .. }), "{:?}", again.leads);
    let leads = OpLeads { lead_in: again.leads.lead_in, ..made.leads };
    assert_eq!(again, FlatsRecord { leads, ..made }, "a lead chosen changes the rest");
    driver.quit();
}

/// A face that cannot be taken, and what is said of it.
struct RefusedFace {
    at: Point3,
    said: qymcad_phrase::Key,
}

#[test]
fn a_level_face_under_the_part_is_not_taken_and_selected_is_refused_as_an_upright_one_is() {
    let mut driver = crate::start("machining-flats-covered");
    Fixture::Block.build(&mut driver).expect("the block");
    // a channel from side to side of the block, a roof of the block over its floor
    let side = Point3 { x: 20.0, y: 0.0, z: 2.0 };
    let corners = Corners { from: Point2 { x: 10.0, y: 3.0 }, to: Point2 { x: 30.0, y: 8.0 } };
    qymcad_harness::extrude_on_face(&mut driver, FaceDrawn { on: side, corners, length: "-40", combine: code!("cut") })
        .expect("extruded out of the face");
    qymcad_harness::part_set_up(&mut driver, &the_top()).expect("the part set up");
    clear(&mut driver, Point3 { x: 20.0, y: 4.0, z: BLOCK.height }, RunEnds::Applied);
    let made = crate::machining::the_one(flats(&driver));
    assert_eq!(levels(&made), [BLOCK.height], "the floor of the channel is taken though the block is over it");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let refused = [
        RefusedFace { at: Point3 { x: 5.0, y: 0.0, z: 5.0 }, said: key!("cam-flats-not-up") },
        RefusedFace { at: Point3 { x: 20.0, y: 2.5, z: 3.0 }, said: key!("cam-flats-covered") },
    ];
    for RefusedFace { at, said } in refused {
        clear(&mut driver, at, RunEnds::InHand);
        let picked = SwitchIs { key: SwitchKey::of(code!("only-picked")), is: Lit::On };
        driver.set_switch(&picked).expect("switched on");
        driver.settle().expect("the program comes to rest");
        let words = driver.say(said);
        assert!(says(&driver, &words), "the face at {at:?} is not refused with \"{words}\"");
        driver.put_down().expect("nothing in hand");
    }
    driver.quit();
}

/// A LEDGE WITH THE PART HANGING BESIDE IT, over a gap past its edge: no loop at the level of the ledge tells of the
/// roof, so it is told by the path, before Enter; the floor of the gap under the roof is left out and counted.
#[test]
fn a_part_hanging_beside_an_area_is_told_before_enter() {
    let mut driver = crate::start("machining-flats-hangs");
    Fixture::Block.build(&mut driver).expect("the block");
    let side = Point3 { x: 8.0, y: 0.0, z: 5.0 };
    let ledge = Corners { from: Point2 { x: 24.0, y: 6.0 }, to: Point2 { x: 40.0, y: 10.0 } };
    let gap = Corners { from: Point2 { x: 16.0, y: 3.0 }, to: Point2 { x: 24.0, y: 8.0 } };
    for corners in [ledge, gap] {
        qymcad_harness::extrude_on_face(
            &mut driver,
            FaceDrawn { on: side, corners, length: "-40", combine: code!("cut") },
        )
        .expect("extruded out of the face");
    }
    qymcad_harness::part_set_up(&mut driver, &the_top()).expect("the part set up");
    clear(&mut driver, Point3 { x: 8.0, y: 4.0, z: BLOCK.height }, RunEnds::InHand);
    let covered = driver.harness().say(&Phrase::new(key!("cam-flats-left-covered")).with("count", Arg::count(1_u32)));
    assert!(says(&driver, &covered), "the floor under the roof is left out with no word");
    assert!(says(&driver, &driver.say(key!("cam-flats-hangs"))), "the roof in the way of the cutter is not told");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(levels(&crate::machining::the_one(flats(&driver))), [BLOCK.height, 6.0], "the areas of the part");
    driver.quit();
}

/// THE PART GROWN IN THE CAD AND BROUGHT IN AGAIN CARRIES ITS FLAT AREAS: the operation is taken again on the part as
/// it stands now by the bringing in itself - its area is the top of the part grown, its other values the same.
#[test]
fn the_areas_carried_by_bringing_the_part_in_again_are_those_of_the_part_grown_since() {
    let mut driver = crate::start("machining-flats-again");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    clear(&mut driver, BLOCK.top(), RunEnds::Applied);
    let was = crate::machining::the_one(flats(&driver));
    assert_eq!(levels(&was), [BLOCK.height]);
    changed_and_brought_again(&mut driver, made_higher);
    let now = crate::machining::the_one(flats(&driver));
    driver.quit();
    assert_eq!(levels(&now), [GROWN], "the top of the part grown is not the area");
    assert_eq!(FlatsRecord { areas: was.areas.clone(), strays: was.strays, ..now }, was, "carried it is another");
}

#[test]
fn a_setup_turned_over_clears_the_under_side_round_the_window_through_it() {
    let mut driver = windowed("machining-flats-turned-over");
    crate::machining_setup::turned_over(&mut driver);
    driver.clear_selection().expect("the selection let go");
    clear(&mut driver, Point3 { x: 20.0, y: 4.0, z: BLOCK.height }, RunEnds::Applied);
    let made = crate::machining::the_one(flats(&driver));
    driver.quit();
    assert_eq!(levels(&made), [0.0], "the under side alone looks up the spindle");
    let [side] = made.areas.as_slice() else { panic!("one area") };
    assert_eq!(side.curves.runs.len(), 2, "the under side and the window through it");
    assert!(side.over.is_empty(), "something is said to stand over the under side");
}

/// Two blocks 2 apart, set up together.
pub(crate) struct SideBySide {
    pub(crate) driver: Driver,
    /// A place of the top of the first.
    pub(crate) near: Point3,
    /// The tops of both, each clicked clear of the other.
    pub(crate) tops: [Aim; 2],
}

/// Two blocks 2 apart set up together, the second standing `raised` over the first, nothing selected.
pub(crate) fn side_by_side(name: &str, raised: f64) -> SideBySide {
    use crate::machining_engrave::{PutAlong, put_along};
    use qymcad_doc::Axis3;
    let mut driver = crate::start(name);
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *crate::assembly::parts(&driver).get(1).expect("the second block");
    put_along(&mut driver, second, PutAlong { axis: Axis3::X, to: "-18" });
    // a part brought in stands on the table: the second rises over the first by its own height
    qymcad_harness::block_as_high_as(&mut driver, qymcad_harness::BlockOf::Last, BLOCK.height + raised)
        .expect("the second block made higher");
    driver.finish_open().expect("the part left");
    driver.settle().expect("rebuilt");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    // the outer sides of the blocks face away from each other: each is clicked on its top, clear of the other
    let near = Point3 { x: 8.0, ..BLOCK.top() };
    let far = Point3 { x: 74.0, z: BLOCK.height + raised, ..BLOCK.top() };
    let tops = [Aim::Face(near), Aim::Face(far)];
    for top in &tops {
        qymcad_harness::bring_in_at(&mut driver, top).expect("a block brought in");
    }
    qymcad_harness::press_machining(&mut driver).expect("back to the CAD");
    qymcad_harness::press_machining(&mut driver).expect("the Machining framing both copies");
    crate::machining_contour::select_all(&mut driver, &tops);
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    crate::machining::enter(&mut driver);
    let together: Vec<usize> = cam_section(&driver).setups().map(|entry| entry.setup.parts.len()).collect();
    assert_eq!(together, [2], "GUARD: one setup of both parts");
    driver.clear_selection().expect("nothing selected");
    SideBySide { driver, near, tops }
}

/// "Clear flat areas" in hand on the first of two blocks, the second standing `raised` over it: whether the second is
/// told to stand in the way.
fn neighbour_told(raised: f64) -> bool {
    let SideBySide { mut driver, near, .. } = side_by_side(&format!("machining-flats-neighbour-{raised}"), raised);
    clear(&mut driver, near, RunEnds::InHand);
    let told = says(&driver, &driver.say(key!("cam-flats-neighbour")));
    driver.quit();
    told
}

/// ANOTHER PART OF THE SETUP IN THE WAY OF A FLAT AREA IS TOLD: the cutter goes past the open edge of the top of one
/// block, 2 from another; standing 5 higher the other is told to be in the way, standing level with it not.
#[test]
fn a_higher_part_beside_an_open_edge_of_a_flat_area_is_told_and_a_level_one_is_not() {
    assert!(neighbour_told(5.0), "the higher part in the way of the cutter is not told");
    assert!(!neighbour_told(0.0), "a part level with the area is told in the way");
}
