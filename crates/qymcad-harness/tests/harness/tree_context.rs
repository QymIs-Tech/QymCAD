//! THE FIELD OF THE TREE THAT BRINGS A COMPONENT INTO THE CONTEXT, through the window: a part of one sub-assembly worked
//! in with "In context" on, a share of the name of a part of another sub-assembly typed in other capitals lists it
//! under the field, and its row pressed brings it into the context of the part worked in.

use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_harness::{Driver, NewDoc};
use qymcad_phrase::key;
use qymcad_value::Code;

use crate::start;

/// The workbench the commands of the assembly are run on.
const ASSEMBLY: &str = "assembly";

/// The command `code` of the assembly run by its name.
fn run(driver: &mut Driver, code: &str) {
    driver.run_named(ASSEMBLY, Code::new(code).expect("a code")).expect("the command runs");
    driver.settle().expect("the program comes to rest");
}

/// The component worked in now.
fn worked_in(driver: &Driver) -> Id<ComponentRec> {
    driver.harness().read(|read| qymcad_ops::component_worked_in(read.doc(), read.context())).expect("runs")
}

#[test]
fn a_part_of_another_subassembly_found_by_a_share_of_its_name_is_brought_into_the_context() {
    let mut driver = start("tree-context-field");
    driver.new_document(NewDoc::Assembly).expect("a new assembly");
    let root = worked_in(&driver);
    run(&mut driver, "new-subassembly");
    run(&mut driver, "new-part");
    let worked = worked_in(&driver);
    driver.open_row(AnyId::Component(root)).expect("back at the root");
    driver.settle().expect("the program comes to rest");
    run(&mut driver, "new-subassembly");
    run(&mut driver, "new-part");
    let other = worked_in(&driver);
    assert_ne!(worked, other, "GUARD: two parts");
    let name = driver.row_words(AnyId::Component(other)).expect("its name");
    let first = driver.harness().read(|read| read.doc().component(worked).and_then(|part| part.parent)).flatten();
    // the first part is reached as a person reaches it: the root, its sub-assembly, the part
    for step in [root, first.expect("its sub-assembly"), worked] {
        driver.open_row(AnyId::Component(step)).expect("a row stepped into");
        driver.settle().expect("the program comes to rest");
    }
    assert_eq!(worked_in(&driver), worked, "GUARD: the first part worked in");
    let context = driver.say(key!("wb-in-context"));
    driver.press_words(&context).expect("In context pressed");
    driver.settle().expect("the program comes to rest");
    let hint = driver.say(key!("tree-context-find"));
    let field = driver.widgets(&hint).into_iter().find_map(|node| node.bounds).expect("the field of the context");
    driver.click(field.center()).expect("the field takes the keyboard");
    let share: String = name.chars().take(3).collect::<String>().to_uppercase();
    driver.type_text(&share).expect("a share of the name typed");
    driver.settle().expect("the program comes to rest");
    let holder = driver.harness().read(|read| read.doc().component(other).and_then(|part| part.parent)).flatten();
    let holder = driver.row_words(AnyId::Component(holder.expect("its sub-assembly"))).expect("its name");
    let offer = qymcad_phrase::Phrase::new(key!("tree-context-offer"))
        .with("name", qymcad_phrase::Arg::Text(name))
        .with("assembly", qymcad_phrase::Arg::Text(holder));
    let row = driver
        .widgets(&driver.harness().say(&offer))
        .into_iter()
        .find_map(|node| node.bounds)
        .expect("the part of the other sub-assembly is listed under the field with its sub-assembly");
    driver.click(row.center()).expect("its row pressed");
    driver.settle().expect("the program comes to rest");
    let added = driver
        .harness()
        .read(|read| read.doc().component(worked).is_some_and(|part| part.context_hidden.adds(other)))
        .expect("runs");
    driver.quit();
    assert!(added, "the part pressed is brought into the context of the part worked in");
}
