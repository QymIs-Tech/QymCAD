//! A sketch as a whole: made on a plane of the world, a datum plane, a face of its own part or a face of another
//! component (through an external reference, designed in context), placed on another plane, its origin moved within
//! its plane, renamed, deleted, and the references found by place at the rebuild accepted.

use qymcad_doc::{
    AnyId, BodyRef, ComponentRec, DocView, Edit, ExternalSource, FeatureKind, FrameShift, Id, Name, NameKind, NameMove,
    Node, NodePlace, NodeState, Record, Refusal, RememberedRegions, SketchFrame, SketchPlane, SketchPointRec,
    SketchRec, Store, StoreEdit, TopoMap, TopoRef,
};
use qymcad_math::{Angle, Point2, SeatRule};

use super::work::Work;
use crate::feature::{PastReads, past_its_reads};
use crate::naming::auto_name;
use crate::remove::{deletion, remove_all};
use crate::{
    AcceptSketchFound, Applied, ApplyCtx, DeleteSketch, FaceRef, NewSketch, RenameRec, ReplaceSeat, SketchOrigin,
    SketchSeat,
};

/// The plane a seat puts a sketch on.
pub(super) fn plane_of(seat: &SketchSeat) -> SketchPlane {
    match seat {
        SketchSeat::World(base) => SketchPlane::World(*base),
        SketchSeat::Datum(plane) => SketchPlane::Datum(*plane),
        SketchSeat::Face(FaceRef { body, face }) | SketchSeat::ForeignFace(FaceRef { body, face }) => {
            SketchPlane::Face { body: *body, face: face.clone() }
        }
    }
}

/// THE RULE A SKETCH OF `part` IS SEATED BY ON `seat`: on a face, X as a new sketch lays it, held from then on
/// ([`SeatRule::held_on`]) in the frame of the face's body as the last rebuild laid the face - the frame the rebuild
/// seats in, so the sketch turns with the face and, on a face of another component, with that component; on a plane,
/// and on a face no rebuild has laid yet or whose component stands nowhere, as the face is seen from outside
/// ([`SeatRule::FromOutside`]).
fn rule_on(ctx: &ApplyCtx<'_>, view: DocView<'_>, part: Id<ComponentRec>, seat: &SketchSeat) -> SeatRule {
    let held = match seat {
        SketchSeat::Face(FaceRef { body, face }) => {
            ctx.facts.face_place(*body, face).map(|place| SeatRule::held_on(place.body_normal))
        }
        SketchSeat::ForeignFace(FaceRef { body, face }) => foreign_held(ctx, &Held { view, part, body: *body, face }),
        SketchSeat::World(_) | SketchSeat::Datum(_) => None,
    };
    held.unwrap_or(SeatRule::FromOutside)
}

/// A sketch of `part` seated on the face `face` of `body`, of another component, read in `view`.
struct Held<'a> {
    view: DocView<'a>,
    part: Id<ComponentRec>,
    body: BodyRef,
    face: &'a TopoRef,
}

/// The X a sketch on a face of another component holds, in the frame of the face's body: the X the rule from outside
/// gives the face carried into the sketch's part - where the tool shows the new sketch - carried back. `None` when the
/// face or either component cannot be placed.
fn foreign_held(ctx: &ApplyCtx<'_>, held: &Held<'_>) -> Option<SeatRule> {
    let &Held { view, part, body, face } = held;
    let place = ctx.facts.face_place(body, face)?;
    let source = view.node(body.node)?.part;
    let world = |component| crate::seen_world(view, ctx.facts, AnyId::Component(component)).ok();
    let carry = world(source)?.then(world(part)?.inverse());
    let seen = carry.rotation.apply_unit(place.body_normal);
    let SeatRule::HeldX { x } = SeatRule::held_on(seen) else { return None };
    Some(SeatRule::HeldX { x: carry.rotation.inverse().apply_unit(x) })
}

/// What tells a sketch of nothing from another.
pub(crate) struct Blank {
    pub(crate) id: Id<SketchRec>,
    pub(crate) name: Name,
    pub(crate) plane: SketchPlane,
    pub(crate) frame: SketchFrame,
}

/// A sketch of nothing but the points of its frame.
///
/// # Errors
///
/// The refusal of a store holding two points of one id.
pub(crate) fn blank(of: Blank) -> Result<SketchRec, Refusal> {
    let Blank { id, name, plane, frame } = of;
    let mut points: Store<SketchPointRec> = Store::default();
    {
        let mut writer = StoreEdit::over(&mut points);
        writer.insert(SketchPointRec::drawn(frame.anchor, Point2::ORIGIN))?;
        writer.insert(SketchPointRec::drawn(frame.origin, Point2::ORIGIN))?;
        writer.insert(SketchPointRec::drawn(frame.x_guide, Point2 { x: 1.0, y: 0.0 }))?;
        writer.insert(SketchPointRec::drawn(frame.y_guide, Point2 { x: 0.0, y: 1.0 }))?;
    }
    Ok(SketchRec {
        id,
        name,
        plane,
        frame,
        source: None,
        points,
        entities: Store::default(),
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: RememberedRegions::default(),
    })
}

/// Makes a sketch with its frame, the node that holds its place in the timeline at the bar, and, on a face of another
/// component, the external reference the dependency is held by.
pub(super) fn create(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, op: &NewSketch) -> Result<Applied, Refusal> {
    let seat = rule_on(ctx, edit.view().as_view(), op.part, &op.seat);
    let frame = SketchFrame {
        anchor: edit.new_id(),
        origin: edit.new_id(),
        x_guide: edit.new_id(),
        y_guide: edit.new_id(),
        shift: FrameShift::of(op.origin, Angle::ZERO),
        seat,
    };
    let name = auto_name(edit.view().as_view(), NameKind::Sketch);
    let id: Id<SketchRec> = edit.new_id();
    let sketch = blank(Blank { id, name: name.clone(), plane: plane_of(&op.seat), frame })?;
    edit.sketches().insert(sketch)?;
    let mut made = vec![AnyId::Sketch(id)];
    let node = Node {
        id: edit.new_id(),
        // The node of a sketch is named as the sketch it holds, as every node of a record is.
        name,
        kind: FeatureKind::Sketch(id),
        part: op.part,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    made.push(AnyId::Node(edit.timeline().insert(node, NodePlace::AtBar)?));
    if let SketchSeat::ForeignFace(face) = &op.seat {
        made.push(external_ref(edit, op.part, face)?);
    }
    Ok(Applied { made, removed: Vec::new() })
}

/// The external reference a sketch on a face of another component reads through; one already held for that face by
/// the same component serves.
fn external_ref(edit: &mut Edit<'_>, part: Id<ComponentRec>, face: &FaceRef) -> Result<AnyId, Refusal> {
    crate::assembly::held_ref(edit, part, ExternalSource::Face { body: face.body, face: face.face.clone() })
}

/// The external references no sketch and no node of its part reads any more after the sketch `leaving` stops reading
/// them.
pub(crate) fn left_unread(edit: &Edit<'_>, leaving: Id<SketchRec>) -> Vec<AnyId> {
    let view = edit.view();
    let Some(sketch) = view.sketch(leaving) else {
        return Vec::new();
    };
    let SketchPlane::Face { body, face } = &sketch.plane else {
        return Vec::new();
    };
    let part = qymcad_doc::node_holding(view.as_view(), AnyId::Sketch(leaving)).map(|n| n.part);
    let source = ExternalSource::Face { body: *body, face: face.clone() };
    let others_read = view.sketches().iter().any(|s| {
        s.id != leaving && matches!(&s.plane, SketchPlane::Face { body: b, face: f } if b == body && f == face)
    });
    // an extrusion, a sweep or a loft of the part taking that face keeps the reference too
    let nodes_read = view
        .timeline()
        .in_order()
        .filter(|n| Some(n.part) == part)
        .any(|n| crate::assembly::faces_read(&n.kind).iter().any(|read| read.body == *body && read.face == *face));
    let others_read = others_read || nodes_read;
    if others_read {
        return Vec::new();
    }
    view.external_refs()
        .iter()
        .filter(|r| Some(r.consumer) == part && r.source == source)
        .map(|r| AnyId::ExternalRef(r.id))
        .collect()
}

/// Puts a sketch on another plane; a face of another component gets its external reference, and the one the sketch
/// read before goes when nothing else reads it.
pub(super) fn replace_seat(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, op: &ReplaceSeat) -> Result<Applied, Refusal> {
    let stale = left_unread(edit, op.sketch);
    let view = edit.view().as_view();
    let part = qymcad_doc::node_holding(view, AnyId::Sketch(op.sketch)).map(|node| node.part);
    let seat = part.map_or(SeatRule::FromOutside, |part| rule_on(ctx, view, part, &op.seat));
    {
        let mut sketches = edit.sketches();
        let sketch = sketches.get_mut(op.sketch).ok_or_else(|| Refusal::gone(AnyId::Sketch(op.sketch)))?;
        // a sketch seated by the positive axes keeps them: put back on the face it lost it stands as it was drawn; one
        // seated from outside or holding its X takes the rule of its new seat, the X it held being the old face's
        sketch.plane = plane_of(&op.seat);
        if sketch.frame.seat != SeatRule::PositiveAxes {
            sketch.frame.seat = seat;
        }
    }
    let mut made = Vec::new();
    if let SketchSeat::ForeignFace(face) = &op.seat {
        let part = qymcad_doc::node_holding(edit.view().as_view(), AnyId::Sketch(op.sketch)).map(|n| n.part);
        if let Some(part) = part {
            made.push(external_ref(edit, part, face)?);
        }
    }
    let stale: Vec<AnyId> = stale.into_iter().filter(|r| !made.contains(r)).collect();
    drop_refs(edit, &stale)?;
    let cycle = super::refusals::seat_built_on_it(op.sketch);
    past_its_reads(edit, PastReads { held: AnyId::Sketch(op.sketch), facts: ctx.facts, cycle })?;
    Ok(Applied { made, removed: stale })
}

/// A SKETCH GIVEN A PLANE OF ITS OWN WHERE IT STANDS: for a sketch whose support is gone, a datum plane laid where the
/// support last held it and the sketch seated on it, its X and its origin kept, by the one door of a sketch fixed where
/// it stands ([`crate::feature::fixed_where_it_stands`], `seat_on_datum`). The plane reads nothing and stands first in
/// the part; the sketch, out of the history, stands where it stands. Reported behaviour: a sketch whose face was gone
/// stood marked, with no way to keep it where it was on a support that holds it.
pub(super) fn plane_where_it_stands(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    sketch: Id<SketchRec>,
) -> Result<Applied, Refusal> {
    crate::feature::fixed_where_it_stands(edit, ctx.facts, sketch)
}

/// Takes the external references `stale` away, each alone: the references a sketch moved off a face leaves unread
/// ([`left_unread`]).
///
/// # Errors
///
/// The refusal of the removal.
pub(crate) fn drop_refs(edit: &mut Edit<'_>, stale: &[AnyId]) -> Result<(), Refusal> {
    if !stale.is_empty() {
        let doomed = deletion(edit.view().as_view(), stale, crate::Cascade::Alone);
        remove_all(edit, &doomed)?;
    }
    Ok(())
}

/// Moves the origin of a sketch within its plane and turns its axes about it there.
pub(super) fn set_origin(edit: &mut Edit<'_>, op: SketchOrigin) -> Result<Applied, Refusal> {
    let mut sketches = edit.sketches();
    let sketch = sketches.get_mut(op.sketch).ok_or_else(|| Refusal::gone(AnyId::Sketch(op.sketch)))?;
    sketch.frame.shift = FrameShift::of(op.at, op.turn);
    Ok(Applied::in_place())
}

/// Renames a sketch.
pub(super) fn rename(edit: &mut Edit<'_>, op: &RenameRec<SketchRec>) -> Result<Applied, Refusal> {
    let mut sketches = edit.sketches();
    let sketch = sketches.get_mut(op.id).ok_or_else(|| Refusal::gone(AnyId::Sketch(op.id)))?;
    sketch.name = op.name.clone();
    Ok(Applied::in_place())
}

/// Deletes a sketch by the one delete policy: its node and everything inside it go; what reads it stays red unless
/// the cascade is asked; the external reference it alone read goes.
pub(super) fn delete(edit: &mut Edit<'_>, op: DeleteSketch) -> Result<Applied, Refusal> {
    let mut roots = vec![AnyId::Sketch(op.sketch)];
    roots.extend(left_unread(edit, op.sketch));
    let doomed = deletion(edit.view().as_view(), &roots, op.dependents);
    remove_all(edit, &doomed)?;
    Ok(Applied { made: Vec::new(), removed: doomed.into_iter().collect() })
}

/// Takes the names found by place at the rebuild as the names the sketch and its projections hold.
pub(super) fn accept_found(edit: &mut Edit<'_>, op: &AcceptSketchFound) -> Result<Applied, Refusal> {
    let mut map = TopoMap::default();
    for rebind in &op.rebinds {
        map.insert(NameMove { from: rebind.was, to: rebind.now });
    }
    let mut work = Work::open(edit, op.sketch)?;
    work.sketch.rename_topology(&map);
    work.close()?;
    Ok(Applied::in_place())
}
