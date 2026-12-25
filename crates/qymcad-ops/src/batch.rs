//! The behaviour of a batch ([`Batch`]): several requests written in order inside one edit, one undo step named by
//! all it does, checked as one.
//!
//! The check of a batch of one request is that request's. A batch of several cannot be judged against the document
//! as it stands: the second step reads what the first writes (the dimension of a curve the projection lays, a drive
//! of the joint just made). So the steps are written on a scratch history made from a copy of the document
//! (`crate::scratch`), each asked its own check against the draft the steps before it leave, and the first refusal
//! met is the batch's, placed at the input of the tool the refused step was made for ([`BatchStep::at`]). Apply runs
//! the same writes on the edit itself.

use qymcad_doc::{
    AnyId, BodyChange, BodyRef, DocView, Edit, OpName, Refusal, RefusalPlace, ValueKey, ValueRefusal, first_node,
    repoint_kind, set_value,
};
use qymcad_phrase::{Arg, Phrase, key};

use crate::operation::{refused_first, said};
use crate::scratch::on_scratch;
use crate::{
    Applied, ApplyCtx, AssemblyOp, Batch, BatchStep, CheckCtx, Cost, FeatureOp, MadeTie, MadeValue, OnMade, OnMadeBody,
    OpEffect, OpIntent, OpRequest, Operation, SketchOp, Specs, StepDoes, ValueOp, run, value_key_of,
};

impl Operation for Batch {
    /// The name of its whole content: every name its requests bear, each once, in the order they come.
    fn name(&self, view: &DocView<'_>) -> OpName {
        batch_name(self, *view)
    }

    /// The widest effect of its steps: one step that makes or removes records makes the batch a change of topology.
    fn effect(&self) -> OpEffect {
        let rank = |effect: OpEffect| match effect {
            OpEffect::Values => 0,
            OpEffect::Structure => 1,
            OpEffect::Topology => 2,
        };
        self.steps.iter().map(step_effect).max_by_key(|effect| rank(*effect)).unwrap_or(OpEffect::Values)
    }

    /// Heavy when one step is.
    fn cost(&self) -> Cost {
        if self.steps.iter().any(|step| step_cost(step) == Cost::Heavy) { Cost::Heavy } else { Cost::Light }
    }

    /// The intent of a batch of one step is that step's; of several, the one body intent among them when there is
    /// exactly one (a projection then a dimension builds nothing; a node made with its values builds one body), else
    /// records only: two intents of bodies cannot be compared with one result.
    fn intent(&self) -> OpIntent {
        let intents: Vec<OpIntent> = self.steps.iter().map(step_intent).collect();
        if let [one] = intents.as_slice() {
            return one.clone();
        }
        let mut bodies = intents.into_iter().filter(|intent| matches!(intent, OpIntent::Body(_)));
        match (bodies.next(), bodies.next()) {
            (Some(body), None) => body,
            (Some(_), Some(_)) | (None, _) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        if let Some(refusal) = shape_refusal(self) {
            return Some(refusal);
        }
        if let [only] = self.steps.as_slice()
            && let StepDoes::Request(request) = &only.does
            && !crate::sketch::may_be_left_out(request)
        {
            return request.refusal(ctx).map(|refusal| placed(refusal, only));
        }
        let apply = ApplyCtx { context: ctx.context, facts: ctx.facts, probe: ctx.probe };
        on_scratch(ctx, self.name(&ctx.view), &mut |edit| write_steps(self, edit, &apply).map(drop))
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_batch(self, edit, ctx)
    }
}

/// The name of the undo step of a batch, read off every step: the name of the requests when they all bear one name
/// (three constraints laid at once are one step of constraining), else every name they bear, each once, in the order
/// the steps come, joined by the catalogue's form of a list. A number set on a record an earlier step made is part of
/// making that record and adds no name of its own (a joint made with its drives is named as the joint), and so is a
/// step that only supports another ([`supporting`]). A batch with no request is named as a batch.
fn batch_name(batch: &Batch, view: DocView<'_>) -> OpName {
    let mut names: Vec<Phrase> = Vec::new();
    let bearing: Vec<OpRequest> = batch
        .steps
        .iter()
        .filter_map(|step| match &step.does {
            StepDoes::Request(request) => Some(request.clone()),
            StepDoes::OnMade(on) => Some(tie_request(on)),
            StepDoes::OnMadeBody(on) => Some(node_request(on)),
            StepDoes::MadeValue(_) => None,
        })
        .collect();
    let leading = bearing.iter().any(|request| !supporting(request));
    for request in bearing.into_iter().filter(|request| !leading || !supporting(request)) {
        let phrase = request.name(&view).phrase;
        if !names.contains(&phrase) {
            names.push(phrase);
        }
    }
    if let [one] = names.as_slice() {
        return OpName::new(one.clone());
    }
    if names.is_empty() {
        return OpName::new(Phrase::new(key!("op-batch")));
    }
    let list = Arg::List(names.into_iter().map(|phrase| Arg::Phrase(Box::new(phrase))).collect());
    OpName::new(Phrase::new(key!("op-batch-steps")).with("steps", list))
}

/// Whether a request in a batch only supports the record another step makes, and names no step of its own beside it:
/// the connectors a joint or a mate is made on and the part a first joint grounds (the released Assembly named the step
/// "Joint", not the connectors or the ground), a part placed with the mirrored copy it is, a reference point a dimension
/// stands on (the released sketch named the step "Dimension", the point made at the quadrant clicked with it), the parts
/// a joint let go of its drive leaves where they stood.
fn supporting(request: &OpRequest) -> bool {
    matches!(
        request,
        OpRequest::Assembly(
            AssemblyOp::AddConnector(_) | AssemblyOp::Place(_) | AssemblyOp::Ground(_) | AssemblyOp::Pull(_)
        ) | OpRequest::Sketch(SketchOp::ReferencePoint(_))
    )
}

/// Writes a batch: every step in order, each asking its own check against the draft first. Called by [`crate::run`]
/// after the check of the whole.
///
/// # Errors
///
/// The refusal of the first step refused, placed at its input.
pub(crate) fn apply_batch(batch: &Batch, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    write_steps(batch, edit, ctx)
}

/// The steps written in order; what each made and removed, together. Where the batch holds constraints asked to be
/// left out when the sketch holds them already ([`crate::HeldTie::LeftOut`]) and every one of them was left out, the
/// batch is refused as one such constraint asked alone is: it would lay none of what it was made for, and an empty
/// step said as done hides that.
fn write_steps(batch: &Batch, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    let mut each: Vec<Applied> = Vec::with_capacity(batch.steps.len());
    let mut all = Applied::in_place();
    let mut leavable = Leavable { first: None, laid: 0 };
    for step in &batch.steps {
        let applied = match &step.does {
            StepDoes::Request(request) => run(request, edit, ctx),
            StepDoes::MadeValue(value) => made_value(edit, &each, value),
            StepDoes::OnMade(on) => on_made(edit, &each, on, ctx),
            StepDoes::OnMadeBody(on) => on_made_body(edit, &each, on, ctx),
        }
        .map_err(|refusal| placed(refusal, step))?;
        if let StepDoes::Request(request) = &step.does
            && crate::sketch::may_be_left_out(request)
        {
            leavable.first.get_or_insert(step);
            if !(applied.made.is_empty() && applied.removed.is_empty()) {
                leavable.laid += 1;
            }
        }
        all.absorb(applied.clone());
        each.push(applied);
    }
    match leavable.first {
        Some(first) if leavable.laid == 0 => Err(placed(crate::sketch::all_held(), first)),
        Some(_) | None => Ok(all),
    }
}

/// The constraints of a batch that may be left out where held: the first of them, and how many were laid.
struct Leavable<'b> {
    /// The first of them, where a refusal of them all is placed.
    first: Option<&'b BatchStep>,
    /// How many of them were laid.
    laid: usize,
}

/// Sets a number of a record an earlier step made: the record found among what that step made that holds such a
/// number, at its place among them, the key by the field.
///
/// # Errors
///
/// The step made no record holding such a number at that place ([`ValueRefusal::NoSuchValue`]), or the value door
/// refuses the input.
fn made_value(edit: &mut Edit<'_>, each: &[Applied], value: &MadeValue) -> Result<Applied, Refusal> {
    let made: &[AnyId] = each.get(value.step.index).map_or(&[], |applied| applied.made.as_slice());
    let view = edit.view().as_view();
    let found = made.iter().filter_map(|record| value_key_of(value.field, *record, &view)).nth(value.among.index);
    let Some(key) = found else {
        return Err(ValueRefusal::NoSuchValue.whole());
    };
    let _number = crate::value_ops::value_checked(view, &key, &value.input, &Specs)?;
    set_value(edit, key, &value.input, &Specs)?;
    Ok(Applied::in_place())
}

/// The request a step on made records lays, as written: its points and curves not yet put in.
fn tie_request(on: &OnMade) -> OpRequest {
    OpRequest::Sketch(match &on.tie {
        MadeTie::Constrain(add) => SketchOp::Constrain(add.clone()),
        MadeTie::Dimension(add) => SketchOp::Dimension(add.clone()),
    })
}

/// Lays a constraint or a dimension on records earlier steps made: each made point put at its place among the points
/// the constraint ties, each made curve at its place among the curves it refers to whole, then the request run by its
/// own check and write.
///
/// # Errors
///
/// The step named made no record of the kind at the place named, or the constraint has no such place (both said as
/// `batch-made-record-missing`); the refusal of the request.
fn on_made(edit: &mut Edit<'_>, each: &[Applied], on: &OnMade, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    let missing = || said(Phrase::new(key!("batch-made-record-missing")), RefusalPlace::Whole);
    let made_of = |step: crate::StepIndex| each.get(step.index).map_or(&[][..], |applied| applied.made.as_slice());
    let (sketch, mut kind) = match &on.tie {
        MadeTie::Constrain(add) => (add.sketch, add.kind.clone()),
        MadeTie::Dimension(add) => (add.sketch, add.kind.clone()),
    };
    for point in &on.points {
        let made = made_of(point.made.step)
            .iter()
            .filter_map(|id| if let AnyId::SketchPoint(p) = id { Some(*p) } else { None })
            .nth(point.made.among.index)
            .ok_or_else(missing)?;
        let mut at = 0;
        let mut put = false;
        kind.each_point_mut(&mut |slot| {
            if at == point.place.index {
                *slot = made;
                put = true;
            }
            at += 1;
        });
        if !put {
            return Err(missing());
        }
    }
    for curve in &on.curves {
        let made = made_of(curve.made.step)
            .iter()
            .filter_map(|id| if let AnyId::Entity(e) = id { Some(*e) } else { None })
            .nth(curve.made.among.index)
            .ok_or_else(missing)?;
        let laid = edit
            .view()
            .as_view()
            .sketch(sketch)
            .and_then(|rec| crate::sketch::curve_ref_of(rec, made))
            .ok_or_else(missing)?;
        let mut at = 0;
        let mut put = false;
        kind.each_curve_mut(&mut |slot| {
            if at == curve.place.index {
                *slot = laid.clone();
                put = true;
            }
            at += 1;
        });
        if !put {
            return Err(missing());
        }
    }
    let request = OpRequest::Sketch(match &on.tie {
        MadeTie::Constrain(add) => SketchOp::Constrain(crate::AddConstraint { kind, ..add.clone() }),
        MadeTie::Dimension(add) => SketchOp::Dimension(crate::AddDimension { kind, ..add.clone() }),
    });
    run(&request, edit, ctx)
}

/// The request a node on a body made lays, as written: the body not yet put in.
fn node_request(on: &OnMadeBody) -> OpRequest {
    OpRequest::Feature(FeatureOp::Create(Box::new(on.create.clone())))
}

/// Lays a node on a body an earlier step made: the body of the node that step made put in place of the one named, then
/// the node run by its own check and write.
///
/// # Errors
///
/// The step named made no node (`batch-made-body-missing`); the refusal of the node.
fn on_made_body(
    edit: &mut Edit<'_>,
    each: &[Applied],
    on: &OnMadeBody,
    ctx: &ApplyCtx<'_>,
) -> Result<Applied, Refusal> {
    let made = each.get(on.step.index).and_then(|applied| first_node(&applied.made));
    let Some(node) = made else {
        return Err(said(Phrase::new(key!("batch-made-body-missing")), RefusalPlace::Whole));
    };
    let mut create = on.create.clone();
    let to = BodyRef { node, slot: on.slot };
    repoint_kind(&mut create.spec, BodyChange { from: on.instead_of, to });
    run(&OpRequest::Feature(FeatureOp::Create(Box::new(create))), edit, ctx)
}

/// The earlier steps a step reads records of.
fn reads_steps(does: &StepDoes) -> Vec<usize> {
    match does {
        StepDoes::Request(_) => Vec::new(),
        StepDoes::MadeValue(value) => vec![value.step.index],
        StepDoes::OnMadeBody(on) => vec![on.step.index],
        StepDoes::OnMade(on) => {
            on.points.iter().map(|p| p.made.step.index).chain(on.curves.iter().map(|c| c.made.step.index)).collect()
        }
    }
}

/// Why a batch is refused by its shape alone: it holds no step, or a step sets a number of what a step at or after it
/// makes (a step reads only what the steps before it wrote).
fn shape_refusal(batch: &Batch) -> Option<Refusal> {
    if batch.steps.is_empty() {
        return Some(said(Phrase::new(key!("batch-empty")), RefusalPlace::Whole));
    }
    batch.steps.iter().enumerate().find_map(|(index, step)| {
        reads_steps(&step.does)
            .into_iter()
            .any(|read| read >= index)
            .then(|| placed(said(Phrase::new(key!("batch-made-step-not-before")), RefusalPlace::Whole), step))
    })
}

/// A refusal of a step placed for the tool: a refusal of the step as a whole, or of the very number the step sets, goes
/// to the input the step was made for; one its own check placed more precisely keeps its place. The number of a record
/// the batch makes is no number of the document yet, so its key names no field of the tool. Reported behaviour: a wrong
/// offset of a new joint was said and marked no field.
fn placed(refusal: Refusal, step: &BatchStep) -> Refusal {
    let Some(slot) = &step.at else { return refusal };
    let of_the_step = match &refusal.at {
        RefusalPlace::Whole => true,
        RefusalPlace::Value(key) => sets(step, key),
        RefusalPlace::Input(_) | RefusalPlace::Record(_) => false,
    };
    if of_the_step { Refusal { cause: refusal.cause, at: RefusalPlace::Input(slot.clone()) } } else { refusal }
}

/// Whether `step` sets the number `key`: a number of a record made by a step before it, whichever key it got, or a
/// number the document holds.
fn sets(step: &BatchStep, key: &ValueKey) -> bool {
    match &step.does {
        StepDoes::MadeValue(_) => true,
        StepDoes::Request(OpRequest::Value(ValueOp::SetValue(set))) => set.key == *key,
        StepDoes::Request(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_) => false,
    }
}

/// The effect of one step: a number set is a change of values.
fn step_effect(step: &BatchStep) -> OpEffect {
    match &step.does {
        StepDoes::Request(request) => request.effect(),
        StepDoes::OnMade(on) => tie_request(on).effect(),
        StepDoes::OnMadeBody(on) => node_request(on).effect(),
        StepDoes::MadeValue(_) => OpEffect::Values,
    }
}

/// The cost of one step: a number set rebuilds what reads it.
fn step_cost(step: &BatchStep) -> Cost {
    match &step.does {
        StepDoes::Request(request) => request.cost(),
        StepDoes::OnMade(on) => tie_request(on).cost(),
        StepDoes::OnMadeBody(on) => node_request(on).cost(),
        StepDoes::MadeValue(_) => Cost::Heavy,
    }
}

/// The intent of one step: a number of a record made has no key before the record exists, so it is records only.
fn step_intent(step: &BatchStep) -> OpIntent {
    match &step.does {
        StepDoes::Request(request) => request.intent(),
        StepDoes::OnMade(on) => tie_request(on).intent(),
        StepDoes::OnMadeBody(on) => node_request(on).intent(),
        StepDoes::MadeValue(_) => OpIntent::Structure,
    }
}
