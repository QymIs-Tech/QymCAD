//! How a contour and a pocket take their walls, as their tools show it: the stock left on them and the way the teeth
//! meet the material and the finishing pass; for a pocket whether it goes round the windows in its floor; for a contour
//! how far under the bottom it goes; a boring its finishing pass alone. A slot has no walls of its own: it has its
//! width and how far under the bottom it goes. The one job owned here: those fields and switches, what a request types
//! in them, and an operation reopened put back in them.

use std::ops::RangeInclusive;

use qymcad_cam::{CamTool, ContourRecord, FlatsRecord, OperationKind, PocketRecord, SlotRecord, WindowsIn};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::{Length, tol};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{FieldDefault, FieldKey, FieldSet, Lit, SectionRequest, SlotKey, SwitchKey, ToolSpec, ToolState};
use qymcad_toolpath::Direction;
use qymcad_value::{NumberKind, Quantity, ValueSpec, ZeroRule};

use crate::cuts::{CutSort, length_typed, switched};
use crate::swept::OffWalls;
use crate::tool_parts::{BoxField, TickWords, field_range, put_field, switch_on, tick, with_number, with_switch};

/// The switch of conventional milling; off, climb.
pub(crate) const CONVENTIONAL: &str = "conventional";
/// Its words.
const CONVENTIONAL_WORDS: TickWords = TickWords { word: key!("cam-conventional"), hint: key!("cam-conventional-hint") };
/// The switch of a pocket that goes round the windows in the face it clears; off, it passes over them.
const WINDOWS: &str = "round-windows";
/// Its words.
const WINDOWS_WORDS: TickWords = TickWords { word: key!("cam-round-windows"), hint: key!("cam-round-windows-hint") };
/// The switch of the finishing pass of a contour and of a pocket.
const FINISHING: &str = "finishing";
/// Its words.
const FINISHING_WORDS: TickWords = TickWords { word: key!("cam-finishing"), hint: key!("cam-finishing-hint") };
/// The field of the stock left on the walls.
pub(crate) const STOCK: &str = "stock-to-leave";
/// The field of what the finishing pass takes.
const FINISH: &str = "finish-stock";
/// The field of how far under its bottom a contour or a slot goes.
const OVERCUT: &str = "overcut";

/// The field of the width of a slot.
const WIDTH: &str = "slot-width";

/// The widest slot taken, mm: a wider one is a pocket.
const WIDEST_SLOT: f64 = 1000.0;
/// The most of a layer left or of an overcut, mm: more is a slip of typing.
const MOST_LAYER: f64 = 50.0;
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

/// The field of what a finishing pass takes, shown by its switch.
fn finish_field() -> WallField {
    WallField {
        code: FINISH,
        caption: key!("cam-finish-stock"),
        takes: tol::WELD.mm..=MOST_LAYER,
        default: FieldDefault::Kept { first: FINISH_OFFERED.mm },
        switch: Some(FINISHING),
        typical: FINISH_OFFERED.mm,
    }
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
        CutSort::Slot => vec![
            WallField {
                code: WIDTH,
                caption: key!("cam-slot-width"),
                takes: tol::WELD.mm..=WIDEST_SLOT,
                default: FieldDefault::Derived,
                switch: None,
                typical: 8.0,
            },
            overcut,
        ],
        CutSort::Pocket => vec![stock, finish_field()],
        CutSort::Flats => vec![stock],
        CutSort::Contour => vec![stock, finish_field(), overcut],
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
            put_direction(spec)?;
        }
        CutSort::Pocket => {
            spec.switches.push(tick(&SwitchKey::new(FINISHING)?, &FINISHING_WORDS));
            spec.switches.push(tick(&SwitchKey::new(WINDOWS)?, &WINDOWS_WORDS));
            put_direction(spec)?;
        }
        CutSort::Flats => {
            put_direction(spec)?;
        }
        CutSort::Face | CutSort::Slot => {}
    }
    fields_of(sort).into_iter().try_for_each(|field| put_wall_field(spec, curves, field))
}

/// The field `field` put on `spec`, shown once something is picked in `picked` and its switch is on.
fn put_wall_field(spec: &mut ToolSpec, picked: &SlotKey, field: WallField) -> Result<(), KitFault> {
    let WallField { code, caption, takes, default, switch, typical: _ } = field;
    let range = field_range(takes);
    let value = ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Takes };
    let when = switch.map(switch_on).transpose()?;
    put_field(spec, picked, BoxField { code, caption, value, default, when })
}

/// THE SWITCH OF THE FINISHING PASS AND THE FIELD OF WHAT IT TAKES put on `spec`, for a tool whose walls are its own,
/// shown once something is picked in `picked`; the key of the switch.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_finishing(spec: &mut ToolSpec, picked: &SlotKey) -> Result<SwitchKey, KitFault> {
    let key = SwitchKey::new(FINISHING)?;
    spec.switches.push(tick(&key, &FINISHING_WORDS));
    put_wall_field(spec, picked, finish_field())?;
    Ok(key)
}

/// What `request` asks a pocket to do with the windows in the face it clears.
pub(crate) fn windows_asked(request: &SectionRequest) -> WindowsIn {
    match switched(request, WINDOWS) {
        Lit::On => WindowsIn::GoneRound,
        Lit::Off => WindowsIn::PassedOver,
    }
}

/// The way `request` asks the teeth to meet the material.
pub(crate) fn direction_asked(request: &SectionRequest) -> Direction {
    match switched(request, CONVENTIONAL) {
        Lit::On => Direction::Conventional,
        Lit::Off => Direction::Climb,
    }
}

/// THE SWITCH OF CONVENTIONAL MILLING put on `spec` (off, climb), for a tool whose walls are its own; its key.
///
/// # Errors
///
/// The code of the switch is no code.
pub(crate) fn put_direction(spec: &mut ToolSpec) -> Result<SwitchKey, KitFault> {
    let key = SwitchKey::new(CONVENTIONAL)?;
    spec.switches.push(tick(&key, &CONVENTIONAL_WORDS));
    Ok(key)
}

/// The switch of conventional milling as `direction` stands.
pub(crate) fn direction_lit(direction: Direction) -> Lit {
    match direction {
        Direction::Conventional => Lit::On,
        Direction::Climb => Lit::Off,
    }
}

/// What `request` asks the passes by the step down to leave for a finishing pass; `None` for no such pass.
///
/// # Errors
///
/// The value is a formula over names.
pub(crate) fn finish_asked(request: &SectionRequest) -> Result<Option<Length>, Refusal> {
    match switched(request, FINISHING) {
        Lit::On => Ok(Some(length_typed(request, FINISH)?.unwrap_or(FINISH_OFFERED))),
        Lit::Off => Ok(None),
    }
}

/// THE WALLS `request` ASKS OF THE CONTOUR `record`, put in it: what is not typed stays as a fresh contour has it.
///
/// # Errors
///
/// A value is a formula over names.
pub(crate) fn of_contour(request: &SectionRequest, record: ContourRecord) -> Result<ContourRecord, Refusal> {
    Ok(ContourRecord {
        stock_to_leave: length_typed(request, STOCK)?.unwrap_or(record.stock_to_leave),
        finish: finish_asked(request)?,
        overcut: length_typed(request, OVERCUT)?.unwrap_or(record.overcut),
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
    let finish = finish_asked(request)?;
    let windows = windows_asked(request);
    Ok(PocketRecord { stock_to_leave, finish, direction: direction_asked(request), windows, ..record })
}

/// THE WALLS `request` ASKS OF THE FLAT AREAS `record`, put in it as [`of_contour`] does.
///
/// # Errors
///
/// The value is a formula over names.
pub(crate) fn of_flats(request: &SectionRequest, record: FlatsRecord) -> Result<FlatsRecord, Refusal> {
    let stock_to_leave = length_typed(request, STOCK)?.unwrap_or(record.stock_to_leave);
    Ok(FlatsRecord { stock_to_leave, direction: direction_asked(request), ..record })
}

/// What the fields of the walls of a cut of `sort` hold until typed, for the cutter of `tool`: a slot is as wide as it.
pub(crate) fn offered(sort: CutSort, tool: &CamTool) -> Vec<FieldSet> {
    let width = || Some(FieldSet { field: FieldKey::new(WIDTH).ok()?, input: ValueInput::Literal(tool.diameter().mm) });
    match sort {
        CutSort::Slot => width().into_iter().collect(),
        CutSort::Contour | CutSort::Pocket | CutSort::Flats | CutSort::Face => Vec::new(),
    }
}

/// HOW WIDE AND HOW FAR UNDER ITS BOTTOM `request` ASKS THE SLOT `record` CUT WITH `tool` TO GO, put in it as
/// [`of_contour`] does; as wide as the cutter it keeps no width, so another cutter makes it as wide as that one.
///
/// # Errors
///
/// The value is a formula over names.
pub(crate) fn of_slot(request: &SectionRequest, tool: &CamTool, record: SlotRecord) -> Result<SlotRecord, Refusal> {
    let of_tool = |width: &Length| (width.mm - tool.diameter().mm).abs() <= tol::SAME_POINT.mm;
    let width = length_typed(request, WIDTH)?.filter(|width| !of_tool(width));
    let overcut = length_typed(request, OVERCUT)?.unwrap_or(record.overcut);
    Ok(SlotRecord { overcut, width, ..record })
}

/// What an operation leaves on its walls and how it meets them, as its tool shows them.
#[derive(Clone, Copy)]
struct Walls {
    stock: Length,
    finish: Option<Length>,
    direction: Direction,
}

/// `state` WITH THE WALLS OF THE OPERATION `kind` REOPENED: the switches as they stood and the fields holding its
/// values; one of no walls is left as it is.
pub(crate) fn reopened(state: ToolState, kind: &OperationKind) -> ToolState {
    let mut state = state;
    let walls = match kind {
        OperationKind::Contour(record) => {
            Walls { stock: record.stock_to_leave, finish: record.finish, direction: record.direction }
        }
        OperationKind::Pocket(record) => {
            Walls { stock: record.stock_to_leave, finish: record.finish, direction: record.direction }
        }
        OperationKind::Flats(record) => {
            Walls { stock: record.stock_to_leave, finish: None, direction: record.direction }
        }
        OperationKind::Slot(record) => {
            state = with_number(state, OVERCUT, record.overcut.mm);
            return match record.width {
                Some(width) => with_number(state, WIDTH, width.mm),
                None => state,
            };
        }
        OperationKind::Surface(_)
        | OperationKind::Face(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => return state,
    };
    let Walls { stock, finish, direction } = walls;
    state = with_number(state, STOCK, stock.mm);
    state = with_switch(state, CONVENTIONAL, direction_lit(direction));
    state = with_finish(state, finish);
    if let OperationKind::Pocket(record) = kind {
        state = with_switch(state, WINDOWS, if record.windows == WindowsIn::GoneRound { Lit::On } else { Lit::Off });
    }
    if let OperationKind::Contour(record) = kind {
        state = with_number(state, OVERCUT, record.overcut.mm);
    }
    state
}

/// `state` with the finishing pass of an operation reopened: its switch as it stood, its field holding what it takes.
pub(crate) fn with_finish(state: ToolState, finish: Option<Length>) -> ToolState {
    match finish {
        Some(finish) => with_number(with_switch(state, FINISHING, Lit::On), FINISH, finish.mm),
        None => with_switch(state, FINISHING, Lit::Off),
    }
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
        OperationKind::Pocket(record) => of(record.stock_to_leave, record.finish),
        OperationKind::Flats(record) => of(record.stock_to_leave, None),
        OperationKind::Bore(record) => of(Length::mm(0.0), record.finish),
        OperationKind::Surface(_)
        | OperationKind::Face(_)
        | OperationKind::Thread(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Chamfer(_) => of(Length::mm(0.0), None),
    }
}

/// What the contract types into the field `key`, if it is that of the finishing pass.
pub(crate) fn finish_typical(key: &FieldKey) -> Option<f64> {
    Some(finish_field()).filter(|field| field.code == key.as_str()).map(|field| field.typical)
}

/// What the contract types into the field `key`, if it is one of the walls of a cut of `sort`.
pub(crate) fn typical(key: &FieldKey, sort: CutSort) -> Option<f64> {
    fields_of(sort).into_iter().find(|field| field.code == key.as_str()).map(|field| field.typical)
}
