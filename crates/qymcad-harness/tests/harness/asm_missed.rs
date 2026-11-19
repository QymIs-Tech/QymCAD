//! A CLICK OF A TOOL OF THE ASSEMBLY ON NOTHING IS REFUSED IN THE RELEASED WORDS OF ITS MISS: the tangent and the width
//! "Missed - click a face of the part (or press Esc)", the group and the joint by origins "Missed the part: click on
//! its body", the grounding "Missed - click a part to ground it (Esc leaves)", as the released view said them.

use qymcad_harness::Fixture;
use qymcad_phrase::{Key, Phrase, Tone, key};
use qymcad_tool::{Aim, Code, Lit, SwitchIs, SwitchKey, code};

use crate::start;

/// A tool of the assembly taken on its fixture, the switches set first, and the words of its miss.
struct MissWords {
    fixture: Fixture,
    tool: Code,
    switches: Vec<SwitchIs>,
    said: Key,
}

/// EVERY TOOL OF THE ASSEMBLY THAT TAKES A PICK SAYS ITS RELEASED WORDS AT A CLICK ON NOTHING. Red before: the tangent,
/// the width, the group, the grounding and the joint by origins all said the frame's words of a pick not taken.
#[test]
fn a_click_of_a_tool_of_the_assembly_on_nothing_says_its_released_words() {
    let origins = SwitchIs { key: SwitchKey::of(code!("by-origin")), is: Lit::On };
    let rows = [
        MissWords {
            fixture: Fixture::BlockAndShaftInAssembly,
            tool: code!("tangent"),
            switches: Vec::new(),
            said: key!("vp-miss-face"),
        },
        MissWords {
            fixture: Fixture::TwoWallsAndATab,
            tool: code!("width"),
            switches: Vec::new(),
            said: key!("vp-miss-face"),
        },
        MissWords {
            fixture: Fixture::TwoBlocksInAssembly,
            tool: code!("group"),
            switches: Vec::new(),
            said: key!("j-body-miss"),
        },
        MissWords {
            fixture: Fixture::TwoBlocksInAssembly,
            tool: code!("ground"),
            switches: Vec::new(),
            said: key!("vp-miss-part-ground"),
        },
        MissWords {
            fixture: Fixture::TwoBlocksInAssembly,
            tool: code!("joint"),
            switches: vec![origins],
            said: key!("j-body-miss"),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("asm-missed-{}", row.tool));
        row.fixture.build(&mut driver).expect("the fixture");
        driver.clear_selection().expect("nothing selected");
        let tool = driver.tool("assembly", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for switch in &row.switches {
            driver.set_switch(switch).expect("a switch set");
        }
        driver.settle().expect("settled");
        let said = driver.harness().told_count();
        driver.click_aim(&Aim::Space(qymcad_tool::kit::NOWHERE)).expect("a click on nothing");
        driver.settle().expect("settled");
        let refused: Vec<String> = driver
            .harness()
            .told_since(said)
            .into_iter()
            .filter(|told| told.tone == Tone::Refusal)
            .map(|told| told.words)
            .collect();
        let wanted = driver.harness().say(&Phrase::new(row.said));
        driver.quit();
        if refused != [wanted.clone()] {
            faults.push(format!("{}: wanted {wanted:?}, said {refused:?}", row.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A word the plate of the tool in hand says, with its tone.
#[derive(Debug)]
struct PlateWord {
    words: String,
    tone: Tone,
}

/// A CLICK IN THE VIEW WITH THE RELATION IN HAND SAYS THE JOINTS ARE PICKED IN THE LIST, as the released relation told
/// it (`j-relation-pick-in-list`): the relation taken on two hinges and the top of the first block clicked - the plate
/// says those words, in the tone of information. Red before: the click was refused as a pick the
/// tool does not take.
#[test]
fn a_click_in_the_view_with_the_relation_in_hand_says_to_pick_in_the_list() {
    let mut driver = start("asm-relation-view-click");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(crate::assembly::FIRST_TOP)).expect("the first block");
    driver.settle().expect("settled");
    let words = driver.say(key!("j-relation-pick-in-list"));
    // information is said on the plate of the tool, as the answer to the click
    let said = driver
        .harness()
        .held(|held| {
            held.told
                .iter()
                .map(|told| PlateWord { words: driver.harness().say(&told.phrase), tone: told.tone })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    driver.quit();
    let told = said.iter().any(|told| told.words == words && told.tone == Tone::Info);
    assert!(told, "the plate {said:?}, wanted {words:?} as information");
}
