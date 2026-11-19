//! A NEW PART OR SUBASSEMBLY driven through the window and read against the released program: one step, entered as it
//! is made, and the component worked in put back by undo and redo with the tool of a workbench left put down.

use qymcad_doc::AnyId;
use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::Tone;
use qymcad_tool::code;

use crate::start;

/// What a command making a component came to: the components after it and the component worked in, then after one
/// undo the components, the component worked in (`None`: the root assembly) and the warnings said, then after one redo
/// the component worked in.
#[derive(Debug, PartialEq)]
struct NewComponent {
    made: Option<usize>,
    worked_in: Option<AnyId>,
    undone: Option<usize>,
    worked_in_after_undo: Option<AnyId>,
    warned_at_undo: Vec<String>,
    worked_in_after_redo: Option<AnyId>,
}

/// A NEW PART OR SUBASSEMBLY IS ONE STEP AND IS ENTERED, as the released "New part" and "New subassembly" (`press`:
/// one edit, then `EnterComponent`): the command pressed in the assembly of a block makes one component and steps into
/// it; one undo takes it away, the assembly worked in again without a word, and one redo puts it back worked in, as
/// the released step kept the context stood in with what it put again. Red before: undo trimmed the context with the
/// warning that the assembly being edited was gone, and redo left the root worked in.
#[test]
fn a_new_part_or_subassembly_is_one_step_and_is_entered() {
    let mut faults = Vec::new();
    for command in [code!("new-part"), code!("new-subassembly")] {
        let mut driver = start(&format!("asm-{command}"));
        Fixture::BlockInAssembly.build(&mut driver).expect("the block");
        let count = |driver: &Driver| driver.harness().read(|read| read.doc().components().store().iter().count());
        let worked_in =
            |driver: &Driver| driver.harness().read(|read| read.context().active()).flatten().map(AnyId::Component);
        let before = count(&driver);
        driver.run_named("assembly", command.clone()).expect("the command");
        driver.settle().expect("settled");
        let made = count(&driver);
        let entered = worked_in(&driver);
        let last = driver.last_component().ok();
        let said = driver.harness().told_count();
        driver.undo().expect("undo");
        driver.settle().expect("settled");
        let undone = count(&driver);
        let worked_in_after_undo = worked_in(&driver);
        let warned_at_undo = driver
            .harness()
            .told_since(said)
            .into_iter()
            .filter(|t| t.tone == Tone::Warning)
            .map(|t| t.words)
            .collect();
        driver.redo().expect("redo");
        driver.settle().expect("settled");
        let seen = NewComponent {
            made,
            worked_in: entered,
            undone,
            worked_in_after_undo,
            warned_at_undo,
            worked_in_after_redo: worked_in(&driver),
        };
        driver.quit();
        let wanted = NewComponent {
            made: before.map(|n| n + 1),
            worked_in: last,
            undone: before,
            worked_in_after_undo: None,
            warned_at_undo: Vec::new(),
            worked_in_after_redo: last,
        };
        if seen != wanted {
            faults.push(format!("{command}: {seen:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A TOOL OF THE ASSEMBLY HELD IS PUT DOWN WHEN REDO PUTS BACK A NEW PART WORKED IN: the new part entered as it is
/// made and taken away by undo, the grounding taken in the assembly, and Ctrl+Y - the part is worked in again and the
/// tool of the Assembly, whose workbench was left, is not in hand, as a step into the part puts it down. Red before: the
/// grounding stayed in hand over the part.
#[test]
fn a_tool_of_the_assembly_held_is_put_down_when_redo_puts_back_a_new_part_worked_in() {
    let mut driver = start("asm-redo-tool");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    driver.run_named("assembly", code!("new-part")).expect("a new part");
    driver.settle().expect("settled");
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    let ground = driver.tool("assembly", code!("ground")).expect("the grounding");
    driver.take(&ground).expect("taken in the assembly");
    let held = driver.tool_in_hand();
    driver.redo().expect("redo");
    driver.settle().expect("settled");
    let worked_in = driver.harness().read(|read| read.context().active()).flatten();
    let after = driver.tool_in_hand();
    driver.quit();
    assert_eq!(held, Some(ground), "the grounding in hand in the assembly");
    assert!(worked_in.is_some(), "redo left the assembly worked in");
    assert_eq!(after, None, "a tool of the Assembly stayed in hand over the part");
}
