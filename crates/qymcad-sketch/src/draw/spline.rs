//! The spline tool: clicks lay the nodes of a curve through them; a click back on the first node, once three nodes
//! are laid, closes it and lays it; otherwise the spline is laid when a double click, Enter or Esc finishes the
//! drawing on the nodes clicked so far (Esc with fewer than two nodes steps back the last one). The one job owned here:
//! the nodes of a spline and whether it closes.
//!
//! The second click of the double click lands on the node the first one laid and adds nothing, so the spline does not
//! end on two nodes at one place; a click is on a node when it stands on that point of the sketch or within the reach
//! of the pick of it. The curve through the nodes is the operation's: a natural spline by chord length, smooth to the
//! second derivative.

use qymcad_doc::{Id, SketchRec, SplineEnds};
use qymcad_ops::{Shape, SplineBy, Spot};
use qymcad_phrase::{MessageKey, key};
use qymcad_tool::{
    AfterApply, Back, BoxKeyboard, Derived, Draft, Drawing, FactKey, Finish, HitAnswer, Lays, Need, OpKind, Pick,
    ProductKind, Reset, Shown, SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, ToolRead, ToolSpec, ToolState, Wanted,
    code, usual,
};

use super::frame::{DrawKinds, DrawParts, ShapeRule, drawing_spec, head, named, tool_id};
use super::snap;
use crate::common::point_wants;
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The fewest nodes a closed spline is laid through: with fewer the loop has no inside.
const LEAST_CLOSED: usize = 3;

/// The fewest nodes of any spline.
const LEAST_OPEN: usize = 2;

/// The fact of a spline closed by the click on its first node.
const CLOSED: FactKey = FactKey::of(code!("closed"));

/// The spline tool.
pub(super) struct SplineRule {
    spec: ToolSpec,
    kinds: DrawKinds,
    nodes: SlotKey,
}

impl SplineRule {
    /// The tool, its names checked.
    pub(super) fn new(kinds: DrawKinds) -> Result<SplineRule, KitFault> {
        let nodes = named("nodes", SlotKey::new)?;
        let parts = DrawParts {
            id: tool_id(SketchTool::Spline)?,
            head: head(SketchTool::Spline)?,
            drawing: Drawing { lays: Lays::AtFinish, finish: Finish::DoubleClick },
            modes: Vec::new(),
            slots: vec![SlotSpec {
                key: nodes.clone(),
                ask: MessageKey::Builtin(key!("tb-spline-hint")),
                readout: MessageKey::Builtin(key!("opt-selected-n")),
                wants: point_wants(),
                rows: Vec::new(),
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::Never,
                reset: Reset::Never,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            after_apply: AfterApply::Fresh,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
        };
        Ok(SplineRule { spec: drawing_spec(parts, &kinds), kinds, nodes })
    }
}

/// Whether the spline of `state` is closed.
fn closed(state: &ToolState) -> bool {
    state.facts.contains(&CLOSED)
}

impl ShapeRule for SplineRule {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::Stays
    }

    fn kinds(&self) -> &DrawKinds {
        &self.kinds
    }

    fn draft(&self, state: &ToolState, read: &ToolRead<'_>, sketch: Id<SketchRec>) -> Draft {
        let nodes: Vec<Spot> = state.values(&self.nodes).iter().filter_map(snap::spot).collect();
        if nodes.len() < LEAST_OPEN {
            return Draft::Waiting(Wanted::Slot(self.nodes.clone()));
        }
        let ends = if closed(state) { SplineEnds::Closed } else { SplineEnds::Open };
        self.kinds.draw(sketch, Shape::Spline(SplineBy { nodes, ends }), state, read)
    }

    /// The first node is a vertex of the snap once a click back on it closes the spline.
    /// Reported behaviour of the released program
    /// before it did: the start of the spline was hard to hit.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let held = state.values(&self.nodes);
        let first = held.first().filter(|_| held.len() >= LEAST_CLOSED && !closed(state));
        let closes_at = match first {
            Some(SlotValue::Sheet(point)) => Some(point.at),
            Some(SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_)) | None => None,
        };
        Derived { closes_at, ..Derived::default() }
    }

    /// A click on the first node closes the spline once enough nodes are laid, and lays it; a click on the last node
    /// adds nothing; a closed spline takes no more.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let value = snap::sheet_value(pick, read, self.kinds.snapping(state));
        if closed(state) {
            return HitAnswer::Pass;
        }
        let held = state.values(&self.nodes);
        let clicked = value.as_ref().and_then(snap::spot);
        if held.last().is_some_and(|last| snap::on_held(pick, clicked, last)) {
            return HitAnswer::Pass;
        }
        if held.len() >= LEAST_CLOSED && held.first().is_some_and(|first| snap::on_held(pick, clicked, first)) {
            let mut next = state.clone();
            next.facts.insert(CLOSED);
            return HitAnswer::Finish(Box::new(next));
        }
        snap::fill_point(&self.spec, state, value)
    }

    /// Esc lays the spline on the nodes clicked so far, as a double click does; with fewer than two nodes it steps
    /// back the last one, and with none the tool is put down.
    fn back(&self, state: &ToolState) -> Back {
        if state.values(&self.nodes).len() >= LEAST_OPEN {
            return Back::Finish(Box::new(state.clone()));
        }
        usual::release_every_pick(&self.spec, state)
    }
}
