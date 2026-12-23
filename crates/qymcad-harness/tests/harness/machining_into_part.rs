//! A CUT GOING INTO THE PART IS SEEN BEFORE IT IS MADE: "Clear pocket" and "Cut contour", going deeper than the part
//! stands under the cutter - the face picked, the floor of a pocket of the part under its rim, the shelf round a
//! boss, a rail beside it, the rounding at its foot, a pin alone in the middle of a pocket - say how deep they go
//! into it and the depth that stops at it, and with no stock over it what to cut instead; a cut to the face, one
//! round the part and one down a hole drilled through say nothing. A part turned over is held from the side it is cut
//! from. A simulation shows the edges of the part through the stock.

use qymcad_harness::{Fixture, RunEnds, RunOn};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::kit::BLOCK;
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::cut_pixels;
use crate::machining_entry::{Chosen, choose};

/// What a cut is asked of and how deep, and the face of the part it goes past.
struct Case {
    says: &'static str,
    aim: Aim,
    tool: qymcad_value::Code,
    /// Cut inside the chain: the side of a contour.
    inside: qymcad_tool::Lit,
    /// The diameter of the cutter, as typed.
    wide: &'static str,
    depth: f64,
    /// What it goes past; `None` for a cut that goes into nothing.
    past: Option<Past>,
}

/// What of the part a cut goes past.
#[derive(Clone, Copy)]
enum Past {
    /// A level face this deep under the top of the stock.
    Face(f64),
    /// A slope or a rounding, the highest of it under the cutter at no round depth.
    Slope,
}

/// The stock over the part of the fixture, mm.
pub(crate) const OVER: f64 = 1.0;

/// What is wrong with the words said of the cuts `cases`, each taken in hand and typed on the setup the driver stands
/// at.
fn wrongly_said(driver: &mut qymcad_harness::Driver, cases: Vec<Case>) -> Vec<String> {
    let mut faults = Vec::new();
    for case in cases {
        driver.clear_selection().expect("the selection let go");
        let sided = case.tool == code!("contour");
        let run = RunOn { aim: &case.aim, command: case.tool, ends: RunEnds::InHand };
        qymcad_harness::run_on(driver, run).expect("the cut taken");
        // the side comes back as the contour before it left it
        if sided {
            let choice = match case.inside {
                qymcad_tool::Lit::On => code!("inside"),
                qymcad_tool::Lit::Off => code!("outside"),
            };
            choose(driver, Chosen { group: code!("side"), choice });
        }
        driver.type_field(&FieldKey::of(code!("diameter")), case.wide).expect("the cutter typed");
        faults.extend(wrong_words(driver, Typed { says: case.says, depth: case.depth, past: case.past }));
        driver.escape().expect("Esc");
        driver.settle().expect("the program comes to rest");
    }
    faults
}

/// A depth typed into the cut in hand, and what of the part it goes past.
#[derive(Clone, Copy)]
struct Typed {
    says: &'static str,
    depth: f64,
    past: Option<Past>,
}

/// What is wrong with the words said of the cut in hand once its depth is `typed`; `None` for the right words.
fn wrong_words(driver: &mut qymcad_harness::Driver, typed: Typed) -> Option<String> {
    let Typed { says, depth, past } = typed;
    driver.type_field(&FieldKey::of(code!("depth")), &format!("{depth}")).expect("the depth typed");
    driver.settle().expect("the program comes to rest");
    let said = |past: f64| {
        let into = Arg::length(depth - past);
        driver.harness().say(&if past > 0.0 {
            Phrase::new(key!("cam-cut-into-part")).with("into", into).with("depth", Arg::length(past))
        } else {
            Phrase::new(key!("cam-cut-into-bare-part")).with("into", into)
        })
    };
    // either is told by the words before its first number
    let shown = crate::machining::shown_like(driver, &said(OVER));
    // the mark of a warning stands before the words
    let right = match (&shown, past) {
        (Some(shown), Some(Past::Face(past))) => shown.ends_with(&said(past)),
        (Some(_), Some(Past::Slope)) | (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    };
    (!right).then(|| format!("{says}: {shown:?}"))
}

#[test]
fn a_cut_past_a_face_of_the_part_says_how_deep_it_goes_into_it() {
    let mut driver = crate::start("machining-into-part");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    let top = || Aim::Face(Point3 { x: 36.0, y: 26.0, z: BLOCK.height });
    let rim = || Aim::Edge(Point3 { x: 8.0, y: 5.0, z: BLOCK.height });
    // the rim of the hole 5 deep
    let blind = || Aim::Edge(Point3 { x: 25.0, y: 22.0, z: BLOCK.height });
    let (off, on) = (qymcad_tool::Lit::Off, qymcad_tool::Lit::On);
    let case = |says, aim, tool, inside, depth, past| Case { says, aim, tool, inside, wide: "3", depth, past };
    let cases = vec![
        case("a pocket to the face", top(), code!("pocket"), off, OVER, None),
        case("a pocket 4 into the part", top(), code!("pocket"), off, OVER + 4.0, Some(Past::Face(OVER))),
        case("a facing to the face", top(), code!("face"), off, OVER, None),
        case("a facing into the part", top(), code!("face"), off, OVER + 1.0, Some(Past::Face(OVER))),
        case("a contour round the part", top(), code!("contour"), off, OVER + 4.0, None),
        case("a contour inside the face", top(), code!("contour"), on, OVER + 0.5, Some(Past::Face(OVER))),
        case("a pocket down the hole", rim(), code!("pocket"), off, OVER + 4.0, None),
        case("a pocket to the floor of the blind hole", blind(), code!("pocket"), off, OVER + 5.0, None),
        case("a pocket past the floor", blind(), code!("pocket"), off, OVER + 8.0, Some(Past::Face(OVER + 5.0))),
        case(
            "a contour inside past the floor",
            blind(),
            code!("contour"),
            on,
            OVER + 8.0,
            Some(Past::Face(OVER + 5.0)),
        ),
    ];
    let mut faults = wrongly_said(&mut driver, cases);
    // with no stock over the part there is no depth that stops at its face
    let setup = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&setup).expect("the setup reopened");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("top")), "0").expect("no margin over the top");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let bare =
        case("a pocket in a part with no stock over it", top(), code!("pocket"), off, 2.0, Some(Past::Face(0.0)));
    faults.extend(wrongly_said(&mut driver, vec![bare]));
    driver.quit();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The top of the boss.
fn boss_top() -> Aim {
    Aim::Face(Point3 { x: 13.0, y: 13.0, z: BLOCK.height + 10.0 })
}

/// The block with a boss changed by `change`, brought in and set up.
fn on_the_boss(name: &str, change: fn(&mut qymcad_harness::Driver)) -> qymcad_harness::Driver {
    set_up(name, &PartSetUp { fixture: Fixture::BlockWithBossAndBore, change, top: boss_top() })
}

/// A part built by a fixture, changed, brought in by a click on its top and set up there.
struct PartSetUp {
    fixture: Fixture,
    change: fn(&mut qymcad_harness::Driver),
    top: Aim,
}

/// The part `part` brought in and set up, in a check of its own named `name`.
fn set_up(name: &str, part: &PartSetUp) -> qymcad_harness::Driver {
    let mut driver = crate::start(name);
    part.fixture.build(&mut driver).expect("the part built");
    (part.change)(&mut driver);
    driver.put_down().expect("nothing in hand");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    qymcad_harness::bring_in_at(&mut driver, &part.top).expect("the part brought in");
    let setup = RunOn { aim: &part.top, command: code!("setup"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the part set up");
    driver
}

/// A part left as its fixture built it.
fn as_built(_driver: &mut qymcad_harness::Driver) {}

/// The words of a contour round the top of the boss of 20 x 10 that stands 10 over the top of the
/// block, for every depth of `cuts`, the part first changed by `change`.
fn wrongly_said_round_the_boss(name: &str, change: fn(&mut qymcad_harness::Driver), cuts: &[RoundBoss]) -> Vec<String> {
    let mut driver = on_the_boss(name, change);
    let case = |cut: &RoundBoss| Case {
        says: cut.says,
        aim: boss_top(),
        tool: code!("contour"),
        inside: qymcad_tool::Lit::Off,
        wide: cut.wide,
        depth: cut.depth,
        past: cut.past,
    };
    let faults = wrongly_said(&mut driver, cuts.iter().map(case).collect());
    driver.quit();
    faults
}

/// A contour round the boss: how deep, and what it goes past.
struct RoundBoss {
    says: &'static str,
    wide: &'static str,
    depth: f64,
    past: Option<Past>,
}

/// How deep under the top of the stock the shelf round the boss stands.
const SHELF: f64 = OVER + 10.0;

/// A rail 38 long and 5 high stands on the block 1 mm from the boss, its ends farther from it than the cutter is wide.
fn with_a_rail(driver: &mut qymcad_harness::Driver) {
    rail_between(driver, RailAcross { near: 21.0, far: 25.0 });
}

/// The same rail 6 mm before the boss, past what the passes of a cutter of 3 clear: on the side of the boss lowest on
/// the table, at the middle of which the cutter goes onto the contour and off it.
fn with_a_rail_beyond_the_passes(driver: &mut qymcad_harness::Driver) {
    rail_between(driver, RailAcross { near: 1.0, far: 4.0 });
}

/// Where a rail along the block stands across it, mm.
#[derive(Clone, Copy)]
struct RailAcross {
    near: f64,
    far: f64,
}

/// A rail 38 long and 5 high on the block, standing `across` it.
fn rail_between(driver: &mut qymcad_harness::Driver, across: RailAcross) {
    let shelf = Aim::Face(Point3 { x: 5.0, y: 5.0, z: BLOCK.height });
    qymcad_harness::sketch_on(driver, shelf).expect("a sketch on the shelf");
    let corner = |x, y| Point2 { x, y };
    let rail = qymcad_harness::Corners { from: corner(1.0, across.near), to: corner(39.0, across.far) };
    qymcad_harness::rectangle(driver, rail).expect("the rail drawn");
    driver.finish_open().expect("the sketch finished");
    qymcad_harness::extrude(driver, 5.0).expect("the rail extruded");
}

/// The foot of the boss at its front rounded by 2.
fn with_a_rounded_foot(driver: &mut qymcad_harness::Driver) {
    foot_rounded(driver, 2.0);
}

/// The same foot rounded by 1.
fn with_a_foot_rounded_by_one(driver: &mut qymcad_harness::Driver) {
    foot_rounded(driver, 1.0);
}

/// The foot of the boss at its front rounded by `radius`.
fn foot_rounded(driver: &mut qymcad_harness::Driver, radius: f64) {
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.clear_selection().expect("nothing selected");
    let foot = vec![Aim::Edge(Point3 { x: 20.0, y: 10.0, z: BLOCK.height })];
    let radius = vec![qymcad_harness::Typed::number(code!("radius"), radius)];
    driver.use_tool(&qymcad_harness::ToolUse::of(fillet, foot, radius)).expect("the foot rounded");
}

#[test]
fn a_contour_round_a_boss_says_when_it_goes_into_what_stands_round_it() {
    let cut = |says, depth, past| RoundBoss { says, wide: "3", depth, past };
    let shelf = [cut("down to the shelf", SHELF, None), cut("past the shelf", SHELF + 3.0, Some(Past::Face(SHELF)))];
    let rail = [
        cut("through the rail", SHELF, Some(Past::Face(OVER + 5.0))),
        cut("over it", OVER + 4.0, None),
        // the rail stands from 1 to 5 off the boss, the middle of a cutter of 12 past it
        RoundBoss { wide: "12", ..cut("a wide cutter through the rail", SHELF, Some(Past::Face(OVER + 5.0))) },
    ];
    let foot = [cut("into the rounded foot", SHELF, Some(Past::Slope)), cut("over the foot", SHELF - 2.0, None)];
    let mut faults = wrongly_said_round_the_boss("machining-into-shelf", |_| {}, &shelf);
    faults.extend(wrongly_said_round_the_boss("machining-into-rail", with_a_rail, &rail));
    faults.extend(wrongly_said_round_the_boss("machining-into-foot", with_a_rounded_foot, &foot));
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A BULL NOSE CUTS THE FOOT OF THE BOSS ROUNDED BY ITS OWN CORNER, and nothing is said of it; a flat end mill goes
/// into the rounding, and the bull nose past the shelf goes into the shelf.
#[test]
fn a_bull_nose_round_a_boss_whose_foot_is_rounded_as_its_corner_goes_into_nothing() {
    let mut driver = on_the_boss("machining-into-foot-by-bull", with_a_foot_rounded_by_one);
    let top = boss_top();
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("the contour in hand");
    let mut faults = Vec::new();
    let mut held = |cutter: &str, typed: Typed| {
        let mode = crate::machining_tools::tool_named(&driver, cutter);
        driver.set_mode(&mode).unwrap_or_else(|why| panic!("{cutter}: {why:?}"));
        driver.settle().expect("the program comes to rest");
        faults.extend(wrong_words(&mut driver, typed));
    };
    let shelf = SHELF + 3.0;
    held("Flat end mill 6 mm, 2 flutes", Typed { says: "flat", depth: SHELF, past: Some(Past::Slope) });
    held("Bull nose 6 mm", Typed { says: "bull nose", depth: SHELF, past: None });
    held("Bull nose 6 mm", Typed { says: "bull nose past the shelf", depth: shelf, past: Some(Past::Face(SHELF)) });
    driver.quit();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A way onto the wall or off it chosen in the box, and the field of its size.
struct Way {
    group: qymcad_value::Code,
    choice: qymcad_value::Code,
    size: qymcad_value::Code,
}

/// The passes of a contour clear the rail: what goes down or comes onto the wall farther out is held against it too.
#[test]
fn a_contour_whose_way_in_or_out_goes_into_the_part_says_so() {
    let past = Some(Past::Face(OVER + 5.0));
    let cut = |says, past| RoundBoss { says, wide: "3", depth: SHELF, past };
    let beside = [cut("the passes and the lead out offered go between", None)];
    let mut faults = wrongly_said_round_the_boss("machining-into-rails", with_a_rail_beyond_the_passes, &beside);
    let ways = [
        Way { group: code!("entry"), choice: code!("helix"), size: code!("helix-radius") },
        Way { group: code!("lead-in"), choice: code!("line"), size: code!("lead-in-size") },
        Way { group: code!("lead-out"), choice: code!("arc"), size: code!("lead-out-size") },
    ];
    for Way { group, choice, size } in ways {
        let mut driver = on_the_boss("machining-into-rails-by-a-way", with_a_rail_beyond_the_passes);
        qymcad_harness::run_on(
            &mut driver,
            RunOn { aim: &boss_top(), command: code!("contour"), ends: RunEnds::InHand },
        )
        .expect("the contour taken");
        driver.type_field(&FieldKey::of(code!("diameter")), "3").expect("the cutter typed");
        let mode = qymcad_tool::ModeIs {
            group: qymcad_tool::ModeKey::of(group.clone()),
            choice: qymcad_tool::ChoiceKey::of(choice),
        };
        driver.set_mode(&mode).expect("the way chosen");
        driver.settle().expect("the program comes to rest");
        driver.type_field(&FieldKey::of(size), "4").expect("its size typed");
        let typed = |depth, past| Typed { says: "a way into the rail", depth, past };
        for one in [typed(SHELF, past), typed(OVER + 4.0, None)] {
            faults.extend(wrong_words(&mut driver, one).map(|fault| format!("{group:?}: {fault}")));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_cut_of_a_part_turned_over_is_held_against_it_from_below() {
    let mut driver = crate::start("machining-into-part-below");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::machining_setup::turned_over(&mut driver);
    let under = || Aim::Face(Point3 { x: 20.0, y: 15.0, z: 0.0 });
    let case = |says, depth, past| Case {
        says,
        aim: under(),
        tool: code!("pocket"),
        inside: qymcad_tool::Lit::Off,
        wide: "3",
        depth,
        past,
    };
    let cases = vec![
        case("a pocket to the face below", OVER, None),
        case("a pocket 4 into the part from below", OVER + 4.0, Some(Past::Face(OVER))),
    ];
    // the part lies on its table bottom up: the face below is the one seen from above
    let faults = wrongly_said(&mut driver, cases);
    driver.quit();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A pin 1 by 1, 3 high, on the top of the block between the columns of places the preview asks (1.25 mm apart in a
/// part 40 wide): the pocket inside the edges of that top down to its face goes round the pin, a facing down to that
/// face goes through it.
#[test]
fn a_facing_through_a_pin_alone_in_the_middle_says_so_and_a_pocket_goes_round_it() {
    const PIN: f64 = 3.0;
    let mut driver = crate::start("machining-into-pin");
    Fixture::Block.build(&mut driver).expect("the block");
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: BLOCK.height });
    qymcad_harness::sketch_on(&mut driver, top).expect("a sketch on the top");
    let corner = |x, y| Point2 { x, y };
    let pin = qymcad_harness::Corners { from: corner(17.0, 15.0), to: corner(18.0, 16.0) };
    qymcad_harness::rectangle(&mut driver, pin).expect("the pin drawn");
    driver.finish_open().expect("the sketch finished");
    qymcad_harness::extrude(&mut driver, PIN).expect("the pin extruded");
    driver.put_down().expect("nothing in hand");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    let side = Aim::Face(Point3 { x: 5.0, y: 5.0, z: BLOCK.height });
    qymcad_harness::bring_in_at(&mut driver, &side).expect("the part brought in");
    let setup = RunOn { aim: &side, command: code!("setup"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the part set up");
    driver.clear_selection().expect("the selection let go");
    let pocket = driver.tool(qymcad::harness::MACHINING, code!("pocket")).expect("the pocket");
    let edge = |x, y| Aim::Edge(BLOCK.on_top(Point2 { x, y }));
    let (x, y) = (BLOCK.width, BLOCK.depth);
    let edges = vec![edge(x / 4.0, 0.0), edge(x, y / 4.0), edge(x / 4.0, y), edge(0.0, y / 4.0)];
    let mut using = qymcad_harness::ToolUse::of(pocket, edges, Vec::new());
    using.end = qymcad_harness::End::InHand;
    driver.use_tool(&using).expect("the pocket taken");
    let round = Typed { says: "a pocket down to the face round the pin", depth: OVER + PIN, past: None };
    let mut faults: Vec<String> = wrong_words(&mut driver, round).into_iter().collect();
    driver.put_down().expect("nothing in hand");
    let facing = Case {
        says: "a facing down to the face through the pin",
        aim: side,
        tool: code!("face"),
        inside: qymcad_tool::Lit::Off,
        wide: "6",
        depth: OVER + PIN,
        past: Some(Past::Face(OVER)),
    };
    faults.extend(wrongly_said(&mut driver, vec![facing]));
    driver.quit();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_simulation_shows_the_edges_of_the_part_through_the_whole_stock() {
    let mut driver = crate::start("machining-part-in-stock");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: BLOCK.height });
    let run = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("a contour cut");
    driver.clear_selection().expect("the selection let go");
    let before = driver.pixels_of(&[qymcad_scheme::Role::MachinePart]).expect("a picture of the view");
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let seen = driver.pixels_of(&[qymcad_scheme::Role::MachinePart]).expect("a picture of the view");
    driver.quit();
    assert!(seen > before + 200, "the part is not seen in the whole stock: {seen} pixels, {before} before");
}

/// Reported behaviour: the outline of a part whose corners are splines leaving the sides at a slant was refused a
/// contour by a cutter of 6 mm, as if the cutter left nothing of it.
#[test]
fn a_part_with_spline_corners_is_cut_round_by_the_cutter_offered() {
    let Some(sample) = crate::private_samples::sample("cam/part-with-spline-corners.qcad") else {
        eprintln!("PASSED OVER: cam/part-with-spline-corners.qcad is not among the private samples");
        return;
    };
    let mut driver = crate::start("machining-spline-corners");
    driver.open(&sample).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    qymcad_harness::press_machining(&mut driver).expect("the Machining chosen");
    let before = cut_pixels(&mut driver);
    let top = Aim::Face(Point3 { x: 0.0, y: 16.0, z: 18.0 });
    let run = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("the contour taken");
    let drawn = cut_pixels(&mut driver);
    let made = crate::machining::cam_section(&driver).operations().count();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let after = crate::machining::cam_section(&driver).operations().count();
    driver.quit();
    assert!(drawn > before + 50, "the path is not drawn before Enter: {drawn} pixels, {before} before");
    assert_eq!(after, made + 1, "Enter added no contour");
}

/// A FACING IS HELD AGAINST EVERY PART OF ITS SETUP: the top of a tab 10 high picked between two uprights 40 high,
/// set up together - the facing takes the whole stock off, so it goes 30 into the uprights, and says so though the
/// part picked stands clear of it.
#[test]
fn a_facing_down_to_a_low_part_says_how_deep_it_goes_into_a_higher_one_beside_it() {
    let mut driver = crate::start("machining-face-over-two");
    Fixture::TwoWallsAndATab.build(&mut driver).expect("two uprights and a tab");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    let tab = || Aim::Face(Point3 { x: 30.0, y: 3.0, z: 10.0 });
    let tops = [Aim::Face(Point3 { x: 5.0, y: 15.0, z: 40.0 }), Aim::Face(Point3 { x: 55.0, y: 15.0, z: 40.0 }), tab()];
    for top in &tops {
        qymcad_harness::bring_in_at(&mut driver, top).expect("a part brought in");
    }
    driver.clear_selection().expect("nothing selected");
    driver.select(&tops).expect("every part selected");
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let facing = Case {
        says: "a facing of the tab between the uprights",
        aim: tab(),
        tool: code!("face"),
        inside: qymcad_tool::Lit::Off,
        wide: "6",
        depth: OVER + 30.0,
        past: Some(Past::Face(OVER)),
    };
    let faults = wrongly_said(&mut driver, vec![facing]);
    driver.quit();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A FACING TAKEN ON A ROUND SIDE GOES DOWN TO THE TOP OF ITS PART: a cylinder standing on its setup, its round side
/// clicked and Face taken; the depth offered is the margin of the stock over the top (1 mm, a fresh setup's), nothing
/// is said of a cut into the part, and Enter makes a facing to the top of the part. Reported behaviour: the field kept
/// an earlier 2 mm and the facing went 1.8 mm into the cylinder.
#[test]
fn a_facing_taken_on_a_round_side_goes_down_to_the_top_of_its_part_and_no_deeper() {
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 });
    let part = PartSetUp { fixture: Fixture::CylinderBody, change: as_built, top };
    let mut driver = set_up("machining-face-round-side", &part);
    let side = Aim::Face(Point3 { x: 30.0, y: 15.0, z: 5.0 });
    let face = RunOn { aim: &side, command: code!("face"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, face).expect("Face taken on the round side");
    driver.settle().expect("the program comes to rest");
    let depth = crate::number_in_hand(&driver, code!("depth"));
    let margin = qymcad_cam::Margins::DEFAULT.top().mm;
    let into = Phrase::new(key!("cam-cut-into-bare-part")).with("into", Arg::length(margin));
    let said = crate::machining::shown_like(&driver, &driver.harness().say(&into));
    crate::machining::enter(&mut driver);
    let record = crate::machining::the_one(crate::machining::facings(&driver));
    driver.quit();
    assert!(depth.is_some_and(|depth| (depth - margin).abs() < 1e-6), "the depth offered is {depth:?}, not {margin}");
    assert!(said.is_none(), "a cut into the part is said of a facing to its top: {said:?}");
    assert!(matches!(record.to, qymcad_cam::FaceTo::TopOf(_)), "the facing goes to {:?}", record.to);
}

/// A POCKET OVER TWO PARTS WHOSE TOPS STAND AT TWO HEIGHTS IS HELD AGAINST EACH AT ITS OWN: the second block 5 higher,
/// the depth typed past its top and short of the top of the first - it is told how deep it goes into the higher one.
#[test]
fn a_pocket_over_two_parts_says_how_deep_it_goes_into_the_higher_one() {
    let mut blocks = crate::machining_flats::side_by_side("machining-into-part-two", 5.0);
    let driver = &mut blocks.driver;
    crate::machining_contour::select_all(driver, &blocks.tops);
    driver.run_named(qymcad::harness::MACHINING, code!("pocket")).expect("the pocket taken");
    driver.settle().expect("the program comes to rest");
    let wrong: Vec<String> = [
        Typed { says: "to the higher top", depth: OVER, past: None },
        Typed { says: "3 into the higher one", depth: OVER + 3.0, past: Some(Past::Face(OVER)) },
    ]
    .into_iter()
    .filter_map(|typed| wrong_words(driver, typed))
    .collect();
    blocks.driver.quit();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A CONTOUR THAT CLEARS THE STOCK TO ITS EDGE CUTS WHATEVER STANDS IN IT: round one block of two set up together it
/// tells of the other; with one pass along the walls it does not.
#[test]
fn passes_to_the_edge_of_the_stock_tell_of_another_part_standing_in_it_and_one_pass_does_not() {
    let mut blocks = crate::machining_flats::side_by_side("machining-into-part-aside", 0.0);
    let driver = &mut blocks.driver;
    let taken = RunOn { aim: &Aim::Face(blocks.near), command: code!("contour"), ends: RunEnds::InHand };
    qymcad_harness::run_on(driver, taken).expect("the contour taken");
    driver.type_field(&FieldKey::of(code!("diameter")), "1").expect("a cutter that passes between them");
    driver.type_field(&FieldKey::of(code!("depth")), "4").expect("a depth under the tops of both");
    let told = |driver: &mut qymcad_harness::Driver, choice| {
        choose(driver, Chosen { group: code!("aside"), choice });
        driver.settle().expect("the program comes to rest");
        crate::machining::says(driver, &driver.say(key!("cam-aside-neighbour")))
    };
    let edge = told(driver, code!("stock-edge"));
    let one = told(driver, code!("one"));
    blocks.driver.quit();
    assert!(edge, "the other part in the stock is not told");
    assert!(!one, "one pass along the walls tells of the other part");
}
