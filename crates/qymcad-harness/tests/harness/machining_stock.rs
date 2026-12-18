//! THE KINDS OF STOCK OF THE TOOL "SET UP", from the click: the setup of the block made round its part, reopened from
//! its row and turned into a box of its own sizes, then into a round bar of its own diameter - each one step, each laid
//! as asked and drawn otherwise in the view; undone twice the stock is round the part again and the view as it was. A
//! second setup takes the rest of the first as its stock.

use qymcad_cam::{BarAxis, BarSizes, RestStock, SetupLaid, Stock, StockForm};
use qymcad_harness::{Against, Driver, Fixture, RunEnds, RunOn};
use qymcad_math::{Point3, tol};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, enter, reopened};

/// The sizes of the box of its own typed, mm: larger than the block (40 x 30 x 10) every way.
const BOX: Point3 = Point3 { x: 60.0, y: 50.0, z: 20.0 };
/// How far the bottom of the block stands over the bottom of the box, mm.
const UNDER: f64 = 5.0;
/// The diameter of the bar of its own typed, mm: wider than the diagonal of the block (50).
const BAR: f64 = 70.0;

/// The stock of a setup and how it is laid.
#[derive(Clone, Copy, Debug)]
struct Stood {
    stock: Stock,
    laid: SetupLaid,
}

/// The stock of the setup standing `place`-th from 0, and how it is laid.
fn stock_of(driver: &Driver, place: usize) -> Stood {
    let section = cam_section(driver);
    let setup = section.setups().nth(place).expect("the setup").setup.clone();
    let laid = section.measured(&setup).expect("the setup measures");
    Stood { stock: setup.stock, laid }
}

/// The size of the box of a stock laid, along each axis of its setup.
fn size_of(laid: SetupLaid) -> Point3 {
    let span = laid.block;
    Point3 { x: span.max.x - span.min.x, y: span.max.y - span.min.y, z: span.max.z - span.min.z }
}

/// The kind of stock `code` chosen on the bar of "Set up" in hand.
fn stock_chosen(driver: &mut Driver, code: &str) {
    let kind = ModeIs { group: ModeKey::of(code!("stock")), choice: ChoiceKey::new(code).expect("a code") };
    driver.set_mode(&kind).expect("the kind of stock chosen");
    driver.settle().expect("the program comes to rest");
}

/// `text` typed into the field `field` of the tool in hand.
fn typed(driver: &mut Driver, field: Code, text: &str) {
    let key = FieldKey::of(field);
    driver.type_field(&key, text).unwrap_or_else(|why| panic!("`{}` typed: {why:?}", key.as_str()));
}

/// THE STOCK OF A SETUP TURNED FROM ROUND THE PART INTO A BOX AND INTO A BAR, AND BACK BY UNDO: the setup made round
/// the block; reopened, "Box" chosen and its sizes typed, Enter - one step, a box of those sizes laid with the block 5
/// over its bottom, drawn otherwise; reopened, "Round bar" chosen and 70 typed as its diameter, Enter - one step, a
/// standing bar of its own diameter laid as a bar 70 across, drawn otherwise again; two undos - the stock round the
/// part as made, the view as it was; two redos - the bar again.
#[test]
fn the_stock_turned_into_a_box_and_a_bar_is_laid_as_asked_and_undone_back_round_the_part() {
    let mut driver = crate::start("machining-stock-kinds");
    Fixture::BlockInMachining.build(&mut driver).expect("the block in the Machining");
    crate::applied_on_top(&mut driver, code!("setup"));
    let around = stock_of(&driver, 0).stock;
    assert!(matches!(around, Stock::AroundParts(_)), "GUARD: a first setup is made round its part: {around:?}");
    let round_the_part = crate::view_picture(&mut driver);

    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    stock_chosen(&mut driver, "box");
    typed(&mut driver, code!("size-x"), &format!("{}", BOX.x));
    typed(&mut driver, code!("size-y"), &format!("{}", BOX.y));
    typed(&mut driver, code!("size-z"), &format!("{}", BOX.z));
    typed(&mut driver, code!("under"), &format!("{UNDER}"));
    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the box is not one step");
    let Stood { stock: boxed, laid } = stock_of(&driver, 0);
    let Stock::Box(fixed) = boxed else { panic!("the stock is no box: {boxed:?}") };
    assert!(size_of(laid).distance(BOX) <= tol::SAME_POINT.mm, "the box is laid {:?}", size_of(laid));
    assert!((fixed.parts_at().over_bottom.mm - UNDER).abs() <= tol::SAME_POINT.mm, "the block is not 5 over");
    assert_eq!(laid.form, StockForm::Block, "a box is not laid as a block");
    let as_box = crate::view_picture(&mut driver);
    assert!(
        crate::pictures_apart(Against { want: &round_the_part, got: &as_box }) > crate::SAME_SHARE,
        "the box is drawn as the stock round the part"
    );

    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    stock_chosen(&mut driver, "bar");
    typed(&mut driver, code!("diameter"), &format!("{BAR}"));
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 2, "the bar is not one step");
    let Stood { stock: bar, laid } = stock_of(&driver, 0);
    let Stock::Bar(round) = bar else { panic!("the stock is no bar: {bar:?}") };
    assert_eq!(round.axis(), BarAxis::Z, "the bar does not stand up as offered");
    let BarSizes::Own(own) = round.sizes() else { panic!("the bar typed is not of its own sizes: {round:?}") };
    assert!((own.diameter.mm - BAR).abs() <= tol::SAME_POINT.mm, "the bar is {} across", own.diameter.mm);
    assert_eq!(laid.form, StockForm::Bar(BarAxis::Z), "a bar is not laid as a standing bar");
    assert!((size_of(laid).x - BAR).abs() <= tol::SAME_POINT.mm, "the box of the bar is not as wide as it");
    let as_bar = crate::view_picture(&mut driver);
    assert!(
        crate::pictures_apart(Against { want: &as_box, got: &as_bar }) > crate::SAME_SHARE,
        "the bar is drawn as the box"
    );

    for _ in 0..2 {
        driver.undo().expect("undo");
    }
    let back = crate::view_picture(&mut driver);
    assert_eq!(stock_of(&driver, 0).stock, around, "two undos do not give back the stock round the part");
    let off = crate::pictures_apart(Against { want: &round_the_part, got: &back });
    assert!(off <= crate::SAME_SHARE, "two undos leave the view changed by {:.3} %", off * 100.0);
    for _ in 0..2 {
        driver.redo().expect("redo");
    }
    driver.settle().expect("the program comes to rest");
    assert_eq!(stock_of(&driver, 0).stock, bar, "two redos do not give back the bar");
    driver.quit();
}

/// A SECOND SETUP TAKES THE REST OF THE FIRST: the block set up, a second setup made on its top with "Rest of a
/// setup" chosen - its stock is the rest of the first setup, laid from it.
#[test]
fn a_second_setup_takes_the_rest_of_the_first_as_its_stock() {
    let mut driver = crate::start("machining-stock-rest");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let first = cam_section(&driver).setups().next().expect("the first setup").id;
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("Set up taken on the top");
    stock_chosen(&mut driver, "rest");
    enter(&mut driver);
    assert_eq!(cam_section(&driver).setups().count(), 2, "no second setup is made");
    let Stood { stock: rest, laid } = stock_of(&driver, 1);
    assert_eq!(rest, Stock::Rest(RestStock { after: first }), "the second setup does not take the rest of the first");
    assert_eq!(laid.form, StockForm::Rest(first), "the rest is not laid from the first setup");
    driver.quit();
}

/// The words the bar and the box of "Set up" show and their lists offer, taken on the copy of the block of a project
/// with no setup yet; the tool put down again with nothing made.
fn offsets_of_a_first_setup(driver: &mut Driver) -> Vec<String> {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("\"Set up\" run on the copy");
    // a short group stands as buttons, a long one as a list: both are read
    let mut listed = driver.listed_choices().expect("the lists of the bar read");
    listed.extend(driver.harness().seen().nodes.iter().filter_map(|node| node.label.clone()));
    driver.escape().expect("Esc");
    driver.settle().expect("at rest");
    listed
}

/// THE OFFSETS OF A FIRST SETUP ARE THE WORDS OF THE CONTROLLER IT WILL BE WRITTEN FOR: a project with no machine
/// lists G54 .. G59 (the first controller); with the Fanuc 0i chosen for the project it lists G54.1 P1 past them - and
/// neither lists a number of no controller.
#[test]
fn the_offsets_of_a_first_setup_are_the_words_of_the_controller_it_will_be_written_for() {
    let mut driver = crate::start("machining-first-offsets");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought into the Machining");
    let unchosen = offsets_of_a_first_setup(&mut driver);
    let fanuc = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code!("fanuc-0i")) };
    qymcad_harness::choose_machine(&mut driver, &fanuc).expect("the Fanuc 0i chosen for the project");
    let chosen = offsets_of_a_first_setup(&mut driver);
    let made = cam_section(&driver).setups().count();
    let numbered = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("cam-zero-offset"))
            .with("number", qymcad_phrase::Arg::count(1)),
    );
    driver.quit();
    assert_eq!(made, 0, "GUARD: no setup was made");
    for listed in [&unchosen, &chosen] {
        assert!(listed.iter().any(|word| word == "G54") && listed.iter().any(|word| word == "G59"), "{listed:?}");
        assert!(!listed.contains(&numbered), "an offset of no controller listed: {listed:?}");
    }
    assert!(chosen.iter().any(|word| word == "G54.1 P1"), "the extended offsets of the Fanuc not listed: {chosen:?}");
    assert!(!unchosen.iter().any(|word| word == "G54.1 P1"), "GRBL lists an offset it has not: {unchosen:?}");
}
