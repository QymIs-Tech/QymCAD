//! The mirror of a component: the check, the image of a part or of a sub-assembly laid across a plane, and the joints,
//! mates, patterns and connectors the image carries, reflected.

use qymcad_doc::{AxisDef, AxisRec, BodyAxis, TopoRef};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::AxisLine;

use super::{
    AnchorAsk, Angle, AnyId, Applied, ApplyCtx, AxisOnBody, BodyRef, BodySlot, CompPatternAxis, CompPatternLayout,
    CompPatternRec, CompRow, ComponentKind, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorRec, DerivedFacts,
    DocView, Edit, FeatureKind, Frame3, Grounding, Id, MateKind, MirrorPartFeature, MirrorPartSpec, NameKind, Nest,
    Node, NodePlace, NodeState, Phrase, Placement, Plane, Point3, Refusal, SecondaryAxis, TangentMate, TangentSurface,
    Unit3, Value, ValueInput, Vec3, Visibility, WidthMate, XyzValues, assembly, at_record, auto_name, copy_name, key,
    movable, next_order, seen_world, tol, whole,
};
use crate::feature::make_datum;
use crate::{DatumShape, NewDatum};
use qymcad_doc::CopiesMade;

mod apart;
mod follow;
mod layout;

pub(in crate::assembly) use follow::{Unlaid, match_mirror, mirror_pairs};

use layout::reflected_layout;

/// Why a part or a sub-assembly may not be mirrored: the source is gone or the root, a sub-assembly holds no part with
/// a body, the target is gone, a part, or inside the source.
pub(in crate::assembly) fn check_mirror(view: DocView<'_>, mirror: MirrorPartSpec) -> Result<(), Refusal> {
    let source = movable(view, mirror.source)?;
    if source.kind != ComponentKind::Part && parts_with_body(view, mirror.source).is_empty() {
        return Err(at_record(Phrase::new(key!("mirror-source-no-body")), AnyId::Component(mirror.source)));
    }
    if !mirror.plane.origin.is_finite() {
        return Err(whole(Phrase::new(key!("mirror-plane-not-finite"))));
    }
    // an image laid inside its own source would be mirrored again by every run that lays it
    if view.components().within(Nest { inner: mirror.into, outer: mirror.source }) {
        return Err(at_record(Phrase::new(key!("mirror-into-its-source")), AnyId::Component(mirror.into)));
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
/// is free to move after. A sub-assembly becomes a new sub-assembly standing at the image of its frame, holding what
/// [`follow::match_mirror`] lays in it: a mirrored part for every part with a body inside the source, the joints,
/// mates, connectors and patterns between them - the one door the image follows its source by on every run after.
pub(in crate::assembly) fn mirror(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    mirror: MirrorPartSpec,
) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let kind = view.component(mirror.source).map(|c| c.kind);
    if kind != Some(ComponentKind::Assembly) {
        let frame = seen_world(view, ctx.facts, AnyId::Component(mirror.into))?;
        let source_world = seen_world(view, ctx.facts, AnyId::Component(mirror.source))?;
        let alone = MirroredPart {
            source: mirror.source,
            source_world,
            into: mirror.into,
            frame,
            plane: mirror.plane,
            member: None,
            made: mirror.made,
        };
        return mirror_part(edit, ctx.facts, &alone).map(|one| Applied { made: one.made, removed: Vec::new() });
    }
    let source = seen_world(view, ctx.facts, AnyId::Component(mirror.source))?;
    let frame = seen_world(view, ctx.facts, AnyId::Component(mirror.into))?;
    let image = mirror_image(source, mirror.plane);
    let recorded = crate::seen::recorded_world(view, AnyId::Component(mirror.into))?;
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
    let link = qymcad_doc::MirrorLink { source: mirror.source, image: assembly };
    let pair = follow::MirrorPair { link, plane: mirror.plane.moved(recorded.inverse()), made: mirror.made };
    let mut made = vec![AnyId::Component(assembly)];
    made.extend(match_mirror(edit, &pair, ctx.facts, Unlaid::Refuse)?);
    Ok(Applied { made, removed: Vec::new() })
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
pub(super) fn image_of(images: &[Image], part: Id<ComponentRec>) -> Option<Image> {
    images.iter().find(|image| image.source == part).copied()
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

/// A datum axis laid on the image of a part for a pattern mirrored: the axis, every record made for it, and how it
/// runs against the source's.
struct DatumCopy {
    axis: Id<AxisRec>,
    made: Vec<AnyId>,
    run: ImageRun,
}

/// THE DATUM AXIS OF A PATTERN ON THE IMAGE OF ITS PART: an axis on a part mirrored is made again in the image part by
/// the one door that makes a datum ([`make_datum`]), its definition reflected ([`reflected_def`]), so the image's
/// pattern turns about it and follows it as the source's follows its own; an axis of that definition the image part
/// holds already is taken, so laying the image again makes none. `None` when it cannot be laid there: the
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
    // an axis of this definition the image part holds already is the one: a run laying the image again makes none
    let held = view.axes().iter().find(|axis| {
        axis.def == laid.def
            && qymcad_doc::node_holding(view, AnyId::Axis(axis.id)).is_some_and(|node| node.part == image.part)
    });
    if let Some(axis) = held {
        return Ok(Some(DatumCopy { axis: axis.id, made: Vec::new(), run: laid.run }));
    }
    let new = NewDatum { shape: DatumShape::Axis(laid.def), part: image.part, place: NodePlace::AtBar };
    let made = make_datum(edit, &new, mirrored.facts)?.made;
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

/// A part of a sub-assembly copied - mirrored or cloned: the part it copies, the copy and the node making its body.
#[derive(Clone, Copy)]
pub(super) struct Image {
    /// The part copied.
    pub(super) source: Id<ComponentRec>,
    /// Its copy.
    pub(super) part: Id<ComponentRec>,
    /// The node making the copy's body.
    pub(super) node: Id<Node>,
}

/// How the connectors a sub-assembly carries stand on the copies of its parts.
#[derive(Clone, Copy)]
pub(super) enum Placing<'f> {
    /// Reflected through the mirror, their frames read off the derived geometry.
    Reflected(&'f dyn DerivedFacts),
    /// As they stand on the source: a clone lies as its source does.
    Kept,
}

/// THE CONNECTOR `record` STANDS AS ON THE IMAGE OF ITS PART, its id kept for the caller to give: on the image's
/// part and body, the face or the edge found there by the name it kept ([`on_image`]), placed as `placing` says -
/// reflected through a mirror, or as it stands on the source for a clone. The one rule of a connector copied onto an
/// image, for the mirror of a sub-assembly and the copy kept matching its source ([`super::matched::match_joints`]).
pub(super) fn connector_on_image(
    view: DocView<'_>,
    record: &ConnectorRec,
    image: Image,
    placing: Placing<'_>,
) -> OnImage {
    let kept = || ReflectedPlace { offset: record.offset.clone(), turn: record.turn.clone(), facing: record.facing };
    // the frames of the connector not known yet (a part the last rebuild has not laid): its place is not read now
    let read = match placing {
        Placing::Reflected(facts) if facts.connector_frame(record.id).is_none() => PlaceRead::Unread,
        Placing::Reflected(_) | Placing::Kept => PlaceRead::Read,
    };
    let placed = match placing {
        Placing::Reflected(facts) => reflected_place(view, facts, record, image).unwrap_or_else(kept),
        Placing::Kept => kept(),
    };
    let record = ConnectorRec {
        owner: image.part,
        anchor: on_image(&record.anchor, image.node),
        secondary: match &record.secondary {
            SecondaryAxis::Derived => SecondaryAxis::Derived,
            SecondaryAxis::Along(anchor) => SecondaryAxis::Along(on_image(anchor, image.node)),
        },
        facing: placed.facing,
        offset: placed.offset,
        turn: placed.turn,
        ..record.clone()
    };
    OnImage { record, read }
}

/// What stands and what is asked of it, compared: the record standing in the document and the one a run would write.
pub(super) struct Against<'a, T> {
    /// What stands.
    pub(super) standing: &'a T,
    /// What is asked.
    pub(super) wanted: &'a T,
}

// two references are copied whatever they point at: a derive would ask `T: Copy`
impl<T> Clone for Against<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Against<'_, T> {}

/// A connector laid on the image of its part ([`connector_on_image`]), and whether its place was read.
pub(super) struct OnImage {
    /// The connector on the image.
    pub(super) record: ConnectorRec,
    /// Whether the place it stands at was read from where the source's stands.
    pub(super) read: PlaceRead,
}

/// Whether the place of a connector on an image was read: the frames of the source's connector known, or not yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaceRead {
    /// Read: the connector stands where its place says.
    Read,
    /// Not read now: a connector already standing on the image is left as it stands.
    Unread,
}

/// WHETHER THE CONNECTOR `standing` HOLDS WHAT `wanted` ASKS: every field alike, the numbers of its offset within
/// [`tol::WELD`] and of its turn within [`tol::PARALLEL`] - the numbers the frames of a mirror give round in their last
/// digits, and a run that finds them so writes nothing.
pub(super) fn holds_connector(asked: Against<'_, ConnectorRec>) -> bool {
    let Against { standing, wanted } = asked;
    let close = |a: &Value, b: &Value, within: f64| {
        a == b
            || a.input()
                .plain_number()
                .is_some_and(|x| b.input().plain_number().is_some_and(|y| (x - y).abs() <= within))
    };
    let length = tol::WELD.mm;
    let turn = tol::PARALLEL.to_degrees();
    ConnectorRec { id: standing.id, offset: standing.offset.clone(), turn: standing.turn.clone(), ..wanted.clone() }
        == *standing
        && close(&standing.offset.x, &wanted.offset.x, length)
        && close(&standing.offset.y, &wanted.offset.y, length)
        && close(&standing.offset.z, &wanted.offset.z, length)
        && close(&standing.turn, &wanted.turn, turn)
}

/// The connectors a mate stands on: the walls and the tab of a width; none for a group or a tangency.
pub(super) fn mate_connectors(kind: &MateKind) -> Vec<Id<ConnectorRec>> {
    match kind {
        MateKind::Width(width) => vec![width.first_wall, width.second_wall, width.tab],
        MateKind::Group { .. } | MateKind::Tangent(_) => Vec::new(),
    }
}

/// THE MATE OF `kind` LAID OVER THE IMAGES of its parts: each member on its image, each connector on its copy
/// (`connector`), each surface of a tangency on the image of its part and its body. `None` where a part or a connector
/// has no image. The one rule of a mate copied onto images, for the copy made once and the copy kept matching.
pub(super) fn mate_on_images(
    kind: &MateKind,
    images: &[Image],
    connector: &dyn Fn(Id<ConnectorRec>) -> Option<Id<ConnectorRec>>,
) -> Option<MateKind> {
    Some(match kind {
        MateKind::Group { members } => MateKind::Group {
            members: members.iter().filter_map(|m| image_of(images, *m).map(|image| image.part)).collect(),
        },
        MateKind::Width(width) => MateKind::Width(WidthMate {
            first_wall: connector(width.first_wall)?,
            second_wall: connector(width.second_wall)?,
            tab: connector(width.tab)?,
        }),
        MateKind::Tangent(tangent) => {
            let surface = |side: &TangentSurface| {
                image_of(images, side.owner)
                    .map(|image| TangentSurface { owner: image.part, surface: on_image(&side.surface, image.node) })
            };
            MateKind::Tangent(TangentMate { first: surface(&tangent.first)?, second: surface(&tangent.second)? })
        }
    })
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

/// Whether a mate of `kind` stands wholly over the parts `paired` takes: every member, the part of every connector, the
/// part of every surface of a tangency. The one rule of a mate copied with its parts, for the source of a mirror and of
/// a clone and for the copy matched to its source.
pub(super) fn mate_over(view: DocView<'_>, kind: &MateKind, paired: &dyn Fn(Id<ComponentRec>) -> bool) -> bool {
    let on_paired = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| paired(c.owner));
    match kind {
        MateKind::Group { members } => !members.is_empty() && members.iter().all(|m| paired(*m)),
        MateKind::Width(width) => [width.first_wall, width.second_wall, width.tab].into_iter().all(on_paired),
        MateKind::Tangent(tangent) => paired(tangent.first.owner) && paired(tangent.second.owner),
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

/// One part mirrored: its source and where it stands in the world, the assembly the image goes into and the world frame
/// it is placed in, the plane in the world, and the sub-assembly it was mirrored as a member of with the plane in the
/// frame of that sub-assembly ([`MirrorPartFeature::of`], [`MirrorPartFeature::plane`]).
#[derive(Clone, Copy)]
struct MirroredPart {
    source: Id<ComponentRec>,
    source_world: Placement,
    into: Id<ComponentRec>,
    frame: Placement,
    plane: Plane,
    member: Option<Membership>,
    made: CopiesMade,
}

/// The mirror of a sub-assembly a part is mirrored as a member of: the sub-assembly and the plane in its frame.
#[derive(Clone, Copy)]
struct Membership {
    of: Id<ComponentRec>,
    plane: Plane,
}

/// Makes a new part in `into` whose body is the source's reflected through the plane ([`FeatureKind::MirrorPart`]),
/// standing where the plane puts the image ([`mirror_image`]); the part's own placement is free to move after. Asked
/// for parts of their own ([`CopiesMade::Parts`]), the part is a copy of the source's features reflected at its end
/// ([`apart::part_of_its_own`]).
fn mirror_part(edit: &mut Edit<'_>, facts: &dyn DerivedFacts, mirror: &MirroredPart) -> Result<MadePart, Refusal> {
    let view = edit.view().as_view();
    let image = mirror_image(mirror.source_world, mirror.plane);
    let placement = image.world.then(mirror.frame.inverse());
    let order = next_order(view, mirror.into);
    if mirror.made == CopiesMade::Parts {
        let own = apart::Apart { source: mirror.source, into: mirror.into, normal: image.normal, placement, order };
        return apart::part_of_its_own(edit, facts, own);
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
        kind: FeatureKind::MirrorPart(MirrorPartFeature {
            source: mirror.source,
            normal: image.normal,
            of: mirror.member.map(|member| member.of),
            plane: mirror.member.map(|member| member.plane),
        }),
        part,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    let node = edit.timeline().insert(node, NodePlace::AtBar)?;
    let image = Image { source: mirror.source, part, node };
    Ok(MadePart { image, made: vec![AnyId::Component(part), AnyId::Node(node)] })
}

/// A part made from another - mirrored, linked or apart: its image (the part copied, the copy and the node making the
/// copy's body) and everything made for it, as [`super::clone_part`] answers a clone.
struct MadePart {
    image: Image,
    made: Vec<AnyId>,
}
