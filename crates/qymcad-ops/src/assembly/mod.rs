//! The behaviour of the requests of the Assembly workbench ([`AssemblyOp`]) and the assembly side of the settle.
//!
//! - `impl Operation for AssemblyOp`: the step name of every variant (`names`), its effect, cost and intent, and THE
//!   check of its input, routed to the module that owns the variant: the component tree (`tree`), joints and
//!   connectors (`joints`), mates and relations (`mates`), patterns of components (`patterns`), references into other
//!   components (`refs`).
//! - `apply_assembly`: the write of every variant through [`qymcad_doc::Edit::components`] and the stores of
//!   connectors, joints, mates, relations, patterns and references. Every delete goes through `crate::remove`, the one
//!   delete policy of the program.
//! - What the checks and the writes read besides the records comes through [`CheckCtx`] and [`ApplyCtx`]: the active
//!   context a joint is made in, where the last solve put the components and the connectors, the free place beside a
//!   part a clone stands at, the last place of a face a broken reference freezes its sketches on, and the table of
//!   names the copies of a pattern carry.
//! - `materialise_counts`: lays the copies of patterns of components from their evaluated counts (`patterns`).

use qymcad_doc::{AnyId, ComponentKind, ComponentMove, DocView, Edit, Evaluation, OpName, Refusal, RefusalPlace};
use qymcad_math::Placement;
use qymcad_phrase::Phrase;

use crate::operation::{refused_first, said};
use crate::seen::seen_world;
use crate::{Applied, ApplyCtx, AssemblyOp, Cascade, CheckCtx, Cost, DerivedFacts, OpEffect, OpIntent, Operation};

mod context;
mod dragged;
mod joints;
mod lead;
mod limits;
mod mates;
mod names;
mod patterns;
mod refs;
mod side;
mod stepped;
mod sweep;
mod tree;

pub use context::context_candidates;
pub use dragged::{
    DragDriveAsk, DrivenSlot, HandAsk, HandSlot, drag_slot, dragged_drive, drive_within, hand_slots, reading_in_units,
};
pub use joints::{
    LevelAsk, assembly_at, assembly_worked_in, component_worked_in, level_in, on_still_geometry, owner_at_level,
    part_under,
};
pub use lead::{DragLead, Grab, drag_lead};
pub use limits::{LimitEnd, LimitReached, limits_reached};
pub use mates::GROUP_FEWEST;
pub(crate) use refs::{
    DatumSeat, HeldOn, HoldAfter, boolean_tool_body, edge_axis_body, geometry_read, held_ref, hold_edge_refs,
    seat_on_datum, sources_read, stands_in_part, without_faces_read,
};
pub use refs::{faces_read, frozen_by_break, ties_of};
pub use side::{Reanchored, SideSeen, as_built_hold, side_between, side_choice, side_in_effect, side_reanchored};
pub use stepped::{placed_toward, seen_in_parent};
pub use sweep::{DriveSweep, SweepAsk, drive_sweep};
pub use tree::{MirrorImage, mirror_image, stay_where_solved};

impl Operation for AssemblyOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        OpName::new(names::step(self, *view))
    }

    fn effect(&self) -> OpEffect {
        match self {
            AssemblyOp::NewPart(_)
            | AssemblyOp::NewAssembly(_)
            | AssemblyOp::Clone(_)
            | AssemblyOp::Delete(_)
            | AssemblyOp::Reparent(_)
            | AssemblyOp::Group(_)
            | AssemblyOp::AddJoint(_)
            | AssemblyOp::DeleteJoint(_)
            | AssemblyOp::AddConnector(_)
            | AssemblyOp::DeleteConnector(_)
            | AssemblyOp::AddMate(_)
            | AssemblyOp::ChangeMate(_)
            | AssemblyOp::DeleteMate(_)
            | AssemblyOp::AddRelation(_)
            | AssemblyOp::DeleteRelation(_)
            | AssemblyOp::Pattern(_)
            | AssemblyOp::DeletePattern(_)
            | AssemblyOp::MirrorPart(_)
            | AssemblyOp::AddExternalRef(_)
            | AssemblyOp::BreakExternalRef(_)
            | AssemblyOp::RemoveExternalRef(_) => OpEffect::Topology,
            AssemblyOp::Reorder(_)
            | AssemblyOp::Ground(_)
            | AssemblyOp::Visibility(_)
            | AssemblyOp::ContextMember(_)
            | AssemblyOp::Rename(_)
            | AssemblyOp::ChangeJoint(_)
            | AssemblyOp::ChangeConnector(_)
            | AssemblyOp::ChangeRelation(_) => OpEffect::Structure,
            AssemblyOp::Place(_) | AssemblyOp::Pull(_) => OpEffect::Values,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // Bodies are built for the copies, or bodies (and what reads them) go.
            AssemblyOp::Clone(_)
            | AssemblyOp::Delete(_)
            | AssemblyOp::Pattern(_)
            | AssemblyOp::DeletePattern(_)
            | AssemblyOp::MirrorPart(_)
            | AssemblyOp::BreakExternalRef(_)
            | AssemblyOp::RemoveExternalRef(_) => Cost::Heavy,
            // Records and the assembly solve only: no body is built by the kernel.
            AssemblyOp::NewPart(_)
            | AssemblyOp::NewAssembly(_)
            | AssemblyOp::Reparent(_)
            | AssemblyOp::Reorder(_)
            | AssemblyOp::Group(_)
            | AssemblyOp::Place(_)
            | AssemblyOp::Ground(_)
            | AssemblyOp::Visibility(_)
            | AssemblyOp::ContextMember(_)
            | AssemblyOp::Rename(_)
            | AssemblyOp::AddJoint(_)
            | AssemblyOp::ChangeJoint(_)
            | AssemblyOp::DeleteJoint(_)
            | AssemblyOp::AddConnector(_)
            | AssemblyOp::ChangeConnector(_)
            | AssemblyOp::DeleteConnector(_)
            | AssemblyOp::AddMate(_)
            | AssemblyOp::ChangeMate(_)
            | AssemblyOp::DeleteMate(_)
            | AssemblyOp::AddRelation(_)
            | AssemblyOp::ChangeRelation(_)
            | AssemblyOp::DeleteRelation(_)
            | AssemblyOp::AddExternalRef(_)
            | AssemblyOp::Pull(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            // What the assembly solve must hold after the step.
            AssemblyOp::AddJoint(_)
            | AssemblyOp::ChangeJoint(_)
            | AssemblyOp::ChangeConnector(_)
            | AssemblyOp::AddMate(_)
            | AssemblyOp::ChangeMate(_)
            | AssemblyOp::AddRelation(_)
            | AssemblyOp::ChangeRelation(_)
            | AssemblyOp::Pull(_) => OpIntent::Solves,
            AssemblyOp::NewPart(_)
            | AssemblyOp::NewAssembly(_)
            | AssemblyOp::Clone(_)
            | AssemblyOp::Delete(_)
            | AssemblyOp::Reparent(_)
            | AssemblyOp::Reorder(_)
            | AssemblyOp::Group(_)
            | AssemblyOp::Place(_)
            | AssemblyOp::Ground(_)
            | AssemblyOp::Visibility(_)
            | AssemblyOp::ContextMember(_)
            | AssemblyOp::Rename(_)
            | AssemblyOp::DeleteJoint(_)
            | AssemblyOp::AddConnector(_)
            | AssemblyOp::DeleteConnector(_)
            | AssemblyOp::DeleteMate(_)
            | AssemblyOp::DeleteRelation(_)
            | AssemblyOp::Pattern(_)
            | AssemblyOp::DeletePattern(_)
            | AssemblyOp::MirrorPart(_)
            | AssemblyOp::AddExternalRef(_)
            | AssemblyOp::BreakExternalRef(_)
            | AssemblyOp::RemoveExternalRef(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = ctx.view;
        // the insides of a copy of a sub-assembly are its source's
        if let Err(refusal) = tree::copy_guard(view, self) {
            return Some(refusal);
        }
        let checked = match self {
            AssemblyOp::NewPart(new) | AssemblyOp::NewAssembly(new) => tree::check_new(view, new),
            AssemblyOp::Clone(clone) => tree::check_clone(view, *clone),
            AssemblyOp::Delete(delete) => tree::movable(view, delete.component).map(drop),
            AssemblyOp::Reparent(reparent) => tree::check_reparent(view, *reparent),
            AssemblyOp::Reorder(reorder) => tree::check_reorder(view, *reorder),
            AssemblyOp::Group(group) => tree::check_group(view, group),
            AssemblyOp::Place(place) => tree::check_place(view, place),
            AssemblyOp::Ground(ground) => tree::check_ground(view, *ground),
            AssemblyOp::Visibility(visibility) => tree::check_visibility(view, *visibility),
            AssemblyOp::ContextMember(member) => context::check(view, *member),
            AssemblyOp::Rename(rename) => tree::check_rename(view, rename),
            AssemblyOp::Pull(pull) => tree::check_pull(view, pull),
            AssemblyOp::MirrorPart(mirror) => tree::check_mirror(view, *mirror),
            AssemblyOp::AddJoint(joint) => joints::check_add(view, ctx.context, joint),
            AssemblyOp::ChangeJoint(change) => joints::check_change(view, ctx.context, change),
            AssemblyOp::DeleteJoint(joint) => joints::check_in_context(view, ctx.context, *joint),
            AssemblyOp::AddConnector(connector) => joints::check_connector(view, connector),
            AssemblyOp::ChangeConnector(change) => joints::check_change_connector(view, change),
            AssemblyOp::DeleteConnector(connector) => joints::check_delete_connector(view, *connector),
            AssemblyOp::AddMate(mate) => mates::check_mate(view, &mate.kind),
            AssemblyOp::ChangeMate(change) => mates::check_change_mate(view, change),
            AssemblyOp::DeleteMate(mate) => mates::mate(view, *mate).map(drop),
            AssemblyOp::AddRelation(relation) => mates::check_relation(ctx, relation),
            AssemblyOp::ChangeRelation(change) => mates::check_change_relation(ctx, *change),
            AssemblyOp::DeleteRelation(relation) => mates::relation(view, *relation).map(drop),
            AssemblyOp::Pattern(spec) => patterns::check(ctx, spec),
            AssemblyOp::DeletePattern(pattern) => patterns::pattern(view, *pattern).map(drop),
            AssemblyOp::AddExternalRef(reference) => refs::check_add(view, reference),
            AssemblyOp::BreakExternalRef(reference) => refs::check_break(view, ctx.facts, *reference),
            AssemblyOp::RemoveExternalRef(reference) => refs::reference(view, *reference).map(drop),
        };
        checked.err()
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_assembly(self, edit, ctx)
    }
}

/// Writes an assembly request. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of a door of the document the write goes through: the component tree's guard, a store's id guard,
/// the timeline's order guard, a world placement that cannot be found.
pub(crate) fn apply_assembly(op: &AssemblyOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        AssemblyOp::NewPart(new) => tree::new_component(edit, new, ComponentKind::Part),
        AssemblyOp::NewAssembly(new) => tree::new_component(edit, new, ComponentKind::Assembly),
        AssemblyOp::Clone(clone) => tree::clone(edit, ctx, *clone),
        AssemblyOp::Delete(delete) => refs::delete_freezing(edit, ctx, delete),
        AssemblyOp::Reparent(reparent) => tree::reparent(edit, ctx, *reparent),
        AssemblyOp::Reorder(reorder) => tree::reorder(edit, *reorder),
        AssemblyOp::Group(group) => tree::group(edit, group),
        AssemblyOp::Place(place) => tree::place(edit, place),
        AssemblyOp::Ground(ground) => tree::ground(edit, *ground),
        AssemblyOp::Visibility(visibility) => tree::visibility(edit, *visibility),
        AssemblyOp::ContextMember(member) => context::apply(edit, *member),
        AssemblyOp::Rename(rename) => tree::rename(edit, rename),
        AssemblyOp::Pull(pull) => tree::pull(edit, pull),
        AssemblyOp::MirrorPart(mirror) => tree::mirror(edit, ctx, *mirror),
        AssemblyOp::AddJoint(joint) => joints::add(edit, ctx, joint),
        AssemblyOp::ChangeJoint(change) => joints::change(edit, ctx, change),
        AssemblyOp::DeleteJoint(joint) => remove_records(edit, AnyId::Joint(*joint), Cascade::Alone),
        AssemblyOp::AddConnector(connector) => joints::add_connector(edit, connector),
        AssemblyOp::ChangeConnector(change) => joints::change_connector(edit, ctx, change),
        AssemblyOp::DeleteConnector(connector) => remove_records(edit, AnyId::Connector(*connector), Cascade::Alone),
        AssemblyOp::AddMate(mate) => mates::add_mate(edit, &mate.kind),
        AssemblyOp::ChangeMate(change) => mates::change_mate(edit, change),
        AssemblyOp::DeleteMate(mate) => remove_records(edit, AnyId::Mate(*mate), Cascade::Alone),
        AssemblyOp::AddRelation(relation) => mates::add_relation(edit, ctx, relation),
        AssemblyOp::ChangeRelation(change) => mates::change_relation(edit, ctx, *change),
        AssemblyOp::DeleteRelation(relation) => {
            // the parts the relation drove stay where the solve left them, as a drive let go leaves them
            let kept = stay_where_solved(edit.view().as_view(), ctx.facts);
            let gone = remove_records(edit, AnyId::Relation(*relation), Cascade::Alone)?;
            if let Some(pull) = kept {
                let _kept = tree::pull(edit, &pull)?;
            }
            Ok(gone)
        }
        AssemblyOp::Pattern(spec) => patterns::apply(edit, spec),
        AssemblyOp::DeletePattern(pattern) => remove_records(edit, AnyId::CompPattern(*pattern), Cascade::Alone),
        AssemblyOp::AddExternalRef(reference) => refs::add(edit, reference),
        AssemblyOp::BreakExternalRef(reference) => refs::break_ref(edit, ctx, *reference),
        AssemblyOp::RemoveExternalRef(reference) => {
            remove_records(edit, AnyId::ExternalRef(*reference), Cascade::Alone)
        }
    }
}

/// Lays what the counts of patterns of components drive; answers whether it made patterns whose counts are still to be
/// read. Called by the settle of every run.
///
/// # Errors
///
/// A pattern whose evaluated counts make one instance only or more than the program's pattern limit.
pub(crate) fn materialise_counts(
    edit: &mut Edit<'_>,
    evaluation: &Evaluation,
    facts: &dyn DerivedFacts,
) -> Result<bool, Refusal> {
    patterns::materialise(edit, evaluation, facts)
}

/// Removes `root` and what goes with it by the one delete policy, and says what went.
fn remove_records(edit: &mut Edit<'_>, root: AnyId, cascade: Cascade) -> Result<Applied, Refusal> {
    let doomed = crate::remove::deletion(edit.view().as_view(), &[root], cascade);
    crate::remove::remove_all(edit, &doomed)?;
    Ok(Applied { made: Vec::new(), removed: doomed.into_iter().collect() })
}

/// A refusal of the inputs, put as a phrase, placed at a record.
fn at_record(phrase: Phrase, id: AnyId) -> Refusal {
    said(phrase, RefusalPlace::Record(id))
}

/// A refusal of the inputs, put as a phrase, about the request as a whole.
fn whole(phrase: Phrase) -> Refusal {
    said(phrase, RefusalPlace::Whole)
}

/// The placement, in the frame of the assembly the move names, that keeps the component where it is seen in the world.
///
/// # Errors
///
/// Either is gone, or a chain of parents loops.
fn kept_in(view: DocView<'_>, facts: &dyn DerivedFacts, change: ComponentMove) -> Result<Placement, Refusal> {
    let world = seen_world(view, facts, AnyId::Component(change.component))?;
    let frame = seen_world(view, facts, AnyId::Component(change.into))?;
    Ok(world.then(frame.inverse()))
}
