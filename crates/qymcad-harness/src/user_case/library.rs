//! THE LIBRARY PART OF THE CHAIN OF REAL USE: a block as high as a variable says, saved into the person's library and
//! put into another document, where the variable stands beside it and still says how high it is. The one job owned
//! here: those steps.

use qymcad::harness::SeenNode;
use qymcad_doc::{AnyId, FeatureCode};
use qymcad_math::{Point2, tol};
use qymcad_phrase::key;
use qymcad_tool::{FieldKey, code};
use qymcad_value::Ident;

use super::{RectangleSketch, body_box, part_tool, rectangle_sketch};
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::steps::{ASSEMBLY, Corners, plane_xy};
use crate::person::{NewDoc, ParamTyped, RowEntry, Typed};

/// The block: 20 x 20 on XY.
const SIDE: f64 = 20.0;
/// The variable its height reads.
const VARIABLE: &str = "tall";
/// The height it is made with, mm.
const MADE: f64 = 12.0;
/// The height the variable gives it in the other document, mm.
const CHANGED: f64 = 18.0;
/// The name it is saved under: no part of the shipped library goes by it.
const TITLE: &str = "Block of a variable";

/// A PART OF A VARIABLE CARRIED THROUGH THE LIBRARY, each move checked as a step: made in a new assembly, its height
/// typed as the variable; saved into the library from the menu of its row; put into another new assembly from the
/// window of the library, as high as it was made; its variable changed there, the part following.
pub(super) fn part_of_a_variable(driver: &mut Driver, watch: &mut Watch) {
    let new = driver.new_document(NewDoc::Assembly).map(|()| StepKind::File);
    watch.step(driver, "a new assembly for a part of a variable", new);
    let made = driver.run_named(ASSEMBLY, code!("new-part")).map(|()| StepKind::Edit);
    watch.step(driver, "a new part: the block of a variable", made);
    let part = driver.last_component();
    let named =
        in_params(driver, |driver| driver.add_param(&ParamTyped { name: VARIABLE, formula: &format!("{MADE}") }));
    watch.step(driver, "the variable tall added, 12", named.map(|()| StepKind::Edit));
    let corners = Corners { from: Point2::ORIGIN, to: Point2 { x: SIDE, y: SIDE } };
    let name = "the sketch of the block of a variable";
    rectangle_sketch(driver, watch, &RectangleSketch { name, place: plane_xy(), corners });
    let extruded = part.clone().and_then(|part| extruded_by_the_variable(driver, part));
    watch.step(driver, "the block extruded by its variable", extruded);
    let left = driver.finish_open().map(|()| StepKind::Look);
    watch.step(driver, "the block of a variable left", left);
    let saved = part.and_then(|part| saved(driver, part)).map(|()| StepKind::Look);
    watch.step(driver, "the block saved into the library", saved);
    let other = driver.new_document(NewDoc::Assembly).map(|()| StepKind::File);
    watch.step(driver, "another new assembly", other);
    let put = put_in(driver);
    watch.step(driver, "the block put in from the library with its variable", put);
    let changed = changed(driver);
    watch.step(driver, "the variable of the block put in made 18, the block following", changed);
}

/// The last sketch extruded by the variable; the block of `part` stands as high as it says.
fn extruded_by_the_variable(driver: &mut Driver, part: AnyId) -> Result<StepKind, DriverError> {
    let sketch = driver.last_node(Some(FeatureCode::Sketch))?;
    driver.select_row(sketch)?;
    let height = Typed { field: FieldKey::of(code!("length")), text: VARIABLE.to_owned() };
    part_tool(driver, code!("extrude"), Vec::new(), vec![height])?;
    driver.settle()?;
    stands(driver, part, MADE)
}

/// `part` saved into the library under [`TITLE`] from the menu of its row.
fn saved(driver: &mut Driver, part: AnyId) -> Result<(), DriverError> {
    let words = driver.row_words(part)?;
    driver.row_menu(RowEntry { words: &words, entry: key!("act-save-as-part") })?;
    // the dialog asks for the name in the one field showing the name of the part
    let shows =
        |node: &&SeenNode| node.value.as_deref().is_some_and(|value| !value.is_empty() && words.ends_with(value));
    let name = driver.text_fields().filter(shows).find_map(|node| node.bounds);
    driver.type_over(name.ok_or_else(|| DriverError::NoSuchWords { words: words.clone() })?, TITLE)?;
    driver.press(key!("io-save"))?;
    driver.settle()
}

/// The part of [`TITLE`] found in the window of the library and inserted; it stands as high as it was made, and its
/// variable came with it.
fn put_in(driver: &mut Driver) -> Result<StepKind, DriverError> {
    driver.menu(&[key!("menu-windows"), key!("win-parts-library")])?;
    driver.settle()?;
    let title = driver.say(key!("pl-title"));
    type_title(driver, &title)?;
    driver.settle()?;
    let window = window_of(driver, &title)?;
    let insert = driver.say(key!("win-insert"));
    driver.press_inside(window, &insert)?;
    driver.settle()?;
    driver.close_window(&title)?;
    let part = driver.last_component()?;
    stands(driver, part, MADE)
}

/// The variable of the part put in typed anew in the window of the parameters.
fn changed(driver: &mut Driver) -> Result<StepKind, DriverError> {
    in_params(driver, |driver| driver.type_param(&ParamTyped { name: VARIABLE, formula: &format!("{CHANGED}") }))?;
    let part = driver.last_component()?;
    stands(driver, part, CHANGED)
}

/// Whether the variable comes to `height` and the body of `part` stands as high.
fn stands(driver: &mut Driver, part: AnyId, height: f64) -> Result<StepKind, DriverError> {
    let variable = Ident::new(VARIABLE)
        .ok()
        .and_then(|name| driver.harness().read(|read| read.state().evaluation.number_of_name(&name).ok()).flatten());
    let body = body_box(driver, part).map(|span| span.max.z - span.min.z);
    let as_asked = |now: Option<f64>| now.is_some_and(|now| (now - height).abs() <= tol::HELD.mm);
    if as_asked(variable) && as_asked(body) {
        Ok(StepKind::Edit)
    } else {
        Err(DriverError::PartHeight { asked: height, variable, body })
    }
}

/// `act` done in the window of the parameters, opened for it and closed after it.
fn in_params(driver: &mut Driver, act: impl FnOnce(&mut Driver) -> Result<(), DriverError>) -> Result<(), DriverError> {
    driver.press(key!("wb-params"))?;
    driver.settle()?;
    act(driver)?;
    let title = driver.say(key!("win-params"));
    driver.close_window(&title)?;
    driver.settle()
}

/// Where the window titled `title` stands.
fn window_of(driver: &Driver, title: &str) -> Result<egui::Rect, DriverError> {
    driver.window(title).ok_or_else(|| DriverError::NoSuchWords { words: title.to_owned() })
}

/// [`TITLE`] typed into the topmost field of the window titled `title`: the name of a part being saved, the search of
/// the library.
fn type_title(driver: &mut Driver, title: &str) -> Result<(), DriverError> {
    let window = window_of(driver, title)?;
    let field = driver.top_field_in(window).ok_or_else(|| DriverError::NoSuchWords { words: title.to_owned() })?;
    driver.type_over(field, TITLE)
}
