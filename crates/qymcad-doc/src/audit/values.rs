//! The stored values: queries within their depth, finite numbers, unique parameter names, joint limits in order,
//! sound triangle colours. A direction is made of length one as it is read, so a stored one is no fault. The names a reference holds are checked against the derived table
//! of topological names by [`crate::NameTable::audit`].

use super::{AnyId, DocView, FaultCode, FaultFacts, FaultPlace, Faults, MAX_QUERY_DEPTH, RecordEntry};

use std::collections::BTreeSet;

use qymcad_math::tol;

use crate::file::all_finite;
use crate::record::{Held, Seen, Walker, on_held};
use crate::records::{JointSlots, SlotLimits, SlotRec};
use crate::{Value, ValueInput};

/// Runs the checks of stored values.
pub(super) fn check(view: DocView<'_>, entries: &[RecordEntry<'_>], faults: &mut Faults) {
    for entry in entries {
        looks(entry, faults);
        if !on_held!(entry.held, r => all_finite(r)) {
            faults.plain(FaultCode::NotFinite, entry.id());
        }
        if let Held::Joint(joint) = entry.held {
            limits(&joint.slots, entry.id(), faults);
        }
    }
    params(view, faults);
    colours(view, faults);
}

/// What a walk over one record's fields finds of queries.
#[derive(Default)]
struct Look {
    deepest: usize,
}

impl Walker for Look {
    fn id(&mut self, _id: AnyId, _seen: Seen) -> Option<u64> {
        None
    }

    fn query(&mut self, depth: usize) {
        self.deepest = self.deepest.max(depth);
    }
}

/// Whether a record of the kind of `id` may hold a query of topology: a sketch (the face it stands on), a projection
/// (the edges or the face it lays), and every record outside a sketch. The other items of a sketch hold none (their
/// walks in `record/sketch.rs` read no `TopoRef`), and a record is walked here only on a copy of it: walked for every
/// point, curve and constraint of a sketch of 4096 rectangles, the copies took 2.5 s over 60 steps.
fn may_query(id: AnyId) -> bool {
    match id {
        AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_) => false,
        AnyId::Sketch(_)
        | AnyId::Projection(_)
        | AnyId::Param(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => true,
    }
}

/// A record's queries are within their depth.
fn looks(entry: &RecordEntry<'_>, faults: &mut Faults) {
    if !may_query(entry.id()) {
        return;
    }
    let mut look = Look::default();
    entry.read(&mut look);
    let at = FaultPlace::Record(entry.id());
    if look.deepest > MAX_QUERY_DEPTH {
        faults.say(FaultCode::QueryTooDeep, at, FaultFacts::Depth { depth: look.deepest, limit: MAX_QUERY_DEPTH });
    }
}

/// The number a value stands for when it is a plain number; a formula is judged with the evaluation, not here.
pub(super) fn plain(value: &Value) -> Option<f64> {
    match value.input() {
        ValueInput::Literal(number) => Some(*number),
        ValueInput::Formula(formula) => formula.as_literal(),
    }
}

/// The lower limit of each joint slot is not above its upper limit, where both are plain numbers. Limits given by
/// formulas are judged with the evaluation, which reports a crossed pair as a fault of its values.
fn limits(slots: &JointSlots, joint: AnyId, faults: &mut Faults) {
    let JointSlots { first, second, third } = slots;
    for slot in [first, second, third] {
        let SlotRec { drive: _, limits: SlotLimits { min, max } } = slot;
        let low = min.as_ref().and_then(plain);
        let high = max.as_ref().and_then(plain);
        if let Some(low) = low
            && let Some(high) = high
            && low > high + tol::VALUE
        {
            faults.plain(FaultCode::LimitsCrossed, joint);
        }
    }
}

/// No two parameters share a name.
fn params(view: DocView<'_>, faults: &mut Faults) {
    let mut met = BTreeSet::new();
    for param in view.params().iter() {
        if !met.insert(param.name.as_str()) {
            faults.plain(FaultCode::ParamNameTwice, AnyId::Param(param.id));
        }
    }
}

/// The triangle colours of every part are sound.
fn colours(view: DocView<'_>, faults: &mut Faults) {
    for (part, triangles) in &view.colours().triangles {
        if !triangles.is_sound() {
            faults.plain(FaultCode::PaletteUnsound, AnyId::Component(*part));
        }
    }
}
