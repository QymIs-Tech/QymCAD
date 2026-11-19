//! The read view of a document: `&` getters for every store and record of a [`Document`], and nothing mutable.

use super::{
    AxisRec, Colours, CompPatternRec, ComponentRec, ComponentTree, ConnectorRec, DocMeta, DocSettings, Document,
    ExternalRefRec, FreeContourRec, Id, JointRec, MateRec, Names, Node, ParamRec, PlaneRec, PointRec, RelationRec,
    SketchRec, SourceRec, Store, Timeline, Units,
};
use qymcad_value::Code;

use crate::{AnyId, BodyMarks, MateKind, Sections, WidthMate};

/// The read view of a document: `&` getters for every store and record, nothing mutable. Every reader of the program
/// (panels, tools, picks, the scene, the rebuild, the file writer) reads through it.
#[derive(Clone, Copy, Debug)]
pub struct DocView<'a> {
    pub(super) doc: &'a Document,
}

impl<'a> DocView<'a> {
    /// The document itself, for the doors that take `&Document` ([`crate::evaluate`], [`Document::authored_key`],
    /// [`Document::audit`]).
    #[must_use]
    pub fn doc(&self) -> &'a Document {
        self.doc
    }

    /// The properties the person wrote.
    #[must_use]
    pub fn meta(&self) -> &'a DocMeta {
        &self.doc.meta
    }

    /// Units and quality.
    #[must_use]
    pub fn settings(&self) -> DocSettings {
        self.doc.settings
    }

    /// The units.
    #[must_use]
    pub fn units(&self) -> Units {
        self.doc.settings.units
    }

    /// The global parameters.
    #[must_use]
    pub fn params(&self) -> &'a Store<ParamRec> {
        &self.doc.params
    }

    /// One parameter.
    #[must_use]
    pub fn param(&self, id: Id<ParamRec>) -> Option<&'a ParamRec> {
        self.doc.params.get(id)
    }

    /// The names of values other than parameters.
    #[must_use]
    pub fn names(&self) -> &'a Names {
        &self.doc.names
    }

    /// The sketches.
    #[must_use]
    pub fn sketches(&self) -> &'a Store<SketchRec> {
        &self.doc.sketches
    }

    /// One sketch.
    #[must_use]
    pub fn sketch(&self, id: Id<SketchRec>) -> Option<&'a SketchRec> {
        self.doc.sketches.get(id)
    }

    /// The timeline.
    #[must_use]
    pub fn timeline(&self) -> &'a Timeline {
        &self.doc.timeline
    }

    /// One node of the timeline.
    #[must_use]
    pub fn node(&self, id: Id<Node>) -> Option<&'a Node> {
        self.doc.timeline.nodes.get(id)
    }

    /// The datum planes.
    #[must_use]
    pub fn planes(&self) -> &'a Store<PlaneRec> {
        &self.doc.planes
    }

    /// One datum plane.
    #[must_use]
    pub fn plane(&self, id: Id<PlaneRec>) -> Option<&'a PlaneRec> {
        self.doc.planes.get(id)
    }

    /// The datum points.
    #[must_use]
    pub fn points(&self) -> &'a Store<PointRec> {
        &self.doc.points
    }

    /// One datum point.
    #[must_use]
    pub fn point(&self, id: Id<PointRec>) -> Option<&'a PointRec> {
        self.doc.points.get(id)
    }

    /// The datum axes.
    #[must_use]
    pub fn axes(&self) -> &'a Store<AxisRec> {
        &self.doc.axes
    }

    /// One datum axis.
    #[must_use]
    pub fn axis(&self, id: Id<AxisRec>) -> Option<&'a AxisRec> {
        self.doc.axes.get(id)
    }

    /// The component tree.
    #[must_use]
    pub fn components(&self) -> &'a ComponentTree {
        &self.doc.components
    }

    /// One component.
    #[must_use]
    pub fn component(&self, id: Id<ComponentRec>) -> Option<&'a ComponentRec> {
        self.doc.components.store.get(id)
    }

    /// The root assembly.
    #[must_use]
    pub fn root(&self) -> Id<ComponentRec> {
        self.doc.components.root
    }

    /// The mate connectors.
    #[must_use]
    pub fn connectors(&self) -> &'a Store<ConnectorRec> {
        &self.doc.connectors
    }

    /// One mate connector.
    #[must_use]
    pub fn connector(&self, id: Id<ConnectorRec>) -> Option<&'a ConnectorRec> {
        self.doc.connectors.get(id)
    }

    /// The joints.
    #[must_use]
    pub fn joints(&self) -> &'a Store<JointRec> {
        &self.doc.joints
    }

    /// One joint.
    #[must_use]
    pub fn joint(&self, id: Id<JointRec>) -> Option<&'a JointRec> {
        self.doc.joints.get(id)
    }

    /// The mates.
    #[must_use]
    pub fn mates(&self) -> &'a Store<MateRec> {
        &self.doc.mates
    }

    /// One mate.
    #[must_use]
    pub fn mate(&self, id: Id<MateRec>) -> Option<&'a MateRec> {
        self.doc.mates.get(id)
    }

    /// The joints and the width mates that stand on a connector, each once: what a connector made for one of them
    /// ([`crate::ConnectorLife::OfJoint`]) is taken by, so a second may not stand on it and the audit finds it used
    /// exactly once.
    #[must_use]
    pub fn standing_on(&self, connector: Id<ConnectorRec>) -> Vec<AnyId> {
        let joints = self
            .doc
            .joints
            .iter()
            .filter(|joint| joint.first == connector || joint.second == connector)
            .map(|joint| AnyId::Joint(joint.id));
        let mates = self
            .doc
            .mates
            .iter()
            .filter(|mate| match &mate.kind {
                MateKind::Width(WidthMate { first_wall, second_wall, tab }) => {
                    [first_wall, second_wall, tab].contains(&&connector)
                }
                MateKind::Group { .. } | MateKind::Tangent(_) => false,
            })
            .map(|mate| AnyId::Mate(mate.id));
        joints.chain(mates).collect()
    }

    /// The relations between joints.
    #[must_use]
    pub fn relations(&self) -> &'a Store<RelationRec> {
        &self.doc.relations
    }

    /// One relation.
    #[must_use]
    pub fn relation(&self, id: Id<RelationRec>) -> Option<&'a RelationRec> {
        self.doc.relations.get(id)
    }

    /// The patterns of components.
    #[must_use]
    pub fn comp_patterns(&self) -> &'a Store<CompPatternRec> {
        &self.doc.comp_patterns
    }

    /// One pattern of components.
    #[must_use]
    pub fn comp_pattern(&self, id: Id<CompPatternRec>) -> Option<&'a CompPatternRec> {
        self.doc.comp_patterns.get(id)
    }

    /// The references into other components' geometry.
    #[must_use]
    pub fn external_refs(&self) -> &'a Store<ExternalRefRec> {
        &self.doc.external_refs
    }

    /// One external reference.
    #[must_use]
    pub fn external_ref(&self, id: Id<ExternalRefRec>) -> Option<&'a ExternalRefRec> {
        self.doc.external_refs.get(id)
    }

    /// The embedded originals of imported files.
    #[must_use]
    pub fn sources(&self) -> &'a Store<SourceRec> {
        &self.doc.sources
    }

    /// One embedded original.
    #[must_use]
    pub fn source(&self, id: Id<SourceRec>) -> Option<&'a SourceRec> {
        self.doc.sources.get(id)
    }

    /// The free contours, standing outside every sketch.
    #[must_use]
    pub fn free_contours(&self) -> &'a Store<FreeContourRec> {
        &self.doc.free_contours
    }

    /// One free contour.
    #[must_use]
    pub fn free_contour(&self, id: Id<FreeContourRec>) -> Option<&'a FreeContourRec> {
        self.doc.free_contours.get(id)
    }

    /// The colours files gave to parts, faces and triangles.
    #[must_use]
    pub fn colours(&self) -> &'a Colours {
        &self.doc.colours
    }

    /// The names kept for bodies.
    #[must_use]
    pub fn body_marks(&self) -> &'a BodyMarks {
        &self.doc.body_marks
    }

    /// The sections add-ons keep, byte for byte as stored.
    #[must_use]
    pub fn sections(&self) -> &'a Sections {
        &self.doc.sections
    }

    /// The bytes of the section the add-on of `code` keeps, when the document holds one.
    #[must_use]
    pub fn section(&self, code: &Code) -> Option<&'a [u8]> {
        self.doc.sections.get(code)
    }

    /// Whether the document holds a record with this id. An item of a sketch is looked for in every sketch.
    #[must_use]
    pub fn holds(&self, id: AnyId) -> bool {
        let doc = self.doc;
        match id {
            AnyId::Param(i) => doc.params.contains(i),
            AnyId::Sketch(i) => doc.sketches.contains(i),
            AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_) => self.sketch_of(id).is_some(),
            AnyId::Node(i) => doc.timeline.nodes.contains(i),
            AnyId::Plane(i) => doc.planes.contains(i),
            AnyId::Point(i) => doc.points.contains(i),
            AnyId::Axis(i) => doc.axes.contains(i),
            AnyId::Component(i) => doc.components.store.contains(i),
            AnyId::Connector(i) => doc.connectors.contains(i),
            AnyId::Joint(i) => doc.joints.contains(i),
            AnyId::Mate(i) => doc.mates.contains(i),
            AnyId::Relation(i) => doc.relations.contains(i),
            AnyId::CompPattern(i) => doc.comp_patterns.contains(i),
            AnyId::ExternalRef(i) => doc.external_refs.contains(i),
            AnyId::Source(i) => doc.sources.contains(i),
            AnyId::FreeContour(i) => doc.free_contours.contains(i),
        }
    }

    /// The sketch an item of a sketch lives in; `None` for an id of another kind, or an item no sketch holds.
    #[must_use]
    pub fn sketch_of(&self, item: AnyId) -> Option<Id<SketchRec>> {
        let holds = |s: &&SketchRec| match item {
            AnyId::SketchPoint(id) => s.points.contains(id),
            AnyId::Entity(id) => s.entities.contains(id),
            AnyId::Constraint(id) => s.constraints.contains(id),
            AnyId::Figure(id) => s.figures.contains(id),
            AnyId::Pattern(id) => s.patterns.contains(id),
            AnyId::Text(id) => s.texts.contains(id),
            AnyId::Note(id) => s.notes.contains(id),
            AnyId::Projection(id) => s.projections.contains(id),
            AnyId::Offset(id) => s.offsets.contains(id),
            AnyId::Contour(id) => s.contours.contains(id),
            AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Node(_)
            | AnyId::Plane(_)
            | AnyId::Point(_)
            | AnyId::Axis(_)
            | AnyId::Component(_)
            | AnyId::Connector(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_)
            | AnyId::FreeContour(_) => false,
        };
        self.doc.sketches.iter().find(holds).map(|s| s.id)
    }
}
