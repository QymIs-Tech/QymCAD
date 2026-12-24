//! THE STOCK A RUN STARTS FROM: the box of the setup whole, a round bar, a body, or what a setup before left - laid on
//! the grid of the block in the axes of the setup. The one job owned here: the untouched stock of a run.

use qymcad_math::{Length, Placement, Point2, Point3, Unit3};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{BlockAsk, BlockLeft, BlockRefusal, Column, Gap, Reach};

use crate::{BarAxis, CamRefusal, SetupLaid, StockForm};

/// WHAT A RUN STARTS FROM beside its setup: what the section does not hold of a body and of a rest.
#[derive(Clone, Copy, Debug)]
pub enum StockStart<'a> {
    /// The box or the bar of the setup ([`StockForm::Block`], [`StockForm::Bar`]): nothing more is needed. For a body
    /// or a rest whose shape is not read, the box whole: more stock than there is, a cut through air rather than one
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
    match (start, setup.form) {
        // what is told of the stock stands before the form it was sawn to
        (StockStart::Body(triangles), _) => Ok(BlockLeft::whole(ask).map_err(refused)?.standing(triangles, None)),
        (StockStart::Rest(before), _) => {
            let reading = RestReading::of(setup, before, cell);
            BlockLeft::columned(ask, |at| reading.column(at)).map_err(refused)
        }
        (StockStart::OfSetup, StockForm::Bar(axis)) => {
            BlockLeft::topped(ask, |at| bar_top(setup, axis, at)).map_err(refused)
        }
        (StockStart::OfSetup, StockForm::Block | StockForm::Body(_) | StockForm::Rest(_)) => {
            BlockLeft::whole(ask).map_err(refused)
        }
    }
}

/// The top of the round bar of `setup` over `at`: the bar fills the box of the stock across its axis.
fn bar_top(setup: SetupLaid, axis: BarAxis, at: Point2) -> Option<f64> {
    let span = setup.block;
    let middle = span.centre();
    let r = axis.size_in(span).diameter.mm / 2.0;
    match axis {
        BarAxis::Z => {
            let off = (at.x - middle.x).hypot(at.y - middle.y);
            (off <= r).then_some(span.max.z)
        }
        BarAxis::X | BarAxis::Y => {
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
    /// The bottom of the box of this setup.
    bottom: f64,
    /// How far down a column is walked a step: the side of a cell, so no wall of the rest a cell thick is stepped
    /// over.
    step: f64,
}

impl<'a> RestReading<'a> {
    /// The reading of `before` in the axes of `setup`, a column walked down by `cell`.
    fn of(setup: SetupLaid, before: RestBefore<'a>, cell: Length) -> RestReading<'a> {
        let up_here = setup.frame.rotation.apply_unit(Unit3::Z).get();
        let up_before = before.frame.rotation.apply_unit(Unit3::Z).get();
        RestReading {
            before,
            into_before: setup.frame.then(before.frame.inverse()),
            same_way: up_here.dot(up_before) >= 1.0 - qymcad_math::tol::SAME_WAY,
            top: setup.block.max.z,
            bottom: setup.block.min.z,
            step: cell.mm,
        }
    }

    /// THE MATERIAL OF THE REST in the column over `at` of this setup. Where both look down the same way the middle of
    /// the cell is carried into the axes of the setup before and the height left there carried back, with the gaps that
    /// column keeps. Where the parts were turned between them, the column is walked down from the top of this box a
    /// cell at a time, each point carried into the axes of the setup before: the first that stands in the material left
    /// there tops it, a step above, and every run of points under that top which stand in none is a gap of air - a
    /// pocket of the setup before seen from under or from a side - from its lowest point to its highest, the bottom of
    /// the box walked last: a step narrower at each end than the material either side. A cut the grid does not see is
    /// taken for material, never the material for a cut: a cut through air rather than a gouge unseen. A column that
    /// meets no material is empty.
    fn column(&self, at: Point2) -> Column {
        if self.same_way {
            let probe = self.into_before.point(Point3 { x: at.x, y: at.y, z: self.top });
            let left = self.before.left;
            let Some(cell) = left.grid().cell_under(probe.flat()) else { return Column::default() };
            let Some(height) = left.height(cell) else { return Column::default() };
            let back = |z: f32| self.into_before.inverse().point(Point3 { z: f64::from(z), ..probe }).z;
            let gaps = left
                .gaps(cell)
                .iter()
                .filter_map(|gap| Gap::new(Reach { from: back(gap.low()), to: back(gap.high()) }));
            let gaps = gaps.collect();
            return Column { top: Some(back(height)), gaps };
        }
        let mut column = Column::default();
        // the run of points in no material under the top walked so far, from its lowest up to its highest
        let mut air: Option<Reach> = None;
        for z in self.walk() {
            if self.in_material(self.into_before.point(Point3 { x: at.x, y: at.y, z })) {
                if column.top.is_none() {
                    column.top = Some((z + self.step).min(self.top));
                }
                column.gaps.extend(air.take().and_then(Gap::new));
            } else if column.top.is_some() {
                air = Some(air.map_or(Reach { from: z, to: z }, |run| Reach { from: z, to: run.to }));
            }
        }
        // air down to the bottom of the box is a gap too: the bottom itself is walked
        column.gaps.extend(air.and_then(Gap::new));
        column.gaps.reverse();
        column
    }

    /// The heights a column is walked at, from the top of the box down by steps of a cell, and its bottom last.
    fn walk(&self) -> impl Iterator<Item = f64> {
        let top = self.top;
        let bottom = self.bottom;
        let step = self.step;
        let steps = std::iter::successors(Some(top), move |z| Some(z - step)).take_while(move |z| *z > bottom);
        steps.chain(std::iter::once(bottom))
    }

    /// Whether `point`, in the axes of the setup before, stands in the material it left: in a column not cut through,
    /// over its bottom and under the height left over it, in no hollow of that column.
    fn in_material(&self, point: Point3) -> bool {
        let left = self.before.left;
        let Some(height) = left.height_over(point.flat()).map(f64::from) else { return false };
        let bottom = f64::from(left.bottom());
        height > bottom + super::GOUGED
            && point.z >= bottom - super::GOUGED
            && point.z <= height + super::GOUGED
            && !left.in_hollow(point)
    }
}
