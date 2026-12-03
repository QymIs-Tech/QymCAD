//! The view cube in the corner of the 3D view, looked at in the shapes a real frame paints: the caption of a face is a
//! picture laid on the face, so it turns and squeezes with the face at any tilt, never a flat text beside it.

use egui::epaint::{Mesh, Shape};
use egui::{Pos2, TextureId, Vec2};
use qymcad_harness::{Button, DragPath, Driver, Fixture};

use crate::start;

/// The captions of the faces as the English catalogue words them, lower case.
const CAPTIONS: &[&str] = &["top", "bottom", "front", "back", "left", "right"];

/// How far the sum of two opposite corners of a caption's quadrilateral may stand from the sum of the other two, in
/// points: a picture laid on a plane face under the cube's parallel projection is a parallelogram, exact but for the
/// rounding of the points to `f32`.
const PARALLELOGRAM: f32 = 0.05;

/// Every shape a frame painted, groups opened.
fn flat(shapes: &[egui::epaint::ClippedShape]) -> Vec<Shape> {
    fn open(shape: &Shape, into: &mut Vec<Shape>) {
        if let Shape::Vec(inner) = shape {
            for one in inner {
                open(one, into);
            }
        } else {
            into.push(shape.clone());
        }
    }
    let mut all = Vec::new();
    for clipped in shapes {
        open(&clipped.shape, &mut all);
    }
    all
}

/// The widest a caption of the large cube stands on the screen, points: the cube's half size is 67 points; the picture
/// of the 3D view, also a quadrilateral over a texture, is far wider.
const CUBE_WIDE: f32 = 2.0 * 67.0;

/// The quadrilaterals carrying a picture within the cube's width: a mesh of four vertices over a texture of its own,
/// not the font's.
fn pictured_quads(shapes: &[Shape]) -> Vec<Mesh> {
    shapes
        .iter()
        .filter_map(|shape| if let Shape::Mesh(mesh) = shape { Some(mesh) } else { None })
        .filter(|mesh| {
            mesh.vertices.len() == 4
                && mesh.texture_id != TextureId::default()
                && mesh.calc_bounds().width() < CUBE_WIDE
        })
        .map(|mesh| (**mesh).clone())
        .collect()
}

/// The words of every text shape that letters a caption of a face.
fn flat_captions(shapes: &[Shape]) -> Vec<String> {
    shapes
        .iter()
        .filter_map(|shape| if let Shape::Text(text) = shape { Some(text.galley.text().to_lowercase()) } else { None })
        .filter(|words| CAPTIONS.contains(&words.as_str()))
        .collect()
}

/// The block in the view, turned by a drag of the wheel's button by `by` from the middle of the view.
fn turned(driver: &mut Driver, by: Vec2) {
    if by != Vec2::ZERO {
        let from = Pos2::new(640.0, 400.0);
        driver.drag(&DragPath { from, to: from + by, button: Button::Middle, steps: None }).expect("the drag");
    }
    driver.settle().expect("the frames settle");
}

/// THE CAPTION OF A FACE OF THE VIEW CUBE IS A PICTURE ON THE FACE: at the home view and at three tilts, the faces
/// turned to the eye carry their captions as quadrilaterals over a picture, each a parallelogram, the shape a
/// rectangle on a plane face takes under the cube's parallel projection; no caption is a flat text.
///
/// Reported behaviour: the caption was a flat text only turned by the face's angle; on a slanted face it stood off
/// the face and kept its letters' width.
#[test]
fn every_caption_of_the_view_cube_lies_on_its_face_at_any_tilt() {
    let mut driver = start("cube-captions");
    Fixture::Block.build(&mut driver).expect("the block");
    let mut failures = Vec::new();
    for by in [Vec2::ZERO, Vec2::new(120.0, 40.0), Vec2::new(-160.0, 90.0), Vec2::new(60.0, -150.0)] {
        turned(&mut driver, by);
        let shapes = flat(&driver.harness().seen().shapes);
        let flat_words = flat_captions(&shapes);
        if !flat_words.is_empty() {
            failures.push(format!("{by:?}: captions drawn as flat text: {flat_words:?}"));
        }
        let quads = pictured_quads(&shapes);
        if quads.is_empty() || quads.len() > 3 {
            failures.push(format!("{by:?}: {} captions laid on faces, 1 to 3 face the eye", quads.len()));
        }
        for quad in &quads {
            let at: Vec<Pos2> = quad.vertices.iter().map(|v| v.pos).collect();
            let off = (at[0].to_vec2() + at[2].to_vec2()) - (at[1].to_vec2() + at[3].to_vec2());
            if off.length() > PARALLELOGRAM {
                failures.push(format!("{by:?}: a caption's quadrilateral is no parallelogram: {at:?}"));
            }
        }
    }
    driver.quit();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// How near the view's forward axis comes to straight down after the turn to the top: the turn eases into its end.
const STRAIGHT_DOWN: f64 = 1e-6;

/// A CLICK ON A FACE OF THE VIEW CUBE TURNS THE VIEW TO IT, AND HOME TURNS IT BACK: the block at the opening view,
/// the top face of the cube clicked through a real frame - the view turns over the frames that follow until it looks
/// straight down; the home button under the cube clicked - it turns back to the view it opened at.
///
/// Reported behaviour: a click on the cube or on home started a turn that no frame moved on: the view stood still.
#[test]
fn a_click_on_a_face_of_the_view_cube_turns_the_view_to_it_and_home_turns_it_back() {
    let mut driver = start("cube-turns");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.settle().expect("settled");
    let seen = driver.view().expect("the 3D view");
    let opened = seen.camera;
    driver.look_from(qymcad_view::StandardView::Top).expect("the top of the cube clicked");
    let turned = driver.view().expect("the 3D view").camera;
    let down = turned.basis().forward.get().z;
    driver.look_from(qymcad_view::StandardView::Home).expect("home clicked");
    let back = driver.view().expect("the 3D view").camera;
    driver.quit();
    assert!(
        (down + 1.0).abs() < STRAIGHT_DOWN,
        "after the top face clicked the view looks along {down} of Z, not down"
    );
    let off = back.basis().forward.get() - opened.basis().forward.get();
    assert!(off.length() < STRAIGHT_DOWN, "home turned the view {off:?} off the view it opened at");
}

/// The words of the readout of the place at the right end of the line of messages: the one beginning with "X ".
fn place_readout(driver: &Driver) -> Option<String> {
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter_map(|node| node.label.clone().or_else(|| node.value.clone()))
        .find(|words| words.starts_with("X "))
}

/// THE LINE OF MESSAGES READS THE PLACE UNDER THE POINTER IN 3D AND THE SCALE OF A SHEET: the block, the pointer
/// resting over the middle of its top in the 3D view - the readout gives X, Y and Z, Z the height of the top, 10; a
/// sketch open on the top, the pointer over its sheet - the readout gives X and Y and the size of a cell of the grid
/// drawn, larger once the sheet is zoomed out. Reported behaviour: the 3D view showed no place, and nothing on a sheet
/// told the scale of its grid.
#[test]
fn the_line_of_messages_reads_the_place_under_the_pointer_in_3d_and_the_scale_of_a_sheet() {
    let mut driver = start("readout-place");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let top = driver.on_screen(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the top on screen");
    driver.rest_over(top);
    driver.settle().expect("settled");
    let in_space = place_readout(&driver);
    let cell = qymcad_phrase::Phrase::new(qymcad_phrase::key!("status-cell"))
        .with("size", qymcad_phrase::Arg::Text(String::new()));
    let cell_word = driver.harness().say(&cell).split_whitespace().next().unwrap_or_default().to_owned();
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top");
    let middle = driver.on_screen(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the sheet on screen");
    driver.rest_over(middle);
    driver.settle().expect("settled");
    let on_sheet = place_readout(&driver);
    // zoomed out, a cell of the grid drawn stands for more millimetres
    driver.wheel(middle, -40.0).expect("zoomed out");
    driver.settle().expect("settled");
    let zoomed_out = place_readout(&driver);
    driver.quit();
    let cell = |words: Option<&str>| {
        words.and_then(|words| words.split_whitespace().last()).and_then(|size| size.parse::<f64>().ok())
    };
    // the words of the readout, the padding of its columns let go
    let spoken = |words: &str| words.split_whitespace().collect::<Vec<_>>().join(" ");
    let space_ok = in_space.as_deref().is_some_and(|words| spoken(words).contains(" Z 10"));
    let sheet_ok = on_sheet.as_deref().is_some_and(|words| words.contains(&cell_word));
    let grows = cell(on_sheet.as_deref()).is_some_and(|near| cell(zoomed_out.as_deref()).is_some_and(|far| far > near));
    assert!(
        space_ok && sheet_ok && grows,
        "in 3D {in_space:?}; on the sheet {on_sheet:?}, zoomed out {zoomed_out:?}, a cell called {cell_word:?}"
    );
}

/// A place of the bar of a tool asked of the settings, and whether its head stands on top of the view.
struct BarPlaced {
    place: qymcad_settings::ToolBarPlace,
    on_top: bool,
}

/// THE OPTIONS OF A TOOL STAND WHERE THE SETTINGS PUT THEM: the program started with them on the command bar and in
/// the popup, the extrusion taken on the sketch of a rectangle - on the command bar, the head of the tool stands on it
/// at the top of the window; in the popup, it stands only inside the popup over its fields, the command bar hidden and
/// the view standing higher, where the bar stood. Reported behaviour: the options of a tool stood only on the command
/// bar, far from the values at the geometry; and with them in the popup the command bar stood on, empty.
#[test]
fn the_options_of_a_tool_stand_where_the_settings_put_them_and_the_command_bar_hides_with_the_popup() {
    use qymcad_settings::ToolBarPlace;
    let rows = [
        BarPlaced { place: ToolBarPlace::OnTop, on_top: true },
        BarPlaced { place: ToolBarPlace::InBox, on_top: false },
    ];
    let mut faults = Vec::new();
    let mut tops: Vec<f64> = Vec::new();
    for row in rows {
        let place = row.place;
        let mut driver = crate::start_with_settings(&format!("tool-bar-{place:?}"), |settings| {
            settings.layout.bar.tool_bar = place;
        });
        Fixture::RectangleSketch.build(&mut driver).expect("the sketch of a rectangle");
        let extrude = driver.tool("part", qymcad_tool::code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let head = driver.harness().held(|tool| tool.spec.head.name.clone()).expect("a tool in hand");
        let words = driver.say_message(&head);
        let on_top = driver.command_bar_shows(&words);
        let shown = !driver.widgets(&words).is_empty();
        let view_top = driver.view().expect("the 3D view").clear.min.y;
        driver.quit();
        let right = if row.on_top { on_top } else { !on_top && shown };
        if !right {
            faults.push(format!("{place:?}: the head {words:?} on the bar on top: {on_top}, shown: {shown}"));
        }
        tops.push(view_top);
    }
    // the command bar hidden in the popup's case: the view takes its strip
    if let [over_bar, popup] = tops.as_slice()
        && popup >= over_bar
    {
        faults.push(format!("the view stands at {popup} with the command bar hidden, not above {over_bar}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
