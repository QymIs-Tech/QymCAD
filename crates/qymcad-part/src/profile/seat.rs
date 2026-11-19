//! A sketch moved onto another plane: the sketch (its row in the tree, or selected before), then a click on the new
//! plane - a base plane, a datum plane or a flat face of the part, or with the path bar's switch "In context" on a
//! face of another part - and it lies there, as the released "Move (change the plane)" of a sketch's row did; what is
//! drawn in it keeps its place on the sheet, and what stands on it is built again on the new plane. The one job owned
//! here: the tool that replaces the plane of a sketch, its spec and its contract.

use qymcad_doc::{AnyId, ItemRef, Refusal, RefusalPlace, SketchRec};
use qymcad_math::Point3;
use qymcad_ops::{OpRequest, ReplaceSeat, SketchOp};
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, BoxPlace, Draft, Ends, Flow, HitAnswer, IconRef, OpKind, Outcome, Pick, PreviewKind, Product, ProductKind,
    RefusalKind, ReopenTarget, RowKind, SlotKey, SlotValue, ToolContract, ToolHead, ToolRead, ToolSpec, ToolStart,
    ToolState, Wanted, WrongAim, usual,
};

use super::SKETCH_SEAT;
use super::frame::{BUDGET, Framed, Hooks, NOWHERE, SlotWords, command_spec, fixture, refused, slot};
use super::sketch::{own_face, seat_of};
use crate::common::{BLOCK, Corners, Size};
use crate::common::{PartFault, article, bench, body, builtin, flat_plane_hit, in_context, tool_id};

/// The keys of the tool's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    sketch: SlotKey,
    plane: SlotKey,
}

/// The tool.
fn tool() -> Result<Framed<Keys>, PartFault> {
    let keys = Keys { sketch: SlotKey::new("sketch")?, plane: SlotKey::new("plane")? };
    Ok(Framed { spec: spec(&keys)?, hooks: keys })
}

/// The spec: the sketch - its row in the tree, or selected before - then the plane, as the new sketch takes it;
/// the sketch moves as soon as both are filled.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("act-move-sketch")),
        icon: IconRef::Glyph(qymcad_tool::ItemGlyph::Move),
        help: article("sketch/index")?,
    };
    let mut sketch = slot(
        keys.sketch.clone(),
        SlotWords { ask: key!("part-move-sketch-pick"), readout: key!("opt-selected-n") },
        Vec::new(),
    );
    sketch.rows = vec![RowKind::Sketch];
    let mut plane = slot(
        keys.plane.clone(),
        SlotWords { ask: key!("msg-move-sketch"), readout: key!("opt-selected-n") },
        vec![WantKind::Plane, WantKind::Face],
    );
    plane.rows = vec![RowKind::Plane];
    plane.wants.scope = PickScope::AnyVisible;
    Ok(ToolSpec {
        flow: Flow::Action,
        slots: vec![sketch, plane],
        ends: Ends::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::InputsOnly,
        ..command_spec(tool_id(&bench()?, SKETCH_SEAT)?, head, ProductKind::Operation(OpKind::Sketch))
    })
}

/// The sketch a value of the sketch slot names: the sketch of its row.
fn sketch_of(value: &SlotValue) -> Option<qymcad_doc::Id<SketchRec>> {
    let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Sketch(sketch)), sub: _ }) = value else { return None };
    Some(*sketch)
}

impl Hooks for Keys {
    fn start(&self, spec: &ToolSpec, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(spec, start))
    }

    /// The plane is taken as the new sketch takes it: a face that is not flat is refused in words, a face of another
    /// part only while the person designs in context.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = flat_plane_hit(usual::fill_by_wants(spec, state, pick), &self.plane, read);
        if let HitAnswer::Fill(put) = &answer
            && put.slot == self.plane
            && !own_face(&put.value, read)
            && !in_context(read)
        {
            return HitAnswer::Refuse(refused(key!("part-sketch-needs-in-context"), RefusalPlace::Whole));
        }
        answer
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(sketch) = inputs.items(&self.sketch).first().and_then(sketch_of) else {
            return Draft::Waiting(Wanted::Slot(self.sketch.clone()));
        };
        let held = inputs.items(&self.plane).first();
        let taken = held.filter(|value| own_face(value, read) || in_context(read));
        let Some(seat) = taken.and_then(|value| seat_of(value, read)) else {
            return Draft::Waiting(Wanted::Slot(self.plane.clone()));
        };
        let request = OpRequest::Sketch(SketchOp::ReplaceSeat(ReplaceSeat { sketch, seat }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    /// A sketch is entered, not reopened: the tool reopens nothing, and a target handed to it is refused.
    fn reopen(&self, _spec: &ToolSpec, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }
}

/// The name of the sketch of the block, as the tree shows it.
const SKETCH_NAME: &str = "Sketch 1";

/// A point of the square XZ is drawn as (half side 60 about the origin), 40 above the top of the block: the line of
/// sight through it meets the plane and passes the block, which a body taken before a plane would otherwise stop.
const ON_XZ: Point3 = Point3 { x: 30.0, y: 0.0, z: 50.0 };

/// The block moved onto XZ: its sketch lies along X and up Z, the extrusion of 10 runs along the plane's normal -Y,
/// so the block stands 40 x 10 x 30 from (0, -10, 0).
fn on_xz() -> Outcome {
    body(
        Size { volume: BLOCK.width * BLOCK.depth * BLOCK.height, faces: 6, edges: 12 },
        Corners {
            low: Point3 { x: 0.0, y: -BLOCK.height, z: 0.0 },
            high: Point3 { x: BLOCK.width, y: 0.0, z: BLOCK.depth },
        },
    )
}

/// The contract: the sketch of the block (40 x 30 on XY, extruded 10) clicked in the tree, then the plane XZ in the
/// view; the sketch lies on XZ and the block is built again there. A click on nothing refused.
fn contract() -> Result<ToolContract, PartFault> {
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool_id(&bench()?, SKETCH_SEAT)?,
        fixture: fixture("block")?,
        picks: vec![Aim::Named(SKETCH_NAME.to_owned()), Aim::Space(ON_XZ)],
        wrong: vec![WrongAim { aim: Aim::Space(NOWHERE), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: on_xz(),
        node: None,
        undo: Some(builtin(key!("op-sketch-replace-seat"))),
        undo_steps: 1,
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
    Ok(super::Made { tool: std::sync::Arc::new(tool()?), contract: contract()? })
}
