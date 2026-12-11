//! THE MOVE OF A BODY INSIDE ITS PART: the command "Move" of the bar of bodies takes a body - selected before or
//! clicked after - and stands the arrows and the rings of a gizmo at it; its six numbers, typed at the gizmo or stepped
//! by a handle clicked, make a Move node of the body, the body going with the gizmo before Enter; a move of nothing
//! makes no node. The double click on the row of a Move node - made so, or held by an older file - opens it at its
//! numbers as they stand, formulas kept. A click on a body with nothing in hand selects it and stands the gizmo at it,
//! as a click on a part does in an assembly; a drag turns the view. The one job owned here: the tool of the Move node,
//! its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{
    Axis3, BodyRef, DocView, FeatureCode, FeatureField, FeatureKind, MoveBy, MoveFeature, Refusal, Value, XyzValues,
};
use qymcad_math::{Angle, Box3, Placement, Point3, Rotation3, Vec3, XyzTurns};
use qymcad_ops::PlacementField;
use qymcad_phrase::key;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxKeyboard, BoxPlace, Derived, Draft, Editing, FieldCase, FieldValue, Follow,
    GizmoFrame, GizmoMoves, HitAnswer, Made, Memo, MoveGizmo, NameReach, Naming, OpField, OpKind, Outcome, Pick,
    PressAnswer, PressKey, PreviewKind, ProductKind, ReopenTarget, Reopens, Shown, SlotFill, SlotKey, SlotValue, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, gizmo_typical, usual,
};
use qymcad_tool::{Condition, DraftRefusal, FactKey, FieldDefault, FieldEntry, FieldOrigin, FieldSpec, InputRef};

use super::{BUDGET, Built, Fixture, GIZMO_STEP, block, body_slot, command_spec, id, start_with_body};
use crate::common::{PartFault, WIDER, follows_unchanged, refused, sketch_on};

/// The field of the node a number of the gizmo gives.
fn node_field(number: PlacementField) -> FeatureField {
    match number {
        PlacementField::Shift(axis) => FeatureField::Move(axis),
        PlacementField::Turn(axis) => FeatureField::Turn(axis),
    }
}

/// The value a number's field gives: the number of the Move node it is.
fn node_value(number: PlacementField) -> FieldValue {
    FieldValue::Op(OpField::Feature { kind: FeatureCode::Move, field: node_field(number) })
}

/// The tool that reopens a Move node.
struct GizmoTool {
    spec: ToolSpec,
    body: SlotKey,
    /// The six numbers of the move, with their fields and handles.
    gizmo: MoveGizmo,
    /// The fact of each number asked alone by a click on its handle, in the order of the numbers.
    asked: Vec<FactKey>,
    /// The switch "Create a copy": the body stays where it was and a copy of it moves.
    copy: qymcad_tool::SwitchKey,
}

/// What a move leaves, as the switch "Create a copy" stands in `state`.
fn keeps_of(state: &ToolState, copy: &qymcad_tool::SwitchKey) -> qymcad_doc::MoveKeeps {
    match state.lit(copy) {
        qymcad_tool::Lit::On => qymcad_doc::MoveKeeps::Both,
        qymcad_tool::Lit::Off => qymcad_doc::MoveKeeps::Moved,
    }
}

/// The fact of the number of `field` asked alone.
fn asked_code(field: &qymcad_tool::FieldKey) -> String {
    format!("asked-{}", field.as_str())
}

/// The Move node a body is the result of, when it is one.
fn move_node(doc: DocView<'_>, body: BodyRef) -> Option<&MoveFeature> {
    if let FeatureKind::Move(moved) = &doc.node(body.node)?.kind { Some(moved) } else { None }
}

/// The point a pick stood at, kept in the tool's own record for the handles: three numbers ([`Memo::of_numbers`]).
fn point_memo(at: Point3) -> Memo {
    Memo::of_numbers(&[at.x, at.y, at.z])
}

/// THE POINT THE GIZMO OF `body` STANDS AT, kept in the tool's own record: the middle of the box of the body as it
/// stands when it is taken - clicked on any face, selected before, or its move reopened - as the gizmo of a part in an
/// assembly stands at the middle of the part. Reported behaviour: the gizmo stood where the body was clicked, at
/// another place for every face, and jumped from one to the next.
fn centre_memo(read: &ToolRead<'_>, body: BodyRef) -> Option<Memo> {
    read.facts.body_facts(body).and_then(|facts| facts.bounds.centre()).map(point_memo)
}

/// The point kept in the tool's own record ([`centre_memo`]); the origin of the part when none is kept.
fn memo_point(memo: &Memo) -> Point3 {
    match memo.numbers().as_slice() {
        [x, y, z] => Point3 { x: *x, y: *y, z: *z },
        _ => Point3::ORIGIN,
    }
}

impl GizmoTool {
    fn new() -> Result<GizmoTool, PartFault> {
        let body = SlotKey::new("body")?;
        let gizmo = MoveGizmo::new()?;
        let mut spec = command_spec(
            id(GIZMO_STEP)?,
            crate::commands::head_of(GIZMO_STEP)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::Move)),
        );
        // a move of nothing makes nothing: the tool declares it beside its node, so Enter on it says so as for any tool
        // with nothing to apply
        let kinds = qymcad_tool::ProductSet::of(vec![
            ProductKind::Operation(OpKind::Feature(FeatureCode::Move)),
            ProductKind::Nothing,
        ])
        .map_err(PartFault::from)?;
        spec.product = ProductKind::Several(kinds);
        // the body goes with its gizmo before Enter, as a part in an assembly does: drawn carried by the move as the
        // hand moves ([`qymcad_tool::Derived::carried`]), with no rebuild while it moves; Enter makes the move in one
        // step, Esc lets it go. Reported behaviour: the body stood still under the gizmo while its arrow was dragged.
        spec.preview = PreviewKind::InputsOnly;
        // the body moved is selected after it
        spec.after_apply = AfterApply::PutDown;
        spec.slots = vec![body_slot(body.clone(), key!("part-pick-body"))];
        let asked: Vec<FactKey> =
            gizmo.numbers().iter().map(|one| FactKey::new(&asked_code(&one.field))).collect::<Result<_, _>>()?;
        // the six numbers of the node reopened; a handle clicked asks its number alone, as the released gizmo opened
        // one field "Offset X/Y/Z" or "Rotation X/Y/Z" at its origin (`GizmoTool::describe`)
        let none_asked = Condition::Not(Box::new(Condition::Any(asked.iter().cloned().map(Condition::Fact).collect())));
        spec.fields = gizmo
            .fields(&GizmoMoves {
                value: node_value,
                naming: Naming::Nameable(NameReach::Number),
                shown: Shown::Always,
                default: FieldDefault::Number(0.0),
            })
            .into_iter()
            .map(|field| {
                let mine = FactKey::new(&asked_code(&field.key)).map(Condition::Fact);
                let shown =
                    mine.map_or(Shown::Always, |mine| Shown::When(Condition::Any(vec![none_asked.clone(), mine])));
                FieldSpec { shown, ..field }
            })
            .collect();
        spec.handles = gizmo.handles();
        spec.box_place = BoxPlace::BySlot(body.clone());
        spec.reopens = vec![Reopens::Node(FeatureCode::Move)];
        let copy = qymcad_tool::SwitchKey::new("move-copy")?;
        spec.switches = vec![qymcad_tool::SwitchSpec {
            look: qymcad_tool::SwitchLook::Tick,
            key: copy.clone(),
            word: crate::common::builtin(key!("cmd-move-copy")),
            default: qymcad_tool::Lit::Off,
            shown: Shown::Always,
            hint: Some(crate::common::builtin(key!("cmd-move-copy-hint"))),
        }];
        Ok(GizmoTool { spec, body, gizmo, asked, copy })
    }

    /// The state of the tool on a body: the values of its Move node when the body is the result of one, the node
    /// edited; a fresh move otherwise. Taken where the tool was taken (a click on the body, a button), so a tool moved
    /// onto another body starts as it was taken.
    fn on_body(&self, state: &ToolState, body: BodyRef, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut next = if move_node(read.doc, body).is_some() {
            usual::reopen_from_values(&self.spec, &ReopenTarget::Node(body.node), read)?
        } else {
            usual::start_from_selection(&self.spec, &ToolStart::nothing(state.origin.clone()))
        };
        next.slots.insert(self.body.clone(), SlotFill::of(vec![super::body_value(body)]));
        next.memo = state.memo.clone();
        self.copy_as_recorded(&mut next, body, read);
        Ok(next)
    }

    /// The switch "Create a copy" set as the Move node a body is the result of records it.
    fn copy_as_recorded(&self, state: &mut ToolState, body: BodyRef, read: &ToolRead<'_>) {
        if let Some(moved) = move_node(read.doc, body) {
            let lit = match moved.keeps {
                qymcad_doc::MoveKeeps::Both => qymcad_tool::Lit::On,
                qymcad_doc::MoveKeeps::Moved => qymcad_tool::Lit::Off,
            };
            let _was = state.switches.insert(self.copy.clone(), lit);
        }
    }
}

impl GizmoTool {
    /// The number asked alone by a click on its handle, when one is.
    fn asked_number(&self, state: &ToolState) -> Option<&qymcad_tool::GizmoNumber> {
        let at = self.asked.iter().position(|fact| state.facts.contains(fact))?;
        self.gizmo.numbers().get(at)
    }

    /// THE STEP OF ONE NUMBER ASKED AT ITS HANDLE: the number typed is added to the move the body holds - its other
    /// numbers kept as they stand - as the released gizmo added its step to the move (`accumulate_move`) and kept
    /// the formula "was + (typed)" (`apply`): a plain number gives the sum, a formula of the node gets the step after
    /// it, a node at zero takes the formula typed. A field left empty or reading zero is refused at the field, the
    /// gate standing open as the released field caught it (`cmd-value-zero`). A turn adds its degrees about its own
    /// axis.
    fn step(&self, state: &ToolState, one: &qymcad_tool::GizmoNumber, read: &ToolRead<'_>) -> Draft {
        let at = InputRef::Field(one.field.clone());
        let refused_at = |key| {
            Draft::Refused(DraftRefusal { refusal: refused(key, qymcad_doc::RefusalPlace::Whole), at: at.clone() })
        };
        let Some(typed) = state.input(&one.field) else { return refused_at(key!("error-expr-unexpected-end")) };
        let Ok(by) = read.number(typed) else { return refused_at(key!("error-expr-unexpected-end")) };
        if by.abs() < qymcad_math::tol::VALUE {
            return refused_at(key!("cmd-value-zero"));
        }
        let Some(body) = state.values(&self.body).first().and_then(SlotValue::body) else {
            return Draft::Waiting(Wanted::Slot(self.body.clone()));
        };
        let moved = move_node(read.doc, body).filter(|_| state.editing == Editing::Node(body.node));
        let source = moved.map_or(body, |moved| moved.source);
        let held =
            |number: PlacementField| moved.map_or_else(|| Value::literal(0.0), |moved| held_value(&moved.by, number));
        // another number dragged meanwhile by its handle moves as dragged; one untouched stays as the move holds it
        let given = |number: PlacementField| {
            self.gizmo
                .field(number)
                .and_then(|field| state.past_default(field))
                .map(|input| Value::typed(input.clone()))
        };
        let value = |number: PlacementField| {
            let was = held(number);
            if number == one.number { added(&was, typed, read) } else { given(number).unwrap_or(was) }
        };
        let xyz = |of: fn(Axis3) -> PlacementField| XyzValues {
            x: value(of(Axis3::X)),
            y: value(of(Axis3::Y)),
            z: value(of(Axis3::Z)),
        };
        let by = MoveBy { shift: xyz(PlacementField::Shift), turn: xyz(PlacementField::Turn) };
        let kind = FeatureKind::Move(MoveFeature { source, by, keeps: keeps_of(state, &self.copy) });
        match usual::inputs(&self.spec, state) {
            Ok(inputs) => crate::common::node_draft(inputs, read, kind),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }
}

/// The value of `number` the move holds.
fn held_value(by: &MoveBy, number: PlacementField) -> Value {
    let xyz = match number {
        PlacementField::Shift(_) => &by.shift,
        PlacementField::Turn(_) => &by.turn,
    };
    let axis = match number {
        PlacementField::Shift(axis) | PlacementField::Turn(axis) => axis,
    };
    match axis {
        Axis3::X => xyz.x.clone(),
        Axis3::Y => xyz.y.clone(),
        Axis3::Z => xyz.z.clone(),
    }
}

/// `was` with the step `typed` added: the sum of two plain numbers; the step after a formula held; the formula typed
/// where nothing was held; else "was + (typed)".
fn added(was: &Value, typed: &qymcad_doc::ValueInput, read: &ToolRead<'_>) -> Value {
    use qymcad_doc::ValueInput;
    let held = read.number(was.input()).unwrap_or(0.0);
    let text = |input: &ValueInput| match input {
        ValueInput::Literal(number) => format!("{number}"),
        ValueInput::Formula(formula) => formula.text().to_owned(),
    };
    let formula = |written: String| qymcad_value::Formula::parse(&written).map_or_else(|_| was.clone(), Value::formula);
    match (was.input(), typed) {
        (ValueInput::Literal(_), ValueInput::Literal(step)) => Value::literal(held + step),
        (ValueInput::Formula(held_formula), _) => formula(format!("({}) + ({})", held_formula.text(), text(typed))),
        (ValueInput::Literal(_), ValueInput::Formula(_)) if held.abs() < qymcad_math::tol::VALUE => {
            Value::typed(typed.clone())
        }
        (ValueInput::Literal(_), ValueInput::Formula(_)) => {
            formula(format!("{} + ({})", text(was.input()), text(typed)))
        }
    }
}

impl Tool for GizmoTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = start_with_body(&self.spec, start, read)?;
        let Some(body) = state.values(&self.body).first().and_then(SlotValue::body) else { return Ok(state) };
        let mut next = self.on_body(&state, body, read)?;
        if let Some(memo) = centre_memo(read, body) {
            next.memo = memo;
        }
        Ok(next)
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        let Some(body) = put.value.body() else { return answer };
        let mut held = state.clone();
        if let Some(memo) = centre_memo(read, body) {
            held.memo = memo;
        }
        match self.on_body(&held, body, read) {
            Ok(next) => HitAnswer::Replace(Box::new(next)),
            Err(refusal) => HitAnswer::Refuse(refusal),
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The arrows and the rings stand at the point the body was clicked, each along or about its axis of the world,
    /// carried by the shift typed or dragged past the one the body stands at, so they go with the body as it is moved;
    /// a turn leaves them at the point clicked.
    /// Reported behaviour: the body moved under a dragged arrow while the arrows stood where the press found them.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(body) = state.values(&self.body).first().and_then(SlotValue::body) else {
            return Derived::default();
        };
        let moved = move_node(read.doc, body).filter(|_| state.editing == Editing::Node(body.node));
        // a number asked alone at its handle is a step past what the move holds (`step`); else the field holds the
        // move's own number
        let asked = self.asked_number(state).map(|one| one.number);
        let held = |number: PlacementField| {
            moved.map_or(0.0, |moved| read.number(held_value(&moved.by, number).input()).unwrap_or(0.0))
        };
        // how far each number goes past what the move holds, typed or dragged
        let past = |number: PlacementField| {
            let typed =
                self.gizmo.field(number).and_then(|field| state.input(field)).and_then(|input| read.number(input).ok());
            match typed {
                Some(step) if asked == Some(number) => step,
                Some(now) => now - held(number),
                None => 0.0,
            }
        };
        let carried = Vec3 {
            x: past(PlacementField::Shift(Axis3::X)),
            y: past(PlacementField::Shift(Axis3::Y)),
            z: past(PlacementField::Shift(Axis3::Z)),
        };
        let frame = GizmoFrame { at: memo_point(&state.memo) + carried, axes: Rotation3::IDENTITY };
        // the body goes with its gizmo as the hand moves, drawn by the scene carried by the whole move - the body the
        // move starts from, which a move reopened shows in place of what it made - with no rebuild until Enter
        let whole = |number: PlacementField| held(number) + past(number);
        let turns = XyzTurns {
            x: Angle::degrees(whole(PlacementField::Turn(Axis3::X))),
            y: Angle::degrees(whole(PlacementField::Turn(Axis3::Y))),
            z: Angle::degrees(whole(PlacementField::Turn(Axis3::Z))),
        };
        let shift = Vec3 {
            x: whole(PlacementField::Shift(Axis3::X)),
            y: whole(PlacementField::Shift(Axis3::Y)),
            z: whole(PlacementField::Shift(Axis3::Z)),
        };
        let source = moved.map_or(body, |moved| moved.source);
        let by = Placement::of_turns_and_shift(turns, shift);
        let carried = vec![qymcad_scene::Carried { item: qymcad_doc::ItemRef::Body(source), by }];
        Derived { handles: self.gizmo.placed(frame), carried, ..Derived::default() }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Some(one) = self.asked_number(state) {
            return self.step(state, one, read);
        }
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(body) = inputs.items(&self.body).first().and_then(SlotValue::body) else {
            return Draft::Waiting(Wanted::Slot(self.body.clone()));
        };
        let editing = move_node(read.doc, body).filter(|_| state.editing == Editing::Node(body.node));
        // a fresh move of nothing makes no node: the body stays as it stands, no step of undo; a copy of it in place is
        // a body more
        let none_given = self.gizmo.numbers().iter().all(|one| {
            state
                .input(&one.field)
                .is_none_or(|input| read.number(input).is_ok_and(|number| number.abs() < qymcad_math::tol::VALUE))
        });
        let keeps = keeps_of(state, &self.copy);
        if editing.is_none() && none_given && keeps == qymcad_doc::MoveKeeps::Moved {
            return usual::makes_nothing(&self.spec, state);
        }
        let source = editing.map_or(body, |moved| moved.source);
        let value = |number: PlacementField| {
            self.gizmo
                .field(number)
                .and_then(|field| state.input(field))
                .map_or_else(|| Value::literal(0.0), |input| Value::typed(input.clone()))
        };
        let xyz = |of: fn(Axis3) -> PlacementField| XyzValues {
            x: value(of(Axis3::X)),
            y: value(of(Axis3::Y)),
            z: value(of(Axis3::Z)),
        };
        let by = MoveBy { shift: xyz(PlacementField::Shift), turn: xyz(PlacementField::Turn) };
        let kind = FeatureKind::Move(MoveFeature { source, by, keeps });
        crate::common::node_draft(inputs, read, kind)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// A handle clicked asks its number alone, empty, as the released gizmo opened its one field empty for the arrow or
    /// the ring clicked.
    fn handle_clicked(&self, state: &ToolState, click: &qymcad_tool::HandleClick) -> Option<ToolState> {
        let at = self.gizmo.numbers().iter().position(|one| one.handle == click.handle)?;
        let mut next = state.clone();
        for fact in &self.asked {
            next.facts.remove(fact);
        }
        next.facts.insert(self.asked.get(at)?.clone());
        let field = self.gizmo.numbers().get(at)?.field.clone();
        next.fields.insert(field, FieldEntry::typed("", FieldOrigin::Typed, None));
        Some(next)
    }

    /// The node's six numbers read back, and the body it makes into the slot, so a further step edits the same node.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(&self.spec, target, read)?;
        if let ReopenTarget::Node(node) = target
            && read.doc.node(*node).is_some_and(|node| matches!(node.kind, FeatureKind::Move(_)))
        {
            let body = BodyRef { node: *node, slot: qymcad_doc::BodySlot { index: 0 } };
            state.slots.insert(self.body.clone(), SlotFill::of(vec![super::body_value(body)]));
            // at the middle of the body the move made, where it stands now. Reported behaviour: a move reopened showed
            // its gizmo at the origin while the body stood 25 along X.
            if let Some(memo) = centre_memo(read, body) {
                state.memo = memo;
            }
            self.copy_as_recorded(&mut state, body, read);
        }
        Ok(state)
    }
}

/// The block 40 x 30 x 10 about the origin of the fixture, from (-20, -15, 0) to (20, 15, 10), moved or turned by a
/// typical value of one of the six numbers: 10 mm along an axis, a quarter turn about one through the part's origin.
fn moved(number: PlacementField) -> Outcome {
    let corners = |low: Point3| Box3::of_points([low, Point3 { x: low.x + 40.0, y: low.y + 30.0, z: low.z + 10.0 }]);
    let bounds = match number {
        PlacementField::Shift(Axis3::X) => corners(Point3 { x: -10.0, y: -15.0, z: 0.0 }),
        PlacementField::Shift(Axis3::Y) => corners(Point3 { x: -20.0, y: -5.0, z: 0.0 }),
        PlacementField::Shift(Axis3::Z) => corners(Point3 { x: -20.0, y: -15.0, z: 10.0 }),
        // y' = -z, z' = y
        PlacementField::Turn(Axis3::X) => {
            Box3::of_points([Point3 { x: -20.0, y: -10.0, z: -15.0 }, Point3 { x: 20.0, y: 0.0, z: 15.0 }])
        }
        // x' = z, z' = -x
        PlacementField::Turn(Axis3::Y) => {
            Box3::of_points([Point3 { x: 0.0, y: -15.0, z: -20.0 }, Point3 { x: 10.0, y: 15.0, z: 20.0 }])
        }
        // x' = -y, y' = x
        PlacementField::Turn(Axis3::Z) => {
            Box3::of_points([Point3 { x: -15.0, y: -20.0, z: 0.0 }, Point3 { x: 15.0, y: 20.0, z: 10.0 }])
        }
    };
    block(12000.0, bounds)
}

/// The contract of the move, taken by its command on the block an older file moved by nothing: the click on the body
/// opens its Move node, each number typed moves or turns the block, and applied with every number as the node holds it
/// (all zero) it changes nothing and makes no step of undo, as a tool that opens a node of its own kind; on a plain
/// block a move of nothing makes no node. The box made 50 wide upstream, the moved block follows; a sketch laid on the
/// top of the block follows the first number typed on the node reopened.
fn contract(tool: &GizmoTool) -> Result<ToolContract, PartFault> {
    let still =
        block(12000.0, Box3::of_points([Point3 { x: -20.0, y: -15.0, z: 0.0 }, Point3 { x: 20.0, y: 15.0, z: 10.0 }]));
    let typical: Vec<FieldCase> = tool
        .gizmo
        .numbers()
        .iter()
        .map(|one| FieldCase {
            field: one.field.clone(),
            typical: gizmo_typical(one.number),
            outcome: moved(one.number),
        })
        .collect();
    let wider = block(
        WIDER * 300.0,
        Box3::of_points([Point3 { x: -WIDER / 2.0, y: -15.0, z: 0.0 }, Point3 { x: WIDER / 2.0, y: 15.0, z: 10.0 }]),
    );
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Grab(qymcad_tool::GrabBy::Click),
        // on a plain block a move of nothing makes no node
        fixtures: vec![qymcad_tool::FixtureCase {
            fixture: Fixture::Block.of()?,
            picks: vec![Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })],
            outcome: qymcad_tool::ModeOutcome::Builds(Outcome::Unchanged),
            mode: None,
            setup: qymcad_tool::FixtureSetup::default(),
        }],
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: typical.clone(),
        switches: Vec::new(),
        tool: tool.spec.id.clone(),
        fixture: Fixture::BlockMovedInFile.of()?,
        // the click on the body moved by the file opens its Move node, all its numbers zero
        picks: vec![Aim::Face(Point3 { x: 0.0, y: 0.0, z: 10.0 })],
        // a click on the ground right of the block's front corner, in the view the file opens on - the block framed
        // to fill 0.55 of it, so the point of the fixtures above them stands off it
        wrong: vec![qymcad_tool::WrongAim {
            aim: Aim::Space(Point3 { x: 30.0, y: -5.0, z: 0.0 }),
            refused: qymcad_tool::RefusalKind::Missed,
        }],
        dependency: Some(follows_unchanged(sketch_on(Point3 { x: 0.0, y: 0.0, z: 10.0 })?, &typical, &still)),
        typical,
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Unchanged,
        node: Some(FeatureCode::Move),
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: Some(Upstream {
            change: UpstreamChange::Node { kind: FeatureCode::Primitive, field: FeatureField::Width, to: WIDER },
            outcome: wider,
        }),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The tool that reopens a Move node, and its contract.
pub(super) fn step() -> Result<Built, PartFault> {
    let tool = GizmoTool::new()?;
    let contract = contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
