//! A PART GROUNDED INSIDE A SUB-ASSEMBLY A JOINT MOVES IS NAMED, and an honest grounding is not: over every layout of
//! a part of the root, a free sub-assembly and a grounded part inside it, the components `grounded_inside_moving`
//! names and the warning rows `faults` lists for them.
//!
//! Measured on a machine document: a part grounded inside the beam of a gantry travelled 100 mm with the beam, three
//! such parts in one document and nothing said. A grounding said for every grounded part is noise that stops being
//! read, so a grounded part of the root, of a still sub-assembly or of a sub-assembly moved only from inside is not
//! named.

use qymcad_doc::{
    AnyId, AttachPoint, ComponentKind, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorLife, ConnectorRec,
    Edit, Grounding, History, Id, JointHold, JointKind, JointRec, JointScope, JointSide, JointSlots, Name, OpName,
    Refusal, SecondaryAxis, SlotRec, UndoCap, Value, Visibility, XyzValues,
};
use qymcad_math::Placement;
use qymcad_notice::{FaultCache, FaultSource, faults, grounded_inside_moving};
use qymcad_phrase::{MessageKey, Phrase, Tone, key};
use qymcad_rebuild::Derived;

use crate::{Plain, document};

/// Where the slider of a row stands and how the sub-assembly is held. In every layout the part `outside` stands in the
/// root and is grounded, and the part `held` is grounded inside the sub-assembly.
#[derive(Clone, Copy, Debug)]
enum Layout {
    /// A slider from `outside` to `held`: the free sub-assembly travels in the root.
    JointToTheHeldPart,
    /// A slider from `outside` to the sub-assembly itself, the released layout: the moving unit is the sub-assembly.
    JointToTheSubAssembly,
    /// The slider from `outside` to `held`, the sub-assembly grounded: nothing moves it.
    SubAssemblyGrounded,
    /// A slider between `beside` and `held`, both inside the sub-assembly: the sub-assembly stays where it stands.
    JointInside,
    /// No joint at all: a still sub-assembly.
    NoJoint,
    /// `held` one level deeper, in a free assembly inside the sub-assembly; a slider from `outside` to `beside`
    /// moves the sub-assembly and everything in it.
    HeldDeeper,
}

/// A row: the layout and whether `held` is named.
struct Row {
    layout: Layout,
    named: bool,
}

/// A component to add: where it stands, what it is, how it is held, its place among its siblings.
struct Placed {
    parent: Id<ComponentRec>,
    kind: ComponentKind,
    grounding: Grounding,
    order: u32,
}

/// The two components a slider joins: the first end stands, the second travels.
struct Ends {
    standing: Id<ComponentRec>,
    travelling: Id<ComponentRec>,
}

/// What a layout built: the document and the part grounded inside the sub-assembly.
struct Built {
    history: History,
    held: Id<ComponentRec>,
}

fn component(edit: &mut Edit<'_>, placed: &Placed) -> Result<Id<ComponentRec>, Refusal> {
    let id = edit.new_id();
    edit.components().insert(ComponentRec {
        id,
        name: Name::Given(format!("component {}", placed.order)),
        kind: placed.kind,
        parent: Some(placed.parent),
        order: placed.order,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: placed.grounding,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    })
}

fn connector(edit: &mut Edit<'_>, owner: Id<ComponentRec>) -> Result<Id<ConnectorRec>, Refusal> {
    let id = edit.new_id();
    let zero = || Value::literal(0.0);
    let made = edit.connectors().insert(ConnectorRec {
        id,
        name: Name::Given("connector".to_owned()),
        life: ConnectorLife::OfJoint,
        owner,
        anchor: ConnectorAnchor::Origin,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        offset: XyzValues { x: zero(), y: zero(), z: zero() },
        turn: zero(),
        secondary: SecondaryAxis::Derived,
    })?;
    Ok(made)
}

fn slider(edit: &mut Edit<'_>, ends: &Ends) -> Result<(), Refusal> {
    let first = connector(edit, ends.standing)?;
    let second = connector(edit, ends.travelling)?;
    let id = edit.new_id();
    edit.joints().insert(JointRec {
        id,
        name: Name::Given("slider".to_owned()),
        kind: JointKind::Slider,
        first,
        second,
        slots: JointSlots { first: SlotRec::free(), second: SlotRec::free(), third: SlotRec::free() },
        side: JointSide::Undecided,
        scope: JointScope::Local,
        hold: JointHold::Align,
        slide: qymcad_doc::Axis3::Z,
    })?;
    Ok(())
}

/// The document of `layout`, written in one step.
fn built(layout: Layout) -> Built {
    let mut history = History::new(document("grounding"), UndoCap::FACTORY, &Plain);
    let mut held = None;
    history
        .run(OpName::new(Phrase::new(key!("op-test"))), &Plain, &mut |edit| {
            let root = edit.view().root();
            let part = |parent, grounding, order| Placed { parent, kind: ComponentKind::Part, grounding, order };
            let outside = component(edit, &part(root, Grounding::Grounded, 0))?;
            let sub_grounding = match layout {
                Layout::SubAssemblyGrounded => Grounding::Grounded,
                Layout::JointToTheHeldPart
                | Layout::JointToTheSubAssembly
                | Layout::JointInside
                | Layout::NoJoint
                | Layout::HeldDeeper => Grounding::Free,
            };
            let sub = component(
                edit,
                &Placed { parent: root, kind: ComponentKind::Assembly, grounding: sub_grounding, order: 1 },
            )?;
            let beside = component(edit, &part(sub, Grounding::Free, 2))?;
            let held_in = match layout {
                Layout::HeldDeeper => component(
                    edit,
                    &Placed { parent: sub, kind: ComponentKind::Assembly, grounding: Grounding::Free, order: 3 },
                )?,
                Layout::JointToTheHeldPart
                | Layout::JointToTheSubAssembly
                | Layout::SubAssemblyGrounded
                | Layout::JointInside
                | Layout::NoJoint => sub,
            };
            let inner = component(edit, &part(held_in, Grounding::Grounded, 4))?;
            held = Some(inner);
            let ends = match layout {
                Layout::JointToTheHeldPart | Layout::SubAssemblyGrounded => {
                    Some(Ends { standing: outside, travelling: inner })
                }
                Layout::JointToTheSubAssembly => Some(Ends { standing: outside, travelling: sub }),
                Layout::JointInside => Some(Ends { standing: beside, travelling: inner }),
                Layout::HeldDeeper => Some(Ends { standing: outside, travelling: beside }),
                Layout::NoJoint => None,
            };
            match ends {
                Some(ends) => slider(edit, &ends),
                None => Ok(()),
            }
        })
        .expect("the layout is written");
    Built { history, held: held.expect("the part grounded inside the sub-assembly") }
}

/// Over every layout: `held` is named, and listed among the faults as a warning of the assembly, exactly when a
/// joint of the root moves a free assembly it stands in; the grounded part of the root is never named.
#[test]
fn a_part_grounded_inside_a_sub_assembly_a_joint_moves_is_named_and_no_other() {
    let rows = [
        Row { layout: Layout::JointToTheHeldPart, named: true },
        Row { layout: Layout::JointToTheSubAssembly, named: true },
        Row { layout: Layout::SubAssemblyGrounded, named: false },
        Row { layout: Layout::JointInside, named: false },
        Row { layout: Layout::NoJoint, named: false },
        Row { layout: Layout::HeldDeeper, named: true },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let made = built(row.layout);
        let state = made.history.head().clone();
        let named = grounded_inside_moving(state.view());
        let want = if row.named { vec![made.held] } else { Vec::new() };
        if named != want {
            failures.push(format!("{:?}: named {named:?}, want {want:?}", row.layout));
        }
        let mut cache = FaultCache::default();
        let listed = faults(&state, &Derived::empty(), &[], &mut cache);
        let warnings: Vec<&AnyId> = listed
            .iter()
            .filter(|r| r.notice.phrase.key == MessageKey::Builtin(key!("asm-grounded-inside-moving")))
            .filter_map(|r| match &r.source {
                FaultSource::Assembly { at } if r.notice.tone == Tone::Warning => Some(at),
                FaultSource::Assembly { .. }
                | FaultSource::Audit { .. }
                | FaultSource::Value { .. }
                | FaultSource::Node { .. }
                | FaultSource::Opened => None,
            })
            .collect();
        let want_rows: Vec<AnyId> = want.iter().map(|c| AnyId::Component(*c)).collect();
        if warnings.into_iter().copied().collect::<Vec<AnyId>>() != want_rows {
            failures.push(format!("{:?}: the faults list {listed:?}, want a warning for {want_rows:?}", row.layout));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
