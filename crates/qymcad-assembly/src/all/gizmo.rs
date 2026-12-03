//! The gizmo of a component: the handles of the component a body of which was clicked, in the assembly worked in. What
//! it shows follows what a drag of the component leads ([`qymcad_ops::drag_lead`], read from the records, no solve):
//!
//! - a component nothing holds, or one a mechanism of mates holds: three arrows and three rings on it, along
//!   and about the axes of the assembly worked in (its parent), as the old gizmo moved a component in the frame of the
//!   assembly shown, standing on the middle of what it shows and going with the component as it is dragged. Its six
//!   numbers read where the component stands in its parent - its origin and its turns - and what is typed or dragged
//!   is where it goes: a drag of an arrow shifts it, a drag of a ring turns it about that middle. The numbers stay
//!   in the box until Enter or Apply moves the component, and Esc or Cancel lets them go; the component is written
//!   where it then stands in its parent ([`qymcad_ops::placed_toward`], [`qymcad_ops::AssemblyOp::Place`]): a
//!   placement is not a stored number, so the fields are read off it ([`OpField::Placement`]) on every take;
//! - a component a joint places: a handle for each freedom of that joint a hand may move ([`qymcad_ops::hand_slots`]:
//!   a ring for a turn, an arrow for a travel, on the slot's own axis), each driving the drive of its slot, which
//!   starts at the drive given or the reading; Enter writes the drives moved, one step, each held within its slot's
//!   limits, as the old gizmo of a joint offered only that joint's freedoms and held a drive it set within them. A
//!   joint whose every freedom a formula drives, or that has none, moves nothing, and the plate says so;
//! - a component grounded, or out of the reach of the assembly worked in: no handles and no fields, Enter writes
//!   nothing, and the plate says why.
//!
//! A handle dragged snaps to the steps of the grid and of a turn while the snap of the Assembly is on: every handle of
//! the gizmo is [`HandleSnap::Stepped`], snapped by the host's one rule. Which fields stand is a fact of the state, set
//! when the body is taken (at the take with the selection, or at the click), so the fields a component cannot use are
//! not asked for. The one job owned here: the gizmo tool, its spec, hooks, contract and the click of the view that
//! takes it.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, Axis3, ComponentRec, Id, JointRec, JointSlot, JointValue, Refusal, RelationMotion, SlotRole, ValueInput,
    ValueKey,
};
use qymcad_math::{Angle, Placement, Point3, XyzTurns};
use qymcad_ops::{
    AssemblyOp, DragLead, GoalOrigin, Grab, HandAsk, HandSlot, OpRequest, PlacementField, PlacementGoal, drag_lead,
    drive_within, hand_slots, placed_toward, seen_in_parent, seen_world,
};
use qymcad_phrase::key;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Condition, Derived, DraftRefusal, Drives, Ends, FactKey, FieldAnchor,
    FieldCase, FieldDefault, FieldKey, FieldOrigin, FieldSet, FieldSpec, FieldValue, Flow, GizmoFrame, GizmoMoves,
    GrabBy, HandleKey, HandleKind, HandleLook, HandlePlace, HandleSnap, HandleSpec, HitAnswer, IconId, InputRef, Made,
    MoveGizmo, Naming, Need, OpField, Pick, PressAnswer, PressKey, PreviewKind, Product, Remember, ReopenTarget, Reset,
    Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, ToolRead, ToolSpec, ToolStart, ToolState,
    Wanted, gizmo_typical, usual,
};

use super::kit::{
    Basis, Built, Counts, Follows, Held, Plate, Recipe, SECOND_TOP, Steps, Typed, any_body, assembly_and_values,
    contract, grabbed_tool, head, hidden_skipped, level_of, no_press, nothing_derived, parts, refused, saying,
    values_only,
};
use crate::common::{KitFault, ToolGroup, assembly_worked_in, bench, builtin, slot_number, slot_words, tool_id};

/// Where the numbers of the gizmo ask a component to stand in its parent, and where it stands now.
#[derive(Clone, Copy)]
struct Asked {
    goal: PlacementGoal,
    now: Placement,
}

impl Asked {
    /// Whether the component already stands where it is asked to.
    fn still(self, read: &ToolRead<'_>) -> bool {
        placed_toward(read.doc, read.facts, self.goal)
            .is_ok_and(|placed| placed.placement.same_as(self.now, qymcad_math::tol::SAME_POINT))
    }
}

/// The number of a placement a field of the gizmo reads: a coordinate of its origin, mm, or a turn, deg.
fn number_of(placement: Placement, number: PlacementField) -> f64 {
    let turns = placement.rotation.turns();
    match number {
        PlacementField::Shift(Axis3::X) => placement.shift.x,
        PlacementField::Shift(Axis3::Y) => placement.shift.y,
        PlacementField::Shift(Axis3::Z) => placement.shift.z,
        PlacementField::Turn(Axis3::X) => turns.x.to_degrees(),
        PlacementField::Turn(Axis3::Y) => turns.y.to_degrees(),
        PlacementField::Turn(Axis3::Z) => turns.z.to_degrees(),
    }
}

/// The six numbers of `gizmo` among `fields` read where the component stands in its parent when it is taken: what is
/// typed is where it goes. Reported behaviour: the gizmo opened on zeros in every field, and no one could tell where a
/// part stood.
fn read_where_it_stands(fields: &mut [FieldSpec], gizmo: &MoveGizmo) {
    for field in fields.iter_mut().filter(|field| gizmo.numbers().iter().any(|one| one.field == field.key)) {
        field.default = FieldDefault::Derived;
    }
}

/// The gizmo of a component.
pub(crate) const TOOL: &str = "gizmo";

/// The two motions a freedom of a joint moves by, in the order of the box: a turn, then a travel.
const MOTIONS: [RelationMotion; 2] = [RelationMotion::Turn, RelationMotion::Travel];

/// A freedom of the joint that places the component, by its slot and its motion: its field (the drive of the slot),
/// its handle and the fact that shows them.
#[derive(Clone, Debug)]
struct Freedom {
    slot: JointSlot,
    motion: RelationMotion,
    field: FieldKey,
    handle: HandleKey,
    fact: FactKey,
}

/// The gizmo tool.
struct Gizmo {
    spec: ToolSpec,
    body: SlotKey,
    /// The six numbers of a step, with their fields and handles.
    numbers: MoveGizmo,
    freedoms: Vec<Freedom>,
    /// The fact of a component the gizmo does not move by a step (a joint places it, it is grounded or out of reach):
    /// the numbers of a step are not asked for.
    unstepped: FactKey,
}

/// What the gizmo does with the component holding a body.
enum Mode {
    /// It moves the component where its numbers put it.
    Moves(Id<ComponentRec>),
    /// It drives the freedoms of the joint that places the component.
    Joint {
        /// The joint.
        joint: Id<JointRec>,
        /// Its freedoms a hand may move.
        slots: Vec<HandSlot>,
    },
    /// It moves nothing, for the reason the plate says.
    Held(Plate),
}

/// The freedoms of a joint a gizmo drives, as its build reads them.
struct DrivesMoved<'a> {
    joint: Id<JointRec>,
    slots: &'a [HandSlot],
}

/// The code of a freedom's field, its handle and its fact.
fn freedom_code(slot: JointSlot, motion: RelationMotion) -> String {
    let place = slot_number(slot);
    let how = match motion {
        RelationMotion::Turn => "turn",
        RelationMotion::Travel => "travel",
    };
    format!("joint-{place}-{how}")
}

/// The value a number's field gives: the number of a step of the component's placement.
fn placement_value(number: PlacementField) -> FieldValue {
    FieldValue::Op(OpField::Placement(number))
}

/// The look of a freedom's handle: a ring turns, an arrow travels.
fn motion_kind(motion: RelationMotion) -> HandleKind {
    match motion {
        RelationMotion::Turn => HandleKind::Ring,
        RelationMotion::Travel => HandleKind::Arrow,
    }
}

impl Gizmo {
    fn new() -> Result<Gizmo, KitFault> {
        let bench = bench()?;
        let body = SlotKey::new("body")?;
        let unstepped = FactKey::new("unstepped")?;
        let gizmo = MoveGizmo::new()?;
        let mut freedoms = Vec::new();
        for slot in JointSlot::ALL {
            for motion in MOTIONS {
                let code = freedom_code(slot, motion);
                freedoms.push(Freedom {
                    slot,
                    motion,
                    field: FieldKey::new(&code)?,
                    handle: HandleKey::new(&format!("{code}-handle"))?,
                    fact: FactKey::new(&code)?,
                });
            }
        }
        let free = Shown::When(Condition::Not(Box::new(Condition::Fact(unstepped.clone()))));
        let mut fields = gizmo.fields(&GizmoMoves { value: placement_value, naming: Naming::Plain, shown: free });
        read_where_it_stands(&mut fields, &gizmo);
        fields.extend(freedoms.iter().map(|one| FieldSpec {
            key: one.field.clone(),
            caption: builtin(slot_words(one.slot).drive),
            value: FieldValue::Op(OpField::Joint { slot: one.slot, role: SlotRole::Drive }),
            default: FieldDefault::Derived,
            // in the one box of the gizmo, as the numbers of a free component
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(Condition::Fact(one.fact.clone())),
        }));
        let mut handles = gizmo.handles();
        handles.extend(freedoms.iter().map(|one| HandleSpec {
            key: one.handle.clone(),
            kind: motion_kind(one.motion),
            drives: Drives::Field(one.field.clone()),
            snap: HandleSnap::Stepped,
            look: HandleLook::Freedom,
            held: qymcad_tool::HandleHeld::StaysAtPress,
        }));
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("tool-move"), IconId::SketchMove, "assembly/01-components")?,
            // a drag of a handle sets the numbers and leaves them in the box: Enter or Apply moves the component, Esc
            // or Cancel lets the numbers go. Reported behaviour: the numbers fell back to zero when the handle was let
            // go, the step applied at the release
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: body.clone(),
                ask: builtin(key!("part-pick-body")),
                readout: builtin(key!("opt-selected-n")),
                wants: any_body(),
                rows: Vec::new(),
                takes: Takes::One,
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields,
            handles,
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Continue,
            // a step of a free component is a request of the assembly; the drives of a joint's freedoms are a request
            // of values, as the joint's own field sets them: declared both, the drives are not refused as a fault of
            // the tool
            product: assembly_and_values()?,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::BySlot(body.clone()),
            // the step laid in the document while it is typed or dragged, the assembly solved in each frame; Enter
            // finishes it, one step
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Gizmo { spec, body, numbers: gizmo, freedoms, unstepped })
    }

    /// What the gizmo does with the component holding the body `taken`, at the level of the assembly worked in: what a
    /// drag of that component leads there. `None` while no assembly is worked in or the body stands on no part.
    fn mode(taken: &SlotValue, read: &ToolRead<'_>) -> Option<Mode> {
        let component = level_of(taken, read)?;
        let at = assembly_worked_in(read.doc, read.path)?;
        Some(match drag_lead(read.doc, Grab { owner: component, at }) {
            DragLead::Nothing => Mode::Held(Plate::DragHeld),
            DragLead::Joint { joint } => {
                let ask = HandAsk { view: read.doc, evaluation: read.evaluation, facts: read.facts, joint };
                let slots = hand_slots(&ask);
                if slots.is_empty() { Mode::Held(Plate::GizmoJointHolds) } else { Mode::Joint { joint, slots } }
            }
            DragLead::Pull { .. } | DragLead::Free { .. } => Mode::Moves(component),
        })
    }

    /// The freedom of a slot moving by `motion`.
    fn freedom(&self, slot: JointSlot, motion: RelationMotion) -> Option<&Freedom> {
        self.freedoms.iter().find(|one| one.slot == slot && one.motion == motion)
    }

    /// `state` with the facts of what it holds: which fields stand for the component taken.
    fn with_facts(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        let mut facts = BTreeSet::new();
        match state.values(&self.body).first().and_then(|taken| Gizmo::mode(taken, read)) {
            Some(Mode::Joint { joint: _, slots }) => {
                facts.insert(self.unstepped.clone());
                let shown = slots.iter().filter_map(|one| self.freedom(one.slot, one.motion));
                facts.extend(shown.map(|freedom| freedom.fact.clone()));
            }
            Some(Mode::Held(_)) => {
                facts.insert(self.unstepped.clone());
            }
            Some(Mode::Moves(_)) | None => {}
        }
        state.facts = facts;
        state
    }

    /// The arrows and the rings on the component, along and about the axes of its parent: at the point the step turns
    /// about ([`Gizmo::about`]), carried where the numbers typed or dragged so far put that point, so they go with the
    /// component as it is moved. Reported behaviour: while a part was dragged its gizmo stood elsewhere, away from the
    /// part.
    fn step_handles(
        &self,
        component: Id<ComponentRec>,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Option<Vec<HandlePlace>> {
        let parent = match read.doc.component(component)?.parent {
            Some(parent) => seen_world(read.doc, read.facts, AnyId::Component(parent)).ok()?,
            None => Placement::IDENTITY,
        };
        let about = Gizmo::about(component, read)?;
        let asked = usual::inputs(&self.spec, state).ok().and_then(|inputs| self.asked(component, inputs, read).ok());
        let at = asked
            .and_then(|asked| {
                let placed = placed_toward(read.doc, read.facts, asked.goal).ok()?;
                let now = asked.now.then(parent);
                Some(placed.placement.then(parent).point(now.inverse().point(about)))
            })
            .unwrap_or(about);
        Some(self.numbers.placed(GizmoFrame { at, axes: parent.rotation }))
    }

    /// THE POINT THE GIZMO STANDS AT AND TURNS ABOUT: the middle of what the component shows, so it stands on the part
    /// however far from its origin the part was built; the component's origin where nothing of it is built. Read off
    /// the document as it stands before the step, so it holds still while the step is dragged.
    fn about(component: Id<ComponentRec>, read: &ToolRead<'_>) -> Option<Point3> {
        read.facts.part_box(component).and_then(qymcad_math::Box3::centre).or_else(|| {
            seen_world(read.doc, read.facts, AnyId::Component(component)).ok().map(|w| w.point(Point3::ORIGIN))
        })
    }

    /// WHERE THE NUMBERS ASK THE COMPONENT TO STAND: each number as typed or dragged, or where the component stands for
    /// a number holding nothing; its origin at the coordinates when one of them was given, else carried by the turn
    /// about the point the gizmo stands at, as a ring turns it. The field whose text does not read is still wanted.
    fn asked(
        &self,
        component: Id<ComponentRec>,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
    ) -> Result<Asked, Wanted> {
        let now = seen_in_parent(read.doc, read.facts, component).map_err(|_| Wanted::Slot(self.body.clone()))?;
        let number = |number: PlacementField| -> Result<f64, Wanted> {
            let standing = number_of(now, number);
            let Some(field) = self.numbers.field(number) else { return Ok(standing) };
            match inputs.input(field) {
                Some(input) => read.number(input).map_err(|_| Wanted::Field(field.clone())),
                None => Ok(standing),
            }
        };
        let turns = XyzTurns {
            x: Angle::degrees(number(PlacementField::Turn(Axis3::X))?),
            y: Angle::degrees(number(PlacementField::Turn(Axis3::Y))?),
            z: Angle::degrees(number(PlacementField::Turn(Axis3::Z))?),
        };
        let origin = self.origin_asked(component, inputs, &number, read)?;
        Ok(Asked { goal: PlacementGoal { component, turns, origin }, now })
    }

    /// Where the origin of the component goes: at the coordinates when one of them was typed; moved by the arrows
    /// dragged and turned about the point of the gizmo they carried; else carried by the turn about that point.
    /// Reported behaviour: dragged by an arrow and then by a ring, the part turned about its origin, its gizmo swinging
    /// round with it, so the ring lost the pointer and the turn fell back to nothing.
    fn origin_asked(
        &self,
        component: Id<ComponentRec>,
        inputs: usual::Inputs<'_>,
        number: &dyn Fn(PlacementField) -> Result<f64, Wanted>,
        read: &ToolRead<'_>,
    ) -> Result<GoalOrigin, Wanted> {
        let origin_of = |shift: PlacementField| self.numbers.field(shift).and_then(|field| inputs.origin(field));
        let shifts: Vec<Option<FieldOrigin>> =
            Axis3::ALL.map(PlacementField::Shift).into_iter().map(origin_of).collect();
        let point = || -> Result<Point3, Wanted> {
            Ok(Point3 {
                x: number(PlacementField::Shift(Axis3::X))?,
                y: number(PlacementField::Shift(Axis3::Y))?,
                z: number(PlacementField::Shift(Axis3::Z))?,
            })
        };
        // a coordinate typed is where the origin goes, as typed
        if shifts.contains(&Some(FieldOrigin::Typed)) {
            return Ok(GoalOrigin::At { point: point()? });
        }
        let about = Gizmo::about(component, read).ok_or_else(|| Wanted::Slot(self.body.clone()))?;
        // dragged by an arrow: moved there, and a turn laid about the middle the arrow carried
        if shifts.iter().any(|origin| origin.is_some_and(|origin| origin != FieldOrigin::Default)) {
            return Ok(GoalOrigin::AtTurnedAbout { point: point()?, about });
        }
        Ok(GoalOrigin::TurnedAbout { about })
    }

    /// The six numbers of where the component stands in its parent: its origin, mm, and its turns, deg.
    fn standing(&self, component: Id<ComponentRec>, read: &ToolRead<'_>) -> Vec<FieldSet> {
        let Ok(now) = seen_in_parent(read.doc, read.facts, component) else { return Vec::new() };
        self.numbers
            .numbers()
            .iter()
            .map(|one| FieldSet { field: one.field.clone(), input: ValueInput::Literal(number_of(now, one.number)) })
            .collect()
    }

    /// Whether a person gave a number (typed or dragged), not only the numbers read where the component stands.
    fn given(&self, inputs: usual::Inputs<'_>) -> bool {
        self.numbers
            .numbers()
            .iter()
            .any(|one| inputs.origin(&one.field).is_some_and(|origin| origin != FieldOrigin::Default))
    }

    /// The component where the numbers typed or dragged put it in its parent. Nothing given waits for a number, as a
    /// joint's freedoms none moved do; numbers given where it stands are refused by [`Recipe::check`].
    fn step(
        &self,
        component: Id<ComponentRec>,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
    ) -> Result<Product, Wanted> {
        let asked = self.asked(component, inputs, read)?;
        if !self.given(inputs)
            && let Some(first) = self.numbers.numbers().first()
        {
            return Err(Wanted::Field(first.field.clone()));
        }
        let place =
            placed_toward(read.doc, read.facts, asked.goal).map_err(|_refused| Wanted::Slot(self.body.clone()))?;
        Ok(Product::Operation(Box::new(OpRequest::Assembly(AssemblyOp::Place(place)))))
    }

    /// The drives of the freedoms moved, one step: each drive whose field left where its slot stood. A number a handle
    /// dragged is held within the slot's limits ([`drive_within`]), so the drag stops at a limit; a number typed goes
    /// to the check as it stands and a number past a limit is refused there with the range, as the joint's own field
    /// and the panel refuse it. A field standing where its slot stands asks nothing, so Enter with
    /// nothing moved writes nothing.
    fn drives(
        &self,
        moved: &DrivesMoved<'_>,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
    ) -> Result<Product, Wanted> {
        let Some(record) = read.doc.joint(moved.joint) else { return Err(Wanted::Slot(self.body.clone())) };
        let hand = HandAsk { view: read.doc, evaluation: read.evaluation, facts: read.facts, joint: moved.joint };
        let mut steps = Steps::default();
        let mut first = None;
        for one in moved.slots {
            let Some(freedom) = self.freedom(one.slot, one.motion) else { continue };
            first.get_or_insert_with(|| freedom.field.clone());
            let input = match (inputs.input(&freedom.field), inputs.origin(&freedom.field)) {
                (Some(ValueInput::Literal(number)), Some(FieldOrigin::Dragged)) => {
                    Some(ValueInput::Literal(drive_within(&hand, one.slot, *number)))
                }
                (other, _) => other.cloned(),
            };
            if input == Some(ValueInput::Literal(one.from)) {
                continue;
            }
            let key = ValueKey::Joint(JointValue { joint: moved.joint, slot: one.slot, role: SlotRole::Drive });
            let stored = record.slots.get(one.slot).drive.as_ref();
            steps.set(Typed { at: freedom.field.code(), key, stored, input: input.as_ref() });
        }
        match steps.request() {
            Some(request) => Ok(Product::Operation(Box::new(request))),
            None => Err(first.map_or_else(|| Wanted::Slot(self.body.clone()), Wanted::Field)),
        }
    }
}

impl Recipe for Gizmo {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The selection made before taken into the body's slot, with the facts of the component it stands on.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(self.with_facts(usual::start_from_selection(&self.spec, start), read))
    }

    /// A body clicked fills the slot, with the facts of the component it stands on.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        match usual::fill_by_wants(&self.spec, state, pick) {
            HitAnswer::Fill(put) => {
                let mut next = state.clone();
                next.slots.insert(put.slot, SlotFill::of(vec![put.value]));
                HitAnswer::Replace(Box::new(self.with_facts(next, read)))
            }
            other @ (HitAnswer::Toggle(_)
            | HitAnswer::Replace(_)
            | HitAnswer::Finish(_)
            | HitAnswer::Refuse(_)
            | HitAnswer::HandOver(_)
            | HitAnswer::Pass) => other,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// The handles of what the gizmo moves, where they stand, and for the freedoms of a joint the drive each starts
    /// at; a component its gizmo does not move says why.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(mode) = state.values(&self.body).first().and_then(|taken| Gizmo::mode(taken, read)) else {
            return nothing_derived();
        };
        match mode {
            Mode::Held(plate) => saying(&[plate]),
            Mode::Moves(component) => Derived {
                handles: self.step_handles(component, state, read).unwrap_or_default(),
                defaults: self.standing(component, read),
                ..nothing_derived()
            },
            Mode::Joint { joint, slots } => {
                let mut derived = nothing_derived();
                let kind = read.doc.joint(joint).map(|record| record.kind);
                for one in &slots {
                    let Some(freedom) = self.freedom(one.slot, one.motion) else { continue };
                    let line = one.line;
                    derived.handles.push(HandlePlace {
                        item: qymcad_tool::HandleItem::Whole,
                        rate: qymcad_tool::HandleRate::AsDragged,
                        handle: freedom.handle.clone(),
                        at: line.origin,
                        dir: line.direction,
                    });
                    derived
                        .defaults
                        .push(FieldSet { field: freedom.field.clone(), input: ValueInput::Literal(one.from) });
                    // the field captioned by what the freedom is for the kind, as the bar of the joint names it
                    if let Some(kind) = kind {
                        derived.words.push(qymcad_tool::OptionWords {
                            of: qymcad_tool::OptionOf::Field(freedom.field.clone()),
                            word: qymcad_phrase::Phrase::new(super::joint::slot_caption(kind, one.slot)),
                            hint: None,
                        });
                    }
                }
                derived
            }
        }
    }

    /// The component where the step puts it in its parent, or the drives of the joint's freedoms moved; nothing for a
    /// component its gizmo does not move.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let wanted = || Wanted::Slot(self.body.clone());
        let taken = inputs.items(&self.body).first().ok_or_else(wanted)?;
        match Gizmo::mode(taken, read).ok_or_else(wanted)? {
            Mode::Moves(component) => self.step(component, inputs, read),
            Mode::Joint { joint, slots } => self.drives(&DrivesMoved { joint, slots: &slots }, inputs, read),
            Mode::Held(_) => Err(wanted()),
        }
    }

    /// Numbers given where the component already stands move nothing: refused at the first field, the component named
    /// as standing there.
    fn check(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<DraftRefusal> {
        let taken = inputs.items(&self.body).first()?;
        let Mode::Moves(component) = Gizmo::mode(taken, read)? else { return None };
        let first = self.numbers.numbers().first()?;
        let still = self.given(inputs) && self.asked(component, inputs, read).ok()?.still(read);
        still.then(|| DraftRefusal {
            refusal: refused(key!("cmd-gizmo-stands-there")),
            at: InputRef::Field(first.field.clone()),
        })
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        values_only(&self.spec, target, read)
    }

    /// THE GIZMO STAYS ON THE PART IT MOVED, its numbers where the part now stands, as the released gizmo stood while
    /// the part stayed selected. Reported behaviour: after a drag the gizmo vanished as if the selection was dropped.
    fn after(&self, state: &ToolState, _made: &Made, read: &ToolRead<'_>) -> After {
        let start = ToolStart {
            picks: state.slots.clone(),
            left: Vec::new(),
            places: Vec::new(),
            preset: None,
            kept: None,
            settings: Vec::new(),
            origin: state.origin.clone(),
        };
        match self.start(&start, read) {
            Ok(next) => After::Continue(Box::new(next)),
            Err(_) => After::PutDown,
        }
    }
}

/// The contract of the gizmo: the second block of the fixture, held by nothing, its top clicked; every number moves
/// or turns it, the parts staying as many as they were. The drives of a joint's freedoms stand only for a part a joint
/// places, which the fixture has not: they are checked by the gizmo's own checks of the crate.
fn built() -> Result<Built, KitFault> {
    let tool = Gizmo::new()?;
    let still = parts(&Counts { parts: 2, grounded: 0, joints: 0, assemblies: 0 });
    let typical = tool
        .numbers
        .numbers()
        .iter()
        .map(|one| FieldCase { field: one.field.clone(), typical: gizmo_typical(one.number), outcome: still.clone() })
        .collect();
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-blocks-in-assembly",
        picks: vec![Aim::Face(SECOND_TOP)],
        wrong: Vec::new(),
        typical,
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: hidden_skipped(),
        result: still,
        node: None,
        undo: Some(key!("status-move-component")),
        fixtures: Vec::new(),
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    // no command takes it: a click on a part takes it, the press its first pick
    contract.taken = qymcad_tool::TakenBy::Grab(GrabBy::Click);
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The gizmo tool and its contract, and the click of the view that takes it: a click on a body of a part.
pub(crate) fn group() -> ToolGroup {
    grabbed_tool(built(), GrabBy::Click, TOOL)
}
