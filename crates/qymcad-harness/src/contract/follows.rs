//! THE POINTS OF FOLLOWING: a node follows a change made upstream of it (a sketch dimension, a node before it, a
//! parameter), and a node laid downstream follows a change of the node itself.

use qymcad_doc::AnyId;
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{FieldValue, OpField, UpstreamChange};

use super::flow::{Run, outcome_faults};
use super::points::Done;
use super::{Gap, PointFault};
use crate::check::StepKind;
use crate::error::DriverError;
use crate::person::ToolUse;

impl Run<'_> {
    /// The node follows a change upstream: a node before it reopened and given a number.
    pub(super) fn upstream(&mut self) -> Result<Done, DriverError> {
        let Some(upstream) = self.contract.upstream.clone() else { return self.nothing() };
        if let UpstreamChange::SketchDimension { to } = upstream.change {
            return self.upstream_dimension(to, &upstream.outcome);
        }
        let UpstreamChange::Node { kind, field, to } = upstream.change.clone() else {
            return Ok(Done::Gap(Gap::NoParameterPlace));
        };
        let before = self.applied()?;
        self.down()?;
        let made = self.driver.last_node(self.contract.node)?;
        let node = self.driver.harness().read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .filter(|node| node.kind.code() == kind && AnyId::Node(node.id) != made)
                .last()
                .map(|node| node.id)
        });
        let node = node.flatten().ok_or(DriverError::NoSuchNode { kind })?;
        self.open_row(AnyId::Node(node))?;
        let key = self
            .driver
            .harness()
            .held(|tool| {
                tool.spec
                    .fields
                    .iter()
                    .find(|spec| spec.value == FieldValue::Op(OpField::Feature { kind, field }))
                    .map(|spec| spec.key.clone())
            })
            .flatten()
            .ok_or(DriverError::NoSuchNode { kind })?;
        self.type_number(&key, to)?;
        self.enter()?;
        self.down()?;
        let faults = outcome_faults(self.driver, &upstream.outcome, &before);
        Ok(Done::of(faults))
    }

    /// A node downstream follows a change of this one.
    pub(super) fn dependency(&mut self) -> Result<Done, DriverError> {
        let Some(dependency) = self.contract.dependency.clone() else { return self.nothing() };
        let downstream = if let Some(laid) = &dependency.laid {
            let values = laid
                .values
                .iter()
                .map(|typed| crate::person::Typed { field: typed.field.clone(), text: format!("{}", typed.value) })
                .collect();
            ToolUse::of(laid.tool.clone(), laid.picks.clone(), values)
        } else {
            let contracts = self.driver.harness().contracts();
            let Some(other) = contracts.iter().find(|other| other.node == Some(dependency.follows)) else {
                return Ok(Done::Gap(Gap::NoDownstreamTool));
            };
            ToolUse::of(other.tool.clone(), other.picks.clone(), Vec::new())
        };
        let changes: Vec<qymcad_tool::FieldCase> =
            self.contract.reopened.iter().chain(&self.contract.typical).cloned().collect();
        let before = self.applied()?;
        self.down()?;
        // a tool a click on the selection took leaves the selection standing when it is put down: a person lets it go
        // with Esc, the selection with it, before taking the next tool - else the next tool takes what is selected
        if matches!(self.contract.taken, qymcad_tool::TakenBy::Grab(_)) {
            self.driver.clear_selection()?;
        }
        let this = self.driver.last_node(self.contract.node)?;
        // a node of another part than the one worked in (the mirrored copy of a part, made from the assembly) is
        // followed in its part: a person steps into it before laying a node of the Part after it
        let part = self.driver.harness().read(|read| {
            let AnyId::Node(node) = this else { return None };
            let part = read.doc().node(node)?.part;
            let worked_in = qymcad_ops::component_worked_in(read.doc(), read.context());
            (part != worked_in && downstream.tool.bench != self.spec.id.bench).then_some(part)
        });
        if let Some(part) = part.flatten() {
            self.open_row(AnyId::Component(part))?;
        }
        self.use_tool(&downstream)?;
        // A sketch laid downstream is open after it: a line is drawn in it - a new sketch left empty is taken back as
        // no sketch asked for - and it is finished before the node is reopened.
        if self.driver.view()?.sketch.is_some() {
            let line = self.driver.tool("sketch", qymcad_tool::code!("line"))?;
            let ends = vec![
                qymcad_tool::Aim::Sheet(qymcad_math::Point2 { x: 1.0, y: 1.0 }),
                qymcad_tool::Aim::Sheet(qymcad_math::Point2 { x: 4.0, y: 2.0 }),
            ];
            let drawn = self.driver.use_tool(&ToolUse::drawn(line, ends));
            self.watched("a line drawn in the sketch laid downstream", StepKind::Edit, drawn)?;
            let finished = self.driver.finish_open();
            self.watched("the sketch finished", StepKind::Edit, finished)?;
        }
        if !changes.is_empty() {
            self.open_row(this)?;
            // the first value the node reopened shows: a datum axis laid along an edge shows no number, and is
            // reopened and applied with none typed
            if let Some(change) = changes.iter().find(|case| self.shows(&case.field)) {
                self.type_number(&change.field, change.typical)?;
            }
            self.enter()?;
            self.down()?;
        }
        let faults = outcome_faults(self.driver, &dependency.outcome, &before);
        Ok(Done::of(faults))
    }
}

impl Run<'_> {
    /// WHAT IT STANDS ON DELETED: the first record the node made reads and does not hold itself - a node before it,
    /// or the sketch of a contour it reads - deleted from the tree alone as a person deletes it (its row, Delete, the
    /// question answered yes) leaves the node red; one Ctrl+Z gives the base back and the node built.
    pub(super) fn base_gone(&mut self) -> Result<Done, DriverError> {
        self.applied()?;
        self.down()?;
        let made = self.driver.last_node(self.contract.node)?;
        let AnyId::Node(made_id) = made else { return Ok(Done::Gap(Gap::NoBaseToDelete)) };
        let base = self.driver.harness().read(|read| {
            let doc = read.doc();
            let node = doc.timeline().node(made_id)?;
            let held = qymcad_doc::held_by(&node.kind);
            node.kind.refs().ids().filter(|id| Some(*id) != held && *id != made).find_map(|id| {
                if matches!(id, AnyId::Node(_) | AnyId::Sketch(_)) {
                    Some(id)
                } else if matches!(id, AnyId::Contour(_)) {
                    doc.sketch_of(id).map(AnyId::Sketch)
                } else {
                    None
                }
            })
        });
        let Some(base) = base.flatten() else { return Ok(Done::Gap(Gap::NoBaseToDelete)) };
        let picked = self.driver.select_row(base);
        self.watched("the row of the base picked", StepKind::Edit, picked)?;
        let pressed = self.driver.key(egui::Key::Delete);
        self.watched("Delete", StepKind::Edit, pressed)?;
        self.enter()?;
        let mut faults = Vec::new();
        if self.stands(base) {
            faults.push(PointFault::BaseNotGone);
        }
        if !self.red_with_cause(made_id) {
            faults.push(PointFault::BaseGoneNotRed);
        }
        self.undo_once()?;
        if !self.stands(base) {
            faults.push(PointFault::BaseNotBack);
        } else if !self.built(made_id) {
            faults.push(PointFault::BaseBackRed);
        }
        Ok(Done::of(faults))
    }

    /// Whether `record` is in the document.
    fn stands(&self, record: AnyId) -> bool {
        self.driver.harness().read(|read| read.doc().holds(record)).unwrap_or(false)
    }

    /// Whether `node` stands built in the derived data.
    fn built(&self, node: qymcad_doc::Id<qymcad_doc::Node>) -> bool {
        self.driver
            .harness()
            .read(|read| read.derived().node(node).is_some_and(|derived| derived.outcome == NodeOutcome::Built))
            .unwrap_or(false)
    }

    /// Whether `node` stands red in the derived data with the refusal that says why.
    pub(super) fn red_with_cause(&self, node: qymcad_doc::Id<qymcad_doc::Node>) -> bool {
        self.driver
            .harness()
            .read(|read| {
                read.derived().node(node).is_some_and(|derived| {
                    matches!(derived.outcome, NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. })
                })
            })
            .unwrap_or(false)
    }
}

/// How many nodes back the sketch a node reads is looked for: a fillet on a chamfer on an extrusion is three.
const NODES_WALKED: u32 = 16;

impl Run<'_> {
    /// THE NODE FOLLOWS A DIMENSION OF ITS SKETCH: the sketch the node reads, itself or through the nodes it stands on,
    /// opened from its row; its first dimension's caption double-clicked as a person does it, `to` typed and Enter;
    /// the sketch finished; the node makes `outcome`.
    fn upstream_dimension(&mut self, to: f64, outcome: &qymcad_tool::Outcome) -> Result<Done, DriverError> {
        let before = self.applied()?;
        self.down()?;
        let made = self.driver.last_node(self.contract.node)?;
        let Some(sketch) = self.sketch_read_by(made) else { return Ok(Done::Gap(Gap::NoDimensionPlace)) };
        self.open_row(AnyId::Sketch(sketch))?;
        if self.driver.view()?.sketch != Some(sketch) {
            return Ok(Done::of(vec![PointFault::DoorShut { door: "the double-click on the row of a sketch" }]));
        }
        let caption = self
            .driver
            .harness()
            .laid_over()
            .into_iter()
            .filter(|element| element.shown == qymcad_pick::Showing::Shown)
            .find_map(|element| match (element.role, element.shape) {
                (qymcad_pick::ElementRole::Dimension(_), qymcad_pick::HitShape::Label(label)) => Some(label.centre),
                (_, _) => None,
            });
        let Some(caption) = caption else { return Ok(Done::Gap(Gap::NoDimensionPlace)) };
        let clicked = self.driver.double_click(qymcad_ui::pos_of(caption));
        self.watched("the caption of a dimension double-clicked", StepKind::Edit, clicked)?;
        // the double-click reopens the dimension itself: a tool in hand editing a record, its first field shown
        let key = self
            .driver
            .harness()
            .held(|tool| {
                (tool.state.editing.kind() == qymcad_tool::EditingKind::Existing)
                    .then(|| tool.shown_fields().first().map(|spec| spec.key.clone()))
                    .flatten()
            })
            .flatten();
        let Some(key) = key else {
            return Ok(Done::of(vec![PointFault::DoorShut { door: "the double-click on the caption of a dimension" }]));
        };
        self.type_number(&key, to)?;
        self.enter()?;
        let finished = self.driver.finish_open();
        self.watched("the sketch finished", StepKind::Edit, finished)?;
        let faults = outcome_faults(self.driver, outcome, &before);
        Ok(Done::of(faults))
    }

    /// The sketch `node` reads, itself or through the nodes it stands on, nearest first.
    fn sketch_read_by(&self, node: AnyId) -> Option<qymcad_doc::Id<qymcad_doc::SketchRec>> {
        self.driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                let mut at = node;
                for _ in 0..NODES_WALKED {
                    let AnyId::Node(id) = at else { return None };
                    let refs = doc.timeline().node(id)?.kind.refs();
                    let read =
                        refs.ids().find_map(|id| if let AnyId::Sketch(s) = id { Some(s) } else { doc.sketch_of(id) });
                    if read.is_some() {
                        return read;
                    }
                    at = refs.ids().find(|id| matches!(id, AnyId::Node(_)) && *id != at)?;
                }
                None
            })
            .flatten()
    }
}
