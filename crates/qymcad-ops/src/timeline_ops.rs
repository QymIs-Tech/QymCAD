//! The changes of the timeline as a list ([`TimelineOp`]): the rollback bar, the on/off switch of a node, the order,
//! names, the regions a profile node takes, and delete by the one delete policy.
//!
//! The order of building is kept by the timeline's own write guard ([`qymcad_doc::TimelineEdit`]): a reorder that
//! would put a node before something it reads is refused there, with the order left as it was, and the check of a
//! reorder is that guard's check door ([`check_reorder`]), so the refusal is known before Enter. Delete takes the node,
//! the record it holds a place for (a sketch, a datum, a pattern of components) and what is part of them; what only
//! reads the node stays and turns red, unless the cascade is asked for (see `crate::remove`).

use qymcad_doc::{
    AnyId, BodyChange, BodyRef, BodySlot, ContourRec, DocView, Edit, FeatureKind, Id, Name, Node, NodeState, OpName,
    PrismFeature, Refusal, RefusalPlace, RevolveFeature, RollbackBar, SweepFeature, check_reorder,
};
use qymcad_phrase::{Phrase, key};

use crate::operation::{refused_first, said};
use crate::remove::{deletion, remove_all};
use crate::{
    Applied, ApplyCtx, Cascade, CheckCtx, Cost, DeleteNode, NodeStateChange, OpEffect, OpIntent, Operation, RenameBody,
    RenameRec, Reorder, SetFill, TimelineOp,
};

impl Operation for TimelineOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        let view = *view;
        let phrase = match self {
            // the step names of the bar and the switch are the released window's words, with no name in them
            TimelineOp::SetBar(RollbackBar::AtEnd) => Phrase::new(key!("status-rollback-clear")),
            TimelineOp::SetBar(RollbackBar::AtStart | RollbackBar::After(_)) => Phrase::new(key!("status-rollback")),
            TimelineOp::SetState(NodeStateChange { state: NodeState::Active, .. }) => {
                Phrase::new(key!("status-op-enabled"))
            }
            TimelineOp::SetState(NodeStateChange { state: NodeState::Suppressed, .. }) => {
                Phrase::new(key!("status-op-suppressed"))
            }
            TimelineOp::Reorder(Reorder { node, .. }) => Phrase::new(key!("op-reorder-node"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(*node))),
            // the released window's words: an operation is renamed as an operation, a sketch or a datum as a row
            TimelineOp::Rename(RenameRec { id, .. }) => Phrase::new(match view.node(*id).map(|n| &n.kind) {
                Some(FeatureKind::Sketch(_) | FeatureKind::Plane(_) | FeatureKind::Point(_) | FeatureKind::Axis(_)) => {
                    key!("status-rename")
                }
                _ => key!("status-rename-op"),
            }),
            // the released window renamed a body in its row as it renamed any row
            TimelineOp::RenameBody(_) => Phrase::new(key!("status-rename")),
            // the step names of a delete are the released window's words, by what the node holds a place for
            TimelineOp::Delete(DeleteNode { node, .. }) => Phrase::new(match view.node(*node).map(|n| &n.kind) {
                Some(FeatureKind::Sketch(_)) => key!("status-delete-sketch"),
                Some(FeatureKind::Plane(_)) => key!("status-plane-delete"),
                Some(FeatureKind::Point(_)) => key!("status-delete-point"),
                Some(FeatureKind::Axis(_)) => key!("status-axis-delete"),
                _ => key!("status-delete-feature"),
            }),
            TimelineOp::SetFill(SetFill { node, .. }) => {
                Phrase::new(key!("op-set-fill")).with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(*node)))
            }
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            // What is built past the bar, of a node switched off or of other regions comes and goes.
            TimelineOp::SetBar(_) | TimelineOp::SetState(_) | TimelineOp::Delete(_) | TimelineOp::SetFill(_) => {
                OpEffect::Topology
            }
            TimelineOp::Reorder(_) | TimelineOp::Rename(_) | TimelineOp::RenameBody(_) => OpEffect::Structure,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            TimelineOp::SetBar(_)
            | TimelineOp::SetState(_)
            | TimelineOp::Reorder(_)
            | TimelineOp::Delete(_)
            | TimelineOp::SetFill(_) => Cost::Heavy,
            TimelineOp::Rename(_) | TimelineOp::RenameBody(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            TimelineOp::SetBar(_)
            | TimelineOp::SetState(_)
            | TimelineOp::Reorder(_)
            | TimelineOp::Rename(_)
            | TimelineOp::RenameBody(_)
            | TimelineOp::Delete(_)
            | TimelineOp::SetFill(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = &ctx.view;
        let view = *view;
        match self {
            TimelineOp::SetBar(bar) => match bar {
                RollbackBar::After(node) => absent(view, *node),
                RollbackBar::AtStart | RollbackBar::AtEnd => None,
            },
            TimelineOp::SetState(NodeStateChange { node, .. }) | TimelineOp::Delete(DeleteNode { node, .. }) => {
                absent(view, *node)
            }
            TimelineOp::Reorder(Reorder { node, to }) => check_reorder(&view, *node, *to).err(),
            TimelineOp::Rename(RenameRec { id, name, .. }) => absent(view, *id).or_else(|| match name {
                Name::Given(text) if text.trim().is_empty() => {
                    Some(said(Phrase::new(key!("name-empty")), RefusalPlace::Record(AnyId::Node(*id))))
                }
                Name::Given(_) | Name::Auto(_) => None,
            }),
            TimelineOp::RenameBody(RenameBody { body, name }) => absent(view, body.node).or_else(|| match name {
                Name::Given(text) if text.trim().is_empty() => {
                    Some(said(Phrase::new(key!("name-empty")), RefusalPlace::Record(AnyId::Node(body.node))))
                }
                Name::Given(_) | Name::Auto(_) => None,
            }),
            TimelineOp::SetFill(fill) => absent(view, fill.node).or_else(|| fill_refusal(view, fill)),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_timeline(self, edit, ctx)
    }
}

/// Writes a change of the timeline. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of the timeline's write guard: a node gone, an order that would put a node before what it reads.
pub(crate) fn apply_timeline(op: &TimelineOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        TimelineOp::SetBar(bar) => edit.timeline().set_bar(*bar)?,
        TimelineOp::SetState(NodeStateChange { node, state }) => edit.timeline().set_state(*node, *state)?,
        TimelineOp::Reorder(Reorder { node, to }) => edit.timeline().reorder(*node, *to)?,
        TimelineOp::Rename(RenameRec { id, name, .. }) => {
            edit.timeline().set_name(*id, name.clone())?;
            rename_datum(edit, *id, name);
        }
        TimelineOp::RenameBody(RenameBody { body, name }) => edit.body_marks().set_name(*body, name.clone()),
        TimelineOp::Delete(DeleteNode { node, dependents }) => {
            let part = edit.view().node(*node).map(|n| n.part);
            let doomed = deletion(edit.view().as_view(), &[AnyId::Node(*node)], *dependents);
            // the faces of other parts the nodes deleted read, whose references go unless something else reads them
            let view = edit.view().as_view();
            let dropped: Vec<qymcad_doc::FaceRef> = doomed
                .iter()
                .filter_map(|id| if let AnyId::Node(n) = id { view.node(*n) } else { None })
                .flat_map(|n| crate::assembly::faces_read(&n.kind))
                .collect();
            // deleted alone, a node that carried a body on hands every reader of its body the body it stood on, as it
            // does switched off: the chamfer below goes on chamfering, a sketch on its face stands on that face below;
            // a node with no body under it freezes the sketches on its faces where the faces were last
            let mut made = Vec::new();
            if matches!(dependents, Cascade::Alone) {
                match ctx.facts.passed_on(edit.view().as_view(), *node) {
                    Some(to) => {
                        edit.hand_body_on(BodyChange { from: BodyRef { node: *node, slot: BodySlot::OWN }, to });
                    }
                    None => made = crate::assembly::freeze_face_readers(edit, ctx.facts, *node)?,
                }
            }
            remove_all(edit, &doomed)?;
            // a reference to an edge of another part no node of the part reads any more goes with its last reader
            if let Some(part) = part {
                let after = crate::assembly::HoldAfter { part, written: None, dropped };
                let _made = crate::assembly::hold_edge_refs(edit, &after)?;
            }
            return Ok(Applied { made, removed: doomed.into_iter().collect() });
        }
        TimelineOp::SetFill(SetFill { node, profiles }) => {
            let kind = edit.view().node(*node).map(|n| with_profiles(&n.kind, profiles));
            match kind {
                Some(Some(kind)) => edit.timeline().replace_kind(*node, kind)?,
                Some(None) | None => return Err(Refusal::gone(AnyId::Node(*node))),
            }
        }
    }
    Ok(Applied::in_place())
}

/// THE RECORD OF A DATUM NODE takes the node's new name: the row and the card of a datum show the record's name, and
/// the node and its record never go by two names. Any other node holds no named record of its own here (a sketch is
/// renamed by its own request beside this one, `crate::rename_request`).
fn rename_datum(edit: &mut Edit<'_>, node: Id<Node>, name: &Name) {
    let kind = edit.view().node(node).map(|n| n.kind.clone());
    match kind {
        Some(FeatureKind::Plane(plane)) => {
            if let Some(record) = edit.planes().get_mut(plane) {
                record.name = name.clone();
            }
        }
        Some(FeatureKind::Point(point)) => {
            if let Some(record) = edit.points().get_mut(point) {
                record.name = name.clone();
            }
        }
        Some(FeatureKind::Axis(axis)) => {
            if let Some(record) = edit.axes().get_mut(axis) {
                record.name = name.clone();
            }
        }
        _ => {}
    }
}

/// Why the profiles of a fill are refused: the node takes no regions, none is given, a contour is gone, or they lie
/// in more than one sketch.
fn fill_refusal(view: DocView<'_>, fill: &SetFill) -> Option<Refusal> {
    let at = RefusalPlace::Record(AnyId::Node(fill.node));
    let profiled = view.node(fill.node).is_some_and(|n| with_profiles(&n.kind, &fill.profiles).is_some());
    if !profiled {
        return Some(said(Phrase::new(key!("fill-not-profiled")), at));
    }
    if fill.profiles.is_empty() {
        return Some(said(Phrase::new(key!("fill-empty")), at));
    }
    let mut sketches = Vec::new();
    for contour in &fill.profiles {
        match view.sketch_of(AnyId::Contour(*contour)) {
            Some(sketch) if !sketches.contains(&sketch) => sketches.push(sketch),
            Some(_) => {}
            None => {
                return Some(Refusal::gone(AnyId::Contour(*contour)));
            }
        }
    }
    (sketches.len() > 1).then(|| said(Phrase::new(key!("fill-many-sketches")), at))
}

/// The kind with its regions replaced, for the kinds that take regions.
fn with_profiles(kind: &FeatureKind, profiles: &[Id<ContourRec>]) -> Option<FeatureKind> {
    let mut kind = kind.clone();
    match &mut kind {
        FeatureKind::Prism(PrismFeature { profiles: held, .. })
        | FeatureKind::Revolve(RevolveFeature { profiles: held, .. })
        | FeatureKind::Sweep(SweepFeature { profiles: held, .. }) => profiles.clone_into(held),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => return None,
    }
    Some(kind)
}

/// `None` when the node exists, else the refusal that it is gone.
fn absent(view: DocView<'_>, node: Id<Node>) -> Option<Refusal> {
    view.node(node).is_none().then(|| Refusal::gone(AnyId::Node(node)))
}
