//! A BLEND KEEPS ITS LAST SIZES: the fillet applied at R2.5 on the top front edge of the block opens again at 2.5, and
//! the chamfer applied at two distances 1.5 and 2 opens again at two distances with 1.5 and 2 - a person rounding edge
//! after edge at one size types it once.

use qymcad_harness::{Driver, Fixture, Typed};
use qymcad_math::Point3;
use qymcad_tool::{ChoiceKey, Code, ModeIs, ModeKey, code};

use crate::part_dress::choose;
use crate::start;

/// The top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// A row: the tool, the form chosen before, the sizes typed and applied.
struct Row {
    tool: Code,
    form: Option<ModeIs>,
    sizes: Vec<Typed>,
}

/// The texts the fields of `sizes` hold in the tool in hand.
fn held(driver: &Driver, sizes: &[Typed]) -> Vec<Option<String>> {
    sizes.iter().map(|size| driver.field_text(size.field.as_str())).collect()
}

#[test]
fn a_fillet_and_a_chamfer_open_again_at_the_sizes_they_were_last_applied_at() {
    let rows = [
        Row { tool: code!("fillet"), form: None, sizes: vec![Typed::number(code!("radius"), 2.5)] },
        Row {
            tool: code!("chamfer"),
            form: Some(ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(code!("two-distances")) }),
            sizes: vec![Typed::number(code!("leg"), 1.5), Typed::number(code!("leg2"), 2.0)],
        },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let mut driver = start(&format!("kept-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        if let Some(form) = &row.form {
            choose(&mut driver, form);
        }
        driver.click_aim(&qymcad_tool::Aim::Edge(TOP_FRONT)).expect("the edge");
        for size in &row.sizes {
            driver.type_field(&size.field, &size.text).expect("a size typed");
        }
        let typed = held(&driver, &row.sizes);
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        driver.take(&tool).expect("taken again");
        let again = held(&driver, &row.sizes);
        if again != typed {
            faults.push(format!("{}: typed {typed:?}, opened again at {again:?}", row.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
