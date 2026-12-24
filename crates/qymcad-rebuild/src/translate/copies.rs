//! The translators of the nodes that copy, place or combine whole bodies, and of those that bring a body from a file
//! or a mesh: mirror, the arrays, the boolean of two bodies, a move, a piece made a part, a mirrored part, an instance,
//! an import, a mesh made solid and a mesh recognised.

use std::sync::Arc;

use qymcad_doc::{
    ArrayAxis, ArrayDirection, ArrayKeeps, ArrayRow, ArrayStep, Axis3, BodyBooleanFeature, BodyOp, BodyRef,
    CircularArrayFeature, FeatureField, FeatureKind, Id, ImportFeature, InstanceFeature, LinearArrayFeature,
    MeshRecognisedFeature, MeshSolidFeature, MirrorFeature, MirrorKeeps as DocKeeps, MirrorPartFeature, MoveFeature,
    MoveKeeps, Node, PieceFeature, Refusal, RefusalCode, RefusalPlace, RowStep,
};
use qymcad_kernel_port::{
    BooleanAsk, FeatureCopy, FeaturePatternAsk, ImageNames, ImportAsk, Joining, KernelRefusal, MeshAsk, MirrorAsk,
    MirrorKeeps, MirrorOf, MoveAsk, Named, OpKind, PatternAsk, PatternJoins, RecogniseAsk, RefusalReason, RoleSources,
    Work,
};
use qymcad_math::{Affine3, Angle, AxisLine, Length, Placement, Plane, Point3, Vec3, XyzTurns};
use qymcad_mesh::Mesh;
use qymcad_value::Limits;

use super::surface::feature_plane;
use super::{Asked, import_shape, isolation};
use crate::axis::{edge_axis, node_axis};
use crate::ctx::{Ctx, ImportOf};
use crate::sketch::ForeignSeat;
use crate::{BodyKey, Found, RebuildRefusal};

/// How close to a whole turn the angle of a circular array is taken as one: its copies then share the turn evenly
/// instead of the last copy landing on the first. A thousandth of a degree is below any angle typed for a partial
/// array and above the rounding of 360 typed as a formula.
const WHOLE_TURN: f64 = 1e-3;

/// A body reflected in a plane, alone or united with its source; or the changes of features reflected onto it.
pub(super) fn mirror(ctx: &Ctx<'_>, node: Id<Node>, f: &MirrorFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let read = feature_plane(ctx, &f.plane, || Ok(body))?;
    let keeps = match f.keeps {
        // apart, the image alone is the node's body: its source, not taken in, stands on
        DocKeeps::Image | DocKeeps::Apart => MirrorKeeps::Image,
        DocKeeps::Both => MirrorKeeps::Both,
    };
    let of = if f.features.is_empty() {
        MirrorOf::Body { keeps }
    } else {
        MirrorOf::Features { features: feature_copies(ctx, node, &f.features)? }
    };
    let names = of.image_names();
    let work = Work::Mirror(MirrorAsk { plane: read.plane, of, with: Vec::new() });
    Ok(Asked::on(Some(ctx.held(body)?), work).named(RoleSources::Image { names }).found(read.found))
}

/// The step of one direction of a linear array: its vector, or its length along the line of an edge, read on the body
/// the step names as it is built now, with the names carried on the way.
fn step(ctx: &Ctx<'_>, node: Id<Node>, of: &RowOf<'_>) -> Result<Stepped, Refusal> {
    let direction = of.direction;
    match &of.row.step {
        RowStep::Vector(_) => {
            let along = |axis: Axis3| ctx.number(node, FeatureField::Step(ArrayStep { direction, axis }));
            Ok(Stepped {
                by: Vec3 { x: along(Axis3::X)?, y: along(Axis3::Y)?, z: along(Axis3::Z)? },
                found: Vec::new(),
            })
        }
        RowStep::AlongEdge(along) => {
            let read = edge_axis(ctx, BodyKey::from(along.body), &along.edge)?;
            let length = ctx.number(node, FeatureField::StepAlong(direction))?;
            Ok(Stepped { by: read.line.direction.get() * length, found: read.found })
        }
    }
}

/// One direction of a linear array as the record holds it: which direction and its row.
struct RowOf<'r> {
    direction: ArrayDirection,
    row: &'r ArrayRow,
}

/// A step read: the vector between neighbours and the names carried on the way.
struct Stepped {
    by: Vec3,
    found: Vec<Found>,
}

/// Refuses a pattern whose copies multiply past the limit of the program.
fn within_limit(node: Id<Node>, asked: u64) -> Result<(), Refusal> {
    if asked > u64::from(Limits::MAX_PATTERN_INSTANCES) {
        return Err(RebuildRefusal::PatternTooLarge { asked }.of_node(node));
    }
    Ok(())
}

/// One direction of a linear array: how many instances and the step between neighbours.
struct Row {
    count: u32,
    step: Vec3,
}

/// One direction of a linear array, read from the node; the names its step was found by go to `found`.
fn row(ctx: &Ctx<'_>, node: Id<Node>, of: &RowOf<'_>, found: &mut Vec<Found>) -> Result<Row, Refusal> {
    let count = ctx.count(node, FeatureField::Count(of.direction))?.max(1);
    let stepped = step(ctx, node, of)?;
    found.extend(stepped.found);
    Ok(Row { count, step: stepped.by })
}

/// Copies of a body along up to three directions, the source counted. A direction along an edge follows the edge as
/// the body copied is built now.
pub(super) fn linear_array(ctx: &Ctx<'_>, node: Id<Node>, f: &LinearArrayFeature) -> Result<Asked, Refusal> {
    let Copies { copies, found } = linear_copies(ctx, node, f)?;
    let laid = Laid { source: f.source, features: &f.features, keeps: f.keeps, copies };
    Ok(pattern_asked(ctx, node, laid)?.found(found))
}

/// Where the copies of a pattern stand, the identity first, and the names its directions or its axis were carried onto.
struct Copies {
    copies: Vec<Placement>,
    found: Vec<Found>,
}

/// Where the copies of the linear array `f` stand ([`Copies`]).
fn linear_copies(ctx: &Ctx<'_>, node: Id<Node>, f: &LinearArrayFeature) -> Result<Copies, Refusal> {
    let mut found = Vec::new();
    let of = |direction, row| RowOf { direction, row };
    let first = row(ctx, node, &of(ArrayDirection::First, &f.first), &mut found)?;
    let second = row(ctx, node, &of(ArrayDirection::Second, &f.second), &mut found)?;
    let third = row(ctx, node, &of(ArrayDirection::Third, &f.third), &mut found)?;
    within_limit(node, u64::from(first.count) * u64::from(second.count) * u64::from(third.count))?;
    // the identity first: the port's pattern takes the source in its own place as its first placement, and copy
    // `k` of the rest is instance `k` (measured: without it the first copy stood in for the source and a pattern of 4
    // came out of 3, the copy numbers of every instance one short of the released program's)
    let mut copies = vec![Placement::IDENTITY];
    for k in 0..third.count {
        for j in 0..second.count {
            for i in 0..first.count {
                if i == 0 && j == 0 && k == 0 {
                    continue;
                }
                let by = first.step * f64::from(i) + second.step * f64::from(j) + third.step * f64::from(k);
                copies.push(Placement::shift(by));
            }
        }
    }
    Ok(Copies { copies, found })
}

/// What a pattern lays: the body it copies, the features it repeats, what its copies of a whole body make, and its
/// placements, the identity first.
struct Laid<'a> {
    source: BodyRef,
    features: &'a [Id<Node>],
    keeps: ArrayKeeps,
    copies: Vec<Placement>,
}

/// The pattern `node` asked of its source: the body copied whole - united with it, or the copies alone, each solid a
/// body of its own - or what the features did to their bodies repeated, each by the bodies it stands between
/// ([`crate::chain::Chain::feature_bodies`]). A feature of another part or making no body is refused at the pattern.
fn pattern_asked(ctx: &Ctx<'_>, node: Id<Node>, laid: Laid<'_>) -> Result<Asked, Refusal> {
    let source = Some(ctx.held(BodyKey::from(laid.source))?);
    if !laid.features.is_empty() {
        let features = feature_copies(ctx, node, laid.features)?;
        return Ok(Asked::on(source, Work::FeaturePattern(FeaturePatternAsk { features, copies: laid.copies })));
    }
    let joins = match laid.keeps {
        ArrayKeeps::United => PatternJoins::United,
        ArrayKeeps::Apart => PatternJoins::Apart,
    };
    let asked = Asked::on(source, Work::Pattern(PatternAsk { copies: laid.copies, joins }));
    Ok(match laid.keeps {
        ArrayKeeps::United => asked,
        ArrayKeeps::Apart => asked.parting(),
    })
}

/// The features `node` repeats or reflects, each by the bodies before and after it, held: each of the node's part and
/// one whose change can be repeated.
fn feature_copies(ctx: &Ctx<'_>, node: Id<Node>, features: &[Id<Node>]) -> Result<Vec<FeatureCopy>, Refusal> {
    let part = ctx.view.node(node).map(|n| n.part);
    let mut read = Vec::new();
    for feature in features {
        if ctx.view.node(*feature).map(|n| n.part) != part {
            return Err(RebuildRefusal::InputOtherPart { maker: *feature }.of_node(node));
        }
        if !ctx.chain.repeatable(*feature) {
            return Err(RebuildRefusal::NotRepeatable { feature: *feature }.of_node(node));
        }
        let between = ctx.chain.feature_bodies(*feature);
        let before = between.before.map(|body| ctx.held(body)).transpose()?;
        read.push(FeatureCopy { before, after: ctx.held(between.after)? });
    }
    Ok(read)
}

/// Copies of a body filling an angle about an axis, the source counted. A whole turn shares the turn among the
/// copies; a partial angle puts the last copy at its end. An axis on a body is read on the body it names.
pub(super) fn circular_array(
    ctx: &Ctx<'_>,
    node: Id<Node>,
    f: &CircularArrayFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let Copies { copies, found } = circular_copies(ctx, node, f, seat)?;
    let laid = Laid { source: f.source, features: &f.features, keeps: f.keeps, copies };
    Ok(pattern_asked(ctx, node, laid)?.found(found))
}

/// Where the copies of the circular array `f` stand ([`Copies`]).
fn circular_copies(
    ctx: &Ctx<'_>,
    node: Id<Node>,
    f: &CircularArrayFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Copies, Refusal> {
    let count = ctx.count(node, FeatureField::Count(ArrayDirection::First))?.max(1);
    within_limit(node, u64::from(count))?;
    let angle = ctx.number(node, FeatureField::Angle)?;
    let mut found = Vec::new();
    let axis = match &f.axis {
        ArrayAxis::Part(along) => AxisLine { origin: Point3::ORIGIN, direction: along.unit() },
        ArrayAxis::Datum(axis) => ctx.axis(*axis)?,
        ArrayAxis::Line(line) => {
            // the line in its sketch, laid by that sketch's plane
            let sketch = ctx
                .view
                .sketch_of(qymcad_doc::AnyId::Entity(*line))
                .ok_or_else(|| crate::ctx::gone(qymcad_doc::AnyId::Entity(*line)))?;
            crate::sketch::line_axis(
                ctx.sketch(sketch)?,
                ctx.sketch_frame(sketch)?,
                *line,
                qymcad_doc::AnyId::Node(node),
            )?
        }
        ArrayAxis::Body(on) => {
            let read = node_axis(ctx, on, node, seat)?;
            found = read.found;
            read.line
        }
    };
    let whole = (angle.abs() - 360.0).abs() <= WHOLE_TURN || angle.abs() > 360.0;
    let gaps = if whole { count } else { count.saturating_sub(1).max(1) };
    let step = angle / f64::from(gaps);
    // the identity first, as the port's pattern takes it (see `linear_array`)
    let copies = (0..count)
        .map(|k| {
            if k == 0 { Placement::IDENTITY } else { Placement::about_line(axis, Angle::degrees(step * f64::from(k))) }
        })
        .collect();
    Ok(Copies { copies, found })
}

/// A boolean of two bodies of one part, or of a body of the part and a body of another part taken in context as the
/// tool, carried to where that part stands and left in it.
pub(super) fn body_boolean(
    ctx: &Ctx<'_>,
    record: &Node,
    f: &BodyBooleanFeature,
    seat: Option<&ForeignSeat>,
) -> Result<Asked, Refusal> {
    let base = ctx.held(BodyKey::from(f.base))?;
    let tool = ctx.held(BodyKey::from(f.tool))?;
    // a tool of another part, taken in context, is met where that part stands in this one
    // a tool of another part, taken in context, is met where its seat puts it: where that part stood when the boolean
    // was made ([`crate::sketch::foreign_seat`])
    let carry = crate::sketch::source_carry(ctx, record, seat, &qymcad_doc::ExternalSource::Body { body: f.tool })?;
    let joining = match f.op {
        BodyOp::Cut => Joining::Cut,
        BodyOp::Union => Joining::Add,
        BodyOp::Intersect => Joining::Intersect,
    };
    let asked = Asked::on(Some(base), Work::Boolean(BooleanAsk { tool, joining, carry }));
    Ok(match f.op {
        BodyOp::Cut | BodyOp::Intersect => asked.parting(),
        BodyOp::Union => asked,
    })
}

/// The placement of a move: the turns about the part's X, then Y, then Z, through its origin, then the shift.
fn move_placement(ctx: &Ctx<'_>, node: Id<Node>) -> Result<Placement, Refusal> {
    let shift = |axis: Axis3| ctx.number(node, FeatureField::Move(axis));
    let turn = |axis: Axis3| ctx.angle(node, FeatureField::Turn(axis));
    let turns = XyzTurns { x: turn(Axis3::X)?, y: turn(Axis3::Y)?, z: turn(Axis3::Z)? };
    Ok(Placement::of_turns_and_shift(turns, Vec3 { x: shift(Axis3::X)?, y: shift(Axis3::Y)?, z: shift(Axis3::Z)? }))
}

/// A body moved and turned rigidly.
pub(super) fn move_body(ctx: &Ctx<'_>, node: Id<Node>, f: &MoveFeature) -> Result<Asked, Refusal> {
    let body = ctx.held(BodyKey::from(f.source))?;
    // a copy beside the body it copies names its faces apart, or a reference to a face of the original finds two
    let names = match f.keeps {
        MoveKeeps::Moved => qymcad_kernel_port::MovedNames::Kept,
        MoveKeeps::Both => qymcad_kernel_port::MovedNames::Apart,
    };
    Ok(Asked::on(Some(body), Work::Move(MoveAsk { by: move_placement(ctx, node)?, names, with: Vec::new() })))
}

/// A piece of another part made a part of its own, in the same place.
pub(super) fn piece(ctx: &Ctx<'_>, f: &PieceFeature) -> Result<Asked, Refusal> {
    let body = ctx.held(BodyKey::from(f.source))?;
    Ok(Asked::on(
        Some(body),
        Work::Move(MoveAsk { by: Placement::IDENTITY, names: qymcad_kernel_port::MovedNames::Kept, with: Vec::new() }),
    )
    .named(RoleSources::Image { names: ImageNames::Instance }))
}

/// The bodies of the other part a node repeats ([`Ctx::other_bodies`]) as the kernel holds them: the first, worked on,
/// and the others, set beside it.
struct OtherBodies {
    first: qymcad_kernel_port::BodyKey,
    rest: Vec<qymcad_kernel_port::BodyKey>,
}

/// The bodies of the other part `part` that `node` repeats, held by the kernel ([`OtherBodies`]).
fn other_bodies(ctx: &Ctx<'_>, node: Id<Node>, part: Id<qymcad_doc::ComponentRec>) -> Result<OtherBodies, Refusal> {
    let all: Vec<qymcad_kernel_port::BodyKey> =
        ctx.other_bodies(node)?.into_iter().map(|body| ctx.held(body)).collect::<Result<_, _>>()?;
    let first = *all.first().ok_or_else(|| RebuildRefusal::PartHasNoBody { part }.of_node(node))?;
    Ok(OtherBodies { first, rest: all.get(1..).map(<[_]>::to_vec).unwrap_or_default() })
}

/// The body of another part reflected through a plane through its origin.
pub(super) fn mirror_part(ctx: &Ctx<'_>, node: Id<Node>, f: &MirrorPartFeature) -> Result<Asked, Refusal> {
    let OtherBodies { first: body, rest: with } = other_bodies(ctx, node, f.source)?;
    let plane = Plane { origin: Point3::ORIGIN, normal: f.normal };
    let work = Work::Mirror(MirrorAsk { plane, of: MirrorOf::Body { keeps: MirrorKeeps::Image }, with });
    Ok(Asked::on(Some(body), work).named(RoleSources::Image { names: ImageNames::Source }).parting())
}

/// The body of another part repeated one to one.
pub(super) fn instance(ctx: &Ctx<'_>, node: Id<Node>, f: InstanceFeature) -> Result<Asked, Refusal> {
    let OtherBodies { first: body, rest: with } = other_bodies(ctx, node, f.source)?;
    let work = Work::Move(MoveAsk { by: Placement::IDENTITY, names: qymcad_kernel_port::MovedNames::Kept, with });
    Ok(Asked::on(Some(body), work).named(RoleSources::Image { names: ImageNames::Instance }).parting())
}

/// A solid of an imported exact file, at the scale the node gives.
pub(super) fn import(ctx: &Ctx<'_>, node: Id<Node>, f: &ImportFeature) -> Result<Asked, Refusal> {
    let shape = import_shape(ctx, ImportOf { source: f.source, solid: f.solid.index })?;
    let scale = ctx.share(node, FeatureField::Scale)?;
    Ok(Asked::on(None, Work::LandImport(ImportAsk { shape, scale })))
}

/// The mesh of the body `source` made lighter within `within`, as the pass makes one ([`Ctx::lighter`]).
fn lighter_mesh(ctx: &Ctx<'_>, source: BodyRef, within: Length) -> Result<Arc<Mesh>, Refusal> {
    ctx.body(BodyKey::from(source))?.lighter(within, ctx.lighter).ok_or(Refusal {
        cause: RefusalCode::Kernel(KernelRefusal { op: OpKind::Recognise, reason: RefusalReason::Stopped }),
        at: RefusalPlace::Whole,
    })
}

/// A mesh body made a solid of flat faces.
pub(super) fn mesh_solid(ctx: &Ctx<'_>, node: Id<Node>, f: &MeshSolidFeature) -> Result<Asked, Refusal> {
    let mesh = lighter_mesh(ctx, f.source, ctx.length(node, FeatureField::Simplify)?)?;
    Ok(Asked::on(None, Work::FromMesh(MeshAsk { mesh })))
}

/// A mesh body recognised into exact surfaces.
pub(super) fn mesh_recognised(ctx: &Ctx<'_>, node: Id<Node>, f: &MeshRecognisedFeature) -> Result<Asked, Refusal> {
    let within = ctx.length(node, FeatureField::Simplify)?;
    let mesh = lighter_mesh(ctx, f.source, within)?;
    let work = Work::Recognise(RecogniseAsk {
        mesh,
        tolerance: ctx.share(node, FeatureField::RecogniseTolerance)?,
        sharp: ctx.angle(node, FeatureField::SharpAngle)?,
        within: Length::mm(within.mm.max(0.0)),
    });
    Ok(Asked::on(None, work))
}

/// THE BODIES A NODE STANDS MESHES AS, with no kernel: each body and how it stands, in the order of the node's slots.
pub(crate) struct MeshStands {
    pub(crate) stands: Vec<MeshStand>,
    /// The names its references were carried onto.
    pub(crate) found: Vec<Found>,
}

/// A body a node stands again, and how.
#[derive(Clone, Copy)]
pub(crate) struct MeshStand {
    pub(crate) of: BodyKey,
    pub(crate) by: StandsBy,
}

/// How a node stands a body again.
#[derive(Clone, Copy)]
pub(crate) enum StandsBy {
    /// As it is, under its own names: a part repeated one to one.
    Itself,
    /// Carried by the map under its own names, as the kernel names a body moved and an image reflected.
    Carried(Affine3),
    /// A copy beside it, its faces named apart from those copied.
    Copy(CopyOf),
}

/// A copy of a body: where it stands, and its number among the copies, from 1 - the body copied is number 0.
#[derive(Clone, Copy)]
pub(crate) struct CopyOf {
    pub(crate) by: Affine3,
    pub(crate) number: u16,
}

/// WHAT `node` MAKES OF MESH BODIES WITH NO KERNEL: a move, a mirror and an array of a whole body that is a mesh, a
/// mirrored part whose bodies are all meshes, a clone of a part of which one body is a mesh. The numbers, the plane,
/// the axis and the placements are read as the translation to the kernel reads them. `None` for every other node, which
/// the kernel builds or refuses ([`Ctx::held`]).
///
/// # Errors
///
/// The refusal of a number, a plane, an axis or a pattern too large; [`RebuildRefusal::MeshNotUnited`] for copies asked
/// united with the mesh; the kernel's own refusal of a pattern of one, given in its place.
pub(crate) fn mesh_stands(
    ctx: &Ctx<'_>,
    node: &Node,
    seat: Option<&ForeignSeat>,
) -> Result<Option<MeshStands>, Refusal> {
    let mesh = |source: BodyRef| ctx.is_mesh(BodyKey::from(source));
    let of = MeshNode { id: node.id, seat };
    let made = if let FeatureKind::Move(f) = &node.kind
        && mesh(f.source)
    {
        Some(moved(ctx, node.id, f)?)
    } else if let FeatureKind::Mirror(f) = &node.kind
        && f.features.is_empty()
        && mesh(f.source)
    {
        Some(mirrored(ctx, node.id, f)?)
    } else if matches!(&node.kind, FeatureKind::LinearArray(_) | FeatureKind::CircularArray(_)) {
        arrayed(ctx, &of, &node.kind)?
    } else {
        part_again(ctx, node)?
    };
    if made.is_some() {
        isolation(ctx, node)?;
    }
    Ok(made)
}

/// A node working on a mesh: its id and the seat its axis is read by.
struct MeshNode<'s> {
    id: Id<Node>,
    seat: Option<&'s ForeignSeat>,
}

/// The mesh the move `f` carries, itself or a copy beside it.
fn moved(ctx: &Ctx<'_>, node: Id<Node>, f: &MoveFeature) -> Result<MeshStands, Refusal> {
    let by = Affine3::from(move_placement(ctx, node)?);
    let by = match f.keeps {
        MoveKeeps::Moved => StandsBy::Carried(by),
        MoveKeeps::Both => StandsBy::Copy(CopyOf { by, number: 1 }),
    };
    Ok(MeshStands { stands: vec![MeshStand { of: BodyKey::from(f.source), by }], found: Vec::new() })
}

/// The mesh the mirror `f` reflects; its image united with it is refused.
fn mirrored(ctx: &Ctx<'_>, node: Id<Node>, f: &MirrorFeature) -> Result<MeshStands, Refusal> {
    if f.keeps == DocKeeps::Both {
        return Err(RebuildRefusal::MeshNotUnited.of_node(node));
    }
    let of = BodyKey::from(f.source);
    let read = feature_plane(ctx, &f.plane, || Ok(of))?;
    let by = StandsBy::Carried(Affine3::mirror(read.plane));
    Ok(MeshStands { stands: vec![MeshStand { of, by }], found: read.found })
}

/// The copies an array of the kind `kind` stands beside the mesh it repeats whole; `None` for one of features, or of an
/// exact body. Copies united with the mesh are refused.
fn arrayed(ctx: &Ctx<'_>, node: &MeshNode<'_>, kind: &FeatureKind) -> Result<Option<MeshStands>, Refusal> {
    let whole = |source: BodyRef, features: &[Id<Node>]| features.is_empty() && ctx.is_mesh(BodyKey::from(source));
    let apart = |keeps: ArrayKeeps| match keeps {
        ArrayKeeps::Apart => Ok(()),
        ArrayKeeps::United => Err(RebuildRefusal::MeshNotUnited.of_node(node.id)),
    };
    if let FeatureKind::LinearArray(f) = kind
        && whole(f.source, &f.features)
    {
        apart(f.keeps)?;
        return copies_apart(node.id, f.source, linear_copies(ctx, node.id, f)?).map(Some);
    }
    if let FeatureKind::CircularArray(f) = kind
        && whole(f.source, &f.features)
    {
        apart(f.keeps)?;
        return copies_apart(node.id, f.source, circular_copies(ctx, node.id, f, node.seat)?).map(Some);
    }
    Ok(None)
}

/// The bodies of another part that `node` stands again, reflected or one to one, where they are meshes: a mirrored part
/// of exact bodies, and one of both kinds, goes to the kernel, which refuses the mesh in words. `None` for a node that
/// repeats no part.
fn part_again(ctx: &Ctx<'_>, node: &Node) -> Result<Option<MeshStands>, Refusal> {
    let by = if let FeatureKind::MirrorPart(f) = &node.kind {
        StandsBy::Carried(Affine3::mirror(Plane { origin: Point3::ORIGIN, normal: f.normal }))
    } else if let FeatureKind::Instance(_) = &node.kind {
        StandsBy::Itself
    } else {
        return Ok(None);
    };
    let bodies = ctx.other_bodies(node.id)?;
    let meshes = bodies.iter().filter(|body| ctx.is_mesh(**body)).count();
    let taken = match by {
        StandsBy::Itself => meshes > 0,
        StandsBy::Carried(_) | StandsBy::Copy(_) => meshes > 0 && meshes == bodies.len(),
    };
    let stands = bodies.into_iter().map(|of| MeshStand { of, by }).collect();
    Ok(taken.then_some(MeshStands { stands, found: Vec::new() }))
}

/// The copies `laid` of `source` that the node `node` stands beside it, the first placement being the body copied in
/// its own place. A pattern of the body alone is refused as the kernel refuses it.
fn copies_apart(node: Id<Node>, source: BodyRef, laid: Copies) -> Result<MeshStands, Refusal> {
    let Copies { copies, found } = laid;
    if copies.len() < 2 {
        let refused =
            KernelRefusal { op: OpKind::Pattern, reason: RefusalReason::NothingNamed { what: Named::Copies } };
        return Err(crate::ctx::kernel_refusal(refused, node));
    }
    let of = BodyKey::from(source);
    let stands = (0u16..).zip(copies).skip(1);
    let stands =
        stands.map(|(number, by)| MeshStand { of, by: StandsBy::Copy(CopyOf { by: Affine3::from(by), number }) });
    Ok(MeshStands { stands: stands.collect(), found })
}
