//! THE KINDS OF STOCK OF THE TOOL "SET UP", from the click: the setup of the block made round its part, reopened from
//! its row and turned into a box of its own sizes, then into a round bar of its own diameter - each one step, each laid
//! as asked and drawn otherwise in the view; undone twice the stock is round the part again and the view as it was. A
//! second setup takes the rest of the first as its stock.

use qymcad_cam::{BarAxis, BarEnds, BarSizes, RestStock, SetupLaid, Stock, StockForm};
use qymcad_harness::{Against, Driver, Fixture, RunEnds, RunOn};
use qymcad_math::{Point3, Span3, tol};
use qymcad_tool::kit::DrumSize;
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, enter, reopened};

/// The sizes of the box of its own typed, mm: larger than the block (40 x 30 x 10) every way.
const BOX: Point3 = Point3 { x: 60.0, y: 50.0, z: 20.0 };
/// How far the bottom of the block stands over the bottom of the box, mm.
const UNDER: f64 = 5.0;
/// The diameter of the bar of its own typed, mm: wider than the diagonal of the block (50).
const BAR: f64 = 70.0;

/// How far a size read of a stock may be off, mm: the points of the mesh of a round part.
const NEAR: f64 = 1e-3;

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
    chosen_of(driver, code!("stock"), code);
}

/// The choice `choice` of the group `group` of the bar of the tool in hand chosen.
fn chosen_of(driver: &mut Driver, group: Code, choice: &str) {
    let chosen = ModeIs { group: ModeKey::of(group), choice: ChoiceKey::new(choice).expect("a code") };
    driver.set_mode(&chosen).expect("the choice taken");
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

/// What is left of the stock at the start of the run of the setup, "Simulate" taken and let go, mm^3.
fn simulated_whole(driver: &mut Driver) -> f64 {
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let whole = qymcad_harness::laid_volume(driver, "machining-stock").expect("the stock measured");
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    whole
}

/// A BOX AS LARGE AS THE BOX OF A BAR IS SIMULATED AS A BOX: the block with a contour in a standing bar 70 across,
/// simulated; its stock turned into a box measuring the very same box, simulated again - the bar holds pi / 4 of it,
/// the box the whole of it.
#[test]
fn a_box_measuring_what_a_bar_did_is_simulated_as_a_box_and_not_as_the_run_of_the_bar() {
    let mut driver = crate::start("machining-stock-same-box");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    stock_chosen(&mut driver, "bar");
    typed(&mut driver, code!("diameter"), &format!("{BAR}"));
    enter(&mut driver);
    let bar = stock_of(&driver, 0).laid;
    let size = size_of(bar);
    let whole = size.x * size.y * size.z;
    let of_bar = simulated_whole(&mut driver);
    assert!((of_bar / whole - std::f64::consts::FRAC_PI_4).abs() < 0.02, "the bar holds {of_bar} of {whole}");

    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    stock_chosen(&mut driver, "box");
    typed(&mut driver, code!("size-x"), &format!("{}", size.x));
    typed(&mut driver, code!("size-y"), &format!("{}", size.y));
    typed(&mut driver, code!("size-z"), &format!("{}", size.z));
    typed(&mut driver, code!("under"), "0");
    enter(&mut driver);
    let boxed = stock_of(&driver, 0).laid;
    let same = bar.block.min.distance(boxed.block.min).max(bar.block.max.distance(boxed.block.max));
    assert!(same <= tol::SAME_POINT.mm, "GUARD: the box measures {:?}, the bar {:?}", boxed.block, bar.block);
    let of_box = simulated_whole(&mut driver);
    assert!((of_box / whole - 1.0).abs() < 0.02, "the box is simulated as {of_box} of {whole}, the bar as {of_bar}");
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

/// A second setup drawn: the view, and the box its stock measures.
struct SecondDrawn {
    picture: qymcad_raster::Picture,
    block: Span3,
}

/// A second setup of the block made by "Set up" on its top, the kind of stock `code` chosen, Enter; the view drawn
/// with nothing selected.
fn second_setup_drawn(driver: &mut Driver, code: &str) -> SecondDrawn {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("Set up taken on the top");
    stock_chosen(driver, code);
    enter(driver);
    assert_eq!(cam_section(driver).setups().count(), 2, "GUARD: the second setup is made");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    SecondDrawn { picture: crate::view_picture(driver), block: stock_of(driver, 1).laid.block }
}

/// A REST IS DRAWN AS THE STOCK THE FIRST SETUP LEFT, NOT AS ITS BOX: the block on its setup with its contour cut, a
/// second setup made with "Rest of a setup" - the view; undone, a second setup made round the part, its box the box
/// of the first - the view again: the two differ, where a rest drawn as its box would draw the very same box.
#[test]
fn a_rest_is_drawn_as_the_stock_the_first_setup_left_not_as_its_box() {
    let mut driver = crate::start("machining-stock-rest-drawn");
    Fixture::ContourOnSetup.build(&mut driver).expect("the block on its setup, its contour cut");
    let rest = second_setup_drawn(&mut driver, "rest");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).setups().count(), 1, "GUARD: undo takes the second setup back");
    let round = second_setup_drawn(&mut driver, "around");
    let off = crate::pictures_apart(Against { want: &round.picture, got: &rest.picture });
    driver.quit();
    let same_box = rest.block.min.distance(round.block.min) < tol::SAME_POINT.mm
        && rest.block.max.distance(round.block.max) < tol::SAME_POINT.mm;
    assert!(same_box, "GUARD: the rest measures the box round the part: {:?} and {:?}", rest.block, round.block);
    assert!(off > crate::SAME_SHARE, "the rest is drawn as the box round the part: {:.3} % apart", off * 100.0);
}

/// The colour a millimetre inside a corner of a box and a millimetre past it.
#[derive(Debug)]
struct Corner {
    inside: Option<qymcad_raster::Rgba8>,
    past: Option<qymcad_raster::Rgba8>,
}

/// A BODY ROUND THE PART TAKEN AS STOCK IS DRAWN BY ITS OWN SHAPE, NOT ITS BOX: the block in a drum, the drum the
/// stock of the block's setup - the corner of the box of the drum, outside the drum, is drawn as a place just past
/// that box is, where a stock drawn as its box veils the corner over.
#[test]
fn a_body_round_the_part_taken_as_stock_is_drawn_by_its_own_shape_not_its_box() {
    let mut driver = crate::start("machining-stock-body-drawn");
    Fixture::BlockInDrumOnSetup.build(&mut driver).expect("the block in its drum on a setup");
    let setup = cam_section(&driver).setups().next().map(|entry| entry.setup.stock);
    assert!(matches!(setup, Some(Stock::Body(_))), "GUARD: the stock of the setup is the drum: {setup:?}");
    let drum = qymcad_tool::kit::DRUM;
    let look = crate::look(&mut driver);
    // the corners of the box of the drum on its top, a millimetre in, each with the place a millimetre past it
    let DrumSize { centre, radius, .. } = drum;
    let from_centre = |x: f64, y: f64| Point3 { x: centre.x + x, y: centre.y + y, z: drum.height };
    // a place of the top of the drum off the block: the stock alone stands there, the copy lies aside
    let on_drum = Point3 { x: centre.x - radius + 5.0, y: centre.y, z: drum.height };
    let mut corners = Vec::new();
    for [x, y] in [[-1.0, -1.0], [-1.0, 1.0], [1.0, -1.0], [1.0, 1.0]] {
        let at = |half: f64| from_centre(x * half, y * half);
        let inside = crate::colour_at(&mut driver, &look, at(radius - 1.0));
        corners.push(Corner { inside, past: crate::colour_at(&mut driver, &look, at(radius + 1.0)) });
    }
    let in_drum = crate::colour_at(&mut driver, &look, on_drum);
    driver.quit();
    let seen = |one: &Corner| one.inside.is_some() && one.past.is_some();
    assert!(corners.iter().all(seen), "GUARD: a corner of the box is out of the picture: {corners:?}");
    assert!(corners.iter().all(|one| in_drum != one.past), "the drum is not drawn: its top shows as a place past it");
    // a box veils every corner of its own; a line of the grid or an axis runs through one of them at most by chance
    let bare = corners.iter().filter(|one| one.inside == one.past).count();
    assert!(bare > 0, "the drum is drawn as its box, its corners veiled: {corners:?}");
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

/// The fields of the stock the box of the tool in hand shows.
fn stock_fields(driver: &Driver) -> Vec<String> {
    let of_stock = [code!("side"), code!("top"), code!("bottom"), code!("diameter"), code!("length")].map(FieldKey::of);
    let shown = driver.harness().held(|tool| {
        let shown = tool.shown_fields().iter().map(|spec| spec.key.clone()).collect::<Vec<FieldKey>>();
        shown.into_iter().filter(|key| of_stock.contains(key)).map(|key| key.as_str().to_owned()).collect()
    });
    shown.expect("the tool in hand")
}

/// How high in the world the top of the stock of the first setup stands and how low its bottom.
fn ends_of(driver: &Driver) -> Span3 {
    crate::machining::stock_of(stock_of(driver, 0).laid)
}

/// "Set up" in hand on the drum brought in after the block, "Round bar" chosen.
fn bar_on_the_drum(driver: &mut Driver) {
    Fixture::BlockAndDrumInMachining.build(driver).expect("the block and the drum");
    let drum = cam_section(driver).parts().last().expect("the drum").part.placed;
    let top = Aim::Face(drum.point(qymcad_tool::kit::DRUM.top()));
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::InHand })
        .expect("Set up taken on the drum");
    stock_chosen(driver, "bar");
}

/// A BAR NO SIZE IS TYPED OF FOLLOWS THE PARTS, from the click: "Round bar" chosen on the drum, stood up, laid along X
/// and stood up again, Enter - the bar is kept as grown from the outline of the drum, 2 mm past it across, and not as
/// the sizes the fields offered; reopened, laid along X and entered it is grown still.
#[test]
fn a_bar_no_size_is_typed_of_is_kept_as_grown_from_the_parts() {
    let mut driver = crate::start("machining-stock-bar-grown");
    bar_on_the_drum(&mut driver);
    chosen_of(&mut driver, code!("bar-axis"), "x");
    chosen_of(&mut driver, code!("bar-axis"), "z");
    enter(&mut driver);
    let grown = |stock: Stock| {
        let Stock::Bar(bar) = stock else { panic!("the stock is no bar: {stock:?}") };
        assert!(matches!(bar.sizes(), BarSizes::Grown(_)), "the bar is not grown from the parts: {bar:?}");
        bar.axis()
    };
    let Stood { stock, laid } = stock_of(&driver, 0);
    assert_eq!(grown(stock), BarAxis::Z);
    let across = 2.0 * qymcad_tool::kit::DRUM.radius + 4.0;
    assert!((size_of(laid).x - across).abs() <= NEAR, "the bar is laid {:?}", size_of(laid));
    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    chosen_of(&mut driver, code!("bar-axis"), "x");
    enter(&mut driver);
    assert_eq!(grown(stock_of(&driver, 0).stock), BarAxis::X, "the bar reopened and laid along X");
    driver.quit();
}

/// A ROUND PART IS CUT FROM A BAR JUST THICKER THAN IT, from the click: a drum of 60 mm, "Round bar" chosen - the box
/// asks its diameter, its top over the part and its length, and lying down no top; 60.4, 1 and 30 typed, Enter - the
/// bar is that thick, its end 1 mm over the drum and the rest of it under. Reopened and entered it is the bar it was;
/// reopened and made longer, its top stays and it goes further down. Reported behaviour: the bar took no diameter
/// under the diagonal of the box of the part, and asked a side margin beside the diameter.
#[test]
fn a_round_part_is_cut_from_a_bar_just_thicker_than_it() {
    let mut driver = crate::start("machining-stock-bar-round");
    bar_on_the_drum(&mut driver);
    let kit = qymcad_tool::kit::DRUM;
    assert_eq!(stock_fields(&driver), ["top", "diameter", "length"], "the fields of a standing bar");
    chosen_of(&mut driver, code!("bar-axis"), "x");
    assert_eq!(stock_fields(&driver), ["diameter", "length"], "the fields of a bar lying down");
    chosen_of(&mut driver, code!("bar-axis"), "z");
    let across = 2.0 * kit.radius + 0.4;
    typed(&mut driver, code!("diameter"), &format!("{across}"));
    typed(&mut driver, code!("top"), "1");
    typed(&mut driver, code!("length"), "30");
    enter(&mut driver);
    let Stood { stock: made, laid } = stock_of(&driver, 0);
    let size = size_of(laid);
    assert!((size.x - across).abs() <= NEAR && (size.y - across).abs() <= NEAR, "the bar is laid {size:?}");
    let ends = ends_of(&driver);
    assert!((ends.max.z - kit.height - 1.0).abs() <= NEAR, "its top is not 1 over the drum: {ends:?}");
    assert!((ends.min.z - kit.height + 29.0).abs() <= NEAR, "it is not 30 long: {ends:?}");

    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    enter(&mut driver);
    assert_eq!(stock_of(&driver, 0).stock, made, "a setup reopened and entered has another stock");
    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    typed(&mut driver, code!("length"), "50");
    enter(&mut driver);
    let longer = ends_of(&driver);
    driver.quit();
    assert!((longer.max.z - ends.max.z).abs() <= NEAR, "made longer its top moved: {longer:?}");
    assert!((longer.min.z - ends.min.z + 20.0).abs() <= NEAR, "it is not 20 longer at its bottom: {longer:?}");
}

/// A LONG BAR A FILE KEPT WITH ITS PARTS IN ITS MIDDLE STANDS WHERE IT STOOD: a bar of 3 m standing round the block as
/// an older file holds it, its top 1495 mm over the block - more than a top margin may be typed -; the setup reopened
/// and only its diameter changed, it is entered, and stands as high as it stood.
#[test]
fn a_long_bar_of_an_older_file_made_thicker_stands_as_high_as_it_stood() {
    let mut driver = crate::start("machining-stock-bar-long");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    stock_chosen(&mut driver, "bar");
    typed(&mut driver, code!("diameter"), &format!("{BAR}"));
    typed(&mut driver, code!("top"), "0");
    typed(&mut driver, code!("length"), "3000");
    enter(&mut driver);
    crate::machining::opened_as_older(&mut driver, |text| {
        let from = text.find("ends: TopOver(").expect("GUARD: the end of the bar kept");
        let to = from + text[from..].find(')').expect("its end") + 2;
        format!("{}{}", &text[..from], text[to..].trim_start_matches([')', ',']))
    });
    let was = stock_of(&driver, 0);
    let Stock::Bar(bar) = was.stock else { panic!("the stock is no bar: {:?}", was.stock) };
    let BarSizes::Own(own) = bar.sizes() else { panic!("a bar of no size of its own: {bar:?}") };
    assert_eq!(own.ends, BarEnds::Middled, "GUARD: the bar is read as the older version kept it");
    reopened(&mut driver, qymcad_phrase::key!("cam-plan-setup-row"));
    typed(&mut driver, code!("diameter"), "80");
    enter(&mut driver);
    let now = stock_of(&driver, 0);
    driver.quit();
    let Stock::Bar(bar) = now.stock else { panic!("the stock is no bar: {:?}", now.stock) };
    let BarSizes::Own(thicker) = bar.sizes() else { panic!("a bar of no size of its own: {bar:?}") };
    assert!((thicker.diameter.mm - 80.0).abs() <= NEAR, "Enter is refused: {thicker:?}");
    assert_eq!(thicker.ends, BarEnds::Middled, "the parts are not in its middle any more");
    assert!((thicker.length.mm - own.length.mm).abs() <= NEAR, "its length changed: {thicker:?}");
    assert!((now.laid.block.max.z - was.laid.block.max.z).abs() <= NEAR, "its top moved: {:?}", now.laid.block);
}
