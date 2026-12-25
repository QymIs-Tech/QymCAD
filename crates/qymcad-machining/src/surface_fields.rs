//! THE NUMBERS OF A CUT OVER A SURFACE in the box of its tool: one table of the fields of every sort - the caption, the
//! range, what it holds first, what the contract types - and each read from a request into its record and put back
//! from it. The one job owned here, so a number of a cut is described once for its box, its reading, its reopening and
//! its contract.

use core::ops::RangeInclusive;

use qymcad_cam::{CamTool, MOST_PENCIL_PASSES, SlopeSpan, SurfaceRecord, SurfaceStep, SurfaceWay};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::{Angle, Length, tol};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{BoxRow, Condition, FieldDefault, FieldKey, FieldSet, SectionRequest, SlotKey, ToolSpec, ToolState};
use qymcad_toolpath::{Between, Direction, FaceRows, FlatLevels, RoughOrder, Scallop};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSaid, DEPTH, STEP, STEPOVER};
use crate::op_between::BETWEEN;
use crate::op_choice::OpChoice;
use crate::section::typed;
use crate::surface_sorts::SurfaceSort;
use crate::tool_parts::{BoxField, MOST_LENGTH, field_range, in_degrees, put_field, with_number};
use crate::wall_fields::STOCK;

/// The field of the tolerance.
const TOLERANCE: &str = "surface-tolerance";
/// The field of the step between the layers of a roughing on a slope.
const FINE_STEP: &str = "fine-step";
/// The field of what a roughing leaves on the level floors.
const LEAVE_FLOORS: &str = "leave-floors";
/// The field of the ridge between two passes.
const RIDGE: &str = "surface-ridge";
/// The field of the way the rows run.
const ANGLE: &str = "rows-angle";
/// The fields of the slopes cut.
const LEAST_SLOPE: &str = "least-slope";
const MOST_SLOPE: &str = "most-slope";
/// The field of the widest corner a pencil cuts.
const CORNER: &str = "corner-angle";
/// The field of the passes a pencil lays beside its corner.
const PASSES: &str = "corner-passes";

/// THE WAY THE ROWS OF PARALLEL ROWS RUN, there and back until chosen.
pub(crate) const ROWS: OpChoice<FaceRows> = OpChoice {
    group: "rows",
    caption: key!("cam-rows"),
    all: &[
        Offered::new(FaceRows::BothWays, Choosable { code: "both-ways", word: key!("cam-rows-both-ways") }),
        Offered::new(FaceRows::OneWay(Direction::Climb), Choosable { code: "one-way", word: key!("cam-rows-one-way") }),
    ],
    usual: FaceRows::BothWays,
};

/// WHETHER A ROUGHING CUTS THE LEVEL FLOORS OF THE PART AT LAYERS OF THEIR OWN, it does until chosen.
pub(crate) const FLATS: OpChoice<FlatLevels> = OpChoice {
    group: "flat-floors",
    caption: key!("cam-rough-flats"),
    all: &[
        Offered::new(FlatLevels::Cut, Choosable { code: "cut", word: key!("cam-rough-flats-cut") }),
        Offered::new(FlatLevels::Passed, Choosable { code: "passed", word: key!("cam-rough-flats-passed") }),
    ],
    usual: FlatLevels::Cut,
};

/// WHICH ROOM A ROUGHING CUTS NEXT, each down to its bottom until chosen.
pub(crate) const ORDER: OpChoice<RoughOrder> = OpChoice {
    group: "rough-order",
    caption: key!("cam-rough-order"),
    all: &[
        Offered::new(RoughOrder::ByRegion, Choosable { code: "by-region", word: key!("cam-rough-order-region") }),
        Offered::new(RoughOrder::ByDepth, Choosable { code: "by-depth", word: key!("cam-rough-order-depth") }),
    ],
    usual: RoughOrder::ByRegion,
};

/// HOW A CUT OVER A SURFACE GOES FROM A LEVEL TO THE NEXT, down over what is cut until chosen: its levels are many.
pub(crate) const LOW_BETWEEN: OpChoice<Between> = OpChoice { usual: Between::StayDown, ..BETWEEN };

/// What says how near the passes of a finishing are laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepBy {
    /// A distance.
    Distance,
    /// The height of the ridge left between them.
    Ridge,
}

const DISTANCE: Offered<StepBy> =
    Offered::new(StepBy::Distance, Choosable { code: "distance", word: key!("cam-step-by-distance") });
const RIDGED: Offered<StepBy> =
    Offered::new(StepBy::Ridge, Choosable { code: "ridge", word: key!("cam-step-by-ridge") });

/// HOW THE PASSES OF A WATERLINE ARE LAID, a distance apart until chosen.
const LEVELS_BY: OpChoice<StepBy> =
    OpChoice { group: "step-by", caption: key!("cam-step-by"), all: &[DISTANCE, RIDGED], usual: StepBy::Distance };
/// HOW PARALLEL ROWS ARE LAID, by the ridge between them until chosen.
const ROWS_BY: OpChoice<StepBy> = OpChoice { usual: StepBy::Ridge, ..LEVELS_BY };

/// The choice of `sort` between a distance and a ridge; `None` for a sort whose steps are distances alone.
pub(crate) fn step_by(sort: SurfaceSort) -> Option<OpChoice<StepBy>> {
    match sort {
        SurfaceSort::Waterline => Some(LEVELS_BY),
        SurfaceSort::Parallel => Some(ROWS_BY),
        SurfaceSort::Rough | SurfaceSort::Project | SurfaceSort::Pencil => None,
    }
}

/// What `step` is said by.
pub(crate) fn step_said(step: SurfaceStep) -> StepBy {
    match step {
        SurfaceStep::Fixed(_) => StepBy::Distance,
        SurfaceStep::Ridge(_) => StepBy::Ridge,
    }
}

/// A number of a cut over a surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurfaceNumber {
    /// How deep the bottom stands under the top of the stock; of a drawing, how deep it goes under the surface.
    Depth,
    /// The step down.
    StepDown,
    /// The step between the layers of a roughing on a slope; nothing for none.
    FineStep,
    /// The step aside.
    Stepover,
    /// The height of the ridge between two passes.
    Ridge,
    /// What is left on the surface.
    Leave,
    /// What a roughing leaves on the level floors.
    LeaveFloors,
    /// The way the rows run.
    Angle,
    /// The least steep place cut.
    LeastSlope,
    /// The steepest place cut.
    MostSlope,
    /// The widest corner cut.
    Corner,
    /// The passes on each side of a corner.
    Passes,
    /// The tolerance.
    Tolerance,
}

/// How a number stands in the box.
struct NumberRow {
    code: &'static str,
    caption: Key,
    quantity: Quantity,
    takes: RangeInclusive<f64>,
    /// What the contract types in it.
    typical: f64,
}

impl SurfaceNumber {
    /// The numbers of `sort`, in the order of the box.
    pub(crate) const fn of(sort: SurfaceSort) -> &'static [SurfaceNumber] {
        use SurfaceNumber::{
            Angle, Corner, Depth, FineStep, LeastSlope, Leave, LeaveFloors, MostSlope, Passes, Ridge, StepDown,
            Stepover, Tolerance,
        };
        match sort {
            SurfaceSort::Rough => &[Depth, StepDown, FineStep, Stepover, Leave, LeaveFloors, Tolerance],
            SurfaceSort::Waterline => &[Depth, StepDown, Ridge, Leave, LeastSlope, MostSlope, Tolerance],
            SurfaceSort::Parallel => &[Depth, Stepover, Ridge, Angle, Leave, LeastSlope, MostSlope, Tolerance],
            SurfaceSort::Project => &[Depth, StepDown, Tolerance],
            SurfaceSort::Pencil => &[Depth, Corner, Passes, Stepover, Leave, Tolerance],
        }
    }

    /// How it stands in the box of `sort`.
    fn row(self, sort: SurfaceSort) -> NumberRow {
        let length =
            |code, caption, takes, typical| NumberRow { code, caption, quantity: Quantity::Length, takes, typical };
        let angle =
            |code, caption, takes, typical| NumberRow { code, caption, quantity: Quantity::Angle, takes, typical };
        let above_nothing = tol::WELD.mm..=MOST_LENGTH;
        match self {
            SurfaceNumber::Depth if sort == SurfaceSort::Project => {
                length(DEPTH, key!("cam-project-depth"), above_nothing, 0.3)
            }
            // the corner a pencil cuts lies at the foot of a hole 5 deep
            SurfaceNumber::Depth if sort == SurfaceSort::Pencil => {
                length(DEPTH, key!("cam-cut-depth"), above_nothing, 7.0)
            }
            SurfaceNumber::Depth => length(DEPTH, key!("cam-cut-depth"), above_nothing, 3.0),
            SurfaceNumber::StepDown => length(STEP, key!("cam-step-down"), above_nothing, 1.0),
            SurfaceNumber::FineStep => length(FINE_STEP, key!("cam-rough-fine-step"), 0.0..=MOST_LENGTH, 0.5),
            SurfaceNumber::Stepover => length(STEPOVER, key!("cam-stepover"), above_nothing, 1.0),
            SurfaceNumber::Ridge => length(RIDGE, key!("cam-ridge"), Scallop::LOWEST.mm..=Scallop::HIGHEST.mm, 0.05),
            SurfaceNumber::Leave => length(STOCK, key!("cam-stock-to-leave"), 0.0..=MOST_LEAVE, 0.3),
            SurfaceNumber::LeaveFloors => length(LEAVE_FLOORS, key!("cam-rough-leave-floors"), 0.0..=MOST_LEAVE, 0.2),
            SurfaceNumber::Tolerance => {
                length(TOLERANCE, key!("cam-surface-tolerance"), LEAST_TOLERANCE..=MOST_TOLERANCE, 0.1)
            }
            SurfaceNumber::Angle => angle(ANGLE, key!("cam-rows-angle"), -360.0..=360.0, 45.0),
            // rows are laid over the level top of a block: a slope above 0 leaves nothing of it; the field is read by the
            // one door of both ways, held with 35 degrees by the check of a waterline reopened
            SurfaceNumber::LeastSlope if sort == SurfaceSort::Parallel => {
                angle(LEAST_SLOPE, key!("cam-slope-least"), 0.0..=90.0, 0.0)
            }
            SurfaceNumber::LeastSlope => angle(LEAST_SLOPE, key!("cam-slope-least"), 0.0..=90.0, 10.0),
            SurfaceNumber::MostSlope => angle(MOST_SLOPE, key!("cam-slope-most"), 0.0..=90.0, 80.0),
            SurfaceNumber::Corner => angle(CORNER, key!("cam-corner-widest"), 90.0..=175.0, 150.0),
            SurfaceNumber::Passes => NumberRow {
                code: PASSES,
                caption: key!("cam-corner-passes"),
                quantity: Quantity::Count,
                takes: 0.0..=f64::from(MOST_PENCIL_PASSES),
                typical: 1.0,
            },
        }
    }

    /// What its field is shown by in `sort` beside a pick.
    fn when(self, sort: SurfaceSort) -> Result<Option<Condition>, KitFault> {
        let by = match self {
            SurfaceNumber::Ridge => StepBy::Ridge,
            SurfaceNumber::StepDown | SurfaceNumber::Stepover => StepBy::Distance,
            SurfaceNumber::Depth
            | SurfaceNumber::FineStep
            | SurfaceNumber::Leave
            | SurfaceNumber::LeaveFloors
            | SurfaceNumber::Angle
            | SurfaceNumber::LeastSlope
            | SurfaceNumber::MostSlope
            | SurfaceNumber::Corner
            | SurfaceNumber::Passes
            | SurfaceNumber::Tolerance => return Ok(None),
        };
        step_by(sort).map(|choice| choice.is(by)).transpose()
    }

    /// Its field in `sort`.
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    fn field(self, sort: SurfaceSort) -> Result<BoxField, KitFault> {
        let NumberRow { code, caption, quantity, takes, typical: _ } = self.row(sort);
        let zero = if takes.contains(&0.0) { ZeroRule::Takes } else { ZeroRule::Refused };
        let number = if quantity == Quantity::Count { NumberKind::Whole } else { NumberKind::Real };
        let value = ValueSpec { quantity, range: field_range(takes), number, zero };
        // what is offered follows the cutter and the part, read off the record made ([`offered`])
        Ok(BoxField { code, caption, value, default: FieldDefault::Offered, when: self.when(sort)? })
    }

    /// What `record` holds of it, in the unit of its field; `None` for one its way has not.
    fn held(self, record: &SurfaceRecord) -> Option<f64> {
        match (self, &record.way) {
            (SurfaceNumber::Leave, _) => Some(record.leave.mm),
            (SurfaceNumber::Tolerance, _) => Some(record.tolerance.mm),
            (SurfaceNumber::Depth, SurfaceWay::Project(way)) => Some(way.depth.mm),
            (SurfaceNumber::StepDown, way) => way.step_down().map(|step| step.mm),
            (SurfaceNumber::Stepover, way) => way.stepover().map(|step| step.mm),
            (SurfaceNumber::Ridge, way) => way.step().and_then(SurfaceStep::ridge).map(|height| height.mm),
            (SurfaceNumber::LeastSlope, way) => way.slopes().map(|slopes| in_degrees(slopes.least)),
            (SurfaceNumber::MostSlope, way) => way.slopes().map(|slopes| in_degrees(slopes.most)),
            (SurfaceNumber::Angle, SurfaceWay::Parallel(way)) => Some(in_degrees(way.angle)),
            (SurfaceNumber::Corner, SurfaceWay::Pencil(way)) => Some(in_degrees(way.corner)),
            (SurfaceNumber::Passes, SurfaceWay::Pencil(way)) => Some(f64::from(way.passes)),
            (SurfaceNumber::FineStep, SurfaceWay::Rough(way)) => way.fine_step.map(|step| step.mm),
            (SurfaceNumber::LeaveFloors, SurfaceWay::Rough(way)) => way.leave_floors.map(|leave| leave.mm),
            // a depth of another way is counted from the top of the stock, which the record does not know
            // ([`crate::surfaces::depth_of`]); the others are no numbers of the way
            (
                SurfaceNumber::Depth
                | SurfaceNumber::Angle
                | SurfaceNumber::Corner
                | SurfaceNumber::Passes
                | SurfaceNumber::FineStep
                | SurfaceNumber::LeaveFloors,
                _,
            ) => None,
        }
    }

    /// What a field shows of `record` where the record holds no number of its own; `None` where that is said elsewhere.
    fn unsaid(self, record: &SurfaceRecord) -> Option<f64> {
        match self {
            SurfaceNumber::FineStep => Some(0.0),
            SurfaceNumber::LeaveFloors => Some(record.leave.mm),
            SurfaceNumber::Depth
            | SurfaceNumber::StepDown
            | SurfaceNumber::Stepover
            | SurfaceNumber::Ridge
            | SurfaceNumber::Leave
            | SurfaceNumber::Angle
            | SurfaceNumber::LeastSlope
            | SurfaceNumber::MostSlope
            | SurfaceNumber::Corner
            | SurfaceNumber::Passes
            | SurfaceNumber::Tolerance => None,
        }
    }

    /// `number` typed in its field put into `record`; the bottom of a cut is put by [`crate::surfaces`].
    fn put(self, record: &mut SurfaceRecord, number: f64) {
        let slopes = |way: &mut SurfaceWay, put: &dyn Fn(&mut SlopeSpan)| match way {
            SurfaceWay::Waterline(way) => put(&mut way.slopes),
            SurfaceWay::Parallel(way) => put(&mut way.slopes),
            SurfaceWay::Rough(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {}
        };
        // a number of the choice not made is not read: its field is hidden and may hold what was typed before
        let step = |step: &mut SurfaceStep| match step {
            SurfaceStep::Ridge(height) if self == SurfaceNumber::Ridge => *height = Length::mm(number),
            SurfaceStep::Fixed(apart) if self != SurfaceNumber::Ridge => *apart = Length::mm(number),
            SurfaceStep::Ridge(_) | SurfaceStep::Fixed(_) => {}
        };
        match (self, &mut record.way) {
            (SurfaceNumber::Leave, _) => record.leave = Length::mm(number),
            (SurfaceNumber::Tolerance, _) => record.tolerance = Length::mm(number),
            (SurfaceNumber::Depth, SurfaceWay::Project(way)) => way.depth = Length::mm(number),
            (SurfaceNumber::StepDown, SurfaceWay::Rough(way)) => way.step_down = Length::mm(number),
            (SurfaceNumber::StepDown | SurfaceNumber::Ridge, SurfaceWay::Waterline(way)) => step(&mut way.step),
            (SurfaceNumber::StepDown, SurfaceWay::Project(way)) => way.step_down = Length::mm(number),
            (SurfaceNumber::FineStep, SurfaceWay::Rough(way)) => {
                way.fine_step = (number > 0.0).then(|| Length::mm(number));
            }
            (SurfaceNumber::LeaveFloors, SurfaceWay::Rough(way)) => way.leave_floors = Some(Length::mm(number)),
            (SurfaceNumber::Stepover, SurfaceWay::Rough(way)) => way.stepover = Length::mm(number),
            (SurfaceNumber::Stepover | SurfaceNumber::Ridge, SurfaceWay::Parallel(way)) => step(&mut way.step),
            (SurfaceNumber::Stepover, SurfaceWay::Pencil(way)) => way.stepover = Length::mm(number),
            (SurfaceNumber::Angle, SurfaceWay::Parallel(way)) => way.angle = Angle::degrees(number),
            (SurfaceNumber::LeastSlope, way) => slopes(way, &|span| span.least = Angle::degrees(number)),
            (SurfaceNumber::MostSlope, way) => slopes(way, &|span| span.most = Angle::degrees(number)),
            (SurfaceNumber::Corner, SurfaceWay::Pencil(way)) => way.corner = Angle::degrees(number),
            (SurfaceNumber::Passes, SurfaceWay::Pencil(way)) => {
                way.passes = (0..=MOST_PENCIL_PASSES).find(|count| f64::from(*count) >= number).unwrap_or(way.passes);
            }
            (
                SurfaceNumber::Depth
                | SurfaceNumber::StepDown
                | SurfaceNumber::FineStep
                | SurfaceNumber::LeaveFloors
                | SurfaceNumber::Stepover
                | SurfaceNumber::Ridge
                | SurfaceNumber::Angle
                | SurfaceNumber::Corner
                | SurfaceNumber::Passes,
                _,
            ) => {}
        }
    }
}

/// The most left on a surface, mm: more is a slip of typing.
const MOST_LEAVE: f64 = 50.0;
/// The finest tolerance taken, mm: under it a part is meshed into millions of facets for less than a machine holds.
const LEAST_TOLERANCE: f64 = 0.002;
/// The coarsest, mm: past it the facets are seen on the part.
const MOST_TOLERANCE: f64 = 1.0;

/// THE FIELDS OF `sort` PUT INTO THE BOX OF `spec`, each shown once something is picked in `picked`.
///
/// # Errors
///
/// A code of a field is no code.
pub(crate) fn put_on(spec: &mut ToolSpec, picked: &SlotKey, sort: SurfaceSort) -> Result<(), KitFault> {
    SurfaceNumber::of(sort).iter().try_for_each(|number| put_field(spec, picked, number.field(sort)?))
}

/// `record`, cut with `tool`, WITH THE STEP CHOSEN AND THE NUMBERS `request` TYPES in the place of its own.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn asked(
    request: &SectionRequest,
    mut record: SurfaceRecord,
    tool: &CamTool,
) -> Result<SurfaceRecord, Refusal> {
    let sort = SurfaceSort::of(&record.way);
    if let Some(choice) = step_by(sort) {
        let step = match choice.asked(request) {
            StepBy::Distance => SurfaceStep::fixed(tool),
            StepBy::Ridge => SurfaceStep::RIDGE,
        };
        match &mut record.way {
            SurfaceWay::Waterline(way) => way.step = step,
            SurfaceWay::Parallel(way) => way.step = step,
            SurfaceWay::Rough(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {}
        }
    }
    for number in SurfaceNumber::of(sort) {
        if let Some(value) = typed(request, number.row(sort).code, &CutSaid::NotNumber)? {
            number.put(&mut record, value);
        }
    }
    Ok(record)
}

/// The rows of the choices of the passes of a finishing in the box of the tool of `spec`: the way the rows run and what
/// says how near they are laid; none for a tool that has none of them.
pub(crate) fn rows(spec: &ToolSpec) -> impl Iterator<Item = BoxRow> {
    [ROWS.row(spec), LEVELS_BY.row(spec)].into_iter().flatten()
}

/// The rows of the choices of a roughing in the box of the tool of `spec`: its level floors and its order; none for a
/// tool that has none of them.
pub(crate) fn order_rows(spec: &ToolSpec) -> impl Iterator<Item = BoxRow> {
    [FLATS.row(spec), ORDER.row(spec)].into_iter().flatten()
}

/// The numbers `record` holds, as the fields not typed show them: of a roughing with no fine step nothing, on its
/// floors what is left everywhere.
pub(crate) fn offered(record: &SurfaceRecord) -> impl Iterator<Item = FieldSet> {
    let sort = SurfaceSort::of(&record.way);
    SurfaceNumber::of(sort).iter().filter_map(move |number| {
        let field = FieldKey::new(number.row(sort).code).ok()?;
        Some(FieldSet { field, input: ValueInput::Literal(number.held(record).or_else(|| number.unsaid(record))?) })
    })
}

/// `state` with the numbers of `record` in their fields: what its reopening opens on.
pub(crate) fn reopened(state: ToolState, record: &SurfaceRecord) -> ToolState {
    let sort = SurfaceSort::of(&record.way);
    SurfaceNumber::of(sort).iter().fold(state, |state, number| match number.held(record) {
        Some(held) => with_number(state, number.row(sort).code, held),
        None => state,
    })
}

/// What the contract of the tool of `sort` types into the field `key`, if it is one of these.
pub(crate) fn typical(sort: SurfaceSort, key: &FieldKey) -> Option<f64> {
    let row = SurfaceNumber::of(sort).iter().map(|number| number.row(sort)).find(|row| row.code == key.as_str())?;
    Some(row.typical)
}
