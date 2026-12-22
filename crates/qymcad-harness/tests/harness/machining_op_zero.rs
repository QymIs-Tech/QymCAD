//! WHERE THE TOOL OF ONE OPERATION IS TOUCHED OFF, from the click: "Z zero" chosen in the box of the tool of the
//! operation, the face of the floor of a recess clicked in the view. Its program is counted from that floor and tells
//! to touch it, the next one tells to set the zero back; the sheet of the setup says the same; the operation reopened
//! stands on the face chosen, the next one starts as in the setup, and undo takes the choice back. A face still under
//! the material is told before Enter and on the row; the part brought in anew carries the face.

use qymcad_cam::OpZero;
use qymcad_harness::{Button, DragPath, Driver, RunEnds, RunOn};
use qymcad_math::{Point2, Point3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code, kit::BLOCK};
use qymcad_value::Code;

use crate::machining::{cam_section, enter, reopened_at, says};
use crate::machining_engrave::{MarkAsked, row_marked};
use crate::machining_entry::{Chosen, choose};
use crate::machining_flats::floor;
use crate::machining_margins::{GROWN, changed_and_brought_again, made_higher};
use crate::machining_programs::setup_written;
use crate::machining_setup_sheet::{pages_in, sheet_pressed};
use crate::machining_windows::{RECESS, windowed};

/// The far edge of the rim of the window through the block.
fn window() -> Aim {
    Aim::Edge(Point3 { x: 10.0, y: 22.0, z: BLOCK.height })
}

/// `command` run on `aim`, ending as `ends` says.
fn run(driver: &mut Driver, aim: &Aim, command: Code, ends: RunEnds) {
    qymcad_harness::run_on(driver, RunOn { aim, command, ends }).expect("the tool run");
}

/// The zero `choice` chosen in the box of the tool in hand.
fn zero(driver: &mut Driver, choice: Code) {
    choose(driver, Chosen { group: code!("op-zero"), choice });
}

/// How far to the right the box of the tool is dragged, points: off the part, inside the window.
const ASIDE: f32 = 330.0;

/// The face at `on` clicked with a tool in hand: the box of the tool, laid beside the first pick, may cover it, so it
/// is dragged aside first by a caption in it, as a person drags it.
fn face_clicked(driver: &mut Driver, on: Point3) {
    let caption = driver.say(key!("cam-cutter-diameter"));
    let from = driver.widget(&caption).and_then(|node| node.bounds).expect("a caption of the box").center();
    let to = from + egui::vec2(ASIDE, 0.0);
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the box dragged aside");
    driver.click_aim(&Aim::Face(on)).expect("the face clicked");
    driver.settle().expect("the program comes to rest");
}

/// "On a picked face" chosen and the floor of the recess clicked.
fn on_the_floor(driver: &mut Driver) {
    zero(driver, code!("on-face"));
    face_clicked(driver, floor());
}

/// Where each operation of the plan has its tool touched off.
fn zeros(driver: &Driver) -> Vec<OpZero> {
    cam_section(driver).operations().map(|entry| entry.op.zero).collect()
}

/// How high in its part the face a zero stands on lies.
fn height_of(zero: OpZero) -> Option<f64> {
    zero.face().map(|face| face.plane.origin.z)
}

/// How high the floor of the recess stands over the zero of its setup as set, mm.
fn level_of_the_floor(driver: &Driver) -> f64 {
    let section = cam_section(driver);
    let setup = section.setups().next().expect("the setup").setup;
    let zero = section.measured(setup).expect("measured").zero;
    let part = section.parts().next().expect("the part").part.placed;
    part.point(floor()).z - zero.z
}

/// The lowest Z the words of `program` go to.
fn lowest(program: &str) -> f64 {
    let words = program.split(|c: char| !(c.is_ascii_alphanumeric() || "-.".contains(c)));
    words.filter_map(|word| word.strip_prefix('Z')?.parse::<f64>().ok()).fold(f64::INFINITY, f64::min)
}

/// The recess cleared to its floor, the window cut from the floor touched, the window cut again as in the setup.
fn three_cuts(name: &str) -> Driver {
    let mut driver = windowed(name);
    run(&mut driver, &Aim::Face(floor()), code!("pocket"), RunEnds::Applied);
    run(&mut driver, &window(), code!("contour"), RunEnds::InHand);
    on_the_floor(&mut driver);
    let covered = driver.say(key!("cam-touch-face-covered"));
    assert!(!says(&driver, &covered), "the floor a pocket uncovered is told to be under material");
    enter(&mut driver);
    run(&mut driver, &window(), code!("contour"), RunEnds::Applied);
    driver
}

/// THE ZERO OF ONE OPERATION ON A FACE CLICKED, to the program and the sheet: the operation after it is set back.
/// Reported behaviour: the Z zero was chosen on the setup alone, and a new operation could not have one of its own.
#[test]
fn an_operation_touched_off_on_a_face_clicked_counts_from_it_and_the_next_one_tells_to_set_the_zero_back() {
    let mut driver = three_cuts("machining-op-zero");
    let made = zeros(&driver);
    assert_eq!(made.len(), 3, "{made:?}");
    assert_eq!((made[0], made[2]), (OpZero::AsSetup, OpZero::AsSetup), "a zero is taken over by another operation");
    let height = height_of(made[1]).expect("a face kept");
    assert!((height - (BLOCK.height - RECESS)).abs() <= tol::HELD.mm, "the face kept lies at {height}");

    let level = level_of_the_floor(&driver);
    let at_level = |key| Phrase::new(key).with("level", Arg::length(level));
    let touch = driver.harness().say(&at_level(key!("cam-touch-on-face")));
    let back = driver.say(key!("cam-touch-set-back"));
    let files = setup_written(&mut driver, 1);
    let folder = files.first().and_then(|file| file.parent()).expect("the folder of the programs").to_path_buf();
    let text: String = files.iter().map(|file| std::fs::read_to_string(file).expect("a program")).collect();
    // words too long for a line of the controller go on in the next comment
    let text = text.replace("\n; ", " ");
    let from = text.find(&touch).unwrap_or_else(|| panic!("no \"{touch}\" in\n{text}"));
    let to = text.find(&back).unwrap_or_else(|| panic!("no \"{back}\" in\n{text}"));
    assert!(from < to, "the zero is set back before it is moved");
    let foot = lowest(&text[from..to]);
    assert!((foot + BLOCK.height - RECESS).abs() < 1e-3, "the window is cut to Z {foot} from the floor");
    let as_set = lowest(&text[to..]);
    assert!((as_set - foot - level).abs() < 1e-3, "cut from the zero as set it goes to Z {as_set}, not {level} off");

    sheet_pressed(&mut driver);
    let page = pages_in(&folder).into_iter().next().expect("the sheet written");
    let page = std::fs::read_to_string(folder.join(page)).expect("the sheet");
    let on_sheet = at_level(key!("cam-sheet-touch-on-face")).with("number", Arg::count(2));
    let back_on_sheet = Phrase::new(key!("cam-sheet-touch-set-back")).with("number", Arg::count(3));
    for said in [on_sheet, back_on_sheet] {
        let said = driver.harness().say(&said);
        assert!(page.contains(&said), "no \"{said}\" on the sheet");
    }
    driver.quit();
}

/// THE CHOICE KEPT AND TAKEN BACK: reopened it is the face still, changed to the zero as set and undone it is the face
/// again, and the part grown and brought in anew has it on its floor there.
#[test]
fn the_face_of_the_zero_stands_when_reopened_is_undone_and_is_carried_by_the_part_brought_in_anew() {
    let mut driver = windowed("machining-op-zero-again");
    run(&mut driver, &Aim::Face(floor()), code!("pocket"), RunEnds::Applied);
    run(&mut driver, &window(), code!("contour"), RunEnds::InHand);
    on_the_floor(&mut driver);
    enter(&mut driver);
    let made = zeros(&driver);
    reopened_at(&mut driver, key!("cam-plan-contour-row"), 2);
    let ask = driver.say(key!("cam-op-zero-ask"));
    assert!(!says(&driver, &ask), "reopened, the tool asks for the face it was made on");
    enter(&mut driver);
    assert_eq!(zeros(&driver), made, "reopened and entered it is another zero");
    reopened_at(&mut driver, key!("cam-plan-contour-row"), 2);
    zero(&mut driver, code!("as-set"));
    enter(&mut driver);
    assert_eq!(zeros(&driver)[1], OpZero::AsSet, "the zero as set is not kept");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(zeros(&driver), made, "undo does not bring the face back");
    changed_and_brought_again(&mut driver, made_higher);
    let height = height_of(zeros(&driver)[1]).expect("the face carried");
    assert!((height - (GROWN - RECESS)).abs() <= tol::HELD.mm, "the face carried lies at {height}");
    driver.quit();
}

/// THE FACE CARRIED ALONE: the line of a sketch engraved, its tool touched off on the top of the block; a second line
/// drawn on in the sketch and the block made higher, the part brought in anew - the face is the top of the block grown,
/// and the engraving runs along the one line it was asked: the change of the sketch waits to be taken by the person.
#[test]
fn a_part_brought_in_anew_carries_the_face_and_leaves_a_changed_sketch_to_the_person() {
    let mut driver = crate::start("machining-op-zero-sketch");
    qymcad_harness::Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let line = Point3 { x: 15.0, y: 5.0, z: BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("the line clicked");
    zero(&mut driver, code!("on-face"));
    face_clicked(&mut driver, Point3 { x: 8.0, y: 22.0, z: BLOCK.height });
    enter(&mut driver);
    let lines = |driver: &Driver| {
        crate::machining::cam_operations::<usize>(driver, |kind| {
            Some(kind.curves().first()?.runs.iter().map(|run| run.curves.len()).sum())
        })
    };
    let before = lines(&driver);
    changed_and_brought_again(&mut driver, |driver| {
        let sketch = crate::machining_engrave::last_sketch(driver);
        driver.open_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch opened");
        driver.settle().expect("the program comes to rest");
        qymcad_harness::lines(driver, &[Point2 { x: 25.0, y: 5.0 }, Point2 { x: 25.0, y: 15.0 }]).expect("drawn");
        driver.finish_open().expect("the sketch finished");
        made_higher(driver);
    });
    let height = height_of(zeros(&driver)[0]).expect("the face carried");
    assert!((height - GROWN).abs() <= tol::HELD.mm, "the face carried lies at {height}");
    assert_eq!((before, lines(&driver)), (vec![1], vec![1]), "the engraving follows a sketch changed unasked");
    driver.quit();
}

/// A FACE THAT CANNOT BE TOUCHED YET: none clicked, Enter makes nothing and says what to click; the floor clicked with
/// nothing cutting down to it is told before Enter and on the row of the operation.
#[test]
fn a_face_not_clicked_makes_nothing_and_one_still_under_material_is_told_before_enter_and_on_its_row() {
    let mut driver = windowed("machining-op-zero-covered");
    run(&mut driver, &window(), code!("contour"), RunEnds::InHand);
    zero(&mut driver, code!("on-face"));
    enter(&mut driver);
    assert!(zeros(&driver).is_empty(), "an operation is made with no face clicked");
    let ask = driver.say(key!("cam-op-zero-ask"));
    assert!(says(&driver, &ask), "nothing asks for the face");
    face_clicked(&mut driver, floor());
    let covered = driver.say(key!("cam-touch-face-covered"));
    assert!(says(&driver, &covered), "a floor under material is not told before Enter");
    enter(&mut driver);
    assert!(height_of(zeros(&driver)[0]).is_some(), "a warning keeps the operation from being made");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.put_down().expect("nothing in hand");
    let asked = MarkAsked { row: &row, says: &covered };
    assert!(row_marked(&mut driver, &asked), "the row does not tell of the floor under material");
    driver.quit();
}
