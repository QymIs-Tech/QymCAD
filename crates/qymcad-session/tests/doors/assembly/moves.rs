//! A sub-assembly a joint moves and the parts it carries; the frames of a gesture driving a joint; the freedoms of
//! parts joined and grounded nowhere; a drive given by a parameter follows it.

use super::*;

/// EACH FRAME OF A GESTURE THAT DRIVES A JOINT SHOWS THE ASSEMBLY SOLVED IN THAT FRAME, and the undo list takes one
/// step at the finish: a slider at the origins of two parts, its drive set to 0, 5, ..., 25 frame by frame through one
/// gesture, the derived data read right after each step, with no settle, is of the revision shown and stands the second
/// part as far along as the drive says; the finish leaves the part at the last drive. Reported behaviour: a frame laid
/// its revision and its run was asked to stop by the next frame, so the part stood still until the drag was let go.
#[test]
fn every_frame_of_a_gesture_driving_a_joint_shows_the_assembly_solved_in_that_frame() {
    use qymcad_session::GestureStep;
    let mut bench = Bench::new("solved-in-frame");
    let Slid { joint, second } = slider_of_two_parts(&mut bench);
    let at = |bench: &Bench| {
        bench.session.read().derived().assembly().poses.get(&second).map(|p| p.point(qymcad_math::Point3::ORIGIN))
    };
    let was = at(&bench).expect("the second part placed");
    let steps = bench.session.read().names().undo.len();
    let slot = slider_travel();
    let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
    let mut faults = Vec::new();
    for frame in 0..6_u32 {
        let drive = 5.0 * f64::from(frame);
        let request =
            OpRequest::Value(ValueOp::SetValue(SetValue { key: key.clone(), input: ValueInput::Literal(drive) }));
        let step = if frame == 0 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let _pending = bench.session.gesture(step);
        let read = bench.session.read();
        if read.derived().for_doc() != Some(read.state().rev) {
            faults.push(format!("frame {frame}: the derived data is not of the revision shown"));
        }
        let went = at(&bench).map_or(f64::NAN, |now| now.distance(was));
        if (went - drive).abs() > 1e-6 {
            faults.push(format!("frame {frame}: a drive of {drive} stands the part {went:.6} along"));
        }
    }
    let _done = bench.session.gesture(GestureStep::Finish);
    bench.settle();
    let went = at(&bench).map_or(f64::NAN, |now| now.distance(was));
    if (went - 25.0).abs() > 1e-6 {
        faults.push(format!("finished, the part stands {went:.6} along, the drive was 25"));
    }
    let taken = bench.session.read().names().undo.len() - steps;
    if taken != 1 {
        faults.push(format!("the gesture took {taken} steps of undo"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO PARTS JOINED BY A HINGE AND GROUNDED NOWHERE MOVE AS A WHOLE: each reads 6 freedoms, as the released program
/// counted a set attached to nothing; grounded again, the first reads 0 and the second the turn of the hinge.
#[test]
fn parts_joined_and_grounded_nowhere_read_six_freedoms() {
    let mut bench = Bench::new("floating-freedom");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let stands = Placement::shift(qymcad_math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    let second =
        made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: stands })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let joint = NewJoint {
        kind: JointKind::Revolute,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joined = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let mut failures = Vec::new();
    for (grounding, want) in [(Grounding::Free, [6, 6]), (Grounding::Grounded, [0, 1])] {
        let _ground = bench.run(&OpRequest::Assembly(AssemblyOp::Ground(SetGrounding { component: first, grounding })));
        bench.settle();
        let read = bench.session.read();
        let got = [first, second].map(|part| read.facts().freedom(part));
        if got != want.map(Some) {
            failures.push(format!("first part {grounding:?}: freedoms {got:?}, want {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A SUB-ASSEMBLY A JOINT MOVES CARRIES ITS PARTS: a slider from a grounded part of the root to the origin of a free
/// sub-assembly, driven 10 mm, moves the sub-assembly 10 mm and the part inside it with it; the part stays where it was
/// placed in the sub-assembly, as the released program wrote a parent before its children.
#[test]
fn a_sub_assembly_a_joint_moves_carries_its_parts() {
    let mut bench = Bench::new("nested-carried");
    let ground = bench.part();
    let root = bench.session.read().doc().root();
    let beside = Placement::shift(qymcad_math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    let sub = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewAssembly(NewComponent { parent: root, placement: beside })),
    );
    let inside = Placement::shift(qymcad_math::Vec3 { x: 0.0, y: 20.0, z: 0.0 });
    let part =
        made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: sub, placement: inside })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    bench.ground(ground);
    let joint = NewJoint {
        kind: JointKind::Slider,
        first: at_origin(ground),
        second: at_origin(sub),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made_joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint =
        made_joint.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    let slot = slider_travel();
    let mut failures = Vec::new();
    for drive in [0.0, 10.0, 25.0] {
        let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
        let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(drive) })));
        bench.settle();
        let read = bench.session.read();
        let poses = &read.derived().assembly().poses;
        let local = poses.get(&part).copied();
        let world_sub = poses.get(&sub).copied();
        let world_part = local.zip(world_sub).map(|(l, s)| l.then(s).point(qymcad_math::Point3::ORIGIN));
        let sub_at = world_sub.map(|s| s.point(qymcad_math::Point3::ORIGIN));
        let kept = local.is_some_and(|l| l.same_as(inside, qymcad_math::tol::SAME_POINT));
        if !kept {
            failures.push(format!(
                "driven {drive}: the part stands at {local:?} in the sub-assembly, placed at {inside:?}; sub-assembly at \
                 {sub_at:?}, part at {world_part:?} in the world"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A JOINT INSIDE A SUB-ASSEMBLY A JOINT MOVES holds its parts where it puts them in the sub-assembly: two parts of a
/// sub-assembly joined at their origins by a rigid joint stand together at the place of the first in the sub-assembly
/// however far a slider of the root drives the sub-assembly; the joint inside is solved against the place the
/// sub-assembly was carried to.
#[test]
fn a_joint_inside_a_moved_sub_assembly_holds_its_parts_in_it() {
    let mut bench = Bench::new("nested-joint");
    let ground = bench.part();
    let root = bench.session.read().doc().root();
    let new = |parent, x: f64, y: f64| NewComponent {
        parent,
        placement: Placement::shift(qymcad_math::Vec3 { x, y, z: 0.0 }),
    };
    let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root, 60.0, 0.0))));
    let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub, 0.0, 20.0))));
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub, 0.0, 40.0))));
    let joint = |kind, first, second| {
        OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(NewJoint {
            kind,
            first: at_origin(first),
            second: at_origin(second),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        })))
    };
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::through(vec![sub]))), Navigated::Moved);
    let _inside = bench.run(&joint(JointKind::Rigid, first, second));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    bench.ground(ground);
    let slider = bench.run(&joint(JointKind::Slider, ground, sub));
    let slider = slider.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    let slot = slider_travel();
    let want = Placement::shift(qymcad_math::Vec3 { x: 0.0, y: 20.0, z: 0.0 });
    let mut failures = Vec::new();
    for drive in [0.0, 10.0, 30.0] {
        let key = ValueKey::Joint(JointValue { joint: slider, slot, role: SlotRole::Drive });
        let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(drive) })));
        bench.settle();
        let read = bench.session.read();
        let poses = &read.derived().assembly().poses;
        for part in [first, second] {
            let local = poses.get(&part).copied();
            if !local.is_some_and(|l| l.same_as(want, qymcad_math::Length::mm(1e-6))) {
                failures.push(format!("driven {drive}: part {part:?} stands at {local:?} in the sub-assembly"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A DRIVE GIVEN BY A PARAMETER FOLLOWS IT: a slider at the origins of two parts, its drive the parameter `pa` of 10,
/// stands the second part 10 along; `pa` made 25 stands it 25 along, the joint's drive untouched.
#[test]
fn a_drive_given_by_a_parameter_follows_it() {
    let mut bench = Bench::new("drive-by-parameter");
    let Slid { joint, second } = slider_of_two_parts(&mut bench);
    let at = |bench: &Bench| {
        bench.session.read().derived().assembly().poses.get(&second).map(|p| p.point(qymcad_math::Point3::ORIGIN))
    };
    let was = at(&bench).expect("the second part placed");
    bench.param("pa", 10.0);
    let key = ValueKey::Joint(JointValue { joint, slot: slider_travel(), role: SlotRole::Drive });
    let input = ValueInput::of_text("pa").expect("a formula");
    let given = bench.set(key, input);
    assert!(matches!(given, OpOutcome::Done { .. }), "the drive given as pa: {given:?}");
    bench.settle();
    let by_ten = at(&bench).map_or(f64::NAN, |now| now.distance(was));
    bench.set_param("pa", 25.0);
    bench.settle();
    let by_twenty_five = at(&bench).map_or(f64::NAN, |now| now.distance(was));
    assert!((by_ten - 10.0).abs() < 1e-6, "the drive of pa = 10 stands the part {by_ten:.6} along");
    assert!((by_twenty_five - 25.0).abs() < 1e-6, "pa made 25 stands the part {by_twenty_five:.6} along");
}

/// A slider at the origins of two parts, the second made 60 along X, the root worked in: the joint and the second.
struct Slid {
    joint: Id<JointRec>,
    second: Id<ComponentRec>,
}

/// The slider of [`Slid`] made in `bench` and settled.
fn slider_of_two_parts(bench: &mut Bench) -> Slid {
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let stands = Placement::shift(qymcad_math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    let second =
        made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: stands })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let joint = joined(bench, JointKind::Slider, Ends { first, second });
    bench.settle();
    Slid { joint, second }
}

/// A JOINT HELD AS IT STANDS KEEPS ITS PARTS WHERE THEY STOOD, BRINGS ONE BACK, AND DECLARED AGAIN MOVES NOTHING: a
/// grounded part at (10, 0, 0) and a second at (50, 7, -3), held by a rigid joint at their origins made to hold as
/// they stand. The second stays at (50, 7, -3); put by hand at (80, 7, -3) it comes back; the hold declared again from
/// the frames as they stand, as the switch of the bar takes them, leaves it there - captured on top of itself it would
/// move on every press.
#[test]
fn a_joint_held_as_it_stands_keeps_brings_back_and_declared_again_moves_nothing() {
    let mut bench = Bench::new("as-built-holds");
    let first = bench.part();
    let first_at = Placement::shift(qymcad_math::Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    let _placed = bench.run(&OpRequest::Assembly(AssemblyOp::Place(qymcad_ops::PlaceComponent {
        component: first,
        placement: first_at,
    })));
    let stood = qymcad_math::Point3 { x: 50.0, y: 7.0, z: -3.0 };
    let second = bench.new_part(Placement::shift(stood.to_vec()));
    bench.ground(first);
    let hold = qymcad_ops::as_built_hold(qymcad_solver::assembly::WorldFrames {
        first: first_at,
        second: Placement::shift(stood.to_vec()),
    })
    .expect("a finite arrangement");
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(first),
        second: at_origin(second),
        hold,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    bench.settle();
    let at = |bench: &Bench| pose(bench, second).map(|p| p.origin);
    let mut faults = Vec::new();
    let mut expect_stood = |bench: &Bench, when: &str| {
        if at(bench).is_none_or(|p| p.distance(stood) > 1e-6) {
            faults.push(format!("{when}, the second part stands {:?}, not at {stood:?}", at(bench)));
        }
    };
    expect_stood(&bench, "held as it stands");
    let _by_hand = bench.run(&OpRequest::Assembly(AssemblyOp::Place(qymcad_ops::PlaceComponent {
        component: second,
        placement: Placement::shift(qymcad_math::Vec3 { x: 80.0, y: 7.0, z: -3.0 }),
    })));
    bench.settle();
    expect_stood(&bench, "put by hand at x = 80");
    let again = {
        let read = bench.session.read();
        let record = read.doc().joint(joint).expect("the joint");
        let frame = |c| read.facts().connector_frame(c).map(qymcad_math::Frame3::placement);
        let frames = qymcad_solver::assembly::WorldFrames {
            first: frame(record.first).expect("the first end placed"),
            second: frame(record.second).expect("the second end placed"),
        };
        qymcad_ops::as_built_hold(frames).expect("a finite arrangement")
    };
    let declared = ChangeJoint { joint, change: JointChange::Hold(again) };
    let _again = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(declared)));
    bench.settle();
    expect_stood(&bench, "the hold declared again");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PLACEMENT DRAGGED FRAME BY FRAME ENDS AS THE SAME PLACE RUN ONCE: two parts, the second, free, dragged through one
/// gesture to 60, 65, ..., 85 along X, each frame its place written on the frame before. After each frame the derived
/// data is of the revision shown and stands the part where it was dragged; the finish takes one step of undo, and the
/// document it leaves has the key of the document the last place run once makes from where the gesture began.
#[test]
fn a_placement_dragged_frame_by_frame_ends_as_the_same_place_run_once() {
    use qymcad_session::GestureStep;
    let mut bench = Bench::new("placement-dragged");
    let _first = bench.part();
    let root = bench.session.read().doc().root();
    let second = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })),
    );
    bench.settle();
    let along = |x: f64| Placement::shift(qymcad_math::Vec3 { x, y: 0.0, z: 0.0 });
    let place = |x: f64| {
        OpRequest::Assembly(AssemblyOp::Place(qymcad_ops::PlaceComponent { component: second, placement: along(x) }))
    };
    let steps = bench.session.read().names().undo.len();
    let mut faults = Vec::new();
    for frame in 0..6_u32 {
        let x = 60.0 + 5.0 * f64::from(frame);
        let step = if frame == 0 { GestureStep::Begin(place(x)) } else { GestureStep::Update(place(x)) };
        let _pending = bench.session.gesture(step);
        let read = bench.session.read();
        if read.derived().for_doc() != Some(read.state().rev) {
            faults.push(format!("frame {frame}: the derived data is not of the revision shown"));
        }
        let stands = read.derived().assembly().poses.get(&second).map(|p| p.point(qymcad_math::Point3::ORIGIN).x);
        if stands.is_none_or(|stands| (stands - x).abs() > 1e-9) {
            faults.push(format!("frame {frame}: dragged to {x}, the part stands at {stands:?}"));
        }
    }
    let _done = bench.session.gesture(GestureStep::Finish);
    bench.settle();
    let taken = bench.session.read().names().undo.len() - steps;
    if taken != 1 {
        faults.push(format!("the gesture took {taken} steps of undo"));
    }
    let dragged = bench.session.read().state().key;
    let _undone = bench.session.undo();
    let _placed = bench.run(&place(85.0));
    bench.settle();
    if bench.session.read().state().key != dragged {
        faults.push(String::from("the document the drag left is not the one the place run once makes"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
