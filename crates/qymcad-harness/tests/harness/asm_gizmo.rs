//! THE GIZMO OF A PART IN AN ASSEMBLY, by hand: where its numbers stand.

use qymcad_harness::Fixture;
use qymcad_tool::Aim;

use crate::assembly::SECOND_TOP;
use crate::start;

/// THE NUMBERS OF THE GIZMO STAND IN ONE BOX: the second block clicked in the assembly, the six numbers of its gizmo
/// (three shifts, three turns) are captioned one under another in one column, not each at its arrow or ring.
/// Reported behaviour: moving a part opened six boxes scattered over the view; one box with the numbers of the
/// freedoms there are was wanted.
#[test]
fn the_numbers_of_the_gizmo_stand_in_one_box() {
    let mut driver = start("asm-gizmo-one-box");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second block clicked");
    driver.settle().expect("the program settles");
    let captions: Vec<String> = driver
        .harness()
        .held(|tool| tool.shown_fields().iter().map(|spec| tool.derived.field_words(spec)).collect::<Vec<_>>())
        .unwrap_or_default()
        .iter()
        .map(|phrase| driver.harness().say(phrase))
        .collect();
    let seen = driver.harness().seen();
    let lefts: Vec<f32> = captions
        .iter()
        .filter_map(|words| {
            seen.nodes
                .iter()
                .filter(|node| qymcad_harness::words_of(node) == Some(words.as_str()))
                .find_map(|n| n.bounds)
        })
        .map(|rect| rect.left())
        .collect();
    driver.quit();
    assert_eq!(captions.len(), 6, "a free block offers its six numbers: {captions:?}");
    assert_eq!(lefts.len(), 6, "every number is captioned on screen: {captions:?}");
    let spread = lefts.iter().copied().fold(f32::MIN, f32::max) - lefts.iter().copied().fold(f32::MAX, f32::min);
    assert!(spread <= 2.0, "the captions stand in one column of one box: lefts {lefts:?}");
}
