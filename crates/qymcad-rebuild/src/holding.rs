//! HOW AN ASSEMBLY HOLDS where the last solve left it: how many freedoms the whole stack of joints, mates and
//! relations leaves one component, and whether one joint, mate or relation holds, argues with the others or could not
//! enter the solve. The one job owned here: the panel of joints and a tool read these through the facts
//! ([`qymcad_ops::DerivedFacts::freedom`], [`qymcad_ops::DerivedFacts::rule_state`]) and never count freedoms or match
//! the solver's keys themselves.
//!
//! A freedom is the solver's own count over the stack ([`group_freedoms`]): the motions of the whole chain that move
//! the component, so a part held rigidly to a free chain moves with it. It costs a staged solve of the group the
//! component stands in, which answers every part of that group at once, so it is remembered per revision
//! ([`FreedomMemo`]): a panel drawn every frame solves each group once per change, not once per part.

use std::collections::BTreeMap;

use qymcad_doc::{AnyId, ComponentRec, DocRev, DocState, Id, MateKind};
use qymcad_ops::RuleState;
use qymcad_solver::assembly::{MateKey, group_freedoms};

use crate::assembly::{asm_problem, hold_key, joint_key, mate_key, relation_key, solver_body};
use crate::{Derived, DerivedRev};

/// What a freedom is read from: the revision of the document and its derived data.
#[derive(Clone, Copy)]
pub struct FreedomAsk<'a> {
    /// The revision.
    pub state: &'a DocState,
    /// Its derived data: the connectors placed, the last solve.
    pub derived: &'a Derived,
}

/// The revisions a memo of freedoms was filled at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    doc: DocRev,
    derived: DerivedRev,
}

/// The freedoms counted, by component, for the revision they were counted at: a later revision empties it.
#[derive(Clone, Debug, Default)]
pub struct FreedomMemo {
    stamp: Option<Stamp>,
    held: BTreeMap<Id<ComponentRec>, u32>,
}

impl FreedomMemo {
    /// A memo holding nothing.
    #[must_use]
    pub fn new() -> FreedomMemo {
        FreedomMemo::default()
    }
}

/// THE FREEDOMS the whole stack of joints, mates and relations of the revision leaves `component`, as the solver counts
/// them where the last solve put the parts: 0 for a grounded component, 6 for one nothing holds. Counted once per
/// revision and remembered in `memo`. `None` when nothing is derived for the revision, or the component is not one the
/// solve places (the root).
#[must_use]
pub fn component_freedom(ask: FreedomAsk<'_>, component: Id<ComponentRec>, memo: &mut FreedomMemo) -> Option<u32> {
    let doc = ask.derived.for_doc()?;
    let view = ask.state.view();
    view.component(component)?.parent?;
    let stamp = Stamp { doc, derived: ask.derived.rev() };
    if memo.stamp != Some(stamp) {
        *memo = FreedomMemo { stamp: Some(stamp), held: BTreeMap::new() };
    }
    if let Some(found) = memo.held.get(&component) {
        return Some(*found);
    }
    let problem = asm_problem(&view, &ask.state.evaluation, ask.derived);
    // one staged solve answers every part of the group: a panel listing the parts of a mechanism asks them all
    for counted in group_freedoms(&problem, solver_body(component)) {
        if let Some(part) = view.components().store().iter().find(|c| solver_body(c.id) == counted.body) {
            memo.held.insert(part.id, counted.freedom);
        }
    }
    let found = *memo.held.entry(component).or_insert(0);
    Some(found)
}

/// THE STATE OF A JOINT, A MATE OR A RELATION after the last solve: a fault when it could not enter the solve (with the
/// reason the rebuild gave), a conflict when the solve left one of its rows off by more than the residual the solve
/// holds to, else it holds. A group mate enters the solve as one rigid hold per member after its first, each by a key
/// of its own, the keys made by the one rule the problem is keyed by. `NotDerived` with nothing derived, for a record
/// gone, or for any other record.
#[must_use]
pub fn rule_state(state: &DocState, derived: &Derived, rule: AnyId) -> RuleState {
    if derived.for_doc().is_none() {
        return RuleState::NotDerived;
    }
    let view = state.view();
    let keys: Vec<MateKey> = match rule {
        AnyId::Joint(id) => match view.joint(id) {
            Some(_) => vec![joint_key(id)],
            None => return RuleState::NotDerived,
        },
        AnyId::Relation(id) => match view.relation(id) {
            Some(_) => vec![relation_key(id)],
            None => return RuleState::NotDerived,
        },
        AnyId::Mate(id) => match view.mate(id).map(|mate| &mate.kind) {
            Some(MateKind::Group { members }) => {
                (0..members.len().saturating_sub(1).max(1)).map(|index| hold_key(id, index)).collect()
            }
            Some(MateKind::Width(_) | MateKind::Tangent(_)) => vec![mate_key(id)],
            None => return RuleState::NotDerived,
        },
        AnyId::Param(_)
        | AnyId::Sketch(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => return RuleState::NotDerived,
    };
    let solved = derived.assembly();
    if let Some(fault) = solved.faults.iter().find(|fault| fault.at == rule) {
        return RuleState::Fault(fault.refusal.clone());
    }
    let argues = solved.groups.iter().flat_map(|group| group.violated.iter()).any(|v| keys.contains(&v.mate));
    if argues { RuleState::Conflict } else { RuleState::Holds }
}
