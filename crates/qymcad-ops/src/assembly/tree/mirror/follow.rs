//! THE MIRROR OF A SUB-ASSEMBLY FOLLOWS ITS SOURCE: the image stands where the plane puts the source and holds a
//! mirrored part for every part with a body inside the source, each where the plane puts it, the joints, mates and
//! connectors between them and the patterns inside it, reflected - and nothing more, whenever the source changes, as
//! the copies of a pattern of clones follow theirs. Every place is read from the places the document holds, as a copy
//! of a pattern of clones reads them. The one job owned here: laying the image again to its source, for the mirror that
//! makes it and for every run after ([`match_mirror`]). A mirror made of parts of their own follows nothing, and is not
//! met here.

use qymcad_doc::{
    AnyId, CompPatternAxis, CompPatternLayout, CompPatternRec, CompRow, ComponentRec, CopiesMade, DocView, Edit,
    FeatureKind, Id, MirrorLink, Nest, Refusal,
};
use qymcad_math::{Placement, Plane, Point3, Unit3, tol};

use super::super::super::patterns;
use super::{
    Against, DerivedFacts, Image, Membership, Mirrored, MirroredPart, Placing, image_of, mirror_image, mirror_part,
    parts_with_body, reflected_layout, seen_world,
};
use crate::remove::{deletion, remove_all};
use crate::seen::recorded_world;
use crate::{Cascade, CompPatternSpec};

/// The mirror of a sub-assembly: the link of its image to its source, the plane of the mirror in the frame of the
/// assembly the image stands in, and what the image parts are.
#[derive(Clone, Copy, Debug)]
pub(in crate::assembly) struct MirrorPair {
    /// The sub-assembly mirrored and its image.
    pub(in crate::assembly) link: MirrorLink,
    /// The plane of the mirror in the frame of the assembly the image stands in.
    pub(in crate::assembly) plane: Plane,
    /// What the image parts are: mirrored parts linked to their sources, or parts of their own.
    pub(in crate::assembly) made: CopiesMade,
}

/// What a run does with what it cannot lay now (a place not read yet, an axis that stands nowhere, a write refused):
/// the mirror being made refuses it; a run after leaves the image as it is, and no run of the document is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::assembly) enum Unlaid {
    /// Refused: the mirror is being made.
    Refuse,
    /// Left as it is, for the next run: the mirror follows its source.
    Keep,
}

/// EVERY MIRROR OF A SUB-ASSEMBLY OF THE DOCUMENT with its plane ([`qymcad_doc::mirror_links`]): the plane its parts
/// keep, or, for a part that keeps none, the plane through the middle of the source and the image, square to the normal
/// of the part's mirror. An image whose plane cannot be read is left out.
pub(in crate::assembly) fn mirror_pairs(view: DocView<'_>, facts: &dyn DerivedFacts) -> Vec<MirrorPair> {
    let mut pairs = Vec::new();
    for link in qymcad_doc::mirror_links(view) {
        let kept = members(view, link).into_iter().find_map(|member| member.plane);
        let plane = kept.or_else(|| plane_between(view, facts, link));
        if let Some(plane) = plane {
            pairs.push(MirrorPair { link, plane, made: CopiesMade::Clones });
        }
    }
    pairs
}

/// The plane of the mirror `link` as the source and the image stand, in the frame of the assembly the image stands in:
/// through the middle of their origins, square to the normal of the first part's mirror carried into the world.
fn plane_between(view: DocView<'_>, facts: &dyn DerivedFacts, link: MirrorLink) -> Option<Plane> {
    let world = |id: Id<ComponentRec>| recorded_world(view, AnyId::Component(id)).ok();
    let member = members(view, link).into_iter().next()?;
    let part = seen_world(view, facts, AnyId::Component(member.image.source)).ok()?;
    let normal = part.rotation.apply_unit(member.normal);
    let source = world(link.source)?;
    let image = world(link.image)?;
    let origin = source.point(Point3::ORIGIN).lerp(image.point(Point3::ORIGIN), 0.5);
    Some(Plane { origin, normal }.moved(holder(view, link.image)?.inverse()))
}

/// Where the assembly holding `image` stands in the world by the places the document holds: the frame the plane of its
/// mirror is kept in; the world for an image at the root.
fn holder(view: DocView<'_>, image: Id<ComponentRec>) -> Option<Placement> {
    match view.component(image)?.parent {
        Some(parent) => recorded_world(view, AnyId::Component(parent)).ok(),
        None => Some(Placement::IDENTITY),
    }
}

/// A mirrored part of an image: the image, and the normal and the plane its node keeps.
struct Member {
    image: Image,
    normal: Unit3,
    plane: Option<Plane>,
}

/// The mirrored parts of the image of `link` ([`qymcad_doc::mirror_members`]).
fn members(view: DocView<'_>, link: MirrorLink) -> Vec<Member> {
    qymcad_doc::mirror_members(view, link)
        .into_iter()
        .filter_map(|id| {
            let node = view.node(id)?;
            let FeatureKind::MirrorPart(record) = &node.kind else { return None };
            let image = Image { source: record.source, part: node.part, node: id };
            Some(Member { image, normal: record.normal, plane: record.plane })
        })
        .collect()
}

/// Where the image of a mirror is laid: the plane in the world, the image sub-assembly as the mirror lays it, the
/// patterns inside the source and the parts with a body that are no copy of them.
struct Laying {
    plane: Plane,
    frame: Placement,
    inner: Vec<CompPatternRec>,
    wanted: Vec<Id<ComponentRec>>,
}

/// What a step of [`match_mirror`] works with.
#[derive(Clone, Copy)]
struct Step<'s> {
    pair: &'s MirrorPair,
    laying: &'s Laying,
    facts: &'s dyn DerivedFacts,
    unlaid: Unlaid,
}

/// THE IMAGE OF `pair` LAID AGAIN TO ITS SOURCE, by the places the document holds: the image sub-assembly stands at the
/// reflection of the source; a part with a body added inside the source (a copy of a pattern inside it left to its
/// pattern) gets its mirrored part, and every image part stands at the reflection of its source within [`tol::WELD`];
/// an image part whose source is gone or holds no body, and a part of the image no mirror makes, go by the one delete
/// policy; the joints, mates and connectors between the image parts are the source's, reflected; every pattern inside
/// the source has its pattern over the image, its layout reflected. A run that finds the image as its source asks
/// writes nothing. What was made is answered.
///
/// # Errors
///
/// With [`Unlaid::Refuse`], the refusal of a write, a place not read and a pattern whose axis stands nowhere
/// (`mirror-pattern-not-laid`); with [`Unlaid::Keep`], none - the image is left as it is.
pub(in crate::assembly) fn match_mirror(
    edit: &mut Edit<'_>,
    pair: &MirrorPair,
    facts: &dyn DerivedFacts,
    unlaid: Unlaid,
) -> Result<Vec<AnyId>, Refusal> {
    let Some(laying) = kept(laying_of(edit.view().as_view(), pair), unlaid)?.flatten() else { return Ok(Vec::new()) };
    let step = Step { pair, laying: &laying, facts, unlaid };
    kept(stand_image(edit, step), unlaid)?;
    let mut images = members(edit.view().as_view(), pair.link).into_iter().map(|member| member.image).collect();
    kept(drop_gone(edit, step, &mut images), unlaid)?;
    kept(follow_places(edit, step, &images), unlaid)?;
    let mut made = kept(add_new(edit, step, &mut images), unlaid)?.unwrap_or_default();
    let joints = super::super::matched::match_joints(edit, &images, Placing::Reflected(facts));
    made.extend(kept(joints, unlaid)?.unwrap_or_default());
    made.extend(kept(match_patterns(edit, step, &images), unlaid)?.unwrap_or_default());
    Ok(made)
}

/// `result` as [`Unlaid`] asks: a refusal passed on when the mirror is being made, swallowed - nothing answered - on a
/// run after.
fn kept<T>(result: Result<T, Refusal>, unlaid: Unlaid) -> Result<Option<T>, Refusal> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(refusal) if unlaid == Unlaid::Refuse => Err(refusal),
        Err(_) => Ok(None),
    }
}

/// Where the image of `pair` is laid ([`Laying`]); `None` when the source or the image is gone.
fn laying_of(view: DocView<'_>, pair: &MirrorPair) -> Result<Option<Laying>, Refusal> {
    let MirrorLink { source, image, .. } = pair.link;
    if view.component(source).is_none() || view.component(image).is_none() {
        return Ok(None);
    }
    let source_world = recorded_world(view, AnyId::Component(source))?;
    let Some(holding) = holder(view, image) else { return Ok(None) };
    let plane = pair.plane.moved(holding);
    let frame = mirror_image(source_world, plane).world;
    let inner: Vec<CompPatternRec> = view
        .comp_patterns()
        .iter()
        .filter(|p| view.components().within(Nest { inner: p.parent, outer: source }))
        .cloned()
        .collect();
    let copies: Vec<Id<ComponentRec>> = inner.iter().flat_map(|p| p.copies.iter().copied()).collect();
    let wanted = parts_with_body(view, source).into_iter().filter(|part| !copies.contains(part)).collect();
    Ok(Some(Laying { plane, frame, inner, wanted }))
}

/// The image sub-assembly stood at the reflection of its source: the mirror places it, not the person.
fn stand_image(edit: &mut Edit<'_>, step: Step<'_>) -> Result<(), Refusal> {
    let view = edit.view().as_view();
    let image = step.pair.link.image;
    let Some(record) = view.component(image) else { return Ok(()) };
    let parent = match record.parent {
        Some(parent) => recorded_world(view, AnyId::Component(parent))?,
        None => Placement::IDENTITY,
    };
    let placement = step.laying.frame.then(parent.inverse());
    if !record.placement.same_as(placement, tol::WELD) {
        edit.components().set_placement(image, placement)?;
    }
    Ok(())
}

/// The image parts whose source is no longer wanted, and the parts of the image no mirror makes (a mirrored part whose
/// node went), taken by the one delete policy; `images` keeps the others.
fn drop_gone(edit: &mut Edit<'_>, step: Step<'_>, images: &mut Vec<Image>) -> Result<(), Refusal> {
    let view = edit.view().as_view();
    let wanted = &step.laying.wanted;
    let image = step.pair.link.image;
    let laid: Vec<Id<ComponentRec>> =
        view.comp_patterns().iter().filter(|p| p.parent == image).flat_map(|p| p.copies.iter().copied()).collect();
    let mut gone: Vec<AnyId> =
        images.iter().filter(|one| !wanted.contains(&one.source)).map(|one| AnyId::Component(one.part)).collect();
    gone.extend(
        view.components()
            .children(image)
            .filter(|child| !laid.contains(&child.id) && !images.iter().any(|one| one.part == child.id))
            .map(|child| AnyId::Component(child.id)),
    );
    if gone.is_empty() {
        return Ok(());
    }
    let doomed = deletion(view, &gone, Cascade::Alone);
    remove_all(edit, &doomed)?;
    images.retain(|one| wanted.contains(&one.source));
    Ok(())
}

/// Every image part stood at the reflection of where its source stands, written only where it stands off it by more
/// than [`tol::WELD`]: the source moved, the image follows.
fn follow_places(edit: &mut Edit<'_>, step: Step<'_>, images: &[Image]) -> Result<(), Refusal> {
    for one in images {
        let view = edit.view().as_view();
        let world = recorded_world(view, AnyId::Component(one.source))?;
        let placement = mirror_image(world, step.laying.plane).world.then(step.laying.frame.inverse());
        let standing = view.component(one.part).map(|part| part.placement);
        if standing.is_some_and(|standing| !standing.same_as(placement, tol::WELD)) {
            edit.components().set_placement(one.part, placement)?;
        }
    }
    Ok(())
}

/// A mirrored part for every wanted part with none ([`mirror_part`]), added to `images`; what was made is answered.
fn add_new(edit: &mut Edit<'_>, step: Step<'_>, images: &mut Vec<Image>) -> Result<Vec<AnyId>, Refusal> {
    let mut made = Vec::new();
    for &part in &step.laying.wanted {
        if image_of(images, part).is_some() {
            continue;
        }
        let source_world = recorded_world(edit.view().as_view(), AnyId::Component(part))?;
        let member = MirroredPart {
            source: part,
            source_world,
            into: step.pair.link.image,
            frame: step.laying.frame,
            plane: step.laying.plane,
            member: Some(Membership { of: step.pair.link.source, plane: step.pair.plane }),
            made: step.pair.made,
        };
        let one = mirror_part(edit, step.facts, &member)?;
        images.push(one.image);
        made.extend(one.made);
    }
    Ok(made)
}

/// The patterns of the image laid to the patterns inside the source ([`match_mirror`]): paired by the image of the
/// source copied and what the copies are; a layout reflected again written only where it differs ([`holds_layout`]) -
/// the datum axes it stands on found on the image, not made twice; an image pattern whose source pattern is gone goes.
/// What was made is answered.
fn match_patterns(edit: &mut Edit<'_>, step: Step<'_>, images: &[Image]) -> Result<Vec<AnyId>, Refusal> {
    let mut made = Vec::new();
    let image = step.pair.link.image;
    let mut standing: Vec<CompPatternRec> =
        edit.view().comp_patterns().iter().filter(|p| p.parent == image).cloned().collect();
    for pattern in &step.laying.inner {
        let Some(source_image) = image_of(images, pattern.source) else { continue };
        let partner = standing
            .iter()
            .position(|p| p.source == source_image.part && p.made == pattern.made)
            .map(|at| standing.remove(at));
        let mirrored = Mirrored { plane: step.laying.plane, images, facts: step.facts };
        let Some(laid) = kept(reflected_layout(edit, pattern, mirrored), step.unlaid)? else { continue };
        made.extend(laid.made);
        let spec =
            CompPatternSpec { pattern: None, source: source_image.part, layout: laid.layout, made: pattern.made };
        made.extend(pattern_written(edit, spec, partner.as_ref())?);
    }
    for extra in standing {
        let _gone = super::super::super::remove_records(edit, AnyId::CompPattern(extra.id), Cascade::Alone)?;
    }
    Ok(made)
}

/// The pattern of the image `spec` asks written over `partner`, the image pattern paired with it: nothing where it
/// holds the layout asked ([`holds_layout`]), the layout written in its place where it does not, a pattern made where
/// there is none. What was made is answered.
fn pattern_written(
    edit: &mut Edit<'_>,
    spec: CompPatternSpec,
    partner: Option<&CompPatternRec>,
) -> Result<Vec<AnyId>, Refusal> {
    match partner {
        Some(partner) if holds_layout(Against { standing: &partner.layout, wanted: &spec.layout }) => Ok(Vec::new()),
        Some(partner) => {
            let _written = patterns::apply(edit, &CompPatternSpec { pattern: Some(partner.id), ..spec })?;
            Ok(Vec::new())
        }
        None => Ok(patterns::apply(edit, &spec)?.made),
    }
}

/// WHETHER THE LAYOUT `standing` HOLDS WHAT `wanted` ASKS: alike, a fixed line within [`tol::WELD`] of its place and
/// [`tol::PARALLEL`] of its way, as a direction of a row - the lines a mirror reads off the derived data round in their
/// last digits, and a run that finds them so writes nothing.
fn holds_layout(asked: Against<'_, CompPatternLayout>) -> bool {
    let Against { standing, wanted } = asked;
    match standing {
        CompPatternLayout::Linear(rows) => {
            let CompPatternLayout::Linear(wanted_rows) = wanted else { return false };
            let rows_asked = wanted_rows.by_direction();
            rows.by_direction().iter().all(|one| {
                rows_asked.iter().any(|other| {
                    other.direction == one.direction && holds_row(Against { standing: one.row, wanted: other.row })
                })
            })
        }
        CompPatternLayout::Circular { axis, angle, count } => {
            let CompPatternLayout::Circular { axis: wanted_axis, angle: wanted_angle, count: wanted_count } = wanted
            else {
                return false;
            };
            holds_axis(Against { standing: axis, wanted: wanted_axis })
                && angle == wanted_angle
                && count == wanted_count
        }
    }
}

/// Whether the row `standing` holds what `wanted` asks ([`holds_layout`]).
fn holds_row(asked: Against<'_, CompRow>) -> bool {
    let Against { standing, wanted } = asked;
    let along = match &standing.along {
        Some(line) => wanted.along.as_ref().is_some_and(|other| holds_axis(Against { standing: line, wanted: other })),
        None => wanted.along.is_none(),
    };
    along
        && same_way(Against { standing: &standing.direction, wanted: &wanted.direction })
        && standing.step == wanted.step
        && standing.count == wanted.count
}

/// Whether the line `standing` holds what `wanted` asks ([`holds_layout`]): a fixed line by its place and way, any
/// other as it is.
fn holds_axis(asked: Against<'_, CompPatternAxis>) -> bool {
    let Against { standing, wanted } = asked;
    if let CompPatternAxis::Fixed { origin, direction } = standing
        && let CompPatternAxis::Fixed { origin: at, direction: way } = wanted
    {
        return origin.distance(*at) <= tol::WELD.mm && same_way(Against { standing: direction, wanted: way });
    }
    standing == wanted
}

/// Whether two directions run the same way within [`tol::PARALLEL`].
fn same_way(asked: Against<'_, Unit3>) -> bool {
    let a = asked.standing.get();
    let b = asked.wanted.get();
    a.dot(b) > 0.0 && a.cross(b).length() <= tol::PARALLEL.sin()
}
