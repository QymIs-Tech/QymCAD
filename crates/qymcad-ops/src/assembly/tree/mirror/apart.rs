//! THE MIRROR OF A PART AS A PART OF ITS OWN: the source's sketches and features copied into a new part, then its body
//! reflected at the end of that part's timeline through the plane of the mirror laid in its own frame - the opposite
//! hand of the source, edited on its own, no edit of the source reaching it. The one job owned here: that part made.

use qymcad_doc::{
    AnyId, BodyRef, ComponentRec, Edit, FeatureKind, FeaturePlane, Id, MirrorFeature, MirrorKeeps, NameKind, Node,
    NodePlace, NodeState, PlaneDef, Value,
};
use qymcad_math::{Placement, Point3, Unit3, Vec3};
use qymcad_phrase::{Phrase, key};

use super::super::{CopyAt, copy_name, part_copied};
use super::{DerivedFacts, Refusal, at_record, auto_name, make_datum};
use crate::{DatumShape, NewDatum, PlaneShape};

/// A part to mirror as a part of its own: the source, the assembly the part stands in, the normal of the plane in the
/// source's frame, where the part stands in that assembly and its place among its siblings.
#[derive(Clone, Copy)]
pub(in crate::assembly) struct Apart {
    /// The part reflected.
    pub(in crate::assembly) source: Id<ComponentRec>,
    /// The assembly the new part stands in.
    pub(in crate::assembly) into: Id<ComponentRec>,
    /// The normal of the plane, in the source's frame: the plane runs through the part's own origin.
    pub(in crate::assembly) normal: Unit3,
    /// Where the new part stands in `into`.
    pub(in crate::assembly) placement: Placement,
    /// Its place among the children of `into`.
    pub(in crate::assembly) order: u32,
}

/// MAKES THE MIRRORED PART OF ITS OWN: the source copied into `into` ([`part_copied`], as a pattern of parts of their
/// own copies), placed where the image stands; a datum plane through the part's origin across the normal, and a mirror
/// of the copy of the source's body through it keeping the image alone ([`MirrorKeeps::Image`]), both at the end of
/// the part's timeline. What it made: the part, the datum and its node, and the mirror's node.
///
/// # Errors
///
/// The refusals of the copy; `mirror-source-no-body` when the source shows no body, or its body's maker is not
/// copied; `mirror-apart-one-body` when it shows more than one, which a mirror of one body would leave half
/// unreflected.
pub(in crate::assembly) fn part_of_its_own(
    edit: &mut Edit<'_>,
    facts: &dyn DerivedFacts,
    apart: Apart,
) -> Result<super::MadePart, Refusal> {
    let refused = |words: Phrase| at_record(words, AnyId::Component(apart.source));
    let no_body = || refused(Phrase::new(key!("mirror-source-no-body")));
    if facts.bodies_shown(apart.source) > 1 {
        return Err(refused(Phrase::new(key!("mirror-apart-one-body"))));
    }
    let body = facts.part_body(apart.source).ok_or_else(no_body)?;
    let view = edit.view().as_view();
    let name = view.component(apart.source).map_or_else(|| auto_name(view, NameKind::Part), |s| copy_name(view, s));
    let at = CopyAt { source: apart.source, into: apart.into, name, order: apart.order, placement: apart.placement };
    let grafted = part_copied(edit, facts.names(), at)?;
    let part = grafted.root;
    // the maker of the body in the copy; a node left out of the copy keeps its own id, the source's
    let maker = grafted.moved.get(body.node);
    if edit.view().as_view().node(maker).is_none_or(|node| node.part != part) {
        return Err(no_body());
    }
    let shape = DatumShape::Plane(PlaneShape {
        def: PlaneDef::Manual { origin: Point3::ORIGIN, normal: apart.normal, carried: Vec3::ZERO },
        turn: Value::literal(0.0),
    });
    let datum = make_datum(edit, &NewDatum { shape, part, place: NodePlace::AtBar }, facts)?;
    let plane = datum.made.iter().find_map(|id| if let AnyId::Plane(plane) = id { Some(*plane) } else { None });
    let plane = plane.ok_or_else(no_body)?;
    let reflected = MirrorFeature {
        source: BodyRef { node: maker, slot: body.slot },
        features: Vec::new(),
        plane: FeaturePlane::Datum(plane),
        keeps: MirrorKeeps::Image,
    };
    let name = auto_name(edit.view().as_view(), NameKind::Operation);
    let node = Node {
        id: edit.new_id(),
        name,
        kind: FeatureKind::Mirror(reflected),
        part,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    let mirror = edit.timeline().insert(node, NodePlace::AtBar)?;
    let mut made = vec![AnyId::Component(part)];
    made.extend(datum.made);
    made.push(AnyId::Node(mirror));
    // the node making the copy's body is the mirror of its body, not the datum plane laid for it
    let image = super::Image { source: apart.source, part, node: mirror };
    Ok(super::MadePart { image, made })
}
