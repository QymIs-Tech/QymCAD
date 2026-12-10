//! THE PATTERN ALONG A PATH, the third layout of [`super::Pattern`]: what is copied is picked or selected first; a
//! curve then clicked without Shift is the path, with every curve joined end to end with it up to where three curves
//! meet, the curves copied left out; the count, and the spacing or the whole path, stand in the box, "Turn along the
//! path" turns each copy as the path turns, "Flip" runs the copies the other way. The one job owned here: what the
//! pattern along a path adds to the pattern tools - its path, its box, its reopen and its contract.

use qymcad_doc::{
    AnyId, EntityRec, Id, ItemRef, PathFill, PathPattern, PathTurn, PatternField, RowWay, SketchRec, ValueInput,
};
use qymcad_math::Point2;
use qymcad_ops::PathLayout;
use qymcad_phrase::{Key, MessageKey, key};
use qymcad_pick::SketchKind;
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, choice};
use qymcad_tool::{
    Aim, BoxLayout, BoxOption, BoxRow, BoxSection, ChoiceKey, Condition, ContractPoint, FieldCase, GroupPlace,
    HitAnswer, Lit, ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, Need, Pick, Reopens, Shown, SketchReopen, Skip,
    SkipWhy, SlotFill, SlotKey, SlotValue, SwitchKey, SwitchLook, SwitchSpec, Takes, TakesBefore, ToolState, Wanted,
    code,
};

use super::super::kit::{Built, SlotShape, base_contract, built, curve_at, ends_of, slot, value};
use super::{COUNT, Layout, Pattern, SOURCE, SPACING, cases, count_field, number, number_switches, pattern_spec};
use crate::common::{Counted, EmptySheet, Referable, curve_of, curves, fixture, missed_at, sheet_wants};
use crate::names::SketchTool;

/// The curves of the path.
const PATH: SlotKey = SlotKey::of(code!("path"));
/// How the copies are spread along the path.
const FILL: ModeKey = ModeKey::of(code!("fill"));
/// One spacing apart.
const BY_SPACING: ChoiceKey = ChoiceKey::of(code!("spacing"));
/// Over the whole path.
const WHOLE: ChoiceKey = ChoiceKey::of(code!("whole"));
/// Each copy turned as the path turns.
const TURN: SwitchKey = SwitchKey::of(code!("turn-along-path"));
/// The copies run the other way along the path.
const FLIP: SwitchKey = SwitchKey::of(code!("flip"));

/// The spacing of a fresh take: 10 sketch units.
const SPACING_FIRST: f64 = 10.0;

/// The numbers of the pattern, each with its "ref.": the count and the spacing.
pub(super) static PATH_NUMBERS: [Referable; 2] = [
    Referable { field: COUNT, switch: SwitchKey::of(code!("count-ref")) },
    Referable { field: SPACING, switch: SwitchKey::of(code!("spacing-ref")) },
];

/// The fixture of the tool: two circles of radius 5, about the origin and about (30, 0).
const TWO_CIRCLES: &str = "two-circles-in-sketch";

/// Where a circle of the fixture is clicked, from its centre: its rim at 200 deg, clear of the badges of its ties
/// (they stand from 0 to 90 deg) and of the points of its quarters.
const RIM: Point2 = Point2 { x: -4.698_463_103_929_542, y: -1.710_100_716_628_343_5 };

/// A click once something is copied: a curve clicked without Shift is the path ([`path_curves`]), in place of the
/// path held; `None` for the click to go into what is copied, as the mirror takes what it reflects before its axis.
pub(super) fn hit(state: &ToolState, pick: &Pick, sketch: &SketchRec) -> Option<HitAnswer> {
    if pick.modifiers.adds() || state.values(&SOURCE).is_empty() {
        return None;
    }
    let curve = curve_at(pick, sketch).as_ref().and_then(curve_of)?;
    let path = path_curves(sketch, curve, &curves(state.values(&SOURCE)))
        .into_iter()
        .map(|c| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(c)))))
        .collect();
    let mut next = state.clone();
    next.slots.insert(PATH, SlotFill::of(path));
    Some(HitAnswer::Replace(Box::new(next)))
}

/// THE PATH A CURVE CLICKED NAMES: the curve and every curve joined end to end with it, through the ends where two
/// curves meet and no further than where three do, the curves copied left out - a source touching its path is no part
/// of it. The curve copied itself, clicked again, is its own path.
fn path_curves(sketch: &SketchRec, clicked: Id<EntityRec>, copied: &[Id<EntityRec>]) -> Vec<Id<EntityRec>> {
    let kept = |c: &Id<EntityRec>| *c == clicked || !copied.contains(c);
    let mut path = Vec::new();
    let mut next = vec![clicked];
    while let Some(curve) = next.pop() {
        if path.contains(&curve) {
            continue;
        }
        path.push(curve);
        let Some(ends) = ends_of(sketch, curve) else { continue };
        for end in [ends.start, ends.end] {
            let met: Vec<Id<EntityRec>> =
                qymcad_ops::curves_ending_at(sketch, end).into_iter().filter(|c| kept(c)).collect();
            if met.len() == 2 {
                next.extend(met.into_iter().filter(|c| !path.contains(c)));
            }
        }
    }
    path
}

/// The layout the box holds, or what it waits for: the path first.
pub(super) fn layout(state: &ToolState) -> Result<PathLayout, Wanted> {
    let path: Vec<Id<EntityRec>> = state.values(&PATH).iter().filter_map(curve_of).collect();
    if path.is_empty() {
        return Err(Wanted::Slot(PATH));
    }
    let fill = fill_of(state);
    // the spacing is read only one spacing apart: over the whole path its field is hidden and nought stands for it
    let spacing = match fill {
        PathFill::Spacing => value(state, &SPACING)?,
        PathFill::Whole => state.input(&SPACING).cloned().unwrap_or(ValueInput::Literal(0.0)),
    };
    Ok(PathLayout { path, count: value(state, &COUNT)?, spacing, fill, turn: turn_of(state), way: way_of(state) })
}

/// How the box spreads the copies.
fn fill_of(state: &ToolState) -> PathFill {
    match state.choice(&FILL) {
        Some(choice) if *choice == BY_SPACING => PathFill::Spacing,
        Some(_) | None => PathFill::Whole,
    }
}

/// Whether the box turns the copies with the path.
fn turn_of(state: &ToolState) -> PathTurn {
    match state.lit(&TURN) {
        Lit::On => PathTurn::AlongPath,
        Lit::Off => PathTurn::Kept,
    }
}

/// Which way the box runs the copies.
fn way_of(state: &ToolState) -> RowWay {
    match state.lit(&FLIP) {
        Lit::On => RowWay::Against,
        Lit::Off => RowWay::Along,
    }
}

/// The hint of a new pattern along a path: what to copy, then the path.
pub(super) fn hint(state: &ToolState) -> Key {
    if state.values(&SOURCE).is_empty() { key!("msg-path-array-sketch") } else { key!("sk-path-pick") }
}

/// A fresh take runs along its path: "Flip" names a way of one path, and a way kept from the last path would turn
/// the next one round unseen.
pub(super) fn fresh(mut state: ToolState) -> ToolState {
    state.switches.insert(FLIP, Lit::Off);
    state
}

/// A pattern along a path reopened: its path, how it spreads, turns and runs read back into the box.
pub(super) fn reopen_into(path: &PathPattern, sketch: &SketchRec, state: &mut ToolState) {
    let curves = path.path.iter().filter(|c| sketch.entities.contains(**c));
    let curves = curves.map(|c| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(*c))))).collect();
    state.slots.insert(PATH, SlotFill::of(curves));
    let fill = match path.fill {
        PathFill::Spacing => BY_SPACING,
        PathFill::Whole => WHOLE,
    };
    state.modes.insert(FILL, fill);
    let turn = match path.turn {
        PathTurn::AlongPath => Lit::On,
        PathTurn::Kept => Lit::Off,
    };
    state.switches.insert(TURN, turn);
    let flip = match path.way {
        RowWay::Along => Lit::Off,
        RowWay::Against => Lit::On,
    };
    state.switches.insert(FLIP, flip);
}

/// A tick of the box.
fn tick(key: SwitchKey, word: Key, default: Lit) -> SwitchSpec {
    SwitchSpec {
        look: SwitchLook::Tick,
        key,
        word: MessageKey::Builtin(word),
        default,
        shown: Shown::Always,
        hint: None,
    }
}

/// A row of the box holding one option.
fn option_row(option: BoxOption) -> BoxRow {
    BoxRow { caption: None, cells: Vec::new() }.option(option)
}

/// The pattern along a path: what is copied, the path, the count and the spacing or the whole path. It reopens
/// patterns along a path.
pub(super) fn path_tool() -> Result<Built, KitFault> {
    let mut spec = pattern_spec(SketchTool::PatternPath)?;
    let path_shape = SlotShape { takes: Takes::Many { max: None }, need: Need::Required, before: TakesBefore::Never };
    let path_wants = sheet_wants(&[SketchKind::Curve], EmptySheet::Refused);
    spec.slots.push(slot(PATH, key!("sk-path-pick"), path_wants, path_shape));
    spec.modes = vec![ModeGroup {
        place: GroupPlace::Row,
        key: FILL,
        caption: None,
        choices: vec![
            choice(&WHOLE, MessageKey::Builtin(key!("sk-path-fill-whole"))),
            choice(&BY_SPACING, MessageKey::Builtin(key!("sk-path-fill-spacing"))),
        ],
        default: WHOLE,
        shown: Shown::Always,
    }];
    let by_spacing = Shown::When(Condition::Mode(ModeIs { group: FILL, choice: BY_SPACING }));
    spec.fields = vec![
        count_field(),
        number(SPACING, key!("sk-path-fill-spacing"), PatternField::Spacing, SPACING_FIRST, by_spacing),
    ];
    spec.switches = vec![tick(TURN, key!("sk-path-turn"), Lit::On), tick(FLIP, key!("cmd-flip"), Lit::Off)];
    spec.switches.extend(number_switches(&PATH_NUMBERS));
    let [count, spacing] = &PATH_NUMBERS;
    let rows = vec![
        option_row(BoxOption::Mode(FILL)),
        count.row(),
        spacing.row(),
        option_row(BoxOption::Switch(TURN)),
        option_row(BoxOption::Switch(FLIP)),
    ];
    spec.layout = BoxLayout { sections: vec![BoxSection::plain(rows)], foot: Vec::new() };
    spec.reopens = vec![Reopens::SketchItem(SketchReopen::PathPattern)];
    // the circle about (30, 0) copied three times round the circle about the origin, the path, over its whole length:
    // two copies more
    let laid = Counted { points: 4, lines: 0, arcs: 0, circles: 4, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture(TWO_CIRCLES)?, key!("g-sketch-array"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 30.0 + RIM.x, y: RIM.y }), Aim::Sheet(RIM)];
    contract.wrong = vec![missed_at(Point2 { x: -40.0, y: -40.0 })];
    contract.typical = cases(&spec, &laid);
    let spaced = ModeIs { group: FILL, choice: BY_SPACING };
    contract.modes = vec![ModeCase { mode: spaced, outcome: ModeOutcome::Builds(laid.clone()) }];
    contract.skips = vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }];
    let five = Counted { points: 5, lines: 0, arcs: 0, circles: 5, ..Counted::default() }.outcome();
    contract.reopened = vec![FieldCase { field: COUNT, typical: 4.0, outcome: five }];
    contract.result = laid;
    Ok(built(Pattern { spec, layout: Layout::Path }, contract))
}
