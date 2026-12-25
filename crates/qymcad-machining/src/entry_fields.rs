//! How the cutter of a cut gets into the material and out of it, as its tool shows it, in a section of its box of its
//! own: the way down and its angle, the leads of a contour, of the walls of a pocket and of flat areas, the inner
//! corners of the walls, and how far the rows of a facing run past the stock. The one job owned here: which of them a
//! cut of each sort has, those rows and fields, what a request asks by them, and an operation reopened put back in
//! them. The place a contour begins at is picked by [`crate::start_pick`].

use qymcad_cam::{
    CamTool, ContourRecord, FaceRecord, FlatsRecord, OpEntry, OpLead, OpLeads, OperationKind, PocketRecord, SlotRecord,
};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::{Angle, Length};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxOption, BoxRow, Condition, FieldDefault, FieldKey, FieldSet, Lit, ModeCase, ModeIs, OptionOf, OptionWords,
    Outcome, SectionRequest, SlotKey, SwitchKey, ToolSpec, ToolState,
};
use qymcad_toolpath::{EntrySlope, InnerCorners, RunOut};
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::card_fields::{Choosable, Offered};
use crate::cuts::{CutSaid, CutSort, length_typed, switched};
use crate::op_between::BETWEEN;
use crate::op_choice::OpChoice;
use crate::op_compensation::COMPENSATION;
use crate::section::typed;
use crate::tool_parts::{
    BoxField, TickWords, bounded_spec, field_range, field_row, in_degrees, put_field, tick, with_number, with_switch,
};

/// The way down into the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Down {
    /// Down a slope along the lead or the course.
    Ramp,
    /// Down a helix beside the course.
    Helix,
    /// Straight down.
    Plunge,
}

/// The way onto a course or off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeadBy {
    /// None.
    Nothing,
    /// A straight line.
    Line,
    /// A quarter circle.
    Arc,
}

const RAMP: Offered<Down> = Offered::new(Down::Ramp, Choosable { code: "ramp", word: key!("cam-entry-ramp") });
const HELIX: Offered<Down> = Offered::new(Down::Helix, Choosable { code: "helix", word: key!("cam-entry-helix") });
const PLUNGE: Offered<Down> = Offered::new(Down::Plunge, Choosable { code: "plunge", word: key!("cam-entry-plunge") });

/// The code of the group of the way down.
const ENTRY_GROUP: &str = "entry";
/// The way down of a contour and of a pocket.
const ENTRY: OpChoice<Down> =
    OpChoice { group: ENTRY_GROUP, caption: key!("cam-entry"), all: &[RAMP, HELIX, PLUNGE], usual: Down::Ramp };
/// The way down of a slot: a helix is wider than it.
const ENTRY_OF_SLOT: OpChoice<Down> =
    OpChoice { group: ENTRY_GROUP, caption: key!("cam-entry"), all: &[RAMP, PLUNGE], usual: Down::Ramp };

/// The ways of a lead.
const LEADS: &[Offered<LeadBy>] = &[
    Offered::new(LeadBy::Nothing, Choosable { code: "none", word: key!("cam-lead-none") }),
    Offered::new(LeadBy::Line, Choosable { code: "line", word: key!("cam-lead-line") }),
    Offered::new(LeadBy::Arc, Choosable { code: "arc", word: key!("cam-lead-arc") }),
];

/// One of the two leads: its group and the field of its size.
struct LeadRow {
    by: OpChoice<LeadBy>,
    size: &'static str,
    /// What the size is called of a straight lead and of an arc.
    length: Key,
    radius: Key,
}

/// The lead onto the course: none until chosen, the cutter goes down along the course itself.
const LEAD_IN: LeadRow = LeadRow {
    by: OpChoice { group: "lead-in", caption: key!("cam-lead-in"), all: LEADS, usual: LeadBy::Nothing },
    size: "lead-in-size",
    length: key!("cam-lead-in-length"),
    radius: key!("cam-lead-in-radius"),
};
/// The lead off a contour: an arc, so no mark stays where the cutter leaves the wall.
const LEAD_OUT: LeadRow = LeadRow {
    by: OpChoice { group: "lead-out", caption: key!("cam-lead-out"), all: LEADS, usual: LeadBy::Arc },
    size: "lead-out-size",
    length: key!("cam-lead-out-length"),
    radius: key!("cam-lead-out-radius"),
};

/// The lead off the walls of a pocket and of flat areas: none until chosen, the cutter goes on over the floor.
const LEAD_OUT_OF_WALLS: LeadRow = LeadRow { by: OpChoice { usual: LeadBy::Nothing, ..LEAD_OUT.by }, ..LEAD_OUT };

/// The switch of the relief of the inner corners.
const RELIEVED: &str = "relieved-corners";
/// Its words.
const RELIEVED_WORDS: TickWords = TickWords { word: key!("cam-relieve"), hint: key!("cam-relieve-hint") };
/// The field of the angle of a ramp and of a helix, deg.
const SLOPE: &str = "entry-slope";
/// The field of the radius of a helix.
const RADIUS: &str = "helix-radius";
/// The field of how far the rows of a facing run past the stock.
const RUN_OUT: &str = "run-out";

/// The largest size of a lead, of a helix and of a run past the stock, mm: more is a slip of typing.
const MOST_SIZE: f64 = 500.0;
/// The radius of the helix offered, a share of the diameter of the cutter: 0.45 leaves no pin standing in the middle
/// of the hole it makes, and a hole of 1.9 diameters lets the chips out.
const HELIX_SHARE: f64 = 0.45;

/// The spec of a size above 0.
fn size_spec() -> ValueSpec {
    bounded_spec(Quantity::Length, MOST_SIZE)
}

/// THE ROWS, THE SWITCH AND THE FIELDS OF THE WAY IN AND OUT OF A CUT OF `sort` PUT ON `spec`, each field shown once
/// something is picked in `curves` and the choice it belongs to is made.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_on(spec: &mut ToolSpec, curves: &SlotKey, sort: CutSort) -> Result<(), KitFault> {
    let field = |spec: &mut ToolSpec, code, caption, default, when| {
        put_field(spec, curves, BoxField { code, caption, value: size_spec(), default, when })
    };
    let relief = |spec: &mut ToolSpec| -> Result<(), KitFault> {
        spec.switches.push(tick(&SwitchKey::new(RELIEVED)?, &RELIEVED_WORDS));
        Ok(())
    };
    let leads = |spec: &mut ToolSpec, both: [&LeadRow; 2]| -> Result<(), KitFault> {
        for LeadRow { by, size, radius, length: _ } in both {
            spec.modes.push(by.spec()?);
            let led = Condition::Any(vec![by.is(LeadBy::Line)?, by.is(LeadBy::Arc)?]);
            field(spec, size, *radius, FieldDefault::Offered, Some(led))?;
        }
        Ok(())
    };
    match sort {
        CutSort::Contour | CutSort::Pocket => {
            spec.modes.push(ENTRY.spec()?);
            put_helix(spec, curves)?;
            leads(spec, [&LEAD_IN, if sort == CutSort::Contour { &LEAD_OUT } else { &LEAD_OUT_OF_WALLS }])?;
            spec.modes.push(COMPENSATION.spec()?);
            spec.modes.push(BETWEEN.spec()?);
            put_slope(spec, curves)?;
            relief(spec)
        }
        CutSort::Flats => {
            spec.modes.push(ENTRY.spec()?);
            put_helix(spec, curves)?;
            leads(spec, [&LEAD_IN, &LEAD_OUT_OF_WALLS])?;
            spec.modes.push(BETWEEN.spec()?);
            put_slope(spec, curves)
        }
        CutSort::Slot => {
            spec.modes.push(ENTRY_OF_SLOT.spec()?);
            spec.modes.push(BETWEEN.spec()?);
            put_slope(spec, curves)
        }
        CutSort::Face => {
            spec.modes.push(BETWEEN.spec()?);
            put_run_out(spec, curves)
        }
    }
}

/// THE WAY DOWN ALONE PUT ON `spec`, for a tool whose way in and out is nothing else: the choice, the radius of a helix
/// and the angle, shown once something is picked in `picked`.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_down(spec: &mut ToolSpec, picked: &SlotKey) -> Result<(), KitFault> {
    spec.modes.push(ENTRY.spec()?);
    put_helix(spec, picked)?;
    put_slope(spec, picked)
}

/// The field of the radius of a helix put on `spec`, shown while one is chosen.
fn put_helix(spec: &mut ToolSpec, picked: &SlotKey) -> Result<(), KitFault> {
    let (default, when) = (FieldDefault::Offered, Some(ENTRY.is(Down::Helix)?));
    put_field(
        spec,
        picked,
        BoxField { code: RADIUS, caption: key!("cam-helix-radius"), value: size_spec(), default, when },
    )
}

/// What the contract of a tool with the way down alone chooses.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn down_cases(made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    ENTRY.cases(made)
}

/// The radius of a helix offered to `tool`, for a tool with the way down alone.
pub(crate) fn down_offered(tool: &CamTool) -> Option<FieldSet> {
    let helix = helix_offered(tool);
    Some(FieldSet { field: FieldKey::new(RADIUS).ok()?, input: ValueInput::Literal(helix.mm) })
}

/// The field of the angle of a ramp and of a helix put on `spec`, shown while one of them is chosen.
fn put_slope(spec: &mut ToolSpec, curves: &SlotKey) -> Result<(), KitFault> {
    let value = ValueSpec {
        quantity: Quantity::Angle,
        range: field_range(EntrySlope::takes_degrees()),
        number: NumberKind::Real,
        zero: ZeroRule::Refused,
    };
    let default = FieldDefault::Kept { first: in_degrees(EntrySlope::DEFAULT.angle()) };
    let when = Some(Condition::Not(Box::new(ENTRY.is(Down::Plunge)?)));
    put_field(spec, curves, BoxField { code: SLOPE, caption: key!("cam-entry-slope"), value, default, when })
}

/// The field of how far the rows of a facing run past the stock put on `spec`.
fn put_run_out(spec: &mut ToolSpec, curves: &SlotKey) -> Result<(), KitFault> {
    let value = ValueSpec { range: field_range(0.0..=MOST_SIZE), zero: ZeroRule::Takes, ..size_spec() };
    let default = FieldDefault::Kept { first: RunOut::DEFAULT.length().mm };
    put_field(spec, curves, BoxField { code: RUN_OUT, caption: key!("cam-run-out"), value, default, when: None })
}

/// Whether the field `key` is one of the way in and out.
pub(crate) fn holds(key: &FieldKey) -> bool {
    [SLOPE, RADIUS, LEAD_IN.size, LEAD_OUT.size, RUN_OUT].contains(&key.as_str())
}

/// THE ROWS OF THE WAY IN AND OUT in the box of the tool of `spec`: each choice over the sizes it asks for; of what the
/// tool has not, nothing.
pub(crate) fn rows(spec: &ToolSpec) -> Vec<BoxRow> {
    let field = |code: &str| field_row(spec, code);
    let switch = |code: &str| {
        let found = spec.switches.iter().find(|switch| switch.key.as_str() == code)?;
        Some(BoxRow::bare().option(BoxOption::Switch(found.key.clone())))
    };
    let rows = [
        ENTRY.row(spec),
        field(SLOPE),
        field(RADIUS),
        LEAD_IN.by.row(spec),
        field(LEAD_IN.size),
        LEAD_OUT.by.row(spec),
        field(LEAD_OUT.size),
        COMPENSATION.row(spec),
        BETWEEN.row(spec),
        switch(RELIEVED),
        switch(crate::start_pick::PLACED),
        field(RUN_OUT),
    ];
    rows.into_iter().flatten().collect()
}

/// What is chosen of the way in and out, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> impl Iterator<Item = ModeIs> {
    [
        ENTRY.chosen(state),
        LEAD_IN.by.chosen(state),
        LEAD_OUT.by.chosen(state),
        COMPENSATION.chosen(state),
        BETWEEN.chosen(state),
    ]
    .into_iter()
    .flatten()
}

/// What the contract of a tool of a cut of `sort` chooses, each making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(sort: CutSort, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    Ok(match sort {
        CutSort::Contour => [
            ENTRY.cases(made)?,
            LEAD_IN.by.cases(made)?,
            LEAD_OUT.by.cases(made)?,
            crate::op_compensation::cases(made, key!("toolpath-profile-compensation-needs-lead"))?,
            BETWEEN.cases(made)?,
        ]
        .concat(),
        CutSort::Pocket => [
            ENTRY.cases(made)?,
            LEAD_IN.by.cases(made)?,
            LEAD_OUT_OF_WALLS.by.cases(made)?,
            crate::op_compensation::cases(made, key!("toolpath-pocket-compensation-needs-lead"))?,
            BETWEEN.cases(made)?,
        ]
        .concat(),
        CutSort::Flats => {
            [ENTRY.cases(made)?, LEAD_IN.by.cases(made)?, LEAD_OUT_OF_WALLS.by.cases(made)?, BETWEEN.cases(made)?]
                .concat()
        }
        CutSort::Slot => [ENTRY_OF_SLOT.cases(made)?, BETWEEN.cases(made)?].concat(),
        CutSort::Face => BETWEEN.cases(made)?,
    })
}

/// The radius of the helix offered to `tool`.
fn helix_offered(tool: &CamTool) -> Length {
    CamTool::share_of(tool.diameter(), HELIX_SHARE)
}

/// What is offered in the sizes that follow the cutter `tool`: a helix by its diameter, a lead of half of it.
pub(crate) fn offered(sort: CutSort, tool: &CamTool) -> Vec<FieldSet> {
    let set = |code: &str, size: Length| {
        Some(FieldSet { field: FieldKey::new(code).ok()?, input: ValueInput::Literal(size.mm) })
    };
    let helix = set(RADIUS, helix_offered(tool));
    let led = |lead: &LeadRow| set(lead.size, tool.lead());
    match sort {
        CutSort::Contour | CutSort::Pocket | CutSort::Flats => {
            [helix, led(&LEAD_IN), led(&LEAD_OUT)].into_iter().flatten().collect()
        }
        CutSort::Slot | CutSort::Face => Vec::new(),
    }
}

/// What the sizes of the leads are called while straight ones are chosen in `state`: lengths, their fields of an arc's
/// radius.
pub(crate) fn words(state: &ToolState) -> Vec<OptionWords> {
    let named = |lead: &LeadRow| {
        let line = lead.by.is(LeadBy::Line).ok()?;
        let of = OptionOf::Field(FieldKey::new(lead.size).ok()?);
        line.holds(state).then(|| OptionWords { of, word: Phrase::new(lead.length), hint: None })
    };
    [&LEAD_IN, &LEAD_OUT].into_iter().filter_map(named).collect()
}

/// The way down `request` asks of the cutter `tool`.
pub(crate) fn entry_asked(request: &SectionRequest, tool: &CamTool) -> Result<OpEntry, Refusal> {
    let slope = typed(request, SLOPE, &CutSaid::NotNumber)?.map_or(EntrySlope::DEFAULT.angle(), Angle::degrees);
    Ok(match ENTRY.asked(request) {
        Down::Ramp => OpEntry::Ramp { slope },
        Down::Helix => {
            OpEntry::Helix { radius: length_typed(request, RADIUS)?.unwrap_or_else(|| helix_offered(tool)), slope }
        }
        Down::Plunge => OpEntry::Plunge,
    })
}

/// The lead `lead` `request` asks of the cutter `tool`.
fn lead_asked(request: &SectionRequest, lead: &LeadRow, tool: &CamTool) -> Result<OpLead, Refusal> {
    let size = length_typed(request, lead.size)?.unwrap_or_else(|| tool.lead());
    Ok(match lead.by.asked(request) {
        LeadBy::Nothing => OpLead::Direct,
        LeadBy::Line => OpLead::Straight { length: size },
        LeadBy::Arc => OpLead::Arc { radius: size },
    })
}

/// The leads of the walls of a pocket or of flat areas `request` asks of the cutter `tool`.
fn leads_asked(request: &SectionRequest, tool: &CamTool) -> Result<OpLeads, Refusal> {
    let lead_in = lead_asked(request, &LEAD_IN, tool)?;
    Ok(OpLeads { lead_in, lead_out: lead_asked(request, &LEAD_OUT_OF_WALLS, tool)? })
}

/// What `request` asks to be done at the inner corners.
fn corners_asked(request: &SectionRequest) -> InnerCorners {
    match switched(request, RELIEVED) {
        Lit::On => InnerCorners::Relieved,
        Lit::Off => InnerCorners::Rounded,
    }
}

/// THE WAY IN AND OUT `request` ASKS of the operation `kind` cut by `tool`, put in it.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn of_kind(request: &SectionRequest, kind: OperationKind, tool: &CamTool) -> Result<OperationKind, Refusal> {
    Ok(match kind {
        OperationKind::Contour(record) => OperationKind::Contour(ContourRecord {
            entry: entry_asked(request, tool)?,
            lead_in: lead_asked(request, &LEAD_IN, tool)?,
            lead_out: lead_asked(request, &LEAD_OUT, tool)?,
            corners: corners_asked(request),
            compensation: COMPENSATION.asked(request),
            between: BETWEEN.asked(request),
            ..record
        }),
        OperationKind::Pocket(record) => OperationKind::Pocket(PocketRecord {
            entry: entry_asked(request, tool)?,
            corners: corners_asked(request),
            leads: leads_asked(request, tool)?,
            compensation: COMPENSATION.asked(request),
            between: BETWEEN.asked(request),
            ..record
        }),
        OperationKind::Flats(record) => OperationKind::Flats(FlatsRecord {
            entry: entry_asked(request, tool)?,
            leads: leads_asked(request, tool)?,
            between: BETWEEN.asked(request),
            ..record
        }),
        OperationKind::Slot(record) => OperationKind::Slot(SlotRecord {
            entry: entry_asked(request, tool)?,
            between: BETWEEN.asked(request),
            ..record
        }),
        OperationKind::Face(record) => {
            let run_out = length_typed(request, RUN_OUT)?.unwrap_or(record.run_out);
            OperationKind::Face(FaceRecord { run_out, between: BETWEEN.asked(request), ..record })
        }
        OperationKind::Surface(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => kind,
    })
}

/// `state` with the way down `entry` put back.
pub(crate) fn entry_again(state: ToolState, entry: OpEntry) -> ToolState {
    let sloped = |state, by, slope: Angle| with_number(ENTRY.put(state, by), SLOPE, in_degrees(slope));
    match entry {
        OpEntry::Ramp { slope } => sloped(state, Down::Ramp, slope),
        OpEntry::Helix { radius, slope } => with_number(sloped(state, Down::Helix, slope), RADIUS, radius.mm),
        OpEntry::Plunge => ENTRY.put(state, Down::Plunge),
    }
}

/// `state` with the lead `held` put back in the row `lead`.
fn lead_again(state: ToolState, lead: &LeadRow, held: OpLead) -> ToolState {
    match held {
        OpLead::Direct => lead.by.put(state, LeadBy::Nothing),
        OpLead::Straight { length } => with_number(lead.by.put(state, LeadBy::Line), lead.size, length.mm),
        OpLead::Arc { radius } => with_number(lead.by.put(state, LeadBy::Arc), lead.size, radius.mm),
    }
}

/// `state` with the leads `held` of the walls of a pocket or of flat areas put back.
fn leads_again(state: ToolState, held: OpLeads) -> ToolState {
    lead_again(lead_again(state, &LEAD_IN, held.lead_in), &LEAD_OUT_OF_WALLS, held.lead_out)
}

/// `state` with the switch of the inner corners standing as `corners` are.
fn corners_again(state: ToolState, corners: InnerCorners) -> ToolState {
    with_switch(state, RELIEVED, if corners == InnerCorners::Relieved { Lit::On } else { Lit::Off })
}

/// `state` WITH THE WAY IN AND OUT OF THE OPERATION `kind` REOPENED.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    match kind {
        OperationKind::Contour(record) => {
            let state = entry_again(state, record.entry);
            let state = lead_again(state, &LEAD_IN, record.lead_in);
            let state = corners_again(lead_again(state, &LEAD_OUT, record.lead_out), record.corners);
            BETWEEN.put(COMPENSATION.put(state, record.compensation), record.between)
        }
        OperationKind::Pocket(record) => {
            let state = leads_again(entry_again(state, record.entry), record.leads);
            let state = COMPENSATION.put(corners_again(state, record.corners), record.compensation);
            BETWEEN.put(state, record.between)
        }
        OperationKind::Flats(record) => {
            BETWEEN.put(leads_again(entry_again(state, record.entry), record.leads), record.between)
        }
        OperationKind::Slot(record) => BETWEEN.put(entry_again(state, record.entry), record.between),
        OperationKind::Face(record) => BETWEEN.put(with_number(state, RUN_OUT, record.run_out.mm), record.between),
        OperationKind::Surface(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => state,
    }
}

/// What the contract types into the field `key`, if it is one of the way in and out: a slope of 5 deg, sizes of 2 mm
/// that fit beside the block.
pub(crate) fn typical(key: &FieldKey) -> Option<f64> {
    holds(key).then(|| if key.as_str() == SLOPE { 5.0 } else { 2.0 })
}
