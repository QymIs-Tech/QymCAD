//! The assembly: one root assembly and a tree without loops in which only assemblies hold components; connectors
//! made for a joint or a width mate used by exactly one of them; joints, mates and relations on distinct ends;
//! patterns of components laid in their assembly with as many copies as their counts make; external references that
//! read another component.

use super::{AnyId, DocView, FaultCode, FaultFacts, FaultPlace, Faults, Id};

use std::collections::{BTreeMap, BTreeSet};

use qymcad_math::tol;
use qymcad_value::{CountRange, Limits, count_of};

use super::values::plain;
use crate::Value;
use crate::records::{
    CompPatternLayout, CompPatternRec, CompRow, CompRows, ComponentKind, ComponentRec, ConnectorLife, MateKind,
    RelationJoints, WidthMate,
};

/// Runs the checks of the assembly.
pub(super) fn check(view: DocView<'_>, faults: &mut Faults) {
    tree(view, faults);
    connectors(view, faults);
    for joint in view.joints().iter() {
        if joint.first == joint.second {
            faults.plain(FaultCode::JointSameConnector, AnyId::Joint(joint.id));
        }
    }
    mates(view, faults);
    relations(view, faults);
    for pattern in view.comp_patterns().iter() {
        comp_pattern(view, pattern, faults);
    }
    for reference in view.external_refs().iter() {
        let owner = view.timeline().node(reference.source.body().node).map(|n| n.part);
        if owner == Some(reference.consumer) {
            faults.plain(FaultCode::ExternalOwnSource, AnyId::ExternalRef(reference.id));
        }
    }
}

/// One root, an assembly; no component its own ancestor; every parent an assembly.
fn tree(view: DocView<'_>, faults: &mut Faults) {
    let components = view.components();
    let roots: Vec<&ComponentRec> = components.store().iter().filter(|c| c.parent.is_none()).collect();
    match roots.as_slice() {
        [root] => {
            if root.kind != ComponentKind::Assembly {
                faults.plain(FaultCode::RootNotAssembly, AnyId::Component(root.id));
            }
        }
        [] | [_, _, ..] => {
            faults.say(FaultCode::RootCount, FaultPlace::Document, FaultFacts::Count { found: roots.len() });
        }
    }
    for component in components.store().iter() {
        if let Some(parent) = component.parent.and_then(|p| components.get(p))
            && parent.kind == ComponentKind::Part
        {
            faults.plain(FaultCode::ParentNotAssembly, AnyId::Component(component.id));
        }
    }
    loops_and_depth(view, faults);
}

/// How far the walk up the parents has come for a component.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walked {
    /// On the chain being walked now.
    OnChain,
    /// Its depth is known: the root is at 1. A component inside a loop has none.
    Depth(Option<usize>),
}

/// No component its own ancestor, and none nested past [`Limits::MAX_COMPONENT_DEPTH`]: every chain of parents is
/// walked once, each component met once, so the check costs the number of components and not its square. Reported
/// behaviour: a file of 20 000 nested assemblies took 189 s to be checked, every component walking its whole
/// ancestry.
fn loops_and_depth(view: DocView<'_>, faults: &mut Faults) {
    let components = view.components();
    let mut walked: BTreeMap<Id<ComponentRec>, Walked> = BTreeMap::new();
    let mut deepest = 0_usize;
    for start in components.store().iter().map(|c| c.id) {
        let mut chain: Vec<Id<ComponentRec>> = Vec::new();
        let mut at = Some(start);
        // the depth of what the chain stands on: known, inside a loop (none), or the root's absent parent (0)
        let below: Option<usize> = loop {
            let Some(id) = at else { break Some(0) };
            match walked.get(&id).copied() {
                Some(Walked::Depth(depth)) => break depth,
                Some(Walked::OnChain) => {
                    // the chain met itself: every component from that one on is its own ancestor
                    let from = chain.iter().position(|c| *c == id).unwrap_or(0);
                    for looped in chain.drain(from..) {
                        faults.plain(FaultCode::ParentLoop, AnyId::Component(looped));
                        walked.insert(looped, Walked::Depth(None));
                    }
                    break None;
                }
                None => {}
            }
            walked.insert(id, Walked::OnChain);
            chain.push(id);
            at = components.get(id).and_then(|c| c.parent);
        };
        let mut depth = below;
        for id in chain.into_iter().rev() {
            depth = depth.map(|d| d + 1);
            deepest = deepest.max(depth.unwrap_or(0));
            walked.insert(id, Walked::Depth(depth));
        }
    }
    if deepest > Limits::MAX_COMPONENT_DEPTH {
        faults.say(FaultCode::TreeTooDeep, FaultPlace::Document, FaultFacts::Count { found: deepest });
    }
}

/// A connector made for one joint or one width mate is used by exactly one of them.
fn connectors(view: DocView<'_>, faults: &mut Faults) {
    for connector in view.connectors().iter().filter(|c| c.life == ConnectorLife::OfJoint) {
        let found = view.standing_on(connector.id).len();
        if found != 1 {
            faults.say(
                FaultCode::OfJointUse,
                FaultPlace::Record(AnyId::Connector(connector.id)),
                FaultFacts::Count { found },
            );
        }
    }
}

/// A group holds two distinct components or more; a width mate's walls and tab are three distinct connectors.
fn mates(view: DocView<'_>, faults: &mut Faults) {
    for mate in view.mates().iter() {
        match &mate.kind {
            MateKind::Group { members } => {
                let found = members.iter().collect::<BTreeSet<_>>().len();
                if found < 2 {
                    let at = FaultPlace::Record(AnyId::Mate(mate.id));
                    faults.say(FaultCode::GroupTooFew, at, FaultFacts::Count { found });
                }
            }
            MateKind::Width(WidthMate { first_wall, second_wall, tab }) => {
                if first_wall == second_wall || first_wall == tab || second_wall == tab {
                    faults.plain(FaultCode::WidthNotDistinct, AnyId::Mate(mate.id));
                }
            }
            MateKind::Tangent(_) => {}
        }
    }
}

/// A relation ties two different slots; of one joint for a screw, of two joints for the other kinds.
fn relations(view: DocView<'_>, faults: &mut Faults) {
    for relation in view.relations().iter() {
        let at = AnyId::Relation(relation.id);
        if relation.first == relation.second {
            faults.plain(FaultCode::RelationSlotsSame, at);
            continue;
        }
        let one_joint = relation.first.joint == relation.second.joint;
        let fits = match relation.kind.joints() {
            RelationJoints::One => one_joint,
            RelationJoints::Two => !one_joint,
        };
        if !fits {
            faults.plain(FaultCode::RelationJoints, at);
        }
    }
}

/// A pattern's source is a part other than the root - or a sub-assembly repeated as copies of its parts - standing in
/// the pattern's assembly; its copies are distinct,
/// exclude the source, stand in the same assembly, and number the total less one (the total judged when every count
/// is a plain number; a count given by a formula is judged with the evaluation).
fn comp_pattern(view: DocView<'_>, pattern: &CompPatternRec, faults: &mut Faults) {
    let at = AnyId::CompPattern(pattern.id);
    let components = view.components();
    match components.get(pattern.source) {
        // a sub-assembly is repeated as copies of its own parts; a clone builds the body of a part
        Some(source)
            if source.parent.is_some()
                && (source.kind == ComponentKind::Part || pattern.made == crate::CopiesMade::Parts) =>
        {
            if source.parent != Some(pattern.parent) {
                faults.say(
                    FaultCode::PatternParent,
                    FaultPlace::Record(at),
                    FaultFacts::Reference { to: AnyId::Component(source.id) },
                );
            }
        }
        Some(_) => faults.plain(FaultCode::PatternSource, at),
        None => {}
    }
    for copy in pattern.copies.iter().filter_map(|c| components.get(*c)) {
        if copy.parent != Some(pattern.parent) {
            faults.say(
                FaultCode::PatternParent,
                FaultPlace::Record(at),
                FaultFacts::Reference { to: AnyId::Component(copy.id) },
            );
        }
    }
    let distinct: BTreeSet<_> = pattern.copies.iter().collect();
    if distinct.len() != pattern.copies.len() || distinct.contains(&pattern.source) {
        faults.plain(FaultCode::PatternCopies, at);
    }
    if let Some(total) = total(&pattern.layout) {
        let expected = usize::try_from(total.saturating_sub(1)).unwrap_or(usize::MAX);
        if total < 2 || pattern.copies.len() != expected {
            faults.say(
                FaultCode::PatternCount,
                FaultPlace::Record(at),
                FaultFacts::Expected { found: pattern.copies.len(), expected },
            );
        }
    }
}

/// The instances a layout makes, the source counted, when every count is a plain whole number within the pattern
/// limit; `None` when a count is a formula, not whole or out of range (the evaluation judges those).
fn total(layout: &CompPatternLayout) -> Option<u64> {
    let range = CountRange { min: 1, max: Limits::MAX_PATTERN_INSTANCES };
    // A count that is not whole within the tolerance of values is no count the audit can compare: the judge of values
    // refuses it in its own words (not whole), and a rounded count here would answer a fault of the copies instead.
    let whole = |number: f64| (number - number.round()).abs() <= tol::VALUE;
    let count = |value: &Value| plain(value).filter(|n| whole(*n)).and_then(|number| count_of(number, range));
    match layout {
        CompPatternLayout::Linear(rows) => {
            let CompRows { first, second, third } = rows.as_ref();
            let rows: [&CompRow; 3] = [first, second, third];
            let mut product: u64 = 1;
            for row in rows {
                product = product.saturating_mul(u64::from(count(&row.count)?));
            }
            Some(product)
        }
        CompPatternLayout::Circular { axis: _, angle: _, count: instances } => count(instances).map(u64::from),
    }
}
