//! THE TREE OF COMPONENTS AND WHERE EACH STANDS: a part inside a subassembly holds its sketch and its body, and
//! neither the subassembly nor the root holds them; a part placed in a placed subassembly stands where both put it; a
//! component is shifted, placed outright, turned by a step and grounded; it is hidden, shown and renamed, and a request
//! on a component deleted is refused as gone. A part stepped into is seen as at its
//! zero, turned by its own axes, and the step back gives the assembly's view back as it was.

use qymcad_doc::{ItemRef, Name, Node, Refusal, Visibility, node_holding, world_of};
use qymcad_math::{Angle, Point3, Rotation3, Unit3, Vec3, XyzTurns};
use qymcad_ops::{
    GoalOrigin, PlaceComponent, PlacementGoal, RenameRec, SetVisibility, VisibilityTarget, placed_toward,
};
use qymcad_rebuild::BodyKey;
use qymcad_view::{Camera, View};

use super::anchors::{frame_of, made_connector, of_its_own};
use super::*;

/// How near a placed point must come to where it should stand, mm.
const NEAR: f64 = 1e-9;

/// A subassembly of the root and a part inside it.
struct Nest {
    root: Id<ComponentRec>,
    sub: Id<ComponentRec>,
    part: Id<ComponentRec>,
}

/// Where the subassembly stands in the root and the part in the subassembly.
#[derive(Clone, Copy)]
struct Places {
    sub: Placement,
    part: Placement,
}

/// A subassembly of the root and a part inside it, standing at `places`.
fn nest(bench: &mut Bench, places: Places) -> Nest {
    let root = bench.root();
    let new = |parent, placement| NewComponent { parent, placement };
    let sub = made(bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root, places.sub))));
    let part = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub, places.part))));
    assert_eq!(
        bench.session.navigate(ContextChange::To(ContextPath::through(vec![sub, part]))),
        Navigated::Moved,
        "into the part inside the subassembly"
    );
    Nest { root, sub, part }
}

/// A 10 mm square on XY of the part worked in, pushed up 5 mm: the node of the body.
fn block_of_square(bench: &mut Bench) -> Id<Node> {
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    bench.extrude(sketch, 5.0)
}

/// Where `item` puts the point `at` of its own frame in the world, by the placements the document holds.
fn in_world(bench: &Bench, item: ItemRef, at: Point3) -> Point3 {
    world_of(&bench.session.read().doc(), item).expect("a place in the world").point(at)
}

/// A point a probe saw against where it should stand.
struct Seen {
    what: &'static str,
    got: Point3,
    want: Point3,
}

/// The fault of a point standing away from where it should.
fn off(seen: &Seen) -> Option<String> {
    (seen.got.distance(seen.want) > NEAR).then(|| format!("{}: {:?}, not {:?}", seen.what, seen.got, seen.want))
}

#[test]
fn a_part_inside_a_subassembly_holds_its_sketch_and_body_and_its_parents_hold_none() {
    let mut bench = Bench::new("nesting-holds");
    let Nest { root, sub, part } = nest(&mut bench, Places { sub: Placement::IDENTITY, part: Placement::IDENTITY });
    let node = block_of_square(&mut bench);
    let read = bench.session.read();
    let doc = read.doc();
    let mut faults = Vec::new();
    let children = |of| doc.components().children(of).map(|c| c.id).collect::<Vec<_>>();
    if !children(root).contains(&sub) {
        faults.push(format!("the root holds {:?}, not the subassembly", children(root)));
    }
    if children(sub) != [part] {
        faults.push(format!("the subassembly holds {:?}, not the part alone", children(sub)));
    }
    if children(root).contains(&part) {
        faults.push("the part stands right in the root".to_owned());
    }
    let sketches: Vec<_> = doc.sketches().iter().map(|s| s.id).collect();
    let holders: Vec<_> = sketches.iter().map(|s| node_holding(doc, AnyId::Sketch(*s)).map(|n| n.part)).collect();
    if holders != [Some(part)] {
        faults.push(format!("the sketches are held by {holders:?}, not by the part alone"));
    }
    let parts_of_nodes: Vec<_> = doc.timeline().in_order().map(|n| n.part).collect();
    if parts_of_nodes.iter().any(|p| *p != part) {
        faults.push(format!("a node stands outside the part: {parts_of_nodes:?}"));
    }
    let derived = read.derived();
    if derived.part_body(part) != Some(BodyKey::own(node)) {
        faults.push(format!("the part leaves {:?}, not the body of its block", derived.part_body(part)));
    }
    for holder in [sub, root] {
        if let Some(body) = derived.part_body(holder) {
            faults.push(format!("the assembly {holder:?} above the part leaves a body of its own: {body:?}"));
        }
    }
    let body = ItemRef::Body(Bench::body_ref(node));
    faults.extend(off(&Seen {
        what: "the body of a part placed nowhere",
        got: in_world(&bench, body, Point3::ORIGIN),
        want: Point3::ORIGIN,
    }));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_part_placed_in_a_placed_subassembly_stands_where_both_put_it() {
    let mut bench = Bench::new("nesting-placed");
    let sub_at = Placement::shift(Vec3 { x: 5.0, y: 0.0, z: 0.0 });
    let part_at = Placement::shift(Vec3 { x: 0.0, y: 7.0, z: 0.0 });
    let Nest { sub, part, .. } = nest(&mut bench, Places { sub: sub_at, part: part_at });
    let node = block_of_square(&mut bench);
    let mut faults = Vec::new();
    let body = ItemRef::Body(Bench::body_ref(node));
    let world = Point3 { x: 5.0, y: 7.0, z: 0.0 };
    faults.extend(off(&Seen {
        what: "the origin of the body",
        got: in_world(&bench, body, Point3::ORIGIN),
        want: world,
    }));
    let part_origin = in_world(&bench, ItemRef::Record(AnyId::Component(part)), Point3::ORIGIN);
    faults.extend(off(&Seen { what: "the origin of the part", got: part_origin, want: world }));
    let sub_origin = in_world(&bench, ItemRef::Record(AnyId::Component(sub)), Point3::ORIGIN);
    faults.extend(off(&Seen {
        what: "the origin of the subassembly",
        got: sub_origin,
        want: Point3 { x: 5.0, y: 0.0, z: 0.0 },
    }));
    let kept = bench.session.read().doc().component(part).map(|c| c.placement.point(Point3::ORIGIN));
    faults.extend(off(&Seen {
        what: "the part in its subassembly",
        got: kept.expect("the part"),
        want: Point3 { x: 0.0, y: 7.0, z: 0.0 },
    }));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_component_is_shifted_placed_turned_and_grounded() {
    let mut bench = Bench::new("nesting-place-ops");
    let part = bench.new_part(Placement::IDENTITY);
    let mut faults = Vec::new();
    let origin = |bench: &Bench| in_world(bench, ItemRef::Record(AnyId::Component(part)), Point3::ORIGIN);
    let place = |bench: &mut Bench, placement| {
        let _placed = bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: part, placement })));
    };
    place(&mut bench, Placement::shift(Vec3 { x: 3.0, y: 4.0, z: 0.0 }));
    faults.extend(off(&Seen {
        what: "shifted by (3, 4, 0)",
        got: origin(&bench),
        want: Point3 { x: 3.0, y: 4.0, z: 0.0 },
    }));
    place(&mut bench, Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 }));
    faults.extend(off(&Seen {
        what: "placed at (0, 0, 5)",
        got: origin(&bench),
        want: Point3 { x: 0.0, y: 0.0, z: 5.0 },
    }));
    place(&mut bench, Placement::IDENTITY);
    let turns = XyzTurns { x: Angle::degrees(0.0), y: Angle::degrees(0.0), z: Angle::degrees(90.0) };
    // turned about its own origin, where it stands in the world
    let about = in_world(&bench, ItemRef::Record(AnyId::Component(part)), Point3::ORIGIN);
    let goal = PlacementGoal { component: part, turns, origin: GoalOrigin::TurnedAbout { about } };
    let turned = {
        let read = bench.session.read();
        placed_toward(read.doc(), &read.facts(), goal).expect("a turn of the part")
    };
    let _turned = bench.run(&OpRequest::Assembly(AssemblyOp::Place(turned)));
    let x_end = in_world(&bench, ItemRef::Record(AnyId::Component(part)), Point3 { x: 1.0, y: 0.0, z: 0.0 });
    faults.extend(off(&Seen {
        what: "(1, 0, 0) turned 90 deg about Z",
        got: x_end,
        want: Point3 { x: 0.0, y: 1.0, z: 0.0 },
    }));
    let grounding = |bench: &Bench| bench.session.read().doc().component(part).map(|c| c.grounding);
    if grounding(&bench) != Some(Grounding::Free) {
        faults.push(format!("a new part is {:?}, not free", grounding(&bench)));
    }
    let ground = SetGrounding { component: part, grounding: Grounding::Grounded };
    let _grounded = bench.run(&OpRequest::Assembly(AssemblyOp::Ground(ground)));
    if grounding(&bench) != Some(Grounding::Grounded) {
        faults.push(format!("grounded, the part is {:?}", grounding(&bench)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_component_is_hidden_shown_and_renamed_and_one_deleted_is_refused_as_gone() {
    let mut bench = Bench::new("nesting-shown-named");
    let part = bench.new_part(Placement::IDENTITY);
    let gone = bench.new_part(Placement::IDENTITY);
    let shown = |component, visibility| {
        OpRequest::Assembly(AssemblyOp::Visibility(SetVisibility {
            target: VisibilityTarget::One(component),
            visibility,
        }))
    };
    let renamed = |component, text: &str| {
        OpRequest::Assembly(AssemblyOp::Rename(RenameRec {
            beside: Vec::new(),
            id: component,
            name: Name::Given(text.to_owned()),
        }))
    };
    let record = |bench: &Bench| bench.session.read().doc().component(part).cloned().expect("the part");
    let mut faults = Vec::new();
    let _hidden = bench.run(&shown(part, Visibility::Hidden));
    if record(&bench).visibility != Visibility::Hidden {
        faults.push("hidden, the part is still shown".to_owned());
    }
    let _shown = bench.run(&shown(part, Visibility::Shown));
    if record(&bench).visibility != Visibility::Shown {
        faults.push("shown again, the part is still hidden".to_owned());
    }
    let _renamed = bench.run(&renamed(part, "bracket"));
    if record(&bench).name != Name::Given("bracket".to_owned()) {
        faults.push(format!("renamed \"bracket\", the part is {:?}", record(&bench).name));
    }
    let _deleted = bench
        .run(&OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component: gone, dependents: Cascade::Alone })));
    let want = Refusal::gone(AnyId::Component(gone));
    let hidden_gone = bench.refused(&shown(gone, Visibility::Hidden));
    if hidden_gone != want {
        faults.push(format!("a component deleted, hidden: {hidden_gone:?}, not gone"));
    }
    let renamed_gone = bench.refused(&renamed(gone, "nowhere"));
    if renamed_gone != want {
        faults.push(format!("a component deleted, renamed: {renamed_gone:?}, not gone"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CONNECTOR OF A SUBASSEMBLY ON AN EDGE OF A PART INSIDE IT STANDS WHERE THE EDGE DOES: a subassembly at x = 10, a
/// part in it at x = 5 more, a block built in the part. A connector owned by the subassembly on a straight edge of the
/// block stands at the middle of that edge as the world sees it, 15 along X from where the part's own space puts it;
/// a rigid joint from the origin of a grounded part of the root to that connector brings the edge's middle onto that
/// origin.
#[test]
fn a_connector_of_a_subassembly_on_an_edge_of_a_part_inside_it_stands_where_the_edge_does() {
    let mut bench = Bench::new("nesting-connector-of-sub");
    let shift = |x| Placement::shift(Vec3 { x, y: 0.0, z: 0.0 });
    let nest = nest(&mut bench, Places { sub: shift(10.0), part: shift(5.0) });
    let block = block_of_square(&mut bench);
    bench.in_root();
    bench.settle();
    let edge = bench
        .body(block)
        .built
        .edges()
        .iter()
        .find(|e| e.is_straight())
        .cloned()
        .expect("a straight edge of the block");
    let anchor = ConnectorAnchor::EdgeMiddle {
        body: Bench::body_ref(block),
        edge: qymcad_doc::TopoRef::one(bench.pick(block, edge.name)),
    };
    let connector = made_connector(&mut bench, of_its_own(nest.sub, anchor));
    let mut faults = Vec::new();
    let want = edge.middle + Vec3 { x: 15.0, y: 0.0, z: 0.0 };
    match frame_of(&bench, connector) {
        Some(f) if f.origin.distance(want) < 1e-6 => {}
        other => faults.push(format!("the connector of the subassembly stands {other:?}, not at {want:?}")),
    }
    let grounded = bench.new_part(Placement::IDENTITY);
    bench.ground(grounded);
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(grounded),
        second: ConnectorPick::Existing(connector),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    match frame_of(&bench, connector) {
        Some(f) if f.origin.distance(Point3::ORIGIN) < 1e-6 => {}
        other => faults.push(format!("joined to the origin of the root's part, the connector stands {other:?}")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The camera of the 3D view the session shows; `None` while the view is flat.
fn camera_shown(bench: &Bench) -> Option<Camera> {
    match bench.session.read().view().view {
        View::Space(camera) => Some(camera),
        View::Flat(_) => None,
    }
}

#[test]
fn a_part_stepped_into_is_seen_as_at_its_zero_and_the_step_back_gives_the_assembly_view_back() {
    let mut bench = Bench::new("ported-part-seen-at-zero");
    let at = Placement {
        rotation: Rotation3::about(Unit3::Z, Angle::degrees(90.0)),
        shift: Vec3 { x: 100.0, y: 20.0, z: 5.0 },
    };
    let part = bench.new_part(at);
    let before = camera_shown(&bench).expect("a 3D view in the assembly");
    // a point of the part's own frame, where it lands on screen while the part would stand at the zero
    let own = Point3 { x: 10.0, y: 5.0, z: 2.0 };
    let at_zero = before.project(own).screen;
    bench.enter(part);
    let mut faults = Vec::new();
    match camera_shown(&bench) {
        Some(inside) => {
            let landed = inside.project(at.point(own)).screen;
            if landed.distance(at_zero) > 1e-6 {
                faults.push(format!("inside the part its point lands at {landed:?}, not {at_zero:?} as at its zero"));
            }
            if inside.orbit != before.orbit {
                faults.push(format!("stepping in turned the view: {:?} -> {:?}", before.orbit, inside.orbit));
            }
        }
        None => faults.push("inside the part the view is flat".to_owned()),
    }
    bench.in_root();
    let back = camera_shown(&bench);
    if back != Some(before) {
        faults.push(format!("the step back gave {back:?}, not the assembly's view {before:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN UNDO THAT TAKES THE PERSON INTO A LEVEL KEEPS THE WAY BACK OUT OF IT: a part stepped into, a sketch laid in it,
/// the part left; at the root the sketch undone - the person stands in the part again, where the step was taken, and
/// the way back keeps the root's view: the part left again, the root's view comes back as it was.
#[test]
fn an_undo_into_a_level_keeps_the_way_back_out_of_it() {
    let mut bench = Bench::new("undo-into-a-level");
    let at = Placement { rotation: Rotation3::IDENTITY, shift: Vec3 { x: 100.0, y: 0.0, z: 0.0 } };
    let part = bench.new_part(at);
    bench.enter(part);
    let _sketch = bench.sketch();
    bench.in_root();
    let before = camera_shown(&bench).expect("a 3D view in the assembly");
    bench.session.undo();
    bench.settle();
    let worked_in = bench.session.read().context().components().len();
    let kept =
        bench.session.read().view().kept.iter().filter(|k| k.reason == qymcad_view::KeepReason::StepInto).count();
    bench.in_root();
    let back = camera_shown(&bench);
    assert!(
        worked_in == 1 && kept == 1 && back == Some(before),
        "after the undo {worked_in} levels deep, {kept} ways back kept; the step back gave {back:?}, not {before:?}"
    );
}

/// A NEIGHBOUR IS HIDDEN AROUND A PART ONLY BESIDE IT, IN THE SAME ASSEMBLY: a part inside a subassembly hides a part
/// beside it there, in one step, and shows it again; every other pair - the part itself, a component of another
/// assembly, the subassembly it stands in, the root, an assembly worked in, a component gone - is refused in words at
/// the component asked about and the document is left as it was.
#[test]
fn a_neighbour_is_hidden_around_a_part_only_beside_it_and_every_other_pair_is_refused() {
    use qymcad_doc::RefusalPlace;
    use qymcad_phrase::{Phrase, key};
    let mut bench = Bench::new("nesting-hidden-around");
    let Nest { root, sub, part } = nest(&mut bench, Places { sub: Placement::IDENTITY, part: Placement::IDENTITY });
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let beside = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let far = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
    let gone = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let _deleted = bench
        .run(&OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component: gone, dependents: Cascade::Alone })));
    let around = |part, other, visibility| {
        OpRequest::Assembly(AssemblyOp::Visibility(SetVisibility {
            target: VisibilityTarget::InContext { part, other },
            visibility,
        }))
    };
    let hides = |bench: &Bench| {
        let read = bench.session.read();
        read.doc().component(part).is_some_and(|record| record.context_hidden.hides(beside))
    };
    let mut faults = Vec::new();
    let _hidden = bench.run(&around(part, beside, Visibility::Hidden));
    if !hides(&bench) {
        faults.push("hidden beside, the part does not hide it".to_owned());
    }
    let _shown = bench.run(&around(part, beside, Visibility::Shown));
    if hides(&bench) {
        faults.push("shown again beside, the part still hides it".to_owned());
    }
    let not_around = |other| {
        Refusal::said(Phrase::new(key!("op-refused-not-around")), RefusalPlace::Record(AnyId::Component(other)))
    };
    let rows = [
        Pair { what: "the part itself", worked: part, other: part, want: not_around(part) },
        Pair { what: "a part of another assembly", worked: part, other: far, want: not_around(far) },
        Pair { what: "the subassembly it stands in", worked: part, other: sub, want: not_around(sub) },
        Pair { what: "the root", worked: part, other: root, want: not_around(root) },
        Pair { what: "an assembly worked in", worked: sub, other: far, want: not_around(far) },
        Pair { what: "a component gone", worked: part, other: gone, want: Refusal::gone(AnyId::Component(gone)) },
    ];
    for pair in rows {
        let key = bench.session.read().state().key;
        let refused = bench.refused(&around(pair.worked, pair.other, Visibility::Hidden));
        if refused != pair.want || bench.session.read().state().key != key {
            faults.push(format!("{}: {refused:?}", pair.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A pair asked to be hidden around a part, and the refusal it must meet.
struct Pair {
    /// What the pair is, for the report.
    what: &'static str,
    /// The component worked in context.
    worked: Id<ComponentRec>,
    /// The component asked to be hidden around it.
    other: Id<ComponentRec>,
    /// The refusal.
    want: Refusal,
}
