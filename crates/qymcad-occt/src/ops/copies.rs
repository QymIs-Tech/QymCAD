//! The operations that copy, place, split, combine or bring in whole bodies: split by a plane, pattern, mirror, move,
//! boolean, one solid taken, a mesh made solid, a mesh recognised, an imported solid raised from its bytes.

use std::sync::Arc;

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, FeatureCopy, FeaturePatternAsk, ImportAsk, InputBody, Joining, LandingNote, MeshAsk,
    MirrorAsk, MirrorKeeps, MirrorOf, MoveAsk, MovedNames, Named, PatternAsk, RecogniseAsk, RefusalReason, RoleSources,
    SplitAsk, TakeSolidAsk,
};

use qymcad_math::tol;

use super::{Made, OpCx, remembered, tool_volume};
use crate::bridge::{self, Combined, Context, Mirrored, MovedLabels, Precision, Refused, Shape};
use crate::memo::KeptUnder;
use crate::recognise;

/// The body split by a plane into one body of solids ordered along the plane's normal; the door judges the count.
pub(super) fn split_body(ocx: &mut OpCx<'_>, ask: &SplitAsk) -> Result<Made, Refused> {
    Ok(Made::plain(bridge::split_body(ocx.cx, ocx.source()?, ask.plane)?))
}

/// Copies of the body placed and united by one fuse, or the copies alone side by side.
pub(super) fn pattern(ocx: &mut OpCx<'_>, ask: &PatternAsk) -> Result<Made, Refused> {
    Ok(Made::plain(bridge::pattern(ocx.cx, ocx.source()?, &ask.copies, ask.joins)?))
}

/// What features did repeated at every placement of a pattern: per feature the material it added (the body after it
/// less the body before) and the material it took away (before less after), and every copy laid in turn as the
/// features would lay it there - for each copy, for each feature in order, its addition united with the body, then its
/// removal cut - so a copy's boss laid where an earlier copy's hole was fills it, as the feature built there would.
/// The first placement is the source, which holds the features already. Each copy is named as its instance of the
/// pattern. A feature that only cut adds nothing - the difference left nothing, refused as empty - and is skipped on
/// that side, as one that only added is on the other. Applied all additions first, then all removals, a boss of the
/// second copy over the first copy's hole came out holed (10 pi = 31.4 mm^3 short, the contract row
/// `a_boss_on_a_hole_of_the_copy_before_laid_copy_by_copy`). Fewer than two placements are refused as a pattern of a
/// body refuses them.
pub(super) fn feature_pattern(ocx: &mut OpCx<'_>, ask: &FeaturePatternAsk) -> Result<Made, Refused> {
    if ask.copies.len() < 2 {
        return Err(Refused::of(RefusalReason::NothingNamed { what: Named::Copies }, "feature-pattern"));
    }
    let mut changes: Vec<Met> = Vec::new();
    for feature in &ask.features {
        changes.extend(feature_changes(ocx, feature)?);
    }
    Ok(Made::plain(laid_copies(ocx, &ask.copies, &changes)?))
}

/// What a feature changed of its body, to lay on each copy: a feature with no body before it is laid whole; one that
/// changed a part of its body, what it added and what it took away.
fn feature_changes(ocx: &OpCx<'_>, feature: &FeatureCopy) -> Result<Vec<Met>, Refused> {
    let after = ocx.held(feature.after, InputBody::Tool)?;
    let Some(read) = feature.before else {
        let whole = bridge::moved(ocx.cx, after, qymcad_math::Placement::IDENTITY, MovedLabels::Kept)?;
        return Ok(vec![Met { shape: whole, joining: Joining::Add }]);
    };
    let before = ocx.held(read, InputBody::Tool)?;
    let added = difference(ocx, Combined { base: after, tool: before, joining: Joining::Cut })?;
    let removed = difference(ocx, Combined { base: before, tool: after, joining: Joining::Cut })?;
    // a feature changes a part of its body: a kernel that saw the body before and after it as apart (measured on a
    // cylinder recognised from a mesh: the difference came out as the whole body, 3890.2 of 3890.2 mm^3, and no
    // boolean found the two sharing any volume) or found no difference of a feature that changed the volume would
    // lose the feature without a word
    let lost = change_lost(ocx, Sides { before, after, added: added.as_ref(), removed: removed.as_ref() })?;
    if lost {
        return Err(Refused::of(RefusalReason::FeatureChangeNotFound, "feature-pattern/difference"));
    }
    let mut changes = Vec::new();
    changes.extend(added.map(|shape| Met { shape, joining: Joining::Add }));
    changes.extend(removed.map(|shape| Met { shape, joining: Joining::Cut }));
    Ok(changes)
}

/// The difference of a boolean; a difference that left nothing is no difference: refused as empty, it is `None`.
fn difference(ocx: &OpCx<'_>, pair: Combined<'_>) -> Result<Option<Shape>, Refused> {
    match bridge::boolean(ocx.cx, pair) {
        Ok(left) => Ok(Some(left)),
        Err(refused) if matches!(refused.reason(), RefusalReason::EmptyResult) => Ok(None),
        Err(refused) => Err(refused),
    }
}

/// The bodies before and after a feature and what it added and took away.
#[derive(Clone, Copy)]
struct Sides<'a> {
    before: &'a Shape,
    after: &'a Shape,
    added: Option<&'a Shape>,
    removed: Option<&'a Shape>,
}

/// Whether the change of a feature is lost: no difference found of a feature that changed the volume, or both
/// differences the whole body at once (a boss many times its block adds nearly the whole body after it and takes
/// nothing away).
fn change_lost(ocx: &OpCx<'_>, sides: Sides<'_>) -> Result<bool, Refused> {
    if sides.added.is_none() && sides.removed.is_none() {
        let was = bridge::volume(ocx.cx, sides.before, Precision::Exact)?;
        let is = bridge::volume(ocx.cx, sides.after, Precision::Exact)?;
        return Ok((was.mm3 - is.mm3).abs() > tol::VOLUME_FLOOR.mm3);
    }
    Ok(whole_of(ocx, sides.added, sides.after)? && whole_of(ocx, sides.removed, sides.before)?)
}

/// The changes laid on the source copy by copy, each copy named as its instance; features that changed nothing leave
/// the body as it stands.
fn laid_copies(ocx: &OpCx<'_>, copies: &[qymcad_math::Placement], changes: &[Met]) -> Result<Shape, Refused> {
    let mut placed = Vec::new();
    for (k, by) in copies.iter().enumerate().skip(1) {
        let copy = u32::try_from(k).map_err(|_| Refused::fault("feature-pattern/copy", "a copy past u32"))?;
        for change in changes {
            let shape = bridge::moved(ocx.cx, &change.shape, *by, MovedLabels::Instance(copy))?;
            placed.push(Met { shape, joining: change.joining });
        }
    }
    laid_in_turn(ocx, &placed)
}

/// THE CHANGES PLACED, LAID ON THE SOURCE IN TURN: each addition united, each removal cut, in the order given; none
/// leaves the source as it stands.
fn laid_in_turn(ocx: &OpCx<'_>, placed: &[Met]) -> Result<Shape, Refused> {
    let source = ocx.source()?;
    let mut body: Option<Shape> = None;
    for change in placed {
        let base = body.as_ref().unwrap_or(source);
        body = Some(bridge::boolean(ocx.cx, Combined { base, tool: &change.shape, joining: change.joining })?);
    }
    match body {
        Some(body) => Ok(body),
        None => bridge::moved(ocx.cx, source, qymcad_math::Placement::IDENTITY, MovedLabels::Kept),
    }
}

/// Whether `part` is the whole of `body` but a rough share of it: a difference that big means the kernel saw the body
/// before and after a feature as apart. `None` is no part.
fn whole_of(ocx: &OpCx<'_>, part: Option<&Shape>, body: &Shape) -> Result<bool, Refused> {
    let Some(part) = part else { return Ok(false) };
    let part = bridge::volume(ocx.cx, part, Precision::Exact)?;
    let body = bridge::volume(ocx.cx, body, Precision::Exact)?;
    Ok(part.mm3 >= (1.0 - tol::ROUGH_VOLUME.share) * body.mm3)
}

/// A difference of a feature and how its copies meet the body.
struct Met {
    /// The difference.
    shape: Shape,
    /// How its copies meet the body: united, or cut.
    joining: Joining,
}

/// The body mirrored; the image named as the recipe says, else as its source where it replaces it and as the second
/// instance where it stands beside it. Named as its source beside it, the groove of a threaded shaft and of its image
/// wore one name.
pub(super) fn mirror(ocx: &mut OpCx<'_>, ask: &MirrorAsk) -> Result<Made, Refused> {
    let image = match &ocx.roles.sources {
        RoleSources::Image { names } => *names,
        RoleSources::NodeOnly | RoleSources::Profile { .. } | RoleSources::Blend { .. } => ask.of.image_names(),
    };
    match &ask.of {
        MirrorOf::Body { keeps } => {
            let mirrored = Mirrored { plane: ask.plane, keeps: *keeps, image };
            let gathered = gathered(ocx, &ask.with)?;
            let source = gathered.as_ref().map_or_else(|| ocx.source(), Ok)?;
            Ok(Made::plain(bridge::mirror(ocx.cx, source, mirrored)?))
        }
        MirrorOf::Features { features } => {
            let mut changes: Vec<Met> = Vec::new();
            for feature in features {
                changes.extend(feature_changes(ocx, feature)?);
            }
            let mirrored = Mirrored { plane: ask.plane, keeps: MirrorKeeps::Image, image };
            Ok(Made::plain(laid_images(ocx, mirrored, &changes)?))
        }
    }
}

/// The changes of features reflected as `mirrored` says, each image alone, and laid on the source in turn.
fn laid_images(ocx: &OpCx<'_>, mirrored: Mirrored, changes: &[Met]) -> Result<Shape, Refused> {
    let mut placed = Vec::new();
    for change in changes {
        placed.push(Met { shape: bridge::mirror(ocx.cx, &change.shape, mirrored)?, joining: change.joining });
    }
    laid_in_turn(ocx, &placed)
}

/// The body moved: its faces named as they were, or - a copy standing beside the body it copies - named as the first
/// instance of a pattern of the same placement names them, apart from the original's.
pub(super) fn moved(ocx: &mut OpCx<'_>, ask: &MoveAsk) -> Result<Made, Refused> {
    let labels = match ask.names {
        MovedNames::Kept => MovedLabels::Kept,
        MovedNames::Apart => MovedLabels::Instance(1),
    };
    let gathered = gathered(ocx, &ask.with)?;
    let source = gathered.as_ref().map_or_else(|| ocx.source(), Ok)?;
    Ok(Made::plain(bridge::moved(ocx.cx, source, ask.by, labels)?))
}

/// The source with the held bodies `with` set beside it in one compound ([`bridge::gather`]): what a clone of a part
/// of several bodies moves or mirrors; `None` when `with` is empty, the source worked on as it is.
fn gathered(ocx: &OpCx<'_>, with: &[BodyKey]) -> Result<Option<Shape>, Refused> {
    if with.is_empty() {
        return Ok(None);
    }
    let mut bodies = vec![ocx.source()?];
    for key in with {
        bodies.push(ocx.held(*key, InputBody::Source)?);
    }
    bridge::gather(ocx.cx, &bodies).map(Some)
}

/// A boolean of the body with a held tool, the tool measured for the intent.
pub(super) fn boolean(ocx: &mut OpCx<'_>, ask: &BooleanAsk) -> Result<Made, Refused> {
    let base = ocx.source()?;
    let held = ocx.held(ask.tool, InputBody::Tool)?;
    // a tool of another part is met where that part stands in this one
    let moved = super::carried(ocx, held, ask.carry)?;
    let tool = moved.as_ref().unwrap_or(held);
    let volume = tool_volume(ocx.cx, tool)?;
    let shape = bridge::boolean(ocx.cx, Combined { base, tool, joining: ask.joining })?;
    Ok(Made::with_tool(shape, volume))
}

/// One solid of several as a body of its own.
pub(super) fn take_solid(ocx: &mut OpCx<'_>, ask: TakeSolidAsk) -> Result<Made, Refused> {
    Ok(Made::plain(bridge::take_solid(ocx.cx, ocx.source()?, ask.solid)?))
}

/// A mesh made a body of its flat faces, asked of the memo first: the preview and Enter ask it of the same mesh, and
/// the solid of 21 558 triangles is some 8 s of building, checking and naming.
pub(super) fn from_mesh(ocx: &mut OpCx<'_>, ask: &MeshAsk) -> Result<Made, Refused> {
    let cx = ocx.cx;
    remembered(ocx, KeptUnder::Solid(Arc::clone(&ask.mesh)), || of_a_mesh(cx, bridge::from_mesh(cx, &ask.mesh)?))
}

/// A mesh recognised into exact surfaces, the stop asked at least once per region.
pub(super) fn recognise(ocx: &mut OpCx<'_>, ask: &RecogniseAsk) -> Result<Made, Refused> {
    let asking = recognise::Asking { cx: ocx.cx, threads: ocx.threads, stop: ocx.stop };
    let shape = recognise::build(asking, &ocx.memo.recognised, ask)?;
    of_a_mesh(ocx.cx, shape)
}

/// The body `shape` made of a mesh, with the note of the sides it stays open along.
fn of_a_mesh(cx: &Context, shape: Shape) -> Result<Made, Refused> {
    let sides = bridge::kind(cx, &shape)?.counts.free_edges;
    let notes = if sides > 0 { vec![LandingNote::LeftOpen { sides }] } else { Vec::new() };
    Ok(Made { notes, ..Made::plain(shape) })
}

/// An imported solid raised from its bytes and brought in at its factor; the door lands it, cleaned or as it came.
pub(super) fn land_import(ocx: &mut OpCx<'_>, ask: &ImportAsk) -> Result<Made, Refused> {
    let raised = bridge::read_blob(ocx.cx, ask.shape.bytes())?;
    let factor = ask.scale.share;
    let shape = if (factor - 1.0).abs() > tol::VALUE { bridge::scaled(ocx.cx, &raised, factor)? } else { raised };
    let mut made = Made::plain(shape);
    made.scale = factor;
    Ok(made)
}
