//! THE HOLD OF A JOINT REOPENED, CHANGED AT THE FOOT OF ITS BOX, SAID ON THE PLATE, read against the released presses,
//! which wrote the hold at once and said what it came to (`set_joint_as_built`, `clear_joint_as_built`): here the hold
//! is written at Enter in the one step of the editing, and what it will come to is said while the bar holds it.

use qymcad_doc::AnyId;
use qymcad_harness::Fixture;
use qymcad_phrase::{Key, Phrase, key};
use qymcad_tool::{Code, code};

use crate::asm_rules::{joint, row_in_panel};
use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::start;

/// A joint made with or without its hold as it stands, the presses of its foot drawn once reopened, the one pressed,
/// and the words of the hold wanted on the plate (`None`: none).
struct HoldChanged {
    made_with: Vec<Code>,
    foot: Vec<Key>,
    press: Option<Key>,
    said: Option<Key>,
}

/// THE HOLD OF A JOINT REOPENED, SET OR LET GO AT THE FOOT OF ITS BOX, IS SAID ON THE PLATE in the released words, and
/// the foot offers the released presses (`popup.rs`): a rigid joint made holding the blocks as they stand offers
/// "Recapture" and "Line the mate connectors up", and the second pressed says "The mate lines the connectors up
/// again."; one made lining them up offers "Hold as it stands", which says "The current arrangement is declared: the
/// mate holds it."; one holding them, taken again - the same words; one holding them, left as it is - nothing of the
/// hold. Reported behaviour: the hold was a switch of the bar and the foot had only "take again".
#[test]
fn the_hold_of_a_joint_reopened_changed_on_its_bar_is_said() {
    let held = || vec![code!("as-built")];
    let holding = || vec![key!("j-as-built-again"), key!("j-as-built-off")];
    let rows = [
        HoldChanged {
            made_with: held(),
            foot: holding(),
            press: Some(key!("j-as-built-off")),
            said: Some(key!("j-as-built-cleared")),
        },
        HoldChanged {
            made_with: Vec::new(),
            foot: vec![key!("j-as-built")],
            press: Some(key!("j-as-built")),
            said: Some(key!("j-as-built-ok")),
        },
        HoldChanged {
            made_with: held(),
            foot: holding(),
            press: Some(key!("j-as-built-again")),
            said: Some(key!("j-as-built-ok")),
        },
        HoldChanged { made_with: held(), foot: holding(), press: None, said: None },
    ];
    let mut faults = Vec::new();
    for (number, row) in rows.into_iter().enumerate() {
        let mut driver = start(&format!("asm-hold-{number}"));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &row.made_with);
        let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
        let made = made.expect("a joint made");
        let at = row_in_panel(&driver, AnyId::Joint(made)).expect("the joint has its row");
        driver.double_click(at).expect("the row reopens the joint");
        driver.settle().expect("settled");
        driver.calm_frames();
        let foot = foot(&driver);
        if foot != row.foot {
            faults.push(format!("row {number}: the foot offers {foot:?}, wanted {:?}", row.foot));
        }
        if let Some(press) = row.press
            && let Err(error) = driver.press(press)
        {
            faults.push(format!("row {number}: {press:?} not pressed: {error}"));
        }
        driver.settle().expect("settled");
        let plate: Vec<Phrase> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|n| n.phrase.clone()).collect())
            .unwrap_or_default();
        let plate: Vec<String> = plate.iter().map(|phrase| driver.harness().say(phrase)).collect();
        let of_hold: Vec<String> = [key!("j-as-built-ok"), key!("j-as-built-cleared")]
            .into_iter()
            .map(|key| driver.harness().say(&Phrase::new(key)))
            .filter(|words| plate.contains(words))
            .collect();
        let wanted: Vec<String> = row.said.into_iter().map(|key| driver.harness().say(&Phrase::new(key))).collect();
        driver.quit();
        if of_hold != wanted {
            faults.push(format!("row {number}: wanted {wanted:?} of the hold, the plate {plate:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The presses of the hold the foot of the joint reopened draws, in the released words.
fn foot(driver: &qymcad_harness::Driver) -> Vec<Key> {
    [key!("j-as-built"), key!("j-as-built-again"), key!("j-as-built-off")]
        .into_iter()
        .filter(|key| !driver.widgets(&driver.say(*key)).is_empty())
        .collect()
}

/// THE FOOT OF A JOINT REOPENED TURNS OVER AT A PRESS OF THE HOLD, as the released foot turned over once the press
/// wrote it: a rigid joint lining the tops of the blocks up reopened offers "Hold as it stands"; pressed, the foot
/// offers "Recapture" and "Line the mate connectors up"; the second pressed, "Hold as it stands" again, and the plate
/// says nothing of the hold - the joint stands as it was reopened.
#[test]
fn the_foot_of_a_joint_reopened_turns_over_at_a_press_of_the_hold() {
    let mut driver = start("asm-hold-foot");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let mut seen = vec![foot(&driver)];
    for press in [key!("j-as-built"), key!("j-as-built-off")] {
        driver.press(press).expect("a press of the foot");
        driver.settle().expect("settled");
        seen.push(foot(&driver));
    }
    let words = [key!("j-as-built-ok"), key!("j-as-built-cleared")].map(|key| driver.harness().say(&Phrase::new(key)));
    let plate: Vec<String> = driver
        .harness()
        .held(|tool| tool.derived.says.iter().map(|n| driver.harness().say(&n.phrase)).collect())
        .unwrap_or_default();
    driver.quit();
    let wanted = vec![
        vec![key!("j-as-built")],
        vec![key!("j-as-built-again"), key!("j-as-built-off")],
        vec![key!("j-as-built")],
    ];
    assert!(seen == wanted && !plate.iter().any(|said| words.contains(said)), "the foot {seen:?}, the plate {plate:?}");
}

/// THE PRESS OF THE HOLD SAYS WHAT IT DOES UNDER THE POINTER, as the released press said "Declare the current
/// arrangement to be the one the mate holds ..." (`popup.rs`: `j-as-built-hint`): a rigid joint lining the tops of the
/// blocks up reopened, the pointer rested on "Hold as it stands" at the foot of its box. Reported behaviour: the
/// press said nothing.
#[test]
fn the_press_of_the_hold_says_what_it_does_under_the_pointer() {
    let mut driver = start("asm-hold-hint");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let hold = driver.say(key!("j-as-built"));
    let press = driver.widget(&hold).and_then(|node| node.bounds).expect("the press at the foot");
    driver.rest_over(press.center());
    driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    let hint = driver.say(key!("j-as-built-hint"));
    let said = driver.widget(&hint).is_some();
    driver.quit();
    assert!(said, "the press does not say {hint:?}");
}
