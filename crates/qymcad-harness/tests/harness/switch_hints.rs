//! THE SWITCHES AND THE PRESSES OF A BAR SAY THE RELEASED WORDS UNDER THE POINTER: the flip and the swap of roles of a
//! joint reopened, the flip of a draft, the quarter turn of a joint's end, the flip of a section - each said under the
//! pointer what it does, as the released bars did (`jt-flip-axis-hint`, `jt-swap-roles-hint`, `cmd-flip-draft-hint`,
//! `j-roll-hint`, `sec-flip-hint`).

use qymcad_doc::AnyId;
use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::Key;
use qymcad_phrase::key;
use qymcad_tool::code;

use crate::asm_rules::{joint, row_in_panel};
use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::start;

/// A switch of a bar by its words, and the words it says under the pointer.
pub(crate) struct Hinted {
    pub(crate) switch: Key,
    pub(crate) hint: Key,
}

/// What is wrong with the words under the pointer over the switch of `hinted`: `None` when its hint is said.
pub(crate) fn unsaid(driver: &mut Driver, hinted: &Hinted) -> Option<String> {
    let words = driver.say(hinted.switch);
    let Some(at) = driver.widget(&words).and_then(|node| node.bounds) else {
        return Some(format!("no switch {words:?} on the bar"));
    };
    driver.rest_over(at.center());
    driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    let hint = driver.say(hinted.hint);
    let unsaid = driver.widget(&hint).is_none().then(|| format!("{words:?} does not say {hint:?}"));
    // the pointer taken away, so the tip does not stand over what is looked at next
    driver.move_to(egui::Pos2::ZERO);
    unsaid
}

/// THE FLIP AND THE SWAP OF ROLES OF A JOINT REOPENED SAY THE RELEASED WORDS UNDER THE POINTER: a rigid joint of the
/// two blocks reopened by its row. Red before: they said nothing.
#[test]
fn the_flip_and_the_swap_of_a_joint_reopened_say_their_words() {
    let mut driver = start("hints-joint");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let faults: Vec<String> = [
        unsaid(&mut driver, &Hinted { switch: key!("jt-swap-roles"), hint: key!("jt-swap-roles-hint") }),
        unsaid(&mut driver, &Hinted { switch: key!("jt-flip-axis"), hint: key!("jt-flip-axis-hint") }),
    ]
    .into_iter()
    .flatten()
    .collect();
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FLIP OF A DRAFT SAYS THE RELEASED WORDS UNDER THE POINTER: the draft taken on the block. Red before: it said
/// nothing.
#[test]
fn the_flip_of_a_draft_says_its_words() {
    let mut driver = start("hints-draft");
    Fixture::Block.build(&mut driver).expect("the block");
    let draft = driver.tool("part", code!("draft")).expect("the draft");
    driver.take(&draft).expect("taken");
    driver.settle().expect("settled");
    let fault = unsaid(&mut driver, &Hinted { switch: key!("cmd-flip"), hint: key!("cmd-flip-draft-hint") });
    driver.quit();
    assert!(fault.is_none(), "{fault:?}");
}

/// THE PRESSES OF A JOINT REOPENED SAY THE RELEASED WORDS UNDER THE POINTER: the quarter turn of each end, "Roll the
/// secondary axis about the main one ..." (`popup.rs`: `j-roll-hint`), on a rigid joint of the two blocks reopened by
/// its row. Red before: a press could say nothing.
#[test]
fn the_presses_of_a_joint_reopened_say_their_words() {
    let mut driver = start("hints-joint-presses");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let faults: Vec<String> = [unsaid(&mut driver, &Hinted { switch: key!("j-roll-90"), hint: key!("j-roll-hint") })]
        .into_iter()
        .flatten()
        .collect();
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FLIP OF A SECTION SAYS THE RELEASED WORDS UNDER THE POINTER, "Show the other half" (`bars.rs`: `sec-flip-hint`):
/// the section of the block taken, its top clicked. Red before: the press said nothing.
#[test]
fn the_flip_of_a_section_says_its_words() {
    let mut driver = start("hints-section");
    Fixture::Block.build(&mut driver).expect("the block");
    let section = driver.tool("part", code!("section")).expect("the section");
    driver.take(&section).expect("taken");
    let top = qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 };
    driver.click_aim(&qymcad_tool::Aim::Face(top)).expect("the top clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let fault = unsaid(&mut driver, &Hinted { switch: key!("sec-flip-btn"), hint: key!("sec-flip-hint") });
    driver.quit();
    assert!(fault.is_none(), "{fault:?}");
}

/// THE PLAY OF A FREEDOM SAYS THE RELEASED WORDS UNDER THE POINTER, "Run the degree of freedom over its range and back
/// ..." (`popup.rs`: `j-anim-hint`): a slider of the two blocks limited from -10 to 10, reopened by its row, the
/// pointer rested on the play of its travel at the foot of its box. Red before: the press said nothing.
#[test]
fn the_play_of_a_freedom_says_its_words() {
    let mut driver = crate::asm_hand::limited_slider("hints-play");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let fault = unsaid(&mut driver, &Hinted { switch: key!("j-anim-offset"), hint: key!("j-anim-hint") });
    driver.quit();
    assert!(fault.is_none(), "{fault:?}");
}

/// THE FACE OF A TEXT TAKEN FROM A FILE SAYS THE RELEASED WORDS UNDER THE POINTER, "Choose a TTF/OTF file"
/// (`fonts.rs`: `opt-pick-font`): the text tool taken in a sketch, the pointer rested on "From a file...". Red before:
/// the press said nothing.
#[test]
fn the_font_from_a_file_says_its_words() {
    let mut driver = start("hints-font");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let fault = unsaid(&mut driver, &Hinted { switch: key!("font-from-file"), hint: key!("opt-pick-font") });
    driver.quit();
    assert!(fault.is_none(), "{fault:?}");
}

/// A press of a bar by the glyph its button leads with and its words.
struct Glyphed {
    glyph: &'static str,
    word: Key,
}

/// THE FLIP AND THE SWAP OF ROLES OF A JOINT REOPENED ARE BUTTONS OF A GLYPH AND WORDS, as the released bar laid them
/// (`Opt::press` with `ph::ARROWS_DOWN_UP` and `ph::SWAP`), not tick boxes: a rigid joint of the two blocks reopened
/// by its row - each is a button whose words are its glyph and its words.
#[test]
fn the_flip_and_the_swap_of_a_joint_reopened_are_buttons_of_their_glyphs() {
    let mut driver = start("joint-swap-flip-buttons");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.id)).flatten();
    let at = row_in_panel(&driver, AnyId::Joint(made.expect("a joint made"))).expect("the joint has its row");
    driver.double_click(at).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let presses = [
        Glyphed { glyph: egui_phosphor::regular::SWAP, word: key!("jt-swap-roles") },
        Glyphed { glyph: egui_phosphor::regular::ARROWS_DOWN_UP, word: key!("jt-flip-axis") },
    ];
    let mut faults = Vec::new();
    for press in presses {
        let words = driver.say(press.word);
        let shown = driver.widget(&words);
        let drawn = format!("{} {words}", press.glyph);
        let button = shown.as_ref().is_some_and(|node| node.role == "Button" && node.label.as_deref() == Some(&drawn));
        if !button {
            faults.push(format!("{words:?} is shown as {shown:?}, a button {drawn:?} wanted"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// ESC CLOSES THE WINDOW OF THE FONTS, wherever the keyboard is, and only the window, as the released window closed on
/// any Esc (`fonts.rs`): the text tool taken in a sketch, its "From a file..." pressed, Esc pressed with the search of
/// the window not holding the keyboard - the window goes and the tool stays in hand. Red before: Esc outside the search
/// left the window standing.
#[test]
fn esc_closes_the_window_of_the_fonts_and_leaves_the_tool_in_hand() {
    let mut driver = start("fonts-esc");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    driver.press(key!("font-from-file")).expect("the bar asks for a font");
    driver.settle().expect("settled");
    let opened = driver.harness().dialog_open("fonts");
    driver.escape().expect("Esc");
    let closed = !driver.harness().dialog_open("fonts");
    let held = driver.tool_in_hand();
    driver.quit();
    assert!(opened, "GUARD: the bar's button opens the window of the fonts");
    assert!(closed, "Esc left the window of the fonts standing");
    assert_eq!(held, Some(tool), "Esc closing the window also put the tool down");
}
