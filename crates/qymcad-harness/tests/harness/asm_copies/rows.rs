//! The rows of a pattern of components along a line picked: the mirror of a sub-assembly runs such a row along the
//! image of its line.

use qymcad_tool::{ModeIs, ModeKey};

use super::subassemblies::{assemblies_at_root, block_in_subassembly, boxes_of, in_order, rounded};
use super::{Aim, Driver, Point3, TOP, ToolUse, Typed, code, start};

/// THE MIRROR OF A SUB-ASSEMBLY RUNS ITS PATTERN ALONG THE IMAGE OF AN EDGE: the block in a part of a sub-assembly,
/// inside it a linear pattern of two 45 apart whose row runs along the top edge of the block at x = 40 (along Y, axis
/// "Edge"), the sub-assembly mirrored through the front of the block (y = 0): the image's pattern runs along an edge
/// of the image of the block, and the image blocks stand where the source's stand reflected across y = 0. Reported
/// behaviour: a linear pattern of components ran along X, Y or Z alone.
#[test]
fn the_mirror_of_a_subassembly_runs_its_pattern_along_the_image_of_an_edge() {
    let mut driver = start("asm-mirror-subassembly-edge-row");
    let sub = block_in_subassembly(&mut driver);
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
    driver.settle().expect("settled");
    let along_edge = ModeIs {
        group: ModeKey::of(code!("first-axis")),
        choice: qymcad_tool::ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE),
    };
    let values = [Typed::number(code!("count"), 2.0), Typed::number(code!("pitch"), 45.0)];
    let part = Aim::Face(TOP);
    let edge = Aim::Edge(Point3 { x: 40.0, y: 15.0, z: 10.0 });
    // the part first, then "Edge" on the bar, then the edge: the axis of a direction is offered once the part is taken
    let command = crate::command_coded(&driver, &crate::Named { bench: "assembly", code: "pattern-linear" });
    driver.run_command(&command).expect("the linear pattern of components");
    driver.settle().expect("settled");
    driver.click_aim(&part).expect("the part");
    driver.settle().expect("settled");
    driver.set_mode(&along_edge).expect("Edge");
    driver.click_aim(&edge).expect("the edge");
    driver.settle().expect("settled");
    for typed in &values {
        driver.type_field(&typed.field, &typed.text).expect("typed");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let along_lines = |driver: &Driver| {
        driver
            .harness()
            .read(|read| {
                read.doc()
                    .comp_patterns()
                    .iter()
                    .filter(|p| match &p.layout {
                        qymcad_doc::CompPatternLayout::Linear(rows) => {
                            matches!(rows.first.along, Some(qymcad_doc::CompPatternAxis::Body(_)))
                        }
                        qymcad_doc::CompPatternLayout::Circular { .. } => false,
                    })
                    .count()
            })
            .unwrap_or_default()
    };
    assert_eq!(along_lines(&driver), 1, "GUARD: the pattern runs along the edge");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(mirror, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let source: Vec<_> = groups.first().cloned().unwrap_or_default();
    let image: Vec<_> = groups.get(1).cloned().unwrap_or_default();
    let along = along_lines(&driver);
    let source_boxes = boxes_of(&mut driver, &source);
    let image_boxes = boxes_of(&mut driver, &image);
    driver.quit();
    let across = |s: &qymcad_math::Span3| {
        rounded(qymcad_math::Span3 { min: Point3 { y: -s.max.y, ..s.min }, max: Point3 { y: -s.min.y, ..s.max } })
    };
    let reflected = in_order(source_boxes.iter().map(across).collect());
    assert_eq!(source_boxes.len(), 2, "GUARD: the block and its copy, {source_boxes:?}");
    assert_eq!(along, 2, "the patterns along an edge, the source's and the image's");
    assert_eq!(image_boxes, reflected, "the image blocks against the source's {source_boxes:?} reflected");
}
