//! EVERY END MILL CUTS WHAT IT CAN, from the click: a contour is cut by a ball and by a bull nose chosen on its bar,
//! and where the cut goes through the part the foot the round tip leaves is told with the overcut that takes it away;
//! a pocket offers a bull nose with the stepover of its flat and no ball, whose tip leaves a floor in ridges.

use qymcad_harness::Driver;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Code, FieldKey, ModeKey, code, kit::BLOCK};
use qymcad_toolpath::CutterShape;

use crate::machining::{block_in_hand, cam_section};
use crate::machining_into_part::OVER;
use crate::machining_tools::tool_named;

/// A cutter of the built-in library with a rounded tip.
struct Rounded {
    /// What its name holds.
    name: &'static str,
    /// The corner of its tip, mm.
    corner: f64,
}

/// The ball of 6 mm.
const BALL: Rounded = Rounded { name: "Ball end mill 6 mm", corner: 3.0 };
/// The bull nose of 6 mm.
const BULL: Rounded = Rounded { name: "Bull nose 6 mm", corner: 1.0 };

/// Chooses `cutter` on the bar.
fn cut_by(driver: &mut Driver, cutter: &Rounded) {
    let mode = tool_named(driver, cutter.name);
    driver.set_mode(&mode).unwrap_or_else(|why| panic!("{} chosen on the bar: {why:?}", cutter.name));
    driver.settle().expect("the program comes to rest");
}

/// Types `value` in the field `field` of the cut in hand.
fn put(driver: &mut Driver, field: Code, value: f64) {
    driver.type_field(&FieldKey::of(field), &format!("{value}")).expect("the value typed");
    driver.settle().expect("the program comes to rest");
}

/// The foot a cut leaves: how high it stands, and the overcut that takes it away.
#[derive(Clone, Copy)]
struct Foot {
    high: f64,
    below: f64,
}

/// What is said of `foot`.
fn words(driver: &Driver, foot: Foot) -> String {
    let of = Phrase::new(key!("cam-cut-leaves-foot"));
    driver.harness().say(&of.with("high", Arg::length(foot.high)).with("below", Arg::length(foot.below)))
}

/// Whether what is on screen of a foot is what `wanted` says: nothing for none.
fn foot_is(driver: &Driver, wanted: Option<Foot>) -> bool {
    // told by the words before the first number of them
    let any = words(driver, Foot { high: 1.0, below: 1.0 });
    let before: String = any.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let nodes = &driver.harness().seen().nodes;
    let shown = nodes.iter().filter_map(qymcad_harness::words_of).find(|seen| seen.contains(before.trim()));
    match (shown, wanted) {
        (Some(shown), Some(foot)) => shown.ends_with(&words(driver, foot)),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

#[test]
fn a_contour_is_cut_by_a_round_tip_and_the_foot_it_leaves_under_a_wall_cut_through_is_told() {
    let mut driver = block_in_hand("machining-cutters-contour", code!("contour"));
    let through = OVER + BLOCK.height;
    for cutter in [BULL, BALL] {
        let Rounded { name, corner } = cutter;
        cut_by(&mut driver, &cutter);
        put(&mut driver, code!("depth"), through - 4.0);
        assert!(foot_is(&driver, None), "{name}: a foot told of a cut that stays in the part");
        put(&mut driver, code!("depth"), through);
        assert!(foot_is(&driver, Some(Foot { high: corner, below: corner })), "{name}: cut to the underside");
        put(&mut driver, code!("overcut"), 0.5);
        assert!(foot_is(&driver, Some(Foot { high: corner - 0.5, below: corner })), "{name}: half a millimetre under");
        put(&mut driver, code!("overcut"), corner);
        assert!(foot_is(&driver, None), "{name}: a foot told where none is left");
        put(&mut driver, code!("overcut"), 0.0);
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    driver.quit();
    let made = section.operations().next().and_then(|entry| section.tool(entry.op.tool)).expect("the contour made");
    assert!(matches!(made.record.shape, CutterShape::BallEnd(_)), "not cut by the ball: {made:?}");
}

#[test]
fn a_pocket_is_cleared_by_a_bull_nose_stepping_over_its_flat_and_is_offered_no_ball() {
    let mut driver = block_in_hand("machining-cutters-pocket", code!("pocket"));
    let group = ModeKey::of(code!("tool"));
    assert!(driver.mode_named(&group, BALL.name).is_none(), "a ball offered for a floor");
    cut_by(&mut driver, &BULL);
    // a pocket has no overcut: cut through, it is the depth that takes the foot away
    let through = OVER + BLOCK.height;
    put(&mut driver, code!("depth"), through);
    let foot = Phrase::new(key!("cam-pocket-leaves-foot"));
    let foot = foot.with("high", Arg::length(BULL.corner)).with("depth", Arg::length(through + BULL.corner));
    let foot = driver.harness().say(&foot);
    let nodes = &driver.harness().seen().nodes;
    assert!(
        nodes.iter().filter_map(qymcad_harness::words_of).any(|seen| seen.ends_with(&foot)),
        "nothing told of the foot of a pocket cut through"
    );
    put(&mut driver, code!("depth"), OVER + 4.0);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    driver.quit();
    let made = section.operations().next().expect("the pocket made");
    let qymcad_cam::OperationKind::Pocket(record) = &made.op.kind else { panic!("a pocket") };
    // 0.4 of the flat of a 6 mm cutter with a corner of 1 mm
    assert!((record.stepover.mm - 0.4 * 4.0).abs() < 1e-9, "the stepover is {:?}", record.stepover);
}

/// THE LIST OF EVERY CUT OFFERS WHAT ITS RECORD TAKES: a ball for a wall, none for a floor, a bull nose for both.
#[test]
fn a_ball_is_offered_for_a_wall_and_not_for_a_floor() {
    let mut driver = block_in_hand("machining-cutters-offered", code!("contour"));
    let group = ModeKey::of(code!("tool"));
    let mut offered = Vec::new();
    for command in [code!("contour"), code!("slot"), code!("pocket"), code!("face")] {
        driver.put_down().expect("the tool put down");
        driver.run_named(qymcad::harness::MACHINING, command).expect("the tool in hand");
        driver.settle().expect("the program comes to rest");
        offered.push([&BALL, &BULL].map(|cutter| driver.mode_named(&group, cutter.name).is_some()));
    }
    driver.quit();
    assert_eq!(offered, [[true, true], [true, true], [false, true], [false, true]]);
}
