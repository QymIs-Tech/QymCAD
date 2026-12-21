//! THE COPY OF THE HOUSING LAID WHERE THE PERSON WANTS IT IN THE CHAIN OF REAL USE: "Lay part" taken, the copy
//! clicked, its fields showing where it stands, set 20 further along X and turned a quarter, Enter; then undone. The
//! one job owned here: the steps that lay a part on the table.

use qymcad_math::{Point3, Span3};
use qymcad_tool::{Aim, FieldKey, code};

use super::holds;
use crate::check::{StepKind, Watch};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::fixture::machining::{first_copy_box, machining_section};

/// How far the copy is moved along X, mm.
const MOVED: f64 = 20.0;
/// How near a number a field shows is to the one meant: the fields show three decimals.
const SHOWN: f64 = 1e-3;

/// The point the first copy of the section is laid by: what the fields of "Lay part" show.
fn first_middle(driver: &Driver) -> Option<Point3> {
    Some(machining_section(driver)?.parts().next()?.part.middle())
}

/// Where the copy stood and where it stands after it was laid, and what the fields showed.
struct Laid {
    /// The point it was laid by, and its box, before.
    was: Option<Point3>,
    was_box: Option<Span3>,
    /// The same after.
    now: Option<Point3>,
    now_box: Option<Span3>,
    /// The field of X before anything was typed, and the field of the turn after Enter.
    shown_x: Option<f64>,
    shown_turn: Option<f64>,
}

impl Laid {
    /// Whether the fields showed where it stood and it stands 20 further along X turned a quarter: its point moved by
    /// 20 along X alone, its width and its depth changed places.
    fn as_asked(&self) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= SHOWN;
        let Some(was) = self.was else { return false };
        let Some(now) = self.now else { return false };
        let Some(was_box) = self.was_box else { return false };
        let Some(now_box) = self.now_box else { return false };
        self.shown_x.is_some_and(|x| near(x, was.x))
            && self.shown_turn.is_some_and(|turn| near(turn, 90.0))
            && near(now.x, was.x + MOVED)
            && near(now.y, was.y)
            && near(now_box.max.x - now_box.min.x, was_box.max.y - was_box.min.y)
            && near(now_box.max.y - now_box.min.y, was_box.max.x - was_box.min.x)
    }
}

/// THE COPY CLICKED AT `side` LAID BY THE TOOL: its field of X showing where it stands, that set 20 further and its
/// turn set to 90 ([`Laid::as_asked`]).
fn lay_the_housing(driver: &mut Driver, side: &Aim) -> Result<StepKind, DriverError> {
    let was = first_middle(driver);
    let was_box = first_copy_box(driver);
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part"))?;
    driver.settle()?;
    driver.click_aim(side)?;
    driver.settle()?;
    let shown_x = driver.field_number(&FieldKey::of(code!("move-x")));
    let goes = was.map_or(MOVED, |was| was.x + MOVED);
    driver.type_field(&FieldKey::of(code!("move-x")), &goes.to_string())?;
    driver.type_field(&FieldKey::of(code!("turn-z")), "90")?;
    driver.enter()?;
    driver.settle()?;
    let shown_turn = driver.field_number(&FieldKey::of(code!("turn-z")));
    driver.escape()?;
    driver.settle()?;
    let laid = Laid { was, was_box, now: first_middle(driver), now_box: first_copy_box(driver), shown_x, shown_turn };
    if laid.as_asked() { holds(driver, 1) } else { Err(DriverError::PartNotLaid { now: laid.now }) }
}

/// THE COPY OF THE HOUSING LAID BY THE TOOL "Lay part" AND THAT UNDONE.
pub(super) fn laid_and_undone(driver: &mut Driver, watch: &mut Watch, side: &Aim) {
    let laid = lay_the_housing(driver, side);
    watch.step(driver, "the copy of the housing set 20 further along X and turned to 90 by Lay part", laid);
    let back = driver.undo().and_then(|()| driver.settle()).and_then(|()| holds(driver, 1));
    watch.step(driver, "the laying of the housing undone", back.map(|_| StepKind::Undo));
}
