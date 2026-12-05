//! A sketch moved within its plane, never off it: the sketch (its row in the tree, or selected before), then where its
//! origin stands along the plane's two axes and how its axes are turned about the normal - the arrows and the ring of
//! the gizmo of a move within a plane ([`MoveGizmo::in_plane`]) at the sketch's origin, along the plane's own axes, or
//! the three numbers typed. The numbers read where the sketch stands when it is taken, as the gizmo of a part reads
//! where the part stands; what is typed or dragged is where it goes. Before Enter only the sketch goes with the gizmo,
//! drawn carried on its plane, and nothing is rebuilt; Enter keeps the move in one step and rebuilds what is built on
//! it, Esc lets it go. The one job owned here: the tool that moves a sketch on its plane, its spec and its contract.

use qymcad_doc::{AnyId, Axis3, FrameShift, ItemRef, Refusal, SketchRec, ValueInput};
use qymcad_math::{Angle, Point2};
use qymcad_ops::{OpRequest, PlacementField, SketchOp, SketchOrigin, seen_world};
use qymcad_phrase::key;
use qymcad_tool::{
    Aim, BoxPlace, Derived, Draft, FieldCase, FieldDefault, FieldSet, FieldValue, GizmoFrame, GizmoMoves, HitAnswer,
    IconRef, MoveGizmo, NameReach, Naming, OpField, OpKind, Outcome, Pick, PreviewKind, Product, ProductKind,
    RefusalKind, ReopenTarget, RowKind, Shown, SlotKey, ToolContract, ToolHead, ToolRead, ToolSpec, ToolStart,
    ToolState, Wanted, WrongAim, gizmo_typical, usual,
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

/// The spec: the sketch, then where its origin stands along its plane's X and Y and the turn of its axes, each a field
/// with its handle, read where the sketch stands; only the sketch goes with them before Enter.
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
    // the numbers read where the sketch stands when it is taken ([`Keys::standing`]), as the gizmo of a part in an
    // assembly reads where the part stands; what is typed or dragged is where it goes. Reported behaviour: the numbers
    // of the move came back at zero at every take, and a number typed again moved the sketch past where it stood.
    let moves = GizmoMoves {
        value: |number| FieldValue::Op(OpField::Placement(number)),
        naming: Naming::Nameable(NameReach::Number),
        shown: Shown::Always,
        default: FieldDefault::Derived,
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
        // only the sketch goes with the gizmo before Enter, drawn carried on its plane ([`Derived::carried`]); the
        // document and what is built on the sketch stay as they are until Enter, which rebuilds them once. Reported
        // behaviour: while the sketch was dragged, the operations built on it rebuilt at every frame.
        preview: PreviewKind::InputsOnly,
        ..command_spec(tool_id(&bench()?, SKETCH_SHIFT)?, head, ProductKind::Operation(OpKind::Sketch))
    })
}

impl Keys {
    /// The sketch held.
    fn held(&self, state: &ToolState) -> Option<qymcad_doc::Id<SketchRec>> {
        state.values(&self.sketch).first().and_then(sketch_of)
    }

    /// The number `which` reads in `shift`: the origin along the plane's X or Y, mm, or the turn, deg.
    fn number_of(shift: FrameShift, which: PlacementField) -> f64 {
        match which {
            PlacementField::Shift(Axis3::X) => shift.at().x,
            PlacementField::Shift(Axis3::Y) => shift.at().y,
            PlacementField::Shift(Axis3::Z) | PlacementField::Turn(Axis3::X | Axis3::Y) => 0.0,
            PlacementField::Turn(Axis3::Z) => shift.turn().to_degrees(),
        }
    }

    /// The three numbers of where the sketch stands on its plane, put into the fields nobody typed or dragged.
    fn standing(&self, shift: FrameShift) -> Vec<FieldSet> {
        self.gizmo
            .numbers()
            .iter()
            .map(|one| FieldSet {
                field: one.field.clone(),
                input: ValueInput::Literal(Keys::number_of(shift, one.number)),
            })
            .collect()
    }

    /// WHERE THE NUMBERS ASK THE SKETCH TO STAND on its plane: each number as typed or dragged, or where the sketch
    /// stands for a number holding nothing or not read.
    fn asked(&self, state: &ToolState, standing: FrameShift, read: &ToolRead<'_>) -> FrameShift {
        let number = |which: PlacementField| {
            self.gizmo
                .field(which)
                .and_then(|key| state.input(key))
                .and_then(|input| read.number(input).ok())
                .unwrap_or_else(|| Keys::number_of(standing, which))
        };
        FrameShift::of(
            Point2 { x: number(PlacementField::Shift(Axis3::X)), y: number(PlacementField::Shift(Axis3::Y)) },
            Angle::degrees(number(PlacementField::Turn(Axis3::Z))),
        )
    }
}

impl Hooks for Keys {
    fn start(&self, spec: &ToolSpec, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(spec, start))
    }

    /// A sketch's row given fills the slot; its numbers come from where it stands ([`Keys::standing`]).
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(spec, state, pick)
    }

    /// The sketch where the numbers put it on its plane; numbers where it already stands move nothing and make no
    /// step, as a move of a body of nothing.
    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Err(wanted) = usual::inputs(spec, state) {
            return Draft::Waiting(wanted);
        }
        let Some(sketch) = self.held(state) else { return Draft::Waiting(Wanted::Slot(self.sketch.clone())) };
        let Some(standing) = read.doc.sketch(sketch).map(|record| record.frame.shift) else {
            return Draft::Waiting(Wanted::Slot(self.sketch.clone()));
        };
        let asked = self.asked(state, standing, read);
        let still = self.gizmo.numbers().iter().all(|one| {
            (Keys::number_of(asked, one.number) - Keys::number_of(standing, one.number)).abs() < qymcad_math::tol::VALUE
        });
        if still {
            return usual::makes_nothing(spec, state);
        }
        let request =
            OpRequest::Sketch(SketchOp::SetOrigin(SketchOrigin { sketch, at: asked.at(), turn: asked.turn() }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    /// A sketch is entered, not reopened: the tool reopens nothing, and a target handed to it is refused.
    fn reopen(&self, _spec: &ToolSpec, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }

    /// The numbers of where the sketch stands; the sketch drawn carried to where the numbers put it, alone, with no
    /// rebuild ([`qymcad_scene::Carried`]); the gizmo there, its arrows along the plane's own axes the numbers are
    /// counted along, so a drag of the arrow X changes X alone.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(sketch) = self.held(state) else { return Derived::default() };
        let Some(standing) = read.doc.sketch(sketch).map(|record| record.frame.shift) else {
            return Derived::default();
        };
        let Some(now) = read.facts.sketch_plane(sketch) else { return Derived::default() };
        let plane = standing.plane_of(now);
        let goes = self.asked(state, standing, read).laid_on(plane);
        // the move of the frame in the world, carried into the frame of the part the scene draws the sketch in
        let in_world = now.placement().inverse().then(goes.placement());
        let item = ItemRef::Record(AnyId::Sketch(sketch));
        let carried = seen_world(read.doc, read.facts, AnyId::Sketch(sketch))
            .map(|world| qymcad_scene::Carried { item, by: world.then(in_world).then(world.inverse()) })
            .into_iter()
            .collect();
        Derived {
            defaults: self.standing(standing),
            handles: self.gizmo.placed(GizmoFrame { at: goes.origin, axes: plane.placement().rotation }),
            carried,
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
