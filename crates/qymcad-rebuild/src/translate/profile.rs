//! The translators of the nodes that make a solid from a profile or from numbers: prism, revolve, sweep, loft and the
//! primitives.

use qymcad_curve2::polygon::{RegularCorner, RegularRing};
use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{
    Axis2, Crossing as DocCrossing, Extent, FaceRef, FeatureField, Id, LayerWalls as DocLayerWalls, LoftFeature,
    LoftResult as DocLoftResult, LoftSection, LoftWalls as DocLoftWalls, Node, PrimitiveFeature,
    PrimitiveShape as DocShape, PrismFeature, Refusal, RevolveAxis, RevolveFeature, Sides, SweepFeature,
    SweepPath as DocSweepPath, Way as DocWay,
};
use qymcad_kernel_port::{
    BlockSize, Combine, Crossing, FaceOn, FacesOn, LayerWalls, LoftAsk, LoftResult, LoftWalls, PlacedWire,
    PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles, RevolveAsk, RevolveTurn, RoleSources, SideSource,
    SweepAsk, SweepPath, ToolEnds, ToolSpan, UpToWay, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Vec3};
use qymcad_ops::{PlateAsk, plate_contours};
use qymcad_phrase::key;

use super::{Asked, meets};
use crate::axis::node_axis;
use crate::ctx::{Ctx, carried, what};
use crate::sketch::{
    ForeignSeat, LettersInside, ProfileFound, carried_profile, chain, named_section, profile, profile_with_faces,
    sketch_carry, sketch_of_contours,
};
use crate::{BodyKey, Found, RebuildRefusal};

/// The way a one-sided extent grows from the plane.
fn way_of(sides: Sides) -> Way {
    match sides {
        Sides::AlongNormal => Way::Forward,
        Sides::AgainstNormal => Way::Backward,
    }
}

/// The way a tool up to a face or a plane runs: toward it while no side is set, else the side set.
fn up_to_way(side: Option<Sides>) -> UpToWay {
    match side {
        None => UpToWay::Toward,
        Some(Sides::AlongNormal) => UpToWay::Forward,
        Some(Sides::AgainstNormal) => UpToWay::Backward,
    }
}

/// A prism: the regions pushed along the normal of their plane. A face of another part read in context (`seat`) is
/// carried into this part: as a profile, and as the face it runs up to, which goes as its plane.
pub(super) fn prism(
    ctx: &Ctx<'_>,
    record: &Node,
    f: &PrismFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let node = record.id;
    let ProfileFound { profile, mut found, notes } = profile_with_faces(ctx, record, &f.profiles, &f.faces, seat)?;
    let meets = meets(ctx, node, f.combine)?;
    let one_sided_cut = meets.combine == Combine::Cut && matches!(f.extent, Extent::Length { .. });
    let ends = if one_sided_cut { ToolEnds::OneSidedCut } else { ToolEnds::Kept };
    let reach = outward_when_added(reach(&PrismOn { ctx, record, seat }, &f.extent, ends, &mut found)?, meets.combine);
    let work = Work::Prism(PrismAsk {
        profiles: Profiles { plane: profile.plane, regions: profile.wires },
        reach,
        combine: meets.combine,
    });
    Ok(Asked::on(meets.source, work)
        .named(RoleSources::Profile { sides: profile.sides, regions: profile.regions })
        .found(found)
        .noted(notes)
        .parting_by(&meets))
}

/// The plate `asked`: the contours of it, whole under the letters of a text, pushed against the normal of their plane.
pub(super) fn plate(ctx: &Ctx<'_>, asked: PlateAsk) -> Result<Asked, Refusal> {
    let PlateAsk { sketch, thickness } = asked;
    let contours = plate_contours(ctx.sketch(sketch)?).outlines;
    let read = profile(ctx, &contours, LettersInside::Whole)?;
    let span = ToolSpan { start: Length::mm(-thickness.mm), length: thickness, ends: ToolEnds::Kept };
    let work = Work::Prism(PrismAsk {
        profiles: Profiles { plane: read.plane, regions: read.wires },
        reach: PrismReach::Span(span),
        combine: Combine::NewBody,
    });
    Ok(Asked::on(None, work).named(RoleSources::Profile { sides: read.sides, regions: read.regions }))
}

/// Where a prism reads its extent: the context, its node, and the face of another part it is seated on.
struct PrismOn<'r, 'c> {
    ctx: &'r Ctx<'c>,
    record: &'r Node,
    seat: Option<&'r ForeignSeat>,
}

/// The face a prism runs up to, as its extent names it.
#[derive(Clone, Copy)]
struct UpToFace<'e> {
    body: qymcad_doc::BodyRef,
    face: &'e qymcad_doc::TopoRef,
    side: Option<Sides>,
    crossing: DocCrossing,
}

/// How far a prism reaches by its extent, the names read on the way added to `found`.
fn reach(on: &PrismOn<'_, '_>, extent: &Extent, ends: ToolEnds, found: &mut Vec<Found>) -> Result<PrismReach, Refusal> {
    let node = on.record.id;
    Ok(match extent {
        // the sign of a length is its side: along the normal of the sketch plane when positive
        Extent::Length { .. } => {
            let d = on.ctx.number(node, FeatureField::Distance)?;
            PrismReach::Span(ToolSpan { start: Length::mm(d.min(0.0)), length: Length::mm(d.abs()), ends })
        }
        Extent::Symmetric { .. } => {
            let d = on.ctx.number(node, FeatureField::Distance)?.abs();
            PrismReach::Span(ToolSpan { start: Length::mm(-d * 0.5), length: Length::mm(d), ends })
        }
        // the first along the normal by its sign, the second on the other side of the plane from it
        Extent::TwoSides { .. } => {
            let first = on.ctx.number(node, FeatureField::Distance)?;
            let second = on.ctx.number(node, FeatureField::SecondDistance)?;
            let start = if first < 0.0 { first } else { -second };
            PrismReach::Span(ToolSpan { start: Length::mm(start), length: Length::mm(first.abs() + second), ends })
        }
        Extent::ThroughAll { side } => PrismReach::ThroughAll { way: way_of(*side) },
        Extent::ThroughAllBothSides => PrismReach::ThroughAll { way: Way::BothWays },
        // a face of the body worked on, of another body of the part or of a sheet, as the face's own body names it
        Extent::ToFace { body, face, side, crossing } => {
            up_to_face(on, UpToFace { body: *body, face, side: *side, crossing: *crossing }, found)?
        }
        Extent::AlongFace { body, face, depth: _, walls } => {
            let depth = Length::mm(on.ctx.number(node, FeatureField::Distance)?);
            let met = face_met(on, *body, face, found)?;
            let walls = match walls {
                DocLayerWalls::Straight => LayerWalls::Straight,
                DocLayerWalls::NormalToFace => LayerWalls::NormalToFace,
            };
            PrismReach::AlongFace { face: met.face, carry: met.carry, depth, walls }
        }
        Extent::ToPlane { plane, side } => {
            // a face picked is an up-to-face of its own body, never a plane read here
            let face_plane = || Err(RebuildRefusal::NoPartBody.of_node(node));
            let read = super::surface::feature_plane(on.ctx, plane, face_plane)?;
            found.extend(read.found);
            PrismReach::UpToPlane { start: Length::mm(0.0), plane: read.plane, way: up_to_way(*side) }
        }
    })
}

/// The reach up to a face, met where [`face_met`] says.
fn up_to_face(on: &PrismOn<'_, '_>, to: UpToFace<'_>, found: &mut Vec<Found>) -> Result<PrismReach, Refusal> {
    let UpToFace { body, face, side, crossing } = to;
    let met = faces_met(on, body, face, found)?;
    let crossing = match crossing {
        DocCrossing::First => Crossing::First,
        DocCrossing::Last => Crossing::Last,
    };
    Ok(PrismReach::UpToFace {
        start: Length::mm(0.0),
        faces: met.faces,
        carry: met.carry,
        way: up_to_way(side),
        crossing,
    })
}

/// The faces a prism ends on, of one body, held, and where their body stands in the prism's part.
struct FacesMet {
    faces: FacesOn,
    carry: Placement,
}

/// THE FACES A PRISM ENDS ON, AS THE KERNEL MEETS THEM: every face the reference names on its body, carried as
/// [`face_met`] carries one - each region of the prism ends on the one its run meets.
fn faces_met(
    on: &PrismOn<'_, '_>,
    body: qymcad_doc::BodyRef,
    face: &qymcad_doc::TopoRef,
    found: &mut Vec<Found>,
) -> Result<FacesMet, Refusal> {
    let PrismOn { ctx, record, seat } = *on;
    let carry = crate::sketch::face_carry(ctx, record, seat, &FaceRef { body, face: face.clone() })?;
    let body = BodyKey::from(body);
    let read = ctx.resolve(face, body, what(key!("rebuild-what-up-to-face")))?;
    found.extend(carried(&read));
    Ok(FacesMet { faces: FacesOn { body: ctx.held(body)?, faces: read.names }, carry })
}

/// A face a prism ends on or follows, held, and where its body stands in the prism's part.
struct FaceMet {
    face: FaceOn,
    carry: Placement,
}

/// A FACE A PRISM ENDS ON OR FOLLOWS, AS THE KERNEL MEETS IT: a face of this part on its body; a face of another part
/// on the body of that part, carried to where the part stands here - flat or curved alike. The names read on the way
/// are added to `found`.
fn face_met(
    on: &PrismOn<'_, '_>,
    body: qymcad_doc::BodyRef,
    face: &qymcad_doc::TopoRef,
    found: &mut Vec<Found>,
) -> Result<FaceMet, Refusal> {
    // the faces met ([`faces_met`]), the reference asking for one face, as [`crate::resolve::resolve_one`] asks
    let one = qymcad_doc::TopoRef { query: face.query.clone(), expect: qymcad_doc::Cardinality::One };
    let FacesMet { faces, carry } = faces_met(on, body, &one, found)?;
    let name = crate::resolve::the_one(&faces.faces, what(key!("rebuild-what-up-to-face")))
        .map_err(|fault| crate::ctx::ref_refusal(fault, body.node))?;
    Ok(FaceMet { face: FaceOn { body: faces.body, face: name }, carry })
}

/// The turn of a revolve as the kernel reads it: to one side the way the sign of the angle says, or half each way.
fn turn_of(angle: Angle, way: DocWay) -> RevolveTurn {
    let size = Angle::radians(angle.to_radians().abs());
    match way {
        DocWay::OneWay if angle.to_radians() < 0.0 => RevolveTurn { angle: size, way: Way::Backward },
        DocWay::OneWay => RevolveTurn { angle: size, way: Way::Forward },
        DocWay::BothWays => RevolveTurn { angle: size, way: Way::BothWays },
    }
}

/// A revolve: the regions turned about an axis in their plane.
pub(super) fn revolve(
    ctx: &Ctx<'_>,
    node: Id<Node>,
    f: &RevolveFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let record = ctx.view.node(node).ok_or_else(|| crate::ctx::gone(qymcad_doc::AnyId::Node(node)))?;
    let ProfileFound { profile, mut found, notes } = profile_with_faces(ctx, record, &f.profiles, &f.faces, seat)?;
    let meets = meets(ctx, node, f.combine)?;
    let plane = profile.plane;
    let axis = match &f.axis {
        RevolveAxis::Sketch(Axis2::X) => AxisLine { origin: plane.origin, direction: plane.x },
        RevolveAxis::Sketch(Axis2::Y) => AxisLine { origin: plane.origin, direction: plane.y },
        RevolveAxis::Line(line) => {
            let line = *line;
            // the line in its own sketch, laid by that sketch's frame: the regions may be of several sketches of one
            // plane, the line of any of them
            let first = sketch_of_contours(ctx, &f.profiles)?;
            let own = ctx.view.sketch_of(qymcad_doc::AnyId::Entity(line)).unwrap_or(first);
            let frame = if own == first { plane } else { ctx.sketch_frame(own)? };
            crate::sketch::line_axis(ctx.sketch(own)?, frame, line, qymcad_doc::AnyId::Node(node))?
        }
        RevolveAxis::Datum(axis) => ctx.axis(*axis)?,
        RevolveAxis::Body(on) => {
            let read = node_axis(ctx, on, node, seat)?;
            found.extend(read.found);
            read.line
        }
    };
    let turn = turn_of(ctx.angle(node, FeatureField::Angle)?, f.turn.way);
    let work = Work::Revolve(RevolveAsk {
        profiles: Profiles { plane, regions: profile.wires },
        axis,
        turn,
        combine: meets.combine,
    });
    Ok(Asked::on(meets.source, work)
        .named(RoleSources::Profile { sides: profile.sides, regions: profile.regions })
        .parting_by(&meets)
        .found(found)
        .noted(notes))
}

/// A sweep: the regions carried along a path of a sketch or of edges; a face of another part read in context (`seat`)
/// carried into this part.
pub(super) fn sweep(
    ctx: &Ctx<'_>,
    record: &Node,
    f: &SweepFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let node = record.id;
    let ProfileFound { profile, mut found, notes } = profile_with_faces(ctx, record, &f.profiles, &f.faces, seat)?;
    let meets = meets(ctx, node, f.combine)?;
    let path = path_read(ctx, record, seat, &f.path, &mut found)?;
    let work = Work::Sweep(SweepAsk {
        profiles: Profiles { plane: profile.plane, regions: profile.wires },
        path,
        combine: meets.combine,
    });
    Ok(Asked::on(meets.source, work)
        .named(RoleSources::Profile { sides: profile.sides, regions: profile.regions })
        .found(found)
        .noted(notes)
        .parting_by(&meets))
}

/// THE PATH A SWEEP OR A LOFT RUNS ALONG, as the kernel reads it: a contour of a path sketch laid where its sketch
/// stands (carried from another part read in context, `seat`), or edges of a body by their names, the names read on
/// the way added to `found`.
fn path_read(
    ctx: &Ctx<'_>,
    record: &Node,
    seat: Option<&ForeignSeat>,
    path: &DocSweepPath,
    found: &mut Vec<Found>,
) -> Result<SweepPath, Refusal> {
    Ok(match path {
        DocSweepPath::Contour(contour) => {
            let run = chain(ctx, *contour)?;
            let carry = sketch_carry(ctx, record, seat, sketch_of_contours(ctx, core::slice::from_ref(contour))?)?;
            SweepPath::Sketch { path: PlacedWire { plane: run.plane.moved(carry), wire: run.wire } }
        }
        DocSweepPath::Edges(edges) => {
            let body = BodyKey::from(edges.body);
            let resolved = ctx.resolve(&edges.edges, body, what(key!("rebuild-what-path-edges")))?;
            found.extend(carried(&resolved));
            SweepPath::Edges { body: ctx.held(body)?, edges: resolved.names }
        }
    })
}

/// A loft through ordered sections, each a contour of its own sketch or a flat face of a body laid on its own plane
/// ([`profile_with_faces`]). A solid's section is read as an extrusion reads its region ([`profile`]):
/// its outline and its holes, which the kernel lofts through, each hole to the nearest hole of the next section, one
/// with none to run to closed to a point on it; a surface's section is the chain of its outline ([`chain`]). A path
/// given, the sections run along it ([`path_read`]). The walls are named after the edges of the first section: a
/// contour's curves, a face's own edges (as an extrusion of a face names its walls). A face of another part read in
/// context (`seat`) is carried into this part.
pub(super) fn loft(
    ctx: &Ctx<'_>,
    record: &Node,
    f: &LoftFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let node = record.id;
    let order = f.in_order();
    let mut sections = Vec::with_capacity(order.len());
    let mut sides = Vec::new();
    let mut found = Vec::new();
    let on = LoftOn { ctx, record, seat, result: &f.result };
    for (place, section) in order.into_iter().enumerate() {
        let read = loft_section(&on, place, section)?;
        // the walls are named after the edges of the first section
        if place == 0 {
            sides = read.sides;
        }
        found.extend(read.found);
        sections.push(read.wire);
    }
    let path = f.path.as_ref().map(|path| path_read(ctx, record, seat, path, &mut found)).transpose()?;
    let named = RoleSources::Profile { sides, regions: Vec::new() };
    let walls = match f.walls {
        DocLoftWalls::Smooth => LoftWalls::Smooth,
        DocLoftWalls::Ruled => LoftWalls::Ruled,
    };
    Ok(match f.result {
        DocLoftResult::Solid(combine) => {
            let meets = meets(ctx, node, combine)?;
            let result = LoftResult::Solid { combine: meets.combine };
            Asked::on(meets.source, Work::Loft(LoftAsk { sections, walls, result, path }))
                .named(named)
                .found(found)
                .parting_by(&meets)
        }
        DocLoftResult::Surface => {
            Asked::on(None, Work::Loft(LoftAsk { sections, walls, result: LoftResult::Surface, path }))
                .named(named)
                .found(found)
        }
    })
}

/// Where the sections of a loft are read: the context, the node, its seat, and what it makes.
struct LoftOn<'r, 'c> {
    ctx: &'r Ctx<'c>,
    record: &'r Node,
    seat: Option<&'r ForeignSeat>,
    result: &'r DocLoftResult,
}

/// One section of a loft as read: its wire on its plane, the sides its edges name, the names found on the way.
struct SectionRead {
    wire: PlacedWire,
    sides: Vec<SideSource>,
    found: Vec<Found>,
}

/// THE SECTION `section` OF A LOFT, the `place`-th: a contour of a solid read as an extrusion reads its region, holes
/// too ([`carried_profile`]); a contour of a surface by its chain, the first named after its curves
/// ([`named_section`]); a face by its outline ([`profile_with_faces`]). A sketch drawn beside the part is carried into
/// it ([`sketch_carry`]).
fn loft_section(on: &LoftOn<'_, '_>, place: usize, section: LoftSection) -> Result<SectionRead, Refusal> {
    let LoftOn { ctx, record, seat, result } = *on;
    let node = record.id;
    let outline =
        |wires: Vec<ProfileWire>| wires.into_iter().next().ok_or_else(|| RebuildRefusal::FaceNoOutline.of_node(node));
    match section {
        LoftSection::Contour(contour) if matches!(result, DocLoftResult::Solid(_)) => {
            let read = carried_profile(ctx, record, seat, core::slice::from_ref(&contour))?;
            let wire = PlacedWire { plane: read.plane, wire: outline(read.wires)? };
            Ok(SectionRead { wire, sides: read.sides, found: Vec::new() })
        }
        LoftSection::Contour(contour) => {
            let named = if place == 0 { Some(named_section(ctx, contour)?) } else { None };
            let sides = named.as_ref().map(|first| first.sides.clone()).unwrap_or_default();
            let run = match named {
                Some(first) => first.chain,
                None => chain(ctx, contour)?,
            };
            let carry = sketch_carry(ctx, record, seat, sketch_of_contours(ctx, core::slice::from_ref(&contour))?)?;
            let wire = PlacedWire { plane: run.plane.moved(carry), wire: run.wire };
            Ok(SectionRead { wire, sides, found: Vec::new() })
        }
        LoftSection::Face(face) => {
            let laid = profile_with_faces(ctx, record, &[], core::slice::from_ref(&face), seat)?;
            // a face's walls are named by its own edges, as an extrusion of a face names them: its outline walked
            // otherwise upstream renames none
            let wire = PlacedWire { plane: laid.profile.plane, wire: outline(laid.profile.wires)? };
            Ok(SectionRead { wire, sides: laid.profile.sides, found: laid.found })
        }
    }
}

/// The corners of a regular polygon of `sides` sides about the origin, a corner on +X ([`RegularRing::corner`]).
fn polygon(radius: f64, sides: u32) -> Vec<Curve> {
    let laid = usize::try_from(sides).unwrap_or(usize::MAX);
    let count = laid.max(1);
    let ring = RegularRing { middle: Point2::ORIGIN, radius, first: 0.0 };
    let corner = |index: usize| ring.corner(RegularCorner { index, sides: count });
    (0..laid).map(|k| Curve::Line(Segment2 { from: corner(k), to: corner((k + 1) % count) })).collect()
}

/// A primitive placed in the part, combined with the body of the part.
pub(super) fn primitive(ctx: &Ctx<'_>, node: Id<Node>, f: &PrimitiveFeature) -> Result<Asked, Refusal> {
    let meets = meets(ctx, node, f.combine)?;
    let len = |field: FeatureField| ctx.length(node, field);
    let shape = match &f.shape {
        DocShape::Box { .. } => {
            let size =
                BlockSize { x: len(FeatureField::Width)?, y: len(FeatureField::Depth)?, z: len(FeatureField::Height)? };
            let centred = Placement::shift(Vec3 { x: -size.x.mm * 0.5, y: -size.y.mm * 0.5, z: 0.0 });
            let work = Work::Primitive(PrimitiveAsk {
                shape: PrimitiveShape::Block { size },
                placement: centred.then(f.placement),
                combine: meets.combine,
            });
            return Ok(Asked::on(meets.source, work).parting_by(&meets));
        }
        DocShape::Cylinder { .. } => {
            PrimitiveShape::Cylinder { radius: len(FeatureField::Radius)?, height: len(FeatureField::Height)? }
        }
        DocShape::Sphere { .. } => PrimitiveShape::Sphere { radius: len(FeatureField::Radius)? },
        DocShape::Cone { .. } => PrimitiveShape::Cone {
            bottom: len(FeatureField::Radius)?,
            top: len(FeatureField::SecondRadius)?,
            height: len(FeatureField::Height)?,
        },
        DocShape::Torus { .. } => {
            PrimitiveShape::Torus { ring: len(FeatureField::Radius)?, tube: len(FeatureField::SecondRadius)? }
        }
        DocShape::Prism { .. } => {
            let sides = ctx.count(node, FeatureField::Sides)?;
            let wire = encode_curves(&polygon(len(FeatureField::Radius)?.mm, sides));
            let at = f.placement;
            let plane = Frame3 {
                origin: at.point(qymcad_math::Point3::ORIGIN),
                x: at.rotation.apply_unit(qymcad_math::Unit3::X),
                y: at.rotation.apply_unit(qymcad_math::Unit3::Y),
            };
            let work = Work::Prism(PrismAsk {
                profiles: Profiles { plane, regions: vec![wire] },
                reach: PrismReach::Span(ToolSpan {
                    start: Length::mm(0.0),
                    length: len(FeatureField::Height)?,
                    ends: ToolEnds::Kept,
                }),
                combine: meets.combine,
            });
            return Ok(Asked::on(meets.source, work).parting_by(&meets));
        }
    };
    let work = Work::Primitive(PrimitiveAsk { shape, placement: f.placement, combine: meets.combine });
    Ok(Asked::on(meets.source, work).parting_by(&meets))
}

/// THE LAYER ALONG A FACE ADDED STANDS OVER THE FACE BY A POSITIVE DEPTH: the kernel lays a positive depth into the
/// material the face bounds, which is what a cut, an intersection and a new body take; an addition into material
/// already there adds nothing, so its depth is turned to stand outside. A positive number then adds and cuts alike, a
/// negative one goes the other side. Reported behaviour: along a face, adding material asked -10 and a cut 10.
fn outward_when_added(reach: PrismReach, combine: Combine) -> PrismReach {
    if let PrismReach::AlongFace { face, carry, depth, walls } = &reach
        && combine == Combine::Add
    {
        return PrismReach::AlongFace { face: *face, carry: *carry, depth: Length::mm(-depth.mm), walls: *walls };
    }
    reach
}
