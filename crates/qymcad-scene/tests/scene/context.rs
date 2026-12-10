//! A component of another assembly brought into the context of a part is shown around it as a neighbour, hidden and
//! shown again there by its tick, and gone again when taken out; what may not come in is refused.

use qymcad_doc::{ComponentRec, ContextMember, Id, ItemRef, Membership, SketchRec, Visibility};
use qymcad_math::{Placement, Point2, Vec2};
use qymcad_ops::{AssemblyOp, ContextPath, OpRequest, SetVisibility, VisibilityTarget};
use qymcad_scene::{Editing, HiddenBecause, Neighbours, ShowRules, Shown, Standing};
use qymcad_session::OpOutcome;

use crate::kit::{Bench, Kind, Rect, ViewAsk};

/// What a step does, and the standing of the far sketch seen from the part after it.
struct Step {
    name: &'static str,
    request: OpRequest,
    taken: Taken,
    then: Shown,
}

/// Whether a step is taken or refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    Done,
    Refused,
}

/// A COMPONENT OF ANOTHER SUB-ASSEMBLY BROUGHT INTO THE CONTEXT STANDS AROUND THE PART: the root holding sub-assemblies
/// A {first} and B {second}, a rectangle sketched in the second; seen from inside the first with the neighbours shown,
/// the sketch stands outside the context; the second brought in, it is a neighbour; hidden around the first, outside
/// again; shown, a neighbour; taken out, outside. Bringing in the first itself, its own assembly A, the second twice,
/// and taking out what was never brought in are refused. Reported behaviour: in context only the parts of the part's
/// own assembly could be shown, so a boolean of parts of two sub-assemblies could not be made.
#[test]
fn a_component_of_another_assembly_brought_into_the_context_stands_around_the_part() {
    let mut bench = Bench::new("shown-brought-into-context");
    let root = bench.root();
    let a = bench.component(Kind::Assembly, root, Placement::IDENTITY);
    let b = bench.component(Kind::Assembly, root, Placement::IDENTITY);
    let first = bench.component(Kind::Part, a, Placement::IDENTITY);
    let second = bench.component(Kind::Part, b, Placement::IDENTITY);
    bench.enter_through(&[b, second]);
    let far: Id<SketchRec> = bench.sketch();
    bench.rect(far, Rect { centre: Point2 { x: 20.0, y: 15.0 }, half: Vec2 { x: 20.0, y: 15.0 } });
    bench.enter_through(&[a, first]);
    let inside = ViewAsk {
        context: Some(ContextPath::through(vec![a, first])),
        show: ShowRules { neighbours: Neighbours::Ghosted, ..ShowRules::default() },
        editing: Editing::Nothing,
        ..ViewAsk::default()
    };
    let member = |other: Id<ComponentRec>, membership| {
        OpRequest::Assembly(AssemblyOp::ContextMember(ContextMember { part: first, other, membership }))
    };
    let tick = |visibility| {
        OpRequest::Assembly(AssemblyOp::Visibility(SetVisibility {
            target: VisibilityTarget::InContext { part: first, other: second },
            visibility,
        }))
    };
    let outside = Shown::No(HiddenBecause::OutsideContext { context: first });
    let around = Shown::Yes(Standing::Neighbour);
    let steps = [
        Step {
            name: "taken out unbrought",
            request: member(second, Membership::Removed),
            taken: Taken::Refused,
            then: outside,
        },
        Step {
            name: "the part itself",
            request: member(first, Membership::Added),
            taken: Taken::Refused,
            then: outside,
        },
        Step { name: "its own assembly", request: member(a, Membership::Added), taken: Taken::Refused, then: outside },
        Step { name: "brought in", request: member(second, Membership::Added), taken: Taken::Done, then: around },
        Step { name: "brought twice", request: member(second, Membership::Added), taken: Taken::Refused, then: around },
        Step { name: "hidden around", request: tick(Visibility::Hidden), taken: Taken::Done, then: outside },
        Step { name: "shown around", request: tick(Visibility::Shown), taken: Taken::Done, then: around },
        Step { name: "taken out", request: member(second, Membership::Removed), taken: Taken::Done, then: outside },
    ];
    let mut failures = Vec::new();
    let before = bench.shown(&inside, ItemRef::Record(qymcad_doc::AnyId::Sketch(far)));
    if before != outside {
        failures.push(format!("GUARD the far sketch before: {before:?}"));
    }
    for step in steps {
        let taken = match bench.session.run(&step.request) {
            OpOutcome::Done { .. } => Taken::Done,
            OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy => Taken::Refused,
        };
        bench.settle();
        let then = bench.shown(&inside, ItemRef::Record(qymcad_doc::AnyId::Sketch(far)));
        if taken != step.taken || then != step.then {
            failures.push(format!("{}: {taken:?}, the far sketch {then:?}", step.name));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
