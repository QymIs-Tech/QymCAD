//! The facing: the top of a rectangle of stock taken off level by level, in straight rows along its longer side, the
//! cutter coming down and turning round clear of the stock. The one job owned here: the moves of a facing.

use qymcad_curve2::{OffsetSide, Segment2};
use qymcad_math::{Length, Point2, Point3, Span2, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::{Along, Layer, Stand, Way, layers, rapid, run, way_round};
use crate::entry::plunge;
use crate::piece::Piece;
use crate::{
    Between, Direction, EndMill, FeedRef, FeedTable, Heights, InputRefusal, Motion, Move, MoveKind, MoveRefusal,
    SpindleTurn, StepDown, Stepover, Toolpath, ToolpathWriter,
};

/// How far past the edge of the stock the side of the cutter stands where it comes down and turns round. Made only by
/// [`RunOut::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunOut {
    past: Length,
}

/// The farthest: 1000 mm, the reach of a large router table.
const MOST_RUN_OUT: Length = Length::mm(1000.0);

impl RunOut {
    /// 2 mm: clear of a stock cut a millimetre larger than it is written.
    pub const DEFAULT: RunOut = RunOut { past: Length::mm(2.0) };

    /// `past` the edge; nothing: the side of the cutter comes down along the edge.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::RunOutOutOfRange`] for a length not finite, below zero or past 1000 mm.
    pub fn new(past: Length) -> Result<RunOut, InputRefusal> {
        if (0.0..=MOST_RUN_OUT.mm).contains(&past.mm) {
            Ok(RunOut { past })
        } else {
            Err(InputRefusal::RunOutOutOfRange { run_out: past, most: MOST_RUN_OUT })
        }
    }

    /// How far.
    #[must_use]
    pub fn length(self) -> Length {
        self.past
    }
}

/// How far past the far edge of the stock the last row reaches, mm: a stock cut that much larger keeps no lip there.
const PAST_EDGE: f64 = 1.0;

/// The most rows a level is taken off by: a stock two metres wide half a millimetre at a time is 4000; more is a
/// stepover typed far too small.
const MOST_ROWS: u32 = 5000;

/// Which way the rows of a facing run. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FaceRows {
    /// There and back, the cutter never lifted within a level: climb on one row, conventional on the next.
    BothWays,
    /// Every row the way that cuts so, the cutter lifted and taken back between them.
    OneWay(Direction),
}

/// A facing asked.
#[derive(Clone, Copy, Debug)]
pub struct FaceJob {
    /// The rectangle taken off, in the plane of the cut.
    pub area: Span2,
    /// The cutter.
    pub tool: EndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How far each row stands from the one before at most: up to the width of the flat of the cutter.
    pub stepover: Stepover,
    /// How far past the edge the cutter runs at both ends of a row.
    pub run_out: RunOut,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Which way the rows run.
    pub rows: FaceRows,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
    /// How the cutter goes from one level to the next: lifted, or back over the level just cut to the start of the
    /// first row, past the edge, and down there.
    pub between: Between,
}

impl FaceJob {
    /// THE TOOLPATH OF THE FACING: at every level from the top down, rows along the longer side of the area, evenly
    /// spaced no farther apart than the stepover, the first taking one step off the near edge and the last reaching
    /// past the far one; a single row runs along the middle. The cutter comes down, turns round and rises clear of the
    /// area.
    ///
    /// # Errors
    ///
    /// [`FaceRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`] or [`InputRefusal::StepoverPastRow`] for
    /// values the facing cannot take, or for too many passes; [`FaceRefusal::TooManyRows`] for a stepover far too
    /// small; [`FaceRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, FaceRefusal> {
        self.tool.reaches(self.heights.depth()).map_err(FaceRefusal::Input)?;
        self.stepover.leaves_no_ridge(self.tool).map_err(FaceRefusal::Input)?;
        let levels = layers(self.heights, self.step_down).map_err(FaceRefusal::Input)?;
        let rows = self.rows_laid()?;
        let mut writer = ToolpathWriter::new(self.feeds);
        self.cut(&mut writer, &rows, &levels).map_err(FaceRefusal::Move)?;
        Ok(writer.finish())
    }

    /// The rows of a level in the order cut, each from where the cutter comes onto it to where it leaves it.
    fn rows_laid(&self) -> Result<Vec<Segment2>, FaceRefusal> {
        let Span2 { min, max } = self.area;
        let size = max - min;
        let lie = if size.x >= size.y { Lie::AlongX } else { Lie::AlongY };
        let Sides { along, across } = lie.sides(size);
        let step = self.stepover.length().mm;
        let flat = self.tool.flat_radius().mm;
        let offsets: Vec<f64> = if across <= step + tol::SAME_POINT.mm {
            vec![across / 2.0]
        } else {
            let wanted = Stride { span: across + PAST_EDGE, step };
            let count = steps_of(wanted, CountRange { min: 1, max: MOST_ROWS });
            let count = count.ok_or(FaceRefusal::TooManyRows { most: MOST_ROWS })?;
            let even = (across + PAST_EDGE) / f64::from(count);
            (1..=count).map(|row| f64::from(row) * even - flat).collect()
        };
        let off = self.tool.radius().mm + self.run_out.past.mm;
        let row = |across: f64| {
            let at = |along| min + lie.lay(Sides { along, across });
            Segment2 { from: at(-off), to: at(along + off) }
        };
        let mut way = self.first_way(lie);
        let mut rows = Vec::with_capacity(offsets.len());
        for across in offsets {
            let Segment2 { from, to } = row(across);
            rows.push(match way {
                Way::Along => Segment2 { from, to },
                Way::Against => Segment2 { from: to, to: from },
            });
            if self.rows == FaceRows::BothWays {
                way = match way {
                    Way::Along => Way::Against,
                    Way::Against => Way::Along,
                };
            }
        }
        Ok(rows)
    }

    /// The way the first row runs, the stock not cut yet standing past it across the area: to the left of a row along
    /// +X, to the right of one along +Y. A facing there and back climbs on its first row.
    fn first_way(&self, lie: Lie) -> Way {
        let direction = match self.rows {
            FaceRows::BothWays => Direction::Climb,
            FaceRows::OneWay(direction) => direction,
        };
        let cutter = match lie {
            Lie::AlongX => OffsetSide::Right,
            Lie::AlongY => OffsetSide::Left,
        };
        way_round(direction, self.spindle, Stand::Beside(cutter))
    }

    /// The moves: every row of every level in its turn, from the clearance over the first to the clearance over the
    /// last. Staying down, the cutter goes from the end of a level back over it to the start of its first row - the
    /// level is taken off over the whole area and past its edges, and that start stands past the edge, clear of the
    /// stock - and straight down there to the next.
    fn cut(&self, writer: &mut ToolpathWriter, rows: &[Segment2], levels: &[Layer]) -> Result<(), MoveRefusal> {
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else { return Ok(()) };
        writer.push(rapid(MoveKind::Rapid, Point3::at(first.from, self.heights.clearance()))?)?;
        let mut above: Option<f64> = None;
        for (at, layer) in levels.iter().enumerate() {
            self.onto(writer, above, Point3::at(first.from, layer.z))?;
            run(writer, Along { kind: MoveKind::Cut, pieces: &[Piece::Line(*first)], z: layer.z })?;
            for pair in rows.windows(2) {
                let [before, row] = pair else { continue };
                self.across(writer, before.to, Point3::at(row.from, layer.z))?;
                run(writer, Along { kind: MoveKind::Cut, pieces: &[Piece::Line(*row)], z: layer.z })?;
            }
            let more = at + 1 < levels.len();
            above = (more && self.between == Between::StayDown).then_some(layer.z);
            if above.is_none() {
                self.lift(writer, last.to)?;
            }
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(last.to, self.heights.clearance()))?)
    }

    /// Onto the start of the first row of a level at `to`: back over the level cut at `above`, where the cutter stayed
    /// down there, and straight down; else from over it at the retract plane.
    fn onto(&self, writer: &mut ToolpathWriter, above: Option<f64>, to: Point3) -> Result<(), MoveRefusal> {
        match above {
            Some(z) => {
                let back = Point3::at(to.flat(), z);
                writer.push(Move::new(MoveKind::LeadIn, Motion::Line { to: back, feed: FeedRef::Cut })?)?;
                plunge(writer, to)
            }
            None => self.down(writer, to),
        }
    }

    /// From the end of a row at `from` to the start of the next at `to`, clear of the stock: at its level there and
    /// back, over the stock one way.
    fn across(&self, writer: &mut ToolpathWriter, from: Point2, to: Point3) -> Result<(), MoveRefusal> {
        match self.rows {
            FaceRows::BothWays => writer.push(Move::new(MoveKind::LeadIn, Motion::Line { to, feed: FeedRef::Cut })?),
            FaceRows::OneWay(_) => {
                self.lift(writer, from)?;
                self.down(writer, to)
            }
        }
    }

    /// Over `to` at the retract plane and down to it, clear of the stock.
    fn down(&self, writer: &mut ToolpathWriter, to: Point3) -> Result<(), MoveRefusal> {
        writer.push(rapid(MoveKind::Rapid, Point3::at(to.flat(), self.heights.retract()))?)?;
        plunge(writer, to)
    }

    /// Up to the retract plane over `at`.
    fn lift(&self, writer: &mut ToolpathWriter, at: Point2) -> Result<(), MoveRefusal> {
        writer.push(rapid(MoveKind::Retract, Point3::at(at, self.heights.retract()))?)
    }
}

/// Which axis the rows run along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lie {
    AlongX,
    AlongY,
}

/// A step seen from the rows: along them and across them.
#[derive(Clone, Copy)]
struct Sides {
    along: f64,
    across: f64,
}

impl Lie {
    /// `step` seen from the rows.
    fn sides(self, step: Vec2) -> Sides {
        match self {
            Lie::AlongX => Sides { along: step.x, across: step.y },
            Lie::AlongY => Sides { along: step.y, across: step.x },
        }
    }

    /// The step seen from the rows as `sides`.
    fn lay(self, sides: Sides) -> Vec2 {
        let Sides { along, across } = sides;
        match self {
            Lie::AlongX => Vec2 { x: along, y: across },
            Lie::AlongY => Vec2 { x: across, y: along },
        }
    }
}

/// Why a facing was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceRefusal {
    /// More rows than a level is taken off by: a stepover far too small.
    TooManyRows {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}
