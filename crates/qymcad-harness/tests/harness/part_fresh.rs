//! WHAT A TOOL OF THE PART OPENS ON, driven through the window and read against the released program: the numbers its
//! box shows and the choices of its bar on a fresh take, its first pick made.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_math::work::{WorkKind, counted};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeKey, code};

use crate::start;

/// A field of the box and the number the released program opened it on.
struct Opens {
    field: Code,
    number: f64,
}

/// A mode group of the bar and the choice the released program opened it on.
struct Chosen {
    group: Code,
    choice: Code,
}

/// A tool, the pick it is given on the block, and what it opens on.
struct Fresh {
    tool: Code,
    pick: Aim,
    fields: Vec<Opens>,
    modes: Vec<Chosen>,
}

/// The top of the block 40 x 30 x 10 and its top front edge.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// EVERY TOOL OF THE PART OPENS ON THE RELEASED NUMBERS AND CHOICES: the fillet a radius of 2,
/// the chamfer a symmetric leg of 1.5, the shell a wall of 2 going inward, the hole 6 across and 15
/// deep, plain, on a face, at the centre of the face clicked (no shift), the draft 3 deg, the push of a face 5, the
/// thickening 2, the offset of a face 5, a split of the body or of its faces on the plane picked with no shift
/// (`start_draft_cmd`, `start_push_face_cmd`, `start_thicken_cmd`, `start_face_copy_cmd`, `start_split_cmd`,
/// `start_split_face_cmd`). Coverage of an equal behaviour: the specs here open so.
#[test]
fn every_tool_of_the_part_opens_on_the_released_numbers_and_choices() {
    let rows = [
        Fresh {
            tool: code!("fillet"),
            pick: Aim::Edge(TOP_FRONT),
            fields: vec![Opens { field: code!("radius"), number: 2.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("chamfer"),
            pick: Aim::Edge(TOP_FRONT),
            fields: vec![Opens { field: code!("leg"), number: 1.5 }],
            modes: vec![Chosen { group: code!("size"), choice: code!("symmetric") }],
        },
        Fresh {
            tool: code!("shell"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("thickness"), number: 2.0 }],
            modes: vec![Chosen { group: code!("side"), choice: code!("inward") }],
        },
        Fresh {
            tool: code!("hole"),
            pick: Aim::Face(TOP),
            fields: vec![
                Opens { field: code!("diameter"), number: 6.0 },
                Opens { field: code!("depth"), number: 15.0 },
                Opens { field: code!("shift-u"), number: 0.0 },
                Opens { field: code!("shift-v"), number: 0.0 },
            ],
            modes: vec![
                Chosen { group: code!("place"), choice: code!("by-face") },
                Chosen { group: code!("shape"), choice: code!("simple") },
            ],
        },
        Fresh {
            tool: code!("draft"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("angle"), number: 3.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("push-face"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("value"), number: 5.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("thicken"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("value"), number: 2.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("offset-surface"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("distance"), number: 5.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("split-body"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("offset"), number: 0.0 }],
            modes: Vec::new(),
        },
        Fresh {
            tool: code!("split-face"),
            pick: Aim::Face(TOP),
            fields: vec![Opens { field: code!("offset"), number: 0.0 }],
            modes: Vec::new(),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("fresh-{}", row.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&row.pick).expect("the pick");
        driver.settle().expect("settled");
        for Opens { field, number } in &row.fields {
            let shown = driver.field_number(&FieldKey::of(field.clone()));
            if shown.is_none_or(|shown| (shown - number).abs() > 1e-9) {
                faults.push(format!("{}: {field} shows {shown:?}, released {number}", row.tool));
            }
        }
        for Chosen { group, choice } in &row.modes {
            let group = ModeKey::of(group.clone());
            let now = driver.harness().held(|tool| tool.state.choice(&group).cloned()).flatten();
            if now != Some(ChoiceKey::of(choice.clone())) {
                faults.push(format!("{}: {group:?} stands on {now:?}, released {choice}", row.tool));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE OUTLINE OF A PREVIEWED BODY IS LAID ONCE, not again for each frame it stands: the shell of the block previewed,
/// the pointer moved across the view beside it.
#[test]
fn the_outline_of_a_previewed_body_is_laid_once_and_kept_while_the_pointer_moves() {
    let mut driver = start("preview-outline-kept");
    Fixture::Block.build(&mut driver).expect("the block");
    let shell = driver.tool("part", code!("shell")).expect("the shell");
    driver.take(&shell).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top");
    driver.settle().expect("settled");
    let runs = driver
        .harness()
        .held(|tool| qymcad_viewport::body_previewed(tool).map_or(0, |body| body.outline.len()))
        .unwrap_or(0);
    assert!(runs > 0, "GUARD: the shell is previewed with an outline");
    let beside = driver.aim(&Aim::Face(TOP)).expect("on screen") + egui::vec2(0.0, -4.0);
    driver.move_to(beside);
    let drawn = counted(|| driver.move_to(beside + egui::vec2(3.0, 0.0))).work.of(WorkKind::CurveDrawn);
    driver.quit();
    assert_eq!(drawn, 0, "a frame of the pointer moved laid {drawn} of the {runs} runs of the outline again");
}
