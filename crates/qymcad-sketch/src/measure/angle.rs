//! The angle dimension, by two lines or by three points. Two lines (or a line and an axis) clicked, a third click puts
//! the label; the angle laid is the opening between them, more than 0 and less than 180 deg, each line run outwards
//! from where they cross. Two lines that run the same way have no angle and the second is refused in words; the same
//! line clicked again is taken for nothing, the tool waiting for another. By three points, the end of the first side,
//! the vertex and the end of the second side are clicked in that order, and the angle at the vertex goes round it,
//! more than 0 and less than 360 deg; a point clicked twice is taken for nothing.

use qymcad_doc::{ConstraintKind, DimensionKind, Id, Refusal, SketchPointRec};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Key, MessageKey, Phrase, key};
use qymcad_pick::SketchKind;
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxPlace, ChoiceKey, Condition, ContractPoint, Derived, Draft, Editing, EditingKind,
    Ends, FieldCase, FieldKey, Flow, Follow, HitAnswer, Lit, Made, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey,
    ModeOutcome, Need, OpKind, Pick, PressAnswer, PressKey, PreviewKind, ProductKind, RefusalKind, Remember,
    ReopenTarget, Reset, Shown, Skip, SkipWhy, SlotKey, SlotSpec, SwitchCase, SwitchIs, SwitchKey, Takes, TakesBefore,
    Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WrongAim, usual,
};

use super::geometry::{Sides, outward};
use super::shared::{Held, Sheet, Straight, builtin};
use super::steps::{self, Standing};
use super::value::{
    Laid, Measuring, ValueKeys, as_a_dimension, dimension_draft, measured_default, new_only, put_into,
    reference_layout, reference_switch, value_field,
};
use crate::commands::head;
use crate::common::reopens_no_record;
use crate::common::{
    BUDGET, Counted, EmptySheet, fixture, named, pick_not_taken, place_in, sheet_wants, start_in_sketch, tool_id,
};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The names of the angle tool's spec.
struct Names {
    by: ModeKey,
    lines: ChoiceKey,
    points: ChoiceKey,
    first: SlotKey,
    second: SlotKey,
    from: SlotKey,
    vertex: SlotKey,
    to: SlotKey,
    place: SlotKey,
    value: FieldKey,
    turn: FieldKey,
    reference: SwitchKey,
}

impl Names {
    fn new() -> Result<Names, KitFault> {
        Ok(Names {
            by: named("by", ModeKey::new)?,
            lines: named("lines", ChoiceKey::new)?,
            points: named("points", ChoiceKey::new)?,
            first: named("first", SlotKey::new)?,
            second: named("second", SlotKey::new)?,
            from: named("from", SlotKey::new)?,
            vertex: named("vertex", SlotKey::new)?,
            to: named("to", SlotKey::new)?,
            place: named("place", SlotKey::new)?,
            value: named("value", FieldKey::new)?,
            turn: named("turn", FieldKey::new)?,
            reference: named("reference", SwitchKey::new)?,
        })
    }

    /// The mode group set to `choice`.
    fn mode(&self, choice: &ChoiceKey) -> ModeIs {
        ModeIs { group: self.by.clone(), choice: choice.clone() }
    }
}

/// How the angle is given.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    /// Two lines: their opening.
    Lines,
    /// Three points: the end of a side, the vertex, the end of the other side.
    Points,
}

/// The angle tool.
pub(super) struct AngleTool {
    spec: ToolSpec,
    names: Names,
}

impl AngleTool {
    fn new() -> Result<AngleTool, KitFault> {
        let names = Names::new()?;
        let in_mode = |choice: &ChoiceKey| Condition::Mode(names.mode(choice));
        let new_in = |choice: &ChoiceKey| {
            Shown::When(Condition::All(vec![Condition::Editing(EditingKind::New), in_mode(choice)]))
        };
        let slot = |key: &SlotKey, ask: Key, kinds: &[SketchKind], shown: Shown| SlotSpec {
            key: key.clone(),
            ask: builtin(ask),
            readout: builtin(key!("opt-selected-n")),
            wants: sheet_wants(kinds, EmptySheet::Refused),
            rows: Vec::new(),
            takes: Takes::One,
            need: Need::Required,
            before: TakesBefore::FromSelection,
            reset: Reset::Never,
            shown,
            picks: Shown::Always,
        };
        let lines = [SketchKind::Curve, SketchKind::Axis];
        let points = [SketchKind::Point];
        let laid_in = |last: &SlotKey| {
            Condition::All(vec![Condition::Editing(EditingKind::New), Condition::Filled(last.clone())])
        };
        let field_in = |key: &FieldKey, kind, at: &SlotKey, choice: &ChoiceKey| {
            let mut field = value_field(key.clone(), kind, at.clone());
            field.shown = Shown::When(Condition::All(vec![in_mode(choice), Condition::Filled(names.place.clone())]));
            field
        };
        let spec = ToolSpec {
            id: tool_id(SketchTool::DimAngle)?,
            head: head(SketchTool::DimAngle)?,
            flow: Flow::Command,
            modes: vec![ModeGroup {
                place: GroupPlace::Row,
                key: names.by.clone(),
                caption: None,
                choices: vec![
                    ModeChoice {
                        key: names.lines.clone(),
                        word: builtin(key!("sk-angle-two-lines")),
                        icon: None,
                        hint: None,
                    },
                    ModeChoice {
                        key: names.points.clone(),
                        word: builtin(key!("opt-rect-3pt")),
                        icon: None,
                        hint: None,
                    },
                ],
                default: names.lines.clone(),
                shown: new_only(),
            }],
            switches: vec![reference_switch(names.reference.clone())],
            presses: Vec::new(),
            slots: vec![
                slot(&names.first, key!("sk-angle-hint"), &lines, new_in(&names.lines)),
                slot(&names.second, key!("sk-line1-picked"), &lines, new_in(&names.lines)),
                slot(&names.from, key!("sk-angle-hint"), &points, new_in(&names.points)),
                slot(&names.vertex, key!("sk-angle-pick-vertex"), &points, new_in(&names.points)),
                slot(&names.to, key!("sk-angle-pick-end"), &points, new_in(&names.points)),
                SlotSpec {
                    key: names.place.clone(),
                    ask: builtin(key!("sk-dim-placed")),
                    readout: builtin(key!("opt-selected-n")),
                    wants: sheet_wants(&[], EmptySheet::Taken),
                    rows: Vec::new(),
                    takes: Takes::One,
                    need: Need::Optional,
                    before: TakesBefore::Never,
                    reset: Reset::Never,
                    shown: Shown::When(Condition::Any(vec![laid_in(&names.second), laid_in(&names.to)])),
                    picks: Shown::Always,
                },
            ],
            fields: vec![
                field_in(&names.value, DimensionKind::AngleLines, &names.place, &names.lines),
                field_in(&names.turn, DimensionKind::Angle, &names.place, &names.points),
            ],
            handles: Vec::new(),
            ends: Ends::ByBox,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            // beside the label put: the value shows once it is put, as the released box of an angle opened after the
            // click that put its label ([`super::value::after_label`])
            box_place: BoxPlace::BySlot(names.place.clone()),
            // the dimension laid in the pending revision while its value is typed, the geometry following it, the
            // head kept until Enter
            preview: PreviewKind::Gesture,
            layout: reference_layout(&[&names.value, &names.turn], &names.reference),
        };
        Ok(AngleTool { spec, names })
    }

    /// How the mode says the angle is given.
    fn by(&self, state: &ToolState) -> By {
        if state.choice(&self.names.by) == Some(&self.names.points) { By::Points } else { By::Lines }
    }

    /// The value field of the mode.
    fn field(&self, state: &ToolState) -> &FieldKey {
        match self.by(state) {
            By::Lines => &self.names.value,
            By::Points => &self.names.turn,
        }
    }

    /// What the released tool said of the picks it held, in place of the hint of its take (`dim_click_inner`): the
    /// dimension placed once its label is put; by two lines, that the first is picked, then the label to put (or that
    /// the angle stands as a reference); by three points, the angle added (or that it stands as a reference).
    fn step_words(&self, state: &ToolState, standing: Standing, number: Option<f64>) -> Option<Phrase> {
        if state.editing != Editing::New {
            return None;
        }
        if self.spec.field(self.field(state)).is_some_and(|field| field.shown.holds(state)) {
            return Some(Phrase::new(key!("sk-dim-placed")));
        }
        let filled = |slot: &SlotKey| !state.values(slot).is_empty();
        match (self.by(state), standing) {
            (By::Lines, _) if filled(&self.names.second) => Some(Phrase::new(steps::between(standing))),
            (By::Lines, _) if filled(&self.names.first) => Some(Phrase::new(key!("sk-line1-picked"))),
            (By::Points, _) if !filled(&self.names.to) => None,
            (By::Points, Standing::Held) => Some(Phrase::new(key!("sk-driven-angle"))),
            (By::Points, Standing::Driving) => Some(Phrase::new(key!("sk-angle-added")).with("a", Arg::Angle(number?))),
            (By::Lines, _) => None,
        }
    }

    /// The angle the picks make, or what it still waits for.
    fn laid(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Laid, Wanted> {
        let waits = |slot: &SlotKey| Wanted::Slot(slot.clone());
        let sheet = Sheet::open(read).ok_or_else(|| waits(&self.names.first))?;
        let kind = match self.by(state) {
            By::Lines => {
                let first = straight(state, sheet, &self.names.first).ok_or_else(|| waits(&self.names.first))?;
                let second = straight(state, sheet, &self.names.second).ok_or_else(|| waits(&self.names.second))?;
                let sides = outward(sheet, Sides { first: first.line, second: second.line })
                    .ok_or_else(|| waits(&self.names.second))?;
                ConstraintKind::AngleLines { first: sides.first, second: sides.second }
            }
            By::Points => {
                let from = point(state, sheet, &self.names.from).ok_or_else(|| waits(&self.names.from))?;
                let vertex = point(state, sheet, &self.names.vertex).ok_or_else(|| waits(&self.names.vertex))?;
                let to = point(state, sheet, &self.names.to).ok_or_else(|| waits(&self.names.to))?;
                ConstraintKind::Angle { from, vertex, to }
            }
        };
        Ok(Laid { kind, place: place_in(state, &self.names.place) })
    }

    /// What a pick of a point for the three-point angle answers: a point already picked is taken for nothing.
    fn point_hit(&self, state: &ToolState, sheet: Sheet<'_>, answer: HitAnswer) -> HitAnswer {
        let slots = [&self.names.from, &self.names.vertex, &self.names.to];
        let Some(value) = slots.iter().find_map(|slot| put_into(&answer, slot)) else { return answer };
        let Some(Held::Point(picked)) = sheet.held(value) else { return HitAnswer::Refuse(pick_not_taken()) };
        let again = slots.iter().filter_map(|slot| point(state, sheet, slot)).any(|p| p == picked);
        if again { HitAnswer::Pass } else { answer }
    }

    /// What a pick of a line answers: a line that runs the same way as the first is refused, the first again is taken
    /// for nothing.
    fn line_hit(&self, state: &ToolState, sheet: Sheet<'_>, answer: HitAnswer) -> HitAnswer {
        let picked = put_into(&answer, &self.names.first).or_else(|| put_into(&answer, &self.names.second));
        let Some(value) = picked else { return answer };
        let Some(line) = sheet.held(value).and_then(straight_of) else { return HitAnswer::Refuse(pick_not_taken()) };
        if put_into(&answer, &self.names.second).is_none() {
            return answer;
        }
        let Some(first) = straight(state, sheet, &self.names.first) else { return answer };
        if first.line == line.line {
            return HitAnswer::Pass;
        }
        if outward(sheet, Sides { first: first.line, second: line.line }).is_none() {
            return HitAnswer::Refuse(pick_not_taken());
        }
        answer
    }
}

/// The straight a slot holds.
fn straight(state: &ToolState, sheet: Sheet<'_>, slot: &SlotKey) -> Option<Straight> {
    straight_of(sheet.held(state.values(slot).first()?)?)
}

/// The point of the sketch a slot holds.
fn point(state: &ToolState, sheet: Sheet<'_>, slot: &SlotKey) -> Option<Id<SketchPointRec>> {
    match sheet.held(state.values(slot).first()?)? {
        Held::Point(point) => Some(point),
        Held::Straight(_) | Held::Round(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The straight a pick is, when it is one.
fn straight_of(held: Held) -> Option<Straight> {
    match held {
        Held::Straight(straight) => Some(straight),
        Held::Point(_) | Held::Round(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

impl Tool for AngleTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        start_in_sketch(&self.spec, start, read)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let Some(sheet) = Sheet::open(read) else { return answer };
        match self.by(state) {
            By::Lines => self.line_hit(state, sheet, answer),
            By::Points => self.point_hit(state, sheet, answer),
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let laid = self.laid(state, read).ok();
        // the released tool said `sk-angle-conflict` of an angle by three points that argued, `sk-dim-conflict` of
        // one between two lines (`make_between_dim`)
        let conflict = match self.by(state) {
            By::Points => key!("sk-angle-conflict"),
            By::Lines => key!("sk-dim-conflict"),
        };
        let measuring = Measuring { value: self.field(state), laid: laid.as_ref(), conflict: Some(conflict) };
        let mut derived = measured_default(read, state, measuring);
        let number = steps::offered_number(&derived, self.field(state));
        let step = self.step_words(state, Standing::of(&derived), number);
        derived.says = steps::plate(step, state, key!("opt-dim-hint"), std::mem::take(&mut derived.says));
        as_a_dimension(derived)
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let keys = ValueKeys {
            spec: &self.spec,
            value: self.field(state),
            reference: &self.names.reference,
            round: None,
            gap: None,
        };
        dimension_draft(state, read, &keys, self.laid(state, read))
    }

    /// Every pick let go at once, as the released tool restored the sketch in one Esc (see the dimension tool).
    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        // an angle is reopened by the dimension tool, which reopens every dimension: the spec reopens nothing
        reopens_no_record(target)
    }
}

/// The angle tool and its contract: the two lines of the fixture from the origin (along X and at 45 deg) clicked, the
/// label put between them, 45 typed: the lines stay, the angle is one more constraint. Laid as a reference it is one
/// more constraint too. By three points the clicks on the middles of the lines take no point and are refused; the
/// field of the three-point angle shows in that mode only, and is typed where three points are clicked.
pub(super) fn dim_angle() -> Result<super::Built, KitFault> {
    let tool = AngleTool::new()?;
    let angle = Counted { points: 3, lines: 2, constraints: Some(4), ..Counted::default() }.outcome();
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        // by three points the end of the line along X, the origin and the end of the line at 45 deg are clicked, the
        // label put between them: the field of the turn shows there and its values are typed there
        fixtures: vec![qymcad_tool::FixtureCase {
            fixture: fixture("two-lines-in-sketch")?,
            picks: vec![
                Aim::Sheet(Point2 { x: 30.0, y: 0.0 }),
                Aim::Sheet(Point2 { x: 0.0, y: 0.0 }),
                Aim::Sheet(Point2 { x: 14.14, y: 14.14 }),
                Aim::Sheet(Point2 { x: 12.0, y: 5.0 }),
            ],
            outcome: ModeOutcome::Builds(angle.clone()),
            mode: Some(tool.names.mode(&tool.names.points)),
            setup: qymcad_tool::FixtureSetup { sweeps: vec![tool.names.turn.clone()], ..Default::default() },
        }],
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: vec![SwitchCase {
            mode: None,
            switch: SwitchIs { key: tool.names.reference.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(angle.clone()),
        }],
        tool: tool.spec.id.clone(),
        fixture: fixture("two-lines-in-sketch")?,
        picks: vec![
            Aim::Sheet(Point2 { x: 20.0, y: 0.0 }),
            Aim::Sheet(Point2 { x: 14.14, y: 14.14 }),
            Aim::Sheet(Point2 { x: 12.0, y: 5.0 }),
        ],
        wrong: vec![WrongAim { aim: Aim::Sheet(Point2 { x: 50.0, y: -50.0 }), refused: RefusalKind::Missed }],
        typical: vec![FieldCase { field: tool.names.value.clone(), typical: 45.0, outcome: angle.clone() }],
        words: Vec::new(),
        // by points the middles of the lines are no vertex and no point of the angle: the tool waits, and Enter asks
        // for its point
        modes: vec![ModeCase {
            mode: tool.names.mode(&tool.names.points),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(MessageKey::Builtin(key!("sk-angle-hint")))),
        }],
        result: angle,
        node: None,
        undo: Some(builtin(key!("sk-dim"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }],
    };
    Ok(super::Built::of(tool, contract))
}
