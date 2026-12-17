//! How a contour and a pocket take their walls, as their tools show it: the stock left on them and the way the teeth
//! meet the material; for a pocket whether it goes round the windows in its floor; for a contour the finishing pass,
//! how far under the bottom it goes and the arc it leaves by too. A slot has no walls of its own: of all these it has
//! how far under the bottom it goes. The one job owned here: those fields and switches, what a request types in them,
//! and an operation reopened put back in them.

use std::ops::RangeInclusive;

use qymcad_cam::{ContourRecord, OpLeads, OperationKind, PocketRecord, SlotRecord, WindowsIn};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::{Length, tol};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{FieldDefault, FieldKey, FieldSet, Lit, SectionRequest, SlotKey, SwitchKey, ToolSpec, ToolState};
use qymcad_toolpath::Direction;
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::cuts::{CutSort, length_typed, switched};
use crate::swept::OffWalls;
use crate::tool_parts::{BoxField, TickWords, field_range, put_field, tick, with_number, with_switch};

/// The switch of conventional milling; off, climb.
const CONVENTIONAL: &str = "conventional";
/// Its words.
const CONVENTIONAL_WORDS: TickWords = TickWords { word: key!("cam-conventional"), hint: key!("cam-conventional-hint") };
/// The switch of a pocket that goes round the windows in the face it clears; off, it passes over them.
const WINDOWS: &str = "round-windows";
/// Its words.
const WINDOWS_WORDS: TickWords = TickWords { word: key!("cam-round-windows"), hint: key!("cam-round-windows-hint") };
/// The switch of the finishing pass of a contour.
const FINISHING: &str = "finishing";
/// Its words.
const FINISHING_WORDS: TickWords = TickWords { word: key!("cam-finishing"), hint: key!("cam-finishing-hint") };
/// The field of the stock left on the walls.
const STOCK: &str = "stock-to-leave";
/// The field of what the finishing pass takes.
const FINISH: &str = "finish-stock";
/// The field of how far under its bottom a contour or a slot goes.
const OVERCUT: &str = "overcut";
/// The field of the radius of the arc a contour leaves its walls by.
const LEAD: &str = "lead-radius";

/// The most of a layer left or of an overcut, mm: more is a slip of typing.
const MOST_LAYER: f64 = 50.0;
/// The largest radius of a lead, mm.
const MOST_LEAD: f64 = 500.0;
/// What a finishing pass takes until typed: 0.2 mm, as much as clears the marks of the steps of a 6 mm cutter in wood,
/// plastics and aluminium.
const FINISH_OFFERED: Length = Length::mm(0.2);

/// A field of the walls.
struct WallField {
    code: &'static str,
    caption: Key,
    /// The least and the most it takes.
    takes: RangeInclusive<f64>,
    default: FieldDefault,
    /// The switch that shows it; `None` for one shown at all times.
    switch: Option<&'static str>,
    /// What the contract types in it.
    typical: f64,
}

/// The fields a cut of `sort` has, in the order of the box.
fn fields_of(sort: CutSort) -> Vec<WallField> {
    let stock = WallField {
        code: STOCK,
        caption: key!("cam-stock-to-leave"),
        takes: -MOST_LAYER..=MOST_LAYER,
        default: FieldDefault::Number(0.0),
        switch: None,
        typical: 0.3,
    };
    let overcut = WallField {
        code: OVERCUT,
        caption: key!("cam-overcut"),
        takes: 0.0..=MOST_LAYER,
        default: FieldDefault::Number(0.0),
        switch: None,
        typical: 0.5,
    };
    match sort {
        CutSort::Face => Vec::new(),
        CutSort::Slot => vec![overcut],
        CutSort::Pocket => vec![stock],
        CutSort::Contour => vec![
            stock,
            WallField {
                code: FINISH,
                caption: key!("cam-finish-stock"),
                takes: tol::WELD.mm..=MOST_LAYER,
                default: FieldDefault::Kept { first: FINISH_OFFERED.mm },
                switch: Some(FINISHING),
                typical: FINISH_OFFERED.mm,
            },
            overcut,
            WallField {
                code: LEAD,
                caption: key!("cam-lead-radius"),
                takes: 0.0..=MOST_LEAD,
                default: FieldDefault::Derived,
                switch: None,
                typical: 2.0,
            },
        ],
    }
}

/// THE SWITCHES AND THE FIELDS OF THE WALLS OF A CUT OF `sort` PUT ON `spec`, the fields shown once something is
/// picked in `curves`.
///
/// # Errors
///
/// A code is no code: a fault of this crate's own data.
pub(crate) fn put_on(spec: &mut ToolSpec, curves: &SlotKey, sort: CutSort) -> Result<(), KitFault> {
    match sort {
        CutSort::Contour => {
            spec.switches.push(tick(&SwitchKey::new(FINISHING)?, &FINISHING_WORDS));
            spec.switches.push(tick(&SwitchKey::new(CONVENTIONAL)?, &CONVENTIONAL_WORDS));
        }
        CutSort::Pocket => {
            spec.switches.push(tick(&SwitchKey::new(WINDOWS)?, &WINDOWS_WORDS));
            spec.switches.push(tick(&SwitchKey::new(CONVENTIONAL)?, &CONVENTIONAL_WORDS));
        }
        CutSort::Face | CutSort::Slot => {}
    }
    for WallField { code, caption, takes, default, switch, typical: _ } in fields_of(sort) {
        let range = field_range(takes);
        let value = ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Takes };
        put_field(spec, curves, BoxField { code, caption, value, default, switch })?;
    }
    Ok(())
}

/// What `request` asks a pocket to do with the windows in the face it clears.
pub(crate) fn windows_asked(request: &SectionRequest) -> WindowsIn {
    match switched(request, WINDOWS) {
        Lit::On => WindowsIn::GoneRound,
        Lit::Off => WindowsIn::PassedOver,
    }
}

/// The way `request` asks the teeth to meet the material.
fn direction_asked(request: &SectionRequest) -> Direction {
    match switched(request, CONVENTIONAL) {
        Lit::On => Direction::Conventional,
        Lit::Off => Direction::Climb,
    }
}

/// THE WALLS `request` ASKS OF THE CONTOUR `record`, put in it: what is not typed stays as a fresh contour has it.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn of_contour(request: &SectionRequest, record: ContourRecord) -> Result<ContourRecord, Refusal> {
    let finish = match switched(request, FINISHING) {
        Lit::On => Some(length_typed(request, FINISH)?.unwrap_or(FINISH_OFFERED)),
        Lit::Off => None,
    };
    let leads = match length_typed(request, LEAD)? {
        None => record.leads,
        Some(radius) if radius.mm > tol::WELD.mm => OpLeads::Arc { radius },
        Some(_) => OpLeads::Direct,
    };
    Ok(ContourRecord {
        stock_to_leave: length_typed(request, STOCK)?.unwrap_or(record.stock_to_leave),
        finish,
        overcut: length_typed(request, OVERCUT)?.unwrap_or(record.overcut),
        leads,
        direction: direction_asked(request),
        ..record
    })
}

/// THE WALLS `request` ASKS OF THE POCKET `record`, put in it as [`of_contour`] does.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn of_pocket(request: &SectionRequest, record: PocketRecord) -> Result<PocketRecord, Refusal> {
    let stock_to_leave = length_typed(request, STOCK)?.unwrap_or(record.stock_to_leave);
    let windows = windows_asked(request);
    Ok(PocketRecord { stock_to_leave, direction: direction_asked(request), windows, ..record })
}

/// HOW FAR UNDER ITS BOTTOM `request` ASKS THE SLOT `record` TO GO, put in it as [`of_contour`] does.
///
/// # Errors
///
/// The value is a formula over names.
pub(crate) fn of_slot(request: &SectionRequest, record: SlotRecord) -> Result<SlotRecord, Refusal> {
    let overcut = length_typed(request, OVERCUT)?.unwrap_or(record.overcut);
    Ok(SlotRecord { overcut, ..record })
}

/// The radius of the arc `leads` are.
fn radius_of(leads: OpLeads) -> Length {
    match leads {
        OpLeads::Direct => Length::mm(0.0),
        OpLeads::Arc { radius } => radius,
    }
}

/// What a fresh contour cut with a cutter of `diameter` offers in the fields that follow it.
pub(crate) fn offered(sort: CutSort, diameter: Length) -> Option<FieldSet> {
    let field = FieldKey::new(LEAD).ok().filter(|_| sort == CutSort::Contour)?;
    Some(FieldSet { field, input: ValueInput::Literal(diameter.mm / 2.0) })
}

/// `state` WITH THE WALLS OF THE OPERATION `kind` REOPENED: the switches as they stood and the fields holding its
/// values; one of no walls is left as it is.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    let mut state = state;
    let (stock, direction) = match kind {
        OperationKind::Contour(record) => (record.stock_to_leave, record.direction),
        OperationKind::Pocket(record) => (record.stock_to_leave, record.direction),
        OperationKind::Slot(record) => return with_number(state, OVERCUT, record.overcut.mm),
        OperationKind::Face(_) | OperationKind::Drill(_) | OperationKind::Engrave(_) => return state,
    };
    state = with_number(state, STOCK, stock.mm);
    state = with_switch(state, CONVENTIONAL, if direction == Direction::Conventional { Lit::On } else { Lit::Off });
    if let OperationKind::Pocket(record) = kind {
        state = with_switch(state, WINDOWS, if record.windows == WindowsIn::GoneRound { Lit::On } else { Lit::Off });
    }
    if let OperationKind::Contour(record) = kind {
        state = with_number(state, OVERCUT, record.overcut.mm);
        state = with_number(state, LEAD, radius_of(record.leads).mm);
        state = with_switch(state, FINISHING, if record.finish.is_some() { Lit::On } else { Lit::Off });
        if let Some(finish) = record.finish {
            state = with_number(state, FINISH, finish.mm);
        }
    }
    state
}

/// HOW FAR OFF THE WALLS THE CUTTER OF `kind` GOES, for the warning of a cut into the part: what is left on them keeps
/// it off, and before a finishing pass it goes farther out. Walls cut past their line are asked for, so that is no more
/// than none left.
pub(crate) fn off_walls(kind: &OperationKind) -> OffWalls {
    let of = |stock: Length, finish: Option<Length>| OffWalls {
        near: Length::mm(stock.mm.max(0.0)),
        more: finish.unwrap_or(Length::mm(0.0)),
    };
    match kind {
        OperationKind::Contour(record) => of(record.stock_to_leave, record.finish),
        OperationKind::Pocket(record) => of(record.stock_to_leave, None),
        OperationKind::Face(_) | OperationKind::Slot(_) | OperationKind::Drill(_) | OperationKind::Engrave(_) => {
            of(Length::mm(0.0), None)
        }
    }
}

/// What the contract types into the field `key`, if it is one of the walls of a cut of `sort`.
pub(crate) fn typical(key: &FieldKey, sort: CutSort) -> Option<f64> {
    fields_of(sort).into_iter().find(|field| field.code == key.as_str()).map(|field| field.typical)
}
