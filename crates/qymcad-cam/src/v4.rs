//! The CAM section as versions 3 and 4 wrote it, and its step to version 5. The one job owned here: a section saved
//! when every operation held its own cutter read as a section of now: every cutter put in the table of tools by the one
//! door a tool enters it by ([`CamSection::tool_for`]) - cutters of one number and one size folded into one tool, their
//! numbers kept - and every operation naming its tool.

use std::collections::BTreeMap;

use qymcad_doc::Name;
use qymcad_math::Length;
use qymcad_toolpath::{Coolant, Direction, FlatEndMillSize, InnerCorners, TwistDrillSize};
use serde::Deserialize;

use crate::id::IdCounter;
use crate::section::SectionRaw;
use crate::stored::{ChainStored, IslandStored};
use crate::{
    CamOperation, CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CurvesTaken, CycleBack, DrillCycleKind,
    DrillHeights, DrillRates, DrillRecord, EngraveRecord, HolesTaken, ImportedPart, OpEntry, OpHeights, OpLead,
    OpRates, OperationId, OperationKind, OperationRecord, PartCopyId, PartRecord, PocketRecord, Setup, SetupId,
    SetupRecord, ToolOrigin,
};

/// A flat end mill as an operation of version 4 held it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CutterV4 {
    number: u32,
    size: FlatEndMillSize,
}

/// A drill as a drilling of version 4 held it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DrillBitV4 {
    number: u32,
    size: TwistDrillSize,
}

/// A contour as version 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContourV4 {
    chain: ChainStored,
    side: ContourSide,
    cutter: CutterV4,
    heights: OpHeights,
    step_down: Length,
    rates: OpRates,
    leads: OpLead,
    direction: Direction,
}

/// A pocket as version 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PocketV4 {
    outline: ChainStored,
    islands: Vec<IslandStored>,
    cutter: CutterV4,
    heights: OpHeights,
    step_down: Length,
    stepover: Length,
    stock_to_leave: Length,
    rates: OpRates,
    direction: Direction,
}

/// A drilling as version 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DrillV4 {
    holes: HolesTaken,
    drill: DrillBitV4,
    cycle: DrillCycleKind,
    heights: DrillHeights,
    rates: DrillRates,
    back: CycleBack,
}

/// An engraving as version 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EngraveV4 {
    curves: CurvesTaken,
    cutter: CutterV4,
    heights: OpHeights,
    step_down: Length,
    rates: OpRates,
}

/// What an operation of version 4 did, with its cutter.
#[derive(Deserialize)]
pub(crate) enum KindV4 {
    /// A contour.
    Contour(ContourV4),
    /// A pocket.
    Pocket(PocketV4),
    /// A drilling.
    Drill(DrillV4),
    /// An engraving.
    Engrave(EngraveV4),
}

/// An operation as version 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OperationV4 {
    setup: SetupId,
    name: Option<Name>,
    kind: KindV4,
}

/// An operation of version 4 with its id.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HeldV4 {
    id: OperationId,
    op: OperationV4,
}

/// The section as versions 3 and 4 kept it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SectionV4 {
    parts: BTreeMap<PartCopyId, ImportedPart>,
    next: IdCounter<PartRecord>,
    setups: BTreeMap<SetupId, Setup>,
    next_setup: IdCounter<SetupRecord>,
    operations: Vec<HeldV4>,
    next_operation: IdCounter<OperationRecord>,
}

/// An operation of version 4 as it is now: what it does, and the tool it cut with.
struct Raised {
    /// What it does.
    kind: OperationKind,
    /// The tool.
    tool: CamTool,
}

impl KindV4 {
    /// What the operation does now, and the tool it cut with, carried over from a file of `version`.
    fn raised(self, version: u32) -> Raised {
        let from = ToolOrigin::Older { version };
        match self {
            KindV4::Contour(old) => {
                let ContourV4 { chain, side, cutter, heights, step_down, rates, leads, direction } = old;
                let tool = CamTool::end_mill(cutter.number, cutter.size, from);
                let record = ContourRecord {
                    curves: vec![chain.curves(Vec::new())],
                    side,
                    heights,
                    step_down,
                    rates,
                    lead_in: OpLead::Direct,
                    lead_out: leads,
                    entry: OpEntry::default(),
                    start: None,
                    corners: InnerCorners::Rounded,
                    direction,
                    tabs: None,
                    stock_to_leave: Length::mm(0.0),
                    finish: None,
                    overcut: Length::mm(0.0),
                    compensation: qymcad_toolpath::Compensation::InComputer,
                    between: qymcad_toolpath::Between::Lift,
                };
                Raised { kind: OperationKind::Contour(record), tool }
            }
            KindV4::Pocket(old) => {
                let PocketV4 {
                    outline,
                    islands,
                    cutter,
                    heights,
                    step_down,
                    stepover,
                    stock_to_leave,
                    rates,
                    direction,
                } = old;
                let tool = CamTool::end_mill(cutter.number, cutter.size, from);
                let record = PocketRecord {
                    curves: vec![outline.curves(islands)],
                    heights,
                    step_down,
                    stepover,
                    clearing: qymcad_toolpath::ClearBy::Rings,
                    stock_to_leave,
                    finish: None,
                    rates,
                    direction,
                    windows: crate::WindowsIn::PassedOver,
                    cuts: crate::CutsWhat::Whole,
                    entry: OpEntry::default(),
                    corners: InnerCorners::Rounded,
                    between: qymcad_toolpath::Between::Lift,
                    leads: crate::OpLeads::default(),
                };
                Raised { kind: OperationKind::Pocket(record), tool }
            }
            KindV4::Drill(old) => {
                let DrillV4 { holes, drill, cycle, heights, rates, back } = old;
                let tool = CamTool::drill(drill.number, drill.size, from);
                Raised { kind: OperationKind::Drill(DrillRecord { holes, cycle, heights, rates, back }), tool }
            }
            KindV4::Engrave(old) => {
                let EngraveV4 { curves, cutter, heights, step_down, rates } = old;
                let tool = CamTool::end_mill(cutter.number, cutter.size, from);
                Raised {
                    kind: OperationKind::Engrave(EngraveRecord {
                        curves,
                        heights,
                        step_down,
                        rates,
                        between: qymcad_toolpath::Between::Lift,
                    }),
                    tool,
                }
            }
        }
    }
}

impl SectionV4 {
    /// THE STEP TO VERSION 5 of a file of `version` (3 or 4): the parts and the setups as they were; every cutter put
    /// in the table of tools - one tool for a number and a size, its number kept, its material and the flutes of a
    /// drill those of its kind - and every operation in its place naming its tool.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoMoreIds`] when the cutters are more than the ids of tools.
    pub(crate) fn raised(self, version: u32) -> Result<CamSection, CamRefusal> {
        let SectionV4 { parts, next, setups, next_setup, operations, next_operation } = self;
        let mut section = CamSection::of_raw(SectionRaw { parts, next, setups, next_setup, next_operation });
        for held in operations {
            let OperationV4 { setup, name, kind } = held.op;
            let Raised { kind, tool } = kind.raised(version);
            let tool = section.tool_for(&tool).ok_or(CamRefusal::NoMoreIds)?;
            let op = CamOperation {
                setup,
                name,
                tool,
                kind,
                coolant: Coolant::Off,
                turn: qymcad_toolpath::SpindleTurn::Clockwise,
                zero: crate::OpZero::AsSetup,
                copies: crate::OpCopies::One,
            };
            section.put_row(held.id, crate::PlanRow::Operation(Box::new(op)));
        }
        Ok(section)
    }
}
