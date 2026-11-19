//! The tool of the group that lays no shape of clicks: the construction switch. The one job owned here: what it
//! takes and asks for. The arrow is no tool: its command is an action that puts the tool in hand down.
//!
//! Construction turns the curves taken into construction aids, or back: one state for the whole set, construction
//! while any of it is geometry, geometry once all of it is construction. Reported behaviour: a polygon - six sides and
//! its construction circle - turned geometry or construction by the order it was picked in. What was selected before
//! is taken at once; with nothing selected the tool waits for curves.

use qymcad_doc::{EntityUse, Refusal};
use qymcad_ops::{OpRequest, SetUse, SketchOp};
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_tool::{
    After, AfterApply, Back, BoxLayout, BoxPlace, Derived, Draft, Ends, Flow, Follow, HitAnswer, Made, Need, OpKind,
    Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember, ReopenTarget, Reset, Shown, SlotKey,
    SlotSpec, Takes, TakesBefore, Tool, ToolRead, ToolSpec, ToolStart, ToolState, usual,
};

use super::frame::{head, named, open_sketch, tool_id};
use crate::common::curves;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The construction switch.
pub(super) struct ConstructionTool {
    spec: ToolSpec,
    curves: SlotKey,
}

impl ConstructionTool {
    /// The tool, its names checked.
    pub(super) fn new() -> Result<ConstructionTool, KitFault> {
        let curves = named("curves", SlotKey::new)?;
        let spec = ToolSpec {
            id: tool_id(SketchTool::Construction)?,
            head: head(SketchTool::Construction)?,
            flow: Flow::Action,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: curves.clone(),
                ask: MessageKey::Builtin(key!("sk-click-curve")),
                readout: MessageKey::Builtin(key!("opt-selected-n")),
                wants: Wants { kinds: vec![WantKind::Sketch(SketchKind::Curve)], scope: PickScope::InContext },
                rows: Vec::new(),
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
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(ConstructionTool { spec, curves })
    }
}

impl Tool for ConstructionTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        open_sketch(read)?;
        Ok(usual::start_from_selection(&self.spec, start))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// One state for the whole set: construction while any curve taken is geometry, geometry once all are
    /// construction.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Ok(sketch_id) = open_sketch(read) else {
            return Draft::Waiting(qymcad_tool::Wanted::Slot(self.curves.clone()));
        };
        let entities = curves(inputs.items(&self.curves));
        let any_geometry = read.doc.sketch(sketch_id).is_some_and(|sketch| {
            entities.iter().filter_map(|id| sketch.entities.get(*id)).any(|entity| entity.usage == EntityUse::Geometry)
        });
        let usage = if any_geometry { EntityUse::Construction } else { EntityUse::Geometry };
        let op = SetUse { sketch: sketch_id, entities, usage };
        Draft::Ready(Product::Operation(Box::new(OpRequest::Sketch(SketchOp::SetConstruction(op)))))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, &read.doc)
    }
}
