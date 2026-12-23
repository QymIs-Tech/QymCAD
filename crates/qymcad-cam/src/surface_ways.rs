//! THE STRATEGIES OVER A SURFACE, each called with the one asking of a cut over it ([`SurfaceCut`]). The one job owned
//! here: the values a way of the record holds -> the job of its strategy, and its refusal placed in the words of the
//! record ([`SurfaceFault`]).

use std::num::NonZeroU32;

use qymcad_math::{Length, Point2, Span2};
use qymcad_toolpath::{
    Between, Direction, DownBy, Dropped, EngravedDepth, Entry, EntrySlope, InputRefusal, Lead, LeadSize, Leads, Leave,
    ParallelJob, ParallelRefusal, PencilJob, PencilRefusal, ProjectJob, ProjectRefusal, RoughJob, RoughRefusal,
    Scallop, SidePasses, StepDown, Stepover, Surface, SurfaceRefusal, Toolpath, WaterlineJob, WaterlineRefusal,
};

use crate::uncut::Uncut;
use crate::{
    CamRefusal, CutsWhat, ParallelWay, PencilWay, ProjectWay, RoughWay, StockFound, SurfaceCut, SurfaceFault,
    SurfaceStep, SurfaceWay, WaterlineWay,
};

/// The way low from a pass to the next, in radii of the cutter: farther apart the rise takes less time than the feed.
const LOW_WITHIN: f64 = 3.0;

/// How far a stretch goes on past where its slope ends, in radii.
const OVERLAP: f64 = 0.25;

/// The radius of the arc onto a wall, in radii.
const LEAD: f64 = 0.5;

/// The shortest joint run along, in radii of the tip.
const SHORTEST: f64 = 0.5;

/// How much of a drawing off the part is told, in tolerances: an end of a line on the very edge strays by one.
const OFF_TOLD: f64 = 2.0;

/// The moves of a cut over a surface, and what of its work they leave.
pub(crate) struct CutLaid {
    /// The moves.
    pub(crate) path: Toolpath,
    /// What they leave uncut.
    pub(crate) uncut: Option<Uncut>,
}

impl CutLaid {
    /// Moves that leave nothing.
    fn whole(path: Toolpath) -> CutLaid {
        CutLaid { path, uncut: None }
    }
}

/// A part no surface is read of.
fn unread(refusal: SurfaceRefusal) -> CamRefusal {
    CamRefusal::Surface { fault: SurfaceFault::Unread { refusal } }
}

/// A value no strategy takes.
fn value(value: InputRefusal) -> CamRefusal {
    CamRefusal::Value { value }
}

impl SurfaceCut<'_> {
    /// THE PATH OF THE CUT by the strategy of its way.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Value`] for a value its strategy does not take, [`CamRefusal::Surface`] for what it refuses,
    /// [`CamRefusal::Stopped`] once `stopped` says so.
    pub(crate) fn laid(&self, stopped: &dyn Fn() -> bool) -> Result<CutLaid, CamRefusal> {
        match self.way {
            SurfaceWay::Waterline(way) => self.waterline(*way, stopped).map(CutLaid::whole),
            SurfaceWay::Pencil(way) => self.pencil(*way, stopped).map(CutLaid::whole),
            SurfaceWay::Parallel(way) => self.parallel(*way, stopped).map(CutLaid::whole),
            SurfaceWay::Project(way) => self.project(way, stopped),
            SurfaceWay::Rough(way) => self.rough(*way, stopped),
        }
    }

    /// The window of the cut: the box of the part and room beside it for the cutter with its leads.
    fn window(&self, surface: &Surface) -> Span2 {
        let span = surface.span();
        let out = 2.0 * self.form.radius.mm + self.leave.mm + self.tolerance.mm;
        Span2 {
            min: Point2 { x: span.min.x - out, y: span.min.y - out },
            max: Point2 { x: span.max.x + out, y: span.max.y + out },
        }
    }

    /// `share` of the radius of the cutter.
    fn radii(&self, share: f64) -> Length {
        Length::mm(self.form.radius.mm * share)
    }

    /// The cutter over `surface` with what is left on it.
    fn over<'s>(&self, surface: &'s Surface) -> Result<Dropped<'s>, CamRefusal> {
        Dropped::new(surface, self.form, Leave::even(self.leave)).map_err(unread)
    }

    /// THE WATERLINE of `way`. A ridge asked never steps a level past the radius of the cutter or its flutes: an upright
    /// wall leaves none whatever the step.
    fn waterline(&self, way: WaterlineWay, stopped: &dyn Fn() -> bool) -> Result<Toolpath, CamRefusal> {
        let surface = Surface::of(&self.triangles).map_err(unread)?;
        // a floor the foot of the cutter does not fit on is no floor it is stopped at
        let least = core::f64::consts::PI * self.form.radius.mm * self.form.radius.mm;
        let floors: Vec<f64> = surface.floors(least).into_iter().map(|floor| floor + self.leave.mm).collect();
        let most = Length::mm(self.form.radius.mm.min(self.cutter.flute_length().mm));
        let lead = Lead::Arc(LeadSize::new(self.radii(LEAD)).map_err(value)?);
        let down = match way.step {
            SurfaceStep::Fixed(step) => DownBy::Step(StepDown::new(step).map_err(value)?),
            SurfaceStep::Ridge(height) => DownBy::Scallop {
                scallop: Scallop::new(height).map_err(value)?,
                most: StepDown::new(most).map_err(value)?,
            },
        };
        let job = WaterlineJob {
            over: self.over(&surface)?,
            window: self.window(&surface),
            floors: &floors,
            heights: self.heights,
            down,
            slopes: way.slopes.range().map_err(value)?,
            overlap: self.radii(OVERLAP),
            tolerance: self.tolerance,
            entry: Entry::Ramp(EntrySlope::DEFAULT),
            leads: Leads { lead_in: lead, lead_out: lead },
            between: way.between,
            low_within: self.radii(LOW_WITHIN),
            feeds: self.feeds,
            direction: way.direction,
            spindle: self.turn,
        };
        job.toolpath(stopped).map_err(|refusal| match refusal {
            WaterlineRefusal::Stopped => CamRefusal::Stopped,
            WaterlineRefusal::Input(refusal) => value(refusal),
            refusal @ (WaterlineRefusal::PartOverRetract { .. }
            | WaterlineRefusal::Surface(_)
            | WaterlineRefusal::NothingSteep { .. }
            | WaterlineRefusal::PieceNotLaid
            | WaterlineRefusal::Move(_)) => CamRefusal::Surface { fault: SurfaceFault::Waterline { refusal } },
        })
    }

    /// THE ROUGHING of `way` out of the stock of the setup, untouched - what an operation before took is cut through as
    /// air - or, by the rest, out of what the operations before left. The rooms the cutter does not get into are told.
    fn rough(&self, way: RoughWay, stopped: &dyn Fn() -> bool) -> Result<CutLaid, CamRefusal> {
        let part = Surface::of(&self.triangles).map_err(unread)?;
        let found = match way.cuts {
            CutsWhat::Whole => StockFound::AsSetup,
            CutsWhat::Rest => self.found,
        };
        let read = found.read(self.setup, self.form.radius)?;
        let ignored = match found {
            StockFound::AsSetup => Length::mm(0.0),
            // a wall read off the part strays by the tolerance, one read off the stock by a cell
            StockFound::Left(_) | StockFound::Unknown { .. } => Length::mm(read.cell.mm + self.tolerance.mm),
        };
        let job = RoughJob {
            part: &part,
            stock: &read.left,
            ignored,
            tool: self.cutter,
            heights: self.heights,
            step_down: StepDown::new(way.step_down).map_err(value)?,
            fine_step: way.fine_step.map(StepDown::new).transpose().map_err(value)?,
            flats: way.flats,
            stepover: Stepover::new(way.stepover).map_err(value)?,
            clearing: way.clearing,
            leave: Leave { side: self.leave, floor: way.leave_floors.unwrap_or(self.leave) },
            tolerance: self.tolerance,
            entry: way.entry.entry().map_err(value)?,
            feeds: self.feeds,
            direction: way.direction,
            spindle: self.turn,
            order: way.order,
            between: way.between,
        };
        let laid = job.toolpath(stopped).map_err(|refusal| match refusal {
            RoughRefusal::Stopped => CamRefusal::Stopped,
            RoughRefusal::Input(refusal) => value(refusal),
            refusal @ (RoughRefusal::NothingToCut
            | RoughRefusal::NotReached { .. }
            | RoughRefusal::FineStepPastStep { .. }
            | RoughRefusal::TooManyLevels { .. }
            | RoughRefusal::StepoverLeavesRidges { .. }
            | RoughRefusal::PartOverRetract { .. }
            | RoughRefusal::Surface(_)
            | RoughRefusal::Pocket(_)
            | RoughRefusal::Move(_)) => CamRefusal::Surface { fault: SurfaceFault::Rough { refusal } },
        })?;
        let uncut = Uncut::rooms(laid.unreached);
        Ok(CutLaid { path: laid.path, uncut })
    }

    /// THE PENCIL of `way`.
    fn pencil(&self, way: PencilWay, stopped: &dyn Fn() -> bool) -> Result<Toolpath, CamRefusal> {
        let surface = Surface::of(&self.triangles).map_err(unread)?;
        let apart = Stepover::new(way.stepover).map_err(value)?;
        let job = PencilJob {
            over: self.over(&surface)?,
            window: self.window(&surface),
            heights: self.heights,
            joint: way.joint().map_err(value)?,
            shortest: Length::mm(self.form.tip_radius().mm * SHORTEST),
            beside: NonZeroU32::new(u32::from(way.passes)).map(|count| SidePasses { count, apart }),
            tolerance: self.tolerance,
            between: Between::StayDown,
            low_within: self.radii(LOW_WITHIN),
            feeds: self.feeds,
            direction: Direction::Climb,
            spindle: self.turn,
        };
        job.toolpath(stopped).map_err(|refusal| match refusal {
            PencilRefusal::Stopped => CamRefusal::Stopped,
            PencilRefusal::Input(refusal) => value(refusal),
            refusal @ (PencilRefusal::PartOverRetract { .. }
            | PencilRefusal::Surface(_)
            | PencilRefusal::NoJoint { .. }
            | PencilRefusal::Move(_)) => CamRefusal::Surface { fault: SurfaceFault::Pencil { refusal } },
        })
    }

    /// THE ROWS of `way`, over the whole of the parts, the centre of the cutter as far as their edge.
    fn parallel(&self, way: ParallelWay, stopped: &dyn Fn() -> bool) -> Result<Toolpath, CamRefusal> {
        let surface = Surface::of(&self.triangles).map_err(unread)?;
        let job = ParallelJob {
            over: self.over(&surface)?,
            apart: way.step.rows().map_err(value)?,
            angle: way.angle,
            rows: way.rows,
            slopes: way.slopes.range().map_err(value)?,
            low_within: self.radii(LOW_WITHIN),
            tolerance: self.tolerance,
            heights: self.heights,
            feeds: self.feeds,
            spindle: self.turn,
        };
        job.toolpath(stopped).map_err(|refusal| match refusal {
            ParallelRefusal::Stopped => CamRefusal::Stopped,
            ParallelRefusal::Input(refusal) => value(refusal),
            refusal @ (ParallelRefusal::NothingToCut
            | ParallelRefusal::TooManyRows { .. }
            | ParallelRefusal::PartOverRetract { .. }
            | ParallelRefusal::Surface(_)
            | ParallelRefusal::Move(_)) => CamRefusal::Surface { fault: SurfaceFault::Parallel { refusal } },
        })
    }

    /// THE DRAWING of `way` cut into the surface: its depth is told from the part itself, whatever is left on it. How
    /// much of it stands off the part is told.
    fn project(&self, way: &ProjectWay, stopped: &dyn Fn() -> bool) -> Result<CutLaid, CamRefusal> {
        let surface = Surface::of(&self.triangles).map_err(unread)?;
        let job = ProjectJob {
            chains: &self.curves,
            over: Dropped::new(&surface, self.form, Leave::NONE).map_err(unread)?,
            depth: EngravedDepth::new(way.depth).map_err(value)?,
            step_down: StepDown::new(way.step_down).map_err(value)?,
            between: Between::StayDown,
            tolerance: self.tolerance,
            heights: self.heights,
            feeds: self.feeds,
        };
        let path = job.toolpath(stopped).map_err(|refusal| match refusal {
            ProjectRefusal::Stopped => CamRefusal::Stopped,
            ProjectRefusal::Input(refusal) => value(refusal),
            refusal @ (ProjectRefusal::NoChains
            | ProjectRefusal::OffPart
            | ProjectRefusal::PartOverRetract { .. }
            | ProjectRefusal::Surface(_)
            | ProjectRefusal::Move(_)) => CamRefusal::Surface { fault: SurfaceFault::Project { refusal } },
        })?;
        let length = job.left_out().map_err(unread)?;
        let uncut = (length.mm > OFF_TOLD * self.tolerance.mm).then_some(Uncut::OffPart { length });
        Ok(CutLaid { path, uncut })
    }
}
