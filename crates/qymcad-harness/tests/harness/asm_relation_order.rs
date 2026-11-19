//! THE JOINTS PICKED BEFORE THE RELATION: both are taken, each in the slot of its order.

use qymcad_harness::{Driver, Fixture};
use qymcad_tool::{Aim, code};

use crate::asm_picks::{FIRST_HINGE, SECOND_HINGE, values};
use crate::start;

/// TWO JOINTS PICKED BEFORE THE RELATION ARE BOTH TAKEN, in the order picked: the two hinges picked in the list, the
/// relation taken holds the first as its first and the second as its second.
#[test]
fn two_joints_picked_before_the_relation_are_both_taken_in_their_order() {
    let mut driver = start("asm-relation-two-before");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    let picks = [Aim::Named(FIRST_HINGE.to_owned()), Aim::Named(SECOND_HINGE.to_owned())];
    driver.select(&picks).expect("the two hinges picked in the list");
    driver.settle().expect("settled");
    driver.take(&tool).expect("taken with both hinges picked");
    driver.settle().expect("settled");
    let first = joint_of(&values(&driver, "first"));
    let second = joint_of(&values(&driver, "second"));
    let want_first = joint_named(&driver, FIRST_HINGE);
    let want_second = joint_named(&driver, SECOND_HINGE);
    driver.quit();
    assert!(want_first.is_some() && want_second.is_some(), "GUARD: the two hinges are named in the document");
    assert_eq!(first, want_first, "the first slot holds {first:?}, not the first hinge");
    assert_eq!(second, want_second, "the second slot holds {second:?}, not the second hinge");
}

/// The joint a slot holds, when it holds one joint.
fn joint_of(values: &[qymcad_tool::SlotValue]) -> Option<qymcad_doc::Id<qymcad_doc::JointRec>> {
    let [qymcad_tool::SlotValue::Item(picked)] = values else { return None };
    if let qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Joint(joint)) = picked.item { Some(joint) } else { None }
}

/// A joint of the document and the name it shows.
struct NamedJoint {
    id: qymcad_doc::Id<qymcad_doc::JointRec>,
    name: qymcad_phrase::DisplayName,
}

/// The joint the document shows under `name`.
fn joint_named(driver: &Driver, name: &str) -> Option<qymcad_doc::Id<qymcad_doc::JointRec>> {
    let joints = driver.harness().read(|read| {
        let doc = read.doc();
        doc.joints()
            .iter()
            .map(|joint| NamedJoint {
                id: joint.id,
                name: qymcad_doc::display_name(&doc, qymcad_doc::AnyId::Joint(joint.id)),
            })
            .collect::<Vec<_>>()
    })?;
    joints.into_iter().find_map(|joint| {
        let words = match joint.name {
            qymcad_phrase::DisplayName::Given(text) => text,
            qymcad_phrase::DisplayName::Made(phrase) => driver.harness().say(&phrase),
        };
        (words == name).then_some(joint.id)
    })
}
