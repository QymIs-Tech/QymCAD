//! What the tool groups of the Assembly and its declarations share: the workbench's code, the names built from codes,
//! the record a group hands over, the assembly worked in, the slots of a joint and their words, the grounding of a
//! component, and the fault of the crate's own data. The one job owned here: a code of this crate becomes a checked
//! name in one place, and a code that is no code is said, never panicked on; what a tool and the panel of joints both
//! read of an assembly is written once.

use qymcad_doc::{
    AnyId, DocView, Evaluation, Grounding, Id, JointKind, JointRec, JointSlot, JointValue, RelationSlot, SlotRole,
    ValueKey, display_name,
};
use qymcad_math::tol;
use qymcad_ops::{DerivedFacts, reading_in_units};
use qymcad_phrase::{DisplayName, Key, key};
use qymcad_tool::WorkbenchId;
use qymcad_tool::kit;
pub(crate) use qymcad_tool::kit::{KitFault, article, builtin, tool_id};

/// The code of the Assembly: its id, the area of its keys, the code its settings and bar are stored under.
pub(crate) const BENCH: &str = "assembly";

/// The code of the Part, whose datum tools stand on the bar of an assembly too.
pub(crate) const PART_BENCH: &str = "part";

/// The Assembly's id.
pub(crate) fn bench() -> Result<WorkbenchId, KitFault> {
    kit::bench_id(BENCH)
}

pub(crate) use qymcad_ops::assembly_worked_in;

/// The number a slot is coded by in a row, a field or a button of the workbench, from 1: its place
/// ([`JointSlot::place`]) plus one.
pub(crate) fn slot_number(slot: JointSlot) -> u8 {
    slot.place() + 1
}

/// The slot a code number names ([`slot_number`]).
pub(crate) fn slot_of_number(number: u8) -> Option<JointSlot> {
    number.checked_sub(1).and_then(JointSlot::at)
}

/// The number a tool's record keeps a slot by: its place ([`JointSlot::place`]).
pub(crate) fn memo_number(slot: JointSlot) -> f64 {
    f64::from(slot.place())
}

/// How far a number of a tool's record may stand from a place and still name it: half the step between two places, so
/// a number read back with rounding names the place it was written as.
const HALF_PLACE: f64 = 0.5;

/// The slot a number of a tool's record names ([`memo_number`]); `None` for a number that is no place.
pub(crate) fn memo_slot(number: f64) -> Option<JointSlot> {
    JointSlot::ALL.into_iter().find(|slot| (memo_number(*slot) - number).abs() < HALF_PLACE)
}

/// The words of a slot of a joint: its lock and its value, as the bar of the joint and the panel of joints name it.
pub(crate) struct SlotWords {
    /// The switch that holds the value.
    pub(crate) lock: Key,
    /// The value.
    pub(crate) drive: Key,
}

/// The words of one slot of a joint.
pub(crate) fn slot_words(slot: JointSlot) -> SlotWords {
    match slot {
        JointSlot::First => SlotWords { lock: key!("j-lock-first"), drive: key!("j-drive-first") },
        JointSlot::Second => SlotWords { lock: key!("j-lock-second"), drive: key!("j-drive-second") },
        JointSlot::Third => SlotWords { lock: key!("j-lock-third"), drive: key!("j-drive-third") },
    }
}

/// The names of the components of the document standing grounded, in the order of the store; the root, the frame of
/// the document, is never among them. What the ground tool's plate and the panel of joints both say.
pub(crate) fn grounded_names(doc: DocView<'_>) -> Vec<DisplayName> {
    doc.components()
        .store()
        .iter()
        .filter(|c| c.parent.is_some() && c.grounding == Grounding::Grounded)
        .map(|c| display_name(&doc, AnyId::Component(c.id)))
        .collect()
}

/// What a group of tools of the Assembly hands to the registration.
pub(crate) type ToolGroup = kit::ToolGroup<KitFault>;

/// What the last solve left, as a tool and the panel of joints read it alike: the facts of the derived data and the
/// numbers of the document's values.
#[derive(Clone, Copy)]
pub(crate) struct Solved<'a> {
    /// The facts of the derived data.
    pub(crate) facts: &'a dyn DerivedFacts,
    /// The numbers of the document's values.
    pub(crate) evaluation: &'a Evaluation,
}

/// The reading of a slot of a joint of `kind` as the last solve left it, in the units of its values: degrees for a
/// turn, millimetres for a travel ([`reading_in_units`]). `None` for a slot the kind does not move, or nothing solved.
pub(crate) fn slot_reading(solved: Solved<'_>, joint: Id<JointRec>, slot: JointSlot, kind: JointKind) -> Option<f64> {
    reading_in_units(solved.facts, kind, RelationSlot { joint, slot })
}

/// Whether the reading `at` of a slot stands at one of its limits, each read as the document's evaluation stands it (a
/// limit typed as a formula as well as a number): within the residual the assembly solve leaves.
pub(crate) fn at_stop(solved: Solved<'_>, at: f64, slot: RelationSlot) -> bool {
    let limit =
        |role| solved.evaluation.number(&ValueKey::Joint(JointValue { joint: slot.joint, slot: slot.slot, role })).ok();
    let near = |limit: Option<f64>| limit.is_some_and(|limit| (at - limit).abs() <= tol::ASM_RESIDUAL.mm);
    near(limit(SlotRole::LimitMin)) || near(limit(SlotRole::LimitMax))
}
