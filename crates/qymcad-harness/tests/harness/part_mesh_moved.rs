//! A MESH NOT RECOGNISED IS MOVED BY ITS GIZMO, by the path of the person: the mesh brought in, "Move" taken on it, 30
//! typed along X and Enter - the mesh stands 30 along X, a mesh of the same volume and faces, in one step of undo; with
//! "Create a copy" ticked the mesh stays and a copy of it stands beside.
//!
//! Reported behaviour: a mesh that was not recognised could not be moved.

use qymcad_doc::{AnyId, BodySlot, FeatureCode};
use qymcad_harness::{Driver, NewDoc};
use qymcad_math::Point3;
use qymcad_rebuild::{BodyKey, Sheetness};
use qymcad_tool::{FieldKey, Lit, SwitchIs, SwitchKey, code};

use crate::mesh_files::cube_stl;
use crate::part_import::brought_in;
use crate::part_mesh_split::{seen_on, side};
use crate::start;

/// How far the middle of a body may stand from the one worked out, mm.
const WITHIN: f64 = 1e-6;

/// The side of the cube, mm.
const SIDE: f64 = 20.0;

/// How far it is moved along X, mm.
const SHIFT: f64 = 30.0;

/// The middle of the body `key`, as the document holds it.
fn middle(driver: &Driver, key: BodyKey) -> Point3 {
    let middle = driver.harness().read(|read| read.derived().body(key)?.built.mesh().bounds().centre());
    middle.flatten().expect("the body stands")
}

/// The cube brought in and moved, a copy of it with `copy` on; what is wrong.
fn moved(copy: Lit) -> Vec<String> {
    let mut driver = start(&format!("mesh-moved-{copy:?}"));
    brought_in(&mut driver, NewDoc::Part, "cube.stl", cube_stl(SIDE).as_bytes());
    let AnyId::Node(mesh) = driver.last_node(Some(FeatureCode::MeshPiece)).expect("the mesh brought in") else {
        panic!("no node of the mesh")
    };
    let source = BodyKey { node: mesh, slot: BodySlot::OWN };
    let was = middle(&driver, source);
    let steps = crate::undo_steps(&driver);
    let on_mesh = seen_on(&driver, source);
    let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
    driver.take(&tool).expect("taken");
    driver.click_aim(&on_mesh).expect("the mesh clicked");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("move-copy")), is: copy }).expect("the copy set");
    driver.type_field(&FieldKey::of(code!("move-x")), &format!("{SHIFT}")).expect("the shift typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("the mesh moved");
    let mut faults = Vec::new();
    let steps = crate::undo_steps(&driver) - steps;
    let standing = crate::bodies_standing(&driver);
    let want = if copy == Lit::On { 2 } else { 1 };
    if steps != 1 || standing != want {
        faults.push(format!("{copy:?}: {steps} steps of undo, {standing} bodies stand, not {want}"));
    }
    let made = driver.last_node(Some(FeatureCode::Move));
    if let Ok(AnyId::Node(node)) = made
        && let Some(body) = side(&driver, BodyKey { node, slot: BodySlot::OWN })
    {
        let now = middle(&driver, BodyKey { node, slot: BodySlot::OWN });
        let near = (now.x - was.x - SHIFT).abs() < WITHIN && (now.y - was.y).abs() < WITHIN;
        let volume = SIDE.powi(3);
        let same = body.sheet == Sheetness::Mesh && body.faces == 6 && (body.volume - volume).abs() < WITHIN * volume;
        if !near || !same {
            faults.push(format!("{copy:?}: {body:?} about {now:?}, the mesh stood about {was:?}"));
        }
    } else {
        faults.push(format!("{copy:?}: no body moved: {made:?}"));
    }
    driver.quit();
    faults
}

#[test]
fn a_mesh_not_recognised_is_moved_and_copied_by_its_gizmo() {
    let faults: Vec<String> = [Lit::Off, Lit::On].into_iter().flat_map(moved).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}
