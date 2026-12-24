//! THE PARALLEL FINISHING OF A SURFACE: straight rows seen from above, each lowered onto the part, evenly apart or as
//! near as a ridge asked between them needs. The one job owned here: the rows of a finishing, where they run and where
//! more are laid between them; how low the cutter stands is asked of [`Dropped`].
//!
//! A distance of a level floor leaves higher ridges where the surface leans across the rows. With a ridge asked every
//! place between two rows is weighed: the point as high over the touch of a cutter standing there as the ridge may be
//! is taken off by a row, or one more is laid through it, there alone, and again between those. A relief keeps the rows
//! of its floor on its floor and gets more on its slopes.
//!
//! Beside an inner corner the cutter jumps from one side of it to the other, and slivers of a higher ridge stay there:
//! at the foot of a dome 0.3 % of the places kept up to 1.6 times the ridge asked. A corner is finished along itself.

use std::cell::Cell;

use qymcad_curve2::{OffsetSide, Span};
use qymcad_math::{Angle, Length, Point2, Point3, Unit2, Vec2, Vec3, tol};
use qymcad_threads::Handed;
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::{Stand, Way, way_round};
use crate::entry::plunge;
use crate::input::positive;
use crate::link::{Gap, Links, Low, TooHigh, away, fed_along, under_flight};
use crate::over::{Over, held_over};
use crate::surface::{Dropped, Followed, Leave, Rest, SurfaceRefusal};
use crate::{
    CutterSwept, Direction, FaceRows, FeedTable, Heights, InputRefusal, MoveKind, MoveRefusal, Scallop, SlopeRange,
    SpindleTurn, Stepover, Toolpath, ToolpathWriter,
};

mod bounds;
mod frame;
mod laid;
mod order;
mod runs;

use bounds::Stands;
use frame::{RowFrame, RowPlace};
use laid::{RowRun, RowSet, Weighed};
use order::{RowWay, in_order};
use runs::{Look, runs_where};

/// The most rows one way: two metres 0.1 mm apart.
const ROWS: CountRange = CountRange { min: 1, max: 20_000 };

/// The steepest surface more rows are laid on, deg: past it a wall is finished level by level, not by rows.
const STEEPEST_FILLED: f64 = 80.0;

/// The share of a ridge asked its rows may stray by, where the tolerance is no finer: the ridge is held a tenth lower
/// than asked and the tenth is given to the straying.
const STRAY_OF_SCALLOP: f64 = 0.1;

/// How much under the ridge held the rows of a level floor are laid for, in strayings of the path: at the ridge itself
/// a rounding would ask for a second set of rows all over the floor.
const SLACK: f64 = 1.0;

/// How far apart rows stand, as the person asked it: one of the two is typed, the other follows from the cutter
/// ([`RowsApart::on_level`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowsApart {
    /// Evenly, this far seen from above, whatever the slope.
    Step(Stepover),
    /// As far as leaves no ridge higher than this: the distance of a level floor, closer where the surface leans across
    /// the rows.
    Scallop(Scallop),
}

impl RowsApart {
    /// HOW FAR APART THE ROWS of `form` stand on a level floor. Two cutters `s` apart meet `s / 2` off their axes, so
    /// the ridge between them is as high as the bottom stands there ([`CutterSwept::over`]).
    #[must_use]
    pub fn on_level(self, form: CutterSwept) -> Length {
        match self {
            RowsApart::Step(step) => step.length(),
            RowsApart::Scallop(scallop) => Length::mm(2.0 * form.wide_at(scallop.height().mm)),
        }
    }
}

/// A parallel finishing asked.
#[derive(Clone, Copy, Debug)]
pub struct ParallelJob<'a> {
    /// The cutter over the part, with what it leaves on it.
    pub over: Dropped<'a>,
    /// How far apart they stand.
    pub apart: RowsApart,
    /// The way they run, from +X.
    pub angle: Angle,
    /// There and back, or every one the same way.
    pub rows: FaceRows,
    /// The slopes cut.
    pub slopes: SlopeRange,
    /// The longest way the cutter goes low from the end of a run to the next, seen from above; farther it is lifted.
    pub low_within: Length,
    /// How far the path strays from the surface.
    pub tolerance: Length,
    /// The heights: the bottom is as low as the tip goes, the top is not read - the surface says where the material
    /// ends.
    pub heights: Heights,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
}

/// Why a surface finishing was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParallelRefusal {
    /// The cutter may stand nowhere: the part has no place, or none of a slope asked.
    NothingToCut,
    /// More rows than are laid one way: a distance far too small.
    TooManyRows {
        /// The most.
        most: u32,
    },
    /// The part stands as high as the plane the cutter flies at or higher.
    PartOverRetract {
        /// The highest the tip runs, Z.
        part: f64,
        /// The height it feeds from, Z.
        feed: f64,
    },
    /// The part, the cutter or the tolerance is not one a path is laid by.
    Surface(SurfaceRefusal),
    /// A value refused as an input.
    Input(InputRefusal),
    /// The path was stopped before it was laid.
    Stopped,
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

/// How steep the surface is a cutter rests on.
fn slope_of(rest: Rest) -> Angle {
    Angle::radians(rest.normal.get().z.clamp(-1.0, 1.0).acos())
}

/// What the rows of a finishing are laid by.
struct Laying<'a, 'j> {
    job: &'j ParallelJob<'a>,
    stands: Stands<'a>,
    /// The distance of the rows laid first, at most, mm.
    apart: f64,
    /// The ridge held, mm.
    ridge: f64,
    /// How far the rows stray at most.
    stray: Length,
    /// How a row is followed to that.
    followed: Followed,
}

/// How far apart the rows laid first stand, the ridge held and how far the rows stray, mm.
struct Spaced {
    apart: f64,
    ridge: f64,
    stray: f64,
}

/// Whether the surface under a place is cut, asked by the threads the rows are laid on; given what held the cutter at
/// the place of the line before ([`Dropped::rest_near`]).
type CutAt<'a> = &'a (dyn Fn(Point2, &Near) -> bool + Sync);

/// The triangle that held the cutter at the place before.
type Near = Cell<Option<u32>>;

/// Where rows are laid, and whether they are wanted no more.
#[derive(Clone, Copy)]
struct Where<'a> {
    cut: CutAt<'a>,
    stopped: &'a dyn Fn() -> bool,
}

/// A line a row is laid along.
struct Line {
    offset: f64,
    /// The stations it is laid in at most.
    within: Span,
    /// How far apart the rows of its kind stand, mm: a patch of a ridge between them is about as long.
    apart: f64,
}

/// Rows evenly apart, and the lines through the middle between them.
struct Even {
    rows: RowSet,
    middles: Vec<Line>,
}

impl ParallelJob<'_> {
    /// THE TOOLPATH OF THE FINISHING: the rows and those laid between them, cut from run to run; from the clearance
    /// over the first to the clearance over the last. `stopped` is asked at every row.
    ///
    /// # Errors
    ///
    /// [`ParallelRefusal::Input`] with [`InputRefusal::StepoverPastTool`] for rows wider apart than the cutter and
    /// [`InputRefusal::NotFinite`] for a number of the job that is none; [`ParallelRefusal::PartOverRetract`];
    /// [`ParallelRefusal::TooManyRows`]; [`ParallelRefusal::NothingToCut`]; [`ParallelRefusal::Stopped`] once `stopped`
    /// says so; [`ParallelRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<Toolpath, ParallelRefusal> {
        self.checked()?;
        let stands = Stands::of(&self.over)?;
        let laying = Laying::of(self, stands)?;
        let rows = laying.every_row(stopped)?;
        if rows.runs.is_empty() {
            return Err(ParallelRefusal::NothingToCut);
        }
        let mut writer = ToolpathWriter::new(self.feeds);
        laying.cut(&mut writer, &rows, stopped)?;
        Ok(writer.finish())
    }

    /// The values of the job weighed against the cutter and the part.
    fn checked(&self) -> Result<(), ParallelRefusal> {
        let most = Length::mm(2.0 * self.over.cutter().radius.mm);
        if let RowsApart::Step(step) = self.apart
            && step.length().mm > most.mm + tol::SAME_POINT.mm
        {
            return Err(ParallelRefusal::Input(InputRefusal::StepoverPastTool { stepover: step.length(), most }));
        }
        let sized = positive(self.tolerance.mm) && self.low_within.mm.is_finite() && self.low_within.mm >= 0.0;
        if !(sized && self.angle.to_radians().is_finite()) {
            return Err(ParallelRefusal::Input(InputRefusal::NotFinite));
        }
        under_flight(&self.over, self.heights)
            .map_err(|TooHigh { part, feed }| ParallelRefusal::PartOverRetract { part, feed })
    }

    /// The way the runs are cut: the rows laid from the right of the first to its left, the material not cut yet on the
    /// left of each.
    fn way(&self) -> RowWay {
        match self.rows {
            FaceRows::BothWays => RowWay::Either,
            FaceRows::OneWay(direction) => RowWay::One(one_way(direction, self.spindle)),
        }
    }
}

/// The way of its stations a row is run every time, the material not cut yet to its left.
fn one_way(direction: Direction, spindle: SpindleTurn) -> Way {
    way_round(direction, spindle, Stand::Beside(OffsetSide::Right))
}

/// The step from the place of the part a cutter is kept off to the cutter itself, held up there along `up`: what is
/// left square to the surface, and the rest of the larger leave sideways or in height ([`Leave`]).
fn stood_off(leave: Leave, up: Vec3) -> Vec3 {
    let even = leave.side.mm.min(leave.floor.mm);
    let level = Vec2 { x: up.x, y: up.y }.unit().map_or(Vec2 { x: 0.0, y: 0.0 }, Unit2::get);
    let aside = level * (leave.side.mm - even);
    up * even + Vec3 { x: aside.x, y: aside.y, z: leave.floor.mm - even }
}

impl<'a, 'j> Laying<'a, 'j> {
    /// What the rows of `job` are laid by, the centre kept to `stands`.
    ///
    /// # Errors
    ///
    /// The refusal of [`Dropped::followed`].
    fn of(job: &'j ParallelJob<'a>, stands: Stands<'a>) -> Result<Laying<'a, 'j>, ParallelRefusal> {
        let form = job.over.cutter();
        let asked = job.tolerance.mm;
        let Spaced { apart, ridge, stray } = match job.apart {
            RowsApart::Step(step) => {
                let apart = step.length().mm;
                let ridge = form.over((apart / 2.0).min(form.radius.mm));
                Spaced { apart, ridge, stray: asked }
            }
            RowsApart::Scallop(scallop) => {
                let stray = asked.min(scallop.height().mm * STRAY_OF_SCALLOP);
                let ridge = scallop.height().mm - stray;
                // the rows stray too: a level floor laid for a ridge lower by that asks no row more
                let apart = 2.0 * form.wide_at(ridge - SLACK * stray);
                Spaced { apart, ridge, stray }
            }
        };
        let stray = Length::mm(stray);
        let followed = job.over.followed(stray).map_err(ParallelRefusal::Surface)?;
        Ok(Laying { job, stands, apart, ridge, stray, followed })
    }

    /// The rows evenly apart and those laid between them.
    fn every_row(&self, stopped: &dyn Fn() -> bool) -> Result<RowSet, ParallelRefusal> {
        let cut = |at: Point2, near: &Near| self.cuts(at, near);
        let where_cut = Where { cut: &cut, stopped };
        self.filled(self.rows(RowFrame::at_angle(self.job.angle), where_cut)?, where_cut)
    }

    /// Whether the surface under the tip at `at` is of a slope cut and the centre may stand there: with every slope cut
    /// any part under the cutter says so, and the highest of it is not looked for.
    fn cuts(&self, at: Point2, near: &Near) -> bool {
        if self.job.slopes == SlopeRange::EVERY {
            self.stands.holds(at) && self.job.over.meets_at(at)
        } else {
            self.cut_at(at, near).is_some()
        }
    }

    /// Where the cutter rests at `at`, if the surface there is of a slope cut and the centre may stand there.
    fn cut_at(&self, at: Point2, near: &Near) -> Option<Rest> {
        let rest = self.stands.holds(at).then(|| self.job.over.rest_near(at, near)).flatten();
        rest.filter(|rest| self.job.slopes.takes(slope_of(*rest)))
    }

    /// Whether the tip of the cutter has a flat: past its axis then, not on it, it touches a curved part.
    fn has_flat(&self) -> bool {
        let cutter = self.job.over.cutter();
        cutter.tip_radius().mm > cutter.corner().mm + tol::SAME_POINT.mm
    }

    /// How a row of those `apart` from each other is looked at: often enough for the ends of what is cut of it and for
    /// a ridge between two rows, and runs a cutter bridges made one.
    fn look(&self, apart: f64) -> Look {
        let radius = self.job.over.cutter().radius.mm;
        let every = if self.job.slopes == SlopeRange::EVERY { radius } else { radius / 2.0 };
        Look { every: every.min(apart), join: self.apart }
    }

    /// THE ROWS EVENLY APART over all that may be stood at, where the surface is cut.
    fn rows(&self, frame: RowFrame, on: Where<'_>) -> Result<Even, ParallelRefusal> {
        let Some(all) = frame.round(self.stands.corners()) else {
            let rows = RowSet::of(frame, self.apart, Vec::new());
            return Ok(Even { rows, middles: Vec::new() });
        };
        let wide = all.offsets.to - all.offsets.from;
        let count = steps_of(Stride { span: wide, step: self.apart }, ROWS)
            .ok_or(ParallelRefusal::TooManyRows { most: ROWS.max })?;
        let apart = wide / f64::from(count);
        let line = |row: f64| Line { offset: all.offsets.from + apart * row, within: all.stations, apart };
        let lines: Vec<Line> = (0..=count).map(|row| line(f64::from(row))).collect();
        let runs = self.all_laid(frame, &lines, on)?;
        let middles = (0..count).map(|row| line(f64::from(row) + 0.5)).collect();
        Ok(Even { rows: RowSet::of(frame, apart, runs), middles })
    }

    /// The runs of every one of `lines`, laid on the threads of the surface, in the order of the lines.
    fn all_laid(&self, frame: RowFrame, lines: &[Line], on: Where<'_>) -> Result<Vec<RowRun>, ParallelRefusal> {
        let Where { cut, stopped } = on;
        let long = |line: &Line| line.within.to - line.within.from;
        let handed = Handed::Heaviest(&long);
        let laid = self.job.over.surface().abreast(lines, handed, stopped, |line| self.laid(frame, line, cut));
        Ok(laid.ok_or(ParallelRefusal::Stopped)?.into_iter().flatten().collect())
    }

    /// The runs of one line where `cut` holds, each lowered onto the part.
    fn laid(&self, frame: RowFrame, line: &Line, cut: CutAt<'_>) -> Vec<RowRun> {
        let Line { offset, within, apart } = *line;
        let near = Near::new(None);
        let holds = |station| cut(frame.at(RowPlace { station, offset }), &near);
        let mut out = Vec::new();
        for stations in runs_where(within, self.look(apart), holds) {
            let run = frame.row(offset, stations);
            for path in self.lowered(&[run.from, run.to]) {
                let station = |tip: Option<&Point3>| tip.map(|tip| frame.of(tip.flat()).station);
                if let (Some(from), Some(to)) = (station(path.first()), station(path.last())) {
                    out.push(RowRun { offset, stations: Span { from, to }, path });
                }
            }
        }
        out
    }

    /// The line `line` lowered onto the part, no lower than the bottom: its runs over the part.
    fn lowered(&self, line: &[Point2]) -> Vec<Vec<Point3>> {
        let floor = self.job.heights.bottom();
        self.job.over.lowered(line, self.followed).iter().map(|run| held_over(run, floor)).collect()
    }

    /// `even` with rows laid between its rows where they leave higher ridges than asked; as it is where the distance
    /// itself was asked. The first lines go through the middle between two rows; the next either side of the rows just
    /// laid, along them.
    fn filled(&self, even: Even, on: Where<'_>) -> Result<RowSet, ParallelRefusal> {
        let Where { stopped, .. } = on;
        let Even { rows: mut set, middles: mut lines } = even;
        if let RowsApart::Step(_) = self.job.apart {
            return Ok(set);
        }
        let steepest = Angle::degrees(STEEPEST_FILLED).to_radians();
        let mut apart = set.apart / 2.0;
        // rows as near as the ridge is high leave none higher, whatever the cutter and the slope
        while apart > self.ridge {
            // a ball leaves its highest ridge at the middle; a cutter with a flat touches a curved part off its axis,
            // so for one the places aside are asked too
            let aside = set.frame.step(RowPlace { station: 0.0, offset: apart / 2.0 });
            let beside = [aside, aside * -1.0].into_iter().filter(|_| self.has_flat());
            let left = |at: Point2, near: &Near| {
                let Some(rest) = self.cut_at(at, near).filter(|rest| slope_of(*rest).to_radians() <= steepest) else {
                    return false;
                };
                let held = |place: Point2| {
                    self.job.over.rest_near(place, near).is_none_or(|rest| self.held(place, rest, &set))
                };
                !self.held(at, rest, &set) || beside.clone().any(|off| !held(at + off))
            };
            let laid = self.all_laid(set.frame, &lines, Where { cut: &left, stopped })?;
            if laid.is_empty() {
                break;
            }
            lines = between(&laid, apart);
            apart /= 2.0;
            set = set.with(laid);
        }
        Ok(set)
    }

    /// WHETHER THE RIDGE AT `at`, WHERE THE CUTTER RESTS AT `rest`, IS HELD by `rows`: the point over its touch, as
    /// high over it as a ridge may be, is taken off by one of their rows. Nothing is left to hold off the part and
    /// under the bottom.
    fn held(&self, at: Point2, rest: Rest, rows: &RowSet) -> bool {
        let over = &self.job.over;
        if rest.z < self.job.heights.bottom() {
            return true;
        }
        let normal = rest.normal.get();
        let weighed = Weighed {
            over: rest.touch + stood_off(over.leave(), normal) + normal * self.ridge,
            tip: Point3::at(at, rest.z),
            normal,
        };
        rows.takes(weighed, over.cutter())
    }

    /// The moves of `rows`: low from run to run where the way there is short, over the part and off it. A gap is told
    /// by its two ends alone, so all of them are read against the part at once and the moves are written after.
    fn cut(
        &self,
        writer: &mut ToolpathWriter,
        rows: &RowSet,
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), ParallelRefusal> {
        let ParallelJob { heights, low_within, .. } = *self.job;
        let links = Links { over: Over::new(&self.job.over, self.stray), heights, low_within: Some(low_within) };
        let mut paths = in_order(rows, self.job.way(), low_within);
        paths.retain(|path| !path.is_empty());
        let ends = |pair: &[Vec<Point3>]| {
            let [before, next] = pair else { return None };
            Some(Gap { from: *before.last()?, to: *next.first()? })
        };
        let gaps: Vec<Gap> = paths.windows(2).filter_map(ends).collect();
        let way = |gap: &Gap| if self.kept_to(*gap) { links.way_low(*gap) } else { Ok(None) };
        let ways = self.job.over.surface().abreast(&gaps, Handed::InRuns, stopped, way);
        let ways: Result<Vec<Option<Low>>, MoveRefusal> = ways.ok_or(ParallelRefusal::Stopped)?.into_iter().collect();
        // the first path is come to from the clearance
        let come = std::iter::once(None).chain(ways.map_err(ParallelRefusal::Move)?);
        for (path, way) in paths.iter().zip(come) {
            run_cut(writer, path, way, links).map_err(ParallelRefusal::Move)?;
        }
        away(writer, links.heights).map_err(ParallelRefusal::Move)
    }

    /// Whether the centre keeps to where it may stand going straight over `gap`.
    fn kept_to(&self, gap: Gap) -> bool {
        let Gap { from, to } = gap;
        let (from, to) = (from.flat(), to.flat());
        let long = from.distance(to);
        if long > self.job.low_within.mm {
            return false;
        }
        let look = Look { join: 0.0, ..self.look(self.apart) };
        let kept =
            runs_where(Span { from: 0.0, to: long }, look, |along| self.stands.holds(from.lerp(to, along / long)));
        long <= tol::SAME_POINT.mm
            || matches!(kept.as_slice(), [run] if run.from <= tol::WELD.mm && run.to >= long - tol::WELD.mm)
    }
}

/// The run `path` cut, come to by `way`, or from above where there is no way low.
fn run_cut(
    writer: &mut ToolpathWriter,
    path: &[Point3],
    way: Option<Low>,
    links: Links<'_>,
) -> Result<(), MoveRefusal> {
    let Some(first) = path.first().copied() else { return Ok(()) };
    if let Some(low) = way {
        low.run(writer)?;
    } else {
        links.above(writer, first.flat())?;
        plunge(writer, first)?;
    }
    fed_along(writer, MoveKind::Cut, path)
}

/// THE LINES EITHER SIDE OF `laid`, half of `apart` off: the rows laid `apart` from their neighbours leave a ridge
/// there if anywhere, and past the ends of them by as much. Two that run into each other are one.
fn between(laid: &[RowRun], apart: f64) -> Vec<Line> {
    let half = apart / 2.0;
    let beside = |run: &RowRun| {
        let within = Span { from: run.stations.from - apart, to: run.stations.to + apart };
        [run.offset - half, run.offset + half].map(|offset| Line { offset, within, apart: half })
    };
    let mut lines: Vec<Line> = laid.iter().flat_map(beside).collect();
    let row = |line: &Line| (line.offset / half).round();
    lines.sort_by(|one, other| row(one).total_cmp(&row(other)).then(one.within.from.total_cmp(&other.within.from)));
    lines.dedup_by(|next, kept| {
        let one = (next.offset - kept.offset).abs() < half / 2.0 && next.within.from <= kept.within.to;
        if one {
            kept.within.to = kept.within.to.max(next.within.to);
        }
        one
    });
    lines
}
