//! The 2D pocket: the material inside a region - an outline less its islands - cleared down to a depth, level by level,
//! the cutter running rings of the region shrunk by its radius, then by every stepover more, from the innermost out:
//! down into an innermost loop, across the floor from ring to ring. With a finishing pass asked, the rings by the step
//! down keep farther from the walls, and the ring along the walls is run at the last level alone, at the full depth.
//! The one job owned here: the moves of a pocket.

mod rest;

pub use rest::{RestBar, RestPocket, RestRefusal};

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, OffsetRefusal, OffsetSide};
use qymcad_math::{Length, Point2, Point3, tol};

use crate::before::CutBefore;
use crate::compensation::{CompSide, Told};
use crate::cut::{Along, Layer, LoopDown, Stand, Way, down_over, down_round, layers, rapid, run, way_round};
use crate::entry::{Between, Descent, Meet, RampOn, Turning, WayDown, go_down, plunge};
use crate::lead::{Leading, LedLoop};
use crate::piece::{Piece, begun_mid_longest, pieces_of, reversed, turn_of};
use crate::relief::{Spur, Walls, relieved};
use crate::rings::{NotTurned, PocketWalls, Reach, Room, Rooms, Round, Visit};
use crate::told_line::{ToldRefusal, ToldWall, WallLaid, told_of, told_on_the_wall};
use crate::{
    ArcTo, Compensation, Direction, EndMill, Entry, FeedRef, FeedTable, FinishStock, Heights, HelixEntry, InnerCorners,
    InputRefusal, Lead, Leads, Motion, Move, MoveKind, MoveRefusal, SpindleTurn, StepDown, Stepover, Toolpath,
    ToolpathWriter,
};

/// The most rings a pocket is cleared by: a region a thousand times its stepover across, past any part of a router's
/// table cleared by a cutter of a millimetre; more is a stepover typed far too small.
pub(crate) const MOST_RINGS: usize = 1000;

/// How a pocket is cleared. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ClearBy {
    /// Rings of the region, each a stepover in from the one before, from the innermost out.
    #[default]
    Rings,
    /// A walk whose every step keeps the arc of the cutter in the material at most the angle of its load, then rings
    /// along the walls.
    Adaptive,
}

/// A 2D pocket asked.
#[derive(Clone, Copy, Debug)]
pub struct PocketJob<'a, T: Copy> {
    /// The regions cleared, each its outline and its islands, in the plane of the cut, in the order cut.
    pub regions: &'a [Region<T>],
    /// The cutter.
    pub tool: EndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How far each ring stands from the one before: at most the radius of the cutter's flat, so the whole region is
    /// cleared. Of an adaptive clearing, the widest the cutter takes from the side: its load.
    pub stepover: Stepover,
    /// By rings or adaptive.
    pub clearing: ClearBy,
    /// How much material is left on the walls and round the islands.
    pub stock_to_leave: Length,
    /// How much more the passes by the step down leave there for one last ring at the full depth to take: at most the
    /// radius of the cutter's flat, so no ridge stays on the floor; `None` for no such ring.
    pub finish: Option<FinishStock>,
    /// How the cutter goes down where nothing is cut yet: at an innermost loop.
    pub entry: Entry,
    /// What is done at the inner corners of the walls and round the islands.
    pub corners: InnerCorners,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns, which decides the way round for a direction.
    pub spindle: SpindleTurn,
    /// How the cutter goes from one level to the next.
    pub between: Between,
    /// How the cutter comes onto the loops along the walls and leaves them: from the floor cut already, off the side
    /// away from the wall.
    pub leads: Leads,
    /// Who moves the cutter off the walls by its radius: the loops along the walls alone are told to the controller,
    /// as a finishing pass alone is compensated; the rings inside them stay the centre.
    pub compensation: Compensation,
}

impl<T: Copy> PocketJob<'_, T> {
    /// THE TOOLPATH OF THE POCKET, region after region, the cutter up at the clearance between them: the region
    /// shrunk by the cutter's radius and the stock, then by every stepover more until nothing is left; at every level
    /// from the top down, each loop of every ring run from the innermost ring out - an outline with the cutter on its
    /// inside, an island with the cutter outside it - the way round the direction asks. The cutter goes down at an
    /// innermost loop - a ramp along it, a helix beside it, straight down - and crosses from ring to ring on the
    /// floor ([`Rooms::turns`]), one part of the pocket to its end before the next; it rises to the retract plane
    /// only to go down at another one, or where the floor it stands on does not lead on. With the stepover at most
    /// the radius, every place of the region the cutter can reach is cut. With a finishing pass the loops along the
    /// walls are run at the last level alone; one that meets solid material there - a neck the rings before it did not
    /// get into - is run at every level. The loops along the walls are come onto and left by the leads asked, begun
    /// where those stay off every wall; no lead brings the cutter nearer a wall than its loop does.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::NoRegions`] for no region; [`PocketRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`],
    /// [`InputRefusal::StepoverPastRing`], [`InputRefusal::FinishPastRing`] or [`InputRefusal::StockPastTool`] for
    /// values the pocket cannot take; [`PocketRefusal::ToolTooBig`] where nothing of a region is left for the cutter;
    /// [`PocketRefusal::HelixTooWide`] for a helix that does not fit beside an innermost loop, or an adaptive
    /// clearing's nowhere in the region; [`PocketRefusal::NoRoomToEnter`] for an adaptive clearing with no room for the
    /// circle it goes down round by a ramp or straight; [`PocketRefusal::TooManyRings`] for a stepover far too small,
    /// [`PocketRefusal::TooManySteps`] for an adaptive load far too small; [`PocketRefusal::Input`] for too many
    /// passes; [`PocketRefusal::LeadHitsWall`] for leads that fit nowhere along a wall;
    /// [`PocketRefusal::CompensationNeedsLead`], [`PocketRefusal::CompensationWithRelief`] and
    /// [`PocketRefusal::CompensationGouges`] for walls the controller cannot be told; [`PocketRefusal::Offset`],
    /// [`PocketRefusal::PieceNotLaid`] and [`PocketRefusal::Move`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, PocketRefusal> {
        let mut writer = ToolpathWriter::new(self.feeds);
        self.toolpath_onto(&mut writer)?;
        Ok(writer.finish())
    }

    /// THE POCKET CUT AFTER WHAT `writer` HOLDS ALREADY ([`PocketJob::toolpath`]), the cutter up at the clearance
    /// before it: pockets of unlike heights run one after another in one toolpath.
    ///
    /// # Errors
    ///
    /// Those of [`PocketJob::toolpath`].
    pub fn toolpath_onto(&self, writer: &mut ToolpathWriter) -> Result<(), PocketRefusal> {
        if self.regions.is_empty() {
            return Err(PocketRefusal::NoRegions);
        }
        self.told_checked()?;
        self.tool.reaches(self.heights.depth()).map_err(PocketRefusal::Input)?;
        self.stepover.fits(self.tool).map_err(PocketRefusal::Input)?;
        self.finish.map_or(Ok(()), |finish| finish.fits(self.tool)).map_err(PocketRefusal::Input)?;
        let keep = self.tool.keeps_off(self.stock_to_leave).map_err(PocketRefusal::Input)?.mm;
        let levels = layers(self.heights, self.step_down).map_err(PocketRefusal::Input)?;
        for region in self.regions {
            self.clear(writer, Clearing { region, keep, levels: &levels })?;
        }
        Ok(())
    }

    /// THE CHECKS OF A POCKET TOLD TO THE CONTROLLER, before anything is laid: a lead in and out (compensation goes on
    /// along a move onto the wall and off along one off it) and corners left round (a relief runs back on itself).
    fn told_checked(&self) -> Result<(), PocketRefusal> {
        if self.compensation.told() == Told::Nothing {
            return Ok(());
        }
        if matches!(self.leads.lead_in, Lead::Direct) || matches!(self.leads.lead_out, Lead::Direct) {
            return Err(PocketRefusal::CompensationNeedsLead);
        }
        match self.corners {
            InnerCorners::Relieved => Err(PocketRefusal::CompensationWithRelief),
            InnerCorners::Rounded => Ok(()),
        }
    }

    /// The lines of the part the loops along the walls of `region` are told by: its walls offset by the stock alone,
    /// each run the way its loop runs; none where no line is told.
    pub(crate) fn told_lines(&self, region: &Region<T>) -> Result<Vec<Vec<Piece>>, PocketRefusal> {
        match self.compensation.told() {
            Told::Nothing | Told::WearOnly => return Ok(Vec::new()),
            Told::Radius => {}
        }
        let stock = self.stock_to_leave.mm;
        let walls = if told_on_the_wall(self.stock_to_leave) {
            vec![region.clone()]
        } else if stock > 0.0 {
            region.shrunk(Length::mm(stock)).map_err(PocketRefusal::Offset)?
        } else {
            region.grown(Length::mm(-stock)).map_err(PocketRefusal::Offset)?
        };
        let mut lines = Vec::new();
        for room in walls {
            lines.extend(self.room(room)?.loops);
        }
        Ok(lines)
    }

    /// The loop `lap` along a wall with what the controller is told along it, `lines` those of the part
    /// ([`PocketJob::told_lines`]); as it is where nothing is told.
    pub(crate) fn told_along(&self, lap: LedLoop, lines: &[Vec<Piece>]) -> Result<LedLoop, PocketRefusal> {
        let Some(Leading { air, .. }) = self.leading().filter(|_| lap.is_led()) else { return Ok(lap) };
        let line = match self.compensation.told() {
            Told::Nothing => return Ok(lap),
            Told::WearOnly => None,
            Told::Radius => {
                let radius = self.tool.radius();
                let closure = Closure::Closed;
                let laid = WallLaid { course: &lap.pieces, closure, air, leads: &lap.leads, lines, radius };
                Some(told_of(laid).map_err(|refused| match refused {
                    ToldRefusal::Gouges => {
                        PocketRefusal::CompensationGouges { diameter: self.tool.diameter().length() }
                    }
                    ToldRefusal::NotLaid => PocketRefusal::PieceNotLaid,
                })?)
            }
        };
        let side = self.compensation.side_told(CompSide::of_air(air));
        Ok(LedLoop { told: Some(ToldWall { side, line }), ..lap })
    }

    /// The moves that clear one region, by rings or adaptive ([`PocketJob::adaptive`]).
    pub(crate) fn clear(&self, writer: &mut ToolpathWriter, clearing: Clearing<'_, T>) -> Result<(), PocketRefusal> {
        match self.clearing {
            ClearBy::Rings => self.by_rings(writer, clearing),
            ClearBy::Adaptive => self.adaptive(writer, clearing),
        }
    }

    /// The moves that clear one region by rings.
    fn by_rings(&self, writer: &mut ToolpathWriter, clearing: Clearing<'_, T>) -> Result<(), PocketRefusal> {
        let Clearing { region, keep, levels } = clearing;
        let rings = self.rings(region, keep, &[])?;
        let mut spurs = self.spurs(region, keep)?;
        let lines = self.told_lines(region)?;
        let Some(finish) = self.finish else {
            let loops = self.ready(&rings, PocketWalls::All, &Beside { spurs: &spurs, lines: &lines })?;
            return self.cut(writer, &Passes { before: &loops, last: &loops, levels });
        };
        spurs.extend(self.spurs(region, keep + finish.length().mm)?);
        let cut = CutBefore::of(rings.next_in(), self.tool);
        let beside = Beside { spurs: &spurs, lines: &lines };
        let before = self.ready(&rings, PocketWalls::Solid(&cut), &beside)?;
        let last = self.ready(&rings, PocketWalls::All, &beside)?;
        self.cut(writer, &Passes { before: &before, last: &last, levels })
    }

    /// The loops of `rings` in their turn, those of `walls` along the walls of the pocket, relieved by the cuts and
    /// told by the lines of `beside`, each with the way down into it.
    fn ready(
        &self,
        rings: &Rooms<T>,
        walls: PocketWalls<'_>,
        beside: &Beside<'_>,
    ) -> Result<Vec<Ready>, PocketRefusal> {
        let visits = rings.turns(walls, self.leading()).map_err(|cause| match cause {
            NotTurned::NotLaid => PocketRefusal::PieceNotLaid,
            NotTurned::NoLead => PocketRefusal::LeadHitsWall,
        })?;
        let ready = |Visit { lap, reach, .. }| {
            let circle = match (&reach, self.entry) {
                (Reach::Down, Entry::Helix(helix)) => Self::circle(rings, lap.way_on(), helix)?,
                (Reach::Down | Reach::Floor { .. } | Reach::Above { .. }, _) => Vec::new(),
            };
            let lap = LedLoop { pieces: relieved(&lap.pieces, beside.spurs), ..lap };
            let lap = self.told_along(lap, beside.lines)?;
            Ok(Ready { lap, reach, circle })
        };
        visits.into_iter().map(ready).collect()
    }

    /// How the loops along the walls are led on and off, the air of each on the side of its way away from its wall -
    /// one for the outline and for the islands, as each is run its own way round; `None` for no leads.
    pub(crate) fn leading(&self) -> Option<Leading> {
        let outline = Stand::Beside(OffsetSide::Left);
        let air = outline.air(way_round(self.direction, self.spindle, outline))?;
        // compensation goes on and off along a straight move: an arc lead is run up to and out of
        let run = (self.compensation.told() != Told::Nothing).then(|| self.tool.radius());
        (!self.leads.is_direct()).then_some(Leading { leads: self.leads, run, air })
    }

    /// What of `region` lies within the ring `at`; nothing past the last.
    pub(crate) fn shrunk_to(&self, region: &Region<T>, at: RingPlace) -> Result<Vec<Region<T>>, PocketRefusal> {
        region.shrunk(Length::mm(self.ring_at(at).off)).map_err(PocketRefusal::Offset)
    }

    /// How far the ring `at` stands from the ring before it, and from the walls of the region.
    fn ring_at(&self, at: RingPlace) -> RingAt {
        let RingPlace { place, keep } = at;
        let step = self.stepover.length();
        let real = |count: usize| f64::from(qymcad_value::count32(count));
        match (place, self.finish.map(FinishStock::length)) {
            (0, _) => RingAt { apart: Length::mm(0.0), off: keep },
            (1, Some(finish)) => RingAt { apart: finish, off: keep + finish.mm },
            (1.., Some(finish)) => RingAt { apart: step, off: keep + finish.mm + step.mm * real(place - 1) },
            (1.., None) => RingAt { apart: step, off: keep + step.mm * real(place) },
        }
    }

    /// The rooms of every ring of `region`, the outermost ring first: the region shrunk by `keep`, then by what the
    /// finishing pass takes, then by every stepover more. A piece of the region the ring round it clears whole has no
    /// loop of its own: one so narrow that no place of it stands further from that ring than the radius of the flat,
    /// within `tol::SAME_POINT` - a loop too small to go down a ramp along. Before a finishing pass the first ring cut
    /// by the step down is left out only where it is shorter than the cutter is wide too, within the same tolerance:
    /// the ring round it is then run by the steps itself. `ahead` holds the first of the regions shrunk already
    /// ([`PocketJob::shrunk_to`]); those past it are shrunk here.
    pub(crate) fn rings(
        &self,
        region: &Region<T>,
        keep: f64,
        ahead: &[Vec<Region<T>>],
    ) -> Result<Rooms<T>, PocketRefusal> {
        let mut rooms = Rooms::new();
        for place in 0..=MOST_RINGS {
            let at = RingPlace { place, keep };
            let shrunk = match ahead.get(place) {
                Some(shrunk) => shrunk.clone(),
                None => self.shrunk_to(region, at)?,
            };
            if shrunk.is_empty() {
                if rooms.is_empty() {
                    return Err(PocketRefusal::ToolTooBig { diameter: self.tool.diameter().length() });
                }
                return Ok(rooms);
            }
            let mut ring = Vec::new();
            for region in shrunk {
                if !self.cleared_round(&region, at) {
                    ring.push(self.room(region)?);
                }
            }
            rooms.push_ring(ring, self.ring_at(at).apart);
        }
        Err(PocketRefusal::TooManyRings { most: qymcad_value::count32(MOST_RINGS) })
    }

    /// Whether `piece` of the ring at `at` is cleared whole by the ring round it ([`PocketJob::rings`]).
    fn cleared_round(&self, piece: &Region<T>, at: RingPlace) -> bool {
        let first = usize::from(self.finish.is_some());
        let across = piece.outer.bounds().size();
        // within `tol::SAME_POINT`: a piece exactly as narrow as the ring round it clears - a rectangle four radii of
        // the cutter deep - reads up to 4e-15 mm either side of it by where the rectangle stands, and read strictly the
        // same pocket is cut by one ring more at one place than at another
        let clears = 2.0 * (self.tool.flat_radius().mm - self.ring_at(at).apart.mm) + tol::SAME_POINT.mm;
        let short = || piece.outer.length() < self.tool.diameter().length().mm + tol::SAME_POINT.mm;
        at.place > 0 && across.x.min(across.y) < clears && (at.place > first || (at.place == first && short()))
    }

    /// The room of the centres `region` with its walls as loops, each run the way round the direction asks.
    pub(crate) fn room(&self, region: Region<T>) -> Result<Room<T>, PocketRefusal> {
        // an outline counter-clockwise has the material it bounds on its left; an island, turned the same way, on its
        // right
        let mut loops = vec![self.ring(&region.outer, Stand::Beside(OffsetSide::Left))?];
        for hole in &region.holes {
            loops.push(self.ring(hole, Stand::Beside(OffsetSide::Right))?);
        }
        Ok(Room { region, loops })
    }

    /// The cuts out of the inner corners of the loops along the walls of `region`, kept `keep` off them; none for
    /// corners left as the cutter leaves them.
    fn spurs(&self, region: &Region<T>, keep: f64) -> Result<Vec<Spur>, PocketRefusal> {
        if self.corners == InnerCorners::Rounded {
            return Ok(Vec::new());
        }
        let walls = Walls::of(std::iter::once(&region.outer).chain(&region.holes), keep);
        let mut spurs = Vec::new();
        for room in region.shrunk(Length::mm(keep)).map_err(PocketRefusal::Offset)? {
            let mut beside = |along: &Contour<T>, side| {
                let stand = Stand::Beside(side);
                let pieces = self.ring(along, stand)?;
                let air = stand.air(way_round(self.direction, self.spindle, stand));
                spurs.extend(air.into_iter().flat_map(|air| walls.spurs(&pieces, air)));
                Ok(())
            };
            beside(&room.outer, OffsetSide::Left)?;
            room.holes.iter().try_for_each(|hole| beside(hole, OffsetSide::Right))?;
        }
        Ok(spurs)
    }

    /// The circle `helix` goes down by beside the start of `pieces` - an innermost loop, or the lead onto it - on the
    /// side of it where the walls leave room.
    fn circle(rings: &Rooms<T>, pieces: &[Piece], helix: HelixEntry) -> Result<Vec<Piece>, PocketRefusal> {
        let first = pieces.first().ok_or(PocketRefusal::PieceNotLaid)?;
        let (at, way) = (first.start(), first.way_at_start().ok_or(PocketRefusal::PieceNotLaid)?);
        let turning = [OffsetSide::Left, OffsetSide::Right]
            .into_iter()
            .map(|air| Turning::beside(Meet { at, way, air }, helix))
            .find(|turning| rings.hold(Round { centre: turning.centre, radius: helix.radius().mm }))
            .ok_or(PocketRefusal::HelixTooWide { radius: helix.radius() })?;
        turning.pieces().ok_or(PocketRefusal::PieceNotLaid)
    }

    /// The loop `along`, the cutter standing `stand` of it, run the way round the direction asks from the middle of its
    /// longest piece.
    pub(crate) fn ring(&self, along: &Contour<T>, stand: Stand) -> Result<Vec<Piece>, PocketRefusal> {
        let pieces = pieces_of(along).ok_or(PocketRefusal::PieceNotLaid)?;
        let pieces = match way_round(self.direction, self.spindle, stand) {
            Way::Along => pieces,
            Way::Against => reversed(&pieces).ok_or(PocketRefusal::PieceNotLaid)?,
        };
        begun_mid_longest(pieces, Closure::Closed).ok_or(PocketRefusal::PieceNotLaid)
    }

    /// The moves: to the clearance over the first loop, every loop of every level in its turn, up to the clearance.
    fn cut(&self, writer: &mut ToolpathWriter, passes: &Passes<'_>) -> Result<(), PocketRefusal> {
        self.moves(writer, passes).map_err(PocketRefusal::Move)
    }

    /// The moves of [`PocketJob::cut`].
    fn moves(&self, writer: &mut ToolpathWriter, passes: &Passes<'_>) -> Result<(), MoveRefusal> {
        let Passes { before, last, levels } = *passes;
        let clearance = self.heights.clearance();
        let first = levels.first().map(|_| if levels.len() == 1 { last } else { before });
        let Some(start) = first.and_then(|loops| loops.iter().find_map(Ready::begins)) else { return Ok(()) };
        writer.push(rapid(MoveKind::Rapid, Point3::at(start, clearance))?)?;
        let mut over = start;
        let mut stays = Stays::Up;
        for (index, &layer) in levels.iter().enumerate() {
            let loops = if index + 1 == levels.len() { last } else { before };
            let next = match levels.len().saturating_sub(index + 1) {
                0 => None,
                1 => Some(last),
                _ => Some(before),
            };
            let left = self.level(writer, &LevelOf { loops, layer, stays, next })?;
            over = left.at.unwrap_or(over);
            stays = left.stays;
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(over, clearance))?)
    }

    /// THE MOVES OF ONE LEVEL; the first loop gone down onto round itself where the level above stayed down. After its
    /// last loop the cutter goes back over the floor of the level to the start of its first loop where it is asked to
    /// stay down and the next level begins there ([`PocketJob::stays_on`]), else up to the retract plane. Where it
    /// stands then, `None` with nothing run.
    fn level(&self, writer: &mut ToolpathWriter, of: &LevelOf<'_>) -> Result<LevelLeft, MoveRefusal> {
        let LevelOf { loops, layer, stays, next } = *of;
        let mut at = None;
        for ready in loops {
            let Some(start) = ready.begins() else { continue };
            match (at, stays) {
                (None, Stays::Down) => {
                    let Layer { above, z } = layer;
                    let descent = Descent { course: &ready.lap.pieces, above, z, slope: self.entry.slope() };
                    down_round(writer, self.entry, LoopDown { descent, start })?;
                }
                (None, Stays::Up) | (Some(_), Stays::Up | Stays::Down) => {
                    self.enter(writer, &Entering { ready, start, at, layer })?;
                }
            }
            ready.lap.run_at(writer, layer.z)?;
            at = ready.lap.ends();
        }
        if let Some(first) = self.stays_on(loops, next) {
            back_over(writer, loops, layer.z)?;
            return Ok(LevelLeft { at: Some(first), stays: Stays::Down });
        }
        self.lift(writer, at)?;
        Ok(LevelLeft { at, stays: Stays::Up })
    }

    /// WHERE THE CUTTER STAYS DOWN after the loops `loops` of a level, for the level below to begin: the start of their
    /// first loop, where it is asked to stay down ([`Between::StayDown`]), every loop after the first was come onto
    /// over the floor - so the way back over it stays on the floor cut - and the first loop of the level below,
    /// `next`, begins where it does, gone down into the material round itself: neither has a lead, as the cutter would
    /// go down round the wall and not come onto it by the lead. `None` where the cutter goes up.
    fn stays_on(&self, loops: &[Ready], next: Option<&[Ready]>) -> Option<Point2> {
        if self.between != Between::StayDown {
            return None;
        }
        let first = loops.first()?;
        let below = next?.first()?;
        let over_floor = loops.iter().skip(1).all(|ready| matches!(ready.reach, Reach::Floor { .. }));
        let downs = matches!(first.reach, Reach::Down) && matches!(below.reach, Reach::Down);
        let round = !first.lap.is_led() && !below.lap.is_led();
        let start = first.begins()?;
        let same = below.begins()?.distance(start) <= tol::SAME_POINT.mm;
        (over_floor && downs && round && same).then_some(start)
    }

    /// The way onto a loop: down into the material, over the floor cut already, or from above at a place of that floor.
    fn enter(&self, writer: &mut ToolpathWriter, ask: &Entering<'_>) -> Result<(), MoveRefusal> {
        let Entering { ready, start, at, layer } = *ask;
        let across = |writer: &mut ToolpathWriter, to: Point2| {
            let line = Motion::Line { to: Point3::at(to, layer.z), feed: FeedRef::Cut };
            writer.push(Move::new(MoveKind::LeadIn, line)?)
        };
        match &ready.reach {
            Reach::Down => {
                self.lift(writer, at)?;
                down_over(writer, start, self.heights)?;
                let Layer { above, z } = layer;
                let ramp_on = match ready.lap.leads.lead_in.as_slice() {
                    [] => RampOn::Loop(&ready.lap.pieces),
                    lead => RampOn::Stretch(lead),
                };
                go_down(writer, WayDown { at: start, above, z, entry: self.entry, circle: &ready.circle, ramp_on })
            }
            Reach::Floor { by } => {
                run(writer, Along { kind: MoveKind::LeadIn, pieces: by, z: layer.z })?;
                across(writer, start)
            }
            Reach::Above { from } => {
                self.lift(writer, at)?;
                down_over(writer, *from, self.heights)?;
                plunge(writer, Point3::at(*from, layer.z))?;
                across(writer, start)
            }
        }
    }

    /// Up to the retract plane from where the cutter stands at a level, if it does.
    pub(crate) fn lift(&self, writer: &mut ToolpathWriter, at: Option<Point2>) -> Result<(), MoveRefusal> {
        match at {
            Some(at) => writer.push(rapid(MoveKind::Retract, Point3::at(at, self.heights.retract()))?),
            None => Ok(()),
        }
    }
}

/// A region about to be cleared: how far the centre of the cutter keeps off its walls, mm, and the levels.
#[derive(Clone, Copy)]
pub(crate) struct Clearing<'a, T: Copy> {
    pub(crate) region: &'a Region<T>,
    pub(crate) keep: f64,
    pub(crate) levels: &'a [Layer],
}

/// What stands along the walls of a region for the loops beside them.
#[derive(Clone, Copy)]
struct Beside<'a> {
    /// The cuts out of the inner corners.
    spurs: &'a [Spur],
    /// The lines of the part told to the controller.
    lines: &'a [Vec<Piece>],
}

/// The loops run at the levels of a region.
struct Passes<'a> {
    /// Those of every level but the last.
    before: &'a [Ready],
    /// Those of the last.
    last: &'a [Ready],
    /// The levels, from the top down.
    levels: &'a [Layer],
}

/// Whether the cutter stays down from a level to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stays {
    /// Up to the retract plane, and down again from above.
    Up,
    /// Down at the start of the first loop, gone down round it to the next level.
    Down,
}

/// A level of a pocket about to be cut.
#[derive(Clone, Copy)]
struct LevelOf<'a> {
    /// Its loops in their turn.
    loops: &'a [Ready],
    layer: Layer,
    /// How the cutter came from the level above.
    stays: Stays,
    /// The loops of the level below; `None` at the last.
    next: Option<&'a [Ready]>,
}

/// How a level of a pocket was left: where the cutter stands over the floor, `None` with nothing run, and whether it
/// stays down for the next.
struct LevelLeft {
    at: Option<Point2>,
    stays: Stays,
}

/// THE WAY BACK OVER THE FLOOR OF A LEVEL from the end of its last loop to the start of its first, at its level `z`:
/// the leads of every loop after the first and the ways it came onto them, run backwards from the last to the first -
/// each over the floor cut already ([`Reach::Floor`]), so the way back takes nothing off.
fn back_over(writer: &mut ToolpathWriter, loops: &[Ready], z: f64) -> Result<(), MoveRefusal> {
    for place in (1..loops.len()).rev() {
        let Some(Ready { lap, reach: Reach::Floor { by }, .. }) = loops.get(place) else { continue };
        let Some(from) = loops.get(place - 1).and_then(|ready| ready.lap.ends()) else { continue };
        run(writer, Along { kind: MoveKind::LeadIn, pieces: &lap.back_out().unwrap_or_default(), z })?;
        // the way is run forward by the ends of its pieces alone (`fed`), and the start a piece keeps need not meet
        // the end before it (on the kit a ring 1.5 apart: 17 mm against 2 from the centre of an arc), so the way back
        // goes to the end of the piece before, not to the start of the piece: `piece::reversed` would leave the circle
        let began =
            |index: usize| index.checked_sub(1).and_then(|before| by.get(before)).map_or(from, |piece| piece.end());
        let end = by.last().map_or(from, |piece| piece.end());
        writer.push(Move::new(MoveKind::LeadIn, Motion::Line { to: Point3::at(end, z), feed: FeedRef::Cut })?)?;
        for index in (0..by.len()).rev() {
            let Some(piece) = by.get(index) else { continue };
            let to = Point3::at(began(index), z);
            let motion = match piece {
                Piece::Line(_) => Motion::Line { to, feed: FeedRef::Cut },
                Piece::Arc(arc) => {
                    let turn = turn_of(*arc).turned_over();
                    Motion::Arc { arc: ArcTo { to, centre: arc.centre, turn }, feed: FeedRef::Cut }
                }
            };
            writer.push(Move::new(MoveKind::LeadIn, motion)?)?;
        }
    }
    Ok(())
}

/// A ring of a region by its place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RingPlace {
    /// Its place from the walls in.
    pub(crate) place: usize,
    /// How far the first one is kept off the walls, mm.
    pub(crate) keep: f64,
}

/// Where a ring of a pocket stands.
#[derive(Clone, Copy)]
struct RingAt {
    /// How far its walls stand from those of the ring before it.
    apart: Length,
    /// How far they stand from the walls of the region, mm.
    off: f64,
}

/// A loop ready to be cut: relieved at its corners, with the way down into it.
struct Ready {
    /// The loop, with its leads.
    lap: LedLoop,
    /// The way onto it.
    reach: Reach,
    /// The circle of the helix down beside where it is come onto; none for another way onto it.
    circle: Vec<Piece>,
}

impl Ready {
    /// Where the cutter comes to run it.
    fn begins(&self) -> Option<Point2> {
        self.lap.begins()
    }
}

/// A loop about to be run at a level: where the cutter comes to run it, and where the cutter stands at that level, if
/// it does.
#[derive(Clone, Copy)]
struct Entering<'a> {
    ready: &'a Ready,
    start: Point2,
    at: Option<Point2>,
    layer: Layer,
}

/// Why a pocket was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PocketRefusal {
    /// No region was given.
    NoRegions,
    /// Nothing of the region is left for a cutter of this diameter.
    ToolTooBig {
        /// The diameter.
        diameter: Length,
    },
    /// The helix down beside an innermost loop cuts into a wall or an island.
    HelixTooWide {
        /// The radius of the helix.
        radius: Length,
    },
    /// The leads of a loop along the walls fit nowhere along it: a lead cuts into a wall or an island everywhere.
    LeadHitsWall,
    /// Compensation told to the controller with no lead in or no lead out to go on and off along.
    CompensationNeedsLead,
    /// Compensation told to the controller with the inner corners relieved: a relief runs back on itself.
    CompensationWithRelief,
    /// The controller cannot run its centre told the line of the walls: an inner arc or a nook of them is tighter than
    /// a cutter of this diameter.
    CompensationGouges {
        /// The diameter.
        diameter: Length,
    },
    /// More rings than a pocket is cleared by: a stepover far too small.
    TooManyRings {
        /// The most.
        most: u32,
    },
    /// An adaptive clearing finds no place of the region with room for the circle it goes down round, by a ramp or
    /// straight down.
    NoRoomToEnter {
        /// The radius of the circle.
        radius: Length,
    },
    /// More steps than an adaptive clearing of a region takes: a load far too small.
    TooManySteps {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// The region was not offset.
    Offset(OffsetRefusal),
    /// A ring was not laid as pieces: a fault of the strategy.
    PieceNotLaid,
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}
