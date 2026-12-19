//! The constraint tool: one tool for the twelve constraints of the bar, the constraint chosen by its mode (each button
//! takes it with its preset). What was picked before the button is taken at once, and the constraint is laid as soon
//! as the picks make it; with nothing fitting picked the tool waits for the picks, and a pick that cannot take the
//! constraint is refused in words naming what it ties. The middle of a line picked with a point ties the point to it,
//! and a line picked at its middle is said on the plate. Every constraint the picks make is laid in one step, with
//! what goes with them ([`super::ties`]).

use qymcad_doc::{AnyId, ConstraintKind, EntityRec, Id, ItemRef, Refusal};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{AddConstraint, Batch, BatchStep, HeldTie, OpRequest, SketchOp, StepDoes};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_pick::{SketchHit, SketchKind};
use qymcad_select::{Picked, PickedAt, PlacedPick};
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, Code, Derived, Draft, Ends, FixtureCase, Flow,
    Follow, HitAnswer, IconId, IconRef, Made, Memo, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome,
    Need, OpKind, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget,
    Reset, SettingRef, SheetPoint, Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WrongAim, usual,
};

use super::middles::{made_step, read_middles, touch_by_middle};
use super::shared::{Held, Sheet, at_middle, builtin, note};
use super::ties::{Ties, could_take, ties};
use crate::commands::head;
use crate::common::{
    BUDGET, Counted, EmptySheet, fixture, named, pick_not_taken, said, sheet_wants, start_in_sketch, tool_id,
};
use crate::common::{bench_id, reopens_no_record};
use crate::names::{CONSTRAINT_MODE, ConstraintChoice, SketchTool};
use crate::prefs::PrefField;
use qymcad_tool::kit::{KitFault, named_choice};

/// The record of a start that let the selection go, so the words of why are said once.
const LET_GO: u8 = 1;
/// The mark of the tool's own record that what was selected before the button stays picked, short of the
/// constraint: a click that makes nothing with it but starts the constraint on its own lets it go.
const KEPT: u8 = 2;

/// The constraint tool.
pub(super) struct ConstrainTool {
    spec: ToolSpec,
    kind: ModeKey,
    picks: SlotKey,
}

impl ConstrainTool {
    fn new() -> Result<ConstrainTool, KitFault> {
        let kind = named(CONSTRAINT_MODE, ModeKey::new)?;
        let picks = named("picks", SlotKey::new)?;
        let choices = ConstraintChoice::ALL
            .iter()
            .map(|choice| {
                Ok(ModeChoice {
                    key: named(choice.code(), ChoiceKey::new)?,
                    word: builtin(word(*choice)),
                    icon: Some(IconRef::Builtin(icon(*choice))),
                    hint: None,
                })
            })
            .collect::<Result<Vec<_>, KitFault>>()?;
        let spec = ToolSpec {
            id: tool_id(SketchTool::Constrain)?,
            head: head(SketchTool::Constrain)?,
            flow: Flow::Action,
            modes: vec![ModeGroup {
                place: GroupPlace::Row,
                key: kind.clone(),
                caption: None,
                choices,
                default: named(ConstraintChoice::Coincident.code(), ChoiceKey::new)?,
                shown: Shown::Always,
            }],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: picks.clone(),
                ask: builtin(key!("sk-pick-for-constraint")),
                readout: builtin(key!("opt-selected-n")),
                wants: sheet_wants(
                    &[SketchKind::Point, SketchKind::Curve, SketchKind::Axis, SketchKind::Midpoint],
                    EmptySheet::Refused,
                ),
                rows: Vec::new(),
                // as many as are picked: every line picked is made level, every further line parallel to the first
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Nothing,
            // the selection let go once the constraint is laid (released: `sel_sk.clear()` after every constraint)
            // put down, or kept in hand for the next pair, as the Sketch's settings say
            after_apply: AfterApply::AsTheSettingSays {
                setting: SettingRef { bench: bench_id()?, name: Code::new(PrefField::KeepConstraintTool.name())? },
            },
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(ConstrainTool { spec, kind, picks })
    }

    /// The constraint the mode chooses.
    fn choice(&self, state: &ToolState) -> ConstraintChoice {
        let chosen = state.choice(&self.kind).map(ChoiceKey::as_str);
        named_choice(ConstraintChoice::ALL, ConstraintChoice::code, chosen).unwrap_or(ConstraintChoice::Coincident)
    }

    /// The words a pick that cannot take the constraint is refused with: what the constraint ties.
    fn not_for_pick(choice: ConstraintChoice) -> Refusal {
        let takes = Phrase::new(hint(choice));
        said(Phrase::new(key!("sk-constraint-not-for-pick")).with("takes", Arg::Phrase(Box::new(takes))))
    }
}

/// Whether a constraint reads a line picked at its middle as its middle: Coincident ties a
/// point to it; Horizontal and Vertical with a point line the point up with a point laid there, and take the line with
/// no point picked; Tangent carries the line onto the other curve by its middle; Fix pins a point laid there
/// ([`super::middles`]).
fn reads_middles(choice: ConstraintChoice) -> bool {
    matches!(
        choice,
        ConstraintChoice::Coincident
            | ConstraintChoice::Horizontal
            | ConstraintChoice::Vertical
            | ConstraintChoice::Tangent
            | ConstraintChoice::Fix
    )
}

/// The line of a value that is the middle of a line.
fn middle_line(value: &SlotValue) -> Option<Id<EntityRec>> {
    match value {
        SlotValue::Sheet(SheetPoint { on: Some(SketchHit::Midpoint { line, at: _ }), .. }) => Some(*line),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    }
}

/// A line selected at its middle before the button, as a click of the tool at its middle takes it;
/// `None` for anything else.
fn picked_at_middle(value: &SlotValue, places: &[PlacedPick], read: &ToolRead<'_>) -> Option<SlotValue> {
    let SlotValue::Item(picked) = value else { return None };
    places.iter().find(|placed| placed.picked == *picked && placed.at == PickedAt::Middle)?;
    let ItemRef::Record(AnyId::Entity(line)) = picked.item else { return None };
    let sheet = Sheet::open(read)?;
    let Held::Straight(straight) = sheet.curve(line)? else { return None };
    let rec = sheet.rec();
    let (start, end) = (rec.points.get(straight.line.start)?.at, rec.points.get(straight.line.end)?.at);
    let at = Point2 { x: f64::midpoint(start.x, end.x), y: f64::midpoint(start.y, end.y) };
    let on = Some(SketchHit::Midpoint { line, at });
    Some(SlotValue::Sheet(SheetPoint { sketch: rec.id, at, on }))
}

/// The word of a constraint on the bar.
fn word(choice: ConstraintChoice) -> Key {
    match choice {
        ConstraintChoice::Coincident => key!("con-coincident"),
        ConstraintChoice::Horizontal => key!("con-horizontal"),
        ConstraintChoice::Vertical => key!("con-vertical"),
        ConstraintChoice::Parallel => key!("con-parallel"),
        ConstraintChoice::Perpendicular => key!("con-perpendicular"),
        ConstraintChoice::Equal => key!("con-equal"),
        ConstraintChoice::Collinear => key!("con-collinear"),
        ConstraintChoice::Concentric => key!("con-concentric"),
        ConstraintChoice::Tangent => key!("con-tangent"),
        ConstraintChoice::Symmetric => key!("con-symmetric"),
        ConstraintChoice::Midpoint => key!("con-midpoint"),
        ConstraintChoice::Fix => key!("con-fix"),
    }
}

/// What a constraint ties, as its button says it.
fn hint(choice: ConstraintChoice) -> Key {
    match choice {
        ConstraintChoice::Coincident => key!("con-coincident-hint"),
        ConstraintChoice::Horizontal => key!("con-horizontal-hint"),
        ConstraintChoice::Vertical => key!("con-vertical-hint"),
        ConstraintChoice::Parallel => key!("con-parallel-hint"),
        ConstraintChoice::Perpendicular => key!("con-perpendicular-hint"),
        ConstraintChoice::Equal => key!("con-equal-hint"),
        ConstraintChoice::Collinear => key!("con-collinear-hint"),
        ConstraintChoice::Concentric => key!("con-concentric-hint"),
        ConstraintChoice::Tangent => key!("con-tangent-hint"),
        ConstraintChoice::Symmetric => key!("con-symmetric-hint"),
        ConstraintChoice::Midpoint => key!("con-midpoint-hint"),
        ConstraintChoice::Fix => key!("con-fix-hint"),
    }
}

/// The icon of a constraint on the bar.
fn icon(choice: ConstraintChoice) -> IconId {
    match choice {
        ConstraintChoice::Coincident => IconId::ConstraintCoincident,
        ConstraintChoice::Horizontal => IconId::ConstraintHorizontal,
        ConstraintChoice::Vertical => IconId::ConstraintVertical,
        ConstraintChoice::Parallel => IconId::ConstraintParallel,
        ConstraintChoice::Perpendicular => IconId::ConstraintPerpendicular,
        ConstraintChoice::Equal => IconId::ConstraintEqual,
        ConstraintChoice::Collinear => IconId::ConstraintCollinear,
        ConstraintChoice::Concentric => IconId::ConstraintConcentric,
        ConstraintChoice::Tangent => IconId::ConstraintTangent,
        ConstraintChoice::Symmetric => IconId::ConstraintSymmetric,
        ConstraintChoice::Midpoint => IconId::ConstraintMidpoint,
        ConstraintChoice::Fix => IconId::ConstraintLock,
    }
}

impl Tool for ConstrainTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = start_in_sketch(&self.spec, start, read)?;
        if reads_middles(self.choice(&state))
            && let Some(fill) = state.slots.get_mut(&self.picks)
        {
            for value in fill.values_mut() {
                if let Some(middle) = picked_at_middle(value, &start.places, read) {
                    *value = middle;
                }
            }
        }
        let mut standing = self.standing(&state, read);
        // a box drawn round curves takes their ends and centres with them: when the whole of it makes no constraint,
        // the points the picked curves stand on are left out, and the curves alone are taken when they lay it, as a
        // box round two circles makes them equal
        if standing == Standing::Never
            && let Some(sheet) = Sheet::open(read)
        {
            let curves = without_own_points(sheet, state.values(&self.picks));
            if curves.len() < state.values(&self.picks).len() && !curves.is_empty() {
                let mut tried = state.clone();
                tried.slots.insert(self.picks.clone(), SlotFill::of(curves));
                if self.standing(&tried, read) == Standing::Lays {
                    state = tried;
                    standing = Standing::Lays;
                }
            }
        }
        // what was picked before the button stays when the constraint can still be made of it with the picks that
        // follow (one line picked for parallel waits for the second); only what can never make it is let go and said,
        // so nothing stuck in the slot ties the wrong things together, and the person reads why
        if !state.values(&self.picks).is_empty() {
            match standing {
                Standing::Never => {
                    state.slots.remove(&self.picks);
                    state.memo = Memo::of(vec![LET_GO]);
                }
                Standing::Could => state.memo = Memo::of(vec![KEPT]),
                Standing::Lays => {}
            }
        }
        Ok(state)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let mut answer = usual::fill_by_wants(&self.spec, state, pick);
        // a line clicked at its middle is its middle to a constraint that reads middles, the line to any other
        if let HitAnswer::Toggle(put) | HitAnswer::Fill(put) = &mut answer
            && !reads_middles(self.choice(state))
            && let Some(line) = middle_line(&put.value)
        {
            put.value = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(line))));
        }
        let (HitAnswer::Toggle(put) | HitAnswer::Fill(put)) = &answer else { return answer };
        let Some(sheet) = Sheet::open(read) else { return answer };
        let mut values: Vec<SlotValue> = state.values(&self.picks).to_vec();
        if let Some(at) = values.iter().position(|value| *value == put.value) {
            values.remove(at);
        } else {
            values.push(put.value);
        }
        let choice = self.choice(state);
        match sheet.all_held(&values) {
            Some(held) if could_take(choice, &held) => answer,
            // a click that makes nothing with what was kept from before the button but starts the constraint on its
            // own lets that go and starts from itself, as a click does in other modellers
            Some(_)
                if state.memo.bytes() == [KEPT]
                    && sheet.all_held(&[put.value]).is_some_and(|alone| could_take(choice, &alone)) =>
            {
                let mut again = state.clone();
                again.slots.insert(self.picks.clone(), SlotFill::of(vec![put.value]));
                again.memo = Memo::empty();
                HitAnswer::Replace(Box::new(again))
            }
            Some(_) => HitAnswer::Refuse(ConstrainTool::not_for_pick(choice)),
            None => HitAnswer::Refuse(pick_not_taken()),
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        // a line picked at its middle is said: a point picked with it ties to its middle, not to the line
        let middle = state.values(&self.picks).iter().any(at_middle);
        let says = middle.then(|| note(Phrase::new(key!("sk-midpoint-picked")))).into_iter().collect();
        let let_go = state.memo.bytes() == [LET_GO];
        let said_once = let_go.then(|| Notice::of(&ConstrainTool::not_for_pick(self.choice(state))));
        // a constraint laid says so
        let said_done = Some(note(Phrase::new(key!("sk-constraint-added"))));
        Derived { says, said_once, said_done, ..Derived::default() }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let waiting = || Draft::Waiting(Wanted::Slot(self.picks.clone()));
        let Some(sheet) = Sheet::open(read) else { return waiting() };
        let Some(held) = sheet.all_held(state.values(&self.picks)) else { return waiting() };
        let choice = self.choice(state);
        let middles = read_middles(sheet, choice, &held);
        let Some(mut laid) = ties(middles.sheet, choice, &middles.held) else { return waiting() };
        if let Some(point) = middles.touch {
            touch_by_middle(&mut laid, point, &middles.held);
        }
        if !middles.made.is_empty() {
            return Draft::Ready(Product::Operation(Box::new(made_step(sheet, laid, &middles.made))));
        }
        if all_held(sheet, &laid, read) {
            return Draft::Settled(Phrase::new(key!("sk-constraint-already")));
        }
        Draft::Ready(Product::Operation(Box::new(one_step(sheet, laid))))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        // a constraint has no value to open again: the spec reopens nothing
        reopens_no_record(target)
    }
}

/// What the picks of a constraint tool make of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// They lay the constraint.
    Lays,
    /// They can still make it with the picks that follow.
    Could,
    /// They can never make it.
    Never,
}

impl ConstrainTool {
    /// What the picks of `state` make of the constraint.
    fn standing(&self, state: &ToolState, read: &ToolRead<'_>) -> Standing {
        if matches!(self.request(state, read), Draft::Ready(_) | Draft::Settled(_)) {
            return Standing::Lays;
        }
        let could = Sheet::open(read)
            .and_then(|sheet| sheet.all_held(state.values(&self.picks)))
            .is_some_and(|held| could_take(self.choice(state), &held));
        if could { Standing::Could } else { Standing::Never }
    }
}

/// The picks with the points the picked curves stand on left out ([`crate::drag::curve_points`]): what a box round
/// the curves takes besides them.
fn without_own_points(sheet: Sheet<'_>, values: &[SlotValue]) -> Vec<SlotValue> {
    let entity = |value: &SlotValue| match value.stands_on().map(|picked| picked.item) {
        Some(ItemRef::Record(AnyId::Entity(id))) => Some(id),
        _ => None,
    };
    let own: Vec<_> =
        values.iter().filter_map(entity).flat_map(|id| crate::drag::curve_points(sheet.rec(), id)).collect();
    values
        .iter()
        .filter(|value| {
            !matches!(value.stands_on().map(|picked| picked.item),
                Some(ItemRef::Record(AnyId::SketchPoint(point))) if own.contains(&point))
        })
        .copied()
        .collect()
}

/// Whether the sketch holds already every constraint the picks make: nothing is laid then, and the tool says so in
/// words of information and lets the selection go. An equal radius
/// is never held so: laid on two circles sized each, it makes the second size a reference (released: kept as it is).
fn all_held(sheet: Sheet<'_>, laid: &Ties, read: &ToolRead<'_>) -> bool {
    let sketch = sheet.rec().id;
    let held = |kind: &ConstraintKind| {
        !matches!(kind, ConstraintKind::EqualRadius { .. })
            && qymcad_ops::tie_held(
                read.doc,
                &AddConstraint { sketch, kind: kind.clone(), if_held: HeldTie::Refused },
                read.probe,
            )
    };
    !laid.constraints.is_empty() && laid.constraints.iter().all(held)
}

/// The request of one Apply: a constraint alone as itself; several, or one with what goes with it, as one batch whose
/// first step is the first constraint (or the size made a reference before it), so the step takes its name.
fn one_step(sheet: Sheet<'_>, laid: Ties) -> OpRequest {
    let sketch = sheet.rec().id;
    // several laid at once: one the others hold already is left out, so it does not refuse the rest
    let if_held = if laid.constraints.len() > 1 { HeldTie::LeftOut } else { HeldTie::Refused };
    let constrain = |kind| SketchOp::Constrain(AddConstraint { sketch, kind, if_held });
    let mut ops: Vec<SketchOp> = laid.before;
    ops.extend(laid.constraints.into_iter().map(constrain));
    ops.extend(laid.after);
    if ops.len() == 1
        && let Some(only) = ops.pop()
    {
        return OpRequest::Sketch(only);
    }
    let steps = ops.into_iter().map(|op| BatchStep { at: None, does: StepDoes::Request(OpRequest::Sketch(op)) });
    OpRequest::Batch(Batch { steps: steps.collect() })
}

/// One kind of constraint on the document it takes, and what it makes there: the clicks of the released contract of
/// that constraint, its counts after it.
struct OnItsOwn {
    choice: ConstraintChoice,
    fixture: &'static str,
    picks: &'static [Point2],
    made: Counted,
}

/// EVERY KIND THAT TAKES CURVES BUILT ON THE CURVES IT TAKES, not only refused on two points: parallel, perpendicular
/// and collinear on the two lines, equal on two sides of the rectangle, concentric on two circles, tangent on a line
/// and the circle it crosses, a midpoint of the shorter line at the end of the longer, a symmetry of two points about
/// a line; level and upright on one line. The clicks are those of the released contracts of these constraints.
fn kinds_on_their_own(tool: &ConstrainTool) -> Result<Vec<FixtureCase>, KitFault> {
    const LINES: &[Point2] = &[Point2 { x: 15.0, y: 0.0 }, Point2 { x: 10.6, y: 10.6 }];
    let lines = |constraints| Counted { points: 3, lines: 2, constraints: Some(constraints), ..Counted::default() };
    let rows = [
        OnItsOwn {
            choice: ConstraintChoice::Horizontal,
            fixture: "two-lines-in-sketch",
            picks: &[Point2 { x: 10.6, y: 10.6 }],
            made: lines(4),
        },
        OnItsOwn {
            choice: ConstraintChoice::Vertical,
            fixture: "two-lines-in-sketch",
            picks: &[Point2 { x: 10.6, y: 10.6 }],
            made: lines(4),
        },
        OnItsOwn { choice: ConstraintChoice::Parallel, fixture: "two-lines-in-sketch", picks: LINES, made: lines(4) },
        OnItsOwn {
            choice: ConstraintChoice::Perpendicular,
            fixture: "two-lines-in-sketch",
            picks: LINES,
            made: lines(4),
        },
        OnItsOwn { choice: ConstraintChoice::Collinear, fixture: "two-lines-in-sketch", picks: LINES, made: lines(4) },
        OnItsOwn {
            choice: ConstraintChoice::Equal,
            fixture: "rectangle-in-sketch",
            picks: &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 0.0, y: 15.0 }],
            made: Counted { points: 5, lines: 4, ..Counted::default() },
        },
        OnItsOwn {
            choice: ConstraintChoice::Concentric,
            fixture: "two-circles-in-sketch",
            picks: &[Point2 { x: 0.0, y: 5.0 }, Point2 { x: 30.0, y: 5.0 }],
            made: Counted { points: 2, circles: 2, constraints: Some(3), ..Counted::default() },
        },
        OnItsOwn {
            choice: ConstraintChoice::Tangent,
            fixture: "line-through-circle",
            picks: &[Point2 { x: 15.0, y: 0.0 }, Point2 { x: 0.0, y: 10.0 }],
            made: Counted { points: 3, lines: 1, circles: 1, constraints: Some(4), ..Counted::default() },
        },
        OnItsOwn {
            choice: ConstraintChoice::Midpoint,
            fixture: "two-lines-of-two-lengths",
            picks: &[Point2 { x: 30.0, y: 0.0 }, Point2 { x: 5.0, y: 5.0 }],
            made: lines(3),
        },
        OnItsOwn {
            choice: ConstraintChoice::Symmetric,
            // the line picked by the fixture is let go by the first point clicked, which makes nothing with it
            fixture: "line-and-axis-picked",
            picks: &[Point2 { x: 10.0, y: 5.0 }, Point2 { x: 30.0, y: 25.0 }, Point2 { x: 0.0, y: 10.0 }],
            made: Counted { points: 4, lines: 2, constraints: Some(3), ..Counted::default() },
        },
    ];
    rows.into_iter()
        .map(|row| {
            Ok(FixtureCase {
                fixture: fixture(row.fixture)?,
                picks: row.picks.iter().map(|at| Aim::Sheet(*at)).collect(),
                outcome: ModeOutcome::Builds(row.made.outcome()),
                mode: Some(ModeIs { group: tool.kind.clone(), choice: named(row.choice.code(), ChoiceKey::new)? }),
                setup: qymcad_tool::FixtureSetup::default(),
            })
        })
        .collect()
}

/// The constraint tool and its contract: the free ends of the two lines of the fixture (30 long, from the origin
/// along X and at 45 deg) picked; coincident makes them one point. Level and upright line the two points up, a fix
/// pins both; the constraints between lines or curves refuse two points in words, and a symmetry waits for its axis.
pub(super) fn constrain() -> Result<super::Built, KitFault> {
    let tool = ConstrainTool::new()?;
    let one_more =
        || ModeOutcome::Builds(Counted { points: 3, lines: 2, constraints: Some(4), ..Counted::default() }.outcome());
    let refuses = || ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("sk-constraint-not-for-pick"))));
    // two points take a symmetry and wait for its axis: Enter says what is still wanted, the ask of the picks
    let waits = || ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("sk-pick-for-constraint"))));
    let mut modes = Vec::new();
    for choice in ConstraintChoice::ALL {
        let outcome = match choice {
            ConstraintChoice::Horizontal | ConstraintChoice::Vertical | ConstraintChoice::Fix => one_more(),
            ConstraintChoice::Parallel
            | ConstraintChoice::Perpendicular
            | ConstraintChoice::Equal
            | ConstraintChoice::Collinear
            | ConstraintChoice::Tangent
            // a middle takes one point, a concentric one centre: the second point is refused at once
            | ConstraintChoice::Midpoint
            | ConstraintChoice::Concentric => refuses(),
            ConstraintChoice::Symmetric => waits(),
            // coincident is the ordinary result
            ConstraintChoice::Coincident => continue,
        };
        let mode = ModeIs { group: tool.kind.clone(), choice: named(choice.code(), ChoiceKey::new)? };
        modes.push(ModeCase { mode, outcome });
    }
    let fixtures = kinds_on_their_own(&tool)?;
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures,
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool.spec.id.clone(),
        fixture: fixture("two-lines-in-sketch")?,
        picks: vec![Aim::Sheet(Point2 { x: 30.0, y: 0.0 }), Aim::Sheet(Point2 { x: 21.21, y: 21.21 })],
        wrong: vec![WrongAim { aim: Aim::Sheet(Point2 { x: 60.0, y: -60.0 }), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes,
        // the two ends made one: a point fewer, no constraint more
        result: Counted { points: 2, lines: 2, constraints: Some(3), ..Counted::default() }.outcome(),
        node: None,
        undo: Some(builtin(key!("sk-constraint"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    };
    Ok(super::Built::of(tool, contract))
}
