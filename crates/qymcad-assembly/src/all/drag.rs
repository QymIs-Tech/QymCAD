//! A body of a part dragged with nothing in hand, in an assembly: the part, or the mechanism holding it, pulled toward
//! the pointer and laid where it stands when the button is let go, one undo step for the drag. What a drag leads and
//! where it puts what it moves is the derived facts' one answer ([`qymcad_ops::DerivedFacts::pull`]): the solve
//! pulling the point grabbed toward the pointer along the freedoms the joints leave, so a mechanism follows as a chain,
//! or one free component moved as it is. A part a joint places drives that joint: the first move of the pointer picks
//! the freedom whose axis runs most along it, and the drag turns or slides that freedom's drive by the pointer,
//! snapped to whole steps of the grid or of a turn while the snap of the Assembly is on, held within its limits
//! ([`qymcad_ops::drag_slot`], [`qymcad_ops::dragged_drive`]), so the release writes the drive, one step. A part
//! grounded or out of the assembly's reach stays where it is, and a joint whose every freedom a formula drives is left
//! to its formulas: the plate says so. What the drag leads is read from the records ([`qymcad_ops::drag_lead`]), so
//! the plate and the choice of the freedom ask no solve; only the pull of a mechanism solves. The one job owned here:
//! the drag tool, its spec, hooks, contract and the press of the view that takes it.

use qymcad_doc::{Id, JointRec, JointValue, Refusal, SlotRole, ValueInput, ValueKey};
use qymcad_math::Point3;
use qymcad_ops::{
    AssemblyOp, DragDriveAsk, DragLead, DragSnap, DrivenSlot, Grab, OpRequest, PlaceComponent, PullAsk, PullFacts,
    SetValue, ValueOp, drag_lead, drag_slot, dragged_drive,
};
use qymcad_phrase::key;
use qymcad_raster::OverlayList;
use qymcad_tool::{
    After, AfterApply, Aim, BoxLayout, BoxPlace, Derived, Ends, Flow, Follow, Gesture, GrabBy, HitAnswer, IconId, Made,
    Memo, Moved, Need, Pick, PointerPlace, PressAnswer, PressKey, PreviewKind, Product, Remember, ReopenTarget, Reset,
    Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, ToolRead, ToolSpec, ToolState, Wanted, usual,
};

use super::kit::{
    Basis, Built, Counts, Follows, Held, Plate, Recipe, SECOND_TOP, any_body, assembly_and_values, component_of,
    contract, grabbed_tool, head, no_press, nothing_derived, parts, saying, values_only,
};
use crate::common::{KitFault, ToolGroup, assembly_worked_in, bench, builtin, memo_number, memo_slot, tool_id};

/// The drag of a body.
pub(crate) const TOOL: &str = "drag";

/// The drag tool.
struct Drag {
    spec: ToolSpec,
    body: SlotKey,
}

/// Where a drag holds: the point grabbed and where the pointer is now, both in the world, and the freedom of a joint
/// it leads once the pointer has moved, when the part is placed by a joint.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    /// The point grabbed, where the drag began.
    grip: Point3,
    /// Where the pointer is now.
    to: Point3,
    /// The freedom of the joint the drag drives, chosen on the first move and kept for the rest of the drag.
    led: Option<DrivenSlot>,
}

impl Hold {
    /// The hold the tool's own record keeps, when a drag has begun: six numbers, and two more (the slot by its place,
    /// the drive it started at) once a freedom is led.
    fn of(memo: &Memo) -> Option<Hold> {
        let numbers = memo.numbers();
        let [gx, gy, gz, tx, ty, tz, rest @ ..] = numbers.as_slice() else { return None };
        let led = match rest {
            [] => None,
            [slot, from] => Some(DrivenSlot { slot: memo_slot(*slot)?, from: *from }),
            _ => return None,
        };
        Some(Hold { grip: Point3 { x: *gx, y: *gy, z: *gz }, to: Point3 { x: *tx, y: *ty, z: *tz }, led })
    }

    /// The record that keeps the hold.
    fn memo(self) -> Memo {
        let Hold { grip, to, led } = self;
        let mut numbers = vec![grip.x, grip.y, grip.z, to.x, to.y, to.z];
        if let Some(led) = led {
            numbers.extend([memo_number(led.slot), led.from]);
        }
        Memo::of_numbers(&numbers)
    }
}

/// What a pull asks, and the hold it was read from.
struct Asked {
    pull: PullAsk,
    hold: Hold,
}

impl Drag {
    fn new() -> Result<Drag, KitFault> {
        let bench = bench()?;
        let body = SlotKey::new("body")?;
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("tool-move"), IconId::SketchMove, "assembly/01-components")?,
            flow: Flow::Drag,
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
                before: TakesBefore::Never,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Nothing,
            after_apply: AfterApply::PutDown,
            // a free part pulled is a request of the assembly; a part a joint places, the drive of the freedom led
            product: assembly_and_values()?,
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            // each step of the drag laid in the document and the assembly solved in its frame, one step at the release
            preview: PreviewKind::Gesture,
            layout: BoxLayout::default(),
        };
        Ok(Drag { spec, body })
    }

    /// What the pull asks, from the body the slot holds and the tool's record: the part whose body is held, the
    /// assembly worked in, the hold; `None` before the drag began.
    fn asked(body: Option<&SlotValue>, memo: &Memo, read: &ToolRead<'_>) -> Option<Asked> {
        let hold = Hold::of(memo)?;
        let owner = body.and_then(|value| component_of(value, read.doc))?;
        let at = assembly_worked_in(read.doc, read.path)?;
        Some(Asked { pull: PullAsk { owner, at, grip: hold.grip, to: hold.to }, hold })
    }

    /// What the pull of `state` asks ([`Drag::asked`]).
    fn ask(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<PullAsk> {
        Drag::asked(state.values(&self.body).first(), &state.memo, read).map(|asked| asked.pull)
    }

    /// What the drag leads, by the records ([`drag_lead`]); `None` before the drag began.
    fn lead(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<DragLead> {
        let ask = self.ask(state, read)?;
        Some(drag_lead(read.doc, Grab { owner: ask.owner, at: ask.at }))
    }

    /// The hold moved to `to`, and when the part is placed by a joint and no freedom is led yet, the freedom the move
    /// leads ([`drag_slot`]), kept for the rest of the drag.
    fn moved(&self, state: &ToolState, hold: Hold, to: Point3, read: &ToolRead<'_>) -> Hold {
        let next = Hold { to, ..hold };
        if next.led.is_some() {
            return next;
        }
        let Some(DragLead::Joint { joint }) = self.lead(state, read) else {
            return next;
        };
        Hold { led: drag_slot(&drive_ask(read, joint, next)), ..next }
    }
}

/// What a drag driving `joint` asks of the drive: the joint and the hold, read over the document and its facts, and
/// the snap of the Assembly.
fn drive_ask<'a>(read: &'a ToolRead<'a>, joint: Id<JointRec>, hold: Hold) -> DragDriveAsk<'a> {
    let snap = bench().map_or(DragSnap::Free, |bench| read.drag_snap(&bench));
    DragDriveAsk {
        view: read.doc,
        evaluation: read.evaluation,
        facts: read.facts,
        joint,
        grip: hold.grip,
        to: hold.to,
        snap,
    }
}

/// The point of the world a pick stands at, when it stands over the 3D view.
fn space_point(pick: &Pick) -> Option<Point3> {
    match pick.at {
        PointerPlace::Space(at) => Some(at),
        PointerPlace::Sheet(_) | PointerPlace::Off => None,
    }
}

impl Recipe for Drag {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The press that begins the drag takes the body and holds the point grabbed; the release moves the hold to where
    /// it is let go (the host then lays the drag, one step).
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(at) = space_point(pick) else { return HitAnswer::Pass };
        match pick.gesture {
            Gesture::DragBegin => {
                let HitAnswer::Fill(put) = usual::fill_by_wants(&self.spec, state, pick) else {
                    return HitAnswer::Pass;
                };
                let mut next = state.clone();
                next.slots.insert(put.slot, SlotFill { values: vec![put.value] });
                next.memo = Hold { grip: at, to: at, led: None }.memo();
                HitAnswer::Replace(Box::new(next))
            }
            Gesture::DragEnd => match Hold::of(&state.memo) {
                Some(hold) => {
                    let mut next = state.clone();
                    next.memo = self.moved(state, hold, at, read).memo();
                    HitAnswer::Replace(Box::new(next))
                }
                None => HitAnswer::Pass,
            },
            Gesture::Click | Gesture::DragStep | Gesture::Rest | Gesture::Frame { .. } => HitAnswer::Pass,
        }
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    /// Each step of the drag moves the hold to the pointer, so the preview follows it; the first move of a part a
    /// joint places picks the freedom it drives.
    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        let (Gesture::DragStep, Some(to), Some(hold)) = (at.gesture, space_point(at), Hold::of(&state.memo)) else {
            return Follow::Nothing;
        };
        let mut next = state.clone();
        next.memo = self.moved(state, hold, to, read).memo();
        Follow::Moves(Box::new(Moved { state: next, ghost: OverlayList::default() }))
    }

    /// Why the drag moves nothing: the part is placed by a joint whose freedoms the move cannot lead (formulas drive
    /// them, or the pointer has not left the grip), or it is grounded or out of reach.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let led = Hold::of(&state.memo).and_then(|hold| hold.led);
        match self.lead(state, read) {
            Some(DragLead::Joint { .. }) if led.is_none() => saying(&[Plate::DragDrives]),
            Some(DragLead::Nothing) => saying(&[Plate::DragHeld]),
            Some(DragLead::Joint { .. } | DragLead::Pull { .. } | DragLead::Free { .. }) | None => nothing_derived(),
        }
    }

    /// The components moved, each where the pull puts it; for a part a joint places, the drive of the freedom led
    /// where the pointer leaves it.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let wanted = || Wanted::Slot(self.body.clone());
        let Asked { pull, hold } =
            Drag::asked(inputs.items(&self.body).first(), inputs.memo(), read).ok_or_else(wanted)?;
        let PullAsk { owner, at, .. } = pull;
        match read.facts.pull(pull) {
            // a part nothing holds is moved as it is: one component placed, its step "Move component", as the
            // released drag of a free part named it (`free_pull_component`, "status-move-component")
            PullFacts::Moves(poses) if matches!(drag_lead(read.doc, Grab { owner, at }), DragLead::Free { .. }) => {
                let [moved] = poses.poses.as_slice() else { return Err(wanted()) };
                let place = PlaceComponent { component: moved.component, placement: moved.placement };
                Ok(Product::Operation(Box::new(OpRequest::Assembly(AssemblyOp::Place(place)))))
            }
            PullFacts::Moves(poses) => Ok(Product::Operation(Box::new(OpRequest::Assembly(AssemblyOp::Pull(poses))))),
            PullFacts::Drives(joint) => {
                let led = hold.led.ok_or_else(wanted)?;
                let value = dragged_drive(&drive_ask(read, joint, hold), led).ok_or_else(wanted)?;
                let key = ValueKey::Joint(JointValue { joint, slot: led.slot, role: SlotRole::Drive });
                let set = SetValue { key, input: ValueInput::Literal(value) };
                Ok(Product::Operation(Box::new(OpRequest::Value(ValueOp::SetValue(set)))))
            }
            PullFacts::Nothing | PullFacts::NotDerived => Err(wanted()),
        }
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        values_only(&self.spec, target, read)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }
}

/// The contract of the drag: the second block of the fixture, held by nothing, dragged from its top: it moves as it
/// is, the parts as they were.
fn built() -> Result<Built, KitFault> {
    let tool = Drag::new()?;
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "two-blocks-in-assembly",
        // the top of the second block pressed on and carried 10 along X
        picks: vec![Aim::Face(SECOND_TOP), Aim::Space(Point3 { x: SECOND_TOP.x + 10.0, ..SECOND_TOP })],
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: Vec::new(),
        result: parts(&Counts { parts: 2, grounded: 0, joints: 0, assemblies: 0 }),
        node: None,
        undo: Some(key!("status-move-component")),
        fixtures: Vec::new(),
        sequences: Vec::new(),
        follows: Follows::default(),
    })?;
    // no command takes it: Shift and a left drag on a part take it, as released, the press its first pick
    contract.taken = qymcad_tool::TakenBy::ShiftGrab(GrabBy::Drag);
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The drag tool and its contract, and the press of the view that takes it: the start of a drag on a body of a part.
pub(crate) fn group() -> ToolGroup {
    grabbed_tool(built(), GrabBy::Drag, TOOL)
}
