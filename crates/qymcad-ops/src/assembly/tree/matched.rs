//! THE COPY OF A SUB-ASSEMBLY MADE TO MATCH ITS SOURCE: a copy a pattern of a sub-assembly lays as clones holds what
//! its source holds - every part with a body cloned, every assembly again, standing where they stand in the source,
//! every joint, mate and connector between its parts, every pattern inside it - and nothing more, whenever the source
//! changes, as every occurrence of one definition follows it. The insides of a copy are
//! its source's: an edit of them is refused in words that send the person to the source ([`copy_guard`]); a copy may
//! be shown or hidden part by part, and a part of it joined to a part outside it. Nothing is saved for it: the copy is
//! paired with its source again on every run. The one job owned here: a copy matched to its source, and kept so.

use qymcad_doc::{
    AnyId, CompPatternRec, ComponentKind, ComponentRec, ConnectorLife, ConnectorRec, CopiesMade, DocView, Edit,
    Grounding, Id, JointRec, MateKind, MateRec, NameKind, Nest, Refusal, Visibility,
};
use qymcad_phrase::{Phrase, key};

use super::cloned::{AssemblyImage, Cloning};
use super::mirror::{
    Against, Image, PlaceRead, Placing, connector_on_image, holds_connector, image_of, mate_connectors, mate_on_images,
    mate_over,
};
use super::{CopyAt, clone_origin, clone_part};
use crate::naming::auto_name;
use crate::{AssemblyOp, Cascade, DerivedFacts};

/// A sub-assembly and a copy of it.
#[derive(Clone, Copy)]
pub(in crate::assembly) struct Pair {
    /// The sub-assembly copied.
    pub(in crate::assembly) source: Id<ComponentRec>,
    /// Its copy.
    pub(in crate::assembly) copy: Id<ComponentRec>,
}

/// THE COPY OF `pair` MADE TO MATCH ITS SOURCE ([`self`]): its tree of parts and assemblies, then the joints, mates and
/// connectors between its parts, then the patterns inside it. Run twice it writes nothing the second time. What it made
/// is answered.
///
/// # Errors
///
/// The refusal of a write: a component, a node, a joint or a pattern made or taken away.
pub(in crate::assembly) fn match_source(
    edit: &mut Edit<'_>,
    pair: Pair,
    facts: &dyn DerivedFacts,
) -> Result<Vec<AnyId>, Refusal> {
    let mut cloning = Cloning::default();
    let mut made = Vec::new();
    match_tree(edit, pair, &mut cloning, &mut made)?;
    made.extend(match_joints(edit, &cloning.parts, Placing::Kept)?);
    made.extend(super::cloned::match_patterns(edit, &cloning, facts)?);
    Ok(made)
}

/// The components a level of the tree is matched over: the children of `assembly` but the copies a pattern laid (laid
/// again by the pattern carried) and the parts with no body of their own.
fn matched_children(view: DocView<'_>, assembly: Id<ComponentRec>) -> Vec<ComponentRec> {
    let laid: Vec<Id<ComponentRec>> = view.comp_patterns().iter().flat_map(|p| p.copies.iter().copied()).collect();
    view.components()
        .children(assembly)
        .filter(|c| !laid.contains(&c.id))
        .filter(|c| c.kind == ComponentKind::Assembly || view.timeline().builds_body(c.id))
        .cloned()
        .collect()
}

/// The child of the copy that stands for the child `source` of the source, taken out of `copies`: of the same kind, a
/// part repeating the part `source` repeats ([`clone_origin`]); of several, the one at the same place in the order (the
/// order is kept matching), then the one of the same name, then the first.
fn take_partner(view: DocView<'_>, source: &ComponentRec, copies: &mut Vec<ComponentRec>) -> Option<ComponentRec> {
    let origin = clone_origin(view, source.id);
    let repeats = |copy: &ComponentRec| match copy.kind {
        ComponentKind::Assembly => source.kind == ComponentKind::Assembly,
        ComponentKind::Part => {
            source.kind == ComponentKind::Part && clone_origin(view, copy.id) == origin && copy.id != source.id
        }
    };
    let candidates: Vec<usize> = (0..copies.len()).filter(|at| copies.get(*at).is_some_and(repeats)).collect();
    let same = |at: &&usize, pick: &dyn Fn(&ComponentRec) -> bool| copies.get(**at).is_some_and(pick);
    let at = candidates
        .iter()
        .find(|at| same(at, &|c| c.order == source.order))
        .or_else(|| candidates.iter().find(|at| same(at, &|c| c.name == source.name)))
        .or_else(|| candidates.first())
        .copied()?;
    Some(copies.remove(at))
}

/// THE TREE OF THE COPY MATCHED TO THE SOURCE'S, level by level: each child of the source paired with a child of the
/// copy ([`take_partner`]) and brought in line with it - its name, place in the order, placement and grounding; its
/// visibility is the copy's own - one with no partner cloned in, a part with a body as a clone of it, an assembly
/// again; a child of the copy with no partner, or a part that repeats nothing any more, taken away by the one delete
/// policy. Each pair goes into `cloning`; what was made into `made`.
fn match_tree(edit: &mut Edit<'_>, pair: Pair, cloning: &mut Cloning, made: &mut Vec<AnyId>) -> Result<(), Refusal> {
    cloning.assemblies.push(AssemblyImage { source: pair.source, copy: pair.copy });
    let view = edit.view().as_view();
    let sources = matched_children(view, pair.source);
    let mut copies = matched_children(view, pair.copy);
    for child in sources {
        let partner = partner_in_line(edit, &child, &mut copies)?;
        let at = ChildAt { child: &child, partner, into: pair.copy };
        match child.kind {
            ComponentKind::Assembly => {
                let copy = assembly_matched(edit, at, made)?;
                match_tree(edit, Pair { source: child.id, copy }, cloning, made)?;
            }
            ComponentKind::Part => cloning.parts.push(part_matched(edit, at, made)?),
        }
    }
    for extra in copies {
        let _gone = super::super::remove_records(edit, AnyId::Component(extra.id), Cascade::Alone)?;
    }
    Ok(())
}

/// A child of the source matched in the copy: the child, the child of the copy paired with it, and the copy's assembly
/// it stands in.
#[derive(Clone, Copy)]
struct ChildAt<'c> {
    child: &'c ComponentRec,
    partner: Option<Id<ComponentRec>>,
    into: Id<ComponentRec>,
}

/// The assembly of the copy standing for the assembly `at.child`: its partner, or a new one made into `made`.
fn assembly_matched(edit: &mut Edit<'_>, at: ChildAt<'_>, made: &mut Vec<AnyId>) -> Result<Id<ComponentRec>, Refusal> {
    if let Some(partner) = at.partner {
        return Ok(partner);
    }
    let new = assembly_of(edit, at.child, at.into)?;
    made.push(AnyId::Component(new));
    Ok(new)
}

/// The clone in the copy of the part `at.child`: its partner where it repeats a part, else a clone laid anew - the
/// partner that repeats nothing any more taken away first - made into `made`.
fn part_matched(edit: &mut Edit<'_>, at: ChildAt<'_>, made: &mut Vec<AnyId>) -> Result<Image, Refusal> {
    let node = at.partner.and_then(|p| edit.view().as_view().timeline().instance_of(p)).map(|n| n.id);
    if let Some(part) = at.partner
        && let Some(node) = node
    {
        return Ok(Image { source: at.child.id, part, node });
    }
    // a part of the copy that repeats nothing any more is laid again
    if let Some(part) = at.partner {
        let _gone = super::super::remove_records(edit, AnyId::Component(part), Cascade::Alone)?;
    }
    let image = clone_of(edit, at.child, at.into)?;
    made.push(AnyId::Component(image.part));
    Ok(image)
}

/// The child of the copy standing for the child `child` of the source, taken out of `copies` ([`take_partner`]) and
/// brought in line with it ([`in_line`]); none where the copy holds none.
fn partner_in_line(
    edit: &mut Edit<'_>,
    child: &ComponentRec,
    copies: &mut Vec<ComponentRec>,
) -> Result<Option<Id<ComponentRec>>, Refusal> {
    let Some(partner) = take_partner(edit.view().as_view(), child, copies) else { return Ok(None) };
    in_line(edit, Partners { source: child, copy: &partner })?;
    Ok(Some(partner.id))
}

/// A child of the source and the child of the copy standing for it.
#[derive(Clone, Copy)]
struct Partners<'c> {
    source: &'c ComponentRec,
    copy: &'c ComponentRec,
}

/// The child of a copy brought in line with the child of the source it stands for: its name, its place in the order,
/// its placement and its grounding, written only where they differ.
fn in_line(edit: &mut Edit<'_>, partners: Partners<'_>) -> Result<(), Refusal> {
    let Partners { source, copy } = partners;
    let mut components = edit.components();
    if copy.name != source.name {
        components.set_name(copy.id, source.name.clone())?;
    }
    if copy.order != source.order {
        components.set_order(copy.id, source.order)?;
    }
    if copy.placement != source.placement {
        components.set_placement(copy.id, source.placement)?;
    }
    if copy.grounding != source.grounding {
        components.set_grounding(copy.id, source.grounding)?;
    }
    Ok(())
}

/// A new assembly in `into` standing for the assembly `source`: named, ordered, placed and shown as it, free - the
/// copy of a sub-assembly a pattern lays, and an assembly inside one.
pub(in crate::assembly) fn assembly_of(
    edit: &mut Edit<'_>,
    source: &ComponentRec,
    into: Id<ComponentRec>,
) -> Result<Id<ComponentRec>, Refusal> {
    let assembly = ComponentRec {
        id: edit.new_id(),
        name: source.name.clone(),
        kind: ComponentKind::Assembly,
        parent: Some(into),
        order: source.order,
        placement: source.placement,
        visibility: source.visibility,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    edit.components().insert(assembly)
}

/// A clone in `into` of the part `source` ([`clone_part`] of the part it repeats): named, ordered and placed as it,
/// shown or hidden, fixed or free as it stands.
fn clone_of(edit: &mut Edit<'_>, source: &ComponentRec, into: Id<ComponentRec>) -> Result<Image, Refusal> {
    let origin = clone_origin(edit.view().as_view(), source.id);
    let at =
        CopyAt { source: origin, into, name: source.name.clone(), order: source.order, placement: source.placement };
    let cloned = clone_part(edit, at)?;
    let mut components = edit.components();
    if source.visibility != Visibility::Shown {
        components.set_visibility(cloned.part, source.visibility)?;
    }
    if source.grounding != Grounding::Free {
        components.set_grounding(cloned.part, source.grounding)?;
    }
    Ok(Image { source: source.id, part: cloned.part, node: cloned.node })
}

/// A connector of the source and the connector of the copy standing for it.
#[derive(Clone, Copy)]
struct ConnectorPair {
    source: Id<ConnectorRec>,
    copy: Id<ConnectorRec>,
}

/// What the source and the copy hold between the parts paired.
struct Between {
    /// The joints between two parts of the source.
    joints: Vec<JointRec>,
    /// The mates wholly over parts of the source.
    mates: Vec<MateRec>,
    /// The joints between two parts of the copy, those still to be paired.
    copy_joints: Vec<JointRec>,
    /// The mates wholly over parts of the copy, those still to be paired.
    copy_mates: Vec<MateRec>,
    /// The connectors on parts of the copy, those still to be paired.
    copy_connectors: Vec<ConnectorRec>,
}

/// What the source and the copy hold between the parts `images` pairs, read once before anything is written.
fn between(view: DocView<'_>, images: &[Image]) -> Between {
    let source_part = |part: Id<ComponentRec>| image_of(images, part).is_some();
    let copy_part = |part: Id<ComponentRec>| images.iter().any(|image| image.part == part);
    let on_source = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| source_part(c.owner));
    let on_copy = |c: Id<ConnectorRec>| view.connector(c).is_some_and(|c| copy_part(c.owner));
    // a connector a joint or a mate reaching outside the copy stands on is that joint's, never one of the copy's
    let outside_joint = |j: &&JointRec| on_copy(j.first) != on_copy(j.second);
    let mut to_outside: Vec<Id<ConnectorRec>> =
        view.joints().iter().filter(outside_joint).flat_map(|j| [j.first, j.second]).collect();
    to_outside.extend(
        view.mates().iter().filter(|m| !mate_over(view, &m.kind, &copy_part)).flat_map(|m| mate_connectors(&m.kind)),
    );
    Between {
        joints: view.joints().iter().filter(|j| on_source(j.first) && on_source(j.second)).cloned().collect(),
        mates: view.mates().iter().filter(|m| mate_over(view, &m.kind, &source_part)).cloned().collect(),
        copy_joints: view.joints().iter().filter(|j| on_copy(j.first) && on_copy(j.second)).cloned().collect(),
        copy_mates: view.mates().iter().filter(|m| mate_over(view, &m.kind, &copy_part)).cloned().collect(),
        copy_connectors: view
            .connectors()
            .iter()
            .filter(|c| copy_part(c.owner) && !to_outside.contains(&c.id))
            .cloned()
            .collect(),
    }
}

/// THE JOINTS, MATES AND CONNECTORS BETWEEN THE PARTS OF A COPY MATCHED TO THE SOURCE'S over the pairs of parts
/// `images` - the clones of a sub-assembly (`placing` as it stands) or the images of its mirror (reflected): every
/// connector of a source part that stands alone or that a joint or a mate laid again stands on has its copy on the
/// part's image ([`connector_on_image`]), one on the same element with other numbers written in its place; every
/// joint between two source parts its copy between their images, one between the same connectors with another kind
/// or slots written in its place, so what stands on it stays; every mate all of whose parts are paired its copy, one
/// of the same kind over other parts written in its place. What the copy holds between its parts that the source does
/// not is taken away; a joint or a connector reaching a part outside the copy stays. The one carrier of the joints of
/// a sub-assembly onto its copies, made once (a mirror) or kept matching (a clone). What was made is answered.
///
/// # Errors
///
/// The refusal of a write.
pub(in crate::assembly) fn match_joints(
    edit: &mut Edit<'_>,
    images: &[Image],
    placing: Placing<'_>,
) -> Result<Vec<AnyId>, Refusal> {
    let mut held = between(edit.view().as_view(), images);
    let mut made = Vec::new();
    let pairs = match_connectors(edit, images, placing, &mut held, &mut made)?;
    made.extend(match_joint_records(edit, &pairs, &mut held)?);
    made.extend(match_mates(edit, images, &pairs, &mut held)?);
    sweep(edit, &held)?;
    Ok(made)
}

/// The copy of a connector of the source among `pairs`.
fn copy_in(pairs: &[ConnectorPair], connector: Id<ConnectorRec>) -> Option<Id<ConnectorRec>> {
    pairs.iter().find(|p| p.source == connector).map(|p| p.copy)
}

/// The joints between parts of the source, each paired with its copy ([`match_joints`]): an equal one kept, one
/// between the same connectors written in its place, else one made. Those of the copy left unpaired stay in `held`.
fn match_joint_records(
    edit: &mut Edit<'_>,
    pairs: &[ConnectorPair],
    held: &mut Between,
) -> Result<Vec<AnyId>, Refusal> {
    let mut made = Vec::new();
    let copy_of = |c: Id<ConnectorRec>| copy_in(pairs, c);
    for joint in std::mem::take(&mut held.joints) {
        let Some(first) = copy_of(joint.first) else { continue };
        let Some(second) = copy_of(joint.second) else { continue };
        let expected = JointRec { first, second, ..joint };
        let same = |c: &JointRec| JointRec { id: c.id, name: c.name.clone(), ..expected.clone() } == *c;
        let at = held
            .copy_joints
            .iter()
            .position(same)
            .or_else(|| held.copy_joints.iter().position(|c| c.first == first && c.second == second));
        if let Some(at) = at {
            // a joint between the same connectors whose kind or slots changed is written in its place
            let kept = held.copy_joints.remove(at);
            if !same(&kept) {
                let mut joints = edit.joints();
                if let Some(stored) = joints.get_mut(kept.id) {
                    *stored = JointRec { id: kept.id, name: kept.name, ..expected };
                }
            }
            continue;
        }
        let name = auto_name(edit.view().as_view(), NameKind::Joint);
        let id = edit.new_id();
        made.push(AnyId::Joint(edit.joints().insert(JointRec { id, name, ..expected })?));
    }
    Ok(made)
}

/// The mates wholly over parts of the source, each paired with its copy ([`match_joints`]): an equal one kept, one of
/// the same kind written in its place, else one made. Those of the copy left unpaired stay in `held`.
fn match_mates(
    edit: &mut Edit<'_>,
    images: &[Image],
    pairs: &[ConnectorPair],
    held: &mut Between,
) -> Result<Vec<AnyId>, Refusal> {
    let mut made = Vec::new();
    let copy_of = |c: Id<ConnectorRec>| copy_in(pairs, c);
    for mate in std::mem::take(&mut held.mates) {
        let Some(kind) = mate_on_images(&mate.kind, images, &copy_of) else { continue };
        let same_kind = |c: &MateRec| std::mem::discriminant(&c.kind) == std::mem::discriminant(&kind);
        let at =
            held.copy_mates.iter().position(|c| c.kind == kind).or_else(|| held.copy_mates.iter().position(same_kind));
        if let Some(at) = at {
            let kept = held.copy_mates.remove(at);
            if kept.kind != kind {
                let mut mates = edit.mates();
                if let Some(stored) = mates.get_mut(kept.id) {
                    stored.kind = kind;
                }
            }
            continue;
        }
        let name = auto_name(edit.view().as_view(), NameKind::Mate);
        let id = edit.new_id();
        made.push(AnyId::Mate(edit.mates().insert(MateRec { id, name, kind })?));
    }
    Ok(made)
}

/// The connectors of the source a copy holds, each paired with its copy: an equal one kept, one on the same part and
/// the same element written in its place, else one made. Those of the copy left unpaired stay in `held`.
fn match_connectors(
    edit: &mut Edit<'_>,
    images: &[Image],
    placing: Placing<'_>,
    held: &mut Between,
    made: &mut Vec<AnyId>,
) -> Result<Vec<ConnectorPair>, Refusal> {
    let view = edit.view().as_view();
    // those standing alone, and those a joint or a mate laid again stands on
    let mut wanted: Vec<Id<ConnectorRec>> = view
        .connectors()
        .iter()
        .filter(|c| c.life == ConnectorLife::Standalone && image_of(images, c.owner).is_some())
        .map(|c| c.id)
        .collect();
    wanted.extend(held.joints.iter().flat_map(|j| [j.first, j.second]));
    wanted.extend(held.mates.iter().flat_map(|m| mate_connectors(&m.kind)));
    wanted.sort();
    wanted.dedup();
    let mut pairs = Vec::new();
    for source in wanted {
        let view = edit.view().as_view();
        let Some(record) = view.connector(source).cloned() else { continue };
        let Some(image) = image_of(images, record.owner) else { continue };
        let on_image = connector_on_image(view, &record, image, placing);
        let expected = on_image.record;
        let equal = |c: &ConnectorRec| holds_connector(Against { standing: c, wanted: &expected });
        let on_same = |c: &ConnectorRec| c.owner == expected.owner && c.anchor == expected.anchor;
        let at = held.copy_connectors.iter().position(equal).or_else(|| held.copy_connectors.iter().position(on_same));
        let copy = if let Some(at) = at {
            let kept = held.copy_connectors.remove(at);
            // a place not read now leaves the connector standing as it is
            if on_image.read == PlaceRead::Read && !equal(&kept) {
                let mut connectors = edit.connectors();
                if let Some(stored) = connectors.get_mut(kept.id) {
                    *stored = ConnectorRec { id: kept.id, ..expected };
                }
            }
            kept.id
        } else {
            let id = edit.new_id();
            let new = edit.connectors().insert(ConnectorRec { id, ..expected })?;
            made.push(AnyId::Connector(new));
            new
        };
        pairs.push(ConnectorPair { source, copy });
    }
    Ok(pairs)
}

/// What the copy holds between its parts that the source does not, taken away: the joints and the mates left unpaired,
/// then the connectors left that nothing stands on; a connector a joint to outside the copy stands on stays.
fn sweep(edit: &mut Edit<'_>, held: &Between) -> Result<(), Refusal> {
    let extra: Vec<AnyId> = held
        .copy_joints
        .iter()
        .map(|j| AnyId::Joint(j.id))
        .chain(held.copy_mates.iter().map(|m| AnyId::Mate(m.id)))
        .collect();
    for id in extra {
        if edit.view().as_view().holds(id) {
            let _gone = super::super::remove_records(edit, id, Cascade::Alone)?;
        }
    }
    let view = edit.view().as_view();
    let used = |c: Id<ConnectorRec>| {
        view.joints().iter().any(|j| j.first == c || j.second == c)
            || view.mates().iter().any(|m| mate_connectors(&m.kind).contains(&c))
    };
    let left: Vec<AnyId> =
        held.copy_connectors.iter().filter(|c| !used(c.id)).map(|c| AnyId::Connector(c.id)).collect();
    for id in left {
        if edit.view().as_view().holds(id) {
            let _gone = super::super::remove_records(edit, id, Cascade::Alone)?;
        }
    }
    Ok(())
}

/// THE COPIES OF SUB-ASSEMBLIES OF THE DOCUMENT, whose insides are their source's: those laid by patterns as clones,
/// and the image of a mirror linked to its source ([`qymcad_doc::mirror_links`]).
fn copies(view: DocView<'_>) -> Vec<Id<ComponentRec>> {
    let of_assembly = |p: &&CompPatternRec| {
        p.made == CopiesMade::Clones && view.component(p.source).is_some_and(|c| c.kind == ComponentKind::Assembly)
    };
    let laid = view.comp_patterns().iter().filter(of_assembly).flat_map(|p| p.copies.iter().copied());
    laid.chain(qymcad_doc::mirror_links(view).into_iter().map(|link| link.image)).collect()
}

/// The copies of sub-assemblies ([`copies`]) that `component` stands inside at any depth, the copy itself left out:
/// several where copies stand inside copies.
fn copies_holding(view: DocView<'_>, component: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
    let tree = view.components();
    copies(view)
        .into_iter()
        .filter(|copy| *copy != component && tree.within(Nest { inner: component, outer: *copy }))
        .collect()
}

/// The refusal of a move of the image of a sub-assembly mirrored ([`qymcad_doc::mirror_links`]): it stands where the
/// plane of the mirror puts it ([`super::match_mirror`] would put it back in the same run), so it is refused in words
/// that send the person to the plane.
fn mirrored_here(view: DocView<'_>, component: Id<ComponentRec>) -> Result<(), Refusal> {
    if qymcad_doc::mirror_links(view).iter().any(|link| link.image == component) {
        Err(super::super::at_record(Phrase::new(key!("mirror-image-placed-by-plane")), AnyId::Component(component)))
    } else {
        Ok(())
    }
}

/// The refusal of an edit of the insides of a copy of a sub-assembly, in words that send the person to the source.
fn insides(at: AnyId) -> Refusal {
    super::super::at_record(Phrase::new(key!("copy-insides-in-source")), at)
}

/// The refusal of a joint or a mate between parts all standing inside one copy, at the first.
fn joined_inside(at: Id<ComponentRec>) -> Refusal {
    super::super::at_record(Phrase::new(key!("joint-in-a-copy")), AnyId::Component(at))
}

/// THE REFUSAL OF A JOINT OR A MATE BETWEEN PARTS OF ONE COPY of a sub-assembly: the insides of a copy are its
/// source's ([`match_source`]) - a joint made there would be taken away by the run that made it - so it is refused in
/// words that send the person to the source; a copy inside a copy
/// counts as the outer one too. Parts of two copies, or a part of a copy and a part outside it, may be joined.
///
/// # Errors
///
/// `joint-in-a-copy` at the first part when one copy holds every part of `parts`.
pub(in crate::assembly) fn not_inside_one_copy(view: DocView<'_>, parts: &[Id<ComponentRec>]) -> Result<(), Refusal> {
    let Some(first) = parts.first() else { return Ok(()) };
    if parts.len() < 2 {
        return Ok(());
    }
    let shared = copies_holding(view, *first)
        .into_iter()
        .any(|copy| parts.iter().all(|part| copies_holding(view, *part).contains(&copy)));
    if shared { Err(joined_inside(*first)) } else { Ok(()) }
}

/// The parts the connectors `connectors` stand on.
fn owners(view: DocView<'_>, connectors: &[Id<ConnectorRec>]) -> Vec<Id<ComponentRec>> {
    connectors.iter().filter_map(|c| view.connector(*c)).map(|c| c.owner).collect()
}

/// The parts a mate stands over.
fn mate_parts(view: DocView<'_>, kind: &MateKind) -> Vec<Id<ComponentRec>> {
    match kind {
        MateKind::Group { members } => members.clone(),
        MateKind::Width(_) => owners(view, &mate_connectors(kind)),
        MateKind::Tangent(tangent) => vec![tangent.first.owner, tangent.second.owner],
    }
}

/// THE GUARD OF THE INSIDES OF A COPY OF A SUB-ASSEMBLY: every operation of an assembly that would change what a copy
/// holds inside - a component made, moved, put in, taken out, deleted, renamed, reordered, grouped, placed or fixed in
/// it; a connector standing alone made, changed or deleted on one of its parts; a joint or a mate between its parts
/// changed or deleted - is refused in words that send the person to the source ([`match_source`] would undo it in the
/// same run). The copy itself is moved, shown, hidden and joined to the parts around it as any assembly - but the image
/// of a mirror, which stands where the plane puts it (`mirror-image-placed-by-plane`); a part of it may be shown or
/// hidden.
///
/// # Errors
///
/// `copy-insides-in-source` at the component, `joint-in-a-copy` at the first part joined.
pub(in crate::assembly) fn copy_guard(view: DocView<'_>, op: &AssemblyOp) -> Result<(), Refusal> {
    match op {
        AssemblyOp::NewPart(new) | AssemblyOp::NewAssembly(new) => into_copy(view, new.parent),
        AssemblyOp::Clone(clone) => into_copy(view, clone.into),
        AssemblyOp::Reparent(reparent) => {
            inside_copy(view, reparent.component).and_then(|()| into_copy(view, reparent.into))
        }
        AssemblyOp::Delete(delete) => inside_copy(view, delete.component),
        AssemblyOp::Reorder(reorder) => inside_copy(view, reorder.component),
        AssemblyOp::Place(place) => {
            mirrored_here(view, place.component).and_then(|()| inside_copy(view, place.component))
        }
        AssemblyOp::Ground(ground) => inside_copy(view, ground.component),
        AssemblyOp::Rename(rename) => inside_copy(view, rename.id),
        AssemblyOp::Group(group) => group.members.iter().try_for_each(|m| inside_copy(view, *m)),
        AssemblyOp::Pull(pull) => pull
            .poses
            .iter()
            .try_for_each(|pose| mirrored_here(view, pose.component).and_then(|()| inside_copy(view, pose.component))),
        AssemblyOp::AddConnector(connector) if connector.life == ConnectorLife::Standalone => {
            inside_copy(view, connector.owner)
        }
        AssemblyOp::ChangeConnector(change) => connector_inside(view, change.connector),
        AssemblyOp::DeleteConnector(connector) => connector_inside(view, *connector),
        AssemblyOp::ChangeJoint(change) => joint_inside(view, change.joint),
        AssemblyOp::DeleteJoint(joint) => joint_inside(view, *joint),
        AssemblyOp::ChangeMate(change) => mate_inside(view, change.mate),
        AssemblyOp::DeleteMate(mate) => mate_inside(view, *mate),
        AssemblyOp::AddConnector(_)
        | AssemblyOp::Visibility(_)
        | AssemblyOp::ContextMember(_)
        | AssemblyOp::MirrorPart(_)
        | AssemblyOp::AddJoint(_)
        | AssemblyOp::AddMate(_)
        | AssemblyOp::AddRelation(_)
        | AssemblyOp::ChangeRelation(_)
        | AssemblyOp::DeleteRelation(_)
        | AssemblyOp::Pattern(_)
        | AssemblyOp::DeletePattern(_)
        | AssemblyOp::AddExternalRef(_)
        | AssemblyOp::BreakExternalRef(_)
        | AssemblyOp::RemoveExternalRef(_) => Ok(()),
    }
}

/// The refusal of a change of `component` when it stands inside a copy.
fn inside_copy(view: DocView<'_>, component: Id<ComponentRec>) -> Result<(), Refusal> {
    if copies_holding(view, component).is_empty() { Ok(()) } else { Err(insides(AnyId::Component(component))) }
}

/// The refusal of a component put into `assembly` when it is a copy or stands inside one.
fn into_copy(view: DocView<'_>, assembly: Id<ComponentRec>) -> Result<(), Refusal> {
    if copies(view).contains(&assembly) || !copies_holding(view, assembly).is_empty() {
        Err(insides(AnyId::Component(assembly)))
    } else {
        Ok(())
    }
}

/// The refusal of a change of the connector `connector` when the part it stands on stands inside a copy.
fn connector_inside(view: DocView<'_>, connector: Id<ConnectorRec>) -> Result<(), Refusal> {
    owners(view, &[connector]).into_iter().try_for_each(|part| inside_copy(view, part))
}

/// The refusal of a change of the joint `joint` when both its parts stand inside one copy.
fn joint_inside(view: DocView<'_>, joint: Id<JointRec>) -> Result<(), Refusal> {
    let Some(record) = view.joint(joint) else { return Ok(()) };
    not_inside_one_copy(view, &owners(view, &[record.first, record.second]))
}

/// The refusal of a change of the mate `mate` when all its parts stand inside one copy.
fn mate_inside(view: DocView<'_>, mate: Id<MateRec>) -> Result<(), Refusal> {
    let Some(record) = view.mate(mate) else { return Ok(()) };
    not_inside_one_copy(view, &mate_parts(view, &record.kind))
}
