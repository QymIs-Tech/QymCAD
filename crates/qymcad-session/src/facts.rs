//! The facts of the latest derived data, as the checks and the writes of the operations read them
//! ([`DerivedFacts`]): solved placements and readings, the body a part leaves, boxes of components, where a copy
//! stands clear of other bodies, frames of connectors and anchors, places of faces, edges laid into a sketch, where the
//! plane of a sketch stands, what a body, a face or an edge is, where a picked element was seen, the clashes of an
//! assembly, what a drag pulls, where a datum stands, and the table of names. The same facts are what a tool's read
//! view hands its hooks ([`crate::SessionView::facts`]).
//!
//! Everything is read off one [`Derived`] and the revision it is read against. Two questions ask more: the clashes of
//! an assembly are measured by the kernel without waiting and remembered by revision, and a pull is solved over the
//! one thread budget; both only in the facts of the read view, which carry the kernel and the budget, so the check of
//! an operation never waits on either. A fact the rebuild has not worked out yet answers `None`. Where the rebuild owns
//! the rule of a fact - where an anchor stands, what a reference resolves to, how an edge lies in a sketch - the fact
//! is asked of the rebuild's door ([`Derived::anchor_frame`], [`Derived::resolve`], [`Derived::edges_in_sketch`]), so
//! an operation reads what the next rebuild will build.

use qymcad_doc::Nest;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{
    AnyId, BodyRef, ComponentKind, ComponentRec, ConnectorRec, DocState, DocView, Id, ItemRef, JointRec, NameId,
    NameTable, Node, PlaceHint, ProjectionFollow, ProjectionSource, RelationSlot, SideChoice, SketchRec, TopoRef,
    world_by,
};
use qymcad_kernel_port::{BodyKind, Fineness};
use qymcad_math::measure::CurveLength;
use qymcad_math::{Affine3, Angle, AxisLine, Box3, Frame3, Length, Placement, Point2, Point3, Span3, Vec3};
use qymcad_mesh::cylinders::side_of_face;
use qymcad_mesh::{EdgeShape, MeshEdge};
use qymcad_ops::{
    AnchorAsk, BlendChainAsk, BodyFacts, BodyMade, ChainFacts, Clash, ClashFacts, DatumAt, DerivedFacts, DragLead,
    EdgeAt, EdgeFacts, FaceAxis, FaceFacts, FacePlace, Grab, KindFacts, KindsAsk, MeshCounts, MeshPart,
    PlacedComponent, PlaneSide, ProjSource, ProjectedEdge, PullAsk, PullFacts, PullMechanism, RoundFace, RuleState,
    ShownBody, drag_lead,
};
use qymcad_rebuild::{
    BodyDerived, BodyKey, ChainAnswer, ChainAsk, DatumPlace, Derived, FreedomAsk, FreedomMemo, InterferenceAnswer,
    InterferenceAsk, InterferenceMemo, KernelHost, PullOf, PullOn, Sheetness, SlotOf, blend_chain, component_freedom,
    interference, part_body_after, part_body_of, pull_poses, rule_state,
};
use qymcad_threads::ThreadBudget;

use crate::kinds::{CountOf, KindsKey, KindsSeat};
use crate::mesh_copy::{MeshCopied, MeshKept, mesh_file_kept};

/// The share of a component's width along X kept free between it and its copy: a fifth, so the copy is seen and
/// taken apart from the original.
const GAP_SHARE: f64 = 0.2;

/// The least gap between a component and its copy, in mm: a part a few millimetres wide still gets a gap a click can
/// tell from the part.
const GAP_MIN_MM: f64 = 5.0;

/// How many steps along X a copy tries before it stands at the last one anyway: far more than any row of parts beside
/// a component in the assemblies measured.
const BESIDE_TRIES: u32 = 64;

/// How far two boxes may run into each other and still count as apart, in mm: boxes that share a face (a copy
/// standing flush against a neighbour) do not overlap.
const BOX_TOUCH_MM: f64 = 1e-6;

/// The facts of one derived data, read against the revision of the document it is asked about: what the checks of the
/// operations read, and what the program hands the read view of a tool.
#[derive(Clone)]
pub struct Facts {
    derived: Arc<Derived>,
    state: DocState,
    seat: Option<Seat>,
}

/// What the facts ask the kernel and the solver with beyond the derived data: the clashes of an assembly measured by
/// the kernel and remembered by revision, a pull solved over the one thread budget. The read view of the session gives
/// it, so the facts a tool reads measure and solve; the facts a check of an operation reads have none and answer that
/// nothing is derived for such a question.
#[derive(Clone)]
pub(crate) struct Seat {
    /// The document's kernel, asked without waiting.
    pub(crate) kernel: KernelHost,
    /// The clashes measured, by revision.
    pub(crate) clashes: Arc<Mutex<InterferenceMemo>>,
    /// The freedoms of the components counted over the stack of joints, by revision: a panel drawn every frame asks
    /// each once per change.
    pub(crate) freedoms: Arc<Mutex<FreedomMemo>>,
    /// The counts of surfaces of mesh bodies, started by the session's tick and answered when they land.
    pub(crate) kinds: Arc<Mutex<KindsSeat>>,
    /// The drawings of the copies the add-ons keep: the seat the view draws from.
    pub(crate) drawings: Arc<Mutex<crate::drawings::DrawingsSeat>>,
    /// The values the add-ons derive off the window's thread.
    pub(crate) add_on_values: Arc<Mutex<crate::derived::DerivedSeat>>,
    /// The one thread budget.
    pub(crate) threads: ThreadBudget,
    /// The quality the kernel meshes at: what a copy drawn of a body strays from its faces by.
    pub(crate) quality: qymcad_kernel_port::GeomQuality,
}

impl Facts {
    /// The value of `key` let go where its job refused it or ended with nothing
    /// ([`crate::derived::DerivedSeat::forget_failed`]).
    pub fn forget_failed(&self, key: u128) {
        if let Some(seat) = &self.seat {
            seat.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).forget_failed(key);
        }
    }

    /// The drawing of the copy of the bare mesh `body` let go where its job ended with nothing
    /// ([`crate::drawings::DrawingsSeat::forget_unfinished`]).
    pub(crate) fn forget_undrawn(&self, body: BodyRef) {
        let Some(seat) = &self.seat else { return };
        let mesh = self.derived.body(BodyKey::from(body)).filter(|held| held.sheet == Sheetness::Mesh);
        let kept = mesh.map(|held| mesh_file_kept(MeshCopied { body, built: &held.built }, self));
        if let Some(MeshKept::Written(side)) = kept {
            seat.drawings.lock().unwrap_or_else(PoisonError::into_inner).forget_unfinished(&side);
        }
    }

    /// The facts of `derived`, read against `state`.
    pub(crate) fn new(derived: Arc<Derived>, state: DocState) -> Facts {
        Facts { derived, state, seat: None }
    }

    /// The facts of `derived`, read against `state`, asking the kernel and the solver through `seat`.
    pub(crate) fn seated(derived: Arc<Derived>, state: DocState, seat: Seat) -> Facts {
        Facts { derived, state, seat: Some(seat) }
    }

    fn view(&self) -> DocView<'_> {
        self.state.view()
    }

    /// The world placement of the frame a body's geometry is in, as the last solve left it.
    fn world_of_body(&self, body: BodyKey) -> Option<Placement> {
        world_by(&self.view(), ItemRef::Body(BodyRef::from(body)), self.derived.assembly()).ok()
    }

    /// The one name a reference resolves to on a body.
    fn one_name(&self, reference: &TopoRef, key: BodyKey) -> Option<NameId> {
        let found = self.derived.resolve(reference, key).ok()?;
        match found.as_slice() {
            [name] => Some(*name),
            _ => None,
        }
    }

    /// The world box of a derived body.
    fn body_box(&self, key: BodyKey, body: &BodyDerived) -> Option<Box3> {
        let world = self.world_of_body(key)?;
        match body.world_box(world) {
            Box3::Empty => None,
            spanned @ Box3::Spanned(_) => Some(spanned),
        }
    }

    /// The world boxes of every shown body (not consumed by a later node).
    fn shown_boxes(&self) -> Vec<Box3> {
        let mut boxes = Vec::new();
        for (key, body) in self.derived.bodies() {
            if body.consumed_by.is_none()
                && let Some(found) = self.body_box(*key, body)
            {
                boxes.push(found);
            }
        }
        boxes
    }
}

/// The length of an edge's curve laid as points, by the one door of measurement ([`CurveLength::along`]); a closed
/// edge (its two ends in one place) closes its last piece back to the first point. A round edge is measured along its
/// circle: its radius times the turn its points sweep about the centre, so a whole circle of radius 16 mm is
/// 100.531 mm, as the released card said, where its points laid with a sag of 0.05 mm add up to 100.244 mm. `None` for
/// a curve of no length.
fn curve_length(points: &[Point3], edge: &MeshEdge<NameId>) -> Option<Length> {
    let closed = edge.start.distance(edge.end) <= qymcad_math::tol::SAME_POINT.mm;
    let mut laid = points.to_vec();
    if closed && let Some(first) = points.first() {
        laid.push(*first);
    }
    if let EdgeShape::Circular(circle) = edge.shape {
        let turn: f64 = laid
            .windows(2)
            .map(|pair| {
                let (from, to) = (pair[0] - circle.centre, pair[1] - circle.centre);
                from.turn_about(to, circle.axis).to_radians()
            })
            .sum();
        return CurveLength::new(Length::mm(circle.radius.mm * turn.abs())).map(CurveLength::length);
    }
    CurveLength::along(&laid).map(CurveLength::length)
}

impl Facts {
    /// A component nothing holds carried by the pointer's move as it is, at its new place in its parent.
    fn carried(&self, component: Id<ComponentRec>, ask: PullAsk) -> Option<PlacedComponent> {
        let world = qymcad_doc::component_world(&self.view(), component, self.derived.assembly()).ok()?;
        let moved = world.then(Placement::shift(ask.to - ask.grip));
        let parent = self.view().component(component)?.parent;
        let frame = match parent {
            Some(parent) => qymcad_doc::component_world(&self.view(), parent, self.derived.assembly()).ok()?,
            None => Placement::IDENTITY,
        };
        Some(PlacedComponent { component, placement: moved.then(frame.inverse()) })
    }
}

/// The world points of the triangles of a named face of a body.
fn face_points(derived: &BodyDerived, name: NameId, world: Placement) -> Vec<Point3> {
    derived.built.face_corners(&name).map(|p| world.point(p)).collect()
}

/// Whether `moved` shares more than a face with any of `others`.
fn meets_any(moved: Box3, others: &[Box3]) -> bool {
    others.iter().any(|other| overlap(moved, other))
}

/// Whether two boxes share more than a face.
fn overlap(a: Box3, b: &Box3) -> bool {
    let (Box3::Spanned(a), Box3::Spanned(b)) = (a, *b) else { return false };
    let apart = |a: &Span3, b: &Span3| {
        a.max.x <= b.min.x + BOX_TOUCH_MM || a.max.y <= b.min.y + BOX_TOUCH_MM || a.max.z <= b.min.z + BOX_TOUCH_MM
    };
    !apart(&a, &b) && !apart(&b, &a)
}

/// A box moved along world X.
fn shifted(b: Box3, by: f64) -> Box3 {
    match b {
        Box3::Empty => Box3::Empty,
        Box3::Spanned(s) => Box3::Spanned(s.shifted(Vec3 { x: by, y: 0.0, z: 0.0 })),
    }
}

impl DerivedFacts for Facts {
    fn revision(&self) -> Option<&DocState> {
        Some(&self.state)
    }

    fn threads(&self) -> Option<&ThreadBudget> {
        self.seat.as_ref().map(|seat| &seat.threads)
    }

    fn solved_placement(&self, component: Id<ComponentRec>) -> Option<Placement> {
        self.derived.assembly().poses.get(&component).copied()
    }

    fn solved_world(&self, view: &DocView<'_>, component: Id<ComponentRec>) -> Option<Placement> {
        qymcad_doc::Placements::world_of(self.derived.assembly(), view, component)
    }

    fn slot_reading(&self, slot: RelationSlot) -> Option<f64> {
        self.derived.assembly().readings.get(&SlotOf { joint: slot.joint, slot: slot.slot }).copied()
    }

    /// The body the last rebuild built for the part, else the one the document's chain names, so a pick on the part's
    /// body comes back with nothing built.
    fn part_body(&self, part: Id<ComponentRec>) -> Option<BodyRef> {
        self.derived.part_body(part).or_else(|| part_body_of(self.view(), part)).map(BodyRef::from)
    }

    /// The body the document's chain names after `node`: what a node put in after it works on, built or not.
    fn part_body_after(&self, part: Id<ComponentRec>, node: Id<Node>) -> Option<BodyRef> {
        part_body_after(self.view(), part, node).map(BodyRef::from)
    }

    fn body_recipe(&self, body: BodyRef) -> Option<qymcad_math::Bits128> {
        self.derived.body(BodyKey::from(body))?;
        self.derived.node(body.node).map(|derived| qymcad_math::Bits128::of(derived.recipe.bits()))
    }

    fn passed_on(&self, view: DocView<'_>, node: Id<Node>) -> Option<BodyRef> {
        qymcad_rebuild::passed_on(view, node).map(BodyRef::from)
    }

    fn stands_in(&self, node: Id<Node>, asked: BodyRef) -> BodyRef {
        self.derived.node(node).map_or(asked, |derived| BodyRef::from(derived.stands_in(BodyKey::from(asked))))
    }

    fn shown_bodies(&self) -> Vec<ShownBody> {
        let standing = self.derived.bodies().iter().filter(|(_, body)| body.consumed_by.is_none());
        standing.map(|(key, body)| ShownBody { body: BodyRef::from(*key), part: body.owner }).collect()
    }

    fn standing_body(&self, body: BodyRef) -> Option<BodyRef> {
        let mut at = body;
        let mut passed = std::collections::BTreeSet::new();
        while let Some(by) = self.derived.body(BodyKey::from(at))?.consumed_by {
            if !passed.insert(by) {
                return None;
            }
            at = BodyRef { node: by, slot: qymcad_doc::BodySlot::OWN };
        }
        Some(at)
    }

    fn part_box(&self, component: Id<ComponentRec>) -> Option<Box3> {
        let kind = self.view().component(component)?.kind;
        let mut found = Box3::Empty;
        for (key, body) in self.derived.bodies() {
            let ours = match kind {
                ComponentKind::Part => body.owner == component,
                ComponentKind::Assembly => {
                    self.view().components().within(Nest { inner: body.owner, outer: component })
                }
            };
            if ours
                && body.consumed_by.is_none()
                && let Some(b) = self.body_box(*key, body)
            {
                found = found.union(b);
            }
        }
        match found {
            Box3::Empty => None,
            spanned @ Box3::Spanned(_) => Some(spanned),
        }
    }

    /// Reported behaviour: a copy stood exactly where its original stood, and a click on it took the original.
    fn free_place_beside(&self, component: Id<ComponentRec>, clear_of: &[Box3]) -> Placement {
        let Some(own) = self.part_box(component) else { return Placement::IDENTITY };
        let mut others = self.shown_boxes();
        others.extend_from_slice(clear_of);
        let width = own.size().x;
        let step = width + (width * GAP_SHARE).max(GAP_MIN_MM);
        let along = |by: f64| Placement::shift(Vec3 { x: by, y: 0.0, z: 0.0 });
        for k in 1..=BESIDE_TRIES {
            let by = f64::from(k) * step;
            let moved = shifted(own, by);
            if !meets_any(moved, &others) {
                return along(by);
            }
        }
        along(f64::from(BESIDE_TRIES) * step)
    }

    fn connector_frame(&self, connector: Id<ConnectorRec>) -> Option<Frame3> {
        let owner = self.view().connector(connector)?.owner;
        let local = self.derived.assembly().anchors.get(&connector).copied()?;
        let world = qymcad_doc::component_world(&self.view(), owner, self.derived.assembly()).ok()?;
        Some(Frame3::WORLD.moved(local.then(world)))
    }

    fn anchor_frame(&self, ask: AnchorAsk<'_>) -> Option<Frame3> {
        self.derived.anchor_frame(&self.state, ask)
    }

    /// The rebuild's one point of an edge at a share of it ([`BodyDerived::edge_at`]), carried into the world with its
    /// body.
    fn edge_at(&self, body: BodyRef, edge: &TopoRef, share: qymcad_math::Relative) -> Option<EdgeAt> {
        let key = BodyKey::from(body);
        let name = self.one_name(edge, key)?;
        let local = self.derived.body(key)?.edge_at(name, share)?;
        let world = self.world_of_body(key)?;
        Some(EdgeAt { at: world.point(local.at), along: world.rotation.apply_unit(local.along), length: local.length })
    }

    /// The vertices at the ends of an edge ([`BodyDerived::edge_vertices`]), as its body walks it.
    fn edge_vertices(&self, body: BodyRef, edge: &TopoRef) -> Option<qymcad_ops::EdgeVertices> {
        let key = BodyKey::from(body);
        let name = self.one_name(edge, key)?;
        self.derived.body(key)?.edge_vertices(name)
    }

    /// The way out of the corner of an edge ([`BodyDerived::edge_out`]) at the rebuild's point of it, between the two
    /// faces its name runs between, turned into the world with its body.
    fn edge_out(&self, body: BodyRef, edge: &TopoRef, share: qymcad_math::Relative) -> Option<qymcad_math::Unit3> {
        let key = BodyKey::from(body);
        let name = self.one_name(edge, key)?;
        let faces = self.names().edge_name(name)?.faces;
        let derived = self.derived.body(key)?;
        let local = derived.edge_out(faces, derived.edge_at(name, share)?.at)?;
        Some(self.world_of_body(key)?.rotation.apply_unit(local))
    }

    /// The rebuild's one place of a flat face ([`BodyDerived::face_plane`]), its frame laid in the frame of the body
    /// and carried into the world with it, as the rebuild lays a hole's site and a sketch's seat.
    fn face_place(&self, body: BodyRef, face: &TopoRef) -> Option<FacePlace> {
        let key = BodyKey::from(body);
        let derived = self.derived.body(key)?;
        let name = self.one_name(face, key)?;
        if derived.kinds.surface(name) != Some(qymcad_kernel_port::SurfaceKind::Plane) {
            return None;
        }
        let local = derived.face_plane(name)?;
        let world = self.world_of_body(key)?;
        let frame = Frame3::from_normal(local, Angle::ZERO).moved(world);
        Some(FacePlace { origin: frame.origin, normal: frame.normal(), frame, body_normal: local.normal })
    }

    /// Each picked edge, or the outline of the picked face, laid by the rebuild's own rule: a tilted circle and a
    /// spline lie as the curve through the points the kernel laid the edge as. A projection missing an edge is not
    /// what was asked, so one source that does not lay makes the whole answer `None`.
    fn edges_in_sketch(&self, sketch: Id<SketchRec>, source: &ProjSource) -> Option<Vec<ProjectedEdge>> {
        let mut laid = Vec::new();
        for one in &projection_sources(source) {
            let edges = self.derived.edges_in_sketch(&self.state, sketch, one)?;
            if edges.is_empty() {
                return None;
            }
            laid.extend(edges);
        }
        Some(laid)
    }

    /// The first reason a source of the projection gives that its edges cannot be laid.
    fn projection_refusal(&self, sketch: Id<SketchRec>, source: &ProjSource) -> Option<qymcad_doc::Refusal> {
        projection_sources(source).iter().find_map(|one| self.derived.projection_refusal(&self.state, sketch, one))
    }

    /// Every driven curve of a projection that follows its body, as the rebuild laid it again, with the edge it names.
    fn projected_curves(&self, sketch: Id<SketchRec>) -> Option<Vec<ProjectedEdge>> {
        let laid = &self.derived.sketch(sketch)?.projected;
        let record = self.view().sketch(sketch)?;
        let edges = record
            .projections
            .iter()
            .filter(|p| p.follow == ProjectionFollow::Associative)
            .flat_map(|p| p.curves.iter())
            .filter_map(|c| laid.get(&c.entity).map(|curve| ProjectedEdge { name: c.edge, curve: curve.clone() }))
            .collect();
        Some(edges)
    }

    /// The plane the rebuild seated the sketch on, in the frame of its part, placed in the world as the last solve
    /// placed the part.
    fn sketch_plane(&self, sketch: Id<SketchRec>) -> Option<Frame3> {
        let frame = self.derived.sketch(sketch)?.frame;
        let world = world_by(&self.view(), ItemRef::Record(AnyId::Sketch(sketch)), self.derived.assembly()).ok()?;
        Some(frame.moved(world))
    }

    fn body_facts(&self, body: BodyRef) -> Option<BodyFacts> {
        let derived = self.derived.body(BodyKey::from(body))?;
        let made = match derived.sheet {
            Sheetness::Solid => BodyMade::Exact(BodyKind::Solid),
            Sheetness::Sheet => BodyMade::Exact(BodyKind::Sheet),
            Sheetness::Mesh => BodyMade::Mesh,
        };
        let mesh = derived.built.mesh();
        Some(BodyFacts {
            made,
            mesh: MeshCounts {
                triangles: qymcad_value::count32(mesh.triangles().len()),
                vertices: qymcad_value::count32(mesh.vertices().len()),
            },
            faces: qymcad_value::count32(derived.built.faces().len()),
            edges: qymcad_value::count32(derived.built.edges().len()),
            bounds: self.body_box(BodyKey::from(body), derived).unwrap_or(Box3::Empty),
        })
    }

    fn body_outline(&self, body: BodyRef, plane: Frame3) -> Vec<Point2> {
        let key = BodyKey::from(body);
        let (Some(derived), Some(world)) = (self.derived.body(key), self.world_of_body(key)) else { return Vec::new() };
        let seen = |p: &Point3| plane.project(world.point(*p));
        qymcad_math::hull(derived.built.mesh().vertices().iter().map(seen))
    }

    /// The span and the radius are read off the face's mesh against the axis the kernel read off the exact surface
    /// when the body landed ([`BodyDerived::axes`]): the stretch of the axis the points of the face fall on, and their
    /// mean distance from it.
    fn face_facts(&self, body: BodyRef, face: &TopoRef) -> Option<FaceFacts> {
        let key = BodyKey::from(body);
        let derived = self.derived.body(key)?;
        let name = self.one_name(face, key)?;
        let surface = derived.kinds.surface(name)?;
        let world = self.world_of_body(key)?;
        let points = face_points(derived, name, world);
        let area = derived.built.faces().iter().filter(|f| f.name == name).map(|f| f.face.area()).sum();
        let axis = match derived.kinds.axis(name) {
            Some(local) => round_face(local.moved(world), &points).map_or(FaceAxis::NoAxis, |round| {
                FaceAxis::Round(RoundFace { side: side_of_face(&derived.built, &name, local), ..round })
            }),
            None => FaceAxis::NoAxis,
        };
        let normal = derived.normals.get(&name).map(|n| world.rotation.apply_unit(*n));
        Some(FaceFacts { surface, area, axis, normal })
    }

    /// The length is the edge's curve as the kernel laid it ([`BodyDerived::lines`]), its pieces added up; a closed
    /// edge (a whole circle) closes its last piece. An edge with no line laid is measured end to end.
    fn edge_facts(&self, body: BodyRef, edge: &TopoRef) -> Option<EdgeFacts> {
        let key = BodyKey::from(body);
        let derived = self.derived.body(key)?;
        let name = self.one_name(edge, key)?;
        let found = derived.built.edge_named(&name)?;
        let world = self.world_of_body(key)?;
        let length = derived
            .lines
            .iter()
            .find(|line| line.name == name)
            .and_then(|line| curve_length(&line.points, found))
            .unwrap_or_else(|| Length::mm(found.start.distance(found.end)));
        Some(EdgeFacts { edge: found.transformed(Affine3::from(world)).ok()?, length })
    }

    fn edges_on_face(&self, body: BodyRef, face: NameId) -> Vec<NameId> {
        self.derived.body(BodyKey::from(body)).map(|derived| derived.edges_on(face).collect()).unwrap_or_default()
    }

    fn vertex_at(&self, body: BodyRef, vertex: &TopoRef) -> Option<Point3> {
        let key = BodyKey::from(body);
        let name = self.one_name(vertex, key)?;
        // a name of a face or an edge is no vertex, though its place is known
        self.derived.names().vertex_name(name)?;
        let at = self.derived.seen_place(key, name)?.at;
        Some(self.world_of_body(key)?.point(at))
    }

    fn seen_place(&self, body: BodyRef, name: NameId) -> Option<PlaceHint> {
        self.derived.seen_place(BodyKey::from(body), name)
    }

    fn names_now(&self, body: BodyRef, reference: &TopoRef) -> Option<Vec<NameId>> {
        self.derived.resolve(reference, BodyKey::from(body)).ok().filter(|names| !names.is_empty())
    }

    fn blend_chain(&self, ask: BlendChainAsk<'_>) -> ChainFacts {
        let Some(seat) = &self.seat else { return ChainFacts::NotDerived };
        let asked = ChainAsk { body: BodyKey::from(ask.body), edges: ask.edges, reach: ask.reach };
        match blend_chain(&seat.kernel, &self.derived, &asked) {
            ChainAnswer::Takes(edges) => ChainFacts::Takes(edges),
            ChainAnswer::Busy => ChainFacts::Asking,
            ChainAnswer::Nothing => ChainFacts::NotDerived,
        }
    }

    fn clashes(&self, assembly: Id<ComponentRec>) -> ClashFacts {
        let Some(seat) = &self.seat else { return ClashFacts::NotDerived };
        let mut memo = seat.clashes.lock().unwrap_or_else(PoisonError::into_inner);
        let ask = InterferenceAsk { state: &self.state, derived: &self.derived, kernel: &seat.kernel, assembly };
        match interference(&ask, &mut memo) {
            InterferenceAnswer::Found(found) => ClashFacts::Measured(
                found
                    .pairs
                    .iter()
                    .map(|pair| Clash {
                        first: BodyRef::from(pair.first),
                        second: BodyRef::from(pair.second),
                        overlap: pair.overlap,
                    })
                    .collect(),
            ),
            InterferenceAnswer::Busy | InterferenceAnswer::NotReady { .. } => ClashFacts::Measuring,
            InterferenceAnswer::Refused(refusal) => ClashFacts::Refused(refusal),
        }
    }

    /// The lead of the drag by the one rule of the operations ([`drag_lead`]); a mechanism pulled by the rebuild's pull
    /// ([`pull_poses`]); a component nothing holds carried by the pointer's move as it is.
    fn pull(&self, ask: PullAsk) -> PullFacts {
        let view = self.view();
        match drag_lead(view, Grab { owner: ask.owner, at: ask.at }) {
            DragLead::Joint { joint } => PullFacts::Drives(joint),
            DragLead::Nothing => PullFacts::Nothing,
            DragLead::Pull { component } => {
                let Some(seat) = &self.seat else { return PullFacts::NotDerived };
                let on =
                    PullOn { view, evaluation: &self.state.evaluation, derived: &self.derived, threads: &seat.threads };
                match pull_poses(on, PullOf { component, grip: ask.grip, to: ask.to }) {
                    Some(poses) => PullFacts::Moves(PullMechanism { poses }),
                    None => PullFacts::NotDerived,
                }
            }
            DragLead::Free { component } => match self.carried(component, ask) {
                Some(placed) => PullFacts::Moves(PullMechanism { poses: vec![placed] }),
                None => PullFacts::NotDerived,
            },
        }
    }

    /// The count of the session's seat of counts: what landed for the body, its derived revision and the settings, or
    /// the count noted for the next tick to start. The facts of a check, with no seat, start no count.
    fn surface_kinds(&self, ask: KindsAsk) -> KindFacts {
        let Some(seat) = &self.seat else { return KindFacts::NotDerived };
        let body = BodyKey::from(ask.body);
        if self.derived.body(body).is_none() {
            return KindFacts::NotDerived;
        }
        let part = match ask.of {
            MeshPart::Whole => MeshPart::Whole,
            MeshPart::Side(side) => {
                let Some(world) = self.world_of_body(body) else { return KindFacts::NotDerived };
                MeshPart::Side(PlaneSide { plane: side.plane.moved(world.inverse()), ..side })
            }
        };
        let of = CountOf { settings: ask.settings, part };
        let key = KindsKey::of(body, &self.derived, of);
        let mut kinds = seat.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        kinds.answer(key, &self.derived, of)
    }

    fn derived(&self, ask: &qymcad_ops::DeriveAsk<'_>) -> qymcad_ops::DerivedAnswer {
        let Some(seat) = &self.seat else { return qymcad_ops::DerivedAnswer::Unfinished };
        seat.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).answer(ask)
    }

    fn derived_known(&self, key: u128, keeps: qymcad_ops::Keeps) -> Option<qymcad_ops::DerivedAnswer> {
        let seat = self.seat.as_ref()?;
        seat.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).known(key, keeps)
    }

    fn drawn_shape(&self, side: &qymcad_doc::SideFile, fineness: Fineness) -> qymcad_ops::ShapeDrawn {
        let Some(seat) = &self.seat else { return qymcad_ops::ShapeDrawn::Unfinished };
        seat.drawings.lock().unwrap_or_else(PoisonError::into_inner).answer(side, fineness)
    }

    fn body_drawn(&self, body: BodyRef) -> qymcad_ops::ShapeDrawn {
        let Some(seat) = &self.seat else { return qymcad_ops::ShapeDrawn::Unfinished };
        let Some(derived) = self.derived.body(BodyKey::from(body)) else { return qymcad_ops::ShapeDrawn::Unfinished };
        if derived.sheet == Sheetness::Mesh {
            // a mesh is drawn from its copy, with the surfaces found in it, not with the faces of its body
            return match mesh_file_kept(MeshCopied { body, built: &derived.built }, self) {
                MeshKept::Written(side) => self.drawn_shape(&side, Fineness::View),
                MeshKept::Waiting => qymcad_ops::ShapeDrawn::Waiting,
                MeshKept::NoFile | MeshKept::Lost => qymcad_ops::ShapeDrawn::Unfinished,
            };
        }
        // the triangles of a flat face lie on it, those of a bare mesh are the body; a curved one strays by the
        // deflection of the step the kernel meshes a body of this size at - the rule a copy drawn by the kernel is
        // given by, read here off the box of its mesh, which lies within the loose box the kernel measures, so the step
        // is at most as coarse
        let flat = derived.kinds.surfaces().values().all(|kind| *kind == qymcad_kernel_port::SurfaceKind::Plane);
        let diagonal = Length::mm(derived.built.mesh().bounds().diagonal());
        let strays = if flat { Length::mm(0.0) } else { seat.quality.step(diagonal).deflection };
        qymcad_ops::ShapeDrawn::Drawn(Arc::new(qymcad_kernel_port::Drawn {
            built: Arc::clone(&derived.built),
            lines: Arc::from(derived.lines.as_slice()),
            vertices: Arc::from(derived.vertices.as_slice()),
            faces: derived.kinds.clone(),
            strays,
            rounded: Length::mm(0.0),
        }))
    }

    /// The rebuild's count over the stack ([`component_freedom`]), remembered per revision in the seat; the facts of a
    /// check, with no seat, count it afresh.
    fn freedom(&self, component: Id<ComponentRec>) -> Option<u32> {
        let ask = FreedomAsk { state: &self.state, derived: &self.derived };
        match &self.seat {
            Some(seat) => {
                let mut memo = seat.freedoms.lock().unwrap_or_else(PoisonError::into_inner);
                component_freedom(ask, component, &mut memo)
            }
            None => component_freedom(ask, component, &mut FreedomMemo::new()),
        }
    }

    fn rule_state(&self, rule: AnyId) -> RuleState {
        rule_state(&self.state, &self.derived, rule)
    }

    fn datum_at(&self, datum: AnyId) -> Option<DatumAt> {
        let place = self.derived.datums().get(&datum).copied()?;
        let world = world_by(&self.view(), ItemRef::Record(datum), self.derived.assembly()).ok()?;
        Some(match place {
            DatumPlace::Plane(stands) => DatumAt::Plane(stands.moved(world)),
            DatumPlace::Axis(line) => DatumAt::Axis(line.moved(world)),
            DatumPlace::Point(point) => DatumAt::Point(world.point(point)),
        })
    }

    fn names(&self) -> &NameTable {
        self.derived.names()
    }

    fn joint_side(&self, joint: Id<JointRec>) -> Option<SideChoice> {
        self.derived.assembly().sides.get(&joint).copied()
    }
}

/// A round face along its axis: the stretch of the axis its points fall on, and their mean distance from it. `None`
/// for a face with no points.
fn round_face(axis: AxisLine, points: &[Point3]) -> Option<RoundFace> {
    let span = axis.span_of(points.iter().copied())?;
    let count = qymcad_value::real(points.len());
    let radius = points.iter().map(|p| axis.distance(*p)).sum::<f64>() / count;
    Some(RoundFace { axis, span, radius: Length::mm(radius), side: None })
}

/// The sources of the projections a request makes: one per body of the edges picked, or the face outlined.
fn projection_sources(source: &ProjSource) -> Vec<ProjectionSource> {
    match source {
        ProjSource::Edges(refs) => {
            refs.iter().map(|edges| ProjectionSource::Edge { body: edges.body, edge: edges.edges.clone() }).collect()
        }
        ProjSource::FaceOutline(face) => vec![ProjectionSource::Face { body: face.body, face: face.face.clone() }],
    }
}
