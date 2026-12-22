//! The glyph of a joint in the view lit as its row in the list is: picked, or held by the tool in hand.

use super::{FIRST_HINGE, click_row};
use qymcad_harness::{Driver, Fixture};
use qymcad_tool::code;

use crate::start;

/// How many pixels of the window within 12 points of the glyph of a joint are in the colour of what is picked.
fn glyphs_lit(driver: &mut Driver) -> usize {
    let dots: Vec<qymcad_view::ScreenPoint> = driver
        .harness()
        .laid_over()
        .into_iter()
        .filter_map(|element| match (element.role, element.shape) {
            (qymcad_pick::ElementRole::Glyph(qymcad_doc::AnyId::Joint(_)), qymcad_pick::HitShape::Dot(at)) => Some(at),
            _ => None,
        })
        .collect();
    let active = driver.role_colour(qymcad_scheme::Role::Active).expect("the colours of the scheme");
    let picture = driver.harness().window_picture().expect("a picture of the window").picture;
    let size = picture.size();
    let mut lit = 0;
    for row in 0..size.height {
        for column in 0..size.width {
            let near =
                dots.iter().any(|at| (f64::from(column) - at.x).abs() <= 12.0 && (f64::from(row) - at.y).abs() <= 12.0);
            let shade = picture.at(qymcad_raster::PixelAt { column, row });
            if near && shade.is_some_and(|c| egui::Color32::from_rgb(c.r, c.g, c.b) == active) {
                lit += 1;
            }
        }
    }
    lit
}

/// THE RELATION LIGHTS THE GLYPH OF THE JOINT IT HOLDS, as the list lights its row: the relation taken with nothing
/// picked, no glyph of a joint is lit; the first hinge's row clicked and the pointer rested on an empty place of the
/// view (a pointer on the row lights the glyph as under the pointer), the glyph stands in the colour of what is picked
/// while the selection stays empty. Reported behaviour: the joint the relation took stood lit in the list and plain in
/// the view.
#[test]
fn the_relation_lights_the_glyph_of_the_joint_it_holds() {
    let mut driver = start("asm-relation-glyph");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    driver.take(&tool).expect("taken with nothing picked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let fresh = glyphs_lit(&mut driver);
    click_row(&mut driver, FIRST_HINGE);
    let clear = driver.view().expect("the view").clear;
    let empty = egui::pos2(qymcad_math::single(clear.min.x + 20.0), qymcad_math::single(clear.min.y + 20.0));
    driver.rest_over(empty);
    driver.calm_frames();
    let held = glyphs_lit(&mut driver);
    let selected = driver.harness().read(|read| read.selection().items().len());
    driver.quit();
    assert_eq!(fresh, 0, "GUARD: nothing held, no glyph lit");
    assert_eq!(selected, Some(0), "GUARD: the selection stays empty, the light is the tool's");
    assert!(held > 0, "the glyph of the hinge held is not lit");
}
