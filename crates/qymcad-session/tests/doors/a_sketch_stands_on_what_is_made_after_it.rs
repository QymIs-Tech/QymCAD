//! A SKETCH STANDS ON WHAT IS MADE AFTER IT: a sketch of a square extruded into a part, then a post standing beside it
//! and a datum plane made after them. The sketch is put on the top of the post, put on the datum plane, or the outline
//! of the post's top is projected into a sketch made before the post - each is done, the sketch standing where it stood
//! (out of the history) and what is built on it moving past an operation it reads now, nothing for a plane, and the
//! part builds whole; undone, the order is as it was, and redone as the move left it. Put on the top of its own
//! extrusion or of a rounding made on it, or projecting that top, it is refused in words, nothing changed: that face is
//! built from the sketch. Put on the datum plane standing past the rollback bar, it is done: the plane and the sketch
//! stand where they stand, the bar and the operations stay. Put on the top of the post standing past the bar, it is
//! refused in the words of the bar: the extrusion would read the post the bar puts aside. Reported behaviour: a sketch
//! put back on a face made after it was refused as an operation that would stand before what it reads.

use qymcad_doc::{AnyId, BarAt, BasePlane, FeatureKind, Id, Node, OffsetBase, SketchRec};
use qymcad_math::{Placement, Plane, Point2, Point3, Unit3, Vec2, Vec3};
use qymcad_ops::{
    AssemblyOp, ChangeFeature, FeatureOp, MirrorPartSpec, OpRequest, ProjSource, ProjectInto, ReplaceSeat, SketchOp,
    SketchSeat, TimelineOp,
};
use qymcad_rebuild::{BodyKey, NodeOutcome};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Rect, datum, order_place, plane_from, plane_made, rounding_of};

/// What the sketch made first is asked to read of what is made after it.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// Put on the top face of the post.
    OnTheTopOfThePost,
    /// Put on the datum plane.
    OnTheDatumPlane,
    /// The outline of the top of the post projected into it.
    TheTopOfThePostProjected,
    /// Put on the top face of its own extrusion.
    OnItsOwnExtrusion,
    /// Put on the top face of a rounding made on its extrusion: the rounding carries the extrusion's body on.
    OnTheRoundingOfItsExtrusion,
    /// The top of its own extrusion projected into it.
    ItsOwnExtrusionProjected,
    /// Put on the datum plane with the bar rolled back to the extrusion.
    OnTheDatumPlanePastTheBar,
    /// Put on the top face of the post with the bar standing right past the post: the bar follows the extrusion.
    OnTheTopOfThePostRightAboveTheBar,
    /// Put on the top face of the post with the bar rolled back to the extrusion: the post is put aside.
    OnTheTopOfThePostPastTheBar,
    /// The part mirrored whole into a part of its own, then a post made in a second part: the top of that post
    /// projected into it. The mirror reads the part as all its nodes leave it, so it moves past the extrusion.
    AnotherPartsPostProjectedPastTheMirror,
}

/// What the request is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Done, the part built whole.
    Done,
    /// Refused in the words that the seat is built on the sketch, nothing changed.
    RefusedAsBuiltOnIt,
    /// Refused in the words of the rollback bar, nothing changed.
    RefusedPastTheBar,
}

/// The part as the probe builds it.
struct Part {
    sketch: Id<SketchRec>,
    extrusion: Id<Node>,
    post: Id<Node>,
    plane: Id<qymcad_doc::PlaneRec>,
}

/// The sketch of a square 6 wide at (20, 0) extruded 5, a post 4 x 4 x 20 about the origin, and a datum plane 30 above
/// the XY plane, made in that order.
fn part(bench: &mut Bench) -> Part {
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 20.0, y: 0.0 }, half: Vec2 { x: 3.0, y: 3.0 } });
    let extrusion = bench.extrude(sketch, 5.0);
    let post = bench.block(Vec3 { x: 4.0, y: 4.0, z: 20.0 });
    let plane = plane_made(&bench.run(&datum(bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0))))
        .expect("the datum plane");
    Part { sketch, extrusion, post, plane }
}

/// A rounding R0.5 on an edge of the top of the extrusion of `part`, made after the rest.
fn rounding(bench: &mut Bench, part: &Part) -> Id<Node> {
    let edge = bench.edges_at(part.extrusion, 5.0).first().copied().expect("an edge of the top");
    bench.feature(rounding_of(part.extrusion, vec![bench.pick(part.extrusion, edge)]))
}

/// A request of the probe: what it asks, the record whose node the sketch reads then, and a node that stands below the
/// extrusion after the move (the extrusion itself where nothing else must).
struct Asking {
    request: OpRequest,
    reads: AnyId,
    below: Id<Node>,
}

/// The request of `asked` on `part`.
fn request(bench: &mut Bench, part: &Part, asked: Asked) -> Asking {
    let top_of = |bench: &Bench, node: Id<Node>| bench.face_ref(node, bench.top_face(BodyKey::own(node)));
    let seat = |seat: SketchSeat| OpRequest::Sketch(SketchOp::ReplaceSeat(ReplaceSeat { sketch: part.sketch, seat }));
    let on = |request: OpRequest, reads: AnyId| Asking { request, reads, below: part.extrusion };
    match asked {
        Asked::OnTheTopOfThePost | Asked::OnTheTopOfThePostRightAboveTheBar | Asked::OnTheTopOfThePostPastTheBar => {
            on(seat(SketchSeat::Face(top_of(bench, part.post))), AnyId::Node(part.post))
        }
        Asked::OnTheDatumPlane | Asked::OnTheDatumPlanePastTheBar => {
            on(seat(SketchSeat::Datum(part.plane)), AnyId::Plane(part.plane))
        }
        Asked::OnItsOwnExtrusion => {
            on(seat(SketchSeat::Face(top_of(bench, part.extrusion))), AnyId::Node(part.extrusion))
        }
        Asked::OnTheRoundingOfItsExtrusion => {
            let made = rounding(bench, part);
            on(seat(SketchSeat::Face(top_of(bench, made))), AnyId::Node(made))
        }
        Asked::AnotherPartsPostProjectedPastTheMirror => {
            let made = mirrored_and_another_post(bench);
            let request = projected(part.sketch, top_of(bench, made.post));
            Asking { request, reads: AnyId::Node(made.post), below: made.mirror }
        }
        Asked::TheTopOfThePostProjected | Asked::ItsOwnExtrusionProjected => {
            let of = if matches!(asked, Asked::ItsOwnExtrusionProjected) { part.extrusion } else { part.post };
            on(projected(part.sketch, top_of(bench, of)), AnyId::Node(of))
        }
    }
}

/// What the mirror row makes: the node of the mirror of the part, and the post of the second part.
struct Mirrored {
    mirror: Id<Node>,
    post: Id<Node>,
}

/// The part worked in mirrored whole through the plane x = -50 into a part of its own, then a second part holding a
/// post 4 x 4 x 10, the first part worked in again.
fn mirrored_and_another_post(bench: &mut Bench) -> Mirrored {
    let source = bench.part();
    let into = bench.root();
    let plane = Plane { origin: Point3 { x: -50.0, y: 0.0, z: 0.0 }, normal: Unit3::X };
    let spec = MirrorPartSpec { source, plane, into, made: qymcad_doc::CopiesMade::Clones };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(spec)));
    let mirror = bench
        .doc(|doc| {
            made.iter().find_map(|id| {
                let node = if let AnyId::Node(node) = id { Some(*node) } else { None }?;
                doc.timeline().node(node).is_some_and(|n| n.part != source).then_some(node)
            })
        })
        .expect("the node of the mirror");
    let second = bench.new_part(Placement::IDENTITY);
    let post = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 10.0 });
    bench.enter(source);
    Mirrored { mirror, post }
}

/// The request that projects the outline of `face` into `sketch` as construction, following it.
fn projected(sketch: Id<SketchRec>, face: qymcad_doc::FaceRef) -> OpRequest {
    OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::FaceOutline(face),
        follow: qymcad_doc::ProjectionFollow::Associative,
        usage: qymcad_doc::EntityUse::Construction,
    }))
}

#[test]
fn a_sketch_is_put_on_or_reads_what_is_made_after_it_and_the_part_builds_whole() {
    let table = [
        (Asked::OnTheTopOfThePost, Answer::Done),
        (Asked::OnTheDatumPlane, Answer::Done),
        (Asked::TheTopOfThePostProjected, Answer::Done),
        (Asked::OnItsOwnExtrusion, Answer::RefusedAsBuiltOnIt),
        (Asked::OnTheRoundingOfItsExtrusion, Answer::RefusedAsBuiltOnIt),
        (Asked::ItsOwnExtrusionProjected, Answer::RefusedAsBuiltOnIt),
        (Asked::OnTheDatumPlanePastTheBar, Answer::Done),
        (Asked::OnTheTopOfThePostPastTheBar, Answer::RefusedPastTheBar),
        (Asked::AnotherPartsPostProjectedPastTheMirror, Answer::Done),
        (Asked::OnTheTopOfThePostRightAboveTheBar, Answer::Done),
    ];
    for (asked, wanted) in table {
        let mut bench = Bench::new(&format!("sketch-on-what-is-after-{asked:?}"));
        let part = part(&mut bench);
        assert!(bench.faults().is_empty(), "GUARD {asked:?}: the part builds whole: {:?}", bench.faults());
        let bar = match asked {
            Asked::OnTheDatumPlanePastTheBar | Asked::OnTheTopOfThePostPastTheBar => Some(part.extrusion),
            Asked::OnTheTopOfThePostRightAboveTheBar => Some(part.post),
            Asked::OnTheTopOfThePost
            | Asked::OnTheDatumPlane
            | Asked::TheTopOfThePostProjected
            | Asked::OnItsOwnExtrusion
            | Asked::OnTheRoundingOfItsExtrusion
            | Asked::ItsOwnExtrusionProjected
            | Asked::AnotherPartsPostProjectedPastTheMirror => None,
        };
        // the face asked is read while it is built: the bar rolled back puts the post aside
        let asking = request(&mut bench, &part, asked);
        if let Some(after) = bar {
            let _rolled = bench.run(&OpRequest::Timeline(TimelineOp::SetBar(BarAt::After(after))));
        }
        let before = bench.doc(|doc| doc.timeline().order().to_vec());
        let outcome = bench.outcome(&asking.request);
        let refused_in =
            |key: &str| matches!(&outcome, OpOutcome::Refused(refusal) if format!("{refusal:?}").contains(key));
        let answer = if matches!(outcome, OpOutcome::Done { .. }) {
            Answer::Done
        } else if refused_in("sketch-seat-built-on-it") {
            Answer::RefusedAsBuiltOnIt
        } else if refused_in("PastTheBar") {
            Answer::RefusedPastTheBar
        } else {
            panic!("{asked:?}: answered {outcome:?}")
        };
        assert_eq!(answer, wanted, "{asked:?}: {outcome:?}");
        match answer {
            Answer::Done => {
                assert!(bench.faults().is_empty(), "{asked:?}: the part builds whole: {:?}", bench.faults());
                let state = bench.session.read().derived().node(part.extrusion).map(|s| s.outcome.clone());
                assert!(matches!(state, Some(NodeOutcome::Built)), "{asked:?}: the extrusion stays built: {state:?}");
                let after = bench.doc(|doc| doc.timeline().order().to_vec());
                let sketch_node = bench.doc(|doc| {
                    qymcad_doc::node_holding(doc, AnyId::Sketch(part.sketch)).map(|node| node.id).expect("its node")
                });
                let place_in = |order: &[Id<Node>]| order.iter().position(|id| *id == sketch_node);
                let sketch_stays = place_in(&before) == place_in(&after);
                // an operation read: what is built on the sketch goes past it; a plane read: nothing moves
                let in_turn = if let AnyId::Node(_) = asking.reads {
                    let reads = order_place(&bench, asking.reads);
                    let extrusion = order_place(&bench, AnyId::Node(part.extrusion));
                    let below = order_place(&bench, AnyId::Node(asking.below));
                    reads < extrusion && extrusion <= below
                } else {
                    before == after
                };
                assert!(sketch_stays && in_turn, "{asked:?}: the sketch stays {sketch_stays}, in turn {in_turn}");
                if let Some(after) = bar {
                    let stands = bench.doc(|doc| doc.timeline().bar(bench.part()));
                    let kept = if matches!(asked, Asked::OnTheTopOfThePostRightAboveTheBar) {
                        stands == qymcad_doc::RollbackBar::After(part.extrusion)
                    } else {
                        stands == qymcad_doc::RollbackBar::After(after)
                    };
                    assert!(kept, "{asked:?}: the bar stands {stands:?}");
                }
                let moved = bench.doc(|doc| doc.timeline().order().to_vec());
                // a projection gets the edges the rebuild finds for it as a step of its own (`LayProjections`)
                let steps = if matches!(asked, Asked::TheTopOfThePostProjected) { 2 } else { 1 };
                bench.undo_steps(steps);
                assert_eq!(before, bench.doc(|doc| doc.timeline().order().to_vec()), "{asked:?}: undone");
                bench.redo_steps(steps);
                assert_eq!(moved, bench.doc(|doc| doc.timeline().order().to_vec()), "{asked:?}: redone");
                assert!(bench.faults().is_empty(), "{asked:?}: redone, the part builds whole: {:?}", bench.faults());
            }
            Answer::RefusedAsBuiltOnIt | Answer::RefusedPastTheBar => {
                let after = bench.doc(|doc| doc.timeline().order().to_vec());
                assert_eq!(before, after, "{asked:?}: nothing moved");
            }
        }
    }
}

/// The volume of the bodies the part shows: every body of it no later node takes in, mm^3.
fn shown_volume(bench: &Bench) -> f64 {
    let part = bench.part();
    bench
        .derived()
        .bodies()
        .values()
        .filter(|body| body.owner == part && body.consumed_by.is_none())
        .map(|body| body.built.mesh().volume())
        .sum()
}

/// THE PIECES OF A BODY PARTED AGAIN KEEP THEIR SLOTS: the square 6 x 6 extruded 5, its top edge rounded R0.5 on the
/// extrusion's own body, then its sketch put on the top of the post - the extrusion, now added to the post it stands
/// apart from, parts the body into two solids, and its own slot goes to the solid bearing its faces, not to the
/// nearest one: the rounding is built on the same edge, the part shows the post (320 mm^3) and the rounded square
/// (180 mm^3 less the 0.32 its rounding takes), and nothing lost is said. Reported behaviour: the rounding lost its
/// edge ("ref-lost-was-at") once the sketch under the extrusion was put on another face.
#[test]
fn the_pieces_of_a_body_parted_again_keep_their_slots_and_a_rounding_keeps_its_edge() {
    let mut bench = Bench::new("rounding-of-a-sketch-put-on-the-post");
    let part = part(&mut bench);
    let rounded = rounding(&mut bench, &part);
    bench.settle();
    assert_eq!(bench.state(rounded), Some(NodeOutcome::Built), "GUARD: the rounding is built");
    let asking = request(&mut bench, &part, Asked::OnTheTopOfThePost);
    // the run asks for a step done: a refusal stops the probe
    let _moved = bench.run(&asking.request);
    bench.settle();
    let state = bench.state(rounded);
    let said = bench.faults();
    let shown = shown_volume(&bench);
    // the rounding R0.5 along the edge of 6 takes (1 - pi / 4) x 0.25 x 6 = 0.32 mm^3
    let wanted = 320.0 + 180.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 0.25 * 6.0;
    assert!(
        state == Some(NodeOutcome::Built) && said.is_empty() && (shown - wanted).abs() < 0.05,
        "the rounding {state:?}, the part shows {shown} mm^3 not {wanted}, says {said:?}"
    );
}

/// A rounding R0.5 on an edge of the top of the extrusion of `part`, made after the rest, on the body the part shows
/// holding that edge, as a pick in the view takes it: the post added beside the extrusion holds it in a piece of its
/// own.
fn rounding_shown(bench: &mut Bench, part: &Part) -> Id<Node> {
    let edge = bench.edges_at(part.extrusion, 5.0).first().copied().expect("an edge of the top");
    let owner = bench.part();
    let derived = bench.derived();
    let shown = derived
        .bodies()
        .keys()
        .copied()
        .find(|key| {
            derived.bodies().get(key).is_some_and(|body| {
                body.owner == owner && body.consumed_by.is_none() && body.lines.iter().any(|line| line.name == edge)
            })
        })
        .expect("the body shown holding the edge");
    let picked = qymcad_doc::Picked { name: edge, seen: bench.derived().seen_place(shown, edge) };
    let mut kind = rounding_of(part.extrusion, vec![picked]);
    if let FeatureKind::Fillet(fillet) = &mut kind {
        fillet.source = qymcad_doc::BodyRef { node: shown.node, slot: shown.slot };
    }
    bench.feature(kind)
}

/// A ROUNDING ON THE EXTRUSION OF A SKETCH PUT ELSEWHERE KEEPS ITS EDGE: the square 6 x 6 extruded 5, its top edge
/// rounded R0.5, then its sketch put on the top of the post or on the datum plane - the extrusion, now added beside
/// the post it stands apart from, keeps its own body; the rounding is built on the same edge of it, the part shows the
/// post (320 mm^3) and the rounded square (180 mm^3 less the 0.32 its rounding takes), and nothing lost is said.
/// Reported behaviour: the rounding lost its edge ("ref-lost-was-at") once the sketch under the extrusion was put on
/// another face.
#[test]
fn a_rounding_on_the_extrusion_of_a_sketch_put_elsewhere_keeps_its_edge() {
    let mut faults = Vec::new();
    for asked in [Asked::OnTheTopOfThePost, Asked::OnTheDatumPlane] {
        let mut bench = Bench::new(&format!("rounding-of-a-sketch-put-{asked:?}"));
        let part = part(&mut bench);
        let rounded = rounding_shown(&mut bench, &part);
        bench.settle();
        assert_eq!(bench.state(rounded), Some(NodeOutcome::Built), "GUARD {asked:?}: the rounding is built");
        // the rounding R0.5 along the edge of 6 takes (1 - pi / 4) x 0.25 x 6 = 0.32 mm^3
        let wanted = 320.0 + 180.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 0.25 * 6.0;
        let first = shown_volume(&bench);
        assert!((first - wanted).abs() < 0.05, "GUARD {asked:?}: the part shows {first} mm^3, not {wanted}");
        let asking = request(&mut bench, &part, asked);
        // the run asks for a step done: a refusal stops the probe
        let _moved = bench.run(&asking.request);
        bench.settle();
        let kept = Kept { rounded, wanted };
        rounding_kept(&bench, kept, &format!("{asked:?} moved"), &mut faults);
        bench.undo_steps(1);
        bench.settle();
        rounding_kept(&bench, kept, &format!("{asked:?} undone"), &mut faults);
        bench.redo_steps(1);
        bench.settle();
        rounding_kept(&bench, kept, &format!("{asked:?} redone"), &mut faults);
        let opened = bench.reopened("rounding.qcad");
        rounding_kept(&opened, kept, &format!("{asked:?} saved and opened"), &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A rounding and the volume the part shows with it, mm^3.
#[derive(Clone, Copy)]
struct Kept {
    rounded: Id<Node>,
    wanted: f64,
}

/// The rounding of `kept` built, nothing said and the part showing `kept.wanted`; a fault noted in `faults` under
/// `when` otherwise.
fn rounding_kept(bench: &Bench, kept: Kept, when: &str, faults: &mut Vec<String>) {
    let Kept { rounded, wanted } = kept;
    let state = bench.state(rounded);
    let said = bench.faults();
    let shown = shown_volume(bench);
    if state != Some(NodeOutcome::Built) || !said.is_empty() || (shown - wanted).abs() > 0.05 {
        faults.push(format!("{when}: the rounding {state:?}, the part shows {shown} mm^3 not {wanted}, says {said:?}"));
    }
}

/// Where a box is joined to the body of the part after the sketch is put on the top of the post.
#[derive(Clone, Copy, Debug)]
enum Joined {
    /// At the end, past the rounding: the rounding's body is the part's.
    AtTheEnd,
    /// Right after the extrusion, before the rounding: the box takes the body the square stands in.
    RightAfterTheExtrusion,
}

/// A BODY JOINED AFTER THE SKETCH IS PUT ELSEWHERE KEEPS THE ROUNDING: the sketch of the rounded square put on the
/// top of the post, then a box 2 x 2 x 2 apart from both joined to the part's body at the end or right after the
/// extrusion - the rounding is built on the edge it names, the part shows the post, the rounded square and the box
/// (8 mm^3 more), nothing is shown twice, and the same after save and open.
#[test]
fn a_body_joined_after_the_sketch_is_put_elsewhere_keeps_the_rounding() {
    let mut faults = Vec::new();
    for joined in [Joined::AtTheEnd, Joined::RightAfterTheExtrusion] {
        let mut bench = Bench::new(&format!("joined-after-a-sketch-put-{joined:?}"));
        let part = part(&mut bench);
        let rounded = rounding_shown(&mut bench, &part);
        bench.settle();
        let asking = request(&mut bench, &part, Asked::OnTheTopOfThePost);
        // the run asks for a step done: a refusal stops the probe
        let _moved = bench.run(&asking.request);
        bench.settle();
        let place = match joined {
            Joined::AtTheEnd => qymcad_doc::NodePlace::AtBar,
            Joined::RightAfterTheExtrusion => qymcad_doc::NodePlace::After(part.extrusion),
        };
        let block = crate::bench::Block {
            size: Vec3 { x: 2.0, y: 2.0, z: 2.0 },
            at: Vec3 { x: -20.0, y: 0.0, z: 0.0 },
            combine: qymcad_doc::Combine::Add(qymcad_doc::Target::PartBody),
        };
        let _box = bench.box_primitive_at(block, place);
        bench.settle();
        let wanted = 320.0 + 180.0 - (1.0 - std::f64::consts::FRAC_PI_4) * 0.25 * 6.0 + 8.0;
        let kept = Kept { rounded, wanted };
        rounding_kept(&bench, kept, &format!("{joined:?}"), &mut faults);
        let opened = bench.reopened("joined.qcad");
        rounding_kept(&opened, kept, &format!("{joined:?} saved and opened"), &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH MADE AFTER WHAT IT IS PUT ON IS PUT ON IT AS ONE MADE BEFORE: the square 6 x 6 at (20, 0) drawn again in a
/// sketch made after the post, the extrusion made before the post set to extrude that sketch, then the sketch put on
/// the top of the post - done, as for the sketch made before the post: the extrusion takes its place past the post,
/// the part builds whole, and undone the order is as it was. Where the sketch stands in the list is no reason: a
/// sketch stands out of the history. Reported behaviour: the move was refused as "built on it" because the sketch
/// stood past the post.
#[test]
fn a_sketch_made_after_what_it_is_put_on_is_put_on_it_as_one_made_before() {
    let mut bench = Bench::new("sketch-made-after-the-post");
    let part = part(&mut bench);
    let later = bench.sketch();
    bench.rect(later, Rect { centre: Point2 { x: 20.0, y: 0.0 }, half: Vec2 { x: 3.0, y: 3.0 } });
    let profiles: Vec<_> = bench.sketch_held(later).contours.ids().collect();
    let Some(FeatureKind::Prism(mut prism)) = bench.doc(|doc| doc.node(part.extrusion).map(|n| n.kind.clone())) else {
        panic!("GUARD: the extrusion is a prism");
    };
    prism.profiles = profiles;
    let change = ChangeFeature { node: part.extrusion, spec: FeatureKind::Prism(prism) };
    let changed = bench.outcome(&OpRequest::Feature(FeatureOp::Change(Box::new(change))));
    assert!(matches!(changed, OpOutcome::Done { .. }), "GUARD: the extrusion set to the later sketch: {changed:?}");
    bench.settle();
    let before = bench.doc(|doc| doc.timeline().order().to_vec());
    let top = bench.face_ref(part.post, bench.top_face(BodyKey::own(part.post)));
    let seat = OpRequest::Sketch(SketchOp::ReplaceSeat(ReplaceSeat { sketch: later, seat: SketchSeat::Face(top) }));
    let moved = bench.outcome(&seat);
    bench.settle();
    let post = order_place(&bench, AnyId::Node(part.post));
    let extrusion = order_place(&bench, AnyId::Node(part.extrusion));
    let faults = bench.faults();
    assert!(
        matches!(moved, OpOutcome::Done { .. }) && post < extrusion && faults.is_empty(),
        "the move {moved:?}; the post at {post}, the extrusion at {extrusion}; said {faults:?}"
    );
    bench.undo_steps(1);
    assert_eq!(before, bench.doc(|doc| doc.timeline().order().to_vec()), "undone, the order is as it was");
}
