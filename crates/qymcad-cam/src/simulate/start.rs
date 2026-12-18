//! THE STOCK A RUN STARTS FROM: the box of the setup whole, a round bar, a body, or what a setup before left - laid on
//! the grid of the block in the axes of the setup. The one job owned here: the untouched stock of a run.

use qymcad_math::{Length, Placement, Point2, Point3, Unit3};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{BlockAsk, BlockLeft, BlockRefusal};

use crate::{BarAxis, CamRefusal, SetupLaid, StockForm};

/// WHAT A RUN STARTS FROM beside its setup: what the section does not hold of a body and of a rest.
#[derive(Clone, Copy, Debug)]
pub enum StockStart<'a> {
    /// The box or the bar of the setup ([`StockForm::Block`], [`StockForm::Bar`]): nothing more is needed. For a body
    /// or
    /// a rest whose shape is not read, the box whole: more stock than there is, a cut through air rather than one
    /// unseen.
    OfSetup,
    /// A body: its triangles in the axes of the setup.
    Body(&'a [Triangle3]),
    /// What a setup before left.
    Rest(RestBefore<'a>),
}

/// THE STOCK A SETUP BEFORE LEFT, as this setup reads it.
#[derive(Clone, Copy, Debug)]
pub struct RestBefore<'a> {
    /// Its stock at the end of its run, in its own axes.
    pub left: &'a BlockLeft,
    /// Its axes in the world ([`SetupLaid::frame`] of the setup before).
    pub frame: Placement,
}

/// THE STOCK OF `setup` UNTOUCHED, laid in cells of `cell` from `start`.
///
/// # Errors
///
/// [`CamRefusal::Block`] for a box that lays no grid.
pub(crate) fn untouched(setup: SetupLaid, cell: Length, start: StockStart<'_>) -> Result<BlockLeft, CamRefusal> {
    let refused = |block: BlockRefusal| CamRefusal::Block { block };
    let ask = BlockAsk { span: setup.block, cell };
    match setup.form {
        StockForm::Bar(axis) => return BlockLeft::topped(ask, |at| bar_top(setup, axis, at)).map_err(refused),
        StockForm::Block | StockForm::Body(_) | StockForm::Rest(_) => {}
    }
    match start {
        StockStart::OfSetup => BlockLeft::whole(ask).map_err(refused),
        StockStart::Body(triangles) => Ok(BlockLeft::whole(ask).map_err(refused)?.standing(triangles)),
        StockStart::Rest(before) => {
            let reading = RestReading::of(setup, before);
            BlockLeft::topped(ask, |at| reading.top(at)).map_err(refused)
        }
    }
}

/// The top of the round bar of `setup` over `at`: the bar fills the box of the stock across its axis.
fn bar_top(setup: SetupLaid, axis: BarAxis, at: Point2) -> Option<f64> {
    let span = setup.block;
    let middle = span.centre();
    match axis {
        BarAxis::Z => {
            let r = 0.5 * (span.max.x - span.min.x);
            let off = (at.x - middle.x).hypot(at.y - middle.y);
            (off <= r).then_some(span.max.z)
        }
        BarAxis::X | BarAxis::Y => {
            let r = 0.5 * (span.max.z - span.min.z);
            let off = match axis {
                BarAxis::X => at.y - middle.y,
                BarAxis::Y | BarAxis::Z => at.x - middle.x,
            };
            (off.abs() <= r).then(|| middle.z + (r * r - off * off).sqrt())
        }
    }
}

/// THE REST OF A SETUP BEFORE READ IN THE AXES OF THIS ONE, the carrying worked out once for every cell.
struct RestReading<'a> {
    before: RestBefore<'a>,
    /// This setup's axes into the axes of the setup before.
    into_before: Placement,
    /// Whether both look down the same way.
    same_way: bool,
    /// The top of the box of this setup.
    top: f64,
}

impl<'a> RestReading<'a> {
    /// The reading of `before` in the axes of `setup`.
    fn of(setup: SetupLaid, before: RestBefore<'a>) -> RestReading<'a> {
        let up_here = setup.frame.rotation.apply_unit(Unit3::Z).get();
        let up_before = before.frame.rotation.apply_unit(Unit3::Z).get();
        RestReading {
            before,
            into_before: setup.frame.then(before.frame.inverse()),
            same_way: up_here.dot(up_before) >= 1.0 - qymcad_math::tol::SAME_WAY,
            top: setup.block.max.z,
        }
    }

    /// THE TOP OF THE REST over `at` of this setup. The middle of the cell is carried into the axes of the setup
    /// before; where both look down the same way the height left there is carried back. Where the parts were turned
    /// between them, a column of the setup before that still stands over its bottom is material all through, and
    /// where it was cut through there is none: a height map sees from above only, so a cut on a side is not seen and
    /// the stock is taken as more than it is, never less - a cut through air rather than a gouge unseen.
    fn top(&self, at: Point2) -> Option<f64> {
        let probe = self.into_before.point(Point3 { x: at.x, y: at.y, z: self.top });
        let height = f64::from(self.before.left.height_over(probe.flat())?);
        if self.same_way {
            let at_height = Point3 { z: height, ..probe };
            return Some(self.into_before.inverse().point(at_height).z);
        }
        let bottom = f64::from(self.before.left.bottom());
        (height > bottom + super::GOUGED).then_some(self.top)
    }
}
