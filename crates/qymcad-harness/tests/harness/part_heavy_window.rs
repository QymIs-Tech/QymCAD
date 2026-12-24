//! THE WINDOW NEVER WALKS A HEAVY MESH, by the path of the person: a relief of 105 800 triangles brought in, turned,
//! the pointer carried over it, moved by its gizmo, the move taken back, the document saved - in no step does the
//! thread of the window do work of the size of the mesh. The bodies it draws are laid by jobs, their boxes kept with
//! their meshes. The borders of a body left open are found once.
//!
//! Reported behaviour: the window stood still while a mesh of over a million triangles was shown, or changed.

use qymcad_doc::FeatureCode;
use qymcad_harness::{Button, DragPath, Driver, NewDoc};
use qymcad_math::Point3;
use qymcad_math::work::{WorkDone, WorkKind, done_here, spent_here};
use qymcad_tool::{ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::mesh_files::{GridCorner, relief_stl};
use crate::part_import::brought_in;
use crate::start;

/// The side of the heavy relief, squares of a millimetre: past the hundred thousand triangles its block is laid by a
/// job from.
const SIDE: u16 = 230;

/// The side of the relief made a body as it is, squares: every triangle of it is a face of the body.
const LIGHT_SIDE: u16 = 16;

/// The kinds of work that walk a mesh.
const WALKS: [WorkKind; 7] = [
    WorkKind::TrianglePlaced,
    WorkKind::VertexPlaced,
    WorkKind::VertexWritten,
    WorkKind::TriangleSought,
    WorkKind::TriangleBoxed,
    WorkKind::TrianglePrepared,
    WorkKind::ByteDigested,
];

/// A relief of `side` by `side` squares of a millimetre, open round its rim.
fn relief(side: u16) -> Vec<u8> {
    relief_stl(side, |GridCorner { i, j }| (f64::from(i) * 0.7).sin() + (f64::from(j) * 0.4).cos())
}

/// The triangles of a relief.
fn triangles(side: u16) -> u64 {
    2 * u64::from(side) * u64::from(side)
}

/// The kinds of work of a mesh `done` did more of than a twentieth of the `whole` of its triangles, a triangle of a
/// file being fifty bytes.
fn walked(step: &str, done: &WorkDone, whole: u64) -> Vec<String> {
    let most = |kind: WorkKind| if kind == WorkKind::ByteDigested { whole * 50 / 20 } else { whole / 20 };
    let over = WALKS.into_iter().filter(|kind| done.of(*kind) > most(*kind));
    over.map(|kind| format!("{step}: {kind:?} {} times of {whole} triangles", done.of(kind))).collect()
}

/// The middle of the relief of `side` on the screen.
fn middle(driver: &mut Driver, side: u16) -> egui::Pos2 {
    let half = f64::from(side) / 2.0;
    driver.on_screen(Point3 { x: half, y: half, z: 0.0 }).expect("the relief is seen")
}

/// `step` made by the person on the relief of [`SIDE`]; the work of a mesh the window did in it.
fn step(driver: &mut Driver, name: &str, step: impl FnOnce(&mut Driver)) -> Vec<String> {
    let before = spent_here();
    step(driver);
    driver.settle().expect("the program comes to rest");
    walked(name, &spent_here().since(before), triangles(SIDE))
}

#[test]
fn no_step_on_a_heavy_mesh_walks_it_on_the_thread_of_the_window() {
    let mut driver = start("heavy-window");
    let file = relief(SIDE);
    let mut faults = step(&mut driver, "import", |driver| brought_in(driver, NewDoc::Part, "relief.stl", &file));
    let at = middle(&mut driver, SIDE);
    let turned = DragPath { from: at, to: at + egui::vec2(120.0, 60.0), button: Button::Middle, steps: None };
    faults.extend(step(&mut driver, "orbit", |driver| driver.drag(&turned).expect("the view turned")));
    let at = middle(&mut driver, SIDE);
    faults.extend(step(&mut driver, "hover", |driver| {
        (0_u8..12).for_each(|k| driver.move_to(at + egui::vec2(6.0 * f32::from(k), 0.0)));
    }));
    faults.extend(step(&mut driver, "move", |driver| {
        let tool = driver.tool("part", code!("gizmo-step")).expect("the move");
        driver.take(&tool).expect("taken");
        driver.click(at).expect("the relief clicked");
        driver.type_field(&FieldKey::of(code!("move-x")), "5").expect("the shift typed");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
    }));
    let _moved = driver.last_node(Some(FeatureCode::Move)).expect("GUARD: the relief is moved");
    faults.extend(step(&mut driver, "undo", |driver| driver.undo().expect("taken back")));
    let path = driver.home().file("relief.qcad");
    faults.extend(step(&mut driver, "save", |driver| driver.save_as(&path).expect("saved")));
    let saved = path.is_file();
    driver.quit();
    assert!(saved, "GUARD: nothing was saved");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BORDERS OF A BODY LEFT OPEN ARE FOUND ONCE A BUILD OF IT, not once a scene, and by a job: a relief made a body as
/// it is stays open round its rim, its triangles are prepared once and none by the window, and the body taken back and
/// made again is shown with the borders known.
#[test]
fn the_borders_of_an_open_body_are_found_once_a_build_of_it_by_a_job() {
    let mut driver = start("open-borders-once");
    brought_in(&mut driver, NewDoc::Part, "relief.stl", &relief(LIGHT_SIDE));
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    let as_is = ModeIs { group: ModeKey::of(code!("way")), choice: ChoiceKey::of(code!("as-is")) };
    driver.set_mode(&as_is).expect("as it is");
    let at = middle(&mut driver, LIGHT_SIDE);
    driver.click(at).expect("the relief clicked");
    let prepared = |done: WorkDone| done.of(WorkKind::TrianglePrepared);
    let [asked, spent] = [done_here(), spent_here()];
    driver.enter().expect("Enter");
    driver.settle().expect("made");
    let made = prepared(done_here().since(asked));
    let _node = driver.last_node(Some(FeatureCode::MeshSolid)).expect("GUARD: a body of the triangles");
    driver.undo().expect("taken back");
    driver.settle().expect("without it");
    driver.redo().expect("made again");
    driver.settle().expect("with it");
    let [again, own] = [prepared(done_here().since(asked)), prepared(spent_here().since(spent))];
    driver.quit();
    let once = triangles(LIGHT_SIDE);
    assert_eq!([made, again], [once, once], "triangles prepared: once made, and made again");
    assert_eq!(own, 0, "the window prepared the mesh itself");
}
