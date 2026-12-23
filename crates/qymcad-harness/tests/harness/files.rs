//! THE FILES OF THE DOCUMENT driven by hand through the File menu: an exact file written by the program's own export
//! comes back in by the import as a live solid under the same names of its faces, and keeps both across saving and
//! opening; opening or starting a document leaves nothing to undo; the free contours a file holds are drawn.

use std::collections::BTreeSet;
use std::path::PathBuf;

use qymcad_harness::{Driver, Fixture, NewDoc};
use qymcad_io::{FORMATS, Format, Writes};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_rebuild::{ShapeHeld, Sheetness};

use crate::{start, undo_steps};

/// What the solids of the document are: whether each holds an exact shape, and the names of its faces.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Solids {
    /// How many derived bodies are solids with an exact shape behind them.
    exact: usize,
    /// The names of the faces of every body, as text.
    faces: BTreeSet<String>,
}

/// The solids of the document now.
fn solids(driver: &Driver) -> Solids {
    driver
        .harness()
        .read(|read| {
            let derived = read.derived();
            let exact = derived
                .bodies()
                .values()
                .filter(|body| body.sheet == Sheetness::Solid && body.shape != ShapeHeld::None)
                .count();
            let faces = derived
                .bodies()
                .values()
                .flat_map(|body| body.built.faces().iter().map(|face| format!("{:?}", face.name)).collect::<Vec<_>>())
                .collect();
            Solids { exact, faces }
        })
        .expect("the program runs")
}

/// A file of the check's home.
fn file(driver: &Driver, name: &str) -> PathBuf {
    let path = driver.home().file(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("a folder for the files of the check");
    }
    path
}

/// EXPORT THE DOCUMENT in `format` to `path`: File, Export, the format, the chooser answered.
fn export(driver: &mut Driver, format: &Format, path: &std::path::Path) {
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.to_owned()));
    let words = driver.harness().say(&caption);
    driver.press_words(&words).expect("the format in the export submenu");
    driver.answer_file(path).expect("the chooser answered");
}

#[test]
fn an_exact_file_comes_in_live_and_keeps_its_names_across_save_and_open() {
    let mut faults = Vec::new();
    let exact = FORMATS.iter().filter(|format| format.writes == Some(Writes::Exact) && format.reads.is_some());
    for format in exact {
        let extension = format.extensions.first().copied().unwrap_or_default();
        let mut driver = start(&format!("an-import-survives-reopening-{extension}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let written = file(&driver, &format!("block.{extension}"));
        export(&mut driver, format, &written);
        driver.new_document(NewDoc::Part).expect("a new part");
        driver.import(&written).expect("the import");
        let came_in = solids(&driver);
        if came_in.exact != 1 {
            faults.push(format!("{}: the import landed {} live solids, not one", format.name, came_in.exact));
        }
        let saved = file(&driver, &format!("imported-{extension}.qcad"));
        driver.save_as(&saved).expect("saved");
        driver.new_document(NewDoc::Part).expect("a new part");
        driver.open(&saved).expect("opened");
        let opened = solids(&driver);
        if opened != came_in {
            faults.push(format!("{}: saved and opened, {came_in:?} became {opened:?}", format.name));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn opening_or_starting_a_document_leaves_nothing_to_undo() {
    let mut driver = start("opening-leaves-nothing-to-undo");
    Fixture::Block.build(&mut driver).expect("the block");
    let saved = file(&driver, "block.qcad");
    driver.save_as(&saved).expect("saved");
    assert!(undo_steps(&driver) > 0, "building the block left steps to undo");
    driver.open(&saved).expect("opened");
    assert_eq!(undo_steps(&driver), 0, "opening a document left steps of the one before to undo");
    Fixture::Block.build(&mut driver).expect("the block again");
    for kind in [NewDoc::Part, NewDoc::Assembly] {
        driver.new_document(kind).expect("a new document");
        assert_eq!(undo_steps(&driver), 0, "a new {kind:?} left steps of the one before to undo");
    }
}

/// The folder the chooser of the export of the first exact format opened in, the chooser given up.
fn export_opens_in(driver: &mut Driver) -> Option<PathBuf> {
    let format = FORMATS.iter().find(|format| format.writes == Some(Writes::Exact)).expect("an exact format");
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.to_owned()));
    let words = driver.harness().say(&caption);
    driver.press_words(&words).expect("the format in the export submenu");
    let asked = driver.harness().os().asked().last().and_then(|ask| ask.folder.clone());
    let _ = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
    driver.settle().expect("the chooser given up");
    asked
}

#[test]
fn the_export_chooser_opens_in_the_last_export_folder_of_this_document_else_its_own() {
    let mut driver = start("the-export-folder");
    Fixture::Block.build(&mut driver).expect("the block");
    assert_eq!(export_opens_in(&mut driver), None, "a document never saved offered a folder");
    let saved = file(&driver, "own/block.qcad");
    driver.save_as(&saved).expect("saved");
    let own = saved.parent().map(std::path::Path::to_path_buf);
    assert_eq!(export_opens_in(&mut driver), own, "a saved document did not offer its own folder");
    let format = FORMATS.iter().find(|format| format.writes == Some(Writes::Exact)).expect("an exact format");
    let elsewhere = file(&driver, "exports/block.step");
    export(&mut driver, format, &elsewhere);
    let exports = elsewhere.parent().map(std::path::Path::to_path_buf);
    assert_eq!(export_opens_in(&mut driver), exports, "the folder of the last export did not come first");
    let other = file(&driver, "other/second.qcad");
    driver.new_document(NewDoc::Part).expect("a new part");
    driver.save_as(&other).expect("another document saved");
    let other_folder = other.parent().map(std::path::Path::to_path_buf);
    assert_eq!(
        export_opens_in(&mut driver),
        other_folder,
        "another document was offered the first one's export folder"
    );
}

#[test]
fn one_chooser_at_a_time_and_a_chooser_given_up_frees_the_place_and_changes_nothing() {
    let mut driver = start("one-chooser-at-a-time");
    Fixture::Block.build(&mut driver).expect("the block");
    let key = |driver: &Driver| driver.harness().read(|read| read.head().key).expect("the program runs");
    let before = key(&driver);
    driver.menu(&[key!("menu-file"), key!("file-import")]).expect("File, Import");
    let asked = driver.harness().os().asked().len();
    // a second chooser asked for while the first waits: the menu is held, or the ask is dropped
    let _held = driver.menu(&[key!("menu-file"), key!("file-save-as")]);
    assert_eq!(driver.harness().os().asked().len(), asked, "a second chooser came up over the first");
    let _ = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
    driver.settle().expect("the chooser given up");
    assert_eq!(key(&driver), before, "a chooser given up changed the document");
    driver.menu(&[key!("menu-file"), key!("file-import")]).expect("File, Import after the first was given up");
    assert_eq!(driver.harness().os().asked().len(), asked + 1, "the chooser given up kept its place");
    let _ = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
    driver.settle().expect("the second chooser given up");
}

/// FILE, OPEN AND FILE, NEW FROM A TEMPLATE WITH UNSAVED WORK ASK FIRST, BEFORE THE CHOOSER: the released program asked
/// about unsaved work before its chooser came up (`request_nav` deferred `Nav::OpenDialog` and `Nav::NewFromTemplate`),
/// and the file chosen after "do not save" opened without a second question.
#[test]
fn open_and_a_template_with_unsaved_work_ask_before_the_chooser_and_the_file_chosen_comes_without_asking_again() {
    let mut driver = start("open-asks-before-the-chooser");
    Fixture::Block.build(&mut driver).expect("the block");
    let saved = file(&driver, "block.qcad");
    driver.save_as(&saved).expect("saved");
    let dont = driver.say(key!("nav-dont-save"));
    let mut faults = Vec::new();
    for item in [key!("file-open"), key!("file-new-from-template")] {
        driver.undo().expect("an undo leaves work unsaved");
        let asked = driver.harness().os().asked().len();
        driver.menu(&[key!("menu-file"), item]).expect("the item of the File menu");
        if driver.harness().os().asked().len() != asked {
            faults.push(format!("{item:?}: the chooser came up before the question about unsaved work"));
        }
        if driver.widget(&dont).is_none() {
            faults.push(format!("{item:?}: no question about unsaved work"));
            let _ = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
            driver.settle().expect("the chooser given up");
            continue;
        }
        driver.press_words(&dont).expect("do not save");
        if driver.harness().os().asked().len() != asked + 1 {
            faults.push(format!("{item:?}: no chooser after the question was answered"));
            continue;
        }
        driver.answer_file(&saved).expect("the chooser answered");
        if driver.widget(&dont).is_some() {
            faults.push(format!("{item:?}: asked a second time once the file was chosen"));
            let _ = driver.press_words(&dont);
        }
        if undo_steps(&driver) != 0 {
            faults.push(format!("{item:?}: the file chosen did not come: the work before it is still there to undo"));
        }
        Fixture::Block.build(&mut driver).expect("the block again");
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FILE OPENS IN THE PART IT WAS SAVED IN: the released program wrote the component worked in
/// (`active_component`) and opened the file stepped into it; a document opened at the root showed a person who
/// saved inside a part the assembly instead.
#[test]
fn a_file_opens_in_the_part_it_was_saved_in() {
    let mut driver = start("a-file-opens-where-it-was-saved");
    Fixture::Block.build(&mut driver).expect("the block");
    let inside = |driver: &Driver| driver.harness().read(|read| read.context().active()).flatten();
    let part = inside(&driver).expect("the block is built stepped into its part");
    let saved = file(&driver, "block.qcad");
    driver.save_as(&saved).expect("saved");
    driver.new_document(NewDoc::Assembly).expect("a new assembly");
    assert_eq!(inside(&driver), None, "a new assembly stands at its root");
    driver.open(&saved).expect("opened");
    assert_eq!(inside(&driver), Some(part), "the file saved in its part opened elsewhere");
    driver.finish_open().expect("out to the assembly");
    driver.save_as(&saved).expect("saved at the root");
    driver.new_document(NewDoc::Part).expect("a new part");
    driver.open(&saved).expect("opened again");
    assert_eq!(inside(&driver), None, "the file saved at the root opened in a part");
}

/// The title the window wears now.
fn title(driver: &Driver) -> String {
    driver.harness().titles().last().cloned().unwrap_or_default()
}

#[test]
fn the_window_names_the_program_and_the_document_and_marks_unsaved_work_once_per_change() {
    let mut driver = start("the-window-title");
    assert_eq!(title(&driver), "QymCAD", "a fresh window");
    Fixture::Block.build(&mut driver).expect("the block");
    assert_eq!(title(&driver), "QymCAD \u{2014} New document *", "work never saved");
    let saved = file(&driver, "parts/Bracket.qcad");
    driver.save_as(&saved).expect("saved");
    assert_eq!(title(&driver), "QymCAD \u{2014} Bracket", "saved: the stem of the file, no mark");
    driver.undo().expect("an undo");
    assert_eq!(title(&driver), "QymCAD \u{2014} Bracket *", "changed after saving");
    let titles = driver.harness().titles();
    assert!(titles.windows(2).all(|pair| pair.first() != pair.get(1)), "a title was sent twice in a row: {titles:?}");
}

/// A FIRST START OPENS ON THE SAMPLE CUBE, standing in the assembly, and says where to begin: the released program laid
/// a part holding a sketch of a square and its extrusion for a person opening it the first time (its testkit check
/// `the_sample_of_a_first_start_is_a_cube_of_a_sketch_and_an_extrusion`), and stood in the assembly, not in the part.
#[test]
fn the_program_opens_on_the_sample_cube_in_the_assembly_and_says_where_to_begin() {
    let driver = start("what-the-program-opens-with");
    let parts = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let root = doc.root();
            doc.components().store().ids().filter(|id| *id != root).count()
        })
        .expect("the program runs");
    assert_eq!(parts, 1, "the first document holds {parts} parts, not the sample cube alone");
    let stepped = driver.harness().read(|read| read.context().components().len()).expect("the program runs");
    assert!(stepped <= 1, "the first document opens stepped into a part");
    let hint = driver.say(key!("g-start-hint"));
    assert!(!driver.widgets(&hint).is_empty(), "the line does not say where to begin");
}

/// A FILE HOLDING FREE CONTOURS is opened with them drawn: a square of 10 on the XY plane of the world, put into a
/// document the program saved, comes back in the scene by its own curves. (A chain whose ends do not meet is a fault
/// of the document the audit names, and such a file is refused on opening.)
#[test]
fn the_free_contours_of_a_file_opened_are_drawn_by_their_curves() {
    use qymcad_curve2::{Curve, Segment2};
    use qymcad_doc::{FreeContourRec, Id, IdAlloc};
    use qymcad_math::Point2;

    let mut driver = start("free-contours-drawn");
    let saved = file(&driver, "empty.qcad");
    driver.save_as(&saved).expect("saved");
    let bytes = std::fs::read(&saved).expect("the file saved");
    let mut bundle = qymcad_io::read_bundle(&bytes, &qymcad_io::ReadLimits::STANDARD).expect("the bundle reads");
    let mut ids = IdAlloc::past(bundle.document.next_id, None);
    let corner = |x: f64, y: f64| Point2 { x, y };
    let line = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
    let square = vec![
        line(corner(0.0, 0.0), corner(10.0, 0.0)),
        line(corner(10.0, 0.0), corner(10.0, 10.0)),
        line(corner(10.0, 10.0), corner(0.0, 10.0)),
        line(corner(0.0, 10.0), corner(0.0, 0.0)),
    ];
    let drawn: Id<FreeContourRec> = ids.fresh();
    bundle.document.free_contours.insert(drawn, FreeContourRec { id: drawn, edges: square.clone() });
    bundle.document.next_id = ids.stored_next();
    bundle.cache = None;
    let written = qymcad_io::write_bundle(&bundle, qymcad_io::Writing::default()).expect("the bundle writes");
    let path = file(&driver, "free.qcad");
    std::fs::write(&path, written).expect("the file written");
    driver.open(&path).expect("opened");
    let view = driver.view().expect("the view");
    let shown = view.scene.free_contours();
    assert_eq!(shown.iter().map(|free| free.id).collect::<Vec<_>>(), vec![drawn], "the square is drawn, once");
    assert_eq!(shown[0].curves, square, "the square is drawn by its own curves");
}

/// A MESH BROUGHT IN WHILE A PART IS WORKED IN OPENS IN THE PART IT CAME IN AS: the released program set the path to
/// the component the file made (`land_mesh`), so the mesh stood seen and clickable, and a command of the Part took it
/// there. The context went up to the assembly instead, and a command of the Part said it works in a part.
#[test]
fn a_mesh_brought_in_while_a_part_is_worked_in_opens_in_its_own_part() {
    let mut driver = start("a-mesh-opens-in-its-part");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("mesh-of-block").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("the mesh of the block brought in");
    let worked_in = driver.harness().read(|read| read.context().active()).flatten();
    let came_in_as =
        driver.harness().read(|read| read.doc().timeline().in_order().last().map(|node| node.part)).flatten();
    driver.quit();
    assert!(
        came_in_as.is_some() && worked_in == came_in_as,
        "worked in {worked_in:?}, the mesh came in as {came_in_as:?}"
    );
}

/// A NEW DOCUMENT AFTER A FILE OPENED SHOWS NOTHING OF THE FILE: the block of a file opened and seen, then File, New
/// part - the view shows no body, and the straight sweep's sketches put on XY and XZ stand on their planes. The new
/// document's first revision bore the number of the file's, and the view took the scene of the file again: the block
/// stayed drawn and took the clicks ("This face belongs to another part").
#[test]
fn a_new_document_after_a_file_opened_shows_nothing_of_the_file() {
    let mut driver = start("new-after-open");
    Fixture::BlockMovedInFile.build(&mut driver).expect("the file opened");
    let shown = driver.view().map(|seen| seen.scene.items().len()).expect("the view");
    driver.new_document(NewDoc::Part).expect("a new part");
    driver.settle().expect("the program settles");
    let items = driver.view().map(|seen| seen.scene.items().len()).expect("the view");
    let swept = Fixture::SweepStraight.build(&mut driver).map_err(|error| error.to_string());
    driver.quit();
    assert!(
        shown > 0 && items == 0 && swept.is_ok(),
        "the file showed {shown} items, the new document {items}; the sweep built after it: {swept:?}"
    );
}

/// How many curves the released program laid from the released drawing, as a DXF and as an SVG.
const RELEASED_CURVES: usize = 7;

/// The drawing of the released program's own export, read by the import of a drawing.
fn released_drawing(extension: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../qymcad-io/tests/data/released/drawing.{extension}"))
}

/// The sketches of the document read from a file, and how many curves each holds.
fn drawn_from_files(driver: &Driver) -> Vec<usize> {
    driver
        .harness()
        .read(|read| {
            read.doc().sketches().iter().filter(|sketch| sketch.source.is_some()).map(|s| s.entities.len()).collect()
        })
        .expect("the program runs")
}

/// A DRAWING BROUGHT IN LANDS ON THE FACE CLICKED AND OPENS ITS SKETCH: on the block, File, Import of the released
/// program's DXF and SVG each - the line of messages asks for a plane, a datum or a face; the top face clicked lays a
/// sketch on it holding the 7 curves of the file, opens it and says how many came in;
/// a second import let go by Esc lands nothing and says the import is cancelled.
/// Red before: the drawing waited for a plane no click gave it, the click selected the face and
/// nothing came in.
#[test]
fn a_drawing_brought_in_lands_on_the_face_clicked_and_opens_its_sketch() {
    let mut faults = Vec::new();
    for extension in ["dxf", "svg"] {
        let mut driver = start(&format!("drawing-brought-in-{extension}"));
        Fixture::Block.build(&mut driver).expect("the block");
        driver.import(&released_drawing(extension)).expect("the import");
        let asked = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect::<Vec<_>>();
        driver
            .click_aim(&qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 }))
            .expect("the top face clicked");
        driver.settle().expect("settled");
        let landed = drawn_from_files(&driver);
        let open = driver.view().ok().and_then(|seen| seen.sketch);
        let said = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect::<Vec<_>>();
        driver.finish_open().ok();
        driver.import(&released_drawing(extension)).expect("the second import");
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
        let after_esc = drawn_from_files(&driver);
        let cancelled = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect::<Vec<_>>();
        let place = driver.say(key!("g-import-place"));
        let place_head = place.split('(').next().unwrap_or_default().to_owned();
        let gone = driver.say(key!("in-import-cancelled"));
        driver.quit();
        if !asked.iter().any(|words| words.starts_with(&place_head)) {
            faults.push(format!("{extension}: the import asked {asked:?}, not {place:?}"));
        }
        // the released program placed 7 curves of either file (stand `bench-old/src/bin/drawing_import`: the DXF read
        // as 7 curves, the SVG as 16 pieces laid as 7)
        if landed != [RELEASED_CURVES] || open.is_none() {
            faults.push(format!("{extension}: the face clicked landed {landed:?}, the sketch open {open:?}; {said:?}"));
        }
        if after_esc.len() != landed.len() || !cancelled.contains(&gone) {
            faults.push(format!("{extension}: Esc left {after_esc:?} and said {cancelled:?}, not {gone:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A DRAWING BROUGHT IN WHILE A SKETCH IS OPEN IS PLACED IN 3D AND OPENS IN ITS PLACE: a sketch open on the top of the
/// block, File, Import of the released program's DXF - the 3D view comes in front of the sheet, the top face clicked
/// lays the 7 curves of the file in a sketch of their own, and that sketch is the one open. Red before: the sheet
/// stayed in front, the face could not be clicked and nothing came in.
#[test]
fn a_drawing_brought_in_while_a_sketch_is_open_is_placed_in_3d_and_opens_in_its_place() {
    let mut driver = start("drawing-brought-in-over-a-sketch");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of the block");
    let first = driver.view().ok().and_then(|seen| seen.sketch);
    driver.import(&released_drawing("dxf")).expect("the import");
    driver.settle().expect("settled");
    let clicked = driver.click_aim(&qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 }));
    driver.settle().expect("settled");
    let landed = drawn_from_files(&driver);
    let open = driver.view().ok().and_then(|seen| seen.sketch);
    let said = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect::<Vec<_>>();
    driver.quit();
    assert!(first.is_some(), "GUARD: a sketch open before the import");
    assert!(clicked.is_ok(), "the top face clicked: {clicked:?}; said {said:?}");
    assert_eq!(landed, [RELEASED_CURVES], "the curves landed; said {said:?}");
    assert!(open.is_some() && open != first, "the sketch open after: {open:?}, the first {first:?}");
}

/// The triangles a binary STL file holds: the count after its header of 80 bytes.
fn stl_triangles(path: &std::path::Path) -> Option<u32> {
    let bytes = std::fs::read(path).ok()?;
    let count: [u8; 4] = bytes.get(80..84)?.try_into().ok()?;
    Some(u32::from_le_bytes(count))
}

/// A MESH FILE IS WRITTEN AT THE DETAIL CHOSEN IN ITS WINDOW, asked before its file as the released export asked it:
/// File, Export, STL opens the window of the details, its title naming STL; the cylinder written at Draft (0.2 mm)
/// holds fewer triangles than written at Maximum (0.005 mm), and Cancel writes nothing. Red before: no window, the
/// chooser came at once and every file held the mesh the view shows.
#[test]
fn a_mesh_file_is_written_at_the_detail_chosen_in_its_window() {
    let mut driver = start("mesh-detail");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let stl = FORMATS.iter().find(|format| format.name == "STL").expect("the STL format");
    let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text(stl.name.to_owned()));
    let words = driver.harness().say(&caption);
    let title = driver.harness().say(&Phrase::new(key!("mesh-title")).with("format", Arg::Text(stl.name.to_owned())));
    let mut written = Vec::new();
    let mut titled = Vec::new();
    let coarsest = qymcad_session::MESH_PRESETS[0];
    let finest = qymcad_session::MESH_PRESETS[qymcad_session::MESH_PRESETS.len() - 1];
    for preset in [coarsest, finest] {
        let path = file(&driver, &format!("cylinder-{}.stl", preset.deflection.length().mm));
        driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
        driver.press_words(&words).expect("STL in the export submenu");
        titled.push(driver.widget(&title).is_some());
        let detail = driver.harness().say(&Phrase::new(preset.words));
        driver.press_words(&detail).expect("the detail in its window");
        driver.answer_file(&path).expect("the chooser answered");
        driver.settle().expect("the program comes to rest");
        written.push(stl_triangles(&path));
    }
    let cancelled = file(&driver, "cylinder-none.stl");
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    driver.press_words(&words).expect("STL in the export submenu");
    let cancel = driver.say(key!("nav-cancel"));
    driver.press_words(&cancel).expect("Cancel in the window of the details");
    driver.settle().expect("the program comes to rest");
    let asked = driver.harness().os().asked().len();
    driver.quit();
    assert_eq!(titled, vec![true, true], "the window of the details names STL");
    let draft = written.first().copied().flatten();
    let most = written.last().copied().flatten();
    let finer = draft.is_some_and(|draft| most.is_some_and(|most| draft < most));
    assert!(finer, "the triangles written, the coarsest first: {written:?}");
    assert!(!cancelled.exists() && asked == 2, "Cancel wrote a file or asked one: {asked} choosers asked");
}
