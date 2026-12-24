//! A PART BROUGHT AS A MESH FILE IS MACHINED AS ANY PART, from the click: the box of its stock and its zero stand by
//! its triangles, every cut is made on it and the run of them all spoils nothing, a cut into it is said and marked, and
//! its setup sheet is written. A relief - a mesh of no surfaces - is cut over whole, and a cut that needs a flat face
//! or a round hole says so in the words of each language.

use qymcad_cam::OperationKind;
use qymcad_harness::{Driver, NewDoc, RunEnds, RunOn, laid_volume};
use qymcad_math::{Point2, Point3, tol};
use qymcad_phrase::{Key, LanguageChoice, LanguageCode, key};
use qymcad_tool::{Aim, Code, FieldKey, code};

use crate::machining::{cam_operations, cam_section, shown_like};
use crate::machining_heavy_mesh::pocketed_stl;
use crate::part_import::binary_stl;
use crate::pocketed::HEIGHT;

/// The top of the block with a pocket and a hole.
const TOP: Aim = Aim::Face(Point3 { x: 2.0, y: 35.0, z: HEIGHT });
/// The floor of its pocket, where the walls nearer the eye leave it seen.
const FLOOR: Aim = Aim::Face(Point3 { x: 7.0, y: 26.0, z: 12.0 });
/// The rim of its hole.
const RIM: Aim = Aim::Edge(Point3 { x: 36.0, y: 20.0, z: HEIGHT });
/// The volume of the block: 40 x 40 x 20, less the pocket of 12 x 20 x 8 and the hole of 48 sides.
const LEAST_LEFT: f64 = 28_000.0;

/// The block with a pocket and a hole brought in from its mesh file and set up on its bottom.
pub(crate) fn block_set_up(name: &str) -> Driver {
    let mut driver = crate::start(name);
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "block.stl", &pocketed_stl());
    qymcad_harness::part_set_up(&mut driver, &TOP).expect("the mesh brought in and set up");
    driver
}

/// A cut of the block: its command and what it is run on.
pub(crate) struct Cut {
    pub(crate) command: Code,
    pub(crate) aim: Aim,
}

/// The hole of the block drilled by its rim, its pocket cleared and its outline cut.
pub(crate) fn hole_pocket_and_outline() -> [Cut; 3] {
    [
        Cut { command: code!("drill"), aim: RIM },
        Cut { command: code!("pocket"), aim: FLOOR },
        Cut { command: code!("contour"), aim: TOP },
    ]
}

/// `command` run on the thing at `aim` and applied.
pub(crate) fn cut(driver: &mut Driver, command: Code, aim: &Aim) {
    let told = command.as_str().to_owned();
    let before = cam_section(driver).operations().count();
    qymcad_harness::run_on(driver, RunOn { aim, command, ends: RunEnds::Applied })
        .unwrap_or_else(|why| panic!("{told} on the mesh: {why:?}"));
    driver.settle().expect("the program comes to rest");
    let after = cam_section(driver).operations().count();
    assert!(after > before, "{told}: no operation is made on the mesh: {:?}", driver.harness().words_since(0));
}

/// "Simulate" taken and the run stood at its end.
fn run_to_the_end(driver: &mut Driver) {
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the run is worked out");
    let to_end = driver.say(key!("cam-sim-to-end"));
    driver.press_words(&to_end).expect("to the end");
    driver.settle().expect("the program comes to rest");
}

/// What is laid under `tag`, mm^3.
fn laid(driver: &mut Driver, tag: &str) -> f64 {
    laid_volume(driver, tag).expect("what is laid measured")
}

#[test]
fn every_cut_is_made_on_a_mesh_of_a_part_and_the_run_of_them_all_spoils_nothing() {
    let mut driver = block_set_up("machining-mesh-cuts");
    let section = cam_section(&driver);
    let setup = section.setups().next().expect("the setup").setup.clone();
    let stock = section.measured(&setup).expect("the setup of a mesh measures").block;
    let cuts = [
        Cut { command: code!("contour"), aim: TOP },
        Cut { command: code!("rough-3d"), aim: TOP },
        Cut { command: code!("pocket"), aim: FLOOR },
        Cut { command: code!("flats"), aim: TOP },
        Cut { command: code!("drill"), aim: RIM },
        Cut { command: code!("find-holes"), aim: TOP },
        Cut { command: code!("waterline"), aim: TOP },
        Cut { command: code!("parallel"), aim: TOP },
        Cut { command: code!("pencil"), aim: TOP },
    ];
    for one in cuts {
        cut(&mut driver, one.command, &one.aim);
    }
    let drilled = cam_operations(&driver, |kind| matches!(kind, OperationKind::Drill(_)).then_some(()));
    run_to_the_end(&mut driver);
    let spoilt = laid(&mut driver, "machining-gouge");
    let left = laid(&mut driver, "machining-stock");
    driver.quit();
    let size = stock.max - stock.min;
    assert!(size.x >= 40.0 - tol::HELD.mm && size.y >= 40.0 - tol::HELD.mm, "the stock of the mesh is {size:?}");
    assert!(size.z >= HEIGHT - tol::HELD.mm, "the stock of the mesh is {size:?}");
    assert_eq!(drilled.len(), 2, "the hole of the mesh is not drilled by its rim and by \"Find holes\"");
    assert!(spoilt.abs() < 1e-9, "the cuts offered spoil the mesh by {spoilt} mm^3");
    let whole = size.x * size.y * size.z;
    assert!(left > LEAST_LEFT && left < whole - 1000.0, "{left} mm^3 left of a stock of {whole}");
}

#[test]
fn a_cut_into_a_mesh_of_a_part_is_marked_as_spoilt() {
    let mut driver = block_set_up("machining-mesh-spoilt");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &FLOOR, command: code!("pocket"), ends: RunEnds::InHand })
        .expect("Clear pocket on the floor");
    let depth = crate::number_in_hand(&driver, code!("depth")).expect("the depth offered");
    driver.type_field(&FieldKey::of(code!("depth")), &format!("{}", depth + 3.0)).expect("the depth typed");
    crate::entered(&mut driver);
    run_to_the_end(&mut driver);
    let spoilt = laid(&mut driver, "machining-gouge");
    driver.quit();
    assert!(spoilt > 100.0, "3 mm into the floor of the mesh is not marked: {spoilt} mm^3");
}

#[test]
fn the_setup_sheet_of_a_mesh_is_written() {
    let mut driver = block_set_up("machining-mesh-sheet");
    cut(&mut driver, code!("pocket"), &FLOOR);
    let folder = crate::machining_programs::project_saved(&mut driver);
    crate::machining_setup_sheet::sheet_pressed(&mut driver);
    driver.answer_file(&folder).expect("the folder chosen");
    crate::machining_setup_sheet::sheet_pressed(&mut driver);
    let pages = crate::machining_setup_sheet::pages_in(&folder);
    let page = pages.first().map(|name| std::fs::read_to_string(folder.join(name)).expect("the page read"));
    driver.quit();
    let page = page.unwrap_or_else(|| panic!("no setup sheet of a mesh is written"));
    assert_eq!(page.matches("data:image/png").count(), 2, "not the two pictures of the setup");
}

/// The side of the relief, squares of 1 mm.
const SIDE: u16 = 80;

/// The height of the relief at the corner `at` of its squares: waves with grain finer than any surface found.
fn relief_height(at: Point2) -> f64 {
    let Point2 { x, y } = at;
    let grain = ((x * 12.989 + y * 78.233).sin() * 43_758.545).fract();
    5.0 + 2.0 * (x * 0.31).sin() * (y * 0.17).cos() + 0.4 * grain
}

/// A relief of [`SIDE`] by [`SIDE`] squares, open under, as a binary STL file.
fn relief_stl() -> Vec<u8> {
    let at = |i: u16, j: u16| {
        let height = relief_height(Point2 { x: f64::from(i), y: f64::from(j) });
        [f32::from(i), f32::from(j), qymcad_math::single(height)]
    };
    let square = |i: u16, j: u16| {
        let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        [[a, b, c], [a, c, d]]
    };
    let triangles = (0..SIDE).flat_map(|j| (0..SIDE).flat_map(move |i| square(i, j)));
    binary_stl(&triangles.collect::<Vec<_>>())
}

/// A place on the relief, in the middle of a side its two triangles share.
fn on_the_relief() -> Aim {
    let half = f64::midpoint(relief_height(Point2 { x: 40.0, y: 40.0 }), relief_height(Point2 { x: 41.0, y: 41.0 }));
    Aim::Face(Point3 { x: 40.5, y: 40.5, z: half })
}

/// The relief brought in and set up, the window speaking `language`.
fn relief_set_up(language: &str) -> Driver {
    let spoken = LanguageCode::parse(language).expect("a language code");
    let mut driver = crate::start_with_settings(&format!("machining-relief-{language}"), |settings| {
        settings.general.language = LanguageChoice::Chosen(spoken);
    });
    crate::part_import::brought_in(&mut driver, NewDoc::Part, "relief.stl", &relief_stl());
    qymcad_harness::part_set_up(&mut driver, &on_the_relief()).expect("the relief brought in and set up");
    assert_eq!(cam_section(&driver).setups().count(), 1, "{language}: the relief is not set up");
    driver
}

/// A command a relief cannot be cut by, and what is said of it.
struct Refused {
    command: Code,
    says: Key,
}

#[test]
fn a_cut_a_relief_cannot_take_is_refused_in_the_words_of_each_language() {
    let mut told = Vec::new();
    for language in ["en", "ru", "uk", "kk"] {
        let mut driver = relief_set_up(language);
        let refused = [
            Refused { command: code!("chamfer"), says: key!("cam-chain-free-form") },
            Refused { command: code!("flats"), says: key!("cam-flats-free-form") },
            Refused { command: code!("drill"), says: key!("cam-holes-free-form") },
            Refused { command: code!("find-holes"), says: key!("cam-holes-free-form") },
        ];
        for one in refused {
            let name = one.command.as_str().to_owned();
            let run = RunOn { aim: &on_the_relief(), command: one.command, ends: RunEnds::InHand };
            qymcad_harness::run_on(&mut driver, run).expect("the command taken on the relief");
            let words = driver.say(one.says);
            if shown_like(&driver, &words).is_none() {
                told.push(format!("{language}: {name}: \"{words}\" is not said"));
            }
            driver.enter().expect("Enter");
            driver.settle().expect("the program comes to rest");
            if cam_section(&driver).operations().count() != 0 {
                told.push(format!("{language}: {name}: an operation is made"));
            }
            driver.put_down().expect("nothing in hand");
        }
        driver.quit();
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}

/// A CONTOUR ON A RELIEF GOES ROUND THE OUTLINE OF THE WHOLE PART, as on the round side of a cylinder laid down: the
/// plaque of 80 by 80 is cut out along its outline, the cutter its radius off it.
#[test]
fn a_contour_on_a_relief_cuts_it_out_round_its_outline() {
    let mut driver = relief_set_up("en");
    cut(&mut driver, code!("contour"), &on_the_relief());
    let section = cam_section(&driver);
    let curves = section.operations().flat_map(|entry| entry.op.kind.curves()).next().expect("a contour");
    let laid = curves.runs.iter().flat_map(|run| &run.curves).map(qymcad_curve2::Curve::held_in);
    let held = laid.fold(qymcad_math::Box2::Empty, qymcad_math::Box2::union);
    driver.quit();
    let size = held.size();
    let whole = f64::from(SIDE);
    assert!((size.x - whole).abs() < 0.01 && (size.y - whole).abs() < 0.01, "the contour is {size:?}, not {whole}");
}

#[test]
fn a_relief_is_cut_whole_and_the_run_spoils_nothing() {
    let mut driver = relief_set_up("en");
    for command in [code!("rough-3d"), code!("parallel")] {
        cut(&mut driver, command, &on_the_relief());
    }
    run_to_the_end(&mut driver);
    let spoilt = laid(&mut driver, "machining-gouge");
    let left = laid(&mut driver, "machining-stock");
    driver.quit();
    assert!(spoilt.abs() < 1e-9, "the relief is spoilt by {spoilt} mm^3");
    assert!(left > 0.0, "nothing is left of the relief");
}
