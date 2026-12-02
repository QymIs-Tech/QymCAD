//! A sketch moved within its plane, never off it: the sketch (its row in the tree, or selected before), then its shift
//! along its two axes and its turn about the normal at the geometry - the arrows and the ring of the gizmo of a move
//! within a plane ([`MoveGizmo::in_plane`]) at the sketch's origin, or the three numbers typed. The sketch and what is
//! built on it go with the gizmo before Enter; Enter keeps the move in one step and Esc takes it back. The one job
//! owned here: the tool that moves a sketch on its plane, its spec and its contract.

use qymcad_doc::{Axis3, Refusal, SketchRec};
use qymcad_math::{Angle, Point2, Rotation3, Vec2};
use qymcad_ops::{OpRequest, PlacementField, SketchOp, SketchOrigin};
use qymcad_phrase::key;
use qymcad_tool::{
    Aim, BoxPlace, Derived, Draft, FieldCase, FieldValue, GizmoFrame, GizmoMoves, HitAnswer, IconRef, Memo, MoveGizmo,
    NameReach, Naming, OpField, OpKind, Outcome, Pick, PreviewKind, Product, ProductKind, RefusalKind, ReopenTarget,
    RowKind, Shown, SlotFill, SlotKey, ToolContract, ToolHead, ToolRead, ToolSpec, ToolStart, ToolState, Wanted,
    WrongAim, gizmo_typical, usual,
};

use super::SKETCH_SHIFT;
use super::frame::{BUDGET, Framed, Hooks, NOWHERE, Plan, Rise, SlotWords, command_spec, fixture, slab_at, slot};
use super::seat::{SKETCH_NAME, sketch_of};
use crate::common::BLOCK;
use crate::common::{PartFault, article, bench, builtin, tool_id};

/// The keys of the tool's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    sketch: SlotKey,
    gizmo: MoveGizmo,
}

/// The spec: the sketch, then the shift along its X and Y and the turn about its normal, each a field with its handle;
/// the sketch goes with them as they change.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("act-shift-sketch")),
        icon: IconRef::Glyph(qymcad_tool::ItemGlyph::Move),
        help: article("sketch/index")?,
    };
    let mut sketch = slot(
        keys.sketch.clone(),
        SlotWords { ask: key!("part-move-sketch-pick"), readout: key!("opt-selected-n") },
        Vec::new(),
    );
    sketch.rows = vec![RowKind::Sketch];
    let moves = GizmoMoves {
        value: |number| FieldValue::Op(OpField::Placement(number)),
        naming: Naming::Nameable(NameReach::Number),
        shown: Shown::Always,
    };
    let first = keys.gizmo.numbers().first().map(|one| one.handle.clone());
    let kinds = qymcad_tool::ProductSet::of(vec![ProductKind::Operation(OpKind::Sketch), ProductKind::Nothing])
        .map_err(PartFault::from)?;
    Ok(ToolSpec {
        product: ProductKind::Several(kinds),
        // the sketch moved stands as it was left, the tool put down
        after_apply: qymcad_tool::AfterApply::PutDown,
        slots: vec![sketch],
        fields: keys.gizmo.fields(&moves),
        handles: keys.gizmo.handles(),
        box_place: first.map_or(BoxPlace::ViewCorner, BoxPlace::ByHandle),
        preview: PreviewKind::Gesture,
        ..command_spec(tool_id(&bench()?, SKETCH_SHIFT)?, head, ProductKind::Operation(OpKind::Sketch))
    })
}

/// Where a sketch stood in its plane when the tool took it: its shift and its turn, kept in the tool's own record so
/// a move laid in the document as the person goes adds to where it started, not to where it stands meanwhile.
#[derive(Clone, Copy)]
struct Started {
    at: Point2,
    turn: Angle,
}

impl Started {
    /// What the record keeps: three numbers.
    fn memo(self) -> Memo {
        Memo::of_numbers(&[self.at.x, self.at.y, self.turn.to_radians()])
    }

    /// What `memo` keeps; where the plane's own origin stands, unturned, when it keeps nothing.
    fn of(memo: &Memo) -> Started {
        match memo.numbers().as_slice() {
            [x, y, turn] => Started { at: Point2 { x: *x, y: *y }, turn: Angle::radians(*turn) },
            _ => Started { at: Point2::ORIGIN, turn: Angle::ZERO },
        }
    }
}

impl Keys {
    /// The sketch held.
    fn held(&self, state: &ToolState) -> Option<qymcad_doc::Id<SketchRec>> {
        state.values(&self.sketch).first().and_then(sketch_of)
    }

    /// The state with where the sketch held stands now kept as its start.
    fn started(&self, mut state: ToolState, read: &ToolRead<'_>) -> ToolState {
        if let Some(shift) = self.held(&state).and_then(|sketch| read.doc.sketch(sketch)).map(|s| s.frame.shift) {
            state.memo = Started { at: shift.at(), turn: shift.turn() }.memo();
        }
        state
    }

    /// The number of `which` as the state holds it: what was typed or dragged, zero while nothing was.
    fn number(&self, state: &ToolState, which: PlacementField, read: &ToolRead<'_>) -> f64 {
        self.gizmo
            .field(which)
            .and_then(|key| state.input(key))
            .and_then(|input| read.number(input).ok())
            .unwrap_or(0.0)
    }
}

impl Hooks for Keys {
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(self.started(usual::start_from_selection(spec, start), read))
    }

    /// A sketch's row given starts the move from where it stands.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        if put.slot != self.sketch {
            return answer;
        }
        let mut next = state.clone();
        next.slots.insert(self.sketch.clone(), SlotFill::of(vec![put.value]));
        HitAnswer::Replace(Box::new(self.started(next, read)))
    }

    /// The origin moved by the shift typed along the sketch's axes as they stood when it was taken - its plane's
    /// turned by the turn it stood at - and the axes turned by the turn typed from where they stood.
    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Err(wanted) = usual::inputs(spec, state) {
            return Draft::Waiting(wanted);
        }
        let Some(sketch) = self.held(state) else { return Draft::Waiting(Wanted::Slot(self.sketch.clone())) };
        let number = |which| self.number(state, which, read);
        // a move of nothing changes nothing and makes no step, as a move of a body of nothing
        let none_given = self.gizmo.numbers().iter().all(|one| number(one.number).abs() < qymcad_math::tol::VALUE);
        if none_given {
            return usual::makes_nothing(spec, state);
        }
        let started = Started::of(&state.memo);
        let along = Vec2 { x: number(PlacementField::Shift(Axis3::X)), y: number(PlacementField::Shift(Axis3::Y)) };
        let at = started.at + qymcad_curve2::Map2::turn(Point2::ORIGIN, started.turn).vector(along);
        let turn = Angle::degrees(started.turn.to_degrees() + number(PlacementField::Turn(Axis3::Z)));
        let request = OpRequest::Sketch(SketchOp::SetOrigin(SketchOrigin { sketch, at, turn }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    /// A sketch is entered, not reopened: the tool reopens nothing, and a target handed to it is refused.
    fn reopen(&self, _spec: &ToolSpec, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }

    /// The gizmo at the sketch's origin as the view shows it, its arrows along the sketch's axes as they stood when it
    /// was taken: the frame shown turned back by the turn typed, both of the one revision the view shows.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(sketch) = self.held(state) else { return Derived::default() };
        let Some(frame) = read.facts.sketch_plane(sketch) else { return Derived::default() };
        let typed = self.number(state, PlacementField::Turn(Axis3::Z), read);
        let back = Rotation3::about(frame.normal(), Angle::degrees(-typed));
        let axes = back.after(frame.placement().rotation);
        Derived {
            handles: self.gizmo.placed(GizmoFrame { at: frame.origin, axes }),
            // a command of the Part: its Cancel puts it down, as any command of the Part, though it changes a sketch
            box_cancel: qymcad_tool::BoxCancel::Cancelled,
            ..Derived::default()
        }
    }
}

/// The block 40 x 30 x 10 of the fixture with its least corner on the table at `corner`, moved with its sketch.
fn block_at(corner: Point2, plan: Plan) -> Outcome {
    slab_at(plan, Rise { bottom: 0.0, top: BLOCK.height }, corner)
}

/// What a number of the gizmo at its typical step makes of the block: 10 along X or Y moves it so; a quarter turn about
/// the sketch's origin, the block's corner, lays 40 x 30 as 30 x 40 on the other side of Y.
fn moved(number: PlacementField) -> Outcome {
    let step = gizmo_typical(number);
    let along = Plan { width: BLOCK.width, depth: BLOCK.depth };
    match number {
        PlacementField::Shift(Axis3::X) => block_at(Point2 { x: step, y: 0.0 }, along),
        PlacementField::Shift(Axis3::Y) => block_at(Point2 { x: 0.0, y: step }, along),
        PlacementField::Shift(Axis3::Z) | PlacementField::Turn(_) => {
            block_at(Point2 { x: -BLOCK.depth, y: 0.0 }, Plan { width: BLOCK.depth, depth: BLOCK.width })
        }
    }
}

/// The contract: the sketch of the block (40 x 30 on XY, extruded 10) clicked in the tree - the block stands where it
/// was until a number is given - and each number of the gizmo at its typical step moves the block with its sketch. A
/// click on nothing refused.
fn contract(keys: &Keys) -> Result<ToolContract, PartFault> {
    let typical = keys
        .gizmo
        .numbers()
        .iter()
        .map(|one| FieldCase {
            field: one.field.clone(),
            typical: gizmo_typical(one.number),
            outcome: moved(one.number),
        })
        .collect();
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool_id(&bench()?, SKETCH_SHIFT)?,
        fixture: fixture("block")?,
        picks: vec![Aim::Named(SKETCH_NAME.to_owned())],
        wrong: vec![WrongAim { aim: Aim::Space(NOWHERE), refused: RefusalKind::Missed }],
        typical,
        words: Vec::new(),
        modes: Vec::new(),
        // the sketch picked and nothing given moves nothing and makes no step
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The tool and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    let keys = Keys { sketch: SlotKey::new("sketch")?, gizmo: MoveGizmo::in_plane()? };
    let contract_keys = keys.clone();
    super::Made::framed(Framed::keyed(keys, spec)?, |_| contract(&contract_keys))
}
