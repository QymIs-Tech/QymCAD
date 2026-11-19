//! An operation deleted from the tree, as a person deletes it: its row picked, Delete, the question answered yes. What
//! it was laid on stays on screen whole, the deletion is one step of the history, and one Ctrl+Z brings the operation
//! back - over the operations that change a body they do not make.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_harness::{Driver, Fixture, ToolUse, Typed};
use qymcad_math::Point3;
use qymcad_tool::{Aim, code};

use crate::{start, undo_steps};

/// An operation laid on the block and then deleted.
struct Laid {
    tool: &'static str,
    picks: Vec<Aim>,
    values: Vec<Typed>,
}

/// The bodies shown: those no node consumes, with something to draw.
fn shown(driver: &Driver) -> usize {
    driver
        .harness()
        .read(|read| {
            read.derived()
                .bodies()
                .values()
                .filter(|body| body.consumed_by.is_none() && !body.built.mesh().triangles().is_empty())
                .count()
        })
        .expect("the program runs")
}

fn nodes(driver: &Driver) -> usize {
    driver.harness().read(|read| read.doc().timeline().in_order().count()).expect("the program runs")
}

#[test]
fn an_operation_deleted_from_the_tree_leaves_what_it_was_laid_on_shown() {
    let top = Point3 { x: 20.0, y: 15.0, z: 10.0 };
    let cases = [
        Laid { tool: "push-face", picks: vec![Aim::Face(top)], values: vec![Typed::number(code!("value"), 5.0)] },
        Laid { tool: "hole", picks: vec![Aim::Face(top)], values: vec![Typed::number(code!("diameter"), 6.0)] },
    ];
    let mut faults: Vec<String> = Vec::new();
    for case in cases {
        let mut driver = start(&format!("tree-delete-{}", case.tool));
        Fixture::Block.build(&mut driver).expect("the block is built");
        let tool = driver.tool("part", qymcad_value::Code::new(case.tool).expect("a code")).expect("the tool");
        if let Err(error) = driver.use_tool(&ToolUse::of(tool, case.picks, case.values)) {
            faults.push(format!("{}: not laid: {error}", case.tool));
            driver.quit();
            continue;
        }
        let laid_nodes = nodes(&driver);
        let laid_shown = shown(&driver);
        let node = driver.last_node(None).expect("the node laid");
        let AnyId::Node(_) = node else { panic!("a node") };
        let is_block = driver
            .harness()
            .read(|read| {
                read.doc().timeline().in_order().last().is_some_and(|last| last.kind.code() == FeatureCode::Prism)
            })
            .expect("the program runs");
        if is_block {
            faults.push(format!("{}: laid no node of its own", case.tool));
            driver.quit();
            continue;
        }
        driver.select_row(node).expect("the row of the operation is pressed");
        let before = undo_steps(&driver);
        driver.key(egui::Key::Delete).expect("Delete");
        driver.enter().expect("the question answered yes");
        if nodes(&driver) + 1 != laid_nodes {
            faults.push(format!("{}: {} nodes after the delete, not {}", case.tool, nodes(&driver), laid_nodes - 1));
        }
        if shown(&driver) != laid_shown || laid_shown != 1 {
            faults.push(format!(
                "{}: {} bodies shown after the delete, {laid_shown} before",
                case.tool,
                shown(&driver)
            ));
        }
        if undo_steps(&driver) != before + 1 {
            faults.push(format!("{}: the delete made {} steps", case.tool, undo_steps(&driver) - before));
        }
        driver.undo().expect("Ctrl+Z");
        if nodes(&driver) != laid_nodes || shown(&driver) != laid_shown {
            faults.push(format!("{}: one Ctrl+Z did not bring the operation back", case.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "operations deleted from the tree: {faults:#?}");
}
