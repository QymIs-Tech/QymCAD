//! DRIVING ONE AXIS OF A MACHINE LEAVES THE OTHERS WHERE THEY STAND, the axes all in the root and nested one inside
//! another as on a machine: a frame grounded, a beam sliding along Y on it, a carriage along X on the beam, a head
//! along Z on the carriage, each slider between base planes of the two parts. The head driven 60 mm further up goes 60
//! up and nothing sideways, and the carriage does not creep. Reported behaviour: a spindle went up 60 mm and 0.183 mm
//! sideways - the Z axis beneath it crept along its own free X.

use qymcad_doc::BasePlane;
use qymcad_math::{Point3, Vec3};

use super::*;

/// Where the parts of the machine stand nested: the beam and the carriage each in an assembly of its own.
#[derive(Clone, Copy, Debug)]
enum Nesting {
    AllInTheRoot,
    Nested,
}

/// The machine: its carriage, its head and the joint of the head.
struct Machine {
    carriage: Id<ComponentRec>,
    head: Id<ComponentRec>,
    lift: Id<JointRec>,
}

/// A part in `parent` standing at `at`.
fn part_in(bench: &mut Bench, parent: Id<ComponentRec>, at: Vec3) -> Id<ComponentRec> {
    made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent, placement: Placement::shift(at) })))
}

/// An assembly in `parent` standing at its origin.
fn assembly_in(bench: &mut Bench, parent: Id<ComponentRec>) -> Id<ComponentRec> {
    made(bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent { parent, placement: Placement::IDENTITY })))
}

/// A slider between the base planes `plane` of the two parts of `ends`, travelling along its normal.
fn slide(bench: &mut Bench, ends: Ends, plane: BasePlane) -> Id<JointRec> {
    let joint = NewJoint {
        kind: JointKind::Slider,
        first: connector_on(ends.first, ConnectorAnchor::BasePlane(plane)),
        second: connector_on(ends.second, ConnectorAnchor::BasePlane(plane)),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let laid = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    laid.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a slider")
}

/// Steps into `home`, the assembly a joint of two parts inside it is made from; the root for the root.
fn work_in(bench: &mut Bench, home: Id<ComponentRec>) {
    let to = ContextPath::to_component(bench.session.read().head().view(), home);
    let _moved = bench.session.navigate(ContextChange::To(to));
}

fn machine(bench: &mut Bench, nesting: Nesting) -> Machine {
    let frame = bench.part();
    let root = bench.root();
    let beam_home = match nesting {
        Nesting::AllInTheRoot => root,
        Nesting::Nested => assembly_in(bench, root),
    };
    let beam = part_in(bench, beam_home, Vec3 { x: 0.0, y: 100.0, z: 200.0 });
    let carriage_home = match nesting {
        Nesting::AllInTheRoot => root,
        Nesting::Nested => assembly_in(bench, beam_home),
    };
    let carriage = part_in(bench, carriage_home, Vec3 { x: 300.0, y: 0.0, z: 0.0 });
    let head = part_in(bench, carriage_home, Vec3 { x: 300.0, y: 20.0, z: -50.0 });
    bench.in_root();
    bench.ground(frame);
    let _along_y = slide(bench, Ends { first: frame, second: beam }, BasePlane::Xz);
    // a joint of two parts is made from the assembly that holds both, as the released program asks
    work_in(bench, beam_home);
    let _along_x = slide(bench, Ends { first: beam, second: carriage }, BasePlane::Yz);
    work_in(bench, carriage_home);
    let lift = slide(bench, Ends { first: carriage, second: head }, BasePlane::Xy);
    bench.in_root();
    bench.settle();
    Machine { carriage, head, lift }
}

/// Where the origin of `component` stands in the world: its pose carried through every assembly it is in.
fn in_the_world(bench: &Bench, component: Id<ComponentRec>) -> Option<Point3> {
    let read = bench.session.read();
    let poses = &read.derived().assembly().poses;
    let mut at = Point3::ORIGIN;
    let mut next = Some(component);
    while let Some(c) = next {
        if let Some(pose) = poses.get(&c) {
            at = pose.point(at);
        }
        next = read.doc().component(c)?.parent;
    }
    Some(at)
}

/// What is wrong when the head of the machine of `nesting` is driven from 10 to 70.
fn wrong(nesting: Nesting) -> Option<String> {
    let mut bench = Bench::new(&format!("machine-axes-{nesting:?}"));
    let m = machine(&mut bench, nesting);
    let key = ValueKey::Joint(JointValue { joint: m.lift, slot: slider_travel(), role: SlotRole::Drive });
    let _low = bench.set(key.clone(), ValueInput::Literal(10.0));
    bench.settle();
    let unplaced = || Some("a part of the machine is not placed".to_owned());
    let Some(carriage_was) = in_the_world(&bench, m.carriage) else { return unplaced() };
    let Some(head_was) = in_the_world(&bench, m.head) else { return unplaced() };
    let _high = bench.set(key, ValueInput::Literal(70.0));
    bench.settle();
    let Some(carriage) = in_the_world(&bench, m.carriage) else { return unplaced() };
    let Some(head) = in_the_world(&bench, m.head) else { return unplaced() };
    let went = head - head_was;
    let aside = (went.x * went.x + went.y * went.y).sqrt();
    let crept = carriage.distance(carriage_was);
    if (went.z.abs() - 60.0).abs() > 1e-6 {
        Some(format!("the head went {went:?}, not 60 along its axis"))
    } else if aside > 1e-6 {
        Some(format!("the head drifted {aside:.2e} mm sideways over its stroke"))
    } else if crept > 1e-6 {
        Some(format!("the head was driven and the carriage crept {crept:.2e} mm"))
    } else {
        None
    }
}

#[test]
fn driving_the_head_of_a_machine_leaves_the_carriage_where_it_stands() {
    let failures: Vec<String> = [Nesting::AllInTheRoot, Nesting::Nested]
        .into_iter()
        .filter_map(|nesting| wrong(nesting).map(|why| format!("{nesting:?}: {why}")))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
