//! THE PATH OF A RECORD as the tree reaches it: the component whose tree lists the record's row, the components from
//! below the top assembly down to it, and the record the row shows. One door for every reader of a path: the named
//! values of the document ([`crate::drivers`]), the faults the window leads to and the road of a named value.

use qymcad_phrase::{Arg, Phrase, key};

use crate::records::ComponentRec;
use crate::{AnyId, DocView, DriverPath, DriverStep, FeatureKind, Id, Name, Node, ValueKey, held_by};

/// THE COMPONENT A NODE IS CHANGED FROM, where that is not the part it stands in: the mirror of a part lies in the
/// timeline of its image but reflects a part of the assembly holding the image, so it is changed from that assembly,
/// where its part and its plane are picked; the mirror of a sub-assembly from the assembly holding the image
/// sub-assembly. `None` for every other node, changed where it stands, and for a node gone.
#[must_use]
pub fn changed_from(view: DocView<'_>, node: Id<Node>) -> Option<Id<ComponentRec>> {
    let record = view.node(node)?;
    let FeatureKind::MirrorPart(mirror) = &record.kind else { return None };
    let holder = view.component(record.part)?.parent?;
    match mirror.of {
        None => Some(holder),
        Some(_) => view.component(holder)?.parent,
    }
}

/// The mirror of a sub-assembly linked to its source: the sub-assembly mirrored and the image sub-assembly holding the
/// mirrored parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MirrorLink {
    /// The sub-assembly mirrored.
    pub source: Id<ComponentRec>,
    /// The image sub-assembly.
    pub image: Id<ComponentRec>,
}

/// THE MIRRORS OF SUB-ASSEMBLIES OF THE DOCUMENT LINKED TO THEIR SOURCES: every image sub-assembly - the parent of the
/// parts a mirror of a sub-assembly made ([`crate::MirrorPartFeature::of`]) - once, in the order of building of its
/// first mirrored part; an image whose source is gone is no mirror of anything. The one reading of what mirrors what
/// among the components: the tree's rows, the guard of the insides of a copy, the run that lays an image again, the
/// mirror reopened.
#[must_use]
pub fn mirror_links(view: DocView<'_>) -> Vec<MirrorLink> {
    let mut links: Vec<MirrorLink> = Vec::new();
    for node in view.timeline().in_order() {
        let FeatureKind::MirrorPart(mirror) = &node.kind else { continue };
        let Some(source) = mirror.of.filter(|source| view.component(*source).is_some()) else { continue };
        let Some(image) = view.component(node.part).and_then(|part| part.parent) else { continue };
        if !links.iter().any(|link| link.image == image) {
            links.push(MirrorLink { source, image });
        }
    }
    links
}

/// The nodes of the mirrored parts of `link`, in the order of building: those of the parts of its image that mirror a
/// part of its source.
#[must_use]
pub fn mirror_members(view: DocView<'_>, link: MirrorLink) -> Vec<Id<Node>> {
    view.timeline()
        .in_order()
        .filter(|node| {
            matches!(&node.kind, FeatureKind::MirrorPart(mirror) if mirror.of == Some(link.source))
                && view.component(node.part).and_then(|part| part.parent) == Some(link.image)
        })
        .map(|node| node.id)
        .collect()
}

/// WHERE A RECORD STANDS IN THE TREE: the component whose tree lists its row (the root for a record outside any
/// component), the record its row shows, and the path to it - the components from below the top assembly down to the
/// home, then the record shown.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordPlace {
    /// The component whose tree lists the row.
    pub home: Id<ComponentRec>,
    /// The record the row shows: a node holding a sketch or a datum shows that record, an item of a sketch is shown by
    /// its sketch; any other record shows itself.
    pub shown: AnyId,
    /// The components down to the home, then the record shown; no record step for a record with no name of its own
    /// to show.
    pub path: DriverPath,
}

/// THE RECORD A VALUE LIVES IN, as its row in the tree shows it: a dimension and a number of a sketch item by their
/// sketch, a number of an operation by its node, of a datum by the datum, of a joint, a connector, a relation or a
/// pattern of components by that record. `None` for a parameter of the document, which lives in no row.
#[must_use]
pub fn value_record(key: &ValueKey) -> Option<AnyId> {
    match key {
        ValueKey::Param(_) => None,
        ValueKey::Dimension(value) => Some(AnyId::Sketch(value.sketch)),
        ValueKey::SketchItem(value) => Some(AnyId::Sketch(value.sketch)),
        ValueKey::Feature(value) => Some(AnyId::Node(value.node)),
        ValueKey::Datum(value) => Some(value.record().id()),
        ValueKey::Joint(value) => Some(AnyId::Joint(value.joint)),
        ValueKey::Connector(value) => Some(AnyId::Connector(value.connector)),
        ValueKey::Relation(relation) => Some(AnyId::Relation(*relation)),
        ValueKey::CompPattern(value) => Some(AnyId::CompPattern(value.pattern)),
    }
}

/// WHERE `record` STANDS IN THE TREE of `view`; `None` when the document no longer holds it.
///
/// A node stands in the part it builds; a sketch and a datum in the part of the node that holds them; a pattern of
/// components in the assembly it places its copies in; a joint where it lives ([`crate::joint_home`]), a mate where
/// the parts it holds meet ([`crate::mate_home`]), a relation where its first joint lives; a connector in the
/// component it is made on; a component in its parent; an item of a sketch is shown by its sketch.
#[must_use]
pub fn record_place(view: DocView<'_>, record: AnyId) -> Option<RecordPlace> {
    let root = view.root();
    let placed = |home: Option<Id<ComponentRec>>, shown: AnyId, name: Option<Name>| {
        let home = home.unwrap_or(root);
        let mut steps = Vec::new();
        component_path(view, home, &mut steps);
        steps.extend(name.map(|name| DriverStep { item: shown, name }));
        RecordPlace { home, shown, path: DriverPath { steps } }
    };
    if let Some(sketch) = view.sketch_of(record) {
        return record_place(view, AnyId::Sketch(sketch));
    }
    Some(match record {
        AnyId::Node(id) => {
            let node = view.node(id)?;
            let shown = held_by(&node.kind).unwrap_or(record);
            placed(Some(node.part), record, Some(node.name.clone())).shown_as(shown)
        }
        AnyId::Sketch(id) => placed(holder(view, record), record, Some(view.sketch(id)?.name.clone())),
        AnyId::Plane(id) => placed(holder(view, record), record, Some(view.planes().get(id)?.name.clone())),
        AnyId::Point(id) => placed(holder(view, record), record, Some(view.points().get(id)?.name.clone())),
        AnyId::Axis(id) => placed(holder(view, record), record, Some(view.axes().get(id)?.name.clone())),
        AnyId::CompPattern(id) => {
            let pattern = view.comp_patterns().get(id)?;
            placed(Some(pattern.parent), record, Some(pattern.name.clone()))
        }
        AnyId::Joint(id) => {
            let joint = view.joints().get(id)?;
            placed(crate::joint_home(view, joint), record, Some(joint.name.clone()))
        }
        AnyId::Mate(id) => {
            let mate = view.mates().get(id)?;
            placed(crate::mate_home(view, mate), record, Some(mate.name.clone()))
        }
        AnyId::Relation(id) => {
            let relation = view.relations().get(id)?;
            let home = view.joints().get(relation.first.joint).and_then(|joint| crate::joint_home(view, joint));
            placed(home, record, Some(relation.name.clone()))
        }
        AnyId::Connector(id) => {
            let connector = view.connectors().get(id)?;
            placed(Some(connector.owner), record, Some(connector.name.clone()))
        }
        AnyId::Component(id) => {
            let component = view.component(id)?;
            placed(component.parent, record, Some(component.name.clone()))
        }
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => placed(None, record, None),
    })
}

impl RecordPlace {
    /// The same place with the row showing `shown`: a node's row shows the record it holds.
    fn shown_as(self, shown: AnyId) -> RecordPlace {
        RecordPlace { shown, ..self }
    }
}

/// The part of the node that holds `record` in the timeline.
fn holder(view: DocView<'_>, record: AnyId) -> Option<Id<ComponentRec>> {
    crate::node_of(view, record).and_then(|node| view.timeline().node(node)).map(|node| node.part)
}

/// The components from below the top assembly down to `component`, outermost first, onto `steps`.
fn component_path(view: DocView<'_>, component: Id<ComponentRec>, steps: &mut Vec<DriverStep>) {
    let mut below_top = Vec::new();
    for id in view.components().ancestry(component) {
        let Some(rec) = view.component(id) else {
            break;
        };
        if rec.parent.is_none() {
            break;
        }
        below_top.push(DriverStep { item: AnyId::Component(id), name: rec.name.clone() });
    }
    below_top.reverse();
    steps.extend(below_top);
}

/// THE PLACE A NAMED VALUE LIVES, AS A PHRASE: the names of the records of `path`, outermost first, joined by the
/// catalogue's `field-path-join` ("part -> extrusion"); `None` for an empty path. The steps are joined by halves, so a
/// path of n records nests ceil(log2 n) joins deep, under the depth a phrase may nest to, where a join step by step
/// nested once per record and a path of six records with a made name cut its last words to "...".
#[must_use]
pub fn path_phrase(view: DocView<'_>, path: &DriverPath) -> Option<Phrase> {
    let names: Vec<Arg> = path.steps.iter().map(|step| crate::display_name_arg(&view, step.item)).collect();
    match names.as_slice() {
        [] => None,
        // a path of one record is its name alone, said as it is
        [one] => Some(Phrase::new(key!("free-words")).with("text", one.clone())),
        _ => joined(&names),
    }
}

/// Two names or more joined by halves.
fn joined(names: &[Arg]) -> Option<Phrase> {
    let half = names.len() / 2;
    Some(
        Phrase::new(key!("field-path-join"))
            .with("outer", side(names.get(..half)?)?)
            .with("inner", side(names.get(half..)?)?),
    )
}

/// One side of a join: a name as it is, more names joined.
fn side(names: &[Arg]) -> Option<Arg> {
    match names {
        [] => None,
        [one] => Some(one.clone()),
        _ => joined(names).map(|phrase| Arg::Phrase(Box::new(phrase))),
    }
}
