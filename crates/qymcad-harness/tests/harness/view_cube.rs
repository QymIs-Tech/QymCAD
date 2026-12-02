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
    let size = qymcad_settings::ViewcubeSize::default();
    cube_face_clicked(&mut driver, qymcad_view::StandardView::Top);
    let seen = driver.view().expect("the 3D view");
    let turned = seen.camera;
    let down = turned.basis().forward.get().z;
    let home = qymcad_view::CubeLayout::of(seen.clear, turned.basis(), size).home_button();
    let home = qymcad_ui::pos_of(home.centre());
    driver.click(home).expect("home clicked");
    let back = driver.view().expect("the 3D view").camera;
    driver.quit();
    assert!(
        (down + 1.0).abs() < STRAIGHT_DOWN,
        "after the top face clicked the view looks along {down} of Z, not down"
    );
    let off = back.basis().forward.get() - opened.basis().forward.get();
    assert!(off.length() < STRAIGHT_DOWN, "home turned the view {off:?} off the view it opened at");
}

/// A FACE OF THE VIEW CUBE CLICKED through a real frame, at the middle of the face as the cube lays it, and the turn
/// waited for: the view then looks from that side.
pub(crate) fn cube_face_clicked(driver: &mut Driver, view: qymcad_view::StandardView) {
    let seen = driver.view().expect("the 3D view");
    let cube = qymcad_view::CubeLayout::of(seen.clear, seen.camera.basis(), qymcad_settings::ViewcubeSize::default());
    let face = qymcad_view::viewcube_zones().iter().find(|zone| zone.view == view).expect("the face of the cube");
    // the middle of the face as the cube lays it: the mean of its corners on the screen
    let corners: Vec<qymcad_view::ScreenPoint> = face.polygon.iter().map(|p| cube.project(*p).screen).collect();
    let middle = qymcad_view::ScreenPoint {
        x: corners.iter().map(|c| c.x).sum::<f64>() / f64::from(qymcad_value::count32(corners.len())),
        y: corners.iter().map(|c| c.y).sum::<f64>() / f64::from(qymcad_value::count32(corners.len())),
    };
    // a click settles, and settling waits for the turn to arrive
    driver.click(qymcad_ui::pos_of(middle)).expect("the face of the cube clicked");
}
