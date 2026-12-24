//! A HEAVY MESH IN THE MACHINING, from the click: brought in, a command taken on a face of it and the frames at rest
//! after it read a few of its triangles, not all of them; a body taken as stock is laid once and not at every frame.

use qymcad_harness::{Driver, Fixture, NewDoc, RunEnds, RunOn};
use qymcad_math::Point3;
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::part_import::{Corners, binary_stl};

/// The side of the ramp, squares: 24 200 triangles, a heavy copy.
const SIDE: u16 = 110;
/// The width of the level strip beside the ramp, mm.
const STRIP: f32 = 20.0;
/// The triangles of the whole mesh.
const WHOLE: u64 = 24_202;

/// A level strip of two triangles and a ramp of `side` by `side` squares rising from its edge, as a binary STL file:
/// the ramp runs ten times as far as the strip, so a cut on the strip has a tenth of it within the reach of its cutter.
fn strip_and_ramp(side: u16) -> Vec<u8> {
    strip_and_ramp_from(side, 0.0)
}

/// [`strip_and_ramp`] standing from `y` on along Y.
fn strip_and_ramp_from(side: u16, y: f32) -> Vec<u8> {
    let ramp = |i: u16, j: u16| [STRIP + 2.0 * f32::from(i), y + f32::from(j), 0.2 * f32::from(i)];
    let end = y + f32::from(side);
    let mut quads = vec![[[0.0, y, 0.0], [STRIP, y, 0.0], [STRIP, end, 0.0], [0.0, end, 0.0]]];
    for j in 0..side {
        quads.extend((0..side).map(|i| [ramp(i, j), ramp(i + 1, j), ramp(i + 1, j + 1), ramp(i, j + 1)]));
    }
    let triangles: Vec<Corners> = quads.into_iter().flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]]).collect();
    binary_stl(&triangles)
}

/// The block with a pocket and a hole ([`crate::pocketed`]) as a mesh file.
pub(crate) fn pocketed_stl() -> Vec<u8> {
    let single = qymcad_math::single;
    let faces = crate::pocketed::block();
    let triangles = faces.iter().flat_map(|face| &face.triangles);
    let corners = triangles.map(|one| one.corners.map(|at| [single(at.x), single(at.y), single(at.z)]));
    binary_stl(&corners.collect::<Vec<_>>())
}

/// The heavy mesh in the CAD, its body selected and the Machining worked in.
fn heavy_selected(name: &str) -> Driver {
    let mut driver = crate::start(name);
    qymcad_harness::machining_on(&mut driver).expect("the Machining ticked");
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "ramp.stl", &strip_and_ramp(SIDE));
    driver.click_aim(&Aim::Face(Point3 { x: 10.0, y: 55.0, z: 0.0 })).expect("the mesh selected");
    driver.settle().expect("the program comes to rest");
    crate::machining::press_machining(&mut driver);
    driver
}

/// "Bring part in" pressed and not waited for: with the workers held the copy is not written until they are let go.
fn bring_pressed(driver: &mut Driver) {
    let of_the_machining = |id: &qymcad_tool::CommandId| id.bench.to_string() == qymcad::harness::MACHINING;
    let commands = driver.harness().commands().into_iter();
    let mut named = commands.filter(|row| of_the_machining(&row.command) && row.command.command == code!("bring-in"));
    let button = named.next().and_then(|row| driver.bar_button(&row.name)).and_then(|node| node.bounds);
    driver.click_now(button.expect("the button of the command").center(), qymcad_harness::Button::Primary);
    driver.frames_seen(3, |_| {});
}

/// THE COPY OF A HEAVY MESH IS WAITED FOR, ONCE, AND NO LONGER THAN IT IS WANTED: "Bring part in" pressed twice before
/// the copy is written brings one part in as one step; Esc before it is written lets it go, and nothing comes in.
#[test]
fn a_heavy_mesh_asked_twice_comes_in_once_and_let_go_by_esc_does_not_come_in() {
    let waits = |driver: &Driver| {
        assert!(crate::machining::brought_in(driver).is_empty(), "GUARD: the copy is written before it is waited for");
    };
    let mut driver = heavy_selected("machining-copy-twice");
    let steps = crate::undo_steps(&driver);
    let writing = driver.harness().hold_workers();
    bring_pressed(&mut driver);
    waits(&driver);
    bring_pressed(&mut driver);
    drop(writing);
    driver.settle().expect("the copy is written");
    assert_eq!(crate::machining::brought_in(&driver).len(), 1, "asked twice while it was written");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "not one step");
    driver.quit();
    let mut driver = heavy_selected("machining-copy-let-go");
    let writing = driver.harness().hold_workers();
    bring_pressed(&mut driver);
    waits(&driver);
    driver.key_now(egui::Key::Escape, egui::Modifiers::NONE);
    driver.frames_seen(3, |_| {});
    drop(writing);
    driver.settle().expect("the program comes to rest");
    assert!(crate::machining::brought_in(&driver).is_empty(), "let go by Esc, the part comes in all the same");
    bring_pressed(&mut driver);
    driver.settle().expect("the copy is written once more");
    assert_eq!(crate::machining::brought_in(&driver).len(), 1, "asked again after Esc, it does not come in");
    driver.quit();
}

/// A PART WHOSE COPY IS BEING WRITTEN IS NOT BROUGHT IN OVER A STEP MADE MEANWHILE: the rename undone before is redone
/// while the copy is written, the part does not land after it, and the words say to bring it in again; asked again, it
/// comes in as one step.
#[test]
fn a_heavy_mesh_overtaken_by_a_step_is_let_go_in_words_and_comes_in_when_asked_again() {
    let mut driver = heavy_selected("machining-copy-overtaken");
    qymcad_harness::press_machining(&mut driver).expect("the CAD worked in");
    let import = driver.last_node(None).expect("the import");
    let row = driver.tree_row_of(import).expect("the row of the import").center();
    driver.click(row).expect("the import selected");
    driver.key(egui::Key::F2).expect("F2");
    driver.replace_text("Relief").expect("typed");
    driver.enter().expect("Enter");
    let steps = crate::undo_steps(&driver);
    driver.undo().expect("the name undone");
    driver.click_aim(&Aim::Face(Point3 { x: 10.0, y: 55.0, z: 0.0 })).expect("the mesh selected");
    crate::machining::press_machining(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps - 1, "GUARD: the rename is no step to redo");
    let writing = driver.harness().hold_workers();
    bring_pressed(&mut driver);
    let said_before = driver.harness().words_since(0).len();
    driver.key_now(egui::Key::Y, egui::Modifiers::COMMAND);
    driver.frames_seen(3, |_| {});
    drop(writing);
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), steps, "not the redone step alone");
    assert!(crate::machining::brought_in(&driver).is_empty(), "the part lands after the step made meanwhile");
    let said = driver.harness().words_since(0).split_off(said_before);
    let words = driver.say(key!("session-copy-overtaken"));
    assert!(said.iter().any(|one| format!("{one:?}").contains(&words)), "\"{words}\" is not said: {said:?}");
    bring_pressed(&mut driver);
    driver.settle().expect("the copy is written");
    assert_eq!(crate::machining::brought_in(&driver).len(), 1, "asked again, it does not come in");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "not one step");
    driver.quit();
}

/// TWO PARTS ASKED ONE AFTER THE OTHER WHILE THEIR COPIES ARE WRITTEN BOTH COME IN: the step of the one that lands
/// first does not let the other go.
#[test]
fn two_heavy_meshes_waited_for_together_both_come_in() {
    let mut driver = crate::start("machining-copy-two");
    qymcad_harness::machining_on(&mut driver).expect("the Machining ticked");
    crate::part_import::brought_in(&mut driver, NewDoc::Assembly, "near.stl", &strip_and_ramp(SIDE));
    crate::part_import::brought_beside(&mut driver, "far.stl", &strip_and_ramp_from(SIDE, 130.0));
    let spot = |driver: &mut Driver, y| driver.aim(&Aim::Face(Point3 { x: 10.0, y, z: 0.0 })).expect("a mesh seen");
    let far = spot(&mut driver, 185.0);
    let near = spot(&mut driver, 55.0);
    let bench = driver.widgets(&driver.say(key!("wb-machining"))).first().and_then(|node| node.bounds);
    let bench = bench.expect("the button of the Machining").center();
    // both are clicked with the workers free: what a pick is told by is laid by a job
    for mesh in [far, near] {
        driver.clear_selection().expect("nothing selected");
        driver.click(mesh).expect("a mesh selected");
    }
    crate::machining::press_machining(&mut driver);
    let steps = crate::undo_steps(&driver);
    let writing = driver.harness().hold_workers();
    bring_pressed(&mut driver);
    for at in [bench, far, bench] {
        driver.click_now(at, qymcad_harness::Button::Primary);
        driver.frames_seen(3, |_| {});
    }
    bring_pressed(&mut driver);
    assert!(crate::machining::brought_in(&driver).is_empty(), "GUARD: a copy is written before it is waited for");
    drop(writing);
    driver.settle().expect("the copies are written");
    assert_eq!(crate::machining::brought_in(&driver).len(), 2, "one of the two asked does not come in");
    assert_eq!(crate::undo_steps(&driver), steps + 2, "not a step each");
    driver.quit();
}

/// A CUT ALONG AN EDGE OF A MESH OUTLIVES THE MESH BROUGHT IN AGAIN: the contour of the rim of the hole of a block, the
/// file scaled ten times in the CAD and brought in again - the rim keeps its name, and the cut stands on it.
#[test]
fn a_contour_of_a_rim_of_a_mesh_scaled_in_the_cad_and_brought_in_again_stands_on_its_rim() {
    let mut driver = crate::start("machining-mesh-again-rim");
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "block.stl", &pocketed_stl());
    let top = Point3 { x: 2.0, y: 35.0, z: crate::pocketed::HEIGHT };
    qymcad_harness::part_set_up(&mut driver, &Aim::Face(top)).expect("the mesh brought in and set up");
    let rim = Aim::Edge(Point3 { x: 36.0, y: 20.0, z: crate::pocketed::HEIGHT });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &rim, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the rim cut round");
    driver.settle().expect("the program comes to rest");
    let before = floor_of_the_cut(&driver);
    assert!((before - 20.0).abs() < 1e-3, "GUARD: the contour stands on {before}");
    crate::machining_margins::changed_and_brought_again(&mut driver, ten_times);
    let section = crate::machining::cam_section(&driver);
    let old = section.operations().filter(|entry| section.lies_on_old_copy(entry.op)).count();
    let now = floor_of_the_cut(&driver);
    driver.quit();
    assert_eq!(old, 0, "the contour of a rim that is there is said lost");
    assert!((now - 200.0).abs() < 1e-3, "the cut stands on {now}, not on the rim at 200");
}

/// A CUT ON A MESH OUTLIVES THE MESH BROUGHT IN AGAIN: the floor of the pocket of a block brought as a mesh file
/// cleared, the file scaled ten times in the CAD and brought in again - every triangle of the copy stands elsewhere,
/// its faces keep their names, and the cut stands on the same floor.
#[test]
fn a_pocket_of_a_mesh_scaled_in_the_cad_and_brought_in_again_stands_on_its_floor() {
    let mut driver = crate::start("machining-mesh-again");
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "block.stl", &pocketed_stl());
    let top = Point3 { x: 2.0, y: 35.0, z: crate::pocketed::HEIGHT };
    qymcad_harness::part_set_up(&mut driver, &Aim::Face(top)).expect("the mesh brought in and set up");
    let floor = Aim::Face(Point3 { x: 7.0, y: 26.0, z: 12.0 });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &floor, command: code!("pocket"), ends: RunEnds::Applied })
        .expect("the floor cleared");
    driver.settle().expect("the program comes to rest");
    let before = floor_of_the_cut(&driver);
    assert!((before - 12.0).abs() < 1e-3, "GUARD: the pocket is cut down to {before}");
    crate::machining_margins::changed_and_brought_again(&mut driver, ten_times);
    let now = floor_of_the_cut(&driver);
    assert!((now - 120.0).abs() < 1e-3, "brought in again the cut stands on {now}, not on the floor at 120");
    driver.quit();
}

/// The height of the plane the edges of the one operation of the section lie in, on the copy it is taken from.
fn floor_of_the_cut(driver: &Driver) -> f64 {
    let section = crate::machining::cam_section(driver);
    let op = section.operations().next().expect("the cut").op;
    op.kind.curves().first().expect("the edges of the cut").plane.origin.z
}

/// The file of the mesh scaled ten times in the CAD: its row opened, the factor chosen, Enter.
fn ten_times(driver: &mut Driver) {
    let import = driver.last_node(None).expect("the import");
    driver.open_row(import).expect("the units and the scale asked again");
    driver.choose_in_list(qymcad_harness::ListChoice { showing: "1", choice: "10" }).expect("ten times chosen");
    driver.enter().expect("Enter");
}

/// The words the comparison says of `changed`: so many faces new, gone and moved.
fn faces_said(driver: &Driver, changed: FacesChanged) -> String {
    let FacesChanged { added, removed, moved } = changed;
    let said = Phrase::new(key!("cam-compare-faces")).with("added", Arg::count(added));
    driver.harness().say(&said.with("removed", Arg::count(removed)).with("moved", Arg::count(moved)))
}

/// How many faces a comparison finds changed.
#[derive(Clone, Copy)]
struct FacesChanged {
    added: u32,
    removed: u32,
    moved: u32,
}

/// A MESH SCALED IN THE CAD IS THE SAME PART: compared with its copy it has every face of it moved, none new and none
/// gone, though every triangle stands elsewhere.
#[test]
fn a_mesh_scaled_in_the_cad_is_compared_with_no_face_new_and_none_gone() {
    let mut driver = crate::start("machining-mesh-compared");
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "block.stl", &pocketed_stl());
    let top = Point3 { x: 2.0, y: 35.0, z: crate::pocketed::HEIGHT };
    qymcad_harness::part_set_up(&mut driver, &Aim::Face(top)).expect("the mesh brought in and set up");
    crate::machining_margins::changed_in_the_cad(&mut driver, ten_times);
    let on = Aim::Face(top);
    qymcad_harness::run_on(&mut driver, RunOn { aim: &on, command: code!("compare"), ends: RunEnds::InHand })
        .expect("Compare with the CAD taken on the copy");
    let moved = qymcad_value::count32(crate::pocketed::block().len());
    let words = faces_said(&driver, FacesChanged { added: 0, removed: 0, moved });
    let said = !driver.widgets(&words).is_empty();
    let seen = crate::sketch::words_drawn(&driver);
    driver.quit();
    assert!(said, "\"{words}\" is not said: {seen:?}");
}

/// The triangles sought since `before`, on this thread and by the jobs landed on it.
fn sought_in(driver: &mut Driver, act: impl FnOnce(&mut Driver)) -> u64 {
    let before = done_here();
    act(driver);
    done_here().since(before).of(WorkKind::TriangleSought)
}

#[test]
fn a_command_on_a_face_of_a_heavy_mesh_and_the_frames_after_it_read_a_few_of_its_triangles() {
    for command in [code!("pocket"), code!("contour"), code!("flats")] {
        let told = command.as_str().to_owned();
        let mut driver = crate::start("machining-heavy-mesh");
        crate::part_import::brought_in(&mut driver, NewDoc::Part, "ramp.stl", &strip_and_ramp(SIDE));
        let strip = Aim::Face(Point3 { x: 10.0, y: 55.0, z: 0.0 });
        qymcad_harness::part_set_up(&mut driver, &strip).expect("the mesh brought in and set up");
        assert_eq!(crate::machining::brought_in(&driver).len(), 1, "{told}: the mesh did not come in");
        let read = sought_in(&mut driver, |driver| {
            let run = RunOn { aim: &strip, command, ends: RunEnds::InHand };
            qymcad_harness::run_on(driver, run).expect("the command taken on the strip");
            driver.frames_seen(20, |_| {});
        });
        assert!(driver.tool_in_hand().is_some(), "GUARD: {told}: no tool in hand");
        driver.quit();
        assert!(read > 0, "GUARD: {told}: the copy was not asked");
        assert!(read < WHOLE, "{told}: {read} triangles read of a mesh of {WHOLE}");
    }
}

#[test]
fn a_body_taken_as_stock_is_not_laid_again_by_the_frames_at_rest() {
    let mut driver = crate::start("machining-stock-veil-rest");
    Fixture::BlockInDrumOnSetup.build(&mut driver).expect("the block in its drum on a setup");
    driver.settle().expect("the program comes to rest");
    let read = sought_in(&mut driver, |driver| driver.frames_seen(5, |_| {}));
    driver.quit();
    assert_eq!(read, 0, "the frames at rest laid the veil of the stock again");
}
