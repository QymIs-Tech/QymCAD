//! THE TOOL "PATTERN", from the click: the row of a contour selected in the plan, "Pattern" taken - the contour in
//! hand at once; "In a row" chosen, 3 typed as the count and a step typed - the path is drawn at every copy before
//! Enter, more of it than the contour alone; Enter keeps the copies on the contour as one step, which undo takes back
//! and redo lays again. The centre of copies laid round one is clicked on the rim of a hole, the points of copies on a
//! sketch. "Pattern" taken on operations cut at copies shows those copies. A count below two is refused in words and
//! Enter changes nothing.

use qymcad_cam::OpCopies;
use qymcad_doc::{AnyId, PatternNumbers, RowNumbers};
use qymcad_harness::{
    Driver, Fixture, LONE_SPOT, RunEnds, RunOn, SPOT_CIRCLE, SPOT_RADIUS, plan_row_words, press_machining,
};
use qymcad_math::{Angle, Point2, Point3, Vec2, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, cut_pixels, enter};
use crate::machining_engrave::{MarkAsked, last_sketch, row_marked};
use crate::machining_sketch::{part_row_opened, sketch_row};

/// The most copies the law of the copies takes, as its words say it (`MOST_COPIES` of `qymcad-cam`'s `copies.rs`).
const MOST_COPIES: u32 = 2_000;
/// The step of the copies along X typed, mm: past the 40 the block is wide, so no copy of the path lies on another.
const STEP_X: f64 = 45.0;
/// The cut pixels each more copy adds before Enter, in tenths of the one contour, at least: the ends of a copy are seen
/// at another slant than those of the contour - 5 tenths is asked of each.
const MORE_TENTHS: usize = 5;
/// The lines the wheel is turned to zoom out before the path is measured: the view the Machining opens on is framed on
/// the block, and the third copy, 90 mm along X, stood past its edge; 4 lines still left it half cut off.
const ZOOMED_OUT: f32 = -10.0;

/// The copies every operation of the section is cut at, in the order of the plan.
fn copies(driver: &Driver) -> Vec<OpCopies> {
    cam_section(driver).operations().map(|entry| entry.op.copies.clone()).collect()
}

/// "In a row" chosen on the bar, `count` and the step along X typed.
fn in_a_row(driver: &mut Driver, count: &str) {
    let row = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("row")) };
    driver.set_mode(&row).expect("In a row");
    driver.type_field(&FieldKey::of(code!("count")), count).expect("the count typed");
    driver.type_field(&FieldKey::of(code!("step-x")), &format!("{STEP_X}")).expect("the step typed");
    driver.type_field(&FieldKey::of(code!("step-y")), "0").expect("the step along Y typed");
    driver.settle().expect("the program comes to rest");
}

/// THE CONTOUR CUT AT THREE COPIES IN A ROW: before the tool the path shows once; in hand with 2 and then 3 typed each
/// more copy adds at least [`MORE_TENTHS`] tenths of the one contour, the section still unchanged; Enter is one step -
/// the contour is cut at three copies a step apart along X; undo takes the copies off, redo lays them again.
#[test]
fn a_contour_patterned_three_times_in_a_row_is_drawn_three_times_and_kept_as_one_step() {
    let mut driver = crate::contour_on_the_block("machining-pattern");
    driver.clear_selection().expect("nothing selected");
    // the view the Machining opens on is framed on the block: zoomed out, as a person does, so every copy is in it
    let origin = driver.on_screen(Point3::ORIGIN).expect("the origin on screen");
    driver.wheel(origin, ZOOMED_OUT).expect("zoomed out");
    let once = cut_pixels(&mut driver);
    assert!(once > 0, "GUARD: the path of the contour is drawn");
    contour_taken(&mut driver, 1);
    assert_eq!(copies(&driver), vec![OpCopies::One], "GUARD: the contour is cut once");
    in_a_row(&mut driver, "2");
    let twice = cut_pixels(&mut driver);
    in_a_row(&mut driver, "3");
    let thrice = cut_pixels(&mut driver);
    let more = once * MORE_TENTHS;
    assert!(twice * 10 >= once * 10 + more, "the second copy is not drawn before Enter: {twice} pixels against {once}");
    assert!(
        thrice * 10 >= twice * 10 + more,
        "the third copy is not drawn before Enter: {thrice} pixels against {twice}"
    );
    assert_eq!(copies(&driver), vec![OpCopies::One], "the preview changed the section");

    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the copies are not one step");
    let three = OpCopies::Laid(PatternNumbers::Linear {
        first: RowNumbers { count: 3, step: Vec2 { x: STEP_X, y: 0.0 } },
        second: None,
    });
    assert_eq!(copies(&driver), vec![three.clone()], "the contour is not cut at three copies in a row");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(copies(&driver), vec![OpCopies::One], "undo does not take the copies off");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(copies(&driver), vec![three], "redo does not lay the copies again");
    driver.quit();
}

/// A COUNT BELOW TWO IS NO PATTERN: 1 typed - the law of the copies is said on the bar; Enter writes no step and the
/// contour is still cut once.
#[test]
fn a_pattern_of_one_copy_is_refused_in_words_and_enter_changes_nothing() {
    let mut driver = crate::contour_on_the_block("machining-pattern-one");
    driver.clear_selection().expect("nothing selected");
    contour_taken(&mut driver, 1);
    in_a_row(&mut driver, "1");
    let law = Phrase::new(key!("cam-copies-bad")).with("most", Arg::count(MOST_COPIES));
    let law = driver.harness().say(&law);
    assert!(!driver.widgets(&law).is_empty(), "the law of the copies is not said: `{law}`");
    let steps = crate::undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), steps, "a refused pattern wrote a step");
    assert_eq!(copies(&driver), vec![OpCopies::One], "a refused pattern changed the contour");
    driver.quit();
}

/// THE CENTRE OF COPIES LAID ROUND IS CLICKED: a contour of the top of the block with a hole 20 across at (20, 15),
/// "Round a centre" chosen, the rim of the hole clicked - the fields hold the middle of the hole in the axes of the
/// setup, not the point of the rim clicked, and the operation stays picked; a point of the top clicked then moves the
/// centre there; the rim again and Enter, and the copies go round the hole.
#[test]
fn the_rim_of_a_hole_clicked_puts_the_centre_of_copies_laid_round_at_the_middle_of_the_hole() {
    let mut driver = crate::start("machining-pattern-centre");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let height = qymcad_tool::kit::BLOCK.height;
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: height });
    let contour = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, contour).expect("the contour applied");
    let section = cam_section(&driver);
    let setup = section.operations().next().map(|entry| entry.op.setup).expect("the contour");
    let laid = section.setup(setup).and_then(|setup| section.measured(setup).ok()).expect("the setup measured");
    let in_setup = |x, y| laid.in_setup(Point3 { x, y, z: height }).flat();
    let middle = in_setup(20.0, 15.0);
    contour_taken(&mut driver, 1);
    let turn = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("turn")) };
    driver.set_mode(&turn).expect("Round a centre");
    driver.settle().expect("the program comes to rest");
    let centre = |driver: &Driver| Point2 {
        x: crate::number_in_hand(driver, code!("centre-x")).expect("the centre along X"),
        y: crate::number_in_hand(driver, code!("centre-y")).expect("the centre along Y"),
    };
    let near = |a: Point2, b: Point2| a.distance(b) <= tol::SAME_POINT.mm;
    assert!(!near(centre(&driver), middle), "GUARD: the centre stands at the hole before the click");
    let rim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: height });
    let mut clicked = |aim: &Aim| {
        driver.click_aim(aim).expect("the centre clicked");
        driver.settle().expect("the program comes to rest");
        assert_eq!(driver.held_count("operation"), 1, "the click on the centre let the operation go");
        centre(&driver)
    };
    let at = clicked(&rim);
    assert!(near(at, middle), "the rim gives {at:?}, not the middle of the hole {middle:?}");
    // a pixel of the view is coarser than a point: the click on the top is told from the hole by a millimetre
    let at = clicked(&top);
    assert!(at.distance(in_setup(5.0, 5.0)) <= 1.0, "a point of the top gives {at:?}");
    clicked(&rim);
    enter(&mut driver);
    let copies = copies(&driver);
    let [OpCopies::Laid(PatternNumbers::Circular { centre, .. })] = copies.as_slice() else {
        panic!("the contour is not cut at copies laid round: {copies:?}")
    };
    assert!(near(*centre, middle), "the copies go round {centre:?}, not the hole at {middle:?}");
    driver.quit();
}

/// The block with a circle and a lone point drawn on its top, on its setup, with a contour of the top.
fn contour_over_spots(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::SpottedBlockOnSetup.build(&mut driver).expect("the block with a sketch of a circle and a point");
    let top = Aim::Face(Point3 { x: 35.0, y: 25.0, z: qymcad_tool::kit::BLOCK.height });
    let contour = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, contour).expect("the contour applied");
    driver
}

/// "At points of a sketch" chosen on the bar.
fn at_points(driver: &mut Driver) {
    let points = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("points")) };
    driver.set_mode(&points).expect("At points of a sketch");
    driver.settle().expect("the program comes to rest");
}

/// How far each copy of the first operation stands from the original, its copies laid at points.
fn shifts(driver: &Driver) -> Vec<Vec2> {
    match copies(driver).into_iter().next() {
        Some(OpCopies::AtPoints(points)) => points.shifts,
        other @ (Some(OpCopies::One | OpCopies::Laid(_)) | None) => panic!("not laid at points: {other:?}"),
    }
}

/// The steps `wanted` between places of the sketch, whose axes are those of the setup, are those the copies are laid
/// by.
fn stand_at(driver: &Driver, wanted: &[Vec2]) {
    let found = shifts(driver);
    let near = found.iter().zip(wanted).all(|(found, wanted)| (*found - *wanted).length() <= tol::SAME_POINT.mm);
    assert!(near && found.len() == wanted.len(), "the copies stand at {found:?}, not at {wanted:?}");
}

/// A CONTOUR IS CUT AGAIN AT THE POINTS CLICKED: "At points of a sketch" chosen, Enter with nothing picked changes
/// nothing; the circle and then the lone point clicked, Enter - the original and one copy, as far from it as the point
/// stands from the middle of the circle; "Pattern" taken again shows the same kind with the two picked.
#[test]
fn a_contour_is_cut_again_at_the_circle_and_the_lone_point_clicked_and_shows_them_when_taken_again() {
    let mut driver = contour_over_spots("machining-pattern-points");
    contour_taken(&mut driver, 1);
    at_points(&mut driver);
    let steps = crate::undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), steps, "copies at no points wrote a step");
    let height = qymcad_tool::kit::BLOCK.height;
    let rim = Aim::Edge(Point3 { x: SPOT_CIRCLE.x, y: SPOT_CIRCLE.y + SPOT_RADIUS, z: height });
    let lone = Aim::Vertex(Point3 { x: LONE_SPOT.x, y: LONE_SPOT.y, z: height });
    for aim in [rim, lone] {
        driver.click_aim(&aim).expect("a place of the sketch clicked");
        driver.settle().expect("the program comes to rest");
    }
    assert_eq!(driver.held_count("operation"), 1, "the clicks on the sketch let the operation go");
    assert_eq!(driver.held_count("at"), 2, "the circle and the point are not both picked");
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the copies are not one step");
    stand_at(&driver, &[Vec2::default(), LONE_SPOT - SPOT_CIRCLE]);
    contour_taken(&mut driver, 1);
    let shown = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("copies"))).cloned()).flatten();
    assert_eq!(shown, Some(ChoiceKey::of(code!("points"))), "the kind of the copies laid is not chosen");
    assert_eq!(driver.held_count("at"), 2, "the points laid are not shown picked");
    driver.quit();
}

/// A POINT DRAWN IN THE CAD MARKS THE CONTOUR LAID AT THE WHOLE SKETCH: its row clicked, the contour is cut at the lone
/// point and at the circle; one more point drawn in the CAD - the row of the contour says the points moved; "Pattern"
/// and Enter lay it at the three, and the mark goes.
#[test]
fn a_point_drawn_in_a_sketch_marks_the_contour_laid_at_it_until_pattern_is_applied_again() {
    let mut driver = contour_over_spots("machining-pattern-points-changed");
    part_row_opened(&mut driver);
    let sketch = sketch_row(&driver);
    contour_taken(&mut driver, 1);
    at_points(&mut driver);
    driver.press_words(&sketch).expect("the row of the sketch clicked");
    driver.settle().expect("the program comes to rest");
    enter(&mut driver);
    let to_circle = SPOT_CIRCLE - LONE_SPOT;
    stand_at(&driver, &[Vec2::default(), to_circle]);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("the program comes to rest");
    let added = Point2 { x: 5.0, y: 25.0 };
    qymcad_harness::point(&mut driver, added).expect("a point drawn");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    let row = contour_row(&driver, 1);
    let says = driver.say(key!("cam-copies-changed"));
    assert!(row_marked(&mut driver, &MarkAsked { row: &row, says: &says }), "the row of the contour is not marked");
    contour_taken(&mut driver, 1);
    enter(&mut driver);
    stand_at(&driver, &[Vec2::default(), added - LONE_SPOT, to_circle]);
    driver.clear_selection().expect("nothing selected");
    let row = contour_row(&driver, 1);
    assert!(!row_marked(&mut driver, &MarkAsked { row: &row, says: &says }), "the mark stays");
    driver.quit();
}

/// TWO CONTOURS CUT BY WHOLE PARTS: both selected, "Pattern" in a row of 2 and "Whole parts" chosen, Enter - one step;
/// the setup is cut both contours at the first copy, then both at the second, and its program is four files, each
/// copy's named by it; "Pattern" taken on them again shows "Whole parts", and "Each operation" laid gives two files.
#[test]
fn two_contours_by_whole_parts_are_written_a_file_for_every_copy_of_each_one_part_after_another() {
    let mut driver = crate::contour_on_the_block("machining-pattern-whole");
    crate::applied_on_top(&mut driver, code!("contour"));
    driver.put_down().expect("nothing in hand");
    let files = |driver: &Driver| cam_section(driver).program_plans().into_iter().flat_map(|plan| plan.files).count();
    assert_eq!(files(&driver), 2, "GUARD: a file for each contour");
    let taken = |driver: &mut Driver| {
        driver.clear_selection().expect("nothing selected");
        let rows = [contour_row(driver, 1), contour_row(driver, 2)];
        let [first, second] = rows.map(|row| driver.place_of(&row).expect("the row of a contour"));
        driver.click(first).expect("the first row clicked");
        driver.click_holding(second, egui::Modifiers::SHIFT).expect("the second row clicked with Shift");
        driver.run_named(qymcad::harness::MACHINING, code!("pattern")).expect("Pattern taken");
        driver.settle().expect("the program comes to rest");
        assert_eq!(driver.held_count("operation"), 2, "both contours are not taken at once");
    };
    let order = |choice| ModeIs { group: ModeKey::of(code!("copies-order")), choice: ChoiceKey::of(choice) };
    taken(&mut driver);
    in_a_row(&mut driver, "2");
    driver.set_mode(&order(code!("whole"))).expect("Whole parts");
    driver.settle().expect("the program comes to rest");
    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the copies are not one step");
    let section = cam_section(&driver);
    let ids: Vec<qymcad_cam::OperationId> = section.operations().map(|entry| entry.id).collect();
    let setup = section.operations().next().map(|entry| entry.op.setup).expect("the contour");
    let cut =
        |operation: usize, copy| qymcad_cam::OpCut { operation: ids[operation], cut: qymcad_cam::CopyCut::At(copy) };
    assert_eq!(section.cuts_in(setup), vec![cut(0, 0), cut(1, 0), cut(0, 1), cut(1, 1)]);
    let written = crate::machining_programs::setup_written(&mut driver, 1);
    let names: Vec<String> = written.iter().filter_map(|path| path.file_name()?.to_str().map(str::to_owned)).collect();
    assert_eq!(names.len(), 4, "not a file for every copy of each: {names:?}");
    for (name, start) in names.iter().zip(["01", "02", "03", "04"]) {
        assert!(name.starts_with(start), "the files are not in the order cut: {names:?}");
    }
    let bytes: Vec<String> = written.iter().map(|path| std::fs::read_to_string(path).expect("a program")).collect();
    assert_ne!(bytes[0], bytes[2], "the second copy is cut where the first one is");
    taken(&mut driver);
    let shown = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("copies-order"))).cloned()).flatten();
    assert_eq!(shown, Some(ChoiceKey::of(code!("whole"))), "the order laid is not shown");
    driver.set_mode(&order(code!("each"))).expect("Each operation");
    driver.settle().expect("the program comes to rest");
    enter(&mut driver);
    assert_eq!(files(&driver), 2, "each operation at all its copies is not one file");
    driver.quit();
}

/// A number typed into a field of the tool.
struct Typed {
    field: qymcad_tool::Code,
    number: f64,
}

/// A kind of copies laid: its choice on the bar, what is typed, and the copies it makes.
struct Laid {
    kind: qymcad_tool::Code,
    typed: Vec<Typed>,
    copies: OpCopies,
}

/// Every kind of copies, its numbers unlike the first ones of the fields and unlike those of the other kinds.
fn every_kind() -> [Laid; 3] {
    let typed = |field, number| Typed { field, number };
    let row = |count, x, y| RowNumbers { count, step: Vec2 { x, y } };
    [
        Laid {
            kind: code!("row"),
            typed: vec![typed(code!("count"), 3.0), typed(code!("step-x"), 45.0), typed(code!("step-y"), 7.0)],
            copies: OpCopies::Laid(PatternNumbers::Linear { first: row(3, 45.0, 7.0), second: None }),
        },
        Laid {
            kind: code!("grid"),
            typed: vec![
                typed(code!("count"), 4.0),
                typed(code!("step-x"), 55.0),
                typed(code!("step-y"), 1.0),
                typed(code!("rows"), 5.0),
                typed(code!("row-step-x"), 2.0),
                typed(code!("row-step-y"), 42.0),
            ],
            copies: OpCopies::Laid(PatternNumbers::Linear {
                first: row(4, 55.0, 1.0),
                second: Some(row(5, 2.0, 42.0)),
            }),
        },
        Laid {
            kind: code!("turn"),
            typed: vec![
                typed(code!("count"), 6.0),
                typed(code!("angle"), 180.0),
                typed(code!("centre-x"), 90.0),
                typed(code!("centre-y"), 80.0),
            ],
            copies: OpCopies::Laid(PatternNumbers::Circular {
                centre: Point2 { x: 90.0, y: 80.0 },
                count: 6,
                total: Angle::degrees(180.0),
            }),
        },
    ]
}

/// The kind `laid` chosen on the bar and its numbers typed.
fn laid_typed(driver: &mut Driver, laid: &Laid) {
    let kind = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(laid.kind.clone()) };
    driver.set_mode(&kind).expect("the kind chosen");
    for typed in &laid.typed {
        driver.type_field(&FieldKey::of(typed.field.clone()), &format!("{}", typed.number)).expect("a number typed");
    }
    driver.settle().expect("the program comes to rest");
}

/// PATTERN TAKEN ON A CONTOUR CUT AT COPIES SHOWS THOSE COPIES, whatever was typed last: each kind laid on the first
/// contour, then the next kind laid on the second one, so the numbers typed last are another kind's; "Pattern" taken
/// on the first again shows its own kind and its own numbers, and Enter is refused as nothing changed.
#[test]
fn pattern_taken_on_a_contour_cut_at_copies_shows_its_copies_and_not_the_numbers_typed_last() {
    let mut driver = crate::contour_on_the_block("machining-pattern-again");
    crate::applied_on_top(&mut driver, code!("contour"));
    driver.put_down().expect("nothing in hand");
    let kinds = every_kind();
    for (at, laid) in kinds.iter().enumerate() {
        let other = &kinds[(at + 1) % kinds.len()];
        for one in [Asked { place: 1, laid }, Asked { place: 2, laid: other }] {
            contour_taken(&mut driver, one.place);
            laid_typed(&mut driver, one.laid);
            enter(&mut driver);
        }
        let kind = &laid.kind;
        assert_eq!(
            copies(&driver),
            vec![laid.copies.clone(), other.copies.clone()],
            "GUARD: {kind:?}: both contours laid"
        );
        contour_taken(&mut driver, 1);
        let shown = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("copies"))).cloned()).flatten();
        assert_eq!(shown, Some(ChoiceKey::of(kind.clone())), "the kind of the copies laid is not chosen");
        for typed in &laid.typed {
            let number = crate::number_in_hand(&driver, typed.field.clone());
            assert_eq!(number, Some(typed.number), "{kind:?}: {:?} is not the one laid", typed.field);
        }
        let steps = crate::undo_steps(&driver);
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        assert_eq!(crate::undo_steps(&driver), steps, "{kind:?}: the same copies laid again wrote a step");
        driver.put_down().expect("nothing in hand");
    }
    driver.quit();
}

/// The words of the row of the contour of the place `place` in the plan, from 1: its name, with the count of its copies
/// where it is cut at more than one.
fn contour_row(driver: &Driver, place: u32) -> String {
    let name = plan_row_words(driver, key!("cam-plan-contour-row"), place);
    let at = usize::try_from(place - 1).expect("a place");
    match copies(driver).get(at).map_or(1, OpCopies::count) {
        1 => name,
        count => {
            let said =
                Phrase::new(key!("cam-plan-row-copies")).with("name", Arg::Text(name)).with("count", Arg::count(count));
            driver.harness().say(&said)
        }
    }
}

/// THE ROW OF A CONTOUR CUT AT COPIES SAYS HOW MANY: three in a row laid, its row reads "Contour 1 (x3)" and no row
/// "Contour 1"; undo gives the bare name back.
#[test]
fn the_row_of_a_contour_cut_at_three_copies_says_how_many_and_undo_takes_it_off() {
    let mut driver = crate::contour_on_the_block("machining-pattern-row");
    let name = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    contour_taken(&mut driver, 1);
    in_a_row(&mut driver, "3");
    enter(&mut driver);
    driver.clear_selection().expect("nothing selected");
    let said = contour_row(&driver, 1);
    assert_ne!(said, name, "GUARD: the words of three copies are not the bare name");
    assert_eq!(driver.widgets(&said).len(), 1, "the row does not say its copies: `{said}`");
    assert!(driver.widgets(&name).is_empty(), "a row still says the bare name");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(driver.widgets(&said).is_empty(), "the copies are said of a contour cut once");
    assert_eq!(driver.widgets(&name).len(), 1, "the bare name is not given back");
    driver.quit();
}

/// A kind of copies asked of a contour.
struct Asked<'a> {
    /// The place of the contour in the plan, from 1.
    place: u32,
    laid: &'a Laid,
}

/// The contour of the place `place` alone selected by its row, and "Pattern" taken on it.
fn contour_taken(driver: &mut Driver, place: u32) {
    driver.clear_selection().expect("nothing selected");
    let row = contour_row(driver, place);
    driver.press_words(&row).expect("the row of the contour clicked");
    driver.settle().expect("the program comes to rest");
    driver.run_named(qymcad::harness::MACHINING, code!("pattern")).expect("Pattern taken");
    driver.settle().expect("the program comes to rest");
    assert_eq!(driver.held_count("operation"), 1, "the contour selected is not taken at once");
}
