//! The break of a reference to a sketch of another component: the sketch copied into each part that builds from it,
//! seated on a fixed datum plane laid where the sketch's plane was last, and the nodes of the part taken onto the
//! copy's contours, so the bodies they build stay where they stood and nothing of the part reads the other component.

use qymcad_doc::{
    AnyId, Edit, FeatureKind, FrameShift, Id, NameKind, Node, NodePlace, PlaneDef, PlaneRec, ProjectionFollow,
    ProjectionRec, Record, Refusal, SketchRec, StoreEdit, Value, node_holding,
};
use qymcad_math::{Angle, Frame3, Plane, SeatRule};

use super::{Reader, datum_node};
use crate::naming::auto_name;
use crate::{ApplyCtx, PasteSketch, SketchSeat};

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
    let name = auto_name(edit.view().as_view(), NameKind::Plane);
    let record = PlaneRec {
        id: edit.new_id(),
        name,
        def: PlaneDef::Manual { origin: frame.origin, normal },
        turn: Value::literal(turn.to_degrees()),
    };
    let datum = edit.planes().insert(record)?;
    let datum_at = datum_node(edit, frozen.first, FeatureKind::Plane(datum))?;
    let mut clip = original;
    clip.frame.shift = FrameShift::Shifted(seat.project(frame.origin));
    // a projection that follows a body of another component would keep the copy reading it: released, as the person
    // releases one, its curves stay as plain geometry where they stand
    let following: Vec<Id<ProjectionRec>> =
        clip.projections.iter().filter(|p| p.follow == ProjectionFollow::Associative).map(|p| p.id).collect();
    for id in following {
        let _released = StoreEdit::over(&mut clip.projections).remove(id);
    }
    let paste = PasteSketch { sketch: clip, seat: SketchSeat::Datum(datum), part: frozen.first.part };
    let pasted = crate::paste::pasted_sketch(edit, &paste, ctx)?;
    let holder = node_holding(edit.view().as_view(), AnyId::Sketch(pasted.sketch))
        .map(|node| node.id)
        .ok_or_else(|| gone(AnyId::Sketch(pasted.sketch)))?;
    edit.timeline().reorder(holder, NodePlace::After(datum_at))?;
    for id in &frozen.nodes {
        let mut node = edit.timeline().get(*id).cloned().ok_or_else(|| gone(AnyId::Node(*id)))?;
        node.remap(&pasted.map);
        edit.timeline().replace_kind(*id, node.kind)?;
    }
    made.extend([AnyId::Plane(datum), AnyId::Node(datum_at)]);
    made.extend(pasted.applied.made);
    Ok(())
}
