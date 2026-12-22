//! THE SETUP OF THE HOUSING CHANGED IN THE CHAIN OF REAL USE: reopened by its row of the plan, its side margin typed
//! and its zero put on a ball; reopened again and set down on a side of the housing, its X along an edge of that side,
//! and that undone; its tick in the plan taken off and put on again. The one job owned here: the steps that change the
//! setup of the Machining or how it is shown.

use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use super::holds;
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::{DriverError, PathPixels};
use crate::fixture::machining::{machining_section, plan_row_words};
use crate::user_case::{HOUSING_DEPTH, HOUSING_TALLER, HOUSING_WIDTH};

/// THE SETUP REOPENED FROM ITS ROW OF THE PLAN AND CHANGED: its row double-clicked, its side margin typed 5, Enter -
/// the one setup has the side margin 5.
fn change_the_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let words = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&words)?;
    driver.settle()?;
    driver.type_field(&FieldKey::of(code!("side")), "5")?;
    // the zero put on the middle of the top of the stock by its ball
    let ball = qymcad_tool::HandleKey::of(code!("zero-middle-middle-most"));
    let top = Point3 { x: HOUSING_WIDTH / 2.0, y: HOUSING_DEPTH / 2.0, z: HOUSING_TALLER };
    driver.click_aim(&Aim::Handle { handle: ball, near: top })?;
    driver.settle()?;
    driver.enter()?;
    driver.settle()?;
    let setup = machining_section(driver).and_then(|section| section.setups().next().map(|entry| entry.setup.clone()));
    let side = setup.as_ref().and_then(|setup| Some(setup.stock.margins()?.side().mm));
    let zero = setup.map(|setup| setup.zero);
    let five = side.is_some_and(|side| (side - 5.0).abs() <= qymcad_math::tol::SAME_POINT.mm);
    let middle_of_top =
        qymcad_cam::BoxPoint { x: qymcad_cam::Along::Middle, y: qymcad_cam::Along::Middle, z: qymcad_cam::Along::Most };
    if five && zero == Some(qymcad_cam::ZeroAt::Stock(middle_of_top)) {
        holds(driver, 2)
    } else {
        Err(DriverError::SetupNotChanged { side, zero })
    }
}

/// THE SETUP OF THE HOUSING CHANGED: reopened by its row, side margin 5 and the zero on the middle of its top; reopened
/// again, set down on the side `side` with its X along the top edge of it, and that undone.
pub(super) fn change_and_set_down(driver: &mut Driver, watch: &mut Watch, side: &Aim) {
    let changed = change_the_setup(driver);
    watch.step(driver, "the setup reopened by its row, side margin 5, the zero on the middle of its top", changed);
    let by_edge = set_down_by_an_edge(driver, side);
    watch.step(driver, "the setup reopened, set down on the side of the housing, X along its top edge", by_edge);
    let stood_again = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 2));
    watch.step(driver, "the setup set down again as it was by an undo", stood_again.map(|_| StepKind::Undo));
}

/// THE SETUP SET DOWN BY A FACE, ITS X ALONG AN EDGE: reopened by its row, "On a face", the side `side` of the housing
/// clicked, X "Along an edge" and the top edge of that side clicked, Enter - the setup stands on that side, its X
/// along the edge (the world's Y).
fn set_down_by_an_edge(driver: &mut Driver, side: &Aim) -> Result<StepKind, DriverError> {
    let words = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&words)?;
    driver.settle()?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("from")), choice: ChoiceKey::of(code!("face")) })?;
    driver.click_aim(side)?;
    driver.settle()?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("x-way")), choice: ChoiceKey::of(code!("x-along")) })?;
    driver.click_aim(&Aim::Edge(Point3 { x: HOUSING_WIDTH, y: HOUSING_DEPTH / 2.0, z: HOUSING_TALLER }))?;
    driver.settle()?;
    driver.enter()?;
    driver.settle()?;
    let face = machining_section(driver).and_then(|section| match section.setups().next()?.setup.side {
        side @ qymcad_cam::SetupSide::OnFace(_) => Some(side),
        qymcad_cam::SetupSide::Top | qymcad_cam::SetupSide::Bottom => None,
    });
    let x = face.map(|side| side.turn().apply_unit(qymcad_math::Unit3::X));
    if x.is_some_and(|x| x.get().cross(qymcad_math::Unit3::Y.get()).length() <= qymcad_math::tol::SAME_WAY) {
        holds(driver, 2)
    } else {
        Err(DriverError::SetupNotSetDown { x })
    }
}

/// How many pixels of the colour of a cut a view of a setup with its tick off may still hold: measured, the paths of
/// the housing stand in 12135 pixels and none is left with the tick off; the edges of the stock and of the part drawn
/// smooth may come near that colour in a few.
const HIDDEN_AT_MOST: usize = 10;

/// THE TICK OF THE SETUP TAKEN OFF IN THE PLAN AND PUT ON AGAIN: its paths go from the view with it and come back as
/// they were; the document is not changed.
pub(super) fn hide_and_show_the_setup(driver: &mut Driver) -> Result<StepKind, DriverError> {
    let words = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    let cut = [qymcad_scheme::Role::ToolpathCut];
    let shown = driver.pixels_of(&cut)?;
    driver.press_row_tick(&words)?;
    let hidden = driver.pixels_of(&cut)?;
    driver.press_row_tick(&words)?;
    let back = driver.pixels_of(&cut)?;
    if hidden <= HIDDEN_AT_MOST && back == shown && shown > HIDDEN_AT_MOST {
        Ok(StepKind::Look)
    } else {
        Err(DriverError::NotHidden { cut: PathPixels { shown, hidden, back } })
    }
}
