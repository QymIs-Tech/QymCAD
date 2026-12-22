//! Names of records. A name the person typed is kept as typed; a name the program made is a kind and an ordinal,
//! shown in the person's language and following a change of kind (a joint switched from rigid to revolute is called a
//! revolute). Reported behaviour: a joint kept its creation name "Rigid N" after its kind was changed, so every joint
//! ended up named Rigid.
//!
//! The name of a record as it is shown is [`display_name`]: the one door, so the tree, the path of a value in the
//! completion list, the step name of an undo and a message call a record by the same words. [`display_name_arg`] is
//! the same name as a phrase argument.

pub mod apart;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};

use crate::{
    AnyId, BodyRef, ConstraintKind, DocView, FeatureCode, Id, JointKind, MateKind, Node, PatternKind, RelationKind,
    RoundSize, Touch, Visibility,
};

/// The name of a record as it is shown: the person's text as typed, or the made name. A made name of a node or a joint
/// reads the record's kind as it stands ("Fillet 3", "Revolute 2"), never the kind it was made with; a made name of any
/// other record is the words of its [`NameKind`] and its ordinal. A parameter is shown by its name, an embedded source
/// by its file name, the root unnamed by the word Assembly, and a record that carries no name of its own (a sketch
/// point, a constraint, a reference) by the words of its kind, which need nothing of the record. A named record not in
/// the document names itself by an empty text, so the step name of a request about a record gone still reads.
#[must_use]
pub fn display_name(view: &DocView<'_>, item: AnyId) -> DisplayName {
    let shown = match item {
        AnyId::Param(id) => view.param(id).map(|rec| DisplayName::Given(rec.name.as_str().to_owned())),
        AnyId::Source(id) => view.source(id).map(|rec| DisplayName::Given(rec.file_name.clone())),
        AnyId::Node(id) => view.node(id).map(|rec| made_by_kind(&rec.name, feature_kind_name(rec.kind.code()))),
        AnyId::Joint(id) => view.joint(id).map(|rec| made_by_kind(&rec.name, joint_kind_name(rec.kind))),
        AnyId::Sketch(id) => view.sketch(id).map(|rec| shown_name(&rec.name)),
        AnyId::Plane(id) => view.plane(id).map(|rec| shown_name(&rec.name)),
        AnyId::Point(id) => view.point(id).map(|rec| shown_name(&rec.name)),
        AnyId::Axis(id) => view.axis(id).map(|rec| shown_name(&rec.name)),
        // The root is the document itself, not a component somebody made: unnamed, it reads "Assembly" in the
        // language of the interface, with no ordinal.
        AnyId::Component(id) => view.component(id).map(|rec| match &rec.name {
            Name::Auto(_) if id == view.root() => kind_word(key!("name-assembly")),
            Name::Auto(_) | Name::Given(_) => shown_name(&rec.name),
        }),
        AnyId::Connector(id) => view.connector(id).map(|rec| shown_name(&rec.name)),
        AnyId::Mate(id) => view.mate(id).map(|rec| made_by_kind(&rec.name, mate_kind_name(&rec.kind))),
        AnyId::Relation(id) => view.relation(id).map(|rec| made_by_kind(&rec.name, relation_kind_name(rec.kind))),
        AnyId::CompPattern(id) => view.comp_pattern(id).map(|rec| shown_name(&rec.name)),
        AnyId::ExternalRef(_) => Some(kind_word(key!("record-external-ref"))),
        AnyId::SketchPoint(_) => Some(kind_word(key!("record-sketch-point"))),
        AnyId::Entity(_) => Some(kind_word(key!("record-sketch-curve"))),
        AnyId::Constraint(_) => Some(kind_word(key!("record-constraint"))),
        AnyId::Figure(_) => Some(kind_word(key!("record-figure"))),
        // a mirror is kept as a pattern of one copy through its reflection, and named as the mirror it is
        AnyId::Pattern(id) => Some(kind_word(
            match view
                .sketch_of(item)
                .and_then(|sketch| view.sketch(sketch))
                .and_then(|sketch| sketch.patterns.get(id))
                .map(|rec| &rec.kind)
            {
                Some(PatternKind::Mirror(_)) => key!("record-sketch-mirror"),
                Some(PatternKind::Linear(_) | PatternKind::Circular(_) | PatternKind::Path(_)) | None => {
                    key!("record-sketch-pattern")
                }
            },
        )),
        AnyId::Text(_) => Some(kind_word(key!("record-text"))),
        AnyId::Note(_) => Some(kind_word(key!("record-note"))),
        AnyId::Projection(_) => Some(kind_word(key!("record-projection"))),
        AnyId::Offset(_) => Some(kind_word(key!("record-offset"))),
        AnyId::Contour(_) | AnyId::FreeContour(_) => Some(kind_word(key!("record-contour"))),
    };
    shown.unwrap_or_else(|| DisplayName::Given(String::new()))
}

/// The name of a record as a phrase argument: [`display_name`] of it, for the words of a step name or a message.
#[must_use]
pub fn display_name_arg(view: &DocView<'_>, item: AnyId) -> Arg {
    Arg::from(display_name(view, item))
}

/// The name of a body as a phrase argument: the name the document keeps for it, else that of the node making it.
#[must_use]
pub fn body_display_name(view: &DocView<'_>, body: BodyRef) -> Arg {
    view.body_marks()
        .name(body)
        .map_or_else(|| display_name_arg(view, AnyId::Node(body.node)), |name| Arg::from(shown_name(name)))
}

/// The name of the part a body belongs to ([`crate::part_of_body`]), for words such as "a face of the part X"; `None`
/// when the node making the body is gone.
#[must_use]
pub fn body_part_name(view: &DocView<'_>, body: BodyRef) -> Option<DisplayName> {
    crate::part_of_body(*view, body).map(|part| display_name(view, AnyId::Component(part)))
}

/// The name of the component an external reference reads in ([`crate::ExternalSource::read_in`]): the part of the
/// body read, or the component of the sketch read, for words such as "a face of the part X"; `None` when the node it
/// reads through is gone.
#[must_use]
pub fn source_part_name(view: &DocView<'_>, source: &crate::ExternalSource) -> Option<DisplayName> {
    source.read_in(*view).map(|part| display_name(view, AnyId::Component(part)))
}

/// A name whose made form is the record's kind as it stands, with the ordinal ("Revolute 2", "Gear 1", "Width 1"), as
/// the released program named joints, relations and mates.
fn made_by_kind(name: &Name, kind: Phrase) -> DisplayName {
    match name {
        Name::Given(text) => DisplayName::Given(text.clone()),
        Name::Auto(AutoName { ordinal, .. }) => DisplayName::Made(
            Phrase::new(key!("name-auto-kind"))
                .with("kind", Arg::Phrase(Box::new(kind)))
                .with("ordinal", Arg::count(*ordinal)),
        ),
    }
}

/// A name whose made form is the words of its [`NameKind`] with the ordinal ("Sketch 3"): a body's name, a datum's
/// name, any name that is not a node's or a joint's.
#[must_use]
pub fn shown_name(name: &Name) -> DisplayName {
    match name {
        Name::Given(text) => DisplayName::Given(text.clone()),
        Name::Auto(made) => {
            DisplayName::Made(Phrase::new(name_kind_key(made.kind)).with("ordinal", Arg::count(made.ordinal)))
        }
    }
}

/// The words of a kind of record that carries no name of its own.
fn kind_word(key: Key) -> DisplayName {
    DisplayName::Made(Phrase::new(key))
}

/// The catalogue key of a made name of a kind, taking `{ $ordinal }`.
fn name_kind_key(kind: NameKind) -> Key {
    match kind {
        NameKind::Sketch => key!("name-auto-sketch"),
        NameKind::Part => key!("name-auto-part"),
        NameKind::Assembly => key!("name-auto-assembly"),
        NameKind::Body => key!("name-auto-body"),
        NameKind::Operation => key!("name-auto-node"),
        NameKind::Plane => key!("name-auto-plane"),
        NameKind::FrozenFacePlane => key!("name-plane-from-face-frozen"),
        NameKind::FrozenDeletedPlane => key!("name-plane-deleted-frozen"),
        NameKind::Point => key!("name-auto-point"),
        NameKind::Axis => key!("name-auto-axis"),
        NameKind::Joint => key!("name-auto-joint"),
        NameKind::Connector => key!("name-auto-connector"),
        NameKind::Mate => key!("name-auto-mate"),
        NameKind::Relation => key!("name-auto-relation"),
        NameKind::CompPattern => key!("name-auto-comp-pattern"),
        NameKind::Param => key!("name-auto-param"),
    }
}

/// The name of a kind of joint, as a phrase ("Revolute"): what a made name of a joint and the step that adds one say.
#[must_use]
pub fn joint_kind_name(kind: JointKind) -> Phrase {
    Phrase::new(match kind {
        JointKind::Rigid => key!("joint-kind-rigid"),
        JointKind::Revolute => key!("joint-kind-revolute"),
        JointKind::Slider => key!("joint-kind-slider"),
        JointKind::Cylindrical => key!("joint-kind-cylindrical"),
        JointKind::Planar => key!("joint-kind-planar"),
        JointKind::Ball => key!("joint-kind-ball"),
        JointKind::PinSlot => key!("joint-kind-pin-slot"),
        JointKind::Parallel => key!("joint-kind-parallel"),
    })
}

/// The name of a kind of relation, as a phrase ("Gear"): what a made name of a relation, the step that adds one and the
/// panel of mates say.
#[must_use]
pub fn relation_kind_name(kind: RelationKind) -> Phrase {
    Phrase::new(match kind {
        RelationKind::Gear => key!("relation-kind-gear"),
        RelationKind::RackPinion => key!("relation-kind-rack-pinion"),
        RelationKind::Screw => key!("relation-kind-screw"),
        RelationKind::Linear => key!("relation-kind-linear"),
    })
}

/// The name of a kind of mate, as a phrase ("Width"): what a made name of a mate and the panel of mates say.
#[must_use]
pub fn mate_kind_name(kind: &MateKind) -> Phrase {
    Phrase::new(match kind {
        MateKind::Group { .. } => key!("constraint-kind-group"),
        MateKind::Width(_) => key!("constraint-kind-width"),
        MateKind::Tangent(_) => key!("constraint-kind-tangent"),
    })
}

/// The catalogue key of the word of a kind of constraint or dimension of a sketch ("Parallel"): what its row of the
/// card of the sketch names it by and a message about it says.
#[must_use]
pub fn constraint_kind_key(kind: &ConstraintKind) -> Key {
    match kind {
        ConstraintKind::Fixed { .. } => key!("con-fixed"),
        ConstraintKind::FixedRadius { .. } => key!("con-fixed-radius"),
        ConstraintKind::Horizontal { .. } => key!("con-horizontal"),
        ConstraintKind::Vertical { .. } => key!("con-vertical"),
        ConstraintKind::Orientation { .. } => key!("con-rect-turn"),
        ConstraintKind::Coincident { .. } => key!("con-coincident"),
        ConstraintKind::Distance { .. } | ConstraintKind::CurveDistance { .. } => key!("con-name-distance"),
        ConstraintKind::Parallel { .. } => key!("con-parallel"),
        ConstraintKind::Perpendicular { .. } => key!("con-perpendicular"),
        ConstraintKind::Equal { .. } => key!("con-equal-length"),
        ConstraintKind::Angle { .. } | ConstraintKind::AngleLines { .. } => key!("con-name-angle"),
        ConstraintKind::Collinear { .. } => key!("con-collinear"),
        ConstraintKind::Midpoint { .. } | ConstraintKind::MidpointOnArc { .. } => key!("con-midpoint"),
        ConstraintKind::Tangent { .. } | ConstraintKind::TangentCurves { .. } => key!("con-tangent"),
        ConstraintKind::CircleTangent { touch: Touch::External, .. } => key!("con-circle-tangent-out"),
        ConstraintKind::CircleTangent { touch: Touch::Internal, .. } => key!("con-circle-tangent-in"),
        ConstraintKind::Symmetric { .. } => key!("con-symmetric"),
        ConstraintKind::PointOnLine { .. } => key!("con-point-on-line"),
        ConstraintKind::EqualRadius { .. } => key!("con-equal-radius"),
        ConstraintKind::PointOnCircle { .. } => key!("con-point-on-circle"),
        ConstraintKind::PointOnEllipse { .. } => key!("con-point-on-ellipse"),
        ConstraintKind::PointOnCurve { .. } => key!("con-point-on-curve"),
        ConstraintKind::Concentric { .. } => key!("con-concentric"),
        ConstraintKind::Diameter { size: RoundSize::Diameter, .. } => key!("con-name-diameter"),
        ConstraintKind::Diameter { size: RoundSize::Radius, .. } => key!("con-name-radius"),
        ConstraintKind::DistancePL { .. } => key!("con-name-distance-pl"),
        ConstraintKind::EdgeDistance { .. } => key!("con-name-edge-distance"),
        ConstraintKind::ArcLength { .. } => key!("con-name-arc-length"),
    }
}

/// The name of a kind of node, as a phrase ("Fillet"): what a made name of a node and the step that creates one say.
#[must_use]
pub fn feature_kind_name(code: FeatureCode) -> Phrase {
    Phrase::new(feature_kind_key(code))
}

/// The catalogue key that names a kind of node.
fn feature_kind_key(code: FeatureCode) -> Key {
    match code {
        FeatureCode::Sketch => key!("feature-sketch"),
        FeatureCode::Plane => key!("feature-plane"),
        FeatureCode::Point => key!("feature-point"),
        FeatureCode::Axis => key!("feature-axis"),
        FeatureCode::Prism => key!("feature-prism"),
        FeatureCode::Revolve => key!("feature-revolve"),
        FeatureCode::Sweep => key!("feature-sweep"),
        FeatureCode::Loft => key!("feature-loft"),
        FeatureCode::Primitive => key!("feature-primitive"),
        FeatureCode::Fillet => key!("feature-fillet"),
        FeatureCode::Chamfer => key!("feature-chamfer"),
        FeatureCode::Shell => key!("feature-shell"),
        FeatureCode::Draft => key!("feature-draft"),
        FeatureCode::Hole => key!("feature-hole"),
        FeatureCode::Thread => key!("feature-thread"),
        FeatureCode::Auger => key!("feature-auger"),
        FeatureCode::PushFace => key!("feature-push-face"),
        FeatureCode::RemoveFace => key!("feature-remove-face"),
        FeatureCode::Thicken => key!("feature-thicken"),
        FeatureCode::FaceCopy => key!("feature-face-copy"),
        FeatureCode::OffsetSurface => key!("feature-offset-surface"),
        FeatureCode::SurfaceReplace => key!("feature-surface-replace"),
        FeatureCode::Patch => key!("feature-patch"),
        FeatureCode::Stitch => key!("feature-stitch"),
        FeatureCode::Trim => key!("feature-trim"),
        FeatureCode::SplitFace => key!("feature-split-face"),
        FeatureCode::SplitBody => key!("feature-split-body"),
        FeatureCode::Mirror => key!("feature-mirror"),
        FeatureCode::LinearArray => key!("feature-linear-array"),
        FeatureCode::CircularArray => key!("feature-circular-array"),
        FeatureCode::BodyBoolean => key!("feature-body-boolean"),
        FeatureCode::Move => key!("feature-move"),
        FeatureCode::Piece => key!("feature-piece"),
        FeatureCode::MirrorPart => key!("feature-mirror-part"),
        FeatureCode::Instance => key!("feature-instance"),
        FeatureCode::CompPattern => key!("feature-comp-pattern"),
        FeatureCode::Import => key!("feature-import"),
        FeatureCode::MeshPiece => key!("feature-mesh-piece"),
        FeatureCode::MeshSolid => key!("feature-mesh-solid"),
        FeatureCode::MeshRecognised => key!("feature-mesh-recognised"),
    }
}

/// The name of a record.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Name {
    /// Made by the program: shown as "`<kind> <ordinal>`" in the person's language.
    Auto(AutoName),
    /// Typed by the person; shown exactly as typed.
    Given(String),
}

/// A name the program made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AutoName {
    /// What kind of record it names.
    pub kind: NameKind,
    /// Its number among the records of that kind, from 1.
    pub ordinal: u32,
}

/// The kinds of record that get automatic names. The display text of each comes from the catalogue
/// (`name-<kind>`); a joint's kind is read from the joint itself at display time, so it is not listed separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NameKind {
    /// A sketch.
    Sketch,
    /// A part.
    Part,
    /// An assembly.
    Assembly,
    /// A body.
    Body,
    /// A node of the timeline: the operation kind is read from the node at display time.
    Operation,
    /// A datum plane.
    Plane,
    /// A datum plane frozen where a face it was made on stood, when the face's body went: the released program called
    /// it "Plane from a face (frozen)", with no number.
    FrozenFacePlane,
    /// A datum plane frozen where a deleted plane stood, for what stood on it: "Plane of a deleted one (frozen)".
    FrozenDeletedPlane,
    /// A datum point.
    Point,
    /// A datum axis.
    Axis,
    /// A joint: the joint kind is read from the joint at display time.
    Joint,
    /// A mate connector.
    Connector,
    /// A mate.
    Mate,
    /// A relation between joints.
    Relation,
    /// A pattern of components.
    CompPattern,
    /// A parameter.
    Param,
}

/// WHAT THE DOCUMENT KEEPS OF BODIES, by the body: the name the program gave a body when it was first built, or one
/// the person typed, and whether the body's own tick hides it. A body is made by the rebuild and has no record of its
/// own, so this is kept beside the records, as the colours are.
///
/// The released program named a body when it was made, "Body N" with N its turn among every body the document had
/// made by then, and kept that name through every rebuild: a body built for the first time is named here once
/// (`qymcad-session` fills it after the rebuild), and a node deleted above it does not move its number. A document
/// opened from the released program keeps the names it had, so the tree reads "Body 9" as the released tree did.
///
/// The released program hid a body by its own tick in the tree beside the tick of its part: a hidden body is neither
/// drawn nor exported, and the file keeps it hidden.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BodyMarks {
    /// The names, by the body.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: BTreeMap<BodyRef, Name>,
    /// The bodies their own tick hides.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    hidden: BTreeSet<BodyRef>,
}

impl BodyMarks {
    /// The names of `map`, every body shown.
    #[must_use]
    pub fn of(map: BTreeMap<BodyRef, Name>) -> BodyMarks {
        BodyMarks { names: map, hidden: BTreeSet::new() }
    }

    /// The name kept for `body`.
    #[must_use]
    pub fn name(&self, body: BodyRef) -> Option<&Name> {
        self.names.get(&body)
    }

    /// Every body marked (named or hidden), in the order of the bodies.
    pub fn bodies(&self) -> impl Iterator<Item = BodyRef> + '_ {
        let mut all: BTreeSet<BodyRef> = self.names.keys().copied().collect();
        all.extend(self.hidden.iter().copied());
        all.into_iter()
    }

    /// Every name kept, in the order of the bodies.
    pub fn names(&self) -> impl Iterator<Item = &Name> {
        self.names.values()
    }

    /// Whether `body` is drawn: hidden only by its own tick.
    #[must_use]
    pub fn visibility(&self, body: BodyRef) -> Visibility {
        if self.hidden.contains(&body) { Visibility::Hidden } else { Visibility::Shown }
    }

    /// Whether nothing is kept of any body: a file that keeps nothing writes nothing of them.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.hidden.is_empty()
    }

    /// Names `body`, replacing the name it had.
    pub fn set_name(&mut self, body: BodyRef, name: Name) {
        let _was = self.names.insert(body, name);
    }

    /// Shows or hides `body` by its own tick.
    pub fn set_visibility(&mut self, body: BodyRef, visibility: Visibility) {
        let _changed = match visibility {
            Visibility::Shown => self.hidden.remove(&body),
            Visibility::Hidden => self.hidden.insert(body),
        };
    }

    /// Forgets what is kept of the bodies of `node`: a node deleted takes the names and the ticks of its bodies with
    /// it.
    pub fn forget_node(&mut self, node: Id<Node>) {
        self.names.retain(|body, _| body.node != node);
        self.hidden.retain(|body| body.node != node);
    }
}
