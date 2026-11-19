//! The mirror of a component: the check, the image of a part or of a sub-assembly laid across a plane, and the joints,
//! mates, patterns and connectors the image carries, reflected.

use super::{
    AnchorAsk, Angle, AnyId, Applied, ApplyCtx, AxisOnBody, BTreeMap, BTreeSet, BodyRef, BodySlot, CompPatternAxis,
    CompPatternLayout, CompPatternRec, CompPatternSpec, CompRow, CompRows, ComponentKind, ComponentRec,
    ConnectorAnchor, ConnectorFacing, ConnectorRec, DerivedFacts, DocView, Edit, FeatureKind, Frame3, Grounding, Id,
    JointRec, MateKind, MateRec, MirrorPartFeature, MirrorPartSpec, NameKind, Nest, Node, NodePlace, NodeState, Phrase,
    Placement, Plane, Point3, Refusal, SecondaryAxis, TangentMate, TangentSurface, Unit3, Value, ValueInput, Vec3,
    Visibility, WidthMate, XyzValues, assembly, at_record, auto_name, key, movable, next_order, seen_world, tol, whole,
};

/// Why a part or a sub-assembly may not be mirrored: the source is gone or the root, a sub-assembly holds no part with
/// a body, or the target is gone or a part.
pub(in crate::assembly) fn check_mirror(view: DocView<'_>, mirror: MirrorPartSpec) -> Result<(), Refusal> {
    let source = movable(view, mirror.source)?;
    if source.kind != ComponentKind::Part && parts_with_body(view, mirror.source).is_empty() {
        return Err(at_record(Phrase::new(key!("mirror-source-no-body")), AnyId::Component(mirror.source)));
    }
    if !mirror.plane.origin.is_finite() {
        return Err(whole(Phrase::new(key!("mirror-plane-not-finite"))));
    }
    assembly(view, mirror.into).map(drop)
}

/// Where a part mirrored through a plane stands and how its shape is reflected: THE rule of a mirrored part, read by
/// the operation that makes one and by the tool that changes the node of one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorImage {
    /// Its world placement: the source's orientation, its origin at the reflection of the source's origin through
    /// the plane.
    pub world: Placement,
    /// The normal of the plane in the source's own frame: the shape is reflected through the plane with this normal
    /// through the source's origin.
    pub normal: Unit3,
}

/// A part mirrored through `plane` from a source seen at `source`. The shape is split from the position: reflected in
/// the source's frame through a plane through its own origin (a turned normal, no shift), while the copy's origin is
/// the source's reflected through the world plane, its axes the source's. A rigid placement carries a reflection
/// through a plane to the reflection through the plane's image (`T Refl_A(x) = Refl_T(A)(T x)`), so the image stands
/// where a reflection of the whole source through the world plane would, and its handle travels with it rather than
/// staying at the source.
#[must_use]
pub fn mirror_image(source: Placement, plane: Plane) -> MirrorImage {
    let origin = source.point(Point3::ORIGIN);
    let image = origin - plane.normal.get() * (2.0 * plane.depth(origin));
    MirrorImage {
        world: Placement { rotation: source.rotation, shift: image - Point3::ORIGIN },
        normal: source.rotation.inverse().apply_unit(plane.normal),
    }
}

/// THE PARTS WITH A BODY A SUB-ASSEMBLY HOLDS: every part inside it, at any depth, that has a node making a body -
/// what a mirror or a pattern of the sub-assembly repeats.
pub(in crate::assembly) fn parts_with_body(view: DocView<'_>, assembly: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
    let components = view.components();
    components
        .store()
        .iter()
        .filter(|c| c.kind == ComponentKind::Part && components.within(Nest { inner: c.id, outer: assembly }))
        .filter(|c| view.timeline().builds_body(c.id))
        .map(|c| c.id)
        .collect()
}

/// MIRRORS A PART OR A SUB-ASSEMBLY through the plane into `into`. A part becomes a new part whose body is the source's
/// reflected ([`FeatureKind::MirrorPart`]), standing where the plane puts the image ([`mirror_image`]); its placement
/// is free to move after. A sub-assembly becomes a new sub-assembly standing at the image of its frame, holding a
/// mirrored part for every part with a body inside the source, each at the image of where it stands - as the released
/// mirror of a sub-assembly did.
pub(in crate::assembly) fn mirror(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    mirror: MirrorPartSpec,
) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let kind = view.component(mirror.source).map(|c| c.kind);
    if kind != Some(ComponentKind::Assembly) {
        let alone = MirroredPart { source: mirror.source, into: mirror.into, plane: mirror.plane, of: None };
        return mirror_part(edit, ctx, alone);
    }
    // a pattern of components inside the sub-assembly is mirrored as a pattern over the image of its source, its copies
    // laid by it, not as parts of their own
    let patterns: Vec<CompPatternRec> = view
        .comp_patterns()
        .iter()
        .filter(|p| view.components().within(Nest { inner: p.parent, outer: mirror.source }))
        .cloned()
        .collect();
    let copies: BTreeSet<Id<ComponentRec>> = patterns.iter().flat_map(|p| p.copies.iter().copied()).collect();
    let parts: Vec<Id<ComponentRec>> =
        parts_with_body(view, mirror.source).into_iter().filter(|part| !copies.contains(part)).collect();
    let source = seen_world(view, ctx.facts, AnyId::Component(mirror.source))?;
    let frame = seen_world(view, ctx.facts, AnyId::Component(mirror.into))?;
    let image = mirror_image(source, mirror.plane);
    let name = auto_name(view, NameKind::Assembly);
    let order = next_order(view, mirror.into);
    let assembly = ComponentRec {
        id: edit.new_id(),
        name,
        kind: ComponentKind::Assembly,
        parent: Some(mirror.into),
        order,
        placement: image.world.then(frame.inverse()),
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
    };
    let assembly = edit.components().insert(assembly)?;
    let mut applied = Applied { made: vec![AnyId::Component(assembly)], removed: Vec::new() };
    let mut images = Vec::new();
    for part in parts {
        let of = Some(mirror.source);
        let one = mirror_part(edit, ctx, MirroredPart { source: part, into: assembly, plane: mirror.plane, of })?;
        if let [AnyId::Component(image), AnyId::Node(node)] = one.made[..] {
            images.push(Image { source: part, part: image, node });
        }
        applied.made.extend(one.made);
    }
    applied.made.extend(carry_joints(edit, ctx.facts, &images)?);
    for pattern in patterns {
        let Some(image_of) = images.iter().find(|i| i.source == pattern.source) else { continue };
        let mirrored = Mirrored { normal: image.normal, images: &images };
        let Some(layout) = reflected_layout(edit.view().as_view(), &pattern.layout, mirrored) else { continue };
        let spec = CompPatternSpec { pattern: None, source: image_of.part, layout, made: pattern.made };
        applied.made.extend(super::super::patterns::apply(edit, &spec)?.made);
    }
    Ok(applied)
}

/// The mirror of a sub-assembly as its patterns are reflected by: the mirror's normal in the frame of the image, and
/// the image of every part mirrored.
#[derive(Clone, Copy)]
struct Mirrored<'i> {
    normal: Unit3,
    images: &'i [Image],
}

/// `v` reflected through the plane of `normal` through the origin: THE reflection the mirror of a sub-assembly lays its
/// patterns and its connectors by, in the frame of the image.
fn reflect(v: Vec3, normal: Unit3) -> Vec3 {
    v - normal.get() * (2.0 * v.dot(normal.get()))
}

impl Mirrored<'_> {
    /// `direction` reflected through the plane of the mirror's normal through the origin ([`reflect`]).
    fn reflected(self, direction: Unit3) -> Unit3 {
        reflect(direction.get(), self.normal).unit().unwrap_or(direction)
    }
}

/// THE LAYOUT OF A PATTERN OF COMPONENTS IN THE IMAGE OF ITS SUB-ASSEMBLY: the image stands with the source's axes at
/// the reflection of its origin ([`mirror_image`]), so in the image's frame the layout is the source's reflected
/// through the plane of `normal` (the mirror's normal in that frame) through the origin. A row's direction is
/// reflected; an axis's point is reflected and its direction reflected and turned round, so the copies turn the mirror
/// way; an axis on a body of a part mirrored is read on the image's body by the name it kept. `None` for an axis on a
/// datum, or on a body not mirrored: it stands outside the image.
fn reflected_layout(
    view: DocView<'_>,
    layout: &CompPatternLayout,
    mirrored: Mirrored<'_>,
) -> Option<CompPatternLayout> {
    let Mirrored { normal, images } = mirrored;
    match layout {
        CompPatternLayout::Linear(rows) => {
            let row = |row: &CompRow| CompRow { direction: mirrored.reflected(row.direction), ..row.clone() };
            Some(CompPatternLayout::Linear(Box::new(CompRows {
                first: row(&rows.first),
                second: row(&rows.second),
                third: row(&rows.third),
            })))
        }
        CompPatternLayout::Circular { axis, angle, count } => {
            let axis = match axis {
                CompPatternAxis::Fixed { origin, direction } => {
                    let point = Point3::ORIGIN + reflect(origin.to_vec(), normal);
                    let turned = mirrored.reflected(*direction).get() * -1.0;
                    CompPatternAxis::Fixed { origin: point, direction: turned.unit()? }
                }
                CompPatternAxis::Datum(_) => return None,
                CompPatternAxis::Body(on) => {
                    let part = qymcad_doc::part_of_body(view, on.body)?;
                    let image = images.iter().find(|i| i.source == part)?;
                    let body = BodyRef { node: image.node, slot: BodySlot::OWN };
                    CompPatternAxis::Body(Box::new(AxisOnBody { body, axis: on.axis.clone() }))
                }
            };
            Some(CompPatternLayout::Circular { axis, angle: angle.clone(), count: count.clone() })
        }
    }
}

/// A part of a sub-assembly mirrored: the part it reflects, the image part and the node making its body.
#[derive(Clone, Copy)]
struct Image {
    source: Id<ComponentRec>,
    part: Id<ComponentRec>,
    node: Id<Node>,
}

/// The connectors of a sub-assembly copied onto the images of their parts, each once by its id, however many joints and
/// mates stand on it.
struct ConnectorCopies<'i> {
    images: &'i [Image],
    facts: &'i dyn DerivedFacts,
    copied: BTreeMap<Id<ConnectorRec>, Id<ConnectorRec>>,
    made: Vec<AnyId>,
}

impl ConnectorCopies<'_> {
    /// The image of the part `part`, `None` for a part not mirrored.
    fn image_of(&self, part: Id<ComponentRec>) -> Option<Image> {
        self.images.iter().find(|image| image.source == part).copied()
    }

    /// The copy of the connector `source` on the image of its part, made the first time it is asked: the face or the
    /// edge it stood on found on the image by the name it kept. `None` for a connector gone or on a part not mirrored.
    fn copy(&mut self, edit: &mut Edit<'_>, source: Id<ConnectorRec>) -> Result<Option<Id<ConnectorRec>>, Refusal> {
        if let Some(copied) = self.copied.get(&source) {
            return Ok(Some(*copied));
        }
        let Some(record) = edit.view().as_view().connector(source).cloned() else { return Ok(None) };
        let Some(image) = self.image_of(record.owner) else { return Ok(None) };
        let placed = reflected_place(edit.view().as_view(), self.facts, &record, image)
            .unwrap_or_else(|| ReflectedPlace { offset: record.offset.clone(), turn: record.turn.clone() });
        let copy = ConnectorRec {
            id: edit.new_id(),
            owner: image.part,
            anchor: on_image(&record.anchor, image.node),
            secondary: match &record.secondary {
                SecondaryAxis::Derived => SecondaryAxis::Derived,
                SecondaryAxis::Along(anchor) => SecondaryAxis::Along(on_image(anchor, image.node)),
            },
            offset: placed.offset,
            turn: placed.turn,
            ..record
        };
        let copy = edit.connectors().insert(copy)?;
        self.made.push(AnyId::Connector(copy));
        self.copied.insert(source, copy);
        Ok(Some(copy))
    }
}

/// THE JOINTS, MATES AND CONNECTORS OF A SUB-ASSEMBLY MIRRORED: every joint between two parts of the source that were
/// mirrored is laid again between their images, every mate all of whose parts were mirrored is laid again over the
/// images, and every other connector of a part mirrored stands on its image -
/// each connector, and each surface of a tangency, on the image of its part and on its body, the face or the edge found
/// there by the name it kept ([`FeatureKind::MirrorPart`] names its faces after the source's) - so the image moves as
/// the source does, as the mirrored sub-assembly of a pro-CAD program keeps its mates.
fn carry_joints(edit: &mut Edit<'_>, facts: &dyn DerivedFacts, images: &[Image]) -> Result<Vec<AnyId>, Refusal> {
    let view = edit.view().as_view();
    let mut copies = ConnectorCopies { images, facts, copied: BTreeMap::new(), made: Vec::new() };
    let mirrored = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| copies.image_of(c.owner).is_some());
    let joints: Vec<JointRec> =
        view.joints().iter().filter(|joint| mirrored(joint.first) && mirrored(joint.second)).cloned().collect();
    let mates: Vec<MateRec> = view.mates().iter().filter(|mate| mate_mirrored(view, mate, images)).cloned().collect();
    let mut made = Vec::new();
    for joint in joints {
        let (Some(first), Some(second)) = (copies.copy(edit, joint.first)?, copies.copy(edit, joint.second)?) else {
            continue;
        };
        let name = auto_name(edit.view().as_view(), NameKind::Joint);
        let copy = JointRec { id: edit.new_id(), name, first, second, ..joint };
        made.push(AnyId::Joint(edit.joints().insert(copy)?));
    }
    for mate in mates {
        let kind = match mate.kind {
            MateKind::Group { members } => MateKind::Group {
                members: members.iter().filter_map(|m| copies.image_of(*m).map(|image| image.part)).collect(),
            },
            MateKind::Width(width) => {
                let first_wall = copies.copy(edit, width.first_wall)?;
                let second_wall = copies.copy(edit, width.second_wall)?;
                let tab = copies.copy(edit, width.tab)?;
                let (Some(first_wall), Some(second_wall), Some(tab)) = (first_wall, second_wall, tab) else { continue };
                MateKind::Width(WidthMate { first_wall, second_wall, tab })
            }
            MateKind::Tangent(tangent) => {
                let surface = |side: TangentSurface| {
                    copies
                        .image_of(side.owner)
                        .map(|image| TangentSurface { owner: image.part, surface: on_image(&side.surface, image.node) })
                };
                let (Some(first), Some(second)) = (surface(tangent.first), surface(tangent.second)) else { continue };
                MateKind::Tangent(TangentMate { first, second })
            }
        };
        let name = auto_name(edit.view().as_view(), NameKind::Mate);
        let copy = MateRec { id: edit.new_id(), name, kind };
        made.push(AnyId::Mate(edit.mates().insert(copy)?));
    }
    // a connector no joint or mate stands on is the part's too: it goes with the image, for joints made on it after
    let standing: Vec<Id<ConnectorRec>> = edit
        .view()
        .as_view()
        .connectors()
        .iter()
        .filter(|c| copies.image_of(c.owner).is_some())
        .map(|c| c.id)
        .collect();
    for connector in standing {
        let _copied = copies.copy(edit, connector)?;
    }
    made.append(&mut copies.made);
    Ok(made)
}

/// Where a connector stands on the image of its part: its offset and turn.
struct ReflectedPlace {
    offset: XyzValues,
    turn: Value,
}

/// THE OFFSET AND TURN OF A CONNECTOR ON THE IMAGE OF ITS PART that stand it at the reflection of where it stands on
/// the source: the image's body is the source's reflected in the part's own frame through the mirror's normal there,
/// so the connector's origin, main axis and the zero of its turn are reflected, and its secondary axis is the main
/// axis across the zero (a reflection turns a frame over; joints read the main axis and the zero of the turn). The
/// anchor's frame on the image is laid by the rule the rebuild lays it by on a flat face ([`Frame3::from_normal`] of
/// the reflected plane), the offset and the turn read in it. Where the reflection only turns one axis over (the
/// anchor's zero reflected along itself or against itself) the values are turned by sign and keep their formulas -
/// `y -> -(y)`, `turn -> -(turn)`, or `x -> -(x)`, `turn -> 180 - (turn)`; otherwise they are written as the numbers
/// the frames give. `None` for a connector on anything but a flat face with its secondary axis derived, or one whose
/// frames are not known: copied as it stands. Measured: a connector 8 off the top along Y, turned 30 deg, mirrored
/// through the front stood at y -7 instead of -23 and turned +30 instead of -30.
fn reflected_place(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    record: &ConnectorRec,
    image: Image,
) -> Option<ReflectedPlace> {
    let ConnectorAnchor::FaceCentre { body, face } = &record.anchor else { return None };
    if !matches!(record.secondary, SecondaryAxis::Derived) {
        return None;
    }
    // a face that is not flat lays its anchor on an axis whose run the reflection may turn round
    facts.face_place(*body, face)?;
    let FeatureKind::MirrorPart(mirror) = &view.node(image.node)?.kind else { return None };
    let normal = mirror.normal;
    let into = seen_world(view, facts, AnyId::Component(record.owner)).ok()?.inverse();
    let connector = facts.connector_frame(record.id)?.moved(into);
    let ask =
        AnchorAsk { owner: record.owner, anchor: &record.anchor, point: record.point, secondary: &record.secondary };
    let anchor = facts.anchor_frame(ask)?.moved(into);
    let flip = |v: Vec3| reflect(v, normal);
    let at = |p: Point3| Point3::ORIGIN + flip(p.to_vec());
    // reversed: the main axis turned over about the zero, as the rebuild faces a connector
    let facing = |frame: Frame3| match record.facing {
        ConnectorFacing::Reversed => Frame3 { origin: frame.origin, x: frame.x, y: frame.y.reversed() },
        ConnectorFacing::AsAnchor => frame,
    };
    let source = facing(anchor);
    let laid = facing(Frame3::from_normal(
        Plane { origin: at(anchor.origin), normal: flip(anchor.normal().get()).unit()? },
        Angle::ZERO,
    ));
    let zero = laid.x.get().turn_about(flip(source.x.get()), laid.normal()).to_radians();
    let negated = |value: &Value| match value.input() {
        ValueInput::Literal(n) => Some(Value::literal(-n)),
        ValueInput::Formula(f) => f.negated().map(Value::formula),
    };
    let turned_from_half = |value: &Value| match value.input() {
        ValueInput::Literal(n) => Some(Value::literal(180.0 - n)),
        ValueInput::Formula(f) => f.negated().and_then(|f| f.plus_literal(180.0)).map(Value::formula),
    };
    if zero.abs() < tol::PARALLEL.to_radians() {
        let offset =
            XyzValues { x: record.offset.x.clone(), y: negated(&record.offset.y)?, z: record.offset.z.clone() };
        return Some(ReflectedPlace { offset, turn: negated(&record.turn)? });
    }
    if (zero.abs() - std::f64::consts::PI).abs() < tol::PARALLEL.to_radians() {
        let offset =
            XyzValues { x: negated(&record.offset.x)?, y: record.offset.y.clone(), z: record.offset.z.clone() };
        return Some(ReflectedPlace { offset, turn: turned_from_half(&record.turn)? });
    }
    let origin = at(connector.origin) - laid.origin;
    let offset = XyzValues {
        x: Value::literal(origin.dot(laid.x.get())),
        y: Value::literal(origin.dot(laid.y.get())),
        z: Value::literal(origin.dot(laid.normal().get())),
    };
    let turn = laid.x.get().turn_about(flip(connector.x.get()), laid.normal()).to_degrees();
    Some(ReflectedPlace { offset, turn: Value::literal(turn) })
}

/// Whether every part `mate` holds was mirrored, through its connectors or its surfaces.
fn mate_mirrored(view: DocView<'_>, mate: &MateRec, images: &[Image]) -> bool {
    let mirrored = |part: Id<ComponentRec>| images.iter().any(|image| image.source == part);
    let on_mirrored = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| mirrored(c.owner));
    match &mate.kind {
        MateKind::Group { members } => !members.is_empty() && members.iter().all(|m| mirrored(*m)),
        MateKind::Width(width) => [width.first_wall, width.second_wall, width.tab].into_iter().all(on_mirrored),
        MateKind::Tangent(tangent) => mirrored(tangent.first.owner) && mirrored(tangent.second.owner),
    }
}

/// `anchor` moved onto the body the node `node` makes: the geometry it named is found there by the same name.
fn on_image(anchor: &ConnectorAnchor, node: Id<Node>) -> ConnectorAnchor {
    let body = BodyRef { node, slot: BodySlot::OWN };
    match anchor.clone() {
        ConnectorAnchor::Origin => ConnectorAnchor::Origin,
        ConnectorAnchor::BasePlane(plane) => ConnectorAnchor::BasePlane(plane),
        ConnectorAnchor::FaceCentre { face, .. } => ConnectorAnchor::FaceCentre { body, face },
        ConnectorAnchor::EdgeMiddle { edge, .. } => ConnectorAnchor::EdgeMiddle { body, edge },
        ConnectorAnchor::Vertex { edge, end, .. } => ConnectorAnchor::Vertex { body, edge, end },
    }
}

/// One part mirrored: its source, the assembly the image goes into, the plane, and the sub-assembly it was mirrored
/// as a member of ([`MirrorPartFeature::of`]).
#[derive(Clone, Copy)]
struct MirroredPart {
    source: Id<ComponentRec>,
    into: Id<ComponentRec>,
    plane: Plane,
    of: Option<Id<ComponentRec>>,
}

/// Makes a new part in `into` whose body is the source's reflected through the plane ([`FeatureKind::MirrorPart`]),
/// standing where the plane puts the image ([`mirror_image`]); the part's own placement is free to move after.
fn mirror_part(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, mirror: MirroredPart) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let source = seen_world(view, ctx.facts, AnyId::Component(mirror.source))?;
    let frame = seen_world(view, ctx.facts, AnyId::Component(mirror.into))?;
    let image = mirror_image(source, mirror.plane);
    let placement = image.world.then(frame.inverse());
    let order = next_order(view, mirror.into);
    let name = auto_name(view, NameKind::Part);
    let node_name = auto_name(view, NameKind::Operation);
    let part = ComponentRec {
        id: edit.new_id(),
        name,
        kind: ComponentKind::Part,
        parent: Some(mirror.into),
        order,
        placement,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
    };
    let part = edit.components().insert(part)?;
    let node = Node {
        id: edit.new_id(),
        name: node_name,
        kind: FeatureKind::MirrorPart(MirrorPartFeature { source: mirror.source, normal: image.normal, of: mirror.of }),
        part,
        state: NodeState::Active,
    };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    Ok(Applied { made: vec![AnyId::Component(part), AnyId::Node(node)], removed: Vec::new() })
}
