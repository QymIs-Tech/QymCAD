//! The patterns of curves in a sketch: a row (or, with the second direction switched on, a grid of rows) of copies,
//! copies turned about a centre, or copies along a path. What is copied is picked or selected first; a circular pattern
//! then takes its centre by a click or a point selected before, a pattern along a path its path by a click ([`path`]);
//! the counts, spacings and angles stand in the box, the second direction's only while it is on, the preview is live,
//! Enter lays the pattern. The pattern stays one record of the sketch, no node of the timeline, and a double click on
//! any copy reopens it with its values in the tool of its own layout. Each tool opens on the numbers its last use left,
//! each its own. The one job owned here: the pattern tools, their specs, hooks, reopen and contracts.

mod path;
use qymcad_doc::{
    AnyId, EntityKind, EntityRec, Id, ItemRef, PatternField, PatternKind, Refusal, RowDirection, RowFrom, RowWay,
    SketchItemKind, SketchRec,
};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{LinearLayout, PatternLayout, PatternRowBy, RowDirectionBy, SketchOp, SketchPattern};
use qymcad_phrase::{Key, MessageKey, Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_select::Picked;
use qymcad_tool::{
    AfterApply, Aim, Back, BoxCancel, BoxLayout, BoxOption, BoxPlace, BoxRow, BoxSection, ChoiceKey, Condition,
    ContractPoint, Draft, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSpec, Flow, FrameHooks,
    GroupPlace, HitAnswer, Lit, ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, NameReach, Need, OpField, Opens,
    Outcome, PatternDirection, Pick, PreviewKind, RefusalKind, Remember, ReopenTarget, Reopens, SheetPoint, Shown,
    SketchReopen, Skip, SkipWhy, SlotFill, SlotKey, SlotPut, SlotSpec, SlotValue, SwitchCase, SwitchIs, SwitchKey,
    SwitchSpec, Takes, TakesBefore, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, code, pattern_directions, usual,
};

use super::kit::{
    Built, EditHooks, FieldPlace, Reopened, SlotShape, adds, base_contract, base_spec, built, curve_at, edited_pattern,
    field, kept, lone_held, lone_point_at, named, place_of, reopened_pattern, sketch_draft, slot, source_values, value,
};
use crate::common::{
    Counted, EmptySheet, Referable, curve_of, fixture, lock_switched, missed_at, sheet_point, sheet_wants, told,
    whole_figures,
};
use crate::names::SketchTool;
use qymcad_tool::kit::{KitFault, choice};

/// What is copied.
const SOURCE: SlotKey = SlotKey::of(code!("source"));
/// The centre a circular pattern turns about.
const CENTRE: SlotKey = SlotKey::of(code!("centre"));
/// How many, the source counted: along the first direction, or around.
const COUNT: FieldKey = FieldKey::of(code!("count"));
/// The distance between copies along the first direction.
const SPACING: FieldKey = FieldKey::of(code!("spacing"));
/// The angle of the first direction from what it is measured from.
const ANGLE: FieldKey = FieldKey::of(code!("angle"));
/// Whether a linear pattern lays rows along a second direction too: a grid.
const SECOND: SwitchKey = SwitchKey::of(code!("second-direction"));
/// How many along the second direction.
const SECOND_COUNT: FieldKey = FieldKey::of(code!("second-count"));
/// The distance between copies along the second direction.
const SECOND_SPACING: FieldKey = FieldKey::of(code!("second-spacing"));
/// The angle of the second direction from what it is measured from.
const SECOND_ANGLE: FieldKey = FieldKey::of(code!("second-angle"));
/// The angle the copies spread over.
const TOTAL: FieldKey = FieldKey::of(code!("total-angle"));

/// The choice of a direction measured from the sketch's X axis.
const FROM_X: ChoiceKey = ChoiceKey::of(code!("x"));
/// The choice of a direction measured from the sketch's Y axis.
const FROM_Y: ChoiceKey = ChoiceKey::of(code!("y"));
/// The choice of a direction measured from a line of the sketch, picked in it.
const FROM_LINE: ChoiceKey = ChoiceKey::of(code!("line"));

/// The numbers of a linear pattern, each with its "ref.": the count, the spacing and the angle of both directions.
static LINEAR_NUMBERS: [Referable; 6] = [
    Referable { field: COUNT, switch: SwitchKey::of(code!("count-ref")) },
    Referable { field: SPACING, switch: SwitchKey::of(code!("spacing-ref")) },
    Referable { field: ANGLE, switch: SwitchKey::of(code!("angle-ref")) },
    Referable { field: SECOND_COUNT, switch: SwitchKey::of(code!("second-count-ref")) },
    Referable { field: SECOND_SPACING, switch: SwitchKey::of(code!("second-spacing-ref")) },
    Referable { field: SECOND_ANGLE, switch: SwitchKey::of(code!("second-angle-ref")) },
];

/// What one direction of a linear pattern is written with besides its numbers: what its angle is measured from, the
/// line it is measured from when that is a line, and the switch that runs it the other way.
struct RowKeys {
    /// The mode of what it is measured from: the X axis, the Y axis or a line.
    from: ModeKey,
    /// The line it is measured from.
    line: SlotKey,
    /// Runs it against its direction.
    flip: SwitchKey,
    /// Its count.
    count: FieldKey,
    /// Its spacing.
    spacing: FieldKey,
    /// Its angle.
    angle: FieldKey,
    /// The switch that puts it in use; `None` for the first, always in use.
    on: Option<SwitchKey>,
}

impl RowKeys {
    /// Whether the direction is in use.
    fn used(&self, state: &ToolState) -> bool {
        self.on.as_ref().is_none_or(|on| state.lit(on) == Lit::On)
    }
}

/// The first direction.
const FIRST_ROW: RowKeys = RowKeys {
    from: ModeKey::of(code!("from")),
    line: SlotKey::of(code!("line")),
    flip: SwitchKey::of(code!("flip")),
    count: COUNT,
    spacing: SPACING,
    angle: ANGLE,
    on: None,
};

/// The second direction.
const SECOND_ROW: RowKeys = RowKeys {
    from: ModeKey::of(code!("second-from")),
    line: SlotKey::of(code!("second-line")),
    flip: SwitchKey::of(code!("second-flip")),
    count: SECOND_COUNT,
    spacing: SECOND_SPACING,
    angle: SECOND_ANGLE,
    on: Some(SECOND),
};

/// The spacing of a fresh take: 20 sketch units, along both directions.
const SPACING_FIRST: f64 = 20.0;

/// The angle of the second direction on a fresh take: square to the first, so a grid opens as rows and columns.
const SECOND_ANGLE_FIRST: f64 = 90.0;
/// The numbers of a circular pattern, each with its "ref.": the count and the angle.
static CIRCULAR_NUMBERS: [Referable; 2] = [
    Referable { field: COUNT, switch: SwitchKey::of(code!("count-ref")) },
    Referable { field: TOTAL, switch: SwitchKey::of(code!("total-angle-ref")) },
];

/// The count a second direction is switched on with: two rows, the least that makes a grid.
const SECOND_ROWS: f64 = 2.0;

/// The fixture of both patterns: a line from (10, 5) to (30, 25), picked, and an upright line from (0, -20) to
/// (0, 20).
const LINE_AND_AXIS: &str = "line-and-axis-picked";

/// The layout a pattern tool lays and reopens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    /// A row or a grid.
    Linear,
    /// About a centre.
    Circular,
    /// Along a path ([`path`]).
    Path,
}

/// A pattern tool.
struct Pattern {
    spec: ToolSpec,
    /// The layout it lays and reopens.
    layout: Layout,
}

impl Pattern {
    /// Its numbers, each with its "ref.".
    fn numbers(&self) -> &'static [Referable] {
        match self.layout {
            Layout::Linear => &LINEAR_NUMBERS,
            Layout::Circular => &CIRCULAR_NUMBERS,
            Layout::Path => &path::PATH_NUMBERS,
        }
    }
}

impl FrameHooks for Pattern {
    /// A "ref." switched on locks its number at the number it stands at.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        let numbers: Vec<&Referable> = self.numbers().iter().collect();
        lock_switched(&numbers, &self.spec, state, switch, read)
    }
}

impl EditHooks for Pattern {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The selection taken; a pattern along a path opens running along its path whatever its last use left
    /// ([`path::fresh`]).
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(&self.spec, start);
        Ok(match self.layout {
            Layout::Path => path::fresh(state),
            Layout::Linear | Layout::Circular => state,
        })
    }

    /// The first Esc lets every pick go, the next puts the tool down, as every tool steps back
    /// ([`usual::release_every_pick`]): one pick let go at a time, a pattern of ten curves took twelve presses.
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// A curve clicked goes into what is copied (Shift or not); for a circular pattern a click elsewhere, once
    /// something is copied, is the centre. A direction measured from a line waits for its line: once something is
    /// copied, a line clicked (without Shift) is that line, not one more curve copied, as the mirror takes its axis.
    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        if self.layout == Layout::Path
            && let Some(answer) = path::hit(state, pick, sketch)
        {
            return answer;
        }
        if self.layout == Layout::Linear
            && !adds(pick)
            && !state.values(&SOURCE).is_empty()
            && let Some(row) = [&FIRST_ROW, &SECOND_ROW].into_iter().find(|row| waits_for_line(row, state, sketch))
            && let Some(value) = curve_at(pick, sketch).filter(|value| line_of(value, sketch).is_some())
        {
            return HitAnswer::Fill(SlotPut { slot: row.line.clone(), value });
        }
        let copying = state.values(&SOURCE).is_empty() || adds(pick) || self.layout != Layout::Circular;
        if copying && let Some(value) = curve_at(pick, sketch).or_else(|| lone_point_at(pick, sketch)) {
            return HitAnswer::Toggle(SlotPut { slot: SOURCE, value });
        }
        match (self.layout, sheet_point(pick, sketch).map(SlotValue::Sheet)) {
            (Layout::Circular, Some(value)) if !state.values(&SOURCE).is_empty() => {
                HitAnswer::Fill(SlotPut { slot: CENTRE, value })
            }
            (Layout::Circular | Layout::Linear | Layout::Path, _) => usual::fill_by_wants(&self.spec, state, pick),
        }
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let source = whole_figures(state.values(&SOURCE), sketch);
        let points = lone_held(state.values(&SOURCE), sketch);
        if source.is_empty() && points.is_empty() {
            return Draft::Waiting(Wanted::Slot(SOURCE));
        }
        let layout = match self.layout {
            Layout::Linear => linear(state, sketch),
            Layout::Circular => match state.values(&CENTRE).first().and_then(|v| place_of(v, sketch)) {
                Some(centre) => value(state, &COUNT).and_then(|count| {
                    Ok(PatternLayout::Circular { centre, count, total_angle: value(state, &TOTAL)? })
                }),
                None => Err(Wanted::Slot(CENTRE)),
            },
            Layout::Path => path::layout(state).map(PatternLayout::Path),
        };
        let layout = match layout {
            Ok(layout) => layout,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let pattern = edited_pattern(state);
        sketch_draft(SketchOp::Pattern(SketchPattern { sketch: sketch.id, pattern, source, points, layout }))
    }

    /// The hint on the plate, the words the released status line held from the take: what a new pattern of this
    /// layout asks for, or that a pattern reopened is edited.
    fn says(&self, state: &ToolState, _sketch: &SketchRec) -> Vec<Notice> {
        let hint = match (edited_pattern(state), self.layout) {
            (Some(_), _) => key!("sk-array-edit-hint"),
            (None, Layout::Linear) => key!("msg-lin-array-sketch"),
            (None, Layout::Circular) => key!("msg-circ-array-sketch"),
            (None, Layout::Path) => path::hint(state),
        };
        vec![told(Phrase::new(hint))]
    }

    /// A pattern laid says it is made, a pattern reopened that it is updated.
    fn done(&self, state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        let words = if edited_pattern(state).is_some() { key!("g-array-updated") } else { key!("g-array-created") };
        Some(told(Phrase::new(words)))
    }

    /// Esc or Cancel lets the pattern go in words.
    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    fn cancelled(&self) -> Option<Notice> {
        Some(told(Phrase::new(key!("in-array-cancelled"))))
    }

    /// Cancel puts the pattern down at once, saying so, as the released pattern's Cancel did; Esc steps back a pick.
    fn box_cancel(&self) -> BoxCancel {
        BoxCancel::Cancelled
    }

    /// A pattern of this tool's layout reopened by its record or by any copy it laid: its values read back, what it
    /// copies into the slot, the second direction of a grid switched on, the centre of a circular one into its slot.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let gone = || Refusal::gone(target.record());
        let Reopened { sketch, pattern: found } = reopened_pattern(target, read)?;
        let mut state =
            usual::reopen_from_values(&self.spec, &ReopenTarget::SketchItem(AnyId::Pattern(found.id)), &read.doc)?;
        state.slots.insert(SOURCE, SlotFill::of(source_values(found, sketch)));
        for number in self.numbers() {
            let _mode = number.read_item(&self.spec, read, &mut state);
        }
        match (&found.kind, self.layout) {
            (PatternKind::Linear(linear), Layout::Linear) => {
                let second = if linear.second.is_some() { Lit::On } else { Lit::Off };
                state.switches.insert(SECOND, second);
                reopen_row(&FIRST_ROW, &linear.first.direction, &mut state, sketch);
                if let Some(row) = &linear.second {
                    reopen_row(&SECOND_ROW, &row.direction, &mut state, sketch);
                }
            }
            (PatternKind::Circular(circular), Layout::Circular) => {
                let centre = SlotValue::Sheet(SheetPoint { sketch: sketch.id, at: circular.centre, on: None });
                state.slots.insert(CENTRE, SlotFill::of(vec![centre]));
            }
            (PatternKind::Path(along), Layout::Path) => path::reopen_into(along, sketch, &mut state),
            // the registry hands a pattern only to the tool of its own layout; another is no record of this tool
            (PatternKind::Linear(_), Layout::Circular | Layout::Path)
            | (PatternKind::Circular(_), Layout::Linear | Layout::Path)
            | (PatternKind::Path(_), Layout::Linear | Layout::Circular)
            | (PatternKind::Mirror(_), Layout::Linear | Layout::Circular | Layout::Path) => {
                return Err(gone());
            }
        }
        Ok(state)
    }
}

/// What a direction is measured from and its way read back into the box of a pattern reopened; a line no longer a
/// line of the sketch is not put back, so the direction waits for a line again.
fn reopen_row(row: &RowKeys, direction: &RowDirection, state: &mut ToolState, sketch: &SketchRec) {
    let choice = match direction.from {
        RowFrom::AxisX => FROM_X,
        RowFrom::AxisY => FROM_Y,
        RowFrom::Line(line) => {
            let value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(line))));
            if line_of(&value, sketch).is_some() {
                state.slots.insert(row.line.clone(), SlotFill::of(vec![value]));
            }
            FROM_LINE
        }
    };
    state.modes.insert(row.from.clone(), choice);
    let flip = match direction.way {
        RowWay::Along => Lit::Off,
        RowWay::Against => Lit::On,
    };
    state.switches.insert(row.flip.clone(), flip);
}

/// The layout of a row, or of a grid when the second direction is on.
fn linear(state: &ToolState, sketch: &SketchRec) -> Result<PatternLayout, Wanted> {
    let first = row_by(&FIRST_ROW, state, sketch)?;
    let second = match state.lit(&SECOND) {
        Lit::On => Some(row_by(&SECOND_ROW, state, sketch)?),
        Lit::Off => None,
    };
    Ok(PatternLayout::Linear(Box::new(LinearLayout { first, second })))
}

/// One direction as the box holds it: its numbers, what it is measured from, and its way.
fn row_by(row: &RowKeys, state: &ToolState, sketch: &SketchRec) -> Result<PatternRowBy, Wanted> {
    let from = match state.choice(&row.from) {
        Some(choice) if *choice == FROM_LINE => {
            let line = state.values(&row.line).iter().find_map(|value| line_of(value, sketch));
            RowFrom::Line(line.ok_or(Wanted::Slot(row.line.clone()))?)
        }
        Some(choice) if *choice == FROM_Y => RowFrom::AxisY,
        Some(_) | None => RowFrom::AxisX,
    };
    let way = match state.lit(&row.flip) {
        Lit::On => RowWay::Against,
        Lit::Off => RowWay::Along,
    };
    Ok(PatternRowBy {
        count: value(state, &row.count)?,
        spacing: value(state, &row.spacing)?,
        direction: RowDirectionBy { from, angle: value(state, &row.angle)?, way },
    })
}

/// The line of the sketch a value names, when it names a straight line.
fn line_of(value: &SlotValue, sketch: &SketchRec) -> Option<Id<EntityRec>> {
    curve_of(value).filter(|curve| matches!(sketch.entities.get(*curve).map(|e| &e.kind), Some(EntityKind::Line(_))))
}

/// Whether a direction is used and measured from a line it does not hold yet.
fn waits_for_line(row: &RowKeys, state: &ToolState, sketch: &SketchRec) -> bool {
    let holds_a_line = state.values(&row.line).iter().any(|value| line_of(value, sketch).is_some());
    row.used(state) && state.choice(&row.from) == Some(&FROM_LINE) && !holds_a_line
}

/// A number of a pattern, in the box: `first` on the first take, then what the last take of the tool left, as the
/// released pattern kept its counts and steps in the settings of the tool.
fn number(key: FieldKey, caption: Key, of: PatternField, first: f64, shown: Shown) -> FieldSpec {
    let value = OpField::SketchItem(SketchItemKind::Pattern(of));
    // each number its "Driver" and name, as every value of a released box had them, laid or not yet laid
    // (`item_field_name`: the name cells stood before the item was laid)
    named(field(key, caption, value, kept(first), FieldPlace { anchor: FieldAnchor::InBox, shown }), NameReach::Number)
}

/// The spec both pattern tools start from: what is copied, Enter lays it, the tool is put down. The copies are laid in
/// the document through a gesture of the session as the counts and steps are typed, so the pattern is seen where it
/// will stand before Enter, and Esc takes it back.
fn pattern_spec(tool: SketchTool) -> Result<ToolSpec, KitFault> {
    let mut spec = base_spec(tool)?;
    spec.flow = Flow::Command;
    spec.preview = PreviewKind::Gesture;
    spec.ends = Ends::ApplyCancel;
    spec.after_apply = AfterApply::PutDown;
    spec.box_place = BoxPlace::ByPicks;
    spec.remembers = Remember::ModesAndFields;
    // Enter with nothing to copy is refused in the released words of `confirm_pattern`
    let source = slot(
        SOURCE,
        key!("g-select-for-array"),
        sheet_wants(&[SketchKind::Curve], EmptySheet::Refused),
        SlotShape::MANY_SELECTED,
    );
    spec.slots = vec![source];
    Ok(spec)
}

/// The count both layouts have: three, the source counted.
fn count_field() -> FieldSpec {
    number(COUNT, key!("cmd-copies"), PatternField::Count, 3.0, Shown::Always)
}

/// The cases of the typical values: each number as the box opens with it lays the pattern of the ordinary clicks
/// (every field of a pattern opens with a number of its own).
fn cases(spec: &ToolSpec, outcome: &Outcome) -> Vec<FieldCase> {
    spec.fields
        .iter()
        .filter_map(|f| match f.default {
            FieldDefault::Number(number) | FieldDefault::Kept { first: number } => {
                Some(FieldCase { field: f.key.clone(), typical: number, outcome: outcome.clone() })
            }
            FieldDefault::Setting(_) | FieldDefault::Derived => None,
        })
        .collect()
}

/// The directions of the pattern in its box ([`pattern_directions`]): what each is measured from, its copies, its
/// spacing, its angle and its way, the first open, the second folded and off until its title is pressed.
fn directions_layout() -> BoxLayout {
    let [count, spacing, angle, second_count, second_spacing, second_angle] = &LINEAR_NUMBERS;
    let direction = |opens, row: &RowKeys, numbers: [&Referable; 3]| {
        let from = BoxRow::captioned(MessageKey::Builtin(key!("box-axis"))).option(BoxOption::Mode(row.from.clone()));
        let flip = BoxRow { caption: None, cells: Vec::new() }.option(BoxOption::Switch(row.flip.clone()));
        let rows = std::iter::once(from).chain(numbers.iter().map(|number| number.row())).chain([flip]).collect();
        PatternDirection { opens, rows }
    };
    pattern_directions(vec![
        direction(Opens::Open, &FIRST_ROW, [count, spacing, angle]),
        direction(Opens::BySwitch(SECOND), &SECOND_ROW, [second_count, second_spacing, second_angle]),
    ])
}

/// What a direction is measured from, its line and its way: a mode of three choices, the line waited for while it is
/// chosen, and the switch that runs it the other way.
fn row_controls(row: &RowKeys, used: &Shown, spec: &mut ToolSpec) {
    spec.modes.push(ModeGroup {
        place: GroupPlace::Row,
        key: row.from.clone(),
        caption: None,
        choices: vec![
            choice(&FROM_X, MessageKey::Builtin(key!("dir-x"))),
            choice(&FROM_Y, MessageKey::Builtin(key!("dir-y"))),
            choice(&FROM_LINE, MessageKey::Builtin(key!("sk-pattern-along-line"))),
        ],
        default: FROM_X,
        shown: used.clone(),
    });
    let by_line = Condition::Mode(ModeIs { group: row.from.clone(), choice: FROM_LINE });
    let by_line = match used {
        Shown::When(on) => Condition::All(vec![on.clone(), by_line]),
        Shown::Always => by_line,
    };
    let line_wants = sheet_wants(&[SketchKind::Curve], EmptySheet::Refused);
    let shape = SlotShape { takes: Takes::One, need: Need::Required, before: TakesBefore::Never };
    spec.slots.push(SlotSpec {
        shown: Shown::When(by_line),
        ..slot(row.line.clone(), key!("sk-pattern-pick-line"), line_wants, shape)
    });
    spec.switches.push(SwitchSpec {
        look: qymcad_tool::SwitchLook::Tick,
        key: row.flip.clone(),
        word: MessageKey::Builtin(key!("cmd-flip")),
        default: Lit::Off,
        shown: used.clone(),
        hint: None,
    });
}

/// The "ref." of each number of `numbers`, shown while a pattern is laid and while it is edited reopened. Reported
/// behaviour: the box of a new pattern had neither drivers nor references, only the numbers.
fn number_switches(numbers: &[Referable]) -> Vec<SwitchSpec> {
    numbers.iter().map(|number| SwitchSpec { shown: Shown::Always, ..number.spec() }).collect()
}

/// The linear pattern: a row of copies, and a grid when its second direction is switched on; the second
/// direction's count and steps stand in the box only while it is on. It reopens linear patterns.
fn linear_tool() -> Result<Built, KitFault> {
    let mut spec = pattern_spec(SketchTool::PatternLinear)?;
    spec.switches = vec![SwitchSpec {
        look: qymcad_tool::SwitchLook::Tick,
        key: SECOND,
        word: MessageKey::Builtin(key!("sk-pattern-second-direction")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: None,
    }];
    spec.switches.extend(number_switches(&LINEAR_NUMBERS));
    let second_on = Shown::When(Condition::Switch(SwitchIs { key: SECOND, is: Lit::On }));
    spec.fields = vec![
        count_field(),
        number(SPACING, key!("f-pitch"), PatternField::Spacing, SPACING_FIRST, Shown::Always),
        number(ANGLE, key!("cmd-angle"), PatternField::Angle, 0.0, Shown::Always),
        number(SECOND_COUNT, key!("cmd-copies"), PatternField::SecondCount, SECOND_ROWS, second_on.clone()),
        number(SECOND_SPACING, key!("f-pitch"), PatternField::SecondSpacing, SPACING_FIRST, second_on.clone()),
        number(SECOND_ANGLE, key!("cmd-angle"), PatternField::SecondAngle, SECOND_ANGLE_FIRST, second_on.clone()),
    ];
    row_controls(&FIRST_ROW, &Shown::Always, &mut spec);
    row_controls(&SECOND_ROW, &second_on, &mut spec);
    spec.reopens = vec![Reopens::SketchItem(SketchReopen::LinearPattern)];
    spec.layout = directions_layout();
    // the picked line laid three times 20 apart along X: two lines more, four points more, beside the upright line
    let laid = Counted { points: 8, lines: 4, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture(LINE_AND_AXIS)?, key!("g-sketch-array"));
    contract.wrong = vec![missed_at(Point2 { x: -15.0, y: -15.0 })];
    // the second direction on: two rows of three, 20 apart along Y - five copies of the line, the upright line; its
    // numbers, shown only while it is on, are typical in that grid
    let grid = Counted { points: 14, lines: 7, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let of_grid = |case: &FieldCase| [SECOND_COUNT, SECOND_SPACING, SECOND_ANGLE].contains(&case.field);
    contract.typical = cases(&spec, &laid)
        .into_iter()
        .map(|case| if of_grid(&case) { FieldCase { outcome: grid.clone(), ..case } } else { case })
        .collect();
    // measured from Y the row lays as many lines, 20 up; measured from a line, Enter with none picked asks for it
    contract.modes = vec![
        ModeCase {
            mode: ModeIs { group: FIRST_ROW.from.clone(), choice: FROM_Y },
            outcome: ModeOutcome::Builds(laid.clone()),
        },
        ModeCase {
            mode: ModeIs { group: FIRST_ROW.from.clone(), choice: FROM_LINE },
            outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("sk-pattern-pick-line")))),
        },
    ];
    contract.switches = vec![SwitchCase {
        mode: None,
        switch: SwitchIs { key: SECOND, is: Lit::On },
        outcome: ModeOutcome::Builds(grid),
    }];
    contract.skips = vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }];
    contract.reopened = reopened_count();
    contract.result = laid;
    Ok(built(Pattern { spec, layout: Layout::Linear }, contract))
}

/// The count of the pattern the ordinary clicks laid, typed again on the reopened record: four, so three copies of
/// the line stand beside the source and the upright line.
fn reopened_count() -> Vec<FieldCase> {
    let four = Counted { points: 10, lines: 5, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    vec![FieldCase { field: COUNT, typical: 4.0, outcome: four }]
}

/// The circular pattern: what is copied, the centre, the count and the angle. It reopens circular patterns.
fn circular_tool() -> Result<Built, KitFault> {
    let mut spec = pattern_spec(SketchTool::PatternCircular)?;
    let centre_shape = SlotShape { takes: Takes::One, need: Need::Required, before: TakesBefore::FromSelection };
    let centre_wants = sheet_wants(&[SketchKind::Point, SketchKind::Midpoint, SketchKind::Quadrant], EmptySheet::Taken);
    spec.slots.push(slot(CENTRE, key!("opt-click-rotation-centre"), centre_wants, centre_shape));
    spec.fields = vec![count_field(), number(TOTAL, key!("cmd-angle"), PatternField::TotalAngle, 360.0, Shown::Always)];
    spec.switches = number_switches(&CIRCULAR_NUMBERS);
    spec.layout = BoxLayout {
        sections: vec![BoxSection::plain(CIRCULAR_NUMBERS.iter().map(Referable::row).collect())],
        foot: Vec::new(),
    };
    spec.reopens = vec![Reopens::SketchItem(SketchReopen::CircularPattern)];
    // the picked line laid three times about the origin, at 0, 120 and 240 deg
    let laid = Counted { points: 8, lines: 4, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let mut contract = base_contract(&spec, fixture(LINE_AND_AXIS)?, key!("g-sketch-array"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 })];
    // once what is copied is selected every click is a place of the sheet: the centre
    contract.skips.push(Skip { point: ContractPoint::WrongPicks, why: SkipWhy::TakesEveryClick });
    contract.typical = cases(&spec, &laid);
    contract.reopened = reopened_count();
    contract.result = laid;
    Ok(built(Pattern { spec, layout: Layout::Circular }, contract))
}

/// The three tools of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![linear_tool(), circular_tool(), path::path_tool()]
}
