//! A CUT OVER THE SURFACE OF PARTS as the document keeps it: roughing by layers, the waterline, parallel rows, a
//! drawing projected and the pencil along inner corners - one record for all five, as they share the parts, the
//! heights, the tolerance, what is left and the rates, and differ by their way alone ([`SurfaceWay`]). The one job
//! owned here: the shape of the record and the check of its own values, so a file read and an operation applied hold
//! the same law.
//!
//! A record names its parts whole, no face of them, so it is stale on none: a part brought in again gives the path
//! its new copy ([`crate::TakenFrom::imports`]).

use qymcad_math::{Angle, Length};
use qymcad_toolpath::{
    Between, ClearBy, CutterShape, CutterUse, Direction, EndMill, FaceRows, FlatLevels, InputRefusal, JointAngle,
    RoughOrder, RowsApart, Scallop, SlopeEnds, SlopeRange, Stepover,
};
use serde::{Deserialize, Serialize};

use crate::values::CutAsk;
use crate::{
    CamRefusal, CamTool, CurvesTaken, CutsWhat, HeightAt, HeightFrom, JobValues, OpEntry, OpHeights, OpRates,
    PartCopyId, TakenFrom,
};

/// THE CUT OVER A SURFACE as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurfaceRecord {
    /// The parts whose surface it is cut over, in the order picked; one at least.
    pub parts: Vec<PartCopyId>,
    /// The four heights; the chain is the highest corner of the parts, so the bottom stays where it is in the part
    /// whatever the stock becomes.
    pub heights: OpHeights,
    /// How far the path may stray from the surface: its chords, and the facets the part is read as.
    pub tolerance: Length,
    /// What is left on the surface; nothing below zero is taken.
    pub leave: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How the surface is gone over.
    pub way: SurfaceWay,
}

/// How a surface is gone over: one variant a strategy, each with the values it alone reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SurfaceWay {
    /// The stock taken off down to the parts, layer by layer.
    Rough(RoughWay),
    /// The walls gone round at one level after another.
    Waterline(WaterlineWay),
    /// Rows side by side, each following the surface under it.
    Parallel(ParallelWay),
    /// The curves of a drawing laid on the surface from above and cut into it.
    Project(ProjectWay),
    /// Along the inner corners a larger cutter left.
    Pencil(PencilWay),
}

/// The values of a roughing by layers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoughWay {
    /// How deep each layer cuts below the one before.
    pub step_down: Length,
    /// How far each ring stands from the one before; the load of the cutter where it is cleared so
    /// ([`ClearBy::Adaptive`]).
    pub stepover: Length,
    /// How a layer is cleared.
    pub clearing: ClearBy,
    /// Climb or conventional.
    pub direction: Direction,
    /// How the cutter goes down into the material.
    pub entry: OpEntry,
    /// How far apart the steps left on a slope between two layers stand; `None` for those of the layers alone.
    pub fine_step: Option<Length>,
    /// Whether the level floors of the parts have layers of their own.
    pub flats: FlatLevels,
    /// What is left on the floors; `None` for as much as on the walls.
    pub leave_floors: Option<Length>,
    /// Which room is cut next.
    pub order: RoughOrder,
    /// How the cutter goes from one room to the next.
    pub between: Between,
    /// All of the stock, or what the operations before left of it alone.
    #[serde(default, skip_serializing_if = "CutsWhat::is_whole")]
    pub cuts: CutsWhat,
}

/// The values of a waterline.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaterlineWay {
    /// How deep each level lies below the one before.
    pub step: SurfaceStep,
    /// Climb or conventional.
    pub direction: Direction,
    /// How steep the places cut are.
    pub slopes: SlopeSpan,
    /// How the cutter goes from one level to the next.
    pub between: Between,
}

/// The values of parallel rows.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParallelWay {
    /// How far each row stands from the one before, seen from above.
    pub step: SurfaceStep,
    /// The way the rows run, from the X of the setup, counter-clockwise.
    pub angle: Angle,
    /// There and back, or one way.
    pub rows: FaceRows,
    /// How steep the places cut are.
    pub slopes: SlopeSpan,
}

/// The values of a drawing projected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectWay {
    /// The curves laid on the surface.
    pub curves: CurvesTaken,
    /// How deep under the surface the point goes.
    pub depth: Length,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
}

/// The values of a pencil.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PencilWay {
    /// The widest corner cut, between its two sides: one opener than that is no corner.
    pub corner: Angle,
    /// How many passes are laid on each side of the one along the corner.
    pub passes: u16,
    /// How far each of those stands from the one before.
    pub stepover: Length,
}

impl PencilWay {
    /// Its widest corner as the pencil takes it.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::CornerOutOfRange`].
    pub(crate) fn joint(&self) -> Result<JointAngle, InputRefusal> {
        JointAngle::of_corner(self.corner)
    }
}

/// How near one another the passes of a finishing are laid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SurfaceStep {
    /// This far apart everywhere: the rows seen from above, the levels in height.
    Fixed(Length),
    /// As near as leaves a ridge this high between two of them, square to the surface.
    Ridge(Length),
}

impl SurfaceStep {
    /// The ridge offered: a hundredth of a millimetre, felt by no finger - rows 0.49 mm apart for a ball of 6 mm.
    pub const RIDGE: SurfaceStep = SurfaceStep::Ridge(Length::mm(0.01));

    /// The distance offered with `tool`.
    #[must_use]
    pub fn fixed(tool: &CamTool) -> SurfaceStep {
        SurfaceStep::Fixed(share(tool, FINE_STEP_SHARE))
    }

    /// The distance, where one is asked.
    #[must_use]
    pub fn distance(self) -> Option<Length> {
        match self {
            SurfaceStep::Fixed(step) => Some(step),
            SurfaceStep::Ridge(_) => None,
        }
    }

    /// The ridge, where one is asked.
    #[must_use]
    pub fn ridge(self) -> Option<Length> {
        match self {
            SurfaceStep::Fixed(_) => None,
            SurfaceStep::Ridge(height) => Some(height),
        }
    }

    /// How far apart it lays rows.
    ///
    /// # Errors
    ///
    /// The refusal of [`Stepover::new`] or of [`Scallop::new`].
    pub(crate) fn rows(self) -> Result<RowsApart, InputRefusal> {
        match self {
            SurfaceStep::Fixed(step) => Stepover::new(step).map(RowsApart::Step),
            SurfaceStep::Ridge(height) => Scallop::new(height).map(RowsApart::Scallop),
        }
    }

    /// Why it is no step, or `None`.
    fn refused(self) -> Option<InputRefusal> {
        self.rows().err()
    }
}

/// The slopes of a surface cut, from level (0) to upright (90 deg).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlopeSpan {
    /// The least steep.
    pub least: Angle,
    /// The steepest.
    pub most: Angle,
}

impl SlopeSpan {
    /// Every slope, level and upright.
    pub const ALL: SlopeSpan = SlopeSpan { least: Angle::ZERO, most: Angle::radians(core::f64::consts::FRAC_PI_2) };

    /// The slopes as the strategies take them.
    ///
    /// # Errors
    ///
    /// The refusal of [`SlopeRange::new`].
    pub fn range(self) -> Result<SlopeRange, InputRefusal> {
        SlopeRange::new(SlopeEnds { from: self.least, to: self.most })
    }
}

/// The most passes a pencil lays on a side of a corner: past it the place is cut by rows.
pub const MOST_PENCIL_PASSES: u16 = 50;

/// The tolerance of a fresh roughing: a tenth of what it leaves.
const ROUGH_TOLERANCE: Length = Length::mm(0.05);
/// The tolerance of a fresh finishing: a hundredth of a millimetre, under the runout of a router's spindle.
const FINE_TOLERANCE: Length = Length::mm(0.01);
/// What a fresh roughing leaves for the finishing after it.
const ROUGH_LEAVE: Length = Length::mm(0.5);
/// The share of the diameter a fresh roughing steps over.
const ROUGH_STEPOVER_SHARE: f64 = 0.4;
/// The share of the diameter a fresh finishing steps by: a ball of 6 mm stepping 0.6 leaves ridges 0.015 mm high.
const FINE_STEP_SHARE: f64 = 0.1;
/// The depth of a fresh drawing projected, mm.
const PROJECT_DEPTH: Length = Length::mm(0.5);

impl SurfaceWay {
    /// A fresh roughing by layers cut with `tool`.
    #[must_use]
    pub fn rough(tool: &CamTool) -> SurfaceWay {
        SurfaceWay::Rough(RoughWay {
            step_down: tool.step_down(),
            stepover: share(tool, ROUGH_STEPOVER_SHARE),
            clearing: ClearBy::Rings,
            direction: Direction::Climb,
            entry: OpEntry::default(),
            fine_step: None,
            flats: FlatLevels::Cut,
            leave_floors: None,
            order: RoughOrder::ByRegion,
            between: Between::StayDown,
            cuts: CutsWhat::Whole,
        })
    }

    /// A fresh waterline cut with `tool`.
    #[must_use]
    pub fn waterline(tool: &CamTool) -> SurfaceWay {
        SurfaceWay::Waterline(WaterlineWay {
            step: SurfaceStep::fixed(tool),
            direction: Direction::Climb,
            slopes: SlopeSpan::ALL,
            between: Between::StayDown,
        })
    }

    /// Fresh parallel rows: as near as the ridge offered asks.
    #[must_use]
    pub fn parallel() -> SurfaceWay {
        SurfaceWay::Parallel(ParallelWay {
            step: SurfaceStep::RIDGE,
            angle: Angle::ZERO,
            rows: FaceRows::BothWays,
            slopes: SlopeSpan::ALL,
        })
    }

    /// A fresh drawing of `curves` projected, in one pass.
    #[must_use]
    pub fn project(curves: CurvesTaken) -> SurfaceWay {
        SurfaceWay::Project(ProjectWay { curves, depth: PROJECT_DEPTH, step_down: PROJECT_DEPTH })
    }

    /// A fresh pencil cut with `tool`: one pass along every corner sharper than 160 deg.
    #[must_use]
    pub fn pencil(tool: &CamTool) -> SurfaceWay {
        SurfaceWay::Pencil(PencilWay {
            corner: Angle::degrees(160.0),
            passes: 0,
            stepover: share(tool, FINE_STEP_SHARE),
        })
    }

    /// The curves it was taken on: those of a drawing projected alone.
    #[must_use]
    pub fn curves(&self) -> Option<&CurvesTaken> {
        match self {
            SurfaceWay::Project(way) => Some(&way.curves),
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// Those curves, to be taken again.
    pub fn curves_mut(&mut self) -> Option<&mut CurvesTaken> {
        match self {
            SurfaceWay::Project(way) => Some(&mut way.curves),
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// How near its passes are laid, where either a distance or a ridge says it; `None` for another way.
    #[must_use]
    pub fn step(&self) -> Option<SurfaceStep> {
        match self {
            SurfaceWay::Waterline(way) => Some(way.step),
            SurfaceWay::Parallel(way) => Some(way.step),
            SurfaceWay::Rough(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// How deep its passes step; `None` for a way of one pass and for levels laid by the ridge between them.
    #[must_use]
    pub fn step_down(&self) -> Option<Length> {
        match self {
            SurfaceWay::Rough(way) => Some(way.step_down),
            SurfaceWay::Waterline(way) => way.step.distance(),
            SurfaceWay::Project(way) => Some(way.step_down),
            SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// How deep in the material the flutes stand at most, where a number of it says that: a level under the one above,
    /// a drawing under the surface, as nothing beside its groove is taken; `None` for levels laid by a ridge, which are
    /// never laid deeper than the flutes, and for passes over what a roughing left.
    fn deepest(&self) -> Option<Length> {
        match self {
            SurfaceWay::Rough(way) => Some(way.step_down),
            SurfaceWay::Waterline(way) => way.step.distance(),
            SurfaceWay::Project(way) => Some(way.depth),
            SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// How far its passes step aside; `None` for a way whose passes do not lie side by side and for rows laid by the
    /// ridge between them.
    #[must_use]
    pub fn stepover(&self) -> Option<Length> {
        match self {
            SurfaceWay::Rough(way) => Some(way.stepover),
            SurfaceWay::Parallel(way) => way.step.distance(),
            SurfaceWay::Pencil(way) => Some(way.stepover),
            SurfaceWay::Waterline(_) | SurfaceWay::Project(_) => None,
        }
    }

    /// The slopes it is held to; `None` for a way that cuts every one.
    #[must_use]
    pub fn slopes(&self) -> Option<SlopeSpan> {
        match self {
            SurfaceWay::Waterline(way) => Some(way.slopes),
            SurfaceWay::Parallel(way) => Some(way.slopes),
            SurfaceWay::Rough(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => None,
        }
    }

    /// The job it asks of its cutter: walls and floors cut by the side of an end mill, a line followed by the tip of
    /// any cutter that cuts by one.
    #[must_use]
    pub fn cutter_use(&self) -> CutterUse {
        match self {
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) => CutterUse::Wall,
            SurfaceWay::Parallel(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => CutterUse::Engrave,
        }
    }
}

/// `share` of the diameter `tool` cuts by: of a tapered ball that of the ball, not of its shank.
fn share(tool: &CamTool, share: f64) -> Length {
    CamTool::share_of(tool.record.shape.rated_diameter(), share)
}

impl SurfaceRecord {
    /// A fresh cut over the surface of `parts` gone over by `way`: from the top of the stock down to the highest
    /// corner of the parts until its tool puts the bottom at their foot, a roughing coarser and leaving half a
    /// millimetre, the others fine and leaving nothing; a drawing at the rates of an engraver.
    #[must_use]
    pub fn of(parts: Vec<PartCopyId>, way: SurfaceWay) -> SurfaceRecord {
        let rough = matches!(way, SurfaceWay::Rough(_));
        let tolerance = if rough { ROUGH_TOLERANCE } else { FINE_TOLERANCE };
        let leave = if rough { ROUGH_LEAVE } else { Length::mm(0.0) };
        let rates = match way {
            SurfaceWay::Project(_) => OpRates::ENGRAVER,
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_) => {
                OpRates::DEFAULT
            }
        };
        SurfaceRecord { parts, heights: OpHeights::DEFAULT, tolerance, leave, rates, way }
    }

    /// THE HEIGHT `under` the highest corner of its parts: where its bottom is kept.
    #[must_use]
    pub fn bottom_under(under: Length) -> HeightAt {
        HeightAt { from: HeightFrom::Chain, offset: Length::mm(-under.mm) }
    }

    /// What it was taken from: its parts, stale on none, and the curves projected.
    #[must_use]
    pub fn taken(&self) -> Vec<TakenFrom> {
        let parts = self.parts.iter().map(|part| TakenFrom { part: *part, imports: None });
        parts.chain(self.way.curves().map(CurvesTaken::taken)).collect()
    }

    /// Why its geometry is none: no part, a part named twice, curves of a drawing that are none.
    #[must_use]
    pub fn shape_refused(&self) -> Option<CamRefusal> {
        let mut seen = self.parts.clone();
        seen.sort_unstable();
        seen.dedup();
        if self.parts.is_empty() || seen.len() != self.parts.len() {
            return Some(CamRefusal::Surface { fault: crate::SurfaceFault::NoPart });
        }
        self.way.curves().and_then(|curves| curves.contours().err())
    }

    /// How far aside a pass of it cuts with `cutter`: its step, the one its ridge asks of rows on a level floor, or the
    /// whole cutter - round a wall too, where a ridge says how deep the levels lie and nothing of what stands aside.
    #[must_use]
    pub fn step_over(&self, cutter: &CutterShape) -> Length {
        let rows = match &self.way {
            SurfaceWay::Parallel(way) => way.step.rows().ok().map(|rows| rows.on_level(cutter.swept())),
            SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => None,
        };
        rows.or_else(|| self.way.stepover()).unwrap_or_else(|| cutter.rated_diameter())
    }

    /// The values every cut over the surface takes with `tool` ([`JobValues`]), its flutes as long as a pass goes deep.
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses; [`InputRefusal::DeeperThanFlutes`].
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        let step_down = self.way.step_down().unwrap_or_else(|| tool.step_down());
        let values = JobValues::of(CutAsk { tool, cutter: self.cutter(tool)?, step_down, rates: self.rates })?;
        self.way.deepest().map_or(Ok(()), |deep| values.tool.reaches(deep))?;
        Ok(values)
    }

    /// The cutter as a mill: any end mill, and a cone where its tip follows a line.
    fn cutter(&self, tool: &CamTool) -> Result<EndMill, InputRefusal> {
        match self.way.cutter_use() {
            CutterUse::Engrave => tool.record.shape.on_a_line(),
            CutterUse::Wall
            | CutterUse::Floor
            | CutterUse::Top
            | CutterUse::Hole
            | CutterUse::Flank
            | CutterUse::Thread => tool.mill(),
        }
    }

    /// Why its values are not taken, cutting with `tool`, or `None`.
    #[must_use]
    pub fn values_refused(&self, tool: &CamTool) -> Option<InputRefusal> {
        let positive = |length: Length| Stepover::new(length).err();
        self.job_values(tool)
            .err()
            .or_else(|| positive(self.tolerance))
            .or_else(|| (!self.leave.mm.is_finite()).then_some(InputRefusal::NotFinite))
            .or_else(|| (self.leave.mm < 0.0).then_some(InputRefusal::LeaveBelowZero { leave: self.leave }))
            .or_else(|| self.way.stepover().and_then(positive))
            .or_else(|| self.way.step().and_then(SurfaceStep::refused))
            .or_else(|| self.way.slopes().and_then(|slopes| slopes.range().err()))
            .or_else(|| match &self.way {
                SurfaceWay::Rough(way) => {
                    let floors = way.leave_floors.filter(|leave| !(leave.mm.is_finite() && leave.mm >= 0.0));
                    let floors = floors.map(|leave| InputRefusal::LeaveBelowZero { leave });
                    way.entry.entry().err().or(floors).or_else(|| way.fine_step.and_then(positive))
                }
                SurfaceWay::Project(way) => positive(way.depth),
                SurfaceWay::Pencil(way) => {
                    let most = MOST_PENCIL_PASSES;
                    let passes = (way.passes > most).then_some(InputRefusal::PassesPastMost { most: most.into() });
                    passes.or_else(|| way.joint().err())
                }
                SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) => None,
            })
    }
}
