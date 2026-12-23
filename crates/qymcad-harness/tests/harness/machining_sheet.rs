//! A SHEET CUT BY A SKETCH, from the click: a part of a sketch and no body has the sketch on a row of its own in the
//! window the parts are brought in from, with the thickness to type; brought in it lies on the table as a plate with
//! its openings cut, whole under a text. A sketch selected before the command opens the window with it ticked. On a
//! sheet the stock is offered as thick as it, a contour through it and a pocket halfway. A sketch changed in the CAD
//! marks its sheet until it is brought in again; a body built of the sketch later leaves the sheet alone.

use qymcad_cam::{CamSection, OperationKind, ShapeSource};
use qymcad_doc::{AnyId, Id, SketchRec};
use qymcad_harness::{Driver, RunEnds, RunOn};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_math::{Point2, Point3, Span3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_settings::Switched;
use qymcad_tool::{Aim, Code, SlotKey, code};

use crate::machining::{bring_in, cam_section, machining_on, press_machining};
use crate::machining_engrave::{MarkAsked, last_sketch, row_marked};
use crate::machining_import::{place, press_tick, says, stands, tick};
use crate::machining_margins::lowest;
use crate::machining_sketch::{part_row_opened, sketch_row};

/// The area the sketch bounds, mm^2: 60 x 40 with a circle of radius 8 out of it, the letters left in.
fn area() -> f64 {
    60.0 * 40.0 - std::f64::consts::PI * 64.0
}

/// A NEW PART WITH A SKETCH ALONE: on the plane XY a rectangle from the origin to (60, 40), a circle of radius 8 about
/// (15, 20) and the text "OI" at (36, 15); the Machining worked in, nothing selected.
fn drawn(name: &str) -> Driver {
    let mut driver = crate::sketch::kit::empty_sketch(name);
    let corners = qymcad_harness::Corners { from: Point2::ORIGIN, to: Point2 { x: 60.0, y: 40.0 } };
    qymcad_harness::rectangle(&mut driver, corners).expect("the rectangle");
    qymcad_harness::circle(&mut driver, Point2 { x: 15.0, y: 20.0 }, 8.0).expect("the circle");
    crate::sketch::lay_letters(&mut driver, Point2 { x: 36.0, y: 15.0 });
    driver.finish_open().expect("the sketch finished");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    driver
}

/// The words of the row of the sheet in the plan.
fn sheet_row(driver: &Driver, thickness: f64) -> String {
    let sketch = AnyId::Sketch(last_sketch(driver));
    let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), sketch)).expect("the program runs");
    let row = Phrase::new(key!("cam-plan-sheet-row")).with("name", Arg::from(name));
    driver.harness().say(&row.with("thickness", Arg::length(thickness)))
}

/// `text` typed as the thickness in the window.
fn thickness_typed(driver: &mut Driver, text: &str) {
    let caption = driver.say(key!("cam-sheet-thickness"));
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the window asks the thickness");
    driver.click(field.center()).expect("the field clicked");
    driver.replace_text(text).expect("the thickness typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// The thickness of the one sheet held, its box and the count of parts.
#[derive(Debug, PartialEq)]
struct Held {
    parts: usize,
    thickness: Option<f64>,
    extent: Option<Span3>,
}

/// What the section holds.
fn held(section: &CamSection) -> Held {
    let first = section.parts().next().map(|entry| entry.part);
    let thickness = first.and_then(|part| match part.source.shape {
        ShapeSource::Sheet(sheet) => Some(sheet.thickness().mm),
        ShapeSource::Body(_) => None,
    });
    let extent = first.map(|part| part.extent);
    Held { parts: section.parts().count(), thickness, extent }
}

/// The height in the world a cut of a setup turned over stops at, its bottom `offset` over its curves along the
/// spindle, which points up from under the part: the curves of a face of the copy or of the sketch alike.
fn bottom_from_below(kind: &OperationKind, offset: f64) -> f64 {
    let curves = kind.curves().into_iter().next().expect("the curves of the cut");
    curves.plane.origin.z - offset
}

/// The sheet of the sketch as the view shows it, mm^3.
fn volume(driver: &mut Driver) -> f64 {
    qymcad_harness::laid_volume(driver, "machining").expect("the copy measured")
}

/// The sheet brought in as the window offers it, the window closed.
fn brought(driver: &mut Driver) {
    bring_in(driver);
    let name = sketch_row(driver);
    press_tick(driver, &name);
    driver.press(key!("cam-import-take")).expect("the button pressed");
    driver.settle().expect("settled");
    driver.escape().expect("the window closed");
    assert!(!stands(driver), "GUARD: the window is closed");
}

#[test]
fn a_sketch_with_no_body_comes_in_as_a_sheet_of_the_thickness_typed_as_one_step() {
    let mut driver = drawn("machining-sheet-typed");
    let steps = driver.undo_steps().expect("the steps");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    press_tick(&mut driver, &name);
    thickness_typed(&mut driver, "5");
    assert_eq!(held(&cam_section(&driver)).parts, 0, "a tick and a thickness bring nothing in by themselves");
    driver.press(key!("cam-import-take")).expect("the button pressed");
    driver.settle().expect("settled");
    let section = held(&cam_section(&driver));
    assert_eq!((section.parts, section.thickness), (1, Some(5.0)), "the sheet brought in");
    let extent = section.extent.expect("the sheet measured");
    let wanted = Span3 { min: Point3 { x: 0.0, y: 0.0, z: -5.0 }, max: Point3 { x: 60.0, y: 40.0, z: 0.0 } };
    let off = [extent.min.x - wanted.min.x, extent.min.y, extent.min.z + 5.0, extent.max.x - 60.0, extent.max.y - 40.0];
    assert!(off.iter().all(|off| off.abs() < 1e-6), "it reaches {extent:?}, not {wanted:?}");
    assert!(says(&driver, key!("cam-import-here")), "its row is not marked");
    assert!(tick(&driver, &name).is_none(), "it may be ticked again");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.escape().expect("the window closed");
    let laid = volume(&mut driver);
    // the rim of the opening is drawn by chords: 0.5 % of the plate is far past them, the letters would take 2.5 %
    assert!((laid / (area() * 5.0) - 1.0).abs() < 0.005, "the plate drawn holds {laid} mm^3, not {}", area() * 5.0);
    assert!(driver.widget(&sheet_row(&driver, 5.0)).is_some(), "the plan does not name the sheet and its thickness");
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    assert_eq!(held(&cam_section(&driver)).parts, 0, "undo left the sheet");
    driver.quit();
}

#[test]
fn a_sketch_selected_before_the_command_opens_the_window_with_it_ticked() {
    let mut driver = drawn("machining-sheet-selected");
    press_machining(&mut driver);
    driver.select_row(AnyId::Sketch(last_sketch(&driver))).expect("the row of the sketch selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert!(stands(&driver), "the window does not open to ask the thickness");
    assert_eq!(held(&cam_section(&driver)).parts, 0, "the sheet came in with no thickness given");
    let name = sketch_row(&driver);
    let ticked = tick(&driver, &name).expect("its tick").ticked;
    assert_eq!(ticked, Some(Switched::On), "the sketch selected is not ticked");
    driver.press(key!("cam-import-take")).expect("the button pressed");
    driver.settle().expect("settled");
    assert_eq!(held(&cam_section(&driver)).thickness, Some(3.0), "the first thickness offered");
    driver.quit();
}

/// ON A SHEET THE OFFERS FIT IT: the stock as thick as the sheet, a contour round it down to its far side, a pocket on
/// it halfway.
#[test]
fn the_stock_a_contour_and_a_pocket_are_offered_by_the_thickness_of_the_sheet() {
    struct Row {
        command: Code,
        bottom: f64,
    }
    let mut driver = drawn("machining-sheet-offers");
    brought(&mut driver);
    let top = Aim::Face(Point3 { x: 5.0, y: 35.0, z: 0.0 });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("the setup");
    let section = cam_section(&driver);
    let setup = section.setups().next().expect("a setup").setup;
    let stock = crate::machining::stock_of(section.measured(setup).expect("measured"));
    assert!((stock.max.z - stock.min.z - 3.0).abs() < 1e-6, "the stock is not the sheet: {stock:?}");
    for Row { command, bottom } in
        [Row { command: code!("contour"), bottom: -3.0 }, Row { command: code!("pocket"), bottom: -1.5 }]
    {
        let told = command.as_str().to_owned();
        qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command, ends: RunEnds::Applied }).expect("the cut");
        let reached = lowest(&driver);
        assert!((reached - bottom).abs() < 1e-6, "{told} goes down to {reached}, not {bottom}");
        driver.undo().expect("undo");
        driver.settle().expect("settled");
    }
    // the sheet made thicker: the contour that went through it still does, as one step with the sheet
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour");
    let steps = driver.undo_steps().expect("the steps");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    thickness_typed(&mut driver, "6");
    driver.escape().expect("the window closed");
    let thicker = held(&cam_section(&driver));
    assert_eq!(thicker.thickness, Some(6.0), "the sheet is not as thick as typed");
    // the sheet lies on the table still, its bottom where it was: the contour goes down to that bottom
    let span = thicker.extent.expect("the sheet measured");
    let reached = lowest(&driver);
    assert!(
        (reached - span.min.z).abs() < 1e-6 && (span.max.z - span.min.z - 6.0).abs() < 1e-6,
        "the contour through a sheet made 6 mm thick goes down to {reached}, the sheet spans {span:?}"
    );
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    let reached = lowest(&driver);
    assert!((reached + 3.0).abs() < 1e-6, "undone, the contour goes down to {reached}");
    driver.quit();
}

/// FROM THE OTHER SIDE THE OFFERS FIT THE SHEET TOO: a sheet turned over lies with its sketch on the table - a contour
/// goes down to the sketch, a pocket to the middle of the sheet, 1.5 mm short of it.
#[test]
fn on_a_sheet_turned_over_a_contour_goes_to_the_sketch_a_pocket_to_the_middle_and_a_facing_to_the_back() {
    /// A cut clicked on the back and the height in the world it stops at.
    struct Cut {
        command: Code,
        bottom: f64,
    }
    let mut driver = drawn("machining-sheet-turned-over");
    brought(&mut driver);
    let top = Aim::Face(Point3 { x: 5.0, y: 35.0, z: 0.0 });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("the setup");
    // stock over the sheet for the facing to take off
    driver.type_field(&qymcad_tool::FieldKey::of(code!("top")), "1").expect("the top margin typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    crate::machining_setup::turned_over(&mut driver);
    let back = Aim::Face(Point3 { x: 5.0, y: 35.0, z: -3.0 });
    let cuts = [
        Cut { command: code!("contour"), bottom: 0.0 },
        Cut { command: code!("pocket"), bottom: -1.5 },
        Cut { command: code!("slot"), bottom: -1.5 },
        Cut { command: code!("face"), bottom: -3.0 },
    ];
    for Cut { command, bottom } in cuts {
        let told = command.as_str().to_owned();
        qymcad_harness::run_on(&mut driver, RunOn { aim: &back, command, ends: RunEnds::Applied }).expect("the cut");
        let section = cam_section(&driver);
        let op = section.operations().next().expect("the operation").op;
        let heights = match &op.kind {
            OperationKind::Contour(contour) => contour.heights,
            OperationKind::Pocket(pocket) => pocket.heights,
            OperationKind::Flats(flats) => flats.heights,
            OperationKind::Face(face) => face.heights,
            OperationKind::Slot(slot) => slot.heights,
            other @ (OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Surface(_)
            | OperationKind::Chamfer(_)) => panic!("{told} made {other:?}"),
        };
        let reached = bottom_from_below(&op.kind, heights.bottom.offset.mm);
        assert!((reached - bottom).abs() < 1e-6, "{told} stops at {reached} in the world, not {bottom}");
        driver.undo().expect("undo");
        driver.settle().expect("settled");
    }
    // the sheet made thicker: the facing down to its back still stops there
    qymcad_harness::run_on(&mut driver, RunOn { aim: &back, command: code!("face"), ends: RunEnds::Applied })
        .expect("the facing");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    thickness_typed(&mut driver, "5");
    driver.escape().expect("the window closed");
    let section = cam_section(&driver);
    let kind = &section.operations().next().expect("the facing").op.kind;
    let reached = bottom_from_below(kind, kind.cut().expect("a cut").heights.bottom.offset.mm);
    let span = held(&section).extent.expect("the sheet measured");
    assert!(
        (span.max.z - span.min.z - 5.0).abs() < 1e-6 && (reached - span.min.z).abs() < 1e-6,
        "the facing of a sheet made 5 mm thick stops at {reached}, the sheet spans {span:?}"
    );
    driver.quit();
}

/// A SKETCH CLICKED WITH THE TOOL IN HAND MEANS ITS SHEET: nothing selected, "Set up" taken and the row of the sketch
/// clicked under its part in the plan - the sheet is the part picked, and Enter makes the setup; the row clicked again
/// takes it out.
#[test]
fn the_row_of_the_sketch_clicked_with_set_up_in_hand_picks_its_sheet() {
    let mut driver = drawn("machining-sheet-row-clicked");
    brought(&mut driver);
    driver.clear_selection().expect("nothing selected");
    part_row_opened(&mut driver);
    let row = driver.widget(&sketch_row(&driver)).and_then(|node| node.bounds).expect("the row of the sketch");
    let sketch = row.center();
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("the command run");
    driver.settle().expect("settled");
    let sheet_part = cam_section(&driver).parts().next().expect("the sheet").id;
    for picked in [1, 0, 1] {
        driver.click(sketch).expect("the row of the sketch clicked");
        driver.settle().expect("settled");
        let held =
            driver.harness().held(|held| held.state.values(&SlotKey::of(code!("parts"))).to_vec()).expect("in hand");
        assert_eq!(held.len(), picked, "the row clicked leaves {held:?}");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let section = cam_section(&driver);
    let parts: Vec<_> = section.setups().flat_map(|entry| entry.setup.parts.clone()).collect();
    assert_eq!(parts, vec![sheet_part], "the setup is not of the sheet");
    driver.quit();
}

/// A SHEET WHOSE SKETCH CUTS IT NO LONGER SAYS WHICH: a side of the outline and the circle deleted, the sheet is told
/// cut by nothing closed; the sketch deleted, told gone; undone, told nothing. Saved and opened, the sheet stands as it
/// was.
#[test]
fn a_sheet_says_its_sketch_opened_or_deleted_and_survives_a_file() {
    let mut driver = drawn("machining-sheet-lost");
    brought(&mut driver);
    let before = held(&cam_section(&driver));
    let saved = driver.home().file("sheet.qcad");
    driver.save_as(&saved).expect("saved");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    driver.open(&saved).expect("opened");
    driver.settle().expect("settled");
    assert_eq!(held(&cam_section(&driver)), before, "saved and opened, the sheet is another");
    let sketch = AnyId::Sketch(last_sketch(&driver));
    let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), sketch)).expect("it runs");
    let told = |driver: &Driver, key| driver.harness().say(&Phrase::new(key).with("name", Arg::from(name.clone())));
    press_machining(&mut driver);
    driver.open_row(sketch).expect("the sketch opened");
    driver.settle().expect("settled");
    for on in [Point2 { x: 30.0, y: 0.0 }, Point2 { x: 15.0, y: 28.0 }] {
        driver.click_aim(&Aim::OnCurve(on)).expect("the curve clicked");
        driver.key(egui::Key::Delete).expect("the curve deleted");
        driver.settle().expect("settled");
    }
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    let open = told(&driver, key!("cam-sheet-open-notice"));
    let gone = told(&driver, key!("cam-part-source-gone-notice"));
    let row = sheet_row(&driver, 3.0);
    press_machining(&mut driver);
    assert!(row_marked(&mut driver, &MarkAsked { row: &row, says: &open }), "the outline opened is not said");
    press_machining(&mut driver);
    driver.select_row(sketch).expect("the sketch selected");
    driver.key(egui::Key::Delete).expect("the sketch deleted");
    if driver.widget(&driver.say(key!("confirm-yes"))).is_some() {
        driver.press(key!("confirm-yes")).expect("the delete confirmed");
    }
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    assert!(row_marked(&mut driver, &MarkAsked { row: &row, says: &gone }), "the sketch deleted is not said");
    driver.quit();
}

/// The two sketches of a part, a sheet brought in of each.
struct TwoSheets {
    first: Id<SketchRec>,
    second: Id<SketchRec>,
}

/// A second sketch drawn beside the one of [`drawn`], a rectangle from (80, 0) to (120, 40), and the sheets of both
/// brought in, each 3 mm thick; the window closed.
fn two_sheets(driver: &mut Driver) -> TwoSheets {
    let first = last_sketch(driver);
    press_machining(driver);
    qymcad_harness::sketch_on(driver, qymcad_harness::plane_xy()).expect("a second sketch");
    let corners = qymcad_harness::Corners { from: Point2 { x: 80.0, y: 0.0 }, to: Point2 { x: 120.0, y: 40.0 } };
    qymcad_harness::rectangle(driver, corners).expect("its rectangle");
    driver.finish_open().expect("finished");
    driver.settle().expect("the rebuild lands");
    let second = last_sketch(driver);
    qymcad_harness::select_rows(driver, &[AnyId::Sketch(first), AnyId::Sketch(second)]).expect("both selected");
    press_machining(driver);
    bring_in(driver);
    driver.press(key!("cam-import-take")).expect("both brought in");
    driver.settle().expect("settled");
    driver.escape().expect("the window closed");
    TwoSheets { first, second }
}

/// TWO SHEETS OF ONE PART ARE TOLD APART: the sheet of each sketch of a part brought in, the second set up - a contour
/// of the first sketch is of the first sheet, not of the one the setup holds, and "Set up" on it takes the first.
#[test]
fn a_contour_of_a_sketch_is_of_its_own_sheet_and_not_of_the_other_one_set_up() {
    let mut driver = drawn("machining-sheet-two");
    let TwoSheets { first, second } = two_sheets(&mut driver);
    let section = cam_section(&driver);
    let sheet = |sketch| section.part_of(qymcad_cam::SourceOf::Sketch(sketch)).expect("its sheet");
    let on = |x: f64| Aim::Face(Point3 { x, y: 35.0, z: 0.0 });
    for (aim, own) in [(on(85.0), sheet(second)), (on(5.0), sheet(first))] {
        qymcad_harness::run_on(&mut driver, RunOn { aim: &aim, command: code!("setup"), ends: RunEnds::Applied })
            .expect("the setup");
        let parts = cam_section(&driver).active_setup().expect("a setup").setup.parts.clone();
        assert_eq!(parts, vec![own], "the setup is of another sheet");
    }
    driver.quit();
}

/// TWO SHEETS OF TWO THICKNESSES LIE ON THE TABLE WITH THEIR TOPS AT TWO HEIGHTS: sheets 3 mm and 8 mm thick set up
/// together - a pocket over both goes halfway through each, 1.5 mm and 4 mm under their tops, said before Enter; it
/// reopens with no depth typed; at a depth of 6 mm typed both are cleared to one level.
#[test]
fn a_pocket_over_two_sheets_of_two_thicknesses_goes_halfway_through_each_and_to_one_level_at_a_depth_typed() {
    let mut driver = drawn("machining-sheet-two-pocket");
    two_sheets(&mut driver);
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    thickness_typed(&mut driver, "8");
    driver.escape().expect("the window closed");
    // each top where its sheet lies on the table: the one made thicker stands higher
    let top_at = |x: f64| {
        let section = cam_section(&driver);
        let span = section.parts().map(|entry| entry.part.extent).find(|span| span.min.x <= x && x <= span.max.x);
        span.expect("a sheet under the place").max.z
    };
    let (thin_top, thick_top) = (top_at(5.0), top_at(85.0));
    assert!((thick_top - thin_top - 5.0).abs() < 1e-6, "GUARD: the tops stand at {thin_top} and {thick_top}");
    let both = [(5.0, thin_top), (85.0, thick_top)].map(|(x, z)| Aim::Face(Point3 { x, y: 35.0, z }));
    for command in [code!("setup"), code!("pocket")] {
        crate::machining_contour::select_all(&mut driver, &both);
        driver.run_named(qymcad::harness::MACHINING, command.clone()).expect("the command run");
        driver.settle().expect("settled");
        if command == code!("pocket") {
            let own = driver.say(key!("cam-pocket-own-bottoms"));
            assert!(crate::machining::says(&driver, &own), "a bottom of its own for each sheet is not said");
        }
        crate::machining::enter(&mut driver);
    }
    let made = pocket_kept(&driver);
    assert_eq!(made.bottoms.len(), 2, "a bottom to each sheet");
    let LowestOf { thin, thick } = lowest_of_both(&driver);
    assert!((thin - thin_top + 1.5).abs() < 1e-6, "the thin sheet is cleared to {thin}, its top at {thin_top}");
    assert!((thick - thick_top + 4.0).abs() < 1e-6, "the thick sheet is cleared to {thick}, its top at {thick_top}");
    crate::machining::reopened(&mut driver, key!("cam-plan-pocket-row"));
    crate::machining::enter(&mut driver);
    assert_eq!(pocket_kept(&driver).bottoms, made.bottoms, "reopened and entered, its bottoms are others");
    crate::machining::reopened(&mut driver, key!("cam-plan-pocket-row"));
    let levelled = driver.say(key!("cam-pocket-levelled"));
    assert!(!crate::machining::says(&driver, &levelled), "bottoms kept as they are are told levelled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("depth")), "6").expect("the depth typed");
    driver.settle().expect("settled");
    assert!(crate::machining::says(&driver, &levelled), "the bottoms brought to one level are not told");
    crate::machining::enter(&mut driver);
    let LowestOf { thin, thick } = lowest_of_both(&driver);
    driver.quit();
    assert!((thin - thick).abs() < 1e-6, "at a depth typed the sheets are cleared to {thin} and {thick}");
}

/// The one pocket the section holds.
fn pocket_kept(driver: &Driver) -> qymcad_cam::PocketRecord {
    let pockets = crate::machining::cam_operations(driver, |kind| {
        if let OperationKind::Pocket(one) = kind { Some(one.clone()) } else { None }
    });
    crate::machining::the_one(pockets)
}

/// The lowest the cutter goes over each of two sheets, in the world.
struct LowestOf {
    thin: f64,
    thick: f64,
}

/// The lowest the cutter goes over the first and over the second of the sheets of [`two_sheets`], the second the
/// thicker.
fn lowest_of_both(driver: &Driver) -> LowestOf {
    let section = cam_section(driver);
    let entry = section.operations().next().expect("the operation");
    let runs = crate::machining::path_in_world(&section, entry).into_iter();
    let cut = runs.filter(|run| run.kind == qymcad_toolpath::RunKind::Cut);
    let cuts: Vec<Point3> = cut.flat_map(|run| run.points).collect();
    let lowest =
        |second: bool| cuts.iter().filter(|p| (p.x > 70.0) == second).map(|p| p.z).fold(f64::INFINITY, f64::min);
    LowestOf { thin: lowest(false), thick: lowest(true) }
}

/// A SHEET BROUGHT IN IS NOT MEASURED AGAIN BY A STEP THAT LEAVES ITS SKETCH ALONE: a body built of the sketch passes
/// every rebuild with no sheet measured, its print alone read.
#[test]
fn a_step_that_leaves_the_sketch_alone_measures_no_sheet() {
    let mut driver = drawn("machining-sheet-measured");
    let at_first = done_here();
    brought(&mut driver);
    let measured = done_here().since(at_first).of(WorkKind::SheetMeasured);
    press_machining(&mut driver);
    let before = done_here();
    qymcad_harness::extrude(&mut driver, 10.0).expect("a body built of the sketch");
    driver.settle().expect("the rebuild lands");
    let again = done_here().since(before).of(WorkKind::SheetMeasured);
    driver.quit();
    assert!(measured > 0, "GUARD: the sheet brought in is not counted");
    assert_eq!(again, 0, "the sheet is measured by a step that leaves its sketch alone");
}

/// A SHEET WHOSE PART WAS TURNED IN THE CAD IS MARKED AND BROUGHT IN AGAIN TURNED, from the click: a part of an
/// assembly holding a sketch alone, 60 x 40, its sheet brought in; the part turned 90 about Z by the button of its
/// card - the row of the sheet says it changed, "Bring in again" lays it 40 x 60, and the mark is gone. A turn leaves
/// the sketch as it was in its part, so nothing but the place of the part tells it.
#[test]
fn a_sheet_whose_part_was_turned_in_the_cad_is_marked_and_brought_in_again_turned() {
    let mut driver = crate::start("machining-sheet-turned");
    driver.new_document(qymcad_harness::NewDoc::Assembly).expect("a new assembly");
    driver.run_named("assembly", code!("new-part")).expect("a new part");
    qymcad_harness::sketch_on(&mut driver, qymcad_harness::plane_xy()).expect("a sketch");
    let corners = qymcad_harness::Corners { from: Point2::ORIGIN, to: Point2 { x: 60.0, y: 40.0 } };
    qymcad_harness::rectangle(&mut driver, corners).expect("the rectangle");
    driver.finish_open().expect("the sketch finished");
    driver.finish_open().expect("the part left");
    let part = driver.last_component().expect("the part");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    brought(&mut driver);
    let row = sheet_row(&driver, 3.0);
    let sketch = AnyId::Sketch(last_sketch(&driver));
    let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), sketch)).expect("it runs");
    let changed = Phrase::new(key!("cam-part-changed-notice")).with("name", Arg::from(name));
    let says = driver.harness().say(&changed);
    let asked = MarkAsked { row: &row, says: &says };
    let before = held(&cam_section(&driver)).extent.expect("the sheet measured");
    let marked_before = row_marked(&mut driver, &asked);
    press_machining(&mut driver);
    driver.select_row(part).expect("the row of the part");
    let turn = driver.say(key!("comp-rotation"));
    let about_z = format!("{}{}", egui_phosphor::regular::ARROW_CLOCKWISE, driver.say(qymcad_doc::Axis3::Z.word()));
    driver.fill_field(&qymcad_harness::Entry { caption: &turn, text: "90" }).expect("the angle typed");
    driver.enter().expect("Enter");
    driver.press_words(&about_z).expect("turned about Z");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    let marked = row_marked(&mut driver, &asked);
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    driver.press(key!("cam-import-again")).expect("brought in again");
    driver.settle().expect("settled");
    driver.escape().expect("the window closed");
    let after = held(&cam_section(&driver)).extent.expect("the sheet measured");
    let marked_after = row_marked(&mut driver, &asked);
    driver.quit();
    let sized = |span: Span3, x: f64, y: f64| {
        let size = span.max - span.min;
        (size.x - x).abs() < 1e-6 && (size.y - y).abs() < 1e-6
    };
    assert!(sized(before, 60.0, 40.0) && !marked_before, "GUARD: the sheet lay 60 x 40, not marked: {before:?}");
    assert!(marked, "the sheet of a part turned in the CAD is not marked");
    assert!(sized(after, 40.0, 60.0), "brought in again the sheet lies {after:?}, not turned");
    assert!(!marked_after, "brought in again it is marked still");
}

#[test]
fn a_changed_sketch_marks_its_sheet_until_it_is_brought_in_again_and_a_body_built_of_it_does_not() {
    let mut driver = drawn("machining-sheet-changed");
    brought(&mut driver);
    let row = sheet_row(&driver, 3.0);
    let notice = |driver: &Driver| {
        let sketch = AnyId::Sketch(last_sketch(driver));
        let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), sketch)).expect("it runs");
        driver.harness().say(&Phrase::new(key!("cam-part-changed-notice")).with("name", Arg::from(name)))
    };
    let says_changed = notice(&driver);
    assert!(!row_marked(&mut driver, &MarkAsked { row: &row, says: &says_changed }), "GUARD: marked as it came in");
    press_machining(&mut driver);
    qymcad_harness::extrude(&mut driver, 10.0).expect("a body built of the sketch");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    assert!(!row_marked(&mut driver, &MarkAsked { row: &row, says: &says_changed }), "marked by the body built of it");
    let before = volume(&mut driver);
    press_machining(&mut driver);
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("settled");
    qymcad_harness::circle(&mut driver, Point2 { x: 52.0, y: 32.0 }, 4.0).expect("a hole more");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    assert!(row_marked(&mut driver, &MarkAsked { row: &row, says: &says_changed }), "the sheet changed is not marked");
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    driver.press(key!("cam-import-again")).expect("brought in again");
    driver.settle().expect("settled");
    // the thickness typed on a sheet brought in brings it in again as thick
    thickness_typed(&mut driver, "6");
    assert_eq!(held(&cam_section(&driver)).thickness, Some(6.0), "the sheet keeps its thickness");
    driver.escape().expect("the window closed");
    let after = volume(&mut driver);
    let wanted = (area() - std::f64::consts::PI * 16.0) * 6.0;
    assert!((after / wanted - 1.0).abs() < 0.005, "the sheet holds {after} mm^3 after {before}, not {wanted}");
    let row = sheet_row(&driver, 6.0);
    assert!(!row_marked(&mut driver, &MarkAsked { row: &row, says: &says_changed }), "brought in again it is marked");
    driver.quit();
}

/// The lines drawn by their points alone over the box `within`.
fn drawn_lines(driver: &Driver, within: egui::Rect) -> usize {
    let shapes = &driver.harness().seen().shapes;
    let line = |shape: &egui::Shape| matches!(shape, egui::Shape::Path(path) if path.points.len() > 2);
    shapes
        .iter()
        .filter(|clipped| line(&clipped.shape) && within.contains_rect(clipped.shape.visual_bounding_rect()))
        .count()
}

/// How far under the top of the window the picture beside the tree begins, points: its title and the line of the search
/// stand over it.
const OVER_PICTURE: f32 = 70.0;

/// THE WINDOW SHOWS THE OUTLINE OF A SHEET: the row of the sketch picked in the window, its two contours - the
/// rectangle and the circle, the letters left out - are drawn on the row and once more, large, beside the tree.
#[test]
fn the_window_shows_the_outlines_of_a_sheet_on_its_row_and_beside_the_tree() {
    let mut driver = drawn("machining-sheet-picture");
    bring_in(&mut driver);
    let name = sketch_row(&driver);
    let row = place(&driver, &name).expect("the row of the sketch");
    let line = egui::Rect::from_min_max(egui::pos2(0.0, row.top() - 10.0), egui::pos2(row.left(), row.bottom() + 10.0));
    let small = drawn_lines(&driver, line);
    driver.click(row.center()).expect("the row picked");
    driver.settle().expect("settled");
    let title = driver.say(key!("cam-import-title"));
    let window = driver.window(&title).expect("the window");
    // under the title of the window and over the name of the sketch written below its picture
    let named =
        driver.widgets(&name).into_iter().filter_map(|node| node.bounds).filter(|rect| rect.left() > row.right());
    let under = named.map(|rect| rect.top()).fold(window.bottom(), f32::min);
    let beside = egui::Rect::from_min_max(
        egui::pos2(row.right(), window.top() + OVER_PICTURE),
        egui::pos2(window.right(), under),
    );
    let large = drawn_lines(&driver, beside);
    driver.quit();
    assert_eq!(small, 2, "the row does not show the two outlines of the sheet");
    assert_eq!(large, 2, "the picture beside the tree does not show the two outlines of the sheet");
}
