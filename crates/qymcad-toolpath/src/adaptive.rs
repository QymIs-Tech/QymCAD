//! Adaptive clearing of a pocket: the cutter walks the material in steps, each turned so the arc of the cutter in the
//! material never passes the angle of its load, down by a circle where no cut floor leads, across the floor cut already
//! or over the top from one pass to the next, then round the walls. The walk is planned once a region, on one layer of
//! material ([`walk::Sheet`], [`planner`]), and laid at every level alike. The one job owned here: the plan of an
//! adaptive clearing and its moves.

mod planner;
mod standing;
mod walk;

pub(crate) use standing::{LevelFrom, RingsGo, Standing, Stands};
pub(crate) use walk::swept_at;

use qymcad_curve2::OffsetSide;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length, Point2, Point3};

use crate::cut::{Along, Layer, Stand, Way, down_over, rapid, run, way_round};
use crate::entry::{RampOn, WayDown, go_down, plunge};
use crate::flats::{CoverAsk, covered_from};
use crate::lead::LedLoop;
use crate::piece::Piece;
use crate::pocket::{Clearing, PocketRefusal};
use crate::rings::Room;
use crate::{Between, Entry, FeedRef, Motion, Move, MoveKind, MoveRefusal, PocketJob, ToolpathWriter};
use planner::{Finishing, Planner, Walking};
use walk::Sheet;

/// The most steps a region is walked by: a square of 300 mm cleared by a cutter of 6 mm at a load of 0.6 mm takes
/// 250 000; four times that is a load typed far too small.
const MOST_STEPS: usize = 1_000_000;

/// The longest step, a share of the radius of the cutter: a quarter keeps a step under the width of the arc it turns
/// on, so the engagement read at its end stands for the whole step to 2 deg over a load of 40 deg.
const STEP_OF_RADIUS: f64 = 0.25;

/// The circle the cutter goes down round where the entry asked is not a helix, a share of its radius: half leaves the
/// first pass a disk of one and a half radii to start from.
const CIRCLE_OF_RADIUS: f64 = 0.5;

/// One stretch of the plan of a region, laid at every level alike.
enum Stretch {
    /// Down into the material by the entry asked round a loop - the circle of an entry, a ring whose start stands in
    /// material - then once round it level.
    Down(Vec<Piece>),
    /// Straight over the floor cut already, to a place.
    Over(Point2),
    /// Up, across and down at a place where the cutter stands free of material.
    Above(Point2),
    /// Fed through the material, place after place.
    Cut(Vec<Point2>),
    /// Fed round a loop along the walls, by its leads.
    Ring(LedLoop),
    /// Fed along a stretch of a loop, the rest of which meets no material.
    Course(Vec<Piece>),
}

impl Stretch {
    /// Where the cutter stands when the stretch begins, where it says.
    fn start(&self) -> Option<Point2> {
        match self {
            Stretch::Down(pieces) | Stretch::Course(pieces) => pieces.first().map(|piece| piece.start()),
            Stretch::Ring(lap) => lap.begins(),
            Stretch::Over(to) | Stretch::Above(to) => Some(*to),
            Stretch::Cut(way) => way.first().copied(),
        }
    }
}

/// The plan of a region: the stretches of every level, those the last level runs after them, and the way back over the
/// floor of a level to the start of the first circle down, to go on down there to the next; `None` where the floor does
/// not lead there ([`Planner::back_to`]).
pub(crate) struct Plan {
    every: Vec<Stretch>,
    last: Vec<Stretch>,
    back: Option<Vec<Piece>>,
}

/// A level being laid, and where the cutter stands at it, if it does.
#[derive(Clone, Copy)]
struct LaidAt {
    layer: Layer,
    standing: Option<Point2>,
}

impl<T: Copy> PocketJob<'_, T> {
    /// THE MOVES OF AN ADAPTIVE CLEARING OF ONE REGION: the plan of the region ([`PocketJob::plan`]) laid at every
    /// level, the rings at the walls left for the finishing pass laid at the last.
    pub(crate) fn adaptive(&self, writer: &mut ToolpathWriter, clearing: Clearing<'_, T>) -> Result<(), PocketRefusal> {
        let Clearing { region, keep, levels } = clearing;
        let plan = self.plan(region, keep)?;
        self.lay(writer, &plan, levels).map_err(PocketRefusal::Move)
    }

    /// THE PLAN OF A REGION: the material is what a cutter whose centre keeps `keep` and the finishing stock off the
    /// walls reaches; the walk ([`Planner::walk`]) takes it, then a ring runs round every wall of where the centre may
    /// stand, and with a finishing pass, its stock laid into the layer, a ring `keep` off the walls at the last level,
    /// led in across the stock ([`Planner::finishing`]). Material the walk leaves - a nook no free place leads to - is
    /// taken by those rings, at more than the load.
    /// The rings along the walls of the pocket itself - of every level without a finishing pass, of the last with one -
    /// are told to the controller where it is asked ([`PocketJob::told_along`]).
    fn plan(&self, region: &Region<T>, keep: f64) -> Result<Plan, PocketRefusal> {
        let finish = self.finish.map_or(0.0, |finish| finish.length().mm);
        let centres = region.shrunk(Length::mm(keep + finish)).map_err(PocketRefusal::Offset)?;
        if centres.is_empty() {
            return Err(PocketRefusal::ToolTooBig { diameter: self.tool.diameter().length() });
        }
        let radius = self.tool.radius();
        let Box2::Spanned(span) = region.outer.bounds() else { return Err(PocketRefusal::PieceNotLaid) };
        let sheet =
            Sheet::over(span, radius, self.reached(region, &centres)).map_err(|_| PocketRefusal::PieceNotLaid)?;
        let step = self.stepover.length().mm.min(radius.mm * STEP_OF_RADIUS).max(2.0 * sheet.cell());
        let walking = Walking {
            load: self.load_held(region, step)?,
            step,
            material: self.material(),
            circle: self.circle_down(),
        };
        let rooms = self.rooms_of(&centres)?;
        let mut planner = Planner::new(sheet, &centres, walking);
        let mut every = planner.walk(self.entry)?;
        planner.rings(&rooms, self.leading(), &mut every)?;
        let back = if let Some(Stretch::Down(round)) = every.first() {
            round.first().map(|piece| piece.start())
        } else {
            None
        }
        .and_then(|start| planner.back_to(start, &rooms));
        let last = self.last_rings(&mut planner, region, &centres, keep)?;
        let lines = self.told_lines(region)?;
        Ok(match self.finish {
            None => Plan { every: self.told_rings(every, &lines)?, last, back },
            Some(_) => Plan { every, last: self.told_rings(last, &lines)?, back },
        })
    }

    /// `stretches` with their rings told to the controller by `lines`.
    fn told_rings(&self, stretches: Vec<Stretch>, lines: &[Vec<Piece>]) -> Result<Vec<Stretch>, PocketRefusal> {
        let told = |stretch| match stretch {
            Stretch::Ring(lap) => self.told_along(lap, lines).map(Stretch::Ring),
            Stretch::Down(_) | Stretch::Over(_) | Stretch::Above(_) | Stretch::Cut(_) | Stretch::Course(_) => {
                Ok(stretch)
            }
        };
        stretches.into_iter().map(told).collect()
    }

    /// Where a cutter whose centre stays in `rooms` reaches inside `region`.
    fn reached<'a>(&self, region: &'a Region<T>, rooms: &'a [Region<T>]) -> impl Fn(Point2) -> bool + 'a {
        let reach = self.tool.radius().mm;
        move |p| region.contains(p) && covered_from(rooms, CoverAsk { p, reach })
    }

    /// THE RINGS OF THE LAST LEVEL alone: with a finishing pass, its stock - what a cutter `keep` off the walls of
    /// `region` reaches past one in `centres` - laid into the layer of `planner`, and a ring `keep` off the walls led
    /// in across it ([`Planner::finishing`]); none without one.
    fn last_rings(
        &self,
        planner: &mut Planner<'_, T>,
        region: &Region<T>,
        centres: &[Region<T>],
        keep: f64,
    ) -> Result<Vec<Stretch>, PocketRefusal> {
        let mut last = Vec::new();
        let Some(finish) = self.finish else { return Ok(last) };
        let walls = region.shrunk(Length::mm(keep)).map_err(PocketRefusal::Offset)?;
        let stock = self.reached(region, &walls);
        let taken = self.reached(region, centres);
        planner.lay_more(|p| stock(p) && !taken(p));
        let onto = Finishing { leading: self.leading(), stock: finish.length().mm };
        planner.finishing(&self.rooms_of(&walls)?, onto, &mut last)?;
        Ok(last)
    }

    /// The angle of the load, radians: the arc of a cutter that takes the stepover from the side.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::TooManySteps`] for a load under what the walk reads, or one whose steps of `step` would take
    /// more than [`MOST_STEPS`] to clear `region`.
    fn load_held(&self, region: &Region<T>, step: f64) -> Result<f64, PocketRefusal> {
        self.load_of(region.area(), Length::mm(step))
    }

    /// The angle of the load, cut by steps of `step`, over material of `area` mm^2 ([`PocketJob::load_held`]).
    fn load_of(&self, area: f64, step: Length) -> Result<f64, PocketRefusal> {
        let load = self.stepover.length().mm;
        let angle = (1.0 - (load / self.tool.radius().mm).min(1.0)).acos();
        // a step takes at most its length by the load: fewer steps than that clear no region
        if angle < walk::least_load() || area / (step.mm * load) > qymcad_value::real(MOST_STEPS) {
            return Err(PocketRefusal::TooManySteps { most: qymcad_value::count32(MOST_STEPS) });
        }
        Ok(angle)
    }

    /// The side of its way the walk keeps the material on: that of the walls round a ring the direction runs.
    fn material(&self) -> OffsetSide {
        match way_round(self.direction, self.spindle, Stand::Beside(OffsetSide::Left)) {
            Way::Along => OffsetSide::Right,
            Way::Against => OffsetSide::Left,
        }
    }

    /// The radius of the circle the cutter goes down round, mm: the helix asked, or [`CIRCLE_OF_RADIUS`].
    fn circle_down(&self) -> f64 {
        match self.entry {
            Entry::Helix(helix) => helix.radius().mm,
            Entry::Plunge | Entry::Ramp(_) => self.tool.radius().mm * CIRCLE_OF_RADIUS,
        }
    }

    /// The rooms `regions` with the loops along their walls, each run the way round the direction asks.
    fn rooms_of(&self, regions: &[Region<T>]) -> Result<Vec<Room<T>>, PocketRefusal> {
        regions.iter().map(|region| self.room(region.clone())).collect()
    }

    /// The moves of `plan` at every level of `levels`, up to the clearance at the end. Asked to stay down
    /// ([`Between::StayDown`]), the cutter goes back over the floor of a level to the start of the plan
    /// ([`Plan::back`]) and on down round the circle there to the next, up only after the last.
    fn lay(&self, writer: &mut ToolpathWriter, plan: &Plan, levels: &[Layer]) -> Result<(), MoveRefusal> {
        let Some(first) = plan.every.first().and_then(Stretch::start) else { return Ok(()) };
        writer.push(rapid(MoveKind::Rapid, Point3::at(first, self.heights.clearance()))?)?;
        let back = plan.back.as_ref().filter(|_| self.between == Between::StayDown);
        let mut over = first;
        let mut stayed = None;
        for (at, layer) in levels.iter().enumerate() {
            let more = at + 1 < levels.len();
            let mut standing = if let (Some(_), Some((Stretch::Down(round), rest))) = (stayed, plan.every.split_first())
            {
                let start = self.round_down(writer, round, *layer)?;
                self.stretches(writer, rest, LaidAt { layer: *layer, standing: start.or(stayed) })?
            } else {
                self.stretches(writer, &plan.every, LaidAt { layer: *layer, standing: None })?
            };
            if !more {
                standing = self.stretches(writer, &plan.last, LaidAt { layer: *layer, standing })?;
            }
            stayed = if let Some(pieces) = back.filter(|_| more) {
                run(writer, Along { kind: MoveKind::LeadIn, pieces, z: layer.z })?;
                Some(first)
            } else {
                self.lift(writer, standing)?;
                None
            };
            over = stayed.or(standing).unwrap_or(over);
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(over, self.heights.clearance()))?)
    }

    /// The moves of `stretches` at the level of `at`, from where the cutter stands there; where it stands after them.
    fn stretches(
        &self,
        writer: &mut ToolpathWriter,
        stretches: &[Stretch],
        at: LaidAt,
    ) -> Result<Option<Point2>, MoveRefusal> {
        let LaidAt { layer, mut standing } = at;
        let line = |kind, to: Point2| Move::new(kind, Motion::Line { to: Point3::at(to, layer.z), feed: FeedRef::Cut });
        for stretch in stretches {
            match stretch {
                Stretch::Down(round) => standing = self.down(writer, round, LaidAt { layer, standing })?.or(standing),
                Stretch::Over(to) => {
                    writer.push(line(MoveKind::LeadIn, *to)?)?;
                    standing = Some(*to);
                }
                Stretch::Above(to) => standing = Some(self.over_the_top(writer, *to, LaidAt { layer, standing })?),
                Stretch::Cut(way) => {
                    for place in way {
                        writer.push(line(MoveKind::Cut, *place)?)?;
                    }
                    standing = way.last().copied().or(standing);
                }
                Stretch::Ring(lap) => {
                    lap.run_at(writer, layer.z)?;
                    standing = lap.ends().or(standing);
                }
                Stretch::Course(pieces) => {
                    run(writer, Along { kind: MoveKind::Cut, pieces, z: layer.z })?;
                    standing = pieces.last().map(|piece| piece.end()).or(standing);
                }
            }
        }
        Ok(standing)
    }

    /// Down at the start of `round` by the entry asked, then once round it level; where the cutter then stands.
    fn down(&self, writer: &mut ToolpathWriter, round: &[Piece], at: LaidAt) -> Result<Option<Point2>, MoveRefusal> {
        let Some(start) = round.first().map(|piece| piece.start()) else { return Ok(None) };
        self.lift(writer, at.standing)?;
        down_over(writer, start, self.heights)?;
        self.round_down(writer, round, at.layer)
    }

    /// From over the start of `round` at the top of `layer`, down into it by the entry asked, then once round it
    /// level; where the cutter then stands.
    fn round_down(
        &self,
        writer: &mut ToolpathWriter,
        round: &[Piece],
        layer: Layer,
    ) -> Result<Option<Point2>, MoveRefusal> {
        let Some(start) = round.first().map(|piece| piece.start()) else { return Ok(None) };
        let Layer { above, z } = layer;
        let ramp_on = RampOn::Loop(round);
        go_down(writer, WayDown { at: start, above, z, entry: self.entry, circle: round, ramp_on })?;
        run(writer, Along { kind: MoveKind::Cut, pieces: round, z })?;
        Ok(Some(start))
    }

    /// Up, across to `to` at the retract plane and straight down there to the level.
    fn over_the_top(&self, writer: &mut ToolpathWriter, to: Point2, at: LaidAt) -> Result<Point2, MoveRefusal> {
        self.lift(writer, at.standing)?;
        down_over(writer, to, self.heights)?;
        plunge(writer, Point3::at(to, at.layer.z))?;
        Ok(to)
    }
}
