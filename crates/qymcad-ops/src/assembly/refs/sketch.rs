//! The break of a reference to a sketch of another component: the sketch copied into each part that builds from it,
//! seated on a fixed datum plane laid where the sketch's plane was last, and the nodes of the part taken onto the
//! copy's contours, so the bodies they build stay where they stood and nothing of the part reads the other component.

use qymcad_doc::{
    AnyId, ComponentRec, DatumRec, DocView, Edit, FrameShift, Id, Node, NodePlace, PlaneDef, ProjectionFollow, Record,
    Refusal, SketchPlane, SketchRec, Value, node_holding,
};
use qymcad_math::{Angle, Frame3, Placement, Plane, Point3, SeatRule, Unit3, Vec3};

use super::{Frozen, Reader};
use crate::{ApplyCtx, DerivedFacts, PasteSketch, SketchSeat};
use crate::{DatumShape, NewDatum, PlaneShape};

/// A copy of a sketch of another component in one part: the first of the part's nodes building from the sketch in the
/// order of building (the datum plane and the copy stand right above it), every such node of the part, the sketch, and
/// where its plane stood last in the frame of the part. One copy per part however many of its nodes read the sketch,
/// so they still share one sketch, as they shared the original.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FrozenSketch {
    /// The first reader of the part.
    pub(super) first: Reader,
    /// Every node of the part building from the sketch, the first included.
    pub(super) nodes: Vec<Id<Node>>,
    /// The sketch copied.
    pub(super) sketch: Id<SketchRec>,
    /// The plane of the sketch as it stood last, in the frame of the part: its origin at the sketch's origin, its X and
    /// Y the sketch's axes.
    pub(super) frame: Frame3,
}

/// COPIES A SKETCH OF ANOTHER COMPONENT INTO THE PART OF `frozen`: a fixed datum plane laid through the sketch's
/// origin with its normal, turned so the seat of a sketch on it ([`Frame3::seat_turned`]: the rule of a seat turned as
/// the datum is turned) has the sketch's X; the sketch pasted onto it ([`crate::paste::pasted_sketch`], the one door of
/// a sketch copied) with its origin shifted to where the sketch's origin stood, so no curve moves, and its projections
/// that follow a body released into plain geometry, so nothing of the part reads the other component; the plane and the
/// copy right above the first reader; every reader of the part taken onto the copy's contours by the map of the paste.
///
/// # Errors
///
/// The refusal of a write of the plane, its node, the paste, the move of the copy's node or a reader's kind.
pub(super) fn freeze_sketch(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    frozen: &FrozenSketch,
    made: &mut Vec<AnyId>,
) -> Result<(), Refusal> {
    let gone = |id: AnyId| Refusal::gone(id);
    let original = edit.view().sketch(frozen.sketch).cloned().ok_or_else(|| gone(AnyId::Sketch(frozen.sketch)))?;
    let frame = frozen.frame;
    let normal = frame.normal();
    let plane = Plane { origin: frame.origin, normal };
    // the copy is pasted as a new sketch is made, seated from outside: the datum is turned for that rule
    let rule = SeatRule::FromOutside;
    let turn = Frame3::seated(plane, Angle::ZERO, rule).x.get().turn_about(frame.x.get(), normal);
    let seat = Frame3::seated(plane, turn, rule);
    let shape = PlaneShape {
        def: PlaneDef::Manual { origin: frame.origin, normal, carried: Vec3::ZERO },
        turn: Value::literal(turn.to_degrees()),
    };
    let new = NewDatum {
        shape: DatumShape::Plane(shape),
        part: frozen.first.part,
        place: super::datum_place(edit.view().as_view(), frozen.first),
    };
    let crate::feature::Laid { record, node: datum_at } = crate::feature::lay(edit, &new)?;
    let DatumRec::Plane(datum) = record else { return Err(gone(record.id())) };
    let mut clip = original;
    clip.frame.shift = FrameShift::Shifted(seat.project(frame.origin));
    // a projection that follows a body of another component would keep the copy reading it: released, as the person
    // releases one, its curves stay as plain geometry where they stand
    clip.release_projections(|projection| projection.follow == ProjectionFollow::Associative);
    let paste = PasteSketch { sketch: clip, seat: SketchSeat::Datum(datum), part: frozen.first.part };
    let pasted = crate::paste::pasted_sketch(edit, &paste, ctx)?;
    let holder = node_holding(edit.view().as_view(), AnyId::Sketch(pasted.sketch))
        .map(|node| node.id)
        .ok_or_else(|| gone(AnyId::Sketch(pasted.sketch)))?;
    let named = crate::feature::named_reads(edit.base().view(), ctx.facts);
    edit.timeline().reorder(holder, NodePlace::After(datum_at), &named)?;
    for id in &frozen.nodes {
        let mut node = edit.timeline().get(*id).cloned().ok_or_else(|| gone(AnyId::Node(*id)))?;
        node.remap(&pasted.map);
        edit.timeline().replace_kind(*id, node.kind)?;
    }
    made.extend([AnyId::Plane(datum), AnyId::Node(datum_at)]);
    made.extend(pasted.applied.made);
    Ok(())
}

/// Where a sketch frozen on a datum plane stands there, in the frame of its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HeldOn {
    /// The sketch.
    pub(crate) sketch: Id<SketchRec>,
    /// Its frame as it stands in its part now: its X and its origin are held.
    pub(crate) frame: Frame3,
}

/// WHERE `sketch` STANDS IN ITS PART NOW: the frame the last rebuild laid it in, in the world
/// ([`DerivedFacts::sketch_plane`]), brought into the part standing at `part`; `None` for a sketch never laid.
pub(crate) fn stands_in_part(facts: &dyn DerivedFacts, sketch: Id<SketchRec>, part: Placement) -> Option<Frame3> {
    facts.sketch_plane(sketch).map(|world| world.moved(part.inverse()))
}

/// WHERE `sketch` STANDS IN ITS PART, when it holds its own X ([`SeatRule::HeldX`]): the frame the last rebuild laid
/// it in, in the world ([`DerivedFacts::sketch_plane`]), brought into the part standing at `part`. What it holds on the
/// datum plane it is frozen on, so nothing of it turns; `None` for a sketch of another rule or not placed.
pub(super) fn held_in_part(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    sketch: Id<SketchRec>,
    part: Placement,
) -> Option<HeldOn> {
    let SeatRule::HeldX { .. } = view.sketch(sketch)?.frame.seat else { return None };
    stands_in_part(facts, sketch, part).map(|frame| HeldOn { sketch, frame })
}

/// Seats the sketches of one part on their frozen datum plane: the plane, its node right above the first of them in
/// the same part, and every sketch moved onto it ([`seat_on_datum`]).
pub(super) fn freeze(edit: &mut Edit<'_>, frozen: &Frozen, made: &mut Vec<AnyId>) -> Result<(), Refusal> {
    let place = super::datum_place(edit.view().as_view(), frozen.first);
    let seat = DatumSeat {
        origin: frozen.origin,
        normal: frozen.normal,
        part: frozen.first.part,
        place,
        sketches: &frozen.sketches,
        held: &frozen.held,
    };
    made.extend(seat_on_datum(edit, &seat)?);
    Ok(())
}

/// Sketches seated on a datum plane of their own laid where they stand.
pub(crate) struct DatumSeat<'a> {
    /// A point of the plane, in the frame of the part.
    pub(crate) origin: Point3,
    /// Its normal, in the frame of the part.
    pub(crate) normal: Unit3,
    /// The part.
    pub(crate) part: Id<ComponentRec>,
    /// Where the plane's node goes in the timeline.
    pub(crate) place: NodePlace,
    /// The sketches seated on it.
    pub(crate) sketches: &'a [Id<SketchRec>],
    /// Where each sketch that holds its own X stands there.
    pub(crate) held: &'a [HeldOn],
}

/// THE SKETCHES OF `seat` SEATED ON A DATUM PLANE LAID WHERE THEY STAND: a Manual plane through `origin` square to
/// `normal`, not turned, its node put in at `place`, every sketch moved onto it, one that holds its X keeping the X
/// and the origin it stands with. THE door of a sketch fixed where it stands - a reference broken, a sketch an
/// operation at the rollback bar reads from below. What was made: the plane and its node.
///
/// # Errors
///
/// The refusal of a write: a sketch gone, an id taken, the node's place gone.
pub(crate) fn seat_on_datum(edit: &mut Edit<'_>, seat: &DatumSeat<'_>) -> Result<Vec<AnyId>, Refusal> {
    let shape = PlaneShape {
        def: PlaneDef::Manual { origin: seat.origin, normal: seat.normal, carried: Vec3::ZERO },
        turn: Value::literal(0.0),
    };
    let new = NewDatum { shape: DatumShape::Plane(shape), part: seat.part, place: seat.place };
    let crate::feature::Laid { record, node } = crate::feature::lay(edit, &new)?;
    let DatumRec::Plane(plane) = record else { return Err(Refusal::gone(record.id())) };
    let mut sketches = edit.sketches();
    for id in seat.sketches {
        let sketch = sketches.get_mut(*id).ok_or_else(|| Refusal::gone(AnyId::Sketch(*id)))?;
        sketch.plane = SketchPlane::Datum(plane);
        if let Some(held) = seat.held.iter().find(|held| held.sketch == *id) {
            // the X it stands with has the turn of the sketch in it: what is left of its shift is its origin
            let rule = SeatRule::HeldX { x: held.frame.x };
            let laid = Frame3::seated(Plane { origin: seat.origin, normal: seat.normal }, Angle::ZERO, rule);
            sketch.frame.seat = rule;
            sketch.frame.shift = FrameShift::of(laid.project(held.frame.origin), Angle::ZERO);
        }
    }
    Ok(vec![AnyId::Plane(plane), AnyId::Node(node)])
}
