//! The 2D profile: the cutter run along chains of plane curves, beside them or on them, level by level down to the
//! bottom, entered and left by leads, climb or conventional.
//!
//! The path of the cutter's centre is the chain offset by the radius of the cutter and the stock left, by THE offset of
//! the program ([`Contour::offset_joined`]), its convex joints rounded so the cutter rolls round a corner and stays at
//! its distance from the part everywhere. Lines and arcs stay lines and arcs to the post. The centre is computed here
//! in every way of compensating; told to the controller ([`crate::Compensation`]), the walls carry the spans it
//! compensates and, with the radius left to it, the line of the part it is told instead (`compensated.rs`).
//!
//! The way round follows from the side and the cut asked: with the spindle turning clockwise, climb milling keeps the
//! material on the right of the cutter's motion (the cutter on its left), so an outside loop runs clockwise and an
//! inside one counter-clockwise; conventional milling runs the other way, and a spindle turning counter-clockwise
//! turns both round.
//!
//! The moves of one chain: a rapid to the start of the lead at the clearance height, down to the retract height, then
//! for every level the way down ([`crate::entry::go_down`]) - straight, round a helix beside the start, along the lead
//! or along the loop or the run itself - the lead in, the loop or run, the lead out and a rapid up to the retract
//! height; asked to stay down ([`Between::StayDown`]), a closed loop goes on down round itself from level to level, led
//! on at the first and off at the last only; after the chain up to the clearance height. With a finishing pass asked,
//! the levels are cut farther from the wall, then the cutter goes down once more where they cleared the way, onto the
//! wall at its full depth. A closed loop begins at the middle of its longest piece, the one nearest the start asked at
//! its place nearest to it. With passes aside asked ([`Aside`]), rings round what is cut outside take the stock off
//! from its edge in before the first outline of it (`aside.rs`).

mod aside;
mod band;
mod compensated;

use qymcad_curve2::{Closure, Contour, LineJoints, Offset, OffsetRefusal, OffsetSide, Winding};
use qymcad_math::{Length, Point2, Point3, Unit2, tol};

use crate::before::CutBefore;
use crate::compensation::{Compensation, Told};
use crate::cut::{Comes, Layer, Leaves, Pass, PassTold, Stand, Way, layers, rapid, way_round};
use crate::entry::{Between, Meet};
use crate::lead::{LeadPieces, LeadsOn, helix_down};
use crate::piece::{Piece, begun_at, begun_mid_longest, length_of, nearest, pieces_of, reversed};
use crate::relief::{Walls, relieved};
use crate::tabs::{CourseBeside, Cut, Held, TabCut, Tabs, TabsBeside, begun_off};
use crate::told_line::ToldWall;
use crate::{
    EndMill, Entry, FeedTable, FinishStock, Heights, InnerCorners, InputRefusal, Lead, Leads, MoveKind, MoveRefusal,
    SpindleTurn, StepDown, Toolpath, ToolpathWriter,
};
pub use aside::{Aside, StockOutline};
use band::Band;
use compensated::WallTold;

/// Where the cutter runs relative to a chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Outside a closed chain: the outline of a part.
    Outside,
    /// Inside a closed chain: a hole, the wall of a pocket.
    Inside,
    /// On the chain, its centre on the curve: engraving, a slot the width of the cutter.
    On,
    /// To the left of the chain, looking along it: an open chain, or a closed one taken by its own way.
    Left,
    /// To the right of the chain, looking along it.
    Right,
}

/// How the cutter meets the material. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Direction {
    /// The teeth enter the material at its thickest: the material on the right of the motion for a spindle turning
    /// clockwise.
    Climb,
    /// The teeth enter the material at its thinnest: the material on the left of the motion for a spindle turning
    /// clockwise.
    Conventional,
}

/// A chain and where the cutter runs relative to it.
#[derive(Clone, Debug)]
pub struct SidedChain<T: Copy> {
    /// The chain.
    pub chain: Contour<T>,
    /// Where the cutter runs.
    pub side: Side,
}

/// What a 2D profile is asked with.
#[derive(Clone, Copy, Debug)]
pub struct ProfileJob<'a, T: Copy> {
    /// The chains to run along, each on its side, in the order cut.
    pub chains: &'a [SidedChain<T>],
    /// The cutter.
    pub tool: EndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How much material is left on the wall for a later pass: the cutter's centre stands its radius and this far
    /// from the chain. Below zero cuts past the chain (a fit); never on a chain run [`Side::On`].
    pub stock_to_leave: Length,
    /// How much more than that the passes by the step down leave on the walls, for a last pass to take at the full
    /// depth, so no step shows on the wall; `None` for no such pass.
    pub finish: Option<FinishStock>,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// The leads into and out of every pass.
    pub leads: Leads,
    /// How every pass goes down into the material.
    pub entry: Entry,
    /// The place the closed course nearest to it begins nearest to; every other one, and each with `None`, begins at
    /// the middle of its longest piece.
    pub start: Option<Point2>,
    /// What is done at the inner corners of the walls.
    pub corners: InnerCorners,
    /// The tabs left along every chain where the cut goes under their tops; `None` for none.
    pub tabs: Option<Tabs>,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns, which decides the way round for a direction.
    pub spindle: SpindleTurn,
    /// How the radius of the cutter is told to the controller along the walls.
    pub compensation: Compensation,
    /// How the cutter goes from one level of a course to the next.
    pub between: Between,
    /// The passes aside that take the stock off round the outlines cut outside, from its edge in; `None` for the
    /// passes along the walls alone.
    pub aside: Option<Aside>,
}

/// How far the cutter's centre keeps from the chains of a job.
#[derive(Clone, Copy)]
struct Keep {
    /// From a chain it runs beside: its radius and the stock left for now.
    beside: f64,
}

impl Keep {
    /// From a chain cut on `side`: nothing on the chain.
    fn of(self, side: Side) -> f64 {
        match side {
            Side::On => 0.0,
            Side::Outside | Side::Inside | Side::Left | Side::Right => self.beside,
        }
    }
}

/// The chain as it is offset: closed chains asked by outside or inside turned counter-clockwise, so the outside is
/// their right and the inside their left.
struct Laying<T: Copy> {
    base: Contour<T>,
    stand: Stand,
}

/// What the cutter runs round one offset loop or along one offset run, in the order it runs.
struct Course {
    /// The place of its chain in the list.
    chain: usize,
    pieces: Vec<Piece>,
    /// Whether it comes back to where it begins.
    closure: Closure,
    /// The side of the motion the air is on; `None` for a course run on the chain.
    air: Option<OffsetSide>,
    /// The way it runs along its chain.
    way: Way,
    /// Who chose where it begins.
    begun: Begun,
    /// The way it is left at its end, along its wall; `None` for no piece.
    leaves: Option<Unit2>,
}

/// Who chose where a course begins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Begun {
    /// The strategy.
    ByItself,
    /// The person: at the place of it nearest the start asked.
    Asked,
}

/// The chain a job is begun on, and where.
#[derive(Clone, Copy)]
struct StartOn {
    /// The place of the chain in the list.
    chain: usize,
    /// The start asked.
    at: Point2,
}

impl Course {
    /// How long it is.
    fn length(&self) -> f64 {
        length_of(&self.pieces)
    }

    /// It run along `pieces` instead.
    fn along(&self, pieces: Vec<Piece>) -> Course {
        Course { leaves: pieces.last().and_then(|last| last.way_at_end()), pieces, ..*self }
    }

    /// It with the cuts out of its inner corners towards `walls`; as it is with none to relieve.
    fn relieved(self, walls: Option<&Walls<'_>>) -> Course {
        let (Some(walls), Some(air)) = (walls, self.air) else { return self };
        Course { pieces: relieved(&self.pieces, &walls.spurs(&self.pieces, air)), ..self }
    }
}

/// The courses of one chain.
struct OfChain {
    /// Those the passes by the step down run before a finishing pass; none without one.
    rough: Vec<Course>,
    /// Those along the walls as they are left.
    walls: Vec<Course>,
}

/// What every chain of a job is cut with.
struct Alike<'a, T: Copy> {
    /// What the leads are checked against.
    band: Option<Band<'a, T>>,
    /// The length of the longest course along a wall.
    longest: f64,
    /// How far from the chains the passes by the step down run: of the walls, or farther by what a finishing pass
    /// takes.
    beside: f64,
    /// The levels of the passes by the step down.
    levels: Vec<Layer>,
    /// The walls the courses before a finishing pass are relieved against; `None` for corners left as they are.
    rough_walls: Option<Walls<'a>>,
}

/// The ways onto one course and off it at the level of a pass: where the cutter comes down and where it goes up.
struct Passway {
    leads: LeadPieces,
    /// The circle of the helix it goes down by; none for another way down.
    circle: Vec<Piece>,
    down: Point2,
    up: Point2,
}

impl Passway {
    /// The pieces cut level on the ways: the leads. The floor of a helix stays a slope, so a later pass does not go
    /// straight down there.
    fn level(&self) -> impl Iterator<Item = &Piece> {
        self.leads.lead_in.iter().chain(&self.leads.lead_out)
    }
}

/// A course along a wall with the tabs left on it.
struct HeldWall<'a> {
    course: &'a Course,
    held: Held<'a>,
}

/// A course ready to be cut.
#[derive(Clone, Copy)]
struct Laid<'a> {
    course: &'a Course,
    /// Its pieces with the tabs on them.
    held: &'a Held<'a>,
    /// The ways onto it and off.
    passway: &'a Passway,
    /// The levels it is cut at.
    levels: &'a [Layer],
    /// The place beside its start cut already to the last of them, where the cutter goes down; `None` for a course
    /// that cuts its own way down.
    lane: Option<Point2>,
    /// What the controller is told along it; `None` for nothing.
    told: Option<PassTold<'a>>,
}

/// A level of a course and the one below it, as the way between them is chosen by.
#[derive(Clone, Copy)]
struct LevelPair<'c, 'd> {
    course: &'d Course,
    /// The course at the level.
    now: Cut<'c>,
    /// The course at the level below; `None` at the last.
    next: Option<Cut<'c>>,
    /// What the controller is told along it; `None` for nothing.
    told: Option<PassTold<'d>>,
}

/// How the cutter leaves a level, and so comes to the next.
struct Onward<'c> {
    leaves: Leaves,
    comes: Comes<'c>,
}

impl<T: Copy> ProfileJob<'_, T> {
    /// THE TOOLPATH OF THE PROFILE: every chain offset to its side, run level by level from the top to the bottom, then
    /// with a finishing pass asked once more at the full depth along its walls. Where the passes before did not clear
    /// the way - a nook narrower than the cutter and the finish - the finishing pass goes down by the steps too.
    ///
    /// # Errors
    ///
    /// [`ProfileRefusal::NoChains`] for no chain; [`ProfileRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`] for
    /// a depth past the flutes; [`ProfileRefusal::StockOnCentreline`], [`ProfileRefusal::Input`] with
    /// [`InputRefusal::StockPastTool`] and [`ProfileRefusal::LeadOnCentreline`] for stock or leads the side cannot
    /// take; [`ProfileRefusal::SideOfOpenChain`] for outside or inside asked of an open chain;
    /// [`ProfileRefusal::ToolTooBig`] where nothing of a chain is left for the cutter; [`ProfileRefusal::LeadHitsPart`]
    /// and [`ProfileRefusal::HelixHitsPart`] for a lead and a helix that cut into a chain;
    /// [`ProfileRefusal::TabsTooMany`] for tabs the longest course does not hold; [`ProfileRefusal::TooManyAside`] for
    /// passes aside a stepover far too small for; [`ProfileRefusal::Input`] for a stock not finite, a stepover past the
    /// radius of the flat or too many passes; [`ProfileRefusal::Move`], [`ProfileRefusal::Offset`] and
    /// [`ProfileRefusal::PieceNotLaid`] for a fault of the strategy.
    pub fn toolpath(&self) -> Result<Toolpath, ProfileRefusal> {
        if self.chains.is_empty() {
            return Err(ProfileRefusal::NoChains);
        }
        compensated::checked(self)?;
        self.tool.reaches(self.heights.depth()).map_err(ProfileRefusal::Input)?;
        let keep = self.keep()?;
        let levels = layers(self.heights, self.step_down).map_err(ProfileRefusal::Input)?;
        let chains = self.laid_chains(keep)?;
        let longest = chains.iter().flat_map(|one| &one.walls).map(Course::length).fold(0.0, f64::max);
        let rough = self.roughing(keep)?;
        let beside = rough.unwrap_or(keep).beside;
        let rough_walls = rough.and_then(|keep| self.relief_of(keep));
        let alike = Alike { band: self.band(keep)?, longest, beside, levels, rough_walls };
        let around = self.around(keep)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        for (index, one) in chains.iter().enumerate() {
            // the holes stand before their outline in the list: they are cut while the part is whole in its stock
            if let Some(around) = around.as_ref().filter(|around| around.first == index) {
                self.cut_aside(&mut writer, around, &alike)?;
            }
            self.cut_chain(&mut writer, one, &alike)?;
        }
        Ok(writer.finish())
    }

    /// The courses of every chain: those along its walls, `keep` from them, and those before the finishing pass.
    fn laid_chains(&self, keep: Keep) -> Result<Vec<OfChain>, ProfileRefusal> {
        let rough = self.roughing(keep)?;
        let relief = self.relief_of(keep);
        let mut chains: Vec<OfChain> = Vec::new();
        let start = self.start_on();
        for (index, chain) in self.chains.iter().enumerate() {
            let at = start.filter(|start| start.chain == index).map(|start| start.at);
            let courses = |keep| self.courses(index, chain, keep, at);
            let walls = courses(keep)?;
            let walls = walls.into_iter().map(|course| course.relieved(relief.as_ref())).collect();
            let rough = match rough.map(courses) {
                // nothing is left between the walls for the cutter and the finish: the walls are cut by the steps
                None | Some(Err(ProfileRefusal::ToolTooBig { .. })) => Vec::new(),
                Some(courses) => courses?,
            };
            chains.push(OfChain { rough, walls });
        }
        Ok(chains)
    }

    /// The chain nearest the start asked; `None` with none asked.
    fn start_on(&self) -> Option<StartOn> {
        let at = self.start?;
        let far = |sided: &SidedChain<T>| sided.chain.distance_to(at).unwrap_or(f64::INFINITY);
        let chain = (0..self.chains.len()).min_by(|one, other| {
            let off = |index: &usize| self.chains.get(*index).map_or(f64::INFINITY, far);
            off(one).total_cmp(&off(other))
        })?;
        Some(StartOn { chain, at })
    }

    /// The moves of one chain: its rough courses with the tabs where those of the walls stand, then its walls: once
    /// at the full depth, going down where the rough courses cleared the way, by the steps where they did not.
    fn cut_chain(
        &self,
        writer: &mut ToolpathWriter,
        chain: &OfChain,
        alike: &Alike<'_, T>,
    ) -> Result<(), ProfileRefusal> {
        let OfChain { rough, walls } = chain;
        let mut held_walls: Vec<HeldWall<'_>> = Vec::new();
        for course in walls {
            held_walls.push(HeldWall { course, held: self.held(course, alike.longest)? });
        }
        let places = held_walls.iter().flat_map(|wall| wall.held.places().iter().copied()).collect();
        let beside = TabsBeside { places, within: self.tabs_reach() };
        let begun = rough.iter().map(|course| Self::begun_beside(course, &beside));
        let begun = begun.map(|course| course.map(|course| course.relieved(alike.rough_walls.as_ref())));
        let begun: Vec<Course> = begun.collect::<Result<_, _>>()?;
        let held: Option<Vec<Held<'_>>> =
            begun.iter().map(|course| self.held_beside(course, &beside)).collect::<Result<_, _>>()?;
        // a rough course too short for the tabs of its walls would cut them through: the walls are cut by the steps
        let rough = if held.is_some() { &begun[..] } else { &[] };
        let mut cut: Vec<Piece> = Vec::new();
        for (course, held) in rough.iter().zip(held.iter().flatten()) {
            let passway = &self.passway(course, alike.band.as_ref())?;
            let laid = Laid { course, held, passway, levels: &alike.levels, lane: None, told: None };
            self.moves(writer, laid).map_err(ProfileRefusal::Move)?;
            cut.extend(course.pieces.iter().chain(passway.level()));
        }
        self.cut_walls(writer, &held_walls, &CutBefore::of(cut, self.tool), alike)
    }

    /// The moves along the walls, each course with its tabs: once at the full depth where `before` cleared the way, by
    /// the steps where it did not.
    fn cut_walls(
        &self,
        writer: &mut ToolpathWriter,
        walls: &[HeldWall<'_>],
        before: &CutBefore,
        alike: &Alike<'_, T>,
    ) -> Result<(), ProfileRefusal> {
        let whole = [Layer { above: self.heights.top(), z: self.heights.bottom() }];
        for wall in walls {
            let course = wall.course;
            let passway = &self.passway(course, alike.band.as_ref())?;
            let mut onto = passway.leads.lead_in.iter().chain(&course.pieces).copied();
            let start = onto.clone().next().map(Piece::start);
            let lane = start.filter(|_| before.leaves_light(&mut onto)).and_then(|start| before.beside(start));
            let levels = if lane.is_some() { &whole[..] } else { &alike.levels };
            let WallTold { held, told } = compensated::told_over_tabs(self, wall, &passway.leads)?;
            let laid = Laid { course, held: &held, passway, levels, lane, told: told.as_ref().map(ToldWall::told) };
            self.moves(writer, laid).map_err(ProfileRefusal::Move)?;
        }
        Ok(())
    }

    /// The walls the inner corners of courses kept `keep` off them are relieved against; `None` for corners left as
    /// the cutter leaves them.
    fn relief_of(&self, keep: Keep) -> Option<Walls<'_>> {
        let beside = self.chains.iter().filter(|one| one.side != Side::On).map(|one| &one.chain);
        match self.corners {
            InnerCorners::Rounded => None,
            InnerCorners::Relieved => Some(Walls::of(beside, keep.beside)),
        }
    }

    /// The rough course `course` begun off the tabs `beside` it; one that does not close, or whose start the person
    /// chose, begins where it begins.
    fn begun_beside(course: &Course, beside: &TabsBeside) -> Result<Course, ProfileRefusal> {
        let pieces = match (course.closure, course.begun) {
            (Closure::Closed, Begun::ByItself) => begun_off(&course.pieces, beside),
            (Closure::Closed, Begun::Asked) | (Closure::Open, _) => Some(course.pieces.clone()),
        };
        Ok(course.along(pieces.ok_or(ProfileRefusal::PieceNotLaid { chain: course.chain })?))
    }

    /// How far from a rough course the middle of a tab of its walls may stand: the finish off a straight wall, farther
    /// round a sharp inner corner; the walls of another loop stand at least the cutter farther still.
    fn tabs_reach(&self) -> f64 {
        self.tool.diameter().length().mm + 2.0 * self.finish.map_or(0.0, |finish| finish.length().mm)
    }

    /// The band the leads and the helix are checked against; `None` where there is none of them to check.
    fn band(&self, keep: Keep) -> Result<Option<Band<'_, T>>, ProfileRefusal> {
        match (self.leads.lead_in, self.leads.lead_out, self.entry) {
            (Lead::Direct, Lead::Direct, Entry::Plunge | Entry::Ramp(_)) => Ok(None),
            (Lead::Straight(_) | Lead::Arc(_), _, _)
            | (_, Lead::Straight(_) | Lead::Arc(_), _)
            | (_, _, Entry::Helix(_)) => Band::of(self.chains, keep).map(Some),
        }
    }

    /// How far the cutter's centre keeps from the chains: its radius and the stock for a side, nothing on the chain. A
    /// stock, a lead and a helix are refused where any chain is run on, which leaves none of them.
    fn keep(&self) -> Result<Keep, ProfileRefusal> {
        let stock = self.stock_to_leave;
        if !stock.mm.is_finite() {
            return Err(ProfileRefusal::Input(InputRefusal::NotFinite));
        }
        if self.chains.iter().any(|one| one.side == Side::On) {
            if stock.mm.abs() > tol::SAME_POINT.mm {
                return Err(ProfileRefusal::StockOnCentreline { stock });
            }
            if !self.leads.is_direct() {
                return Err(ProfileRefusal::LeadOnCentreline);
            }
            if matches!(self.entry, Entry::Helix(_)) {
                return Err(ProfileRefusal::HelixOnCentreline);
            }
        }
        if self.chains.iter().all(|one| one.side == Side::On) {
            return Ok(Keep { beside: 0.0 });
        }
        self.tool.keeps_off(stock).map(|keep| Keep { beside: keep.mm }).map_err(ProfileRefusal::Input)
    }

    /// How far the passes before a finishing pass keep from the chains, against `keep` of the walls themselves; `None`
    /// with no such pass.
    fn roughing(&self, keep: Keep) -> Result<Option<Keep>, ProfileRefusal> {
        let Some(stock) = self.finish.map(FinishStock::length) else { return Ok(None) };
        if self.chains.iter().any(|one| one.side == Side::On) {
            return Err(ProfileRefusal::StockOnCentreline { stock });
        }
        Ok(Some(Keep { beside: keep.beside + stock.mm }))
    }

    /// The chain turned for its side, and the side the cutter stands on.
    fn laying(index: usize, sided: &SidedChain<T>) -> Result<Laying<T>, ProfileRefusal> {
        let SidedChain { chain, side } = sided;
        let closed_only = |stand: OffsetSide| match chain.closure() {
            Closure::Closed => {
                Ok(Laying { base: chain.canonical(Winding::CounterClockwise), stand: Stand::Beside(stand) })
            }
            Closure::Open => Err(ProfileRefusal::SideOfOpenChain { chain: index }),
        };
        match side {
            Side::Outside => closed_only(OffsetSide::Right),
            Side::Inside => closed_only(OffsetSide::Left),
            Side::Left => Ok(Laying { base: chain.clone(), stand: Stand::Beside(OffsetSide::Left) }),
            Side::Right => Ok(Laying { base: chain.clone(), stand: Stand::Beside(OffsetSide::Right) }),
            Side::On => Ok(Laying { base: chain.clone(), stand: Stand::Over }),
        }
    }

    /// The courses the cutter runs for one chain: one per loop or run of its offset, each in the way the direction
    /// asks, begun at the middle of its longest piece, but the one nearest `start`, where one is asked of this chain.
    fn courses(
        &self,
        index: usize,
        sided: &SidedChain<T>,
        keep: Keep,
        start: Option<Point2>,
    ) -> Result<Vec<Course>, ProfileRefusal> {
        let laying = Self::laying(index, sided)?;
        let laid: Vec<Contour<T>> = match laying.stand {
            Stand::Over => vec![laying.base.clone()],
            Stand::Beside(side) => laying
                .base
                .offset_joined(Offset { distance: Length::mm(keep.of(sided.side)), side }, LineJoints::Rounded)
                .map_err(|cause| match cause {
                    OffsetRefusal::PastRadius { .. } | OffsetRefusal::CollapsesToNothing => {
                        ProfileRefusal::ToolTooBig { chain: index, diameter: self.tool.diameter().length() }
                    }
                    OffsetRefusal::NotFinite => ProfileRefusal::Offset { chain: index, cause },
                })?,
        };
        let not_laid = ProfileRefusal::PieceNotLaid { chain: index };
        let courses = laid.iter().map(|along| self.course(index, along, laying.stand).ok_or(not_laid));
        let mut courses = courses.collect::<Result<Vec<Course>, _>>()?;
        if let Some(start) = start {
            let off = |course: &Course| nearest(&course.pieces, start).map_or(f64::INFINITY, |near| near.distance);
            let closed = courses.iter_mut().filter(|course| course.closure == Closure::Closed);
            if let Some(course) = closed.min_by(|one, other| off(one).total_cmp(&off(other))) {
                let at = nearest(&course.pieces, start).ok_or(not_laid)?.place;
                let pieces = begun_at(&course.pieces, at).ok_or(not_laid)?;
                *course = Course { begun: Begun::Asked, ..course.along(pieces) };
            }
        }
        Ok(courses)
    }

    /// The course of one loop or run `along` of the offset of the chain at `chain`, the cutter standing `stand`.
    /// The offset lays every loop the way its chain runs at the matching place, an island and a hole alike, so the
    /// cutter's side of each faces away from the chain (the probe of the hand of the wall holds it).
    fn course(&self, chain: usize, along: &Contour<T>, stand: Stand) -> Option<Course> {
        let way = way_round(self.direction, self.spindle, stand);
        let pieces = pieces_of(along)?;
        let pieces = match way {
            Way::Along => pieces,
            Way::Against => reversed(&pieces)?,
        };
        let closure = along.closure();
        let pieces = begun_mid_longest(pieces, closure)?;
        let leaves = pieces.last().and_then(|last| last.way_at_end());
        Some(Course { chain, pieces, closure, air: stand.air(way), way, begun: Begun::ByItself, leaves })
    }

    /// The ways onto `course` and off it, none of them nearer a chain than the course itself.
    fn passway(&self, course: &Course, band: Option<&Band<'_, T>>) -> Result<Passway, ProfileRefusal> {
        let chain = course.chain;
        let way = self.way_laid(course).ok_or(ProfileRefusal::LeadHitsPart { chain })?;
        let clear = |pieces: &[Piece]| pieces.is_empty() || band.is_some_and(|band| band.clears(pieces));
        if !(clear(&way.leads.lead_in) && clear(&way.leads.lead_out)) {
            return Err(ProfileRefusal::LeadHitsPart { chain });
        }
        match self.entry {
            Entry::Helix(helix) if !clear(&way.circle) => {
                Err(ProfileRefusal::HelixHitsPart { chain, radius: helix.radius() })
            }
            Entry::Plunge | Entry::Ramp(_) | Entry::Helix(_) => Ok(way),
        }
    }

    /// The leads and the helix of `course` where they are asked to lie; `None` where one is not laid or the course has
    /// no way at an end.
    fn way_laid(&self, course: &Course) -> Option<Passway> {
        let first = *course.pieces.first()?;
        let last = *course.pieces.last()?;
        let mut leads = LeadPieces::default();
        let mut circle = Vec::new();
        if let Some(air) = course.air {
            let enter = Meet { at: first.start(), way: first.way_at_start()?, air };
            let leave = Meet { at: last.end(), way: course.leaves?, air };
            // compensation goes on and off along a straight move: an arc lead is run up to and out of
            let run = (self.compensation.told() != Told::Nothing).then(|| self.tool.radius());
            leads = LeadsOn { leads: self.leads, run, enter, leave }.laid()?;
            if let Entry::Helix(helix) = self.entry {
                circle = helix_down(helix, &leads.lead_in, enter)?;
            }
        }
        let down = leads.lead_in.first().map_or(first.start(), |piece| piece.start());
        let up = leads.lead_out.last().map_or(last.end(), |piece| piece.end());
        Some(Passway { leads, circle, down, up })
    }

    /// A course with its tabs, where tabs are asked: the longest, `longest` long, with every one of
    /// them, a shorter one - a hole beside the outline - with as many as it holds.
    fn held<'c>(&self, course: &'c Course, longest: f64) -> Result<Held<'c>, ProfileRefusal> {
        let Some(tabs) = self.tabs else { return Ok(Held::free(&course.pieces)) };
        let cut = self.tab_cut(tabs)?;
        if course.length() < longest - tol::SAME_POINT.mm {
            return Ok(Held::fitted(tabs, &course.pieces, cut));
        }
        Held::whole(tabs, &course.pieces, cut).ok_or(ProfileRefusal::TabsTooMany { chain: course.chain })
    }

    /// The course `course` of the passes before a finishing pass with the tabs of the walls beside it;
    /// `None` for one too short to hold them.
    fn held_beside<'c>(&self, course: &'c Course, beside: &'c TabsBeside) -> Result<Option<Held<'c>>, ProfileRefusal> {
        let Some(tabs) = self.tabs else { return Ok(Some(Held::free(&course.pieces))) };
        Ok(Held::beside(tabs, CourseBeside { pieces: &course.pieces, beside }, self.tab_cut(tabs)?))
    }

    /// What `tabs` are left by in this job.
    fn tab_cut(&self, tabs: Tabs) -> Result<TabCut, ProfileRefusal> {
        let top = tabs.top_in(self.heights).map_err(ProfileRefusal::Input)?;
        Ok(TabCut { tool: self.tool, top })
    }

    /// HOW THE CUTTER GOES FROM A LEVEL OF A COURSE TO THE NEXT: on down round it where it is asked to stay down and
    /// can go on - a closed course, free of tabs at both levels, nothing told to the controller - else up and down
    /// again.
    fn onward<'c>(&self, ask: LevelPair<'c, '_>) -> Onward<'c> {
        let LevelPair { course, now, next, told } = ask;
        let stays = self.between == Between::StayDown && course.closure == Closure::Closed && told.is_none();
        let free_below = match next {
            Some(Cut::Free(pieces)) if stays && matches!(now, Cut::Free(_)) => Some(pieces),
            Some(Cut::Free(_) | Cut::OverTabs(_)) | None => None,
        };
        match free_below {
            Some(course) => Onward { leaves: Leaves::Down, comes: Comes::Along { course } },
            None => Onward { leaves: Leaves::Up, comes: Comes::FromAbove },
        }
    }

    /// The moves of one course, every level of it.
    fn moves(&self, writer: &mut ToolpathWriter, laid: Laid<'_>) -> Result<(), MoveRefusal> {
        let Laid { course, held, passway, levels, lane, told } = laid;
        let down = lane.unwrap_or(passway.down);
        let clearance = self.heights.clearance();
        writer.push(rapid(MoveKind::Rapid, Point3::at(down, clearance))?)?;
        let mut comes = Comes::FromAbove;
        let mut below = levels.iter().skip(1);
        for &layer in levels {
            let next = below.next().map(|next| held.at(next.z));
            let onward = self.onward(LevelPair { course, now: held.at(layer.z), next, told });
            let pass = Pass {
                down,
                lane,
                up: passway.up,
                circle: &passway.circle,
                lead_in: &passway.leads.lead_in,
                course: held.at(layer.z),
                lead_out: &passway.leads.lead_out,
                layer,
                closure: course.closure,
                entry: self.entry,
                heights: self.heights,
                told,
                comes,
                leaves: onward.leaves,
            };
            crate::cut::pass(writer, &pass)?;
            comes = onward.comes;
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(passway.up, clearance))?)?;
        Ok(())
    }
}

/// Why a profile was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProfileRefusal {
    /// No chain was given.
    NoChains,
    /// Outside or inside asked of an open chain, which has neither.
    SideOfOpenChain {
        /// The place of the chain in the list.
        chain: usize,
    },
    /// Nothing of a chain is left for the cutter: the inside is narrower than the cutter and the stock.
    ToolTooBig {
        /// The place of the chain in the list.
        chain: usize,
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// The offset of a chain was refused for a cause the job rules out (a distance or a chain not finite, both
    /// checked before): a fault of the strategy.
    Offset {
        /// The place of the chain in the list.
        chain: usize,
        /// Why the offset was refused.
        cause: OffsetRefusal,
    },
    /// Stock asked of a cutter run on the chain, which leaves none either side.
    StockOnCentreline {
        /// The stock asked.
        stock: Length,
    },
    /// A lead asked of a cutter run on the chain, which has no side away from the material.
    LeadOnCentreline,
    /// A lead of a course cuts into a chain, or is not laid at the end of the course (an end of no way, an arc of
    /// the lead not laid).
    LeadHitsPart {
        /// The place in the list of the chain whose course the lead belongs to.
        chain: usize,
    },
    /// A helix asked of a cutter run on the chain: it would cut the wall of the slot.
    HelixOnCentreline,
    /// The helix beside a course cuts into a chain.
    HelixHitsPart {
        /// The place in the list of the chain whose course the helix belongs to.
        chain: usize,
        /// The radius of the helix.
        radius: Length,
    },
    /// The tabs take more than half of a course: too many of them, or too wide for it.
    TabsTooMany {
        /// The place of the chain in the list.
        chain: usize,
    },
    /// The passes aside would be more rings than are laid: a stepover far too small for the stock.
    TooManyAside {
        /// How many are laid at most.
        most: u32,
    },
    /// A value of the job is refused as an input: the stock not finite, or heights and a step down not divided into
    /// passes.
    Input(InputRefusal),
    /// A piece of a course was not laid as a line or an arc of less than a whole turn, which the curves of an offset
    /// always are: a fault of the strategy.
    PieceNotLaid {
        /// The place of the chain in the list.
        chain: usize,
    },
    /// The strategy laid a move against the language of a toolpath: a fault of the strategy.
    Move(MoveRefusal),
    /// The radius told to the controller for a cutter run on the chain, which has no side to offset to.
    CompensationOnCentreline,
    /// The radius told to the controller with no lead in or out: it turns compensation on along a straight move onto
    /// the wall and off along one off it.
    CompensationNeedsLead,
    /// The radius told to the controller with the inner corners relieved: the cutter runs back on itself there.
    CompensationWithRelief,
    /// The radius left to the controller with a tab over the corner a contour begins at: on a corner the controller
    /// stands at one place alone, and the tab cannot be carried past the start.
    CompensationWithTabs,
    /// The controller cannot offset the line of a chain by the radius: a concave arc or a nook of it is tighter than
    /// the cutter, and the controller stops in alarm there.
    CompensationGouges {
        /// The place of the chain in the list.
        chain: usize,
        /// The diameter of the cutter.
        diameter: Length,
    },
}
