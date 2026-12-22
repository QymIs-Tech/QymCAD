//! THE ARROWS OF THE MACHINING LOOKED AT AS A PICTURE, with the part turned over on the table: the zero of the setup
//! draws its three axes the way they run in the machine, and the arrow of the depth of a cut stands at the bottom of
//! the cut and points into the part, whichever way the part lies.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::{Point3, Vec3};
use qymcad_scheme::Role;
use qymcad_tool::{Aim, FieldKey, code, kit::BLOCK};

use crate::part_refused::{ScreenLine, pixels_along};

/// The piece of an arrow looked along, points from its foot: past the feet of the other arrows, short of the letter
/// past its tip.
const LOOKED_FROM: f32 = 14.0;
const LOOKED_TO: f32 = 40.0;
/// How many pixels of its colour along that piece make an arrow drawn: the shaft is 26 points long there.
const DRAWN_AT_LEAST: usize = 20;

/// An arrow looked for: its foot and the way it points, in the world, and the role of its colour.
struct ArrowSought {
    what: &'static str,
    foot: Point3,
    way: Vec3,
    role: Role,
}

/// The pixels of the colour of the arrow along its piece looked at, as the window draws it.
fn drawn(driver: &mut Driver, arrow: &ArrowSought) -> usize {
    let colour = driver.role_colour(arrow.role).expect("the colours of the scheme");
    let foot = driver.on_screen(arrow.foot).expect("the foot in view");
    let ahead = driver.on_screen(arrow.foot + arrow.way).expect("the arrow in view");
    let along = (ahead - foot).normalized();
    pixels_along(driver, ScreenLine { from: foot + along * LOOKED_FROM, to: foot + along * LOOKED_TO }, colour)
}

/// The faults of `arrow`: not drawn the way it points, or drawn the other way.
fn faults_of(driver: &mut Driver, arrow: &ArrowSought) -> Vec<String> {
    let there = drawn(driver, arrow);
    let back = drawn(driver, &ArrowSought { way: arrow.way * -1.0, ..*arrow });
    let right = there >= DRAWN_AT_LEAST && back < DRAWN_AT_LEAST;
    if right { Vec::new() } else { vec![format!("{}: {there} pixels its way, {back} the other way", arrow.what)] }
}

/// THE ARROWS OF A SETUP TURNED OVER: the block turned about X, its zero on the corner of the bottom of the stock - the
/// X of the machine runs as the X of the part, its Y and its Z against those of the part; the depth of a contour of the
/// bottom typed 4, its arrow stands 4 mm inside the part and points further in.
#[test]
fn the_arrows_of_the_zero_and_of_the_depth_point_the_way_of_the_machine_with_the_part_turned_over() {
    let mut driver = crate::start("machining-arrows-turned-over");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::machining_setup::turned_over(&mut driver);
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let section = crate::machining::cam_section(&driver);
    let setup = section.setups().next().expect("the setup").setup;
    let foot = section.measured(setup).expect("it measures").zero;
    let along = |x: f64, y: f64, z: f64| Vec3 { x, y, z };
    let mut faults = Vec::new();
    for arrow in [
        ArrowSought { what: "X of the zero", foot, way: along(1.0, 0.0, 0.0), role: Role::AxisX },
        ArrowSought { what: "Y of the zero", foot, way: along(0.0, -1.0, 0.0), role: Role::AxisY },
        ArrowSought { what: "Z of the zero", foot, way: along(0.0, 0.0, -1.0), role: Role::AxisZ },
    ] {
        faults.extend(faults_of(&mut driver, &arrow));
    }
    let bottom = Aim::Face(Point3 { x: BLOCK.width / 2.0, y: BLOCK.depth / 2.0, z: 0.0 });
    let run = RunOn { aim: &bottom, command: code!("contour"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("Cut contour on the bottom");
    driver.type_field(&FieldKey::of(code!("depth")), "4").expect("the depth typed");
    driver.settle().expect("the program comes to rest");
    let foot = Point3 { x: BLOCK.width / 2.0, y: BLOCK.depth / 2.0, z: 4.0 };
    let depth = ArrowSought { what: "the depth", foot, way: along(0.0, 0.0, 1.0), role: Role::HandleFace };
    faults.extend(faults_of(&mut driver, &depth));
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
