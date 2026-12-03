//! The mirror of a component: the check, the image of a part or of a sub-assembly laid across a plane, and the joints,
//! mates, patterns and connectors the image carries, reflected.

use qymcad_doc::{AxisDef, AxisRec, BodyAxis, TopoRef};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::AxisLine;

use super::{
    AnchorAsk, Angle, AnyId, Applied, ApplyCtx, AxisOnBody, BTreeMap, BTreeSet, BodyRef, BodySlot, CompPatternAxis,
    CompPatternLayout, CompPatternRec, CompPatternSpec, CompRow, CompRows, ComponentKind, ComponentRec,
    ConnectorAnchor, ConnectorFacing, ConnectorRec, DerivedFacts, DocView, Edit, FeatureKind, Frame3, Grounding, Id,
    JointRec, MateKind, MateRec, MirrorPartFeature, MirrorPartSpec, NameKind, Nest, Node, NodePlace, NodeState, Phrase,
    Placement, Plane, Point3, Refusal, SecondaryAxis, TangentMate, TangentSurface, Unit3, Value, ValueInput, Vec3,
    Visibility, WidthMate, XyzValues, assembly, at_record, auto_name, copy_name, key, movable, next_order, seen_world,
    tol, whole,
};
use crate::feature::make_datum;
use crate::{DatumAt, DatumShape, FaceAxis, NewDatum};
use qymcad_doc::CopiesMade;

mod apart;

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
    let image = reflected_point(source.point(Point3::ORIGIN), plane);
    MirrorImage {
        world: Placement { rotation: source.rotation, shift: image - Point3::ORIGIN },
        normal: source.rotation.inverse().apply_unit(plane.normal),
    }
}

/// `point` reflected through `plane`: its offset from the plane's origin reflected ([`reflect`]), what the mirror lays
/// its images and the lines of their patterns by.
fn reflected_point(point: Point3, plane: Plane) -> Point3 {
    plane.origin + reflect(point - plane.origin, plane.normal)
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
        let alone =
            MirroredPart { source: mirror.source, into: mirror.into, plane: mirror.plane, of: None, made: mirror.made };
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
    let name =
        view.component(mirror.source).map_or_else(|| auto_name(view, NameKind::Assembly), |s| copy_name(view, s));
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
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let assembly = edit.components().insert(assembly)?;
    let mut applied = Applied { made: vec![AnyId::Component(assembly)], removed: Vec::new() };
    let mut images = Vec::new();
    for part in parts {
        let of = Some(mirror.source);
        // the parts of a sub-assembly are mirrored linked, one mirror reopened and changed together
        let member = MirroredPart { source: part, into: assembly, plane: mirror.plane, of, made: CopiesMade::Clones };
        let one = mirror_part(edit, ctx, member)?;
        if let [AnyId::Component(image), AnyId::Node(node)] = one.made[..] {
            images.push(Image { source: part, part: image, node });
        }
        applied.made.extend(one.made);
    }
    applied.made.extend(carry_joints(edit, ctx.facts, &images)?);
    for pattern in patterns {
        let Some(source_image) = image_of(&images, pattern.source) else { continue };
        let mirrored = Mirrored { plane: mirror.plane, images: &images, facts: ctx.facts };
        let laid = reflected_layout(edit, &pattern, mirrored)?;
        applied.made.extend(laid.made);
        let spec =
            CompPatternSpec { pattern: None, source: source_image.part, layout: laid.layout, made: pattern.made };
        applied.made.extend(super::super::patterns::apply(edit, &spec)?.made);
    }
    Ok(applied)
}

/// The mirror of a sub-assembly as its patterns are reflected by: the mirror's plane in the world (the frame the
/// rebuild reads the rows and the lines of a pattern of components in), the image of every part mirrored, and the
/// facts of the derived geometry the lines of axes are read from.
#[derive(Clone, Copy)]
struct Mirrored<'i> {
    plane: Plane,
    images: &'i [Image],
    facts: &'i dyn DerivedFacts,
}

/// `v` reflected through the plane of `normal` through the origin: the one reflection the mirror of a sub-assembly lays
/// its points, its patterns and its connectors by.
fn reflect(v: Vec3, normal: Unit3) -> Vec3 {
    v - normal.get() * (2.0 * v.dot(normal.get()))
}

impl Mirrored<'_> {
    /// `direction` reflected through the mirror's plane ([`reflect`]).
    fn reflected(self, direction: Unit3) -> Unit3 {
        reflect(direction.get(), self.plane.normal).unit().unwrap_or(direction)
    }

    /// The axis of a pattern turning about the world line `line`, mirrored: the line reflected through the mirror's
    /// plane and turned round. A reflection turns the sense of a turn, so a turn by the source's angle about the line
    /// turned round is the image of the source's turn (`F Rot(d, a) F = Rot(F d, -a) = Rot(-F d, a)`).
    fn turned_line(self, line: AxisLine) -> CompPatternAxis {
        let origin = reflected_point(line.origin, self.plane);
        CompPatternAxis::Fixed { origin, direction: self.reflected(line.direction).reversed() }
    }
}

/// The image of the part `part` among `images`, `None` for a part not mirrored.
fn image_of(images: &[Image], part: Id<ComponentRec>) -> Option<Image> {
    images.iter().find(|image| image.source == part).copied()
}

/// A pattern of components of a sub-assembly laid again over the image: its layout, and what was made for it (a datum
/// axis on the image of a part).
struct LaidAgain {
    layout: CompPatternLayout,
    made: Vec<AnyId>,
}

/// The axis of a circular pattern on the image, the angle it turns by there (`None` for an angle that could not be
/// turned by sign), and the datum axis made for it.
struct Turned {
    axis: CompPatternAxis,
    angle: Option<Value>,
    made: Vec<AnyId>,
}

/// The axis and the angle of a circular pattern of the source.
#[derive(Clone, Copy)]
struct Turn<'p> {
    axis: &'p CompPatternAxis,
    angle: &'p Value,
}

/// THE LAYOUT OF A PATTERN OF COMPONENTS IN THE IMAGE OF ITS SUB-ASSEMBLY: the rebuild reads the rows and a fixed line
/// of a pattern in the world, so the layout is the source's reflected through the mirror's world plane: a row's
/// direction reflected, the axis of a circular one as [`turned_axis`] lays it.
///
/// # Errors
///
/// The pattern refused at its record when its axis stands nowhere (a datum not placed, an axis through two vertices of
/// a body not mirrored), or its angle is a formula nested too deep to be turned by sign: no copy of it is dropped
/// without a word.
fn reflected_layout(
    edit: &mut Edit<'_>,
    pattern: &CompPatternRec,
    mirrored: Mirrored<'_>,
) -> Result<LaidAgain, Refusal> {
    match &pattern.layout {
        CompPatternLayout::Linear(rows) => {
            let row = |row: &CompRow| CompRow { direction: mirrored.reflected(row.direction), ..row.clone() };
            let layout = CompPatternLayout::Linear(Box::new(CompRows {
                first: row(&rows.first),
                second: row(&rows.second),
                third: row(&rows.third),
            }));
            Ok(LaidAgain { layout, made: Vec::new() })
        }
        CompPatternLayout::Circular { axis, angle, count } => {
            let turned = turned_axis(edit, mirrored, Turn { axis, angle })?;
            let not_laid = || at_record(Phrase::new(key!("mirror-pattern-not-laid")), AnyId::CompPattern(pattern.id));
            let angle = turned.angle.ok_or_else(not_laid)?;
            let layout = CompPatternLayout::Circular { axis: turned.axis, angle, count: count.clone() };
            Ok(LaidAgain { layout, made: turned.made })
        }
    }
}

/// THE AXIS OF A CIRCULAR PATTERN ON THE IMAGE: a fixed line reflected and turned round, its angle kept
/// ([`Mirrored::turned_line`]); a datum axis on a part mirrored laid again on the image ([`datum_on_image`]) and an
/// axis on a body of a part mirrored read on the image's body by the name it kept, each turned by the angle as the
/// image's axis runs ([`image_angle`]). A datum axis that cannot be laid on the image (on a part not mirrored, through
/// two datum points, given by hand along no axis of its part), or an axis on a body not mirrored, is the line where it
/// stands now, reflected: the copies stand where the mirror puts them, though they no longer follow that axis.
///
/// # Errors
///
/// [`Refusal`] of making the datum axis; `mirror-pattern-not-laid` at the axis for an axis that stands nowhere (a
/// datum not placed, an axis through two vertices of a body not mirrored, an element not found).
fn turned_axis(edit: &mut Edit<'_>, mirrored: Mirrored<'_>, turn: Turn<'_>) -> Result<Turned, Refusal> {
    let nowhere = |at: AnyId| at_record(Phrase::new(key!("mirror-pattern-not-laid")), at);
    let kept = |axis: CompPatternAxis| Turned { axis, angle: Some(turn.angle.clone()), made: Vec::new() };
    Ok(match turn.axis {
        CompPatternAxis::Fixed { origin, direction } => {
            kept(mirrored.turned_line(AxisLine { origin: *origin, direction: *direction }))
        }
        CompPatternAxis::Datum(datum) => {
            if let Some(copy) = datum_on_image(edit, mirrored, *datum)? {
                Turned {
                    axis: CompPatternAxis::Datum(copy.axis),
                    angle: image_angle(turn.angle, copy.run),
                    made: copy.made,
                }
            } else {
                let Some(DatumAt::Axis(line)) = mirrored.facts.datum_at(AnyId::Axis(*datum)) else {
                    return Err(nowhere(AnyId::Axis(*datum)));
                };
                kept(mirrored.turned_line(line))
            }
        }
        CompPatternAxis::Body(on) => {
            let part = qymcad_doc::part_of_body(edit.view().as_view(), on.body);
            if let Some(image) = part.and_then(|part| image_of(mirrored.images, part)) {
                let body = BodyRef { node: image.node, slot: BodySlot::OWN };
                let axis = CompPatternAxis::Body(Box::new(AxisOnBody { body, axis: on.axis.clone() }));
                Turned { axis, angle: image_angle(turn.angle, axis_run(mirrored.facts, on)), made: Vec::new() }
            } else {
                let line = body_line(mirrored.facts, on).ok_or_else(|| nowhere(AnyId::Node(on.body.node)))?;
                kept(mirrored.turned_line(line))
            }
        }
    })
}

/// The world line of an axis on a body as the last rebuild left it: an edge's, a round face's. `None` for an axis
/// through two vertices, or one whose element is not found.
fn body_line(facts: &dyn DerivedFacts, on: &AxisOnBody) -> Option<AxisLine> {
    match &on.axis {
        BodyAxis::Edge(edge) => facts.edge_facts(on.body, edge).map(|found| found.edge.axis()),
        BodyAxis::Face(face) => match facts.face_facts(on.body, face)?.axis {
            FaceAxis::Round(round) => Some(round.axis),
            FaceAxis::NoAxis => None,
        },
        BodyAxis::Vertices(_) => None,
    }
}

/// How the main axis an element of a body gives runs on the image of the body. The kernel lays the image point by
/// point through the plane, so the run of an edge is reflected with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageRun {
    /// The source's axis reflected: the normal of a face, the axis of a round face, a straight edge, the line through
    /// two vertices, an axis given by hand.
    Reflected,
    /// The source's axis reflected and turned round: the axis of a circle or an arc is the right hand of its run, and
    /// the reflection turns the run the other way about it.
    TurnedRound,
}

/// How an edge of a body runs on the image: turned round for a circle or an arc, reflected for any other edge and for
/// an edge whose facts are not known.
fn edge_run(facts: &dyn DerivedFacts, body: BodyRef, edge: &TopoRef) -> ImageRun {
    if facts.edge_facts(body, edge).is_some_and(|found| found.edge.is_circular()) {
        ImageRun::TurnedRound
    } else {
        ImageRun::Reflected
    }
}

/// How the axis of a pattern on a body runs on the image ([`ImageRun`]).
fn axis_run(facts: &dyn DerivedFacts, on: &AxisOnBody) -> ImageRun {
    match &on.axis {
        BodyAxis::Edge(edge) => edge_run(facts, on.body, edge),
        BodyAxis::Face(_) | BodyAxis::Vertices(_) => ImageRun::Reflected,
    }
}

/// The angle a pattern turns by about the image of its axis: the source's by sign turned about an axis reflected (a
/// reflection turns the sense of a turn), the source's about one reflected and turned round. `None` for a formula
/// nested too deep to be turned.
fn image_angle(angle: &Value, run: ImageRun) -> Option<Value> {
    match run {
        ImageRun::Reflected => negated(angle),
        ImageRun::TurnedRound => Some(angle.clone()),
    }
}

/// A datum axis laid on the image of a part for a pattern mirrored: the axis, every record made for it, and how it
/// runs against the source's.
struct DatumCopy {
    axis: Id<AxisRec>,
    made: Vec<AnyId>,
    run: ImageRun,
}

/// THE DATUM AXIS OF A PATTERN ON THE IMAGE OF ITS PART: an axis on a part mirrored is made again in the image part by
/// the one door that makes a datum ([`make_datum`]), its definition reflected ([`reflected_def`]), so the image's
/// pattern turns about it and follows it as the source's follows its own. `None` when it cannot be laid there: the
/// axis is gone, held by no node, on a part not mirrored, or of a definition [`reflected_def`] does not lay.
fn datum_on_image(
    edit: &mut Edit<'_>,
    mirrored: Mirrored<'_>,
    datum: Id<AxisRec>,
) -> Result<Option<DatumCopy>, Refusal> {
    let view = edit.view().as_view();
    let Some(def) = view.axis(datum).map(|axis| axis.def.clone()) else { return Ok(None) };
    let Some(owner) = qymcad_doc::node_holding(view, AnyId::Axis(datum)).map(|node| node.part) else {
        return Ok(None);
    };
    let Some(image) = image_of(mirrored.images, owner) else { return Ok(None) };
    let on = DatumOwner { owner, image };
    let Some(laid) = reflected_def(view, mirrored.facts, &def, on) else { return Ok(None) };
    let new = NewDatum { shape: DatumShape::Axis(laid.def), part: image.part, place: NodePlace::AtBar };
    let made = make_datum(edit, &new)?.made;
    let axis = made.iter().find_map(|id| if let AnyId::Axis(axis) = id { Some(*axis) } else { None });
    Ok(axis.map(|axis| DatumCopy { axis, made, run: laid.run }))
}

/// The part a datum axis stands in and its image.
#[derive(Clone, Copy)]
struct DatumOwner {
    owner: Id<ComponentRec>,
    image: Image,
}

/// A datum axis's definition on the image of its part, and how the axis it gives runs against the source's.
struct LaidDef {
    def: AxisDef,
    run: ImageRun,
}

/// HOW A DATUM AXIS OF A PART STANDS ON THE IMAGE OF THE PART: along an edge or a round face, the same definition -
/// read on the image's body, whose faces and edges keep the source's names ([`FeatureKind::MirrorPart`]), it lies along
/// the reflected element, running as [`edge_run`] says; given by hand, its point and its direction reflected in the
/// part's own frame through the mirror's normal there, each value kept a formula ([`reflected_values`]). `None` for an
/// axis through two datum points (they stand in the source part), one on a body gone, and one given by hand in a part
/// whose mirror normal runs along none of its axes.
fn reflected_def(view: DocView<'_>, facts: &dyn DerivedFacts, def: &AxisDef, on: DatumOwner) -> Option<LaidDef> {
    match def {
        AxisDef::FromEdge { edge, .. } => {
            let run = facts.part_body(on.owner).map_or(ImageRun::Reflected, |body| edge_run(facts, body, edge));
            Some(LaidDef { def: def.clone(), run })
        }
        AxisDef::FromFace { .. } => Some(LaidDef { def: def.clone(), run: ImageRun::Reflected }),
        AxisDef::Manual { origin, direction } => {
            let FeatureKind::MirrorPart(mirror) = &view.node(on.image.node)?.kind else { return None };
            let def = AxisDef::Manual {
                origin: Box::new(reflected_values(origin, mirror.normal)?),
                direction: Box::new(reflected_values(direction, mirror.normal)?),
            };
            Some(LaidDef { def, run: ImageRun::Reflected })
        }
        AxisDef::TwoPoints { .. } | AxisDef::GoneBody { .. } => None,
    }
}

/// Values along the X, Y and Z of a part reflected through the plane of `normal` through the part's origin, each kept a
/// formula: for a normal along one axis the value along it is turned by sign (`z -> -(z)`). `None` for a normal along
/// none of the axes, where every value would mix the three, or a formula nested too deep to be turned.
fn reflected_values(values: &XyzValues, normal: Unit3) -> Option<XyzValues> {
    let n = normal.get();
    let off = |along: f64| along.abs() < tol::PARALLEL.to_radians();
    if off(n.y) && off(n.z) {
        return Some(XyzValues { x: negated(&values.x)?, ..values.clone() });
    }
    if off(n.x) && off(n.z) {
        return Some(XyzValues { y: negated(&values.y)?, ..values.clone() });
    }
    if off(n.x) && off(n.y) {
        return Some(XyzValues { z: negated(&values.z)?, ..values.clone() });
    }
    None
}

/// `value` turned by sign, a formula kept a formula (`w -> -(w)`); `None` for a formula nested too deep.
fn negated(value: &Value) -> Option<Value> {
    match value.input() {
        ValueInput::Literal(n) => Some(Value::literal(-n)),
        ValueInput::Formula(f) => f.negated().map(Value::formula),
    }
}

/// `value` taken from half a turn (`t -> 180 - (t)`), a formula kept a formula; `None` for a formula nested too deep.
fn turned_from_half(value: &Value) -> Option<Value> {
    match value.input() {
        ValueInput::Literal(n) => Some(Value::literal(180.0 - n)),
        ValueInput::Formula(f) => f.negated().and_then(|f| f.plus_literal(180.0)).map(Value::formula),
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
    /// The copy of the connector `source` on the image of its part, made the first time it is asked: the face or the
    /// edge it stood on found on the image by the name it kept. `None` for a connector gone or on a part not mirrored.
    fn copy(&mut self, edit: &mut Edit<'_>, source: Id<ConnectorRec>) -> Result<Option<Id<ConnectorRec>>, Refusal> {
        if let Some(copied) = self.copied.get(&source) {
            return Ok(Some(*copied));
        }
        let Some(record) = edit.view().as_view().connector(source).cloned() else { return Ok(None) };
        let Some(image) = image_of(self.images, record.owner) else { return Ok(None) };
        let placed = reflected_place(edit.view().as_view(), self.facts, &record, image).unwrap_or_else(|| {
            ReflectedPlace { offset: record.offset.clone(), turn: record.turn.clone(), facing: record.facing }
        });
        let copy = ConnectorRec {
            id: edit.new_id(),
            owner: image.part,
            anchor: on_image(&record.anchor, image.node),
            secondary: match &record.secondary {
                SecondaryAxis::Derived => SecondaryAxis::Derived,
                SecondaryAxis::Along(anchor) => SecondaryAxis::Along(on_image(anchor, image.node)),
            },
            facing: placed.facing,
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
    let mirrored = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| image_of(copies.images, c.owner).is_some());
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
                members: members.iter().filter_map(|m| image_of(copies.images, *m).map(|image| image.part)).collect(),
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
                    image_of(copies.images, side.owner)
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
        .filter(|c| image_of(copies.images, c.owner).is_some())
        .map(|c| c.id)
        .collect();
    for connector in standing {
        let _copied = copies.copy(edit, connector)?;
    }
    made.append(&mut copies.made);
    Ok(made)
}

/// Where a connector stands on the image of its part: its offset, turn and facing.
struct ReflectedPlace {
    offset: XyzValues,
    turn: Value,
    facing: ConnectorFacing,
}

/// How the frame of a connector's anchor is laid on the image of its part.
#[derive(Clone, Copy)]
enum AnchorAxes {
    /// Laid by the rebuild from the image's geometry ([`Frame3::from_normal`] of its plane), whose main axis runs so: a
    /// face, an edge.
    Laid(ImageRun),
    /// Held on the axes of the part, only its origin reflected: the origin, a base plane, a vertex.
    Held,
}

/// How the frame of `anchor` is laid on the image ([`AnchorAxes`]). `None` for a sphere or a torus - the rebuild lays
/// the frame of a whole one on the part's axes and of a piece of one on its reflected mean normal, and which the face
/// is, is not known here - and for a face whose facts are not known.
fn anchor_axes(facts: &dyn DerivedFacts, anchor: &ConnectorAnchor) -> Option<AnchorAxes> {
    match anchor {
        ConnectorAnchor::Origin | ConnectorAnchor::BasePlane(_) | ConnectorAnchor::Vertex { .. } => {
            Some(AnchorAxes::Held)
        }
        ConnectorAnchor::EdgeMiddle { body, edge } => Some(AnchorAxes::Laid(edge_run(facts, *body, edge))),
        ConnectorAnchor::FaceCentre { body, face } => match facts.face_facts(*body, face)?.surface {
            SurfaceKind::Plane | SurfaceKind::Cylinder | SurfaceKind::Cone | SurfaceKind::Free => {
                Some(AnchorAxes::Laid(ImageRun::Reflected))
            }
            SurfaceKind::Sphere | SurfaceKind::Torus => None,
        },
    }
}

/// `frame` faced as a connector faces: reversed, its main axis turned over about the zero, as the rebuild faces one.
fn faced(frame: Frame3, facing: ConnectorFacing) -> Frame3 {
    match facing {
        ConnectorFacing::Reversed => Frame3 { origin: frame.origin, x: frame.x, y: frame.y.reversed() },
        ConnectorFacing::AsAnchor => frame,
    }
}

/// The other facing.
fn turned_over(facing: ConnectorFacing) -> ConnectorFacing {
    match facing {
        ConnectorFacing::Reversed => ConnectorFacing::AsAnchor,
        ConnectorFacing::AsAnchor => ConnectorFacing::Reversed,
    }
}

/// THE OFFSET, TURN AND FACING OF A CONNECTOR ON THE IMAGE OF ITS PART that stand it at the reflection of where it
/// stands on the source: the image's body is the source's reflected in the part's own frame through the mirror's normal
/// there, so the connector's origin, main axis and the zero of its turn are reflected, and its secondary axis is the
/// main axis across the zero (a reflection turns a frame over; joints read the main axis and the zero of the turn).
///
/// The anchor's frame on the image is laid by the rule the rebuild lays it by ([`anchor_axes`]): on a face or an edge
/// [`Frame3::from_normal`] of the reflected plane, its normal turned round for a circle; on the origin, a base plane or
/// a vertex the part's own axes at the reflected point. The facing is kept where that frame's main axis is the
/// reflection of the connector's, and turned over where it is the reflection turned round (the origin's Z under a
/// mirror across Z). Where the reflection only turns one axis over (the anchor's zero reflected along itself or
/// against itself) the values are turned by sign and keep their formulas - `y -> -(y)`, `turn -> -(turn)`, or
/// `x -> -(x)`, `turn -> 180 - (turn)`; otherwise they are written as the numbers the frames give.
///
/// `None`, the connector copied as it stands, for: an anchor held on the part's axes whose main axis runs neither
/// along nor across the mirror's normal (no facing of the held frame is the reflection); a sphere or a torus
/// ([`anchor_axes`]); a secondary axis laid along a second pick; frames not known. Measured: a connector 8 off the top
/// along Y, turned 30 deg, mirrored through the front stood at y -7 instead of -23 and turned +30 instead of -30.
fn reflected_place(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    record: &ConnectorRec,
    image: Image,
) -> Option<ReflectedPlace> {
    if !matches!(record.secondary, SecondaryAxis::Derived) {
        return None;
    }
    let axes = anchor_axes(facts, &record.anchor)?;
    let FeatureKind::MirrorPart(mirror) = &view.node(image.node)?.kind else { return None };
    let normal = mirror.normal;
    let into = seen_world(view, facts, AnyId::Component(record.owner)).ok()?.inverse();
    let connector = facts.connector_frame(record.id)?.moved(into);
    let ask =
        AnchorAsk { owner: record.owner, anchor: &record.anchor, point: record.point, secondary: &record.secondary };
    let anchor = facts.anchor_frame(ask)?.moved(into);
    let flip = |v: Vec3| reflect(v, normal);
    let at = |p: Point3| Point3::ORIGIN + flip(p.to_vec());
    let source = faced(anchor, record.facing);
    let image_anchor = image_anchor_frame(axes, anchor, normal)?;
    let facing = facing_on_image(image_anchor, flip(source.normal().get()), record.facing)?;
    let laid = faced(image_anchor, facing);
    let zero = laid.x.get().turn_about(flip(source.x.get()), laid.normal()).to_radians();
    if zero.abs() < tol::PARALLEL.to_radians() {
        let offset =
            XyzValues { x: record.offset.x.clone(), y: negated(&record.offset.y)?, z: record.offset.z.clone() };
        return Some(ReflectedPlace { offset, turn: negated(&record.turn)?, facing });
    }
    if (zero.abs() - std::f64::consts::PI).abs() < tol::PARALLEL.to_radians() {
        let offset =
            XyzValues { x: negated(&record.offset.x)?, y: record.offset.y.clone(), z: record.offset.z.clone() };
        return Some(ReflectedPlace { offset, turn: turned_from_half(&record.turn)?, facing });
    }
    let origin = at(connector.origin) - laid.origin;
    let offset = XyzValues {
        x: Value::literal(origin.dot(laid.x.get())),
        y: Value::literal(origin.dot(laid.y.get())),
        z: Value::literal(origin.dot(laid.normal().get())),
    };
    let turn = laid.x.get().turn_about(flip(connector.x.get()), laid.normal()).to_degrees();
    Some(ReflectedPlace { offset, turn: Value::literal(turn), facing })
}

/// The frame of an anchor on the image, from the anchor's frame `anchor` on the source and the mirror's `normal`, laid
/// by the rule the rebuild lays it by ([`anchor_axes`]): held on the part's axes, the part's own axes at the reflected
/// point; laid on a face or an edge, [`Frame3::from_normal`] of the reflected plane, its normal turned round for a
/// circle. `None` where the reflected normal has no length.
fn image_anchor_frame(axes: AnchorAxes, anchor: Frame3, normal: Unit3) -> Option<Frame3> {
    let flip = |v: Vec3| reflect(v, normal);
    let origin = Point3::ORIGIN + flip(anchor.origin.to_vec());
    Some(match axes {
        AnchorAxes::Held => Frame3 { origin, x: anchor.x, y: anchor.y },
        AnchorAxes::Laid(run) => {
            let reflected = flip(anchor.normal().get()).unit()?;
            let main = match run {
                ImageRun::Reflected => reflected,
                ImageRun::TurnedRound => reflected.reversed(),
            };
            Frame3::from_normal(Plane { origin, normal: main }, Angle::ZERO)
        }
    })
}

/// The facing of a connector on the image whose main axis is `wanted` (the reflection of its main axis on the source),
/// over the anchor's frame `image_anchor`: its own facing where that lays the axis, turned over where that does; `None`
/// for an anchor held on the part's axes whose main axis is oblique to the mirror's normal.
fn facing_on_image(image_anchor: Frame3, wanted: Vec3, facing: ConnectorFacing) -> Option<ConnectorFacing> {
    let lays = |facing: ConnectorFacing| {
        (faced(image_anchor, facing).normal().get() - wanted).length() < tol::PARALLEL.to_radians()
    };
    [facing, turned_over(facing)].into_iter().find(|facing| lays(*facing))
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
    made: CopiesMade,
}

/// Makes a new part in `into` whose body is the source's reflected through the plane ([`FeatureKind::MirrorPart`]),
/// standing where the plane puts the image ([`mirror_image`]); the part's own placement is free to move after. Asked
/// for parts of their own ([`CopiesMade::Parts`]), the part is a copy of the source's features reflected at its end
/// ([`apart::part_of_its_own`]).
fn mirror_part(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, mirror: MirroredPart) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let source = seen_world(view, ctx.facts, AnyId::Component(mirror.source))?;
    let frame = seen_world(view, ctx.facts, AnyId::Component(mirror.into))?;
    let image = mirror_image(source, mirror.plane);
    let placement = image.world.then(frame.inverse());
    let order = next_order(view, mirror.into);
    if mirror.made == CopiesMade::Parts {
        let own = apart::Apart { source: mirror.source, into: mirror.into, normal: image.normal, placement, order };
        return apart::part_of_its_own(edit, ctx, own);
    }
    let name = view.component(mirror.source).map_or_else(|| auto_name(view, NameKind::Part), |s| copy_name(view, s));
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
        context_hidden: qymcad_doc::HiddenInContext::default(),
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
