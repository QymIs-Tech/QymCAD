//! The translators of the nodes that change a body in place: fillet, chamfer, shell, draft, hole, push
//! and remove a face, thicken.

use qymcad_doc::{
    ChamferFeature, ChamferReference, ChamferSize as DocChamferSize, DraftFeature, EdgeReach, EdgeSlot, FaceOfPair,
    FeatureField, FilletBy, FilletCorner as DocFilletCorner, FilletFeature, FilletLegs,
    FilletSection as DocFilletSection, FilletTransition, HoleFeature, HolePlace, HoleShape, Id, LegOrder, Node,
    PointSlot, Pull, PushFaceFeature, RefFault, Refusal, RemoveFaceFeature, ShellFeature, ShellSide as DocShellSide,
    ThickenFeature, ThickenJoin, TopoRef, VertexSlot,
};
use qymcad_kernel_port::{
    BlendOverflow, ChamferAsk, ChamferSize, DraftAsk, EdgeChamfer, EdgeChoice, EdgeRadius, EdgeSpan, FilletAsk,
    FilletCorner, FilletPartial, FilletRadius, FilletSection, HoleAsk, HoleDepth, HoleSite, HoleTool, KernelRefusal,
    NameId, OpKind, PickedBy, PickedEdge, PlateJoin, PushAsk, RadiusAlong, RadiusAt, RadiusTransition, Recess,
    ReferenceFace, RefusalReason, RoleSources, ShellAsk, ShellSide, SiteName, ThickenAsk, Work,
};
use qymcad_math::{Angle, Box2, Frame3, Length, Plane, tol};
use qymcad_phrase::key;

use super::Asked;
use super::surface::{FacesOf, on_face_set};
use crate::ctx::{Ctx, carried, kernel_refusal, ref_refusal, what};
use crate::resolve::Resolved;
use crate::{BodyKey, Found, FoundBy, RebuildRefusal};

/// The picks of a blend for its role recipe: each live edge with its place in the pick, from 1 as the port says and as
/// the released program counted it (a surface of the first edge picked is `Blend` of place 1 in a document it saved),
/// and how it was found this time. A described set of edges (every edge of a face) names its surfaces after the node
/// alone.
fn blend_roles(edges: &TopoRef, resolved: &Resolved) -> RoleSources {
    if !edges.query.is_pick_list() {
        return RoleSources::NodeOnly;
    }
    let picked = resolved
        .names
        .iter()
        .enumerate()
        .map(|(place, live)| PickedEdge {
            live: *live,
            place: u16::try_from(place.saturating_add(1)).unwrap_or(u16::MAX),
            by: if resolved.found.iter().any(|f: &Found| f.now == *live && f.by != FoundBy::Place) {
                PickedBy::Translation
            } else {
                PickedBy::Name
            },
        })
        .collect();
    RoleSources::Blend { picked }
}

/// A fillet: the edges rounded at one radius, a radius per edge, or a radius varying along them.
pub(super) fn fillet(ctx: &Ctx<'_>, node: Id<Node>, f: &FilletFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let resolved = ctx.resolve(&f.edges, body, what(key!("rebuild-what-fillet-edges")))?;
    let mut found = carried(&resolved);
    let laid = legs_of(ctx, Rounded { node, body, fillet: f, edges: &resolved.names }, &mut found)?;
    let roles = blend_roles(&f.edges, &resolved);
    let ends = super::counted::TurnedOn {
        body,
        counted: &f.counted_from,
        edges: &resolved.names,
        what: key!("rebuild-what-fillet-edges"),
    };
    let work = Work::Fillet(super::counted::turned(ctx, ends, &mut found).laid(FilletAsk {
        spans: own_spans(
            ctx,
            SpanOf {
                node,
                body,
                partial: &f.partial,
                own: &f.edge_spans,
                edges: &resolved.names,
                what: key!("rebuild-what-fillet-edges"),
            },
            &mut found,
        )?,
        partial: partial_of(ctx, node, &f.partial)?,
        overflow: overflow_of(f.overflow),
        edges: EdgeChoice::Named { edges: resolved.names.clone() },
        radius: laid.radius,
        chain: reach_of(f.reach),
        corner: corner_of(ctx, node, &f.corner)?,
        section: section_of(ctx, node, &f.section)?,
        turned: laid.turned,
    }));
    Ok(Asked::on(Some(ctx.held(body)?), work).named(roles).found(found).lost_edges(&resolved))
}

/// The fillet of the document a radius is read for: its node, the body it rounds and its record.
#[derive(Clone, Copy)]
struct Rounded<'a> {
    node: Id<Node>,
    body: BodyKey,
    fillet: &'a FilletFeature,
    /// The names of the edges it rounds.
    edges: &'a [NameId],
}

/// The radius of a fillet as the kernel is asked, and the edges whose first leg lies on the other face of their pair.
struct Legs {
    radius: FilletRadius,
    turned: Vec<NameId>,
}

/// THE LEGS OF A FILLET of the document as the kernel is asked: equal - its radius as [`radius_of`] reads it - two,
/// the first at the radius on the reference face of each edge and the second on the other, or those of its chord
/// turned by its tilt, the kernel finding them from the faces of each edge, the reference and the
/// edges turned read by the same doors a chamfer of two distances reads them by. Two legs keep one size each along
/// every edge and round it whole: a law of the radius or a span beside them is refused.
fn legs_of(ctx: &Ctx<'_>, on: Rounded<'_>, found: &mut Vec<Found>) -> Result<Legs, Refusal> {
    let Rounded { node, body, fillet: f, edges } = on;
    // two legs go by the radius, a chord turned by the chord
    let Kept { reference, by } = match &f.legs {
        FilletLegs::Equal => return Ok(Legs { radius: radius_of(ctx, on, found)?, turned: Vec::new() }),
        FilletLegs::Two { second: _, reference } => Kept { reference, by: FilletBy::Radius },
        FilletLegs::Tilted { tilt: _, reference } => Kept { reference, by: FilletBy::Chord },
    };
    if lays_a_law(f, by) {
        return Err(RebuildRefusal::LegsWithLaw.of_node(node));
    }
    let referenced = reference_read(ctx, body, reference, key!("rebuild-what-fillet-face"), found)?;
    let radius = legs_radius(ctx, node, f, referenced.from)?;
    let turning = Turning {
        node,
        body,
        reference,
        edges,
        chosen_face: referenced.chosen,
        what: key!("rebuild-what-fillet-edges"),
    };
    Ok(Legs { radius, turned: turned_edges(ctx, &turning, found)? })
}

/// The reference of the legs of a fillet and the way of its size they go with.
struct Kept<'a> {
    reference: &'a ChamferReference,
    by: FilletBy,
}

/// Whether a fillet of legs of their own holds what they do not take: a law of the radius, a span of its edges, or a
/// way of its size other than `by` - two legs go by the radius, a chord turned by the chord.
fn lays_a_law(f: &FilletFeature, by: FilletBy) -> bool {
    let law = !f.edge_radii.is_empty() || !f.at_vertices.is_empty() || !f.along.is_empty();
    let span = !matches!(f.partial, qymcad_doc::FilletPartial::Whole) || !f.edge_spans.is_empty();
    law || span || f.by != by
}

/// The size of a fillet of legs of their own as the kernel is asked: two legs, or a chord turned, the first face of
/// each edge `from`.
fn legs_radius(ctx: &Ctx<'_>, node: Id<Node>, f: &FilletFeature, from: ReferenceFace) -> Result<FilletRadius, Refusal> {
    let first = ctx.length(node, FeatureField::Radius)?;
    Ok(match &f.legs {
        FilletLegs::Tilted { .. } => {
            FilletRadius::TiltedChord { width: first, tilt: ctx.angle(node, FeatureField::ChordTilt)?, from }
        }
        FilletLegs::Equal | FilletLegs::Two { .. } => {
            FilletRadius::TwoLegs { first, second: ctx.length(node, FeatureField::FilletSecond)?, from }
        }
    })
}

/// The radius of a fillet of the document as the kernel is asked: one radius or a chord across its edges, radii at
/// vertices and at points along the edges, or a radius of its own for each edge given one; the vertices and edges read
/// carried into `found`.
fn radius_of(ctx: &Ctx<'_>, on: Rounded<'_>, found: &mut Vec<Found>) -> Result<FilletRadius, Refusal> {
    let Rounded { node, fillet: f, .. } = on;
    // a full round reads no radius and takes no law along its edges: one a file or a plugin gave it is refused, not
    // dropped in silence
    if f.by == FilletBy::FullRound {
        if !f.edge_radii.is_empty() || !f.at_vertices.is_empty() || !f.along.is_empty() {
            return Err(RebuildRefusal::EdgeRadiiMixed.of_node(node));
        }
        return Ok(FilletRadius::FullRound);
    }
    let radius = ctx.length(node, FeatureField::Radius)?;
    if !f.edge_radii.is_empty() {
        if f.by == FilletBy::Chord || !f.at_vertices.is_empty() || !f.along.is_empty() {
            return Err(RebuildRefusal::EdgeRadiiMixed.of_node(node));
        }
        return Ok(FilletRadius::PerEdge { default: radius, sets: own_radii(ctx, on, found)? });
    }
    if f.at_vertices.is_empty() && f.along.is_empty() {
        // a full round has gone back above: what is left is the radius or the chord
        return Ok(if f.by == FilletBy::Chord {
            FilletRadius::Chord { width: radius }
        } else {
            FilletRadius::Constant { radius }
        });
    }
    if f.by == FilletBy::Chord {
        return Err(RebuildRefusal::ChordAtVertices.of_node(node));
    }
    let transition = match f.transition {
        FilletTransition::Smooth => RadiusTransition::Smooth,
        FilletTransition::Straight => RadiusTransition::Straight,
    };
    Ok(FilletRadius::Varied {
        default: radius,
        at: vertex_radii(ctx, on, found)?,
        along: point_radii(ctx, on, found)?,
        transition,
    })
}

/// The edges of a fillet given radii of their own, as sets of names and their radii; an edge named twice refused.
fn own_radii(ctx: &Ctx<'_>, on: Rounded<'_>, found: &mut Vec<Found>) -> Result<Vec<EdgeRadius>, Refusal> {
    let Rounded { node, body, fillet: f, edges } = on;
    let of = OwnSetsOf {
        node,
        body,
        picks: f.edge_radii.iter().map(|own| &own.edge).collect(),
        what: key!("rebuild-what-fillet-edges"),
        twice: RebuildRefusal::EdgeRadiusTwice,
        among: Some(edges),
    };
    own_sets(ctx, of, found)?
        .into_iter()
        .map(|set| Ok(EdgeRadius { edges: set.edges, radius: ctx.length(node, FeatureField::OwnRadius(set.slot))? }))
        .collect()
}

/// The span of the edges of a blend, a fillet or a chamfer: its node, the body, how much of each edge, the edges given
/// a span of their own and the names of the edges it works.
#[derive(Clone, Copy)]
struct SpanOf<'a> {
    node: Id<Node>,
    body: BodyKey,
    partial: &'a qymcad_doc::FilletPartial,
    own: &'a [qymcad_doc::EdgeOwnSpan],
    edges: &'a [NameId],
    what: qymcad_phrase::Key,
}

/// The edges of a partial blend given a span of their own, each set with its shares; none where the blend works whole
/// edges. A span that ends where it starts or before it is refused here, as the blend's own.
fn own_spans(ctx: &Ctx<'_>, on: SpanOf<'_>, found: &mut Vec<Found>) -> Result<Vec<EdgeSpan>, Refusal> {
    let SpanOf { node, body, partial, own, edges, what } = on;
    if *partial == qymcad_doc::FilletPartial::Whole {
        return Ok(Vec::new());
    }
    let of = OwnSetsOf {
        node,
        body,
        picks: own.iter().map(|own| &own.edge).collect(),
        what,
        twice: RebuildRefusal::EdgeSpanTwice,
        among: Some(edges),
    };
    own_sets(ctx, of, found)?
        .into_iter()
        .map(|set| {
            let start = ctx.share(node, FeatureField::OwnPartStart(set.slot))?;
            let end = ctx.share(node, FeatureField::OwnPartEnd(set.slot))?;
            if end.share <= start.share {
                return Err(RebuildRefusal::SpanBackwards.of_node(node));
            }
            Ok(EdgeSpan { edges: set.edges, start, end })
        })
        .collect()
}

/// The sets of edges of a blend given a size of their own, as the document picks them.
struct OwnSetsOf<'a> {
    node: Id<Node>,
    body: BodyKey,
    /// The pick of each set, in the order of its values.
    picks: Vec<&'a TopoRef>,
    /// What the edges are said to be when one is lost.
    what: qymcad_phrase::Key,
    /// The refusal of an edge named in two sets.
    twice: RebuildRefusal,
    /// The edges the blend takes, where every edge of a set must be one of them: a size of an edge the blend does not
    /// take sizes nothing. `None` where an edge of the list may be any (the edges a chamfer flips).
    among: Option<&'a [NameId]>,
}

/// The edges of a set and the place its values are kept at.
struct OwnSet {
    edges: Vec<NameId>,
    slot: EdgeSlot,
}

/// THE SETS OF EDGES OF A BLEND OF A SIZE OF THEIR OWN, each resolved with the place of its values and the edges carried
/// on the way written to `found`; an edge named in two sets refused as `twice` says. The one rule of the sets of a
/// fillet's radii and of a chamfer's sizes.
fn own_sets(ctx: &Ctx<'_>, of: OwnSetsOf<'_>, found: &mut Vec<Found>) -> Result<Vec<OwnSet>, Refusal> {
    let OwnSetsOf { node, body, picks, what: said, twice, among } = of;
    let mut sets = Vec::with_capacity(picks.len());
    let mut seen = std::collections::HashSet::new();
    for (index, pick) in picks.into_iter().enumerate() {
        let resolved = ctx.resolve(pick, body, what(said))?;
        found.extend(carried(&resolved));
        if !resolved.names.iter().all(|name| seen.insert(*name)) {
            return Err(twice.of_node(node));
        }
        if among.is_some_and(|edges| resolved.names.iter().any(|name| !edges.contains(name))) {
            return Err(RebuildRefusal::EdgeSetOffEdges.of_node(node));
        }
        sets.push(OwnSet { edges: resolved.names.clone(), slot: EdgeSlot { index: qymcad_value::count32(index) } });
    }
    Ok(sets)
}

/// The radii a fillet gives at vertices, each at the point of its vertex.
fn vertex_radii(ctx: &Ctx<'_>, on: Rounded<'_>, found: &mut Vec<Found>) -> Result<Vec<RadiusAt>, Refusal> {
    let Rounded { node, body, fillet: f, .. } = on;
    let mut at = Vec::with_capacity(f.at_vertices.len());
    for (index, vertex) in f.at_vertices.iter().enumerate() {
        let one = ctx.resolve_one(&vertex.vertex, body, what(key!("rebuild-what-fillet-vertex")))?;
        found.extend(carried(&one.resolved));
        let slot = VertexSlot { index: qymcad_value::count32(index) };
        at.push(RadiusAt {
            at: ctx.vertex_point(body, one.name)?,
            radius: ctx.length(node, FeatureField::VertexRadius(slot))?,
        });
    }
    Ok(at)
}

/// The radii a fillet gives at points along its edges, each counted from the start of its edge: a point on an edge the
/// fillet does not round, and two points at one share of an edge, refused.
fn point_radii(ctx: &Ctx<'_>, on: Rounded<'_>, found: &mut Vec<Found>) -> Result<Vec<RadiusAlong>, Refusal> {
    let Rounded { node, body, fillet: f, edges } = on;
    let mut along: Vec<RadiusAlong> = Vec::with_capacity(f.along.len());
    for (index, point) in f.along.iter().enumerate() {
        let one = ctx.resolve_one(&point.edge, body, what(key!("rebuild-what-fillet-edges")))?;
        found.extend(carried(&one.resolved));
        if !edges.contains(&one.name) {
            return Err(RebuildRefusal::PointOffEdges.of_node(node));
        }
        let slot = PointSlot { index: qymcad_value::count32(index) };
        let share = ctx.share(node, FeatureField::PointShare(slot))?;
        if along.iter().any(|other| other.edge == one.name && (other.share.share - share.share).abs() <= tol::VALUE) {
            return Err(RebuildRefusal::PointsAtOneShare.of_node(node));
        }
        along.push(RadiusAlong {
            edge: one.name,
            from: ctx.edge_start(body, one.name)?,
            toward: ctx.edge_toward(body, one.name)?,
            share,
            radius: ctx.length(node, FeatureField::PointRadius(slot))?,
        });
    }
    Ok(along)
}

/// How much of each edge a blend works, as the kernel takes it: a span ending where it starts is refused where the
/// record enters the kernel - a file read into a rebuild reaches no check of the session. Laws of the radius of a
/// fillet run over the whole edge, the span taking the radii they have on it.
fn partial_of(ctx: &Ctx<'_>, node: Id<Node>, partial: &qymcad_doc::FilletPartial) -> Result<FilletPartial, Refusal> {
    let qymcad_doc::FilletPartial::Span { .. } = partial else { return Ok(FilletPartial::Whole) };
    let start = ctx.share(node, FeatureField::PartStart)?;
    let end = ctx.share(node, FeatureField::PartEnd)?;
    if end.share <= start.share {
        return Err(RebuildRefusal::SpanBackwards.of_node(node));
    }
    Ok(FilletPartial::Span { start, end })
}

/// What a blend does where its contact runs off its face, as the kernel takes it.
fn overflow_of(overflow: qymcad_doc::BlendOverflow) -> BlendOverflow {
    match overflow {
        qymcad_doc::BlendOverflow::KeepEdge => BlendOverflow::KeepEdge,
        qymcad_doc::BlendOverflow::KeepSurface => BlendOverflow::KeepSurface,
        qymcad_doc::BlendOverflow::Auto => BlendOverflow::Auto,
    }
}

/// How the roundings of a fillet of the document meet at a corner, as the kernel is asked: the setback read as the
/// node's distance.
fn corner_of(ctx: &Ctx<'_>, node: Id<Node>, corner: &DocFilletCorner) -> Result<FilletCorner, Refusal> {
    Ok(match corner {
        DocFilletCorner::Ball => FilletCorner::Ball,
        DocFilletCorner::Setback { .. } => {
            FilletCorner::Setback { distance: ctx.length(node, FeatureField::Distance)? }
        }
    })
}

/// The curve across a fillet of the document, as the kernel is asked: the shoulder of a conic read as the node's rho.
fn section_of(ctx: &Ctx<'_>, node: Id<Node>, section: &DocFilletSection) -> Result<FilletSection, Refusal> {
    Ok(match section {
        DocFilletSection::Circular => FilletSection::Circular,
        DocFilletSection::Conic { .. } => FilletSection::Conic { rho: ctx.share(node, FeatureField::Rho)? },
        DocFilletSection::CurvatureContinuous => {
            FilletSection::CurvatureContinuous { weight: ctx.share(node, FeatureField::TangencyWeight)? }
        }
    })
}

/// How far along tangent edges a blend of the document reaches, as the kernel is asked.
pub(crate) fn reach_of(reach: EdgeReach) -> qymcad_kernel_port::ChainReach {
    match reach {
        EdgeReach::TangentChain => qymcad_kernel_port::ChainReach::Tangent,
        EdgeReach::PickedOnly => qymcad_kernel_port::ChainReach::Asked,
    }
}

/// How the bevels of a chamfer of the document meet at a corner, as the kernel is asked: the setback of a blended
/// corner read as the node's distance.
fn bevel_corner_of(
    ctx: &Ctx<'_>,
    node: Id<Node>,
    corner: &qymcad_doc::ChamferCorner,
) -> Result<qymcad_kernel_port::ChamferCorner, Refusal> {
    Ok(match corner {
        qymcad_doc::ChamferCorner::Flat => qymcad_kernel_port::ChamferCorner::Flat,
        qymcad_doc::ChamferCorner::Mitre => qymcad_kernel_port::ChamferCorner::Mitre,
        qymcad_doc::ChamferCorner::Blend { .. } => {
            qymcad_kernel_port::ChamferCorner::Blend { setback: ctx.length(node, FeatureField::Distance)? }
        }
    })
}

/// A chamfer: the edges bevelled by equal legs, two legs or a leg and an angle, each set of edges given a size of its
/// own at that size.
pub(super) fn chamfer(ctx: &Ctx<'_>, node: Id<Node>, f: &ChamferFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let resolved = ctx.resolve(&f.edges, body, what(key!("rebuild-what-chamfer-edges")))?;
    let mut found = carried(&resolved);
    let referenced = reference_read(ctx, body, &f.reference, key!("rebuild-what-chamfer-face"), &mut found)?;
    let from = referenced.from;
    let size = bevel_size(ctx, node, Bevelled { size: &f.size, keys: SizeKeys::OF_CHAMFER, from })?;
    // the sets of edges given a size of their own, an edge in two refused
    let of = OwnSetsOf {
        node,
        body,
        picks: f.edge_sizes.iter().map(|own| &own.edge).collect(),
        what: key!("rebuild-what-chamfer-edges"),
        twice: RebuildRefusal::EdgeSizeTwice,
        among: Some(&resolved.names),
    };
    let sets = own_sets(ctx, of, &mut found)?
        .into_iter()
        .zip(&f.edge_sizes)
        .map(|(set, own)| {
            let keys = SizeKeys {
                first: FeatureField::OwnChamferDistance(set.slot),
                second: FeatureField::OwnChamferSecond(set.slot),
            };
            Ok(EdgeChamfer { edges: set.edges, size: bevel_size(ctx, node, Bevelled { size: &own.size, keys, from })? })
        })
        .collect::<Result<Vec<_>, Refusal>>()?;
    let turning = Turning {
        node,
        body,
        reference: &f.reference,
        edges: &resolved.names,
        chosen_face: referenced.chosen,
        what: key!("rebuild-what-chamfer-edges"),
    };
    let turned = turned_edges(ctx, &turning, &mut found)?;
    let roles = blend_roles(&f.edges, &resolved);
    let ends = super::counted::TurnedOn {
        body,
        counted: &f.counted_from,
        edges: &resolved.names,
        what: key!("rebuild-what-chamfer-edges"),
    };
    let counted = super::counted::turned(ctx, ends, &mut found);
    let partial = partial_of(ctx, node, &f.partial)?;
    let work = Work::Chamfer(ChamferAsk {
        overflow: overflow_of(f.overflow),
        edges: EdgeChoice::Named { edges: resolved.names.clone() },
        size,
        sets,
        turned,
        chain: reach_of(f.reach),
        corner: bevel_corner_of(ctx, node, &f.corner)?,
        partial,
        spans: counted.spans(
            partial,
            own_spans(
                ctx,
                SpanOf {
                    node,
                    body,
                    partial: &f.partial,
                    own: &f.edge_spans,
                    edges: &resolved.names,
                    what: key!("rebuild-what-chamfer-edges"),
                },
                &mut found,
            )?,
        ),
    });
    Ok(Asked::on(Some(ctx.held(body)?), work).named(roles).found(found).lost_edges(&resolved))
}

/// The face a blend of two legs measures its first leg from, as the kernel is asked, and the face chosen by hand.
struct Referenced {
    from: ReferenceFace,
    chosen: Option<NameId>,
}

/// THE REFERENCE OF A BLEND OF TWO LEGS read on `body` - a chamfer of two distances or of a distance and an angle, a
/// fillet of two legs: the face chosen by hand - said `face_is` when it is gone - carried into `found`, or the side of
/// each edge's pair its order and `otherwise` name.
fn reference_read(
    ctx: &Ctx<'_>,
    body: BodyKey,
    reference: &ChamferReference,
    face_is: qymcad_phrase::Key,
    found: &mut Vec<Found>,
) -> Result<Referenced, Refusal> {
    if let Some(face) = &reference.face {
        let one = ctx.resolve_one(face, body, what(face_is))?;
        found.extend(carried(&one.resolved));
        return Ok(Referenced { from: ReferenceFace::Face { face: one.name }, chosen: Some(one.name) });
    }
    let from = match reference.order {
        LegOrder::Axes => match reference.otherwise {
            FaceOfPair::First => ReferenceFace::FirstSide,
            FaceOfPair::Second => ReferenceFace::SecondSide,
        },
        LegOrder::Walk => match reference.otherwise {
            FaceOfPair::First => ReferenceFace::FirstByWalk,
            FaceOfPair::Second => ReferenceFace::SecondByWalk,
        },
    };
    Ok(Referenced { from, chosen: None })
}

/// What the turned edges of a blend of two legs are read from: its node, body and reference, the edges it works, the
/// face chosen by hand, and the words of what its edges are.
#[derive(Clone, Copy)]
struct Turning<'a> {
    node: Id<Node>,
    body: BodyKey,
    reference: &'a ChamferReference,
    edges: &'a [NameId],
    chosen_face: Option<NameId>,
    what: qymcad_phrase::Key,
}

/// THE EDGES OF A BLEND OF TWO LEGS WHOSE FIRST LEG LIES ON THE OTHER FACE of their pair than the kernel's side names:
/// with a face chosen by hand the kernel measures the edges on it from it and every other edge from its first side by
/// the axes, so `otherwise` second turns each edge not on the face; and every edge the person flipped is turned on top
/// of that - an edge turned by both lies as the rule gives it. An edge flipped twice by the person is refused.
fn turned_edges(ctx: &Ctx<'_>, on: &Turning<'_>, found: &mut Vec<Found>) -> Result<Vec<NameId>, Refusal> {
    let Turning { node, body, reference, edges, chosen_face, what } = *on;
    // the edges on the face chosen as the kernel holds them now, not as their names were made
    let derived = ctx.body(body)?;
    let second = matches!(reference.otherwise, FaceOfPair::Second);
    let mut turned: Vec<NameId> = match chosen_face {
        Some(face) if second => {
            let on: Vec<NameId> = derived.edges_on(face).collect();
            edges.iter().copied().filter(|edge| !on.contains(edge)).collect()
        }
        Some(_) | None => Vec::new(),
    };
    let of = OwnSetsOf {
        node,
        body,
        picks: reference.turned.iter().collect(),
        what,
        twice: RebuildRefusal::EdgeTurnedTwice,
        among: None,
    };
    for set in own_sets(ctx, of, found)? {
        for edge in set.edges {
            if let Some(at) = turned.iter().position(|t| *t == edge) {
                turned.remove(at);
            } else {
                turned.push(edge);
            }
        }
    }
    Ok(turned)
}

/// The keys a chamfer's size is read by: the chamfer's own, or a set's at its place.
#[derive(Clone, Copy)]
struct SizeKeys {
    first: FeatureField,
    second: FeatureField,
}

impl SizeKeys {
    /// The keys of the chamfer's own size.
    const OF_CHAMFER: SizeKeys = SizeKeys { first: FeatureField::ChamferDistance, second: FeatureField::ChamferSecond };
}

/// A size of a chamfer of the document, the keys it is read by and the reference its first leg is measured from.
#[derive(Clone, Copy)]
struct Bevelled<'a> {
    size: &'a DocChamferSize,
    keys: SizeKeys,
    from: ReferenceFace,
}

/// The size of a chamfer as the kernel is asked, read by its keys.
fn bevel_size(ctx: &Ctx<'_>, node: Id<Node>, bevel: Bevelled<'_>) -> Result<ChamferSize, Refusal> {
    let Bevelled { size, keys, from } = bevel;
    let first = ctx.length(node, keys.first)?;
    Ok(match size {
        DocChamferSize::Symmetric { .. } => ChamferSize::Equal { leg: first },
        DocChamferSize::TwoDistances { .. } => {
            ChamferSize::TwoLegs { first, second: ctx.length(node, keys.second)?, from }
        }
        DocChamferSize::DistanceAngle { .. } => {
            ChamferSize::LegAndAngle { leg: first, angle: ctx.angle(node, keys.second)?, from }
        }
    })
}

/// A shell: the body hollowed to walls, the picked faces opened.
pub(super) fn shell(ctx: &Ctx<'_>, node: Id<Node>, f: &ShellFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let open = ctx.resolve(&f.open, body, what(key!("rebuild-what-shell-faces")))?;
    // A SHELL ASKED TO OPEN THE FACES PICKED AND OPENING FEWER is closed where an opening was asked: refused, as the
    // released shell refused it, a wrong opening worse than none. Measured: the floor of a pocket cut through, the
    // shell opened the bottom alone and stood green. A described set of faces takes however many it finds.
    if f.open.query.is_pick_list() && open.names.len() < f.open.query.picked().len() {
        let fault = RefFault::Lost { what: what(key!("rebuild-what-shell-faces")), was: None };
        return Err(ref_refusal(fault, body.node));
    }
    let side = match f.side {
        DocShellSide::Inward => ShellSide::Inward,
        DocShellSide::Outward => ShellSide::Outward,
        DocShellSide::Centred => ShellSide::Centred,
    };
    let thickness = ctx.length(node, FeatureField::Thickness)?;
    let work = Work::Shell(ShellAsk { reach: reach_of(f.reach), thickness, side, open: open.names.clone() });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&open)))
}

/// A draft: the faces tilted about their line with the neutral face, drawn along its normal or against it.
pub(super) fn draft(ctx: &Ctx<'_>, node: Id<Node>, f: &DraftFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let faces = ctx.resolve(&f.faces, body, what(key!("rebuild-what-draft-faces")))?;
    let neutral = ctx.resolve_one(&f.neutral, body, what(key!("rebuild-what-draft-neutral")))?;
    let plane = ctx.face_plane(body, neutral.name)?;
    let pull = match f.pull {
        Pull::AlongNormal => plane.normal,
        Pull::AgainstNormal => plane.normal.reversed(),
    };
    let mut found = carried(&faces);
    found.extend(carried(&neutral.resolved));
    let work = Work::Draft(DraftAsk {
        faces: faces.names,
        angle: ctx.angle(node, FeatureField::Angle)?,
        pull,
        neutral: plane,
    });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(found))
}

/// The frame of a hole site: its origin on the face, its normal out of the material, so the drill runs against it.
fn site_frame(origin: qymcad_math::Point3, outward: qymcad_math::Unit3) -> Frame3 {
    Frame3::from_normal(Plane { origin, normal: outward }, Angle::ZERO)
}

/// How wide a face of `body` is across, its narrower side, measured in the plane of `frame`: the box of its corners as
/// it was last built. `None` for a face the body does not show.
fn face_width(ctx: &Ctx<'_>, body: BodyKey, face: NameId, frame: Frame3) -> Option<Length> {
    let derived = ctx.body(body).ok()?;
    let span = Box2::of_points(derived.built.face_corners(&face).map(|p| frame.project(p)));
    if matches!(span, Box2::Empty) {
        return None;
    }
    let size = span.size();
    Some(Length::mm(size.x.min(size.y)))
}

/// Refuses a hole wider than the face it is drilled into: it would cut the face away rather than bore into it.
fn hole_fits(ctx: &Ctx<'_>, node: Id<Node>, on: &FaceSite, diameter: Length) -> Result<(), Refusal> {
    let Some(width) = face_width(ctx, on.body, on.face, on.frame) else { return Ok(()) };
    if diameter.mm > width.mm + tol::PROFILE_WELD.mm {
        let reason = RefusalReason::HoleWiderThanFace { diameter, face: width };
        return Err(kernel_refusal(KernelRefusal { op: OpKind::Hole, reason }, node));
    }
    Ok(())
}

/// The face a hole is drilled into, with the frame of its site.
struct FaceSite {
    body: BodyKey,
    face: NameId,
    frame: Frame3,
}

/// Holes: one tool at a point of a face or at every lone point of a sketch.
pub(super) fn hole(ctx: &Ctx<'_>, node: Id<Node>, f: &HoleFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let mut found = Vec::new();
    let mut on_face = None;
    let sites = match &f.place {
        HolePlace::Face { face, .. } => {
            let one = ctx.resolve_one(face, body, what(key!("rebuild-what-hole-face")))?;
            found.extend(carried(&one.resolved));
            let plane = ctx.face_plane(body, one.name)?;
            let frame = site_frame(plane.origin, plane.normal);
            on_face = Some(FaceSite { body, face: one.name, frame });
            let u = ctx.number(node, FeatureField::ShiftU)?;
            let v = ctx.number(node, FeatureField::ShiftV)?;
            let origin = frame.origin + frame.x.get() * u + frame.y.get() * v;
            vec![HoleSite { frame: Frame3 { origin, ..frame }, name: SiteName::OnFace }]
        }
        HolePlace::SketchPoints { sketch, pull } => {
            let plane = ctx.sketch_frame(*sketch)?;
            let outward = match pull {
                Pull::AlongNormal => plane.normal().reversed(),
                Pull::AgainstNormal => plane.normal(),
            };
            let points: Vec<_> = ctx.sketch(*sketch)?.lone_points().collect();
            if points.is_empty() {
                return Err(RebuildRefusal::NoLonePoints.of_node(node));
            }
            points
                .into_iter()
                .map(|p| HoleSite {
                    frame: site_frame(plane.lift(p.at), outward),
                    name: SiteName::AtPoint { point: p.id.key() },
                })
                .collect()
        }
    };
    let recess = match f.shape {
        HoleShape::Simple => Recess::Plain,
        HoleShape::Counterbore { .. } => Recess::Counterbore {
            diameter: ctx.length(node, FeatureField::SecondDiameter)?,
            depth: ctx.length(node, FeatureField::SecondDepth)?,
        },
        HoleShape::Countersink { .. } => Recess::Countersink {
            diameter: ctx.length(node, FeatureField::SecondDiameter)?,
            depth: ctx.length(node, FeatureField::SecondDepth)?,
        },
    };
    let tool = HoleTool {
        diameter: ctx.length(node, FeatureField::Diameter)?,
        depth: HoleDepth::Blind { depth: ctx.length(node, FeatureField::HoleDepth)? },
        recess,
    };
    if let Some(on) = &on_face {
        hole_fits(ctx, node, on, tool.diameter)?;
    }
    Ok(Asked::on(Some(ctx.held(body)?), Work::Hole(HoleAsk { tool, sites })).found(found))
}

/// A planar face pushed along its normal.
pub(super) fn push_face(ctx: &Ctx<'_>, node: Id<Node>, f: &PushFaceFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let one = ctx.resolve_one(&f.face, body, what(key!("rebuild-what-push-face")))?;
    let work = Work::PushFace(PushAsk { face: one.name, distance: ctx.length(node, FeatureField::Distance)? });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&one.resolved)))
}

/// Faces removed, their neighbours extended to close the body.
pub(super) fn remove_face(ctx: &Ctx<'_>, f: &RemoveFaceFeature) -> Result<Asked, Refusal> {
    let of = FacesOf { source: f.source, faces: &f.faces, what: key!("rebuild-what-removed-faces") };
    on_face_set(ctx, of, Work::RemoveFaces)
}

/// A face made a plate, alone or welded into a body, growing to the side the sign of its thickness names: out of
/// the face when positive, into it when negative, as the kernel reads it.
pub(super) fn thicken(ctx: &Ctx<'_>, node: Id<Node>, f: &ThickenFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let one = ctx.resolve_one(&f.face, body, what(key!("rebuild-what-thicken-face")))?;
    let join = match f.join {
        ThickenJoin::Alone => PlateJoin::Apart,
        ThickenJoin::Into(into) => PlateJoin::Into { body: ctx.held(BodyKey::from(into))? },
    };
    let thickness = ctx.length(node, FeatureField::Thickness)?;
    let work = Work::Thicken(ThickenAsk { face: one.name, thickness, join });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&one.resolved)))
}
