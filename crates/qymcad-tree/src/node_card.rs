//! WHAT THE PROPERTIES OF A PICKED OPERATION SAY, read from a revision of the document and its derived data: the
//! facts the released card of a timeline node showed, as data - the word of its kind, its name, what it is built on and
//! what depends on it, red or yellow with the rebuild's words, whether the rollback bar leaves it unbuilt, how it is
//! edited, and its numbers.
//!
//! The released card called every node by its stored name, which for a name the program made is the word of its kind
//! without a number ("Extrusion", "Fillet"); a node's made name here is the word of its kind as it stands, so a node
//! whose kind changed is called by its present kind. Its numbers are listed under the keys the released card wrote
//! (`height`, `down`, `radius`), in its order, each with the formula typed into it, its number and the name it drives
//! by; a number the document holds no place for (the second side of a one-sided extrusion) is listed empty.

use qymcad_doc::{
    AnyId, ArrayDirection, ArrayStep, Axis3, BodyRef, Combine, DependencyIndex, DocView, FeatureField, FeatureKind,
    FeatureValue, HolePlace, Id, Name, NameLinks, Node, PrimitiveShape, Record, RefSet, ValueFault, ValueInput,
    ValueKey, display_name, stored_value,
};
use qymcad_phrase::{DisplayName, Key, Phrase, key};
use qymcad_rebuild::Derived;
use qymcad_value::Ident;

use crate::look::{Building, building_of};
use crate::rows::{Mark, TreeInput};

/// How a node is edited from its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editing {
    /// By its command, taken again.
    Command,
    /// By asking its units and scale again: an import has no command of its own.
    Units,
}

/// ONE NUMBER OF A NODE as its card lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct CardNumber {
    /// The key the released card wrote it under.
    pub label: &'static str,
    /// Where the document keeps it; `None` when the node holds no place for it.
    pub key: Option<ValueKey>,
    /// The formula typed into it; `None` for a plain number.
    pub typed: Option<String>,
    /// Its number, or why it has none; `None` with no place.
    pub number: Option<Result<f64, ValueFault>>,
    /// The name a formula reads it by.
    pub driver: Option<Ident>,
}

/// THE CARD OF AN OPERATION.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeCard {
    /// The catalogue key of the word of its kind, the heading.
    pub kind: Key,
    /// Its name.
    pub name: DisplayName,
    /// What it is built on: the makers of the bodies it takes and the records it reads.
    pub built_on: Vec<DisplayName>,
    /// The nodes that take its bodies or read it.
    pub dependents: Vec<DisplayName>,
    /// What the rebuild said of it.
    pub mark: Option<Mark>,
    /// Whether it builds.
    pub building: Building,
    /// How it is edited.
    pub editing: Editing,
    /// Its numbers.
    pub numbers: Vec<CardNumber>,
    /// The request that accepts the references its rebuild found by place; `None` when none was.
    pub accept: Option<qymcad_ops::OpRequest>,
}

/// The card of the operation `node`; `None` when the document holds no such node, or the node is a sketch, a datum or
/// a pattern of components, which have cards of their own.
#[must_use]
pub fn node_card(input: &TreeInput<'_>, derived: &Derived, node: Id<Node>) -> Option<NodeCard> {
    let doc = input.doc;
    let record = doc.node(node)?;
    let kind = kind_key(&record.kind)?;
    let editing = if matches!(record.kind, FeatureKind::Import(_) | FeatureKind::MeshPiece(_)) {
        Editing::Units
    } else {
        Editing::Command
    };
    Some(NodeCard {
        kind,
        name: node_words(doc, record),
        built_on: built_on(doc, derived, record),
        dependents: dependents(doc, derived, record),
        mark: input.facts.marks.get(&node).cloned(),
        building: building_of(doc, record),
        editing,
        numbers: numbers(input, record),
        accept: crate::sketch_card::accept_found(derived, record),
    })
}

/// What a node is called on a card: the name typed, else the word of its kind as it stands; a sketch and a datum by
/// their own names.
#[must_use]
pub fn node_words(doc: DocView<'_>, node: &Node) -> DisplayName {
    match (&node.name, &node.kind) {
        (_, FeatureKind::Sketch(sketch)) => display_name(&doc, AnyId::Sketch(*sketch)),
        (_, FeatureKind::Plane(_) | FeatureKind::Point(_) | FeatureKind::Axis(_) | FeatureKind::CompPattern(_)) => {
            crate::look::record_words(doc, node)
        }
        (Name::Given(text), _) => DisplayName::Given(text.clone()),
        (Name::Auto(_), kind) => kind_key(kind)
            .map_or_else(|| display_name(&doc, AnyId::Node(node.id)), |k| DisplayName::Made(Phrase::new(k))),
    }
}

/// The makers of the bodies `node` takes, then the records it reads, each once, in the order it reads them.
fn built_on(doc: DocView<'_>, derived: &Derived, node: &Node) -> Vec<DisplayName> {
    let mut makers: Vec<Id<Node>> = derived
        .bodies()
        .iter()
        .filter(|(_, body)| body.consumed_by == Some(node.id))
        .map(|(key, _)| BodyRef::from(*key).node)
        .collect();
    let mut refs = RefSet::new();
    node.refs(&mut refs);
    for id in refs.ids() {
        let maker = match id {
            AnyId::Node(n) => Some(n),
            AnyId::Sketch(_) | AnyId::Contour(_) | AnyId::Entity(_) | AnyId::SketchPoint(_) => {
                let sketch = if let AnyId::Sketch(s) = id { Some(s) } else { doc.sketch_of(id) };
                sketch.and_then(|s| qymcad_doc::node_holding(doc, AnyId::Sketch(s))).map(|n| n.id)
            }
            AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_) => qymcad_doc::node_holding(doc, id).map(|n| n.id),
            AnyId::Param(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => None,
        };
        makers.extend(maker);
    }
    let mut seen = Vec::new();
    makers.retain(|m| {
        *m != node.id && !seen.contains(m) && {
            seen.push(*m);
            true
        }
    });
    makers.into_iter().filter_map(|m| doc.node(m)).map(|n| node_words(doc, n)).collect()
}

/// The nodes that take a body of `node` or read it, in the order of building: one that reads the node, one of its
/// bodies, the record it holds ([`qymcad_doc::held_by`]: a sketch and what it holds, a datum) or a face or an edge it
/// made by its name - the dependents the index of the document gives ([`DependencyIndex::dependents_of`], with the
/// table of names of the derived data, as the card of a sketch reads them), each reader's node once.
pub(crate) fn dependents(doc: DocView<'_>, derived: &Derived, node: &Node) -> Vec<DisplayName> {
    let takers: Vec<Id<Node>> = derived
        .bodies()
        .iter()
        .filter(|(key, _)| BodyRef::from(**key).node == node.id)
        .filter_map(|(_, body)| body.consumed_by)
        .collect();
    let index = DependencyIndex::of(doc, NameLinks::Table(derived.names()));
    let readers = index.readers_of_node(node);
    doc.timeline()
        .in_order()
        .filter(|other| other.id != node.id)
        .filter(|other| takers.contains(&other.id) || readers.contains(&AnyId::Node(other.id)))
        .map(|other| node_words(doc, other))
        .collect()
}

/// The numbers of `node` under the released keys, in the released order.
fn numbers(input: &TreeInput<'_>, node: &Node) -> Vec<CardNumber> {
    slots(&node.kind)
        .into_iter()
        .map(|slot| {
            let key = slot.field.map(|field| ValueKey::Feature(FeatureValue { node: node.id, field }));
            card_number(input, slot.label, key.as_ref())
        })
        .collect()
}

/// The number the document keeps under `key`, listed under `label`: its formula, its number from the revision's
/// evaluation and the name it drives by; listed empty when the document keeps no such number.
pub(crate) fn card_number(input: &TreeInput<'_>, label: &'static str, key: Option<&ValueKey>) -> CardNumber {
    let doc = input.doc;
    let stored = key.and_then(|key| stored_value(&doc, key));
    // the key the document keeps a number under, none where it keeps none
    let held = key.filter(|_| stored.is_some());
    let typed = stored.and_then(|value| match value.input() {
        ValueInput::Formula(formula) => Some(formula.text().to_owned()),
        ValueInput::Literal(_) => None,
    });
    let number = held.map(|key| input.numbers.number(key));
    let driver = held.and_then(|key| doc.names().name_of(key).cloned());
    CardNumber { label, key: held.cloned(), typed, number, driver }
}

/// A number the released card listed: its key and the field of the document that holds it.
struct Slot {
    label: &'static str,
    field: Option<FeatureField>,
}

/// A slot held by `field`.
fn at(label: &'static str, field: FeatureField) -> Slot {
    Slot { label, field: Some(field) }
}

/// The numbers the released card listed for a node of `kind`, in its order.
fn slots(kind: &FeatureKind) -> Vec<Slot> {
    use FeatureField as F;
    let step = |direction, axis| F::Step(ArrayStep { direction, axis });
    let (first, second, third) = (ArrayDirection::First, ArrayDirection::Second, ArrayDirection::Third);
    match kind {
        FeatureKind::Prism(_) => vec![at("height", F::Distance), at("down", F::SecondDistance)],
        FeatureKind::Primitive(primitive) => match primitive.shape {
            PrimitiveShape::Box { .. } => vec![at("dx", F::Width), at("dy", F::Depth), at("dz", F::Height)],
            PrimitiveShape::Cylinder { .. } => vec![at("r", F::Radius), at("h", F::Height)],
            PrimitiveShape::Sphere { .. } => vec![at("r", F::Radius)],
            PrimitiveShape::Cone { .. } => vec![at("r1", F::Radius), at("r2", F::SecondRadius), at("h", F::Height)],
            PrimitiveShape::Torus { .. } => vec![at("major", F::Radius), at("minor", F::SecondRadius)],
            PrimitiveShape::Prism { .. } => vec![at("r", F::Radius), at("n", F::Sides), at("h", F::Height)],
        },
        FeatureKind::Fillet(_) => vec![at("radius", F::Radius)],
        FeatureKind::Chamfer(_) => vec![at("dist", F::ChamferDistance), at("d2", F::ChamferSecond)],
        FeatureKind::Shell(_) | FeatureKind::Thicken(_) => vec![at("thickness", F::Thickness)],
        FeatureKind::Revolve(_) | FeatureKind::Draft(_) => vec![at("angle", F::Angle)],
        FeatureKind::PushFace(_) => vec![at("dist", F::Distance)],
        FeatureKind::OffsetSurface(_) => vec![at("dist", F::OffsetDistance)],
        FeatureKind::Stitch(_) => vec![at("tol", F::StitchTolerance)],
        FeatureKind::SplitFace(_) | FeatureKind::SplitBody(_) => vec![at("offset", F::SplitOffset)],
        FeatureKind::CircularArray(_) => vec![at("angle", F::Angle), at("count", F::Count(first))],
        FeatureKind::LinearArray(_) => vec![
            at("dx", step(first, Axis3::X)),
            at("dy", step(first, Axis3::Y)),
            at("dz", step(first, Axis3::Z)),
            at("dx2", step(second, Axis3::X)),
            at("dy2", step(second, Axis3::Y)),
            at("dz2", step(second, Axis3::Z)),
            at("dx3", step(third, Axis3::X)),
            at("dy3", step(third, Axis3::Y)),
            at("dz3", step(third, Axis3::Z)),
            at("count", F::Count(first)),
            at("count2", F::Count(second)),
            at("count3", F::Count(third)),
            at("step", F::StepAlong(first)),
            at("step2", F::StepAlong(second)),
            at("step3", F::StepAlong(third)),
        ],
        FeatureKind::Hole(_) => vec![
            at("diameter", F::Diameter),
            at("depth", F::HoleDepth),
            at("dia2", F::SecondDiameter),
            at("depth2", F::SecondDepth),
            at("off_u", F::ShiftU),
            at("off_v", F::ShiftV),
        ],
        FeatureKind::Thread(_) => vec![
            at("length", F::Length),
            at("lead_in", F::LeadIn),
            at("lead_out", F::LeadOut),
            at("nominal", F::Nominal),
            at("pitch", F::Pitch),
            at("fit", F::Fit),
            at("crest_r", F::CrestRadius),
            at("root_r", F::RootRadius),
            at("angle", F::ProfileAngle),
            at("depth", F::ThreadDepth),
            at("starts", F::Starts),
        ],
        FeatureKind::Auger(_) => vec![
            at("length", F::Length),
            at("lead_in", F::LeadIn),
            at("lead_out", F::LeadOut),
            at("outer", F::OuterDiameter),
            at("pitch", F::Pitch),
            at("thickness", F::FlightThickness),
            at("edge_r", F::EdgeRadius),
            at("starts", F::Starts),
        ],
        FeatureKind::Move(_) => {
            vec![at("dx", F::Move(Axis3::X)), at("dy", F::Move(Axis3::Y)), at("dz", F::Move(Axis3::Z))]
        }
        FeatureKind::MeshRecognised(_) => {
            vec![at("tol", F::RecogniseTolerance), at("sharp", F::SharpAngle), at("simplify", F::Simplify)]
        }
        FeatureKind::MeshSolid(_) => vec![at("simplify", F::Simplify)],
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_) => Vec::new(),
    }
}

/// The catalogue key of the word of a node's kind, as the released card headed it; `None` for a sketch, a datum and a
/// pattern of components.
fn kind_key(kind: &FeatureKind) -> Option<Key> {
    Some(match kind {
        FeatureKind::Prism(prism) => match prism.combine {
            Combine::NewBody => key!("feat-name-extrude"),
            Combine::Add(_) => key!("feat-name-combine-boss"),
            Combine::Cut(_) => key!("feat-name-combine-cut"),
            Combine::Intersect(_) => key!("feat-name-combine-intersect"),
        },
        FeatureKind::Revolve(_) => key!("feat-name-revolve"),
        FeatureKind::Sweep(_) => key!("feat-name-sweep"),
        FeatureKind::Loft(_) => key!("feat-name-loft"),
        FeatureKind::Primitive(primitive) => match primitive.shape {
            PrimitiveShape::Box { .. } => key!("feat-name-box"),
            PrimitiveShape::Cylinder { .. } => key!("feat-name-cylinder"),
            PrimitiveShape::Sphere { .. } => key!("feat-name-sphere"),
            PrimitiveShape::Cone { .. } => key!("feat-name-cone"),
            PrimitiveShape::Torus { .. } => key!("feat-name-torus"),
            PrimitiveShape::Prism { .. } => key!("feat-name-prism"),
        },
        FeatureKind::Fillet(_) => key!("feat-name-fillet"),
        FeatureKind::Chamfer(_) => key!("feat-name-chamfer"),
        FeatureKind::Shell(_) => key!("feat-name-shell"),
        FeatureKind::Draft(_) => key!("feat-name-draft"),
        FeatureKind::Hole(hole) => match hole.place {
            HolePlace::SketchPoints { .. } => key!("feat-name-holes-sketch"),
            HolePlace::Face { .. } => key!("feat-name-hole"),
        },
        FeatureKind::Thread(_) => key!("feat-name-thread"),
        FeatureKind::Auger(_) => key!("feat-name-auger"),
        FeatureKind::PushFace(_) => key!("feat-name-push-face"),
        FeatureKind::RemoveFace(_) => key!("feat-name-remove-face"),
        FeatureKind::Thicken(_) => key!("feat-name-thicken"),
        FeatureKind::FaceCopy(_) => key!("feat-name-face-copy"),
        FeatureKind::OffsetSurface(_) => key!("feat-name-offset-surface"),
        FeatureKind::SurfaceReplace(_) => key!("feat-name-surface-replace"),
        FeatureKind::Patch(_) => key!("feat-name-patch"),
        FeatureKind::Stitch(_) => key!("feat-name-stitch"),
        FeatureKind::Trim(_) => key!("feat-name-trim"),
        FeatureKind::SplitFace(_) => key!("feat-name-split-face"),
        FeatureKind::SplitBody(_) => key!("feat-name-split-body"),
        FeatureKind::Mirror(_) => key!("feat-name-mirror"),
        FeatureKind::LinearArray(_) => key!("feat-name-linear-array"),
        FeatureKind::CircularArray(_) => key!("feat-name-circular-array"),
        FeatureKind::BodyBoolean(boolean) => match boolean.op {
            qymcad_doc::BodyOp::Cut => key!("feat-name-body-cut"),
            qymcad_doc::BodyOp::Union => key!("feat-name-body-union"),
            qymcad_doc::BodyOp::Intersect => key!("feat-name-body-intersect"),
        },
        FeatureKind::Move(_) => key!("feat-name-move"),
        FeatureKind::Instance(_) => key!("feat-name-instance"),
        FeatureKind::MirrorPart(_) => key!("feat-mirror-part"),
        FeatureKind::Import(_) => key!("name-import"),
        FeatureKind::MeshPiece(_) => key!("name-mesh-piece"),
        FeatureKind::MeshSolid(_) => key!("feat-name-mesh-solid"),
        FeatureKind::MeshRecognised(_) => key!("feat-name-mesh-recognised"),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Piece(_) => return None,
    })
}
