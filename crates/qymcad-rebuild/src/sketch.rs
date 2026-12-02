//! A sketch read as building input: where its plane stands in its part, the region each picked contour encloses as a
//! profile wire for the kernel, the chain of curves of a path or a section, and its lone points. The one job owned
//! here is "a sketch as the kernel needs it". A curve is read through the document's one door
//! ([`SketchRec::geometry_curves`], a projected curve as this rebuild laid it); the regions come from THE regions
//! door ([`regions`]) and are matched to the contours the document holds by [`ContourRec::region_in`], the rule the
//! sketch's own contour refresh keeps them by.

use std::borrow::Cow;
use std::collections::BTreeSet;

use qymcad_curve2::arrange::{Region, TaggedCurve, regions};
use qymcad_curve2::wire::{EdgeRole, ProfileWire, encode, encode_curves};
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_doc::{
    AnyId, ArrayAxis, AxisOnBody, BodyAxis, BodyRef, ComponentRec, ContourRec, DocView, EntityKind, EntityRec,
    ExternalSource, FaceRef, FeatureKind, FrameShift, Id, LaidCurves, Node, Placements, Refusal, RefusalPlace,
    RevolveAxis, SketchPlane, SketchRec, TopoRef,
};
use qymcad_kernel_port::{EntityKey, NameId, ProfileFrom, SideSource};
use qymcad_math::{Angle, Frame3, Placement, Plane, SeatRule, tol};
use qymcad_phrase::key;

use crate::ctx::{Ctx, carried, gone, what};
use crate::letters::{LetterEdge, letter_loop, letters_inside};
use crate::pieces::{PieceSources, piece_sources};
use crate::{BodyKey, Found, RebuildRefusal};

/// A frame placed, with the names carried onto others on the way.
pub(crate) struct Placed {
    pub(crate) frame: Frame3,
    pub(crate) found: Vec<Found>,
}

/// The frame a sketch is seated on a face by `rule` ([`Frame3::seated`]), its origin the foot of the part's origin.
fn frame_on(plane: Plane, rule: SeatRule) -> Frame3 {
    Frame3::seated(plane, Angle::ZERO, rule)
}

/// A sketch on a face of another component, designed in context: the component the face lies in, the component the
/// sketch stands in, and where the first stands in the frame of the second by the placements the pass reads (`None`
/// when either cannot be placed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ForeignSeat {
    pub(crate) from: Id<ComponentRec>,
    pub(crate) into: Id<ComponentRec>,
    pub(crate) carry: Option<Placement>,
}

/// THE PLACES OF OTHER PARTS THE SEAT `seat` IS LET READ: the sources of the external references held by its component
/// or one of the assemblies above it. The one reading of a hold, for the checks of a face and an edge read and for the
/// recipe of the node, so a reference removed rebuilds what the checks then refuse.
pub(crate) fn held_sources<'v>(view: DocView<'v>, seat: &ForeignSeat) -> Vec<&'v ExternalSource> {
    let readers = view.components().ancestry(seat.into);
    view.external_refs().iter().filter(|r| readers.contains(&r.consumer)).map(|r| &r.source).collect()
}

/// THE BODY OF ANOTHER COMPONENT a node reads its place on: the body of the face a sketch stands on, the body of the
/// edge the axis of a revolution or of a circular pattern lies along, the body of a face an extrusion, a sweep or a
/// loft takes as a profile or an extrusion runs up to - the first such of another part. `None` for a node that reads
/// no such place, or reads it on a body of its own part.
pub(crate) fn foreign_read(view: DocView<'_>, node: &Node) -> Option<BodyRef> {
    let edge_of = |on: &AxisOnBody| matches!(on.axis, BodyAxis::Edge(_)).then_some(on.body);
    let other_part = |bodies: Vec<BodyRef>| {
        bodies.into_iter().find(|body| view.node(body.node).is_some_and(|maker| maker.part != node.part))
    };
    let body = match &node.kind {
        FeatureKind::Sketch(id) => match &view.sketch(*id)?.plane {
            SketchPlane::Face { body, .. } => Some(*body),
            SketchPlane::World(_) | SketchPlane::Datum(_) => None,
        },
        FeatureKind::Revolve(f) => match &f.axis {
            RevolveAxis::Body(on) => edge_of(on),
            RevolveAxis::Sketch(_) | RevolveAxis::Line(_) | RevolveAxis::Datum(_) => None,
        },
        // a pattern about an edge of the body it copies reads no other place: copying a body of another part is refused
        FeatureKind::CircularArray(f) => match &f.axis {
            ArrayAxis::Body(on) => edge_of(on).filter(|body| *body != f.source),
            ArrayAxis::PartZ | ArrayAxis::Datum(_) => None,
        },
        // the faces an extrusion, a sweep or a loft takes or runs up to: the one list of them ([`qymcad_ops::faces_read`])
        FeatureKind::Prism(_) | FeatureKind::Sweep(_) | FeatureKind::Loft(_) => {
            other_part(qymcad_ops::faces_read(&node.kind).into_iter().map(|face| face.body).collect())
        }
        // a datum of an assembly on a face, an edge or a vertex of a part placed in it ([`qymcad_doc::DatumBody::Of`])
        FeatureKind::Plane(_) | FeatureKind::Point(_) | FeatureKind::Axis(_) => {
            qymcad_doc::DatumRec::held_by(&node.kind).and_then(|datum| datum.read_on(view)).and_then(|read| read.body())
        }
        FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => None,
    }?;
    (view.node(body.node)?.part != node.part).then_some(body)
}

/// The seat of a node that reads its place on a body of another component ([`foreign_read`]), or a sketch of another
/// component ([`foreign_sketch`]): a sketch on a face of another part, an axis along an edge of another part, a
/// profile, a path or a section drawn beside the part, its carry read by `placements`; `None` for every other node.
pub(crate) fn foreign_seat(view: DocView<'_>, node: &Node, placements: &dyn Placements) -> Option<ForeignSeat> {
    let from = match foreign_read(view, node) {
        Some(body) => view.node(body.node)?.part,
        None => foreign_sketch(view, node)?,
    };
    if from == node.part {
        return None;
    }
    let world = |component: Id<ComponentRec>| qymcad_doc::component_world(&view, component, placements).ok();
    let carry = world(from).and_then(|there| world(node.part).map(|here| there.then(here.inverse())));
    Some(ForeignSeat { from, into: node.part, carry })
}

/// THE COMPONENT OF A SKETCH OF ANOTHER COMPONENT a node builds from, the first of them
/// ([`qymcad_doc::foreign_sketches`]): a profile, a path or a section drawn beside the part, in the assembly or in a
/// part next to it. `None` for a node that reads only sketches of its part.
fn foreign_sketch(view: DocView<'_>, node: &Node) -> Option<Id<ComponentRec>> {
    let sketch = qymcad_doc::foreign_sketches(view, node).first().copied()?;
    qymcad_doc::node_holding(view, AnyId::Sketch(sketch)).map(|holder| holder.part)
}

/// THE CARRY OF A SKETCH A NODE BUILDS FROM into the node's own part: none for a sketch of its own part; for a sketch
/// drawn beside it in another component, the carry of the node's seat from that component ([`foreign_seat`]), so the
/// body lands on the sketch wherever the part is moved. The dependency is checked first, as a face read is: the node's
/// component, or one it lies in, must hold an external reference to that sketch ([`seat_carry`]).
///
/// # Errors
///
/// [`RebuildRefusal::ForeignSketchUnheld`] with no reference to the sketch; [`RebuildRefusal::ForeignSketchUnplaced`]
/// when the sketch's component or the node's cannot be placed, or the node reads sketches of two other components.
pub(crate) fn sketch_carry(
    ctx: &Ctx<'_>,
    node: &Node,
    seat: Option<&ForeignSeat>,
    sketch: Id<SketchRec>,
) -> Result<Placement, Refusal> {
    let part = qymcad_doc::node_holding(ctx.view, AnyId::Sketch(sketch))
        .map(|holder| holder.part)
        .ok_or_else(|| gone(AnyId::Sketch(sketch)))?;
    if part == node.part {
        return Ok(Placement::IDENTITY);
    }
    let source = ExternalSource::Sketch { sketch };
    let seat =
        seat.filter(|seat| seat.from == part).ok_or_else(|| seat_refusal(&source, SeatMiss::Unplaced, node.id))?;
    seat_carry(ctx.view, seat, &source).map_err(|miss| seat_refusal(&source, miss, node.id))
}

/// The refusal of a sketch held by `node` that stands on a face of a body whose node is gone from the document: the
/// face went with the node, and the sketch says so in its own words rather than as an input not built. `None` for a
/// sketch on a plane or on a face of a node that stands.
pub(crate) fn face_gone(view: DocView<'_>, node: &Node) -> Option<Refusal> {
    let FeatureKind::Sketch(id) = node.kind else { return None };
    let SketchPlane::Face { body, .. } = &view.sketch(id)?.plane else { return None };
    if view.node(body.node).is_some() {
        return None;
    }
    Some(RebuildRefusal::FaceGone { sketch: id }.at(RefusalPlace::Record(AnyId::Sketch(id))))
}

impl ForeignSeat {
    /// Whether two seats carry a face alike: the same components, and carries that move no point of a unit ball by
    /// more than [`tol::SAME_POINT`].
    pub(crate) fn same_seat(&self, other: &ForeignSeat) -> bool {
        self.from == other.from
            && self.into == other.into
            && match (self.carry, other.carry) {
                (Some(x), Some(y)) => x.same_as(y, tol::SAME_POINT),
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    }
}

/// Why a seat gives no carry for what a node reads on another part ([`seat_carry`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SeatMiss {
    /// No external reference of the node's component to that very geometry.
    Unheld,
    /// One of the two components cannot be placed.
    Unplaced,
}

/// THE CARRY OF GEOMETRY OF ANOTHER PART a node reads through `seat`: the dependency checked first - the node's
/// component, or one it lies in, must hold an external reference to `source` - then the carry of the seat. THE door a
/// sketch on a face of another part, an axis along an edge of one and a face of one taken by a profile all read by.
pub(crate) fn seat_carry(
    view: DocView<'_>,
    seat: &ForeignSeat,
    source: &ExternalSource,
) -> Result<Placement, SeatMiss> {
    if !held_sources(view, seat).contains(&source) {
        return Err(SeatMiss::Unheld);
    }
    seat.carry.ok_or(SeatMiss::Unplaced)
}

/// THE REFUSAL OF A SEAT THAT GIVES NO CARRY of `source` for `node`: the words of an edge for an edge, of a face read
/// for a face or a vertex, of a sketch for a sketch - with no reference held, or with a component that cannot be
/// placed. The one mapping of a [`SeatMiss`] every reader of another part's geometry says.
pub(crate) fn seat_refusal(source: &ExternalSource, miss: SeatMiss, node: Id<Node>) -> Refusal {
    match (source, miss) {
        (ExternalSource::Edge { .. }, SeatMiss::Unheld) => RebuildRefusal::ForeignEdgeUnheld { node }.of_node(node),
        (ExternalSource::Edge { .. }, SeatMiss::Unplaced) => RebuildRefusal::ForeignEdgeUnplaced { node }.of_node(node),
        (ExternalSource::Face { .. } | ExternalSource::Vertex { .. }, SeatMiss::Unheld) => {
            RebuildRefusal::ForeignFaceReadUnheld { node }.of_node(node)
        }
        (ExternalSource::Face { .. } | ExternalSource::Vertex { .. }, SeatMiss::Unplaced) => {
            RebuildRefusal::ForeignFaceReadUnplaced { node }.of_node(node)
        }
        (ExternalSource::Sketch { .. }, SeatMiss::Unheld) => RebuildRefusal::ForeignSketchUnheld { node }.of_node(node),
        (ExternalSource::Sketch { .. }, SeatMiss::Unplaced) => {
            RebuildRefusal::ForeignSketchUnplaced { node }.of_node(node)
        }
    }
}

/// THE CARRY OF A FACE A NODE READS into the node's own part: none for a face of its own part; for a face of another
/// part, read in context ([`foreign_read`]), the carry of the seat ([`seat_carry`]).
///
/// # Errors
///
/// [`RebuildRefusal::ForeignFaceReadUnheld`] with no reference to the face, or a face of a part other than the one the
/// node's seat reads; [`RebuildRefusal::ForeignFaceReadUnplaced`] where either part cannot be placed.
pub(crate) fn face_carry(
    ctx: &Ctx<'_>,
    node: &Node,
    seat: Option<&ForeignSeat>,
    face: &FaceRef,
) -> Result<Placement, Refusal> {
    let maker = ctx.view.node(face.body.node).ok_or_else(|| gone(AnyId::Node(face.body.node)))?;
    if maker.part == node.part {
        return Ok(Placement::IDENTITY);
    }
    let source = ExternalSource::Face { body: face.body, face: face.face.clone() };
    let seat =
        seat.filter(|seat| seat.from == maker.part).ok_or_else(|| seat_refusal(&source, SeatMiss::Unheld, node.id))?;
    seat_carry(ctx.view, seat, &source).map_err(|miss| seat_refusal(&source, miss, node.id))
}

/// The frame of a sketch on a face of another component in the frame of the sketch's own part, the dependency checked
/// first: the sketch's component, or one it lies in, must hold an external reference to that very face. Seated by its
/// rule on the face's plane carried into the part, the origin the foot of the part's origin, as the tool previews it;
/// an X it holds is carried with the face.
fn carried_frame(
    ctx: &Ctx<'_>,
    sketch: &SketchRec,
    seat: &ForeignSeat,
    read: &ForeignFace<'_>,
) -> Result<Frame3, Refusal> {
    let place = RefusalPlace::Record(AnyId::Sketch(sketch.id));
    let source = ExternalSource::Face { body: read.body, face: read.face.clone() };
    let carry = seat_carry(ctx.view, seat, &source).map_err(|miss| match miss {
        SeatMiss::Unheld => RebuildRefusal::ForeignFaceUnheld { sketch: sketch.id }.at(place.clone()),
        SeatMiss::Unplaced => RebuildRefusal::SketchNotPlaced { sketch: sketch.id }.at(place.clone()),
    })?;
    // a held X is in the frame of the face's body: carried with the face, so the sketch turns with that component
    let rule = match sketch.frame.seat {
        SeatRule::HeldX { x } => SeatRule::HeldX { x: carry.rotation.apply_unit(x) },
        other @ (SeatRule::PositiveAxes | SeatRule::FromOutside) => other,
    };
    Ok(frame_on(read.plane.moved(carry), rule))
}

/// The face of another component a sketch reads, as its own part's frame does not yet see it.
struct ForeignFace<'a> {
    body: BodyRef,
    face: &'a TopoRef,
    plane: Plane,
}

/// Where the plane of `sketch` stands in its part, its X and Y the sketch's axes, its origin shifted as the sketch
/// says. A face of another component (`seat`) is resolved on that component's body, where the face lives, and carried
/// into the sketch's part, so the sketch follows the face wherever the face or either component goes; a face lost
/// turns the sketch red with the reference's own reason.
pub(crate) fn sketch_frame(ctx: &Ctx<'_>, sketch: &SketchRec, seat: Option<&ForeignSeat>) -> Result<Placed, Refusal> {
    let mut found = Vec::new();
    let plane = match &sketch.plane {
        SketchPlane::World(base) => base.frame(),
        // seated by the rule of a seat, turned as the datum is turned: the datum's own frame is laid by the default
        // rule from its origin, a sketch on it by the seat's from the foot of the part's origin
        SketchPlane::Datum(plane) => ctx.plane(*plane)?.seat_turned(sketch.frame.seat),
        SketchPlane::Face { body: body_ref, face } => {
            let body = BodyKey::from(*body_ref);
            let one = ctx.resolve_one(face, body, what(key!("rebuild-what-sketch-face")))?;
            found.extend(carried(&one.resolved));
            let plane = ctx.face_plane(body, one.name)?;
            match seat {
                None => frame_on(plane, sketch.frame.seat),
                Some(seat) => carried_frame(ctx, sketch, seat, &ForeignFace { body: *body_ref, face, plane })?,
            }
        }
    };
    Ok(Placed { frame: shifted(plane, sketch.frame.shift), found })
}

/// The frame of a sketch on `plane` - its origin the foot of the part's origin - with its origin moved as `shift` says.
pub(crate) fn shifted(plane: Frame3, shift: FrameShift) -> Frame3 {
    match shift {
        FrameShift::Projected => plane,
        FrameShift::Shifted(by) => Frame3 { origin: plane.lift(by), ..plane },
    }
}

/// The curves of `sketch` this rebuild laid from a body ([`crate::SketchDerived::projected`]): read in place of the
/// stored points of those curves.
fn laid<'a>(ctx: &'a Ctx<'_>, sketch: &SketchRec) -> LaidCurves<'a> {
    LaidCurves::from(ctx.sketches.get(&sketch.id).map(|d| &d.projected))
}

/// The profile of a node: one wire per picked contour on the sketch plane, then one per face of a body taken, the
/// sources of the side faces and what each region is drawn from, in the order the kernel's role recipe reads them: the
/// contours' first, then each face's - its walls after the edges of its outline, its caps after the face.
pub(crate) struct ProfileOf {
    pub(crate) plane: Frame3,
    pub(crate) wires: Vec<ProfileWire>,
    pub(crate) sides: Vec<SideSource>,
    pub(crate) regions: Vec<ProfileFrom>,
}

/// The sketch holding the first of `contours`.
pub(crate) fn sketch_of_contours(ctx: &Ctx<'_>, contours: &[Id<ContourRec>]) -> Result<Id<SketchRec>, Refusal> {
    let first = contours.first().ok_or_else(|| RebuildRefusal::NoContour.at(RefusalPlace::Whole))?;
    ctx.view.sketch_of(AnyId::Contour(*first)).ok_or_else(|| gone(AnyId::Contour(*first)))
}

/// What an edge of a profile is cut from: a curve of the sketch, or a letter of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeFrom {
    /// A curve of the sketch.
    Curve(Id<EntityRec>),
    /// A letter of a text.
    Letter(LetterEdge),
}

/// `contour` with its tags read through `tag`; `None` when the edges, retagged, are refused as a chain (they were one).
fn retagged<T: Copy>(contour: &Contour<T>, tag: impl Fn(T) -> EdgeFrom) -> Option<Contour<EdgeFrom>> {
    let edges = contour.edges().iter().map(|e| TaggedEdge { curve: e.curve.clone(), tag: tag(e.tag) }).collect();
    Contour::new(edges).ok()
}

/// One region of a profile: its outer loop and the loops it leaves out.
struct RegionLoops {
    outer: Contour<EdgeFrom>,
    holes: Vec<Contour<EdgeFrom>>,
}

/// The profile of `contours`, all of one sketch: each the region whose boundary is cut from the contour's curves, or,
/// for the contour of a letter, the loop of the letter; either less the letters lying directly inside it.
pub(crate) fn profile(ctx: &Ctx<'_>, contours: &[Id<ContourRec>]) -> Result<ProfileOf, Refusal> {
    let sketch_id = sketch_of_contours(ctx, contours)?;
    let sketch = ctx.sketch(sketch_id)?;
    let plane = ctx.sketch_frame(sketch_id)?;
    let curves = sketch.geometry_curves(laid(ctx, sketch));
    let arranged = regions(&curves, tol::SKETCH_WELD);
    let mut loops_of: Vec<RegionLoops> = Vec::new();
    let mut sides: Vec<SideSource> = Vec::new();
    let mut keys = Vec::new();
    let regions_of = picked_regions(sketch, contours, &arranged.list);
    let picked = regions_of.iter().flatten();
    let edges = picked.flat_map(|r| core::iter::once(&r.outer).chain(&r.holes)).flat_map(Contour::edges);
    let pieces = piece_sources(&arranged.list, &curves, edges);
    for (place, contour_id) in contours.iter().enumerate() {
        let contour = sketch.contours.get(*contour_id).ok_or_else(|| gone(AnyId::Contour(*contour_id)))?;
        let not_region = || RebuildRefusal::ContourNotRegion { contour: *contour_id }.at(contour_place(*contour_id));
        let mut loops = if let Some(glyph) = contour.glyph {
            RegionLoops {
                outer: retagged(&letter_loop(ctx, sketch, *contour_id, glyph)?, EdgeFrom::Letter)
                    .ok_or_else(not_region)?,
                holes: Vec::new(),
            }
        } else {
            let region = regions_of.get(place).and_then(Option::as_deref).ok_or_else(not_region)?;
            let holes = region.holes.iter().map(|h| retagged(h, EdgeFrom::Curve)).collect::<Option<Vec<_>>>();
            RegionLoops {
                outer: retagged(&region.outer, EdgeFrom::Curve).ok_or_else(not_region)?,
                holes: holes.ok_or_else(not_region)?,
            }
        };
        for child in letters_inside(sketch, *contour_id) {
            let inner = letter_loop(ctx, sketch, child.contour, child.glyph)?;
            loops.holes.push(retagged(&inner, EdgeFrom::Letter).ok_or_else(not_region)?);
        }
        let mut named = region_sides(&loops, &pieces);
        sides.append(&mut named);
        loops_of.push(loops);
        keys.push(ProfileFrom::Sketch(EntityKey::from_bits(contour_id.raw())));
    }
    let ranked = SideRanks::of(&sides);
    let at = core::cell::Cell::new(0usize);
    let role = |_: &TaggedEdge<EdgeFrom>| {
        let face = ranked.face(at.get());
        at.set(at.get() + 1);
        EdgeRole::Named { face }
    };
    let wires = loops_of
        .iter()
        .map(|loops| {
            let holes: Vec<Contour<EdgeFrom>> = loops.holes.iter().map(|h| as_drawn(h, &curves)).collect();
            encode(&as_drawn(&loops.outer, &curves), &holes, &role)
        })
        .collect();
    Ok(ProfileOf { plane, wires, sides: ranked.sides, regions: keys })
}

/// THE PROFILE OF `contours` ([`profile`]) as `node` builds from it: its plane carried into the node's part when the
/// sketch is drawn beside it ([`sketch_carry`]).
///
/// # Errors
///
/// What [`profile`] or [`sketch_carry`] refuses.
pub(crate) fn carried_profile(
    ctx: &Ctx<'_>,
    node: &Node,
    seat: Option<&ForeignSeat>,
    contours: &[Id<ContourRec>],
) -> Result<ProfileOf, Refusal> {
    let mut read = profile(ctx, contours)?;
    let carry = sketch_carry(ctx, node, seat, sketch_of_contours(ctx, contours)?)?;
    read.plane = read.plane.moved(carry);
    Ok(read)
}

/// A profile of contours and faces, with the names its reading carried.
pub(crate) struct ProfileFound {
    pub(crate) profile: ProfileOf,
    pub(crate) found: Vec<Found>,
}

/// THE PROFILE OF CONTOURS AND FACES OF BODIES: the regions of `contours` on their sketch's plane ([`profile`]), then
/// each face of `faces` by its outline - its outer loop less its holes - laid on that plane, or on the face's own plane
/// where no contour is taken. A face not flat, or off the plane of the contours, is refused at `node`. The walls a face
/// makes are named after the edges of its outline and its caps after the face, by their names, so a contour taken or
/// let go before it renames none of them. Reported behaviour: with a contour above the face taken out, the names of
/// the face's walls moved.
pub(crate) fn profile_with_faces(
    ctx: &Ctx<'_>,
    node: &Node,
    contours: &[Id<ContourRec>],
    faces: &[FaceRef],
    seat: Option<&ForeignSeat>,
) -> Result<ProfileFound, Refusal> {
    let id = node.id;
    let mut found = Vec::new();
    let mut profile =
        if contours.is_empty() && !faces.is_empty() { None } else { Some(carried_profile(ctx, node, seat, contours)?) };
    for face in faces {
        let crate::project::FaceEdges { edges, face: named } = crate::project::face_edges(ctx, face.body, &face.face)?;
        found.extend(edges.found.iter().copied());
        // a face of another part read in context is carried into this part, its plane and its edges alike
        let carry = face_carry(ctx, node, seat, face)?;
        let own = ctx.face_plane(edges.body, named)?;
        let plane = own.moved(carry);
        let frame = match &profile {
            Some(held) if held.plane.plane().holds(plane, tol::SKETCH_WELD) => held.plane,
            Some(_) => return Err(RebuildRefusal::FaceOffProfile.of_node(id)),
            // the plane of faces taken with no sketch: any frame of it serves, the rule of a file that holds none
            None => frame_on(plane, SeatRule::PositiveAxes),
        };
        let laid = crate::project::laid_edges(ctx, &edges, frame, carry)?;
        let curves: Vec<TaggedCurve<usize>> =
            laid.iter().enumerate().map(|(k, edge)| TaggedCurve { curve: edge.curve.clone(), tag: k }).collect();
        let arranged = regions(&curves, tol::SKETCH_WELD);
        // the face's own region: the one whose outer loop holds the others (inside a hole lies a region too)
        let whole = arranged
            .list
            .iter()
            .max_by(|a, b| a.outer.signed_area().abs().total_cmp(&b.outer.signed_area().abs()))
            .ok_or_else(|| RebuildRefusal::FaceNoOutline.of_node(id))?;
        let held = profile.get_or_insert_with(|| ProfileOf {
            plane: frame,
            wires: Vec::new(),
            sides: Vec::new(),
            regions: Vec::new(),
        });
        // each edge of the wire is a source of the sides in turn, its wall named after the edge of the face it lies on;
        // the pieces one edge of the face is cut into by the others are numbered along the wire
        let first = held.sides.len();
        let pieces: core::cell::RefCell<Vec<SideSource>> = core::cell::RefCell::new(Vec::new());
        let role = |edge: &TaggedEdge<usize>| {
            let Some(cut_from) = laid.get(edge.tag) else { return EdgeRole::Positional };
            let mut made = pieces.borrow_mut();
            let from = ProfileFrom::Body(NameId::of_edge(&cut_from.name));
            let piece = made.iter().filter(|side| side.from == from).count();
            made.push(SideSource { from, piece: u16::try_from(piece).unwrap_or(u16::MAX), cut_by: None });
            EdgeRole::Named { face: qymcad_value::count32(first + made.len() - 1) }
        };
        let wire = encode(&whole.outer, &whole.holes, &role);
        held.sides.extend(pieces.into_inner());
        held.wires.push(wire);
        held.regions.push(ProfileFrom::Body(named));
    }
    let profile = profile.ok_or_else(|| RebuildRefusal::NoContour.at(RefusalPlace::Whole))?;
    Ok(ProfileFound { profile, found })
}

/// `contour` as the kernel takes it: a loop that is the whole of one curve of the sketch - a curve drawn closed, or
/// one whose ends were drawn on one point - goes as the curve was drawn. The kernel turns a loop that runs the wrong
/// way itself, so a wall two profiles share reaches it as one curve both times. Taken from the arrangement, the block
/// inside such a curve got the curve cut again over its whole range and the ring around it the curve run backwards:
/// on a loop of 690 poles 217 to 234 of the 694 knots differed in the last bits, and on a sample OCCT refused the
/// union of the two as turned inside out. The loop runs the whole curve when it is one edge of the curve's length; a
/// lobe of a curve crossing itself is shorter.
fn as_drawn(contour: &Contour<EdgeFrom>, curves: &[TaggedCurve<Id<EntityRec>>]) -> Contour<EdgeFrom> {
    let [edge] = contour.edges() else { return contour.clone() };
    let EdgeFrom::Curve(entity) = edge.tag else { return contour.clone() };
    let Some(source) = curves.iter().find(|c| c.tag == entity) else { return contour.clone() };
    if (source.curve.length() - edge.curve.length()).abs() > tol::WELD.mm {
        return contour.clone();
    }
    Contour::new(vec![TaggedEdge { curve: source.curve.clone(), tag: edge.tag }]).unwrap_or_else(|_| contour.clone())
}

/// The side sources of a profile in the order the released program named its walls - by the curve they are cut from,
/// the pieces of one curve in running order - and the place each edge of the wires, in the running order of
/// [`region_sides`], has among them.
///
/// The place is the order a merge of two walls of the node goes by: walls left on one plane by collinear curves are one
/// face, and the released program named it after the first of them so ordered. Placed in the running order of the
/// wire, a sample's top wall of five collinear lines took the name of the fourth curve met (11875 over 11852), and
/// four chamfers on its edges found none of their eight edges by name. The pieces of one curve keep the running order:
/// ordered by their piece number, a propeller's wall of two pieces took the other piece's name and 26 of its old names
/// were lost.
struct SideRanks {
    /// The sources, in their order.
    sides: Vec<SideSource>,
    /// The place in `sides` of each source in running order.
    place: Vec<u32>,
}

impl SideRanks {
    /// The ranks of `running`, the sources in running order.
    fn of(running: &[SideSource]) -> SideRanks {
        let mut order: Vec<usize> = (0..running.len()).collect();
        order.sort_by_key(|k| running.get(*k).map(|s| s.from.bits()));
        let mut place = vec![u32::MAX; running.len()];
        for (rank, k) in order.iter().enumerate() {
            if let Some(slot) = place.get_mut(*k) {
                *slot = qymcad_value::count32(rank);
            }
        }
        let sides = order.iter().filter_map(|k| running.get(*k).copied()).collect();
        SideRanks { sides, place }
    }

    /// The place of the source of the edge met `k`th in running order.
    fn face(&self, k: usize) -> u32 {
        self.place.get(k).copied().unwrap_or(u32::MAX)
    }
}

/// The region each of `contours` is, by place: the region its record names ([`ContourRec::region_in`]: cut from
/// exactly the curves of its boundary, the nearest its mark where several are), and where two contours of the pick
/// name one region of a set of curves bounding several - a slot and the area beside it, bounded by the same two lines
/// and two arcs - the later takes the next region of the set not taken, in the order the arrangement lists them. Each
/// contour the released program kept was its own loop; matched by its curves alone, two contours of one set took one
/// region (measured on a sample: an extrusion of eight contours, four pairs of one set each, came out with 192 mm^2
/// of its 285).
fn picked_regions<'r>(
    sketch: &SketchRec,
    contours: &[Id<ContourRec>],
    list: &'r [Region<Id<EntityRec>>],
) -> Vec<Option<Cow<'r, Region<Id<EntityRec>>>>> {
    let curves_of = |r: &Region<Id<EntityRec>>| r.outer.edges().iter().map(|e| e.tag).collect::<BTreeSet<_>>();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    contours
        .iter()
        .map(|c| {
            let contour = sketch.contours.get(*c).filter(|c| c.glyph.is_none())?;
            let named = match contour.region_in(list)? {
                Cow::Borrowed(named) => named,
                cut @ Cow::Owned(_) => return Some(cut),
            };
            let place = list.iter().position(|r| core::ptr::eq(r, named)).filter(|k| !taken.contains(k));
            let wanted = curves_of(named);
            let at = place
                .map(|k| (k, named))
                .or_else(|| list.iter().enumerate().find(|(k, r)| !taken.contains(k) && curves_of(r) == wanted));
            match at {
                Some((k, region)) => {
                    taken.insert(k);
                    Some(Cow::Borrowed(region))
                }
                None => Some(Cow::Borrowed(named)),
            }
        })
        .collect()
}

/// The side sources of one region, outer loop first, in the order the wire runs its edges: a piece of a curve by the
/// rule of the pieces ([`piece_sources`]), an edge of a letter after its text and its place among the text's curves.
fn region_sides(loops: &RegionLoops, pieces: &PieceSources) -> Vec<SideSource> {
    let mut out: Vec<SideSource> = Vec::new();
    for contour in core::iter::once(&loops.outer).chain(&loops.holes) {
        for edge in contour.edges() {
            out.push(match edge.tag {
                EdgeFrom::Letter(letter) => {
                    let piece = u16::try_from(letter.place).unwrap_or(u16::MAX);
                    SideSource { from: ProfileFrom::Sketch(letter.key()), piece, cut_by: None }
                }
                EdgeFrom::Curve(entity) => pieces.of(entity, edge),
            });
        }
    }
    out
}

/// Where a refusal about a contour is placed.
fn contour_place(contour: Id<ContourRec>) -> RefusalPlace {
    RefusalPlace::Record(AnyId::Contour(contour))
}

/// The curves of a contour end to end, as a path or a section: its outline by the document's door
/// ([`SketchRec::contour_outline`]), the outer loop of its region when it closes, the chain of its curves when it is
/// open, so a section is the very loop the view draws.
pub(crate) fn chain(ctx: &Ctx<'_>, contour_id: Id<ContourRec>) -> Result<ChainOf, Refusal> {
    let sketch_id = ctx.view.sketch_of(AnyId::Contour(contour_id)).ok_or_else(|| gone(AnyId::Contour(contour_id)))?;
    let sketch = ctx.sketch(sketch_id)?;
    let plane = ctx.sketch_frame(sketch_id)?;
    let contour = sketch.contours.get(contour_id).ok_or_else(|| gone(AnyId::Contour(contour_id)))?;
    if let Some(glyph) = contour.glyph {
        let letter = letter_loop(ctx, sketch, contour_id, glyph)?;
        let wire = encode_curves(&letter.edges().iter().map(|e| e.curve.clone()).collect::<Vec<Curve>>());
        return Ok(ChainOf { plane, wire });
    }
    let refused = || RebuildRefusal::ContourNotChain { contour: contour_id }.at(contour_place(contour_id));
    let one = sketch.contour_outline(contour, laid(ctx, sketch)).ok_or_else(refused)?;
    let wire = encode_curves(&one.edges().iter().map(|e| e.curve.clone()).collect::<Vec<Curve>>());
    Ok(ChainOf { plane, wire })
}

/// The first section of a loft: its chain as [`chain`] reads it, each curve of its outline a side named after the
/// curve (a curve cut into several edges by its neighbours, each piece after the curve crossing it at its start), as
/// the walls of a prism are. The faces between the sections are named after these sides, as the released program
/// named them (measured on the cooler example: named by their place in the wire, a blend found none of its 22 edges);
/// a contour of a letter keeps its edges positional.
pub(crate) fn named_section(ctx: &Ctx<'_>, contour_id: Id<ContourRec>) -> Result<NamedSection, Refusal> {
    let sketch_id = ctx.view.sketch_of(AnyId::Contour(contour_id)).ok_or_else(|| gone(AnyId::Contour(contour_id)))?;
    let sketch = ctx.sketch(sketch_id)?;
    let contour = sketch.contours.get(contour_id).ok_or_else(|| gone(AnyId::Contour(contour_id)))?;
    if contour.glyph.is_some() {
        return Ok(NamedSection { chain: chain(ctx, contour_id)?, sides: Vec::new() });
    }
    let plane = ctx.sketch_frame(sketch_id)?;
    let refused = || RebuildRefusal::ContourNotChain { contour: contour_id }.at(contour_place(contour_id));
    let one = sketch.contour_outline(contour, laid(ctx, sketch)).ok_or_else(refused)?;
    let outer = retagged(&one, EdgeFrom::Curve).ok_or_else(refused)?;
    let curves = sketch.geometry_curves(laid(ctx, sketch));
    let arranged = regions(&curves, tol::SKETCH_WELD);
    let pieces = piece_sources(&arranged.list, &curves, one.edges().iter());
    let loops = RegionLoops { outer, holes: Vec::new() };
    let sides = region_sides(&loops, &pieces);
    let at = core::cell::Cell::new(0_usize);
    let role = |_: &TaggedEdge<EdgeFrom>| {
        let face = qymcad_value::count32(at.get());
        at.set(at.get() + 1);
        EdgeRole::Named { face }
    };
    let wire = encode(&loops.outer, &[], &role);
    Ok(NamedSection { chain: ChainOf { plane, wire }, sides })
}

/// The first section of a loft with the sides its edges name.
pub(crate) struct NamedSection {
    pub(crate) chain: ChainOf,
    pub(crate) sides: Vec<SideSource>,
}

/// A chain of curves of a contour on its plane.
pub(crate) struct ChainOf {
    pub(crate) plane: Frame3,
    pub(crate) wire: ProfileWire,
}

/// The ends of a line of the sketch, lifted onto its plane.
pub(crate) fn line_ends(sketch: &SketchRec, line: Id<EntityRec>) -> Result<Segment2, Refusal> {
    let place = RefusalPlace::Record(AnyId::Entity(line));
    let entity = sketch.entities.get(line).ok_or_else(|| gone(AnyId::Entity(line)))?;
    match &entity.kind {
        EntityKind::Line(points) => {
            sketch.segment(*points).ok_or_else(|| RebuildRefusal::CurveUnreadable { entity: line }.at(place))
        }
        EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
            Err(RebuildRefusal::CurveUnreadable { entity: line }.at(place))
        }
    }
}
