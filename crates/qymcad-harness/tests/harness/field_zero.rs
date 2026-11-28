//! A NUMBER TYPED OVER A DEFAULT IS THE PERSON'S, whatever its text: "0" typed in the box of a field standing at its
//! default of zero is given as "0.0" is, through the field itself in real frames.

use qymcad_harness::{End, Fixture, ToolUse};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, FieldOrigin, code};

use crate::start;

/// The top of the block 40 x 30 x 10.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// "0" AND "0.0" TYPED OVER A DEFAULT ZERO ARE BOTH GIVEN: the section laid on the top of the block, its offset at its
/// default 0 - typed "0" in its box, as typed "0.0", the field holds a number the person typed. Reported behaviour:
/// "0" did nothing where "0.0" worked.
#[test]
fn zero_typed_over_a_default_zero_is_given_as_zero_point_zero_is() {
    let mut faults = Vec::new();
    for text in ["0", "0.0"] {
        let mut driver = start(&format!("field-zero-{}", text.len()));
        Fixture::Block.build(&mut driver).expect("the block");
        let section = driver.tool("part", code!("section")).expect("the section");
        let using = ToolUse { end: End::InHand, ..ToolUse::of(section, vec![Aim::Face(TOP)], Vec::new()) };
        driver.use_tool(&using).expect("the section on the top");
        let offset = FieldKey::of(code!("offset"));
        let origin = |driver: &qymcad_harness::Driver| {
            driver.harness().held(|tool| tool.state.entry(&offset).map(|entry| entry.origin)).flatten()
        };
        if origin(&driver) != Some(FieldOrigin::Default) {
            faults.push(format!("{text}: GUARD: the offset stands {:?}, not at its default", origin(&driver)));
        }
        let caption = driver.say(key!("sec-offset"));
        let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the field of the offset");
        driver.click(field.center()).expect("the field takes the keyboard");
        driver.replace_text(text).expect("the text typed");
        driver.settle().expect("settled");
        let given = origin(&driver);
        driver.quit();
        if given != Some(FieldOrigin::Typed) {
            faults.push(format!("{text} typed: the offset stands {given:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
