//! The kinds of records a slot, a menu over tree rows and a reopen name: one per kind of [`AnyId`], the kinds of
//! sketch item a drawing tool reopens, the shapes of a primitive. The one job owned here: the kind of a record is read
//! in one place, so a tree row taken by a slot and a double click on a sketch item find their tool by the same rule.

use qymcad_doc::{
    AnyId, DocView, EntityKind, FeatureCode, FeatureKind, FigureShape, MateKind, PatternKind, PrimitiveShape,
};

use crate::{ReopenTarget, Reopens};

/// The kind of a record, as a tree row or a menu over rows names it: one per kind of [`AnyId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RowKind {
    /// A parameter.
    Param,
    /// A sketch.
    Sketch,
    /// A point of a sketch.
    SketchPoint,
    /// A curve of a sketch.
    Entity,
    /// A constraint or a dimension.
    Constraint,
    /// A figure of a sketch.
    Figure,
    /// A pattern of a sketch.
    Pattern,
    /// A text.
    Text,
    /// A note.
    Note,
    /// A projection.
    Projection,
    /// An offset group.
    Offset,
    /// A contour.
    Contour,
    /// A node of the timeline.
    Node,
    /// A plane: the row of a datum plane, or a base plane under the Origin.
    Plane,
    /// A datum point.
    Point,
    /// A datum axis.
    Axis,
    /// A part or an assembly.
    Component,
    /// A mate connector.
    Connector,
    /// A joint.
    Joint,
    /// A mate.
    Mate,
    /// A relation between joints.
    Relation,
    /// A pattern of components.
    CompPattern,
    /// A reference into another component.
    ExternalRef,
    /// An embedded source file.
    Source,
    /// A free contour.
    FreeContour,
}

impl RowKind {
    /// The kind of a record.
    #[must_use]
    pub fn of(id: AnyId) -> RowKind {
        match id {
            AnyId::Param(_) => RowKind::Param,
            AnyId::Sketch(_) => RowKind::Sketch,
            AnyId::SketchPoint(_) => RowKind::SketchPoint,
            AnyId::Entity(_) => RowKind::Entity,
            AnyId::Constraint(_) => RowKind::Constraint,
            AnyId::Figure(_) => RowKind::Figure,
            AnyId::Pattern(_) => RowKind::Pattern,
            AnyId::Text(_) => RowKind::Text,
            AnyId::Note(_) => RowKind::Note,
            AnyId::Projection(_) => RowKind::Projection,
            AnyId::Offset(_) => RowKind::Offset,
            AnyId::Contour(_) => RowKind::Contour,
            AnyId::Node(_) => RowKind::Node,
            AnyId::Plane(_) => RowKind::Plane,
            AnyId::Point(_) => RowKind::Point,
            AnyId::Axis(_) => RowKind::Axis,
            AnyId::Component(_) => RowKind::Component,
            AnyId::Connector(_) => RowKind::Connector,
            AnyId::Joint(_) => RowKind::Joint,
            AnyId::Mate(_) => RowKind::Mate,
            AnyId::Relation(_) => RowKind::Relation,
            AnyId::CompPattern(_) => RowKind::CompPattern,
            AnyId::ExternalRef(_) => RowKind::ExternalRef,
            AnyId::Source(_) => RowKind::Source,
            AnyId::FreeContour(_) => RowKind::FreeContour,
        }
    }
}

/// The kinds of sketch item a drawing tool reopens: the tool that drew it opens again on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SketchReopen {
    /// A line not part of a figure.
    Line,
    /// An arc not part of a figure.
    Arc,
    /// The arc of a rounded corner: an arc each end of which is an end of a line.
    Rounding,
    /// A circle.
    Circle,
    /// An ellipse.
    Ellipse,
    /// A spline.
    Spline,
    /// A rectangle, by any of its sides.
    Rectangle,
    /// A regular polygon, by any of its sides.
    Polygon,
    /// A slot, by any of its curves.
    Slot,
    /// A linear pattern, by its record or any copy it laid.
    LinearPattern,
    /// A circular pattern, by its record or any copy it laid.
    CircularPattern,
    /// A pattern along a path, by its record or any copy it laid.
    PathPattern,
    /// A mirror, by its record, the copies it laid or a curve or a point it reflects.
    Mirror,
    /// A text.
    Text,
    /// A note.
    Note,
    /// A dimension.
    Dimension,
}

impl SketchReopen {
    /// The kind of sketch item `item` is, as its reopening tool is found: a curve of a figure is that figure, and so is
    /// the dimension of the circle of a polygon ([`qymcad_doc::SketchRec::figure_of`]); a copy a pattern laid is that
    /// pattern, a curve of its source its own figure or curve. `None` for an id that is no item of a sketch or an item
    /// no tool reopens (a point no pattern laid or copies, a constraint that is no dimension).
    #[must_use]
    pub fn of(item: AnyId, doc: &DocView<'_>) -> Option<SketchReopen> {
        let sketch = doc.sketch(doc.sketch_of(item)?)?;
        match item {
            AnyId::Entity(id) => {
                // a copy a pattern laid reopens the pattern first, a copy of a rectangle or a polygon too: the copy is
                // a figure of its own, and asked first the figure took the double click from the pattern. A curve of
                // the source is the person's own geometry and reopens its own figure or curve, as other modellers
                // reopen it; the pattern of a source is reached by a copy or by the menu
                if let Some(pattern) = sketch.pattern_of(item).filter(|pattern| pattern.copies.contains(&id)) {
                    return Some(SketchReopen::of_pattern(&pattern.kind));
                }
                if let Some(figure) = sketch.figure_of(item) {
                    return Some(SketchReopen::of_figure(&figure.shape));
                }
                sketch.entities.get(id).map(|entity| match entity.kind {
                    EntityKind::Line(_) => SketchReopen::Line,
                    // THE ARC OF A ROUNDED CORNER, each end an end of a line, is reopened by the rounding: its size
                    // typed sizes the rounding
                    EntityKind::Arc(arc) if rounds_a_corner(sketch, id, &[arc.start, arc.end]) => {
                        SketchReopen::Rounding
                    }
                    // the arc of an ellipse between two lines is a rounding of two distances, sized by the fillet
                    EntityKind::Ellipse { span: Some(span), .. }
                        if rounds_a_corner(sketch, id, &[span.from, span.to]) =>
                    {
                        SketchReopen::Rounding
                    }
                    EntityKind::Arc(_) => SketchReopen::Arc,
                    EntityKind::Circle { .. } => SketchReopen::Circle,
                    EntityKind::Ellipse { .. } => SketchReopen::Ellipse,
                    EntityKind::Spline { .. } => SketchReopen::Spline,
                })
            }
            // a point a pattern laid, or one it copies, reopens the pattern, as a copy of a curve does
            AnyId::SketchPoint(_) => sketch.pattern_of(item).map(|pattern| SketchReopen::of_pattern(&pattern.kind)),
            AnyId::Figure(id) => sketch.figures.get(id).map(|figure| SketchReopen::of_figure(&figure.shape)),
            AnyId::Pattern(_) => sketch.pattern_of(item).map(|pattern| SketchReopen::of_pattern(&pattern.kind)),
            AnyId::Text(_) => Some(SketchReopen::Text),
            AnyId::Note(_) => Some(SketchReopen::Note),
            AnyId::Constraint(id) => match sketch.figure_of(item) {
                Some(figure) => Some(SketchReopen::of_figure(&figure.shape)),
                None => sketch.constraints.get(id).and_then(|c| c.dimension()).map(|_| SketchReopen::Dimension),
            },
            AnyId::Param(_)
            | AnyId::Sketch(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_)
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
            | AnyId::FreeContour(_) => None,
        }
    }

    fn of_figure(shape: &FigureShape) -> SketchReopen {
        match shape {
            FigureShape::Rectangle(_) => SketchReopen::Rectangle,
            FigureShape::Polygon(_) => SketchReopen::Polygon,
            FigureShape::Slot => SketchReopen::Slot,
        }
    }

    fn of_pattern(kind: &PatternKind) -> SketchReopen {
        match kind {
            PatternKind::Linear(_) => SketchReopen::LinearPattern,
            PatternKind::Circular(_) => SketchReopen::CircularPattern,
            PatternKind::Path(_) => SketchReopen::PathPattern,
            PatternKind::Mirror(_) => SketchReopen::Mirror,
        }
    }
}

/// The kind of a mate: each is reopened by the tool that makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MateReopen {
    /// Components held rigidly together.
    Group,
    /// A body midway between two walls.
    Width,
    /// Two surfaces touching.
    Tangent,
}

impl MateReopen {
    /// Every kind.
    pub const ALL: [MateReopen; 3] = [MateReopen::Group, MateReopen::Width, MateReopen::Tangent];

    /// The kind of a mate.
    #[must_use]
    pub fn of(kind: &MateKind) -> MateReopen {
        match kind {
            MateKind::Group { .. } => MateReopen::Group,
            MateKind::Width(_) => MateReopen::Width,
            MateKind::Tangent(_) => MateReopen::Tangent,
        }
    }
}

/// The shape of a primitive node: each is reopened by the tool that makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PrimitiveKind {
    /// A box.
    Box,
    /// A cylinder.
    Cylinder,
    /// A sphere.
    Sphere,
    /// A cone.
    Cone,
    /// A torus.
    Torus,
    /// A prism.
    Prism,
}

impl PrimitiveKind {
    /// Every shape.
    pub const ALL: [PrimitiveKind; 6] = [
        PrimitiveKind::Box,
        PrimitiveKind::Cylinder,
        PrimitiveKind::Sphere,
        PrimitiveKind::Cone,
        PrimitiveKind::Torus,
        PrimitiveKind::Prism,
    ];

    /// The shape of a primitive.
    #[must_use]
    pub fn of(shape: &PrimitiveShape) -> PrimitiveKind {
        match shape {
            PrimitiveShape::Box { .. } => PrimitiveKind::Box,
            PrimitiveShape::Cylinder { .. } => PrimitiveKind::Cylinder,
            PrimitiveShape::Sphere { .. } => PrimitiveKind::Sphere,
            PrimitiveShape::Cone { .. } => PrimitiveKind::Cone,
            PrimitiveShape::Torus { .. } => PrimitiveKind::Torus,
            PrimitiveShape::Prism { .. } => PrimitiveKind::Prism,
        }
    }
}

impl Reopens {
    /// The kinds a record answers to, the most particular first: a primitive node its shape, then its kind of node;
    /// any other record its one kind. The registry gives the record to the tool of the first kind a tool reopens.
    /// Empty for a record the document does not hold, or a sketch item no tool reopens.
    #[must_use]
    pub fn of(target: &ReopenTarget, doc: &DocView<'_>) -> Vec<Reopens> {
        match *target {
            ReopenTarget::Node(node) => match doc.node(node).map(|node| &node.kind) {
                Some(FeatureKind::Primitive(primitive)) => {
                    vec![Reopens::Primitive(PrimitiveKind::of(&primitive.shape)), Reopens::Node(FeatureCode::Primitive)]
                }
                Some(kind) => vec![Reopens::Node(kind.code())],
                None => Vec::new(),
            },
            ReopenTarget::Joint(_) => vec![Reopens::Joint],
            ReopenTarget::AddOn(item) => vec![Reopens::AddOn(item.kind())],
            ReopenTarget::Relation(_) => vec![Reopens::Relation],
            ReopenTarget::CompPattern(_) => vec![Reopens::CompPattern],
            ReopenTarget::Connector(_) => vec![Reopens::Connector],
            ReopenTarget::Mate(mate) => {
                doc.mate(mate).map(|mate| Reopens::Mate(MateReopen::of(&mate.kind))).into_iter().collect()
            }
            ReopenTarget::SketchItem(item) => {
                SketchReopen::of(item, doc).map(Reopens::SketchItem).into_iter().collect()
            }
        }
    }

    /// The kinds that, every one reopened, cover the kind of node `code`: the shapes of a primitive, or none for a
    /// kind whose nodes have no choice of their own.
    #[must_use]
    pub fn choices_of(code: FeatureCode) -> Vec<Reopens> {
        if code == FeatureCode::Primitive {
            PrimitiveKind::ALL.into_iter().map(Reopens::Primitive).collect()
        } else {
            Vec::new()
        }
    }
}

/// Whether the curve `curve` of `sketch` rounds a corner: each of its `ends` is an end of a line of the sketch - the
/// arc of a rounding, or the arc of an ellipse of a rounding of two distances, reopened by the rounding.
fn rounds_a_corner(
    sketch: &qymcad_doc::SketchRec,
    curve: qymcad_doc::Id<qymcad_doc::EntityRec>,
    ends: &[qymcad_doc::Id<qymcad_doc::SketchPointRec>],
) -> bool {
    ends.iter().all(|end| {
        sketch.entities.iter().any(|other| {
            other.id != curve && matches!(other.kind, EntityKind::Line(line) if line.start == *end || line.end == *end)
        })
    })
}
