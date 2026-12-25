//! Patterns of components: one record and one node of the timeline that lay copies of a part, made, changed, deleted
//! as one; and the laying of the copies from the evaluated counts, which the settle of every run asks for.
//!
//! The total of instances is the product of the counts, the source counted first. A total of one makes no pattern
//! (the source alone, a node that changes nothing); a total past [`Limits::MAX_PATTERN_INSTANCES`] is refused. When the
//! count changes, copies are added or removed at the end and the ones kept keep their ids: joints may stand on them,
//! and making every copy anew would tear those joints off on every change of the count. Where each copy stands is
//! derived by the rebuild from the layout and the source; a copy is made where the source stands.

use qymcad_doc::{
    AnyId, ArrayDirection, CompPatternAxis, CompPatternField, CompPatternLayout, CompPatternRec, CompPatternValue,
    ComponentKind, ComponentRec, CopiesMade, DocView, Edit, Evaluation, FeatureKind, Grounding, Id, NameKind, Node,
    NodePlace, NodeState, Refusal, RefusalPlace, Value, ValueKey, ValueRefusal,
};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{CountRange, Limits, count_of};

use super::tree::{CopyAt, copy_name, movable, part_copied};
use super::{at_record, whole};
use crate::naming::auto_name;
use crate::operation::input_at;
use crate::remove::{deletion, remove_all};
use crate::{Applied, Cascade, CheckCtx, CompPatternSpec, DerivedFacts, comp_pattern_code, comp_pattern_spec};

/// The pattern of components, or the refusal that it is gone.
pub(super) fn pattern(view: DocView<'_>, id: Id<CompPatternRec>) -> Result<&CompPatternRec, Refusal> {
    view.comp_pattern(id).ok_or_else(|| Refusal::gone(AnyId::CompPattern(id)))
}

/// One typed number of a layout and which number it is.
struct LayoutValue<'a> {
    /// Which number.
    field: CompPatternField,
    /// The value.
    value: &'a Value,
}

/// The typed numbers of a layout, counts first.
fn layout_values(layout: &CompPatternLayout) -> Vec<LayoutValue<'_>> {
    match layout {
        CompPatternLayout::Linear(rows) => {
            let rows = rows.by_direction();
            let counts =
                rows.iter().map(|r| LayoutValue { field: CompPatternField::Count(r.direction), value: &r.row.count });
            let steps =
                rows.iter().map(|r| LayoutValue { field: CompPatternField::Step(r.direction), value: &r.row.step });
            counts.chain(steps).collect()
        }
        CompPatternLayout::Circular { axis: _, angle, count } => vec![
            LayoutValue { field: CompPatternField::Count(ArrayDirection::First), value: count },
            LayoutValue { field: CompPatternField::Angle, value: angle },
        ],
    }
}

/// The instances one count makes: whole, at least one, at most the pattern limit.
fn instances(number: f64) -> Option<u64> {
    count_of(number, CountRange { min: 1, max: Limits::MAX_PATTERN_INSTANCES }).map(u64::from)
}

/// Why a pattern may not be made or changed: the pattern changed is gone or would take another source; the source is
/// gone, the root or not a part, or a part no node builds a body in (a sketch or a datum builds none), which has
/// nothing to copy; the datum axis is gone; a number does not evaluate within its spec; the counts make
/// one instance only, or more than the pattern limit.
pub(super) fn check(ctx: &CheckCtx<'_>, spec: &CompPatternSpec) -> Result<(), Refusal> {
    let view = ctx.view;
    if let Some(id) = spec.pattern
        && pattern(view, id)?.source != spec.source
    {
        return Err(at_record(Phrase::new(key!("comp-pattern-source-fixed")), AnyId::CompPattern(id)));
    }
    let source = movable(view, spec.source)?.kind;
    let bodied = match source {
        ComponentKind::Part => view.timeline().builds_body(spec.source),
        ComponentKind::Assembly => !super::tree::parts_with_body(view, spec.source).is_empty(),
    };
    if !bodied {
        return Err(at_record(Phrase::new(key!("msg-array-no-body")), AnyId::Component(spec.source)));
    }
    spec.layout.lines().into_iter().try_for_each(|line| line_held(view, line))?;
    let evaluation = ctx.evaluation();
    let mut total: u64 = 1;
    for LayoutValue { field, value } in layout_values(&spec.layout) {
        let at = match spec.pattern {
            Some(pattern) => RefusalPlace::Value(ValueKey::CompPattern(CompPatternValue { pattern, field })),
            None => input_at(comp_pattern_code(field)),
        };
        let number = value
            .input()
            .judged(&comp_pattern_spec(field), evaluation.as_ref())
            .map_err(|why| refused(why, at.clone()))?;
        if let CompPatternField::Count(_) = field {
            total = total.saturating_mul(instances(number).unwrap_or(u64::MAX));
        }
    }
    too_many_or_one(total).map_or(Ok(()), |phrase| Err(whole(phrase)))
}

/// Whether the record a line of a layout reads is in the document: a datum axis or the node of a body gone is refused.
fn line_held(view: DocView<'_>, line: &CompPatternAxis) -> Result<(), Refusal> {
    match line {
        CompPatternAxis::Datum(axis) if view.axis(*axis).is_none() => Err(Refusal::gone(AnyId::Axis(*axis))),
        CompPatternAxis::Body(on) if view.node(on.body.node).is_none() => Err(Refusal::gone(AnyId::Node(on.body.node))),
        CompPatternAxis::Fixed { .. }
        | CompPatternAxis::Datum(_)
        | CompPatternAxis::Body(_)
        | CompPatternAxis::Line(_) => Ok(()),
    }
}

/// A refusal of a value at `at`.
fn refused(why: ValueRefusal, at: RefusalPlace) -> Refusal {
    why.placed(at)
}

/// Why a total of instances makes no pattern: one only, or past the limit.
fn too_many_or_one(total: u64) -> Option<Phrase> {
    if total > u64::from(Limits::MAX_PATTERN_INSTANCES) {
        Some(
            Phrase::new(key!("comp-pattern-too-many"))
                .with("count", Arg::count(total))
                .with("limit", Arg::count(Limits::MAX_PATTERN_INSTANCES)),
        )
    } else if total < 2 {
        Some(Phrase::new(key!("msg-comp-array-one")))
    } else {
        None
    }
}

/// Makes a pattern (its record and its node, in the assembly the source stands in) or changes the layout of one. The
/// copies are laid by the settle of the same run, from the evaluated counts. A pattern switched between clones and
/// parts of their own lets every copy go: the settle makes them anew of the other kind.
pub(super) fn apply(edit: &mut Edit<'_>, spec: &CompPatternSpec) -> Result<Applied, Refusal> {
    let made = spec.made;
    if let Some(id) = spec.pattern {
        let switched = {
            let mut patterns = edit.comp_patterns();
            let record = patterns.get_mut(id).ok_or_else(|| Refusal::gone(AnyId::CompPattern(id)))?;
            record.layout = spec.layout.clone();
            let switched = record.made != made;
            record.made = made;
            switched.then(|| record.clone())
        };
        if let Some(record) = switched {
            shrink(edit, &record, 0)?;
        }
        return Ok(Applied::in_place());
    }
    let view = edit.view().as_view();
    let parent = movable(view, spec.source)?.parent.ok_or_else(|| Refusal::gone(AnyId::Component(spec.source)))?;
    let name = auto_name(view, NameKind::CompPattern);
    let node_name = auto_name(view, NameKind::Operation);
    let record = CompPatternRec {
        id: edit.new_id(),
        name,
        parent,
        source: spec.source,
        layout: spec.layout.clone(),
        copies: Vec::new(),
        made,
    };
    let id = edit.comp_patterns().insert(record)?;
    let node = Node {
        id: edit.new_id(),
        name: node_name,
        kind: FeatureKind::CompPattern(id),
        part: parent,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    Ok(Applied { made: vec![AnyId::CompPattern(id), AnyId::Node(node)], removed: Vec::new() })
}

/// The instances the evaluated counts of a pattern make, or why they make no pattern.
enum Total {
    /// This many, the source counted.
    Instances(u64),
    /// A count has no number (its formula is at fault): the copies stay as they are until it has one, the fault is
    /// in the evaluation.
    Unknown,
}

/// The total of a pattern as evaluated.
fn evaluated_total(record: &CompPatternRec, evaluation: &Evaluation) -> Total {
    let mut total: u64 = 1;
    for LayoutValue { field, .. } in layout_values(&record.layout) {
        if let CompPatternField::Count(_) = field {
            let key = ValueKey::CompPattern(CompPatternValue { pattern: record.id, field });
            let Ok(number) = evaluation.number(&key) else {
                return Total::Unknown;
            };
            total = total.saturating_mul(instances(number).unwrap_or(u64::MAX));
        }
    }
    Total::Instances(total)
}

/// Lays the copies of every pattern of components to their evaluated counts; answers whether the laying made patterns
/// (those the clones of a sub-assembly carry), whose counts the next evaluation reads.
///
/// # Errors
///
/// A pattern whose counts make one instance only or more than the pattern limit: the run that made them is refused.
pub(super) fn materialise(
    edit: &mut Edit<'_>,
    evaluation: &Evaluation,
    facts: &dyn DerivedFacts,
) -> Result<bool, Refusal> {
    let before: Vec<Id<CompPatternRec>> = edit.view().comp_patterns().ids().collect();
    lay_each(edit, evaluation, facts, &before)?;
    // the mirror of a sub-assembly follows its source as the copies of a pattern of clones do; a part or a pattern it
    // cannot lay now is left for the next run
    for pair in super::tree::mirror_pairs(edit.view().as_view(), facts) {
        let _made = super::tree::match_mirror(edit, &pair, facts, super::tree::Unlaid::Keep)?;
    }
    // a copy of a sub-assembly made as clones carries the patterns inside it: their counts are read by the next
    // evaluation, so they are laid by the next pass
    Ok(edit.view().comp_patterns().ids().any(|id| !before.contains(&id)))
}

/// The copies of each pattern of `patterns` laid to its evaluated count ([`materialise`]).
fn lay_each(
    edit: &mut Edit<'_>,
    evaluation: &Evaluation,
    facts: &dyn DerivedFacts,
    patterns: &[Id<CompPatternRec>],
) -> Result<(), Refusal> {
    for &id in patterns {
        let Some(record) = edit.view().comp_pattern(id).cloned() else {
            continue;
        };
        let total = match evaluated_total(&record, evaluation) {
            Total::Instances(total) => total,
            Total::Unknown => continue,
        };
        if let Some(phrase) = too_many_or_one(total) {
            return Err(at_record(phrase, AnyId::CompPattern(id)));
        }
        let wanted = usize::try_from(total.saturating_sub(1)).unwrap_or(usize::MAX);
        if record.copies.len() > wanted {
            shrink(edit, &record, wanted)?;
        } else if record.copies.len() < wanted {
            grow(edit, &record, Grown { wanted, facts })?;
        }
        // the copies of a sub-assembly made as clones follow their source: what was added to it, taken from it or
        // changed in it since reaches every copy ([`super::tree::match_source`]); a copy matching writes nothing
        let of_assembly = edit.view().component(record.source).is_some_and(|c| c.kind == ComponentKind::Assembly);
        if record.made == CopiesMade::Clones && of_assembly {
            let copies = edit.view().comp_pattern(id).map(|p| p.copies.clone()).unwrap_or_default();
            for copy in copies {
                let pair = super::tree::Pair { source: record.source, copy };
                let _matched = super::tree::match_source(edit, pair, facts)?;
            }
        }
    }
    Ok(())
}

/// Takes the copies past `wanted` off the end, by the one delete policy: the pattern lets go of them first, so the
/// delete takes them and what stands on them (their nodes, the joints on them), not the pattern.
fn shrink(edit: &mut Edit<'_>, record: &CompPatternRec, wanted: usize) -> Result<(), Refusal> {
    let gone_copies: Vec<AnyId> = record.copies.iter().skip(wanted).map(|c| AnyId::Component(*c)).collect();
    {
        let mut patterns = edit.comp_patterns();
        let held = patterns.get_mut(record.id).ok_or_else(|| Refusal::gone(AnyId::CompPattern(record.id)))?;
        held.copies.truncate(wanted);
    }
    let doomed = deletion(edit.view().as_view(), &gone_copies, Cascade::Alone);
    remove_all(edit, &doomed)
}

/// How far a pattern grows, and the names of the source's faces its copies of their own carry.
#[derive(Clone, Copy)]
struct Grown<'a> {
    /// The copies wanted.
    wanted: usize,
    /// The derived data of the last rebuild: its names, which a copy of the source's features carries as the copy of
    /// a component does, and where the lines of the patterns inside a sub-assembly cloned stand.
    facts: &'a dyn DerivedFacts,
}

/// Adds copies at the end up to `wanted`: parts in the pattern's assembly, made where the source stands - empty parts
/// whose body the pattern builds, or copies of the source with its own sketches and features.
fn grow(edit: &mut Edit<'_>, record: &CompPatternRec, grown: Grown<'_>) -> Result<(), Refusal> {
    let source = movable(edit.view().as_view(), record.source)?.clone();
    for _ in record.copies.len()..grown.wanted {
        let view = edit.view().as_view();
        let name = copy_name(view, &source);
        let order = view.components().children(record.parent).map(|c| c.order).max().map_or(0, |o| o.saturating_add(1));
        let copy = match record.made {
            CopiesMade::Clones if source.kind == ComponentKind::Assembly => {
                let at =
                    CopyAt { source: record.source, into: record.parent, name, order, placement: source.placement };
                super::tree::assembly_cloned(edit, at, grown.facts)?
            }
            CopiesMade::Clones => {
                let copy = ComponentRec {
                    id: edit.new_id(),
                    name,
                    kind: ComponentKind::Part,
                    parent: Some(record.parent),
                    order,
                    placement: source.placement,
                    visibility: source.visibility,
                    grounding: Grounding::Free,
                    context_hidden: qymcad_doc::HiddenInContext::default(),
                };
                edit.components().insert(copy)?
            }
            CopiesMade::Parts => {
                let at =
                    CopyAt { source: record.source, into: record.parent, name, order, placement: source.placement };
                part_copied(edit, grown.facts.names(), at)?.root
            }
        };
        let mut patterns = edit.comp_patterns();
        let held = patterns.get_mut(record.id).ok_or_else(|| Refusal::gone(AnyId::CompPattern(record.id)))?;
        held.copies.push(copy);
    }
    Ok(())
}
