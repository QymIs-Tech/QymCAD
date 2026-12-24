//! The Rotate and the Scale tool over a drawing nothing ties: what the view shows while the number is typed is what
//! Enter leaves, and no frame of it reads or solves the curves again.

use qymcad_harness::{Fixture, ToolUse};
use qymcad_math::Point2;
use qymcad_math::work::{WorkKind, counted};
use qymcad_tool::{Aim, Code, code};

use crate::start;

/// A number typed at a centre over a whole drawing.
struct Typed {
    /// The home of the run.
    home: &'static str,
    /// The code of the tool.
    tool: Code,
    /// What is typed.
    number: &'static str,
}

/// A DRAWING TURNED IS SEEN TURNED WHILE THE ANGLE IS TYPED AND COSTS NO FRAME ITS CURVES: two circles and a slanted
/// line selected, the centre set and 30 typed, the picture of the view is the picture of the drawing turned by Enter.
#[test]
fn a_drawing_turned_is_seen_turned_while_the_angle_is_typed_and_costs_no_frame_its_curves() {
    seen_as_it_lands(Typed { home: "turn-whole-drawing", tool: code!("rotate"), number: "30" });
}

/// A DRAWING SCALED IS SEEN SCALED WHILE THE FACTOR IS TYPED AND COSTS NO FRAME ITS CURVES, larger and smaller.
#[test]
fn a_drawing_scaled_is_seen_scaled_while_the_factor_is_typed_and_costs_no_frame_its_curves() {
    seen_as_it_lands(Typed { home: "scale-whole-larger", tool: code!("scale"), number: "1.4" });
    seen_as_it_lands(Typed { home: "scale-whole-smaller", tool: code!("scale"), number: "0.6" });
}

/// The drawing taken by `typed`: held while it is typed, no curve read or solved by its frames, and seen where Enter
/// leaves it.
fn seen_as_it_lands(typed: Typed) {
    let size = qymcad_raster::PixelSize { width: 480, height: 360 };
    let mut driver = start(typed.home);
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    driver.key(egui::Key::Delete).expect("the line of the fixture deleted");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = [Point2 { x: -31.0, y: 14.0 }, Point2 { x: -12.0, y: 27.0 }].map(Aim::Sheet).to_vec();
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("a slanted line");
    crate::circle_drawn(&mut driver, Point2 { x: 25.0, y: 5.0 }, 9.0);
    crate::circle_drawn(&mut driver, Point2 { x: 25.0, y: 5.0 }, 4.0);
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    let tool = driver.tool("sketch", typed.tool).expect("the tool");
    driver.take(&tool).expect("taken with the drawing");
    driver.click_aim(&Aim::Sheet(Point2 { x: 3.0, y: -4.0 })).expect("the centre");
    let work = counted(|| driver.type_text(typed.number).expect("typed")).work;
    let seen = driver.picture(size).expect("the view while the number is typed");
    let held = driver.harness().read(|read| read.carried_sketch().is_some()).unwrap_or(false);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let landed = driver.picture(size).expect("the view once the drawing has landed");
    driver.quit();
    let mut faults = Vec::new();
    if !held {
        faults.push("the drawing is not held".to_owned());
    }
    for kind in [WorkKind::CurveRead, WorkKind::PartWorked] {
        if work.of(kind) > 0 {
            faults.push(format!("the frames of the number typed: {kind:?} {}", work.of(kind)));
        }
    }
    // the light of the selection and the mark of the centre stand on the first picture alone: what is drawn in the
    // second is lit in the first, whatever its colour, the dashes through the centres of the circles among it
    let paper = landed.pixels()[0];
    let drawn = |at: &qymcad_raster::Rgba8| at.g.abs_diff(paper.g) > 48;
    let lost = seen.pixels().iter().zip(landed.pixels()).filter(|pair| drawn(pair.1) && !drawn(pair.0)).count();
    if lost > 60 {
        faults.push(format!("{lost} pixels of the drawing landed were not seen while the number was typed"));
    }
    assert!(faults.is_empty(), "{}: {faults:#?}", typed.home);
}
