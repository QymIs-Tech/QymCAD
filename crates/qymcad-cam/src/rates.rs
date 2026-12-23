//! THE FEEDS AND THE SPEED OF AN OPERATION WORKED OUT FROM THE MATERIAL OF ITS SETUP: which of its rates the person
//! typed and which the program offers, the copy of the material a setup keeps, and the one working out of the offered
//! ones - as an operation is asked, and again when the material, the machine or the cutter under it changes. The one
//! job owned here; the arithmetic of a cutter in a material is [`qymcad_toolpath::cutting_rates`].

use qymcad_toolpath::{
    ChamferAsk, CuttingAsk, CuttingPlan, CuttingRefusal, CuttingRemark, Engagement, MachineLimits, MaterialCutting,
    MaterialRecord, SpindleIntent, SpindleTurn, ToolRecord, cutting_rates,
};
use serde::{Deserialize, Serialize};

use crate::{
    CamOperation, CamSection, CamTool, LibraryRecord, OperationEntry, OperationId, OperationKind, PlanRow, Setup,
    SetupId,
};

/// Who gave a value of an operation: a rate, that a change of the material, of the machine or of the cutter works out
/// again, or the bottom of a cut, that new curves work out again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GivenBy {
    /// The person typed it: it stays. A value of a section that kept no such mark is one typed.
    #[default]
    Typed,
    /// The program offers it: a rate from the material of the setup, or the one the last operation of its kind had; a
    /// bottom from the curves the cut runs along.
    Offered,
}

impl GivenBy {
    /// Whether the person typed it: what a file leaves unwritten.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "serde hands the field by reference")]
    pub(crate) fn typed(&self) -> bool {
        *self == GivenBy::Typed
    }
}

/// Who gave each rate of a cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutRatesBy {
    /// The feed along.
    pub cut: GivenBy,
    /// The feed down.
    pub plunge: GivenBy,
    /// The speed of the spindle.
    pub spindle: GivenBy,
}

/// Who gave each rate of a drilling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrillRatesBy {
    /// The feed down.
    pub feed: GivenBy,
    /// The speed of the spindle.
    pub spindle: GivenBy,
}

impl CutRatesBy {
    /// Every rate offered by the program: those of a fresh operation.
    pub const OFFERED: CutRatesBy =
        CutRatesBy { cut: GivenBy::Offered, plunge: GivenBy::Offered, spindle: GivenBy::Offered };

    /// Whether the person typed every rate: what a file leaves unwritten.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "serde hands the field by reference")]
    pub(crate) fn typed(&self) -> bool {
        *self == CutRatesBy::default()
    }
}

impl DrillRatesBy {
    /// Every rate offered by the program: those of a fresh drilling.
    pub const OFFERED: DrillRatesBy = DrillRatesBy { feed: GivenBy::Offered, spindle: GivenBy::Offered };

    /// Whether the person typed every rate: what a file leaves unwritten.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "serde hands the field by reference")]
    pub(crate) fn typed(&self) -> bool {
        *self == DrillRatesBy::default()
    }
}

/// THE MATERIAL OF THE STOCK OF A SETUP: a copy of a record of a library, so the rates stay as they are worked out when
/// the library is gone, and which record it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StockMaterial {
    /// The library and the key of the material in it.
    pub from: LibraryRecord,
    /// The material as it was copied.
    pub record: MaterialRecord,
}

/// An operation whose offered rates are worked out.
#[derive(Clone, Copy, Debug)]
pub struct RatesAsk<'a> {
    /// The operation: its rates held, the width and the depth of its passes.
    pub kind: &'a OperationKind,
    /// The cutter.
    pub cutter: &'a ToolRecord,
    /// The material of its setup, `None` where the setup has none: then only a preset of the cutter for any stock
    /// offers rates.
    pub material: Option<&'a MaterialRecord>,
    /// What the machine of its setup holds the rates by.
    pub limits: &'a MachineLimits,
}

/// The rates worked out, and what there is to say about them.
#[derive(Clone, Debug, PartialEq)]
pub struct RatesOffered {
    /// The operation with the rates offered put into it; as it was where none could be worked out.
    pub kind: OperationKind,
    /// What the machine held, and a chip that rubs.
    pub remarks: Vec<CuttingRemark>,
    /// Why the material gave no rates, or no speed of the spindle.
    pub refusal: Option<CuttingRefusal>,
}

/// The speed of the spindle of an operation and who gave it.
struct SpindleHeld {
    rpm: f64,
    by: GivenBy,
}

/// `rate` down to the whole unit a person reads and a controller takes, so a rate held by a machine stays within it;
/// one under a unit as it is. A rate a rounding of its sums short of a unit is that unit.
fn whole(rate: f64) -> f64 {
    if rate >= 1.0 { (rate + 1e-6).floor() } else { rate }
}

impl OperationKind {
    /// THE WAY THE SPINDLE TURNS CUTTING THIS KIND, `asked` by its operation: a drilling turns clockwise whatever is
    /// asked - a drill and a tap turn the one way their flutes ask, a tap turned back by its own cycle - every other
    /// kind as asked. The one place a record from a template, a library or a file is held to it.
    #[must_use]
    pub fn spindle_turn(&self, asked: SpindleTurn) -> SpindleTurn {
        match self {
            OperationKind::Drill(_) => SpindleTurn::Clockwise,
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Surface(_) => asked,
        }
    }

    /// The speed of the spindle it holds.
    fn spindle(&self) -> SpindleHeld {
        let cut = |rates: crate::OpRates| SpindleHeld { rpm: rates.spindle, by: rates.by.spindle };
        match self {
            OperationKind::Contour(record) => cut(record.rates),
            OperationKind::Pocket(record) => cut(record.rates),
            OperationKind::Flats(record) => cut(record.rates),
            OperationKind::Face(record) => cut(record.rates),
            OperationKind::Slot(record) => cut(record.rates),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => cut(record.rates),
            OperationKind::Chamfer(record) => cut(record.rates),
            OperationKind::Bore(record) => cut(record.rates),
            OperationKind::Thread(record) => cut(record.rates),
            OperationKind::Surface(record) => cut(record.rates),
            OperationKind::Drill(record) => SpindleHeld { rpm: record.rates.spindle, by: record.rates.by.spindle },
        }
    }

    /// Whether the program offers one of its rates or more.
    #[must_use]
    pub fn offers_rates(&self) -> bool {
        match self {
            OperationKind::Contour(record) => !record.rates.by.typed(),
            OperationKind::Pocket(record) => !record.rates.by.typed(),
            OperationKind::Flats(record) => !record.rates.by.typed(),
            OperationKind::Face(record) => !record.rates.by.typed(),
            OperationKind::Slot(record) => !record.rates.by.typed(),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => !record.rates.by.typed(),
            OperationKind::Chamfer(record) => !record.rates.by.typed(),
            OperationKind::Drill(record) => !record.rates.by.typed(),
            OperationKind::Bore(record) => !record.rates.by.typed(),
            OperationKind::Thread(record) => !record.rates.by.typed(),
            OperationKind::Surface(record) => !record.rates.by.typed(),
        }
    }

    /// How its passes engage `cutter`: a contour, a slot, an engraving and a V-carving cut a way as wide as the
    /// cutter, a chamfer as deep as its cone goes for its width and the offset of its point, a pocket,
    /// flat areas and a facing step over; a drilling goes down whole. A slot wider than the cutter is weighed as one as
    /// wide as it: its first ring cuts that much.
    fn engagement(&self, cutter: &ToolRecord) -> Engagement {
        let across = cutter.shape.rated_diameter();
        match self {
            OperationKind::Contour(record) => Engagement { step_down: record.step_down, step_over: across },
            OperationKind::Pocket(record) => Engagement { step_down: record.step_down, step_over: record.stepover },
            OperationKind::Flats(record) => Engagement { step_down: record.step_down, step_over: record.stepover },
            OperationKind::Face(record) => Engagement { step_down: record.step_down, step_over: record.stepover },
            OperationKind::Slot(record) => Engagement { step_down: record.step_down, step_over: across },
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => {
                Engagement { step_down: record.step_down, step_over: across }
            }
            OperationKind::Chamfer(record) => {
                let ask = ChamferAsk { width: record.width, tip_offset: record.tip_offset };
                // a chamfer the cutter does not cut is refused by its path: weighed by its width meanwhile
                let deep = cutter.shape.cone().and_then(|cone| cone.chamfer(ask)).map_or(record.width, |cut| cut.depth);
                Engagement { step_down: deep, step_over: across }
            }
            OperationKind::Drill(_) => Engagement { step_down: across, step_over: across },
            // a helix takes its pitch a turn round the whole cutter; a thread mill the depth of its teeth
            OperationKind::Bore(record) => Engagement { step_down: record.pitch, step_over: across },
            OperationKind::Thread(record) => Engagement { step_down: across, step_over: record.thread.pitch },
            // rows a step apart go as deep as they are wide; a waterline meets a level place with its whole width
            OperationKind::Surface(record) => {
                let step_over = record.step_over(&cutter.shape);
                Engagement { step_down: record.way.step_down().unwrap_or(step_over), step_over }
            }
        }
    }

    /// The operation with the rates of `plan` in the place of those the program offers.
    fn with_plan(&self, plan: &CuttingPlan) -> OperationKind {
        let put = |rate: &mut f64, by: GivenBy, number: f64| {
            if by == GivenBy::Offered {
                *rate = whole(number);
            }
        };
        let cut = |rates: &mut crate::OpRates| {
            let by = rates.by;
            put(&mut rates.cut, by.cut, plan.feed);
            put(&mut rates.plunge, by.plunge, plan.plunge);
            put(&mut rates.spindle, by.spindle, plan.spindle);
        };
        let mut kind = self.clone();
        match &mut kind {
            OperationKind::Contour(record) => cut(&mut record.rates),
            OperationKind::Pocket(record) => cut(&mut record.rates),
            OperationKind::Flats(record) => cut(&mut record.rates),
            OperationKind::Face(record) => cut(&mut record.rates),
            OperationKind::Slot(record) => cut(&mut record.rates),
            OperationKind::Engrave(record) | OperationKind::VCarve(record) => cut(&mut record.rates),
            OperationKind::Chamfer(record) => cut(&mut record.rates),
            OperationKind::Bore(record) => cut(&mut record.rates),
            OperationKind::Thread(record) => cut(&mut record.rates),
            OperationKind::Surface(record) => cut(&mut record.rates),
            OperationKind::Drill(record) => {
                let by = record.rates.by;
                put(&mut record.rates.feed, by.feed, plan.feed);
                put(&mut record.rates.spindle, by.spindle, plan.spindle);
            }
        }
        kind
    }
}

/// THE RATES THE PROGRAM OFFERS AN OPERATION, worked out from the cutter's own preset for the stock
/// ([`ToolRecord::preset_for`]), else from the material of its setup: those the person typed stay, and the feeds follow
/// a speed typed. Where the material asks a share of the highest speed of a machine that names
/// none, the feeds follow the speed the operation holds, and the refusal is said beside them; where it has no data for
/// the cutter the operation stays as it is.
#[must_use]
pub fn offered_rates(ask: RatesAsk<'_>) -> RatesOffered {
    let held = ask.kind.spindle();
    if !ask.kind.offers_rates() {
        return RatesOffered { kind: ask.kind.clone(), remarks: Vec::new(), refusal: None };
    }
    let family = ask.material.map(|material| material.family);
    let preset = ask.cutter.preset_for(family).map(|preset| ask.cutter.preset_cutting(preset));
    let from_preset = preset.is_some();
    let Some(data) = preset.map(|data| vec![data]).or_else(|| ask.material.map(|material| material.cutting.clone()))
    else {
        return RatesOffered { kind: ask.kind.clone(), remarks: Vec::new(), refusal: None };
    };
    let plan = |material: &[MaterialCutting]| {
        let engagement = ask.kind.engagement(ask.cutter);
        cutting_rates(CuttingAsk { cutter: ask.cutter, material, engagement, limits: ask.limits })
    };
    let at_held = || -> Vec<MaterialCutting> {
        let spindle = SpindleIntent::Fixed { rpm: held.rpm };
        data.iter().map(|one| MaterialCutting { spindle, ..one.clone() }).collect()
    };
    let asked = (held.by == GivenBy::Offered).then(|| plan(&data));
    let missing = asked.as_ref().and_then(|asked| asked.as_ref().err().copied());
    let missing = missing.filter(|refusal| *refusal == CuttingRefusal::NoSpindleMax);
    let planned = asked.filter(|_| missing.is_none()).unwrap_or_else(|| plan(&at_held()));
    match planned {
        Ok(plan) => {
            let kind = ask.kind.with_plan(&plan);
            let mut remarks = plan.remarks;
            if from_preset {
                remarks.insert(0, CuttingRemark::FromPreset);
            }
            RatesOffered { kind, remarks, refusal: missing }
        }
        Err(refusal) => RatesOffered { kind: ask.kind.clone(), remarks: Vec::new(), refusal: Some(refusal) },
    }
}

/// What the rates of an operation are worked out over.
struct Basis<'a> {
    setup: &'a Setup,
    kit: crate::SetupKit,
    tool: &'a CamTool,
}

impl<'a> Basis<'a> {
    /// That of the operation `entry` of `section`.
    fn of(section: &'a CamSection, entry: OperationEntry<'_>) -> Option<Basis<'a>> {
        let kit = section.kit_in(entry.op.setup).kit;
        Some(Basis { setup: section.setup(entry.op.setup)?, kit, tool: section.tool(entry.op.tool)? })
    }

    /// Whether the rates worked out over `other` are those worked out over this one: the same material, kit, cutter.
    fn rates_as(&self, other: &Basis<'_>) -> bool {
        self.setup.material == other.setup.material && self.kit == other.kit && self.tool.record == other.tool.record
    }
}

/// An operation whose rates were worked out again.
struct Rated {
    id: OperationId,
    op: CamOperation,
}

/// Whether a working out again changed a rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RatesStood {
    /// Every rate is as it was.
    AsTheyWere,
    /// One or more is another.
    Again,
}

/// THE RATES WORKED OUT AGAIN in `after` for every operation of `before` whose material, machine or cutter is another
/// now - its setup, its tool or the machine of the project changed, the row put into another setup: those the program
/// offers, the typed ones kept. `limits` gives what the machine of a setup holds the rates by.
pub(crate) fn rates_again(
    before: &CamSection,
    after: &mut CamSection,
    limits: &dyn Fn(SetupId) -> MachineLimits,
) -> RatesStood {
    let mut rated = Vec::new();
    for entry in after.operations() {
        let was = before.operations().find(|held| held.id == entry.id).and_then(|held| Basis::of(before, held));
        let (Some(was), Some(now)) = (was, Basis::of(after, entry)) else { continue };
        if now.rates_as(&was) {
            continue;
        }
        let material = now.setup.material.as_ref().map(|material| &material.record);
        let limits = limits(entry.op.setup);
        let ask = RatesAsk { kind: &entry.op.kind, cutter: &now.tool.record, material, limits: &limits };
        let kind = offered_rates(ask).kind;
        if kind != entry.op.kind {
            rated.push(Rated { id: entry.id, op: CamOperation { kind, ..entry.op.clone() } });
        }
    }
    let any = if rated.is_empty() { RatesStood::AsTheyWere } else { RatesStood::Again };
    for Rated { id, op } in rated {
        after.put_row(id, PlanRow::Operation(Box::new(op)));
    }
    any
}
