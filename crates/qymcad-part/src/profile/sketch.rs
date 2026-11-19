//! A new sketch: on a base plane of the world, on a datum plane, on a planar face of the part, or - with the path
//! bar's switch "In context" on - on a face of another part (designed in context, held through a live external
//! reference). The one job owned here: the tool that makes the sketch with one click, its spec and its contract. A
//! sketch is entered, never reopened by a tool.

use qymcad_doc::{AnyId, FeatureCode, ItemRef, Refusal, RefusalPlace, TopoKind};
use qymcad_math::Point2;
use qymcad_ops::{NewSketch, OpRequest, SketchOp, SketchSeat};
use qymcad_phrase::key;
use qymcad_pick::{PickScope, PlaneRef, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, BoxPlace, Draft, Ends, Flow, Follow, HitAnswer, IconId, IconRef, OpKind, Outcome, Pick, PreviewKind, Product,
    ProductKind, RefusalKind, ReopenTarget, RowKind, SketchOutcome, SlotKey, SlotValue, ToolContract, ToolHead,
    ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WrongAim, usual,
};

use super::SKETCH;
use super::frame::{BUDGET, Framed, Hooks, NOWHERE, SlotWords, command_spec, fixture, refused, slot};
use crate::common::BLOCK;
use crate::common::{
    PartFault, article, bench, builtin, element_of, face_ref, flat_plane_hit, in_context, part_of, part_worked, tool_id,
};

/// The keys of the new sketch's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    plane: SlotKey,
}

/// The new-sketch tool.
pub(super) fn tool() -> Result<Framed<Keys>, PartFault> {
    let keys = Keys { plane: SlotKey::new("plane")? };
    Ok(Framed { spec: spec(&keys)?, hooks: keys })
}

/// The spec: one slot, the plane - a base plane or a datum plane (also as its row), or a planar face shown anywhere;
/// the sketch is made as soon as it is filled. A plane or face selected before the tool makes the sketch at once.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("cmdname-new-sketch")),
        icon: IconRef::Builtin(IconId::SketchPickPlane),
        help: article("sketch/index")?,
    };
    let mut plane = slot(
        keys.plane.clone(),
        SlotWords { ask: key!("g-sketch-pick-hint"), readout: key!("opt-selected-n") },
        vec![WantKind::Plane, WantKind::Face],
    );
    plane.rows = vec![RowKind::Plane];
    plane.wants.scope = PickScope::AnyVisible;
    Ok(ToolSpec {
        flow: Flow::Action,
        slots: vec![plane],
        ends: Ends::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::InputsOnly,
        ..command_spec(tool_id(&bench()?, SKETCH)?, head, ProductKind::Operation(OpKind::Sketch))
    })
}

/// Where a sketch lies on what the plane slot holds: a face of a body of the part worked in is its own face, a face
/// of another part is designed in context; the face is held with the place it stood at.
pub(super) fn seat_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<SketchSeat> {
    match value {
        SlotValue::Plane(PlaneRef::Base(base)) => Some(SketchSeat::World(*base)),
        SlotValue::Plane(PlaneRef::Datum(plane))
        | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(plane)), sub: _ }) => {
            Some(SketchSeat::Datum(*plane))
        }
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) if sub.kind() == TopoKind::Face => {
            let element = element_of(value)?;
            let face = face_ref(read, element);
            Some(if own_face(value, read) { SketchSeat::Face(face) } else { SketchSeat::ForeignFace(face) })
        }
        SlotValue::Item(_) | SlotValue::Axis(_) | SlotValue::Space(_) | SlotValue::Sheet(_) => None,
    }
}

/// Whether a slot value is anything but a face of another part than the one worked in.
pub(super) fn own_face(value: &SlotValue, read: &ToolRead<'_>) -> bool {
    element_of(value).is_none_or(|element| part_of(read, element.sub.body()) == Some(part_worked(read)))
}

impl Hooks for Keys {
    /// A sketch whose origin goes onto the geometry says so once, as the released one said it (`vp-sketch-origin-bound`).
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> qymcad_tool::Derived {
        let bound = matches!(state.memo.numbers()[..], [_, _]);
        let said = qymcad_notice::Notice {
            tone: qymcad_phrase::Tone::Info,
            phrase: qymcad_phrase::Phrase::new(key!("vp-sketch-origin-bound")),
        };
        qymcad_tool::Derived { said_once: bound.then_some(said), ..qymcad_tool::Derived::default() }
    }

    fn pointer(&self, _state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        origin_snap(at, read)
    }

    fn start(&self, spec: &ToolSpec, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(spec, start))
    }

    /// A face of another part is taken only while the person designs in context; outside it the face is refused in
    /// words, as the other parts are only ghosts there. A face that is not flat carries no sketch and is refused in
    /// words too.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = flat_plane_hit(usual::fill_by_wants(spec, state, pick), &self.plane, read);
        if let HitAnswer::Fill(put) = &answer
            && !own_face(&put.value, read)
            && !in_context(read)
        {
            return HitAnswer::Refuse(refused(key!("part-sketch-needs-in-context"), RefusalPlace::Whole));
        }
        // a click by a corner of the face, or by a point of its edge, seats the sketch's origin there
        // (`vp-sketch-origin-bound`); a click away from both seats it as usual, no origin of an earlier click kept.
        // Reported behaviour: no point ran over the corners to choose the origin of the sketch.
        if let HitAnswer::Fill(put) = &answer {
            let memo = match corner_near(pick, read) {
                Some(origin) => qymcad_tool::Memo::of_numbers(&[origin.x, origin.y]),
                None => qymcad_tool::Memo::default(),
            };
            if memo != state.memo {
                let mut next = state.clone();
                next.slots.insert(put.slot.clone(), qymcad_tool::SlotFill { values: vec![put.value] });
                next.memo = memo;
                return HitAnswer::Replace(Box::new(next));
            }
        }
        answer
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let held = inputs.items(&self.plane).first();
        let taken = held.filter(|value| own_face(value, read) || in_context(read));
        let Some(seat) = taken.and_then(|v| seat_of(v, read)) else {
            return Draft::Waiting(Wanted::Slot(self.plane.clone()));
        };
        let part = part_worked(read);
        let origin = match state.memo.numbers()[..] {
            [x, y] => Point2 { x, y },
            _ => Point2::ORIGIN,
        };
        let request = OpRequest::Sketch(SketchOp::Create(NewSketch { seat, part, origin }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    /// A sketch is entered, not reopened: the tool reopens nothing, and a target handed to it is refused.
    fn reopen(&self, _spec: &ToolSpec, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }
}

/// The radius of the dot over the corner the origin of a sketch runs to, logical points, and of the ring about it and
/// its width: a disc of 4, a ring of 6.5 at 1.5.
const ORIGIN_DOT: f64 = 4.0;
/// See [`ORIGIN_DOT`].
const ORIGIN_RING: f64 = 6.5;
/// See [`ORIGIN_DOT`].
const ORIGIN_RING_WIDTH: f64 = 1.5;

/// THE POINT OVER THE CORNER OR THE POINT OF AN EDGE THE ORIGIN WOULD GO TO, while the pointer stands by one on a face
/// a click there seats the sketch on, or by a vertex or an edge of a body over a plane: a dot in the colour of a snap
/// in a ring in the colour of emphasis. Nothing away from every corner and edge, and nothing on a face the click refuses -
/// one that is not flat, or a face of another part outside the design in context.
fn origin_snap(at: &Pick, read: &ToolRead<'_>) -> Follow {
    use qymcad_raster::{Anchor, GlyphPiece, GlyphShape, Overlay, OverlayList, OverlayRole};
    use qymcad_view::ScreenVec;
    // a plane is the part's own; a face is taken in its own part, or in another while designing in context
    let taken = match at.on {
        qymcad_pick::Hit::Face { face, .. } => {
            in_context(read) || part_of(read, face.body()) == Some(part_worked(read))
        }
        qymcad_pick::Hit::Plane { .. } => true,
        qymcad_pick::Hit::Body { .. }
        | qymcad_pick::Hit::Edge { .. }
        | qymcad_pick::Hit::Corner { .. }
        | qymcad_pick::Hit::Axis { .. }
        | qymcad_pick::Hit::DatumPoint { .. }
        | qymcad_pick::Hit::Sketch { .. }
        | qymcad_pick::Hit::Contour { .. }
        | qymcad_pick::Hit::Glyph { .. }
        | qymcad_pick::Hit::Handle { .. }
        | qymcad_pick::Hit::Row { .. }
        | qymcad_pick::Hit::Place { .. } => return Follow::Nothing,
    };
    // the corner the click seats the origin at, read on a flat face only
    let seated = corner_near(at, read).is_some();
    let Some(corner) = corner_world(at, read).filter(|_| taken && seated) else { return Follow::Nothing };
    let mark = |piece: GlyphPiece, role: OverlayRole| Overlay::Glyph {
        at: Anchor::World { at: corner, shift: ScreenVec::ZERO },
        glyph: std::sync::Arc::new(GlyphShape { pieces: vec![piece] }),
        role,
    };
    let dot = mark(GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: ORIGIN_DOT }, OverlayRole::Snap);
    let ring = GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: ORIGIN_RING, width: ORIGIN_RING_WIDTH };
    Follow::Ghost(OverlayList { items: vec![dot, mark(ring, OverlayRole::SnapRing)] })
}

/// THE CORNER OF THE FACE UNDER THE PICK NEAREST IT, within the reach of the pick, in the world; away from every corner
/// the nearest point of an edge of the face within reach, as the released sketch ran its origin to a vertex first, then
/// to a point of an edge (`pick_vertex_pos`, `pick_edge_point`). Over a plane the vertex of a body the pointer stands
/// by, else the point of an edge ([`Pick::corner`]). `None` away from every corner and edge, or on anything but a face
/// or a plane.
fn corner_world(pick: &Pick, read: &ToolRead<'_>) -> Option<qymcad_math::Point3> {
    let face = match pick.on {
        qymcad_pick::Hit::Face { face, .. } => face,
        qymcad_pick::Hit::Plane { .. } => return pick.corner,
        qymcad_pick::Hit::Body { .. }
        | qymcad_pick::Hit::Edge { .. }
        | qymcad_pick::Hit::Corner { .. }
        | qymcad_pick::Hit::Axis { .. }
        | qymcad_pick::Hit::DatumPoint { .. }
        | qymcad_pick::Hit::Sketch { .. }
        | qymcad_pick::Hit::Contour { .. }
        | qymcad_pick::Hit::Glyph { .. }
        | qymcad_pick::Hit::Handle { .. }
        | qymcad_pick::Hit::Row { .. }
        | qymcad_pick::Hit::Place { .. } => return None,
    };
    let qymcad_pick::Hit::Face { at, .. } = pick.on else { return None };
    let around = qymcad_doc::TopoQuery::Adjacent {
        faces: Box::new(qymcad_doc::TopoQuery::Picks(vec![qymcad_doc::Picked { name: face.name(), seen: None }])),
    };
    let edges = read.facts.names_now(face.body(), &qymcad_doc::TopoRef::many(around))?;
    let facts: Vec<_> =
        edges.iter().filter_map(|edge| read.facts.edge_facts(face.body(), &crate::common::bare(*edge))).collect();
    let nearest = |points: &mut dyn Iterator<Item = qymcad_math::Point3>| {
        points.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).filter(|p| pick.grab.joins(p.distance(at)))
    };
    nearest(&mut facts.iter().flat_map(|f| [f.edge.start, f.edge.end]))
        .or_else(|| nearest(&mut facts.iter().filter_map(|f| on_edge(&f.edge, at))))
}

/// The point of `edge` nearest `at`: on a straight edge between its ends, on a whole circle on the circle; `None` on
/// an arc or any other curve, whose ends are its corners.
fn on_edge(
    edge: &qymcad_mesh::MeshEdge<qymcad_kernel_port::NameId>,
    at: qymcad_math::Point3,
) -> Option<qymcad_math::Point3> {
    match edge.shape {
        qymcad_mesh::EdgeShape::Straight => {
            qymcad_math::measure::Segment3::new(edge.start, edge.end - edge.start).map(|segment| segment.nearest(at))
        }
        qymcad_mesh::EdgeShape::Circular(circle)
            if edge.start.distance(edge.end) <= qymcad_math::tol::SAME_POINT.mm =>
        {
            qymcad_math::measure::Circle3::new(circle.centre, circle.axis, circle.radius)?.nearest(at)
        }
        qymcad_mesh::EdgeShape::Circular(_) | qymcad_mesh::EdgeShape::Other => None,
    }
}

/// THE CORNER OF THE CLICKED FACE NEAREST THE CLICK, within the reach of the pick, or the vertex of a body a click
/// over a plane stands by, as a point of the frame the sketch is seated by: where the sketch's origin goes. The corner
/// is read in the world, and the sketch is seated in the frame of the part worked in, so the corner is taken into that
/// frame first. `None` for a click away from every corner, or on anything but a face or a plane.
fn corner_near(pick: &Pick, read: &ToolRead<'_>) -> Option<Point2> {
    let local = read.worked_world().inverse();
    let frame = seated_frame(pick, read, &local)?;
    let corner = corner_world(pick, read)?;
    Some(frame.project(local.point(corner)))
}

/// The frame a sketch a click seats stands in before its origin is shifted, in the frame of the part worked in, as the
/// rebuild lays it (`sketch_frame`): on a face the foot of the part's origin on the face's plane, the part's axes kept;
/// on a base plane its own frame; on a datum plane the datum's plane turned as the datum is. `None` on anything else,
/// or a face or datum not placed.
fn seated_frame(pick: &Pick, read: &ToolRead<'_>, local: &qymcad_math::Placement) -> Option<qymcad_math::Frame3> {
    use qymcad_math::Frame3;
    match pick.on {
        qymcad_pick::Hit::Face { face, .. } => {
            let place = read.facts.face_place(face.body(), &crate::common::bare(face.name()))?;
            let seat = qymcad_math::Plane {
                origin: local.point(place.origin),
                normal: local.rotation.apply_unit(place.normal),
            };
            Some(Frame3::world_aligned(seat, qymcad_math::Angle::ZERO))
        }
        qymcad_pick::Hit::Plane { plane: PlaneRef::Base(base), .. } => Some(base.frame()),
        qymcad_pick::Hit::Plane { plane: PlaneRef::Datum(plane), .. } => {
            let qymcad_ops::DatumAt::Plane(world) = read.facts.datum_at(AnyId::Plane(plane))? else { return None };
            Some(world.moved(*local).seat_turned())
        }
        qymcad_pick::Hit::Body { .. }
        | qymcad_pick::Hit::Edge { .. }
        | qymcad_pick::Hit::Corner { .. }
        | qymcad_pick::Hit::Axis { .. }
        | qymcad_pick::Hit::DatumPoint { .. }
        | qymcad_pick::Hit::Sketch { .. }
        | qymcad_pick::Hit::Contour { .. }
        | qymcad_pick::Hit::Glyph { .. }
        | qymcad_pick::Hit::Handle { .. }
        | qymcad_pick::Hit::Row { .. }
        | qymcad_pick::Hit::Place { .. } => None,
    }
}

/// The contract: a click on the top face of the block (40 x 30 x 10 from the origin) makes an empty sketch on it,
/// a node standing on the extrusion under it; a click on nothing refused.
pub(super) fn contract() -> Result<ToolContract, PartFault> {
    let empty = SketchOutcome {
        points: 0,
        lines: 0,
        arcs: 0,
        circles: 0,
        ellipses: 0,
        splines: 0,
        notes: 0,
        constraints: None,
        line_length: None,
    };
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool_id(&bench()?, SKETCH)?,
        fixture: fixture("block")?,
        picks: vec![Aim::Face(BLOCK.top())],
        wrong: vec![WrongAim { aim: Aim::Space(NOWHERE), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Sketch(empty),
        node: Some(FeatureCode::Sketch),
        undo: Some(builtin(key!("status-new-sketch"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: qymcad_tool::Budget { apply: std::time::Duration::from_secs(10), ..BUDGET },
        skips: Vec::new(),
    })
}

/// The new-sketch tool and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    Ok(super::Made { tool: std::sync::Arc::new(tool()?), contract: contract()? })
}
