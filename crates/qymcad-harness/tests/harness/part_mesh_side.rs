//! ONE SIDE OF A PLANE OF A MESH IS RECOGNISED IN ONE GO, by the path of the person: the mesh brought in, Recognise
//! taken, the mesh clicked, "By a plane" chosen from the list, the plane XY picked, 10 typed, the side chosen and Enter
//! - its walls counted on the bar before Enter, an exact body on that side, a mesh on the other, in one step of undo.

use qymcad_doc::{AnyId, BodySlot, FeatureCode};
use qymcad_harness::NewDoc;
use qymcad_phrase::{Arg, MessageKey, Phrase, key};
use qymcad_rebuild::{BodyKey, Sheetness};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::mesh_files::cube_stl;
use crate::part_import::{brought_in, counted_on_bar};
use crate::part_mesh_split::{seen_on, side};
use crate::start;

/// The side of the cube, mm.
const SIDE: f64 = 20.0;

/// Where it is cut above XY, mm.
const CUT: f64 = 5.0;

/// A side of the plane chosen in the list.
struct Chosen {
    choice: &'static str,
    slot: BodySlot,
    other: BodySlot,
    height: f64,
}

/// The cube with the side of `chosen` recognised; what is wrong.
fn recognised(chosen: &Chosen) -> Vec<String> {
    let mut driver = start(&format!("mesh-side-{}", chosen.choice));
    brought_in(&mut driver, NewDoc::Part, "cube.stl", cube_stl(SIDE).as_bytes());
    let AnyId::Node(mesh) = driver.last_node(Some(FeatureCode::MeshPiece)).expect("the mesh brought in") else {
        panic!("no node of the mesh")
    };
    let on_mesh = seen_on(&driver, BodyKey { node: mesh, slot: BodySlot::OWN });
    let steps = crate::undo_steps(&driver);
    let tool = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&tool).expect("taken");
    driver.click_aim(&on_mesh).expect("the mesh clicked");
    let by_plane = ModeIs { group: ModeKey::of(code!("part")), choice: ChoiceKey::of(code!("by-plane")) };
    driver.set_mode(&by_plane).expect("by a plane");
    driver.click_aim(&Aim::Row(MessageKey::Builtin(key!("plane-xy")))).expect("the plane picked");
    let side_of = ChoiceKey::new(chosen.choice).expect("a choice");
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("side")), choice: side_of }).expect("the side");
    driver.type_field(&FieldKey::of(code!("offset")), &format!("{CUT}")).expect("the offset typed");
    driver.settle().expect("the cut tried");
    let counted = counted_on_bar(&mut driver);
    let _picture = driver.save_picture(&format!("mesh-side-{}", chosen.choice));
    driver.enter().expect("Enter");
    driver.settle().expect("recognised");
    let steps = crate::undo_steps(&driver) - steps;
    let split = driver.last_node(Some(FeatureCode::SplitBody));
    let made = driver.last_node(Some(FeatureCode::MeshRecognised));
    let mut faults = Vec::new();
    // the side is a box of six walls, the cut among them
    let six = Phrase::new(key!("recognise-planes")).with("n", Arg::count(6));
    if counted != [six] {
        faults.push(format!("{}: before Enter the bar says {counted:?}", chosen.choice));
    }
    if let (Ok(AnyId::Node(split)), Ok(AnyId::Node(made))) = (split, made) {
        let exact = side(&driver, BodyKey { node: made, slot: BodySlot::OWN });
        let rest = side(&driver, BodyKey { node: split, slot: chosen.other });
        let near = |volume: f64, height: f64| (volume - SIDE * SIDE * height).abs() < 1e-3;
        let right = exact
            .as_ref()
            .is_some_and(|body| body.sheet == Sheetness::Solid && body.faces == 6 && near(body.volume, chosen.height))
            && rest
                .as_ref()
                .is_some_and(|body| body.sheet == Sheetness::Mesh && near(body.volume, SIDE - chosen.height));
        if !right {
            faults.push(format!("{}: recognised {exact:?}, the rest {rest:?}", chosen.choice));
        }
        // the side recognised is the one chosen: its body is taken by the recognition
        let taken = driver.harness().read(|read| {
            read.derived().body(BodyKey { node: split, slot: chosen.slot }).and_then(|body| body.consumed_by)
        });
        if taken.flatten() != Some(made) {
            faults.push(format!("{}: the side chosen is taken by {taken:?}", chosen.choice));
        }
    } else {
        faults.push(format!("{}: no split or no recognition made", chosen.choice));
    }
    if steps != 1 {
        faults.push(format!("{}: {steps} steps of undo", chosen.choice));
    }
    driver.quit();
    faults
}

#[test]
fn a_side_of_a_plane_of_a_mesh_is_recognised_in_one_step() {
    let above = BodySlot { index: 1 };
    let sides = [
        Chosen { choice: "below", slot: BodySlot::OWN, other: above, height: CUT },
        Chosen { choice: "above", slot: above, other: BodySlot::OWN, height: SIDE - CUT },
    ];
    let faults: Vec<String> = sides.iter().flat_map(recognised).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}
