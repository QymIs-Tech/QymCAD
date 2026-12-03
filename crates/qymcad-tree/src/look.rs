//! What a row of the tree says: its glyph, its words, red or yellow with the rebuild's words, and whether it builds.

use qymcad_doc::{
    AnyId, Combine, CompPatternLayout, ComponentRec, DocView, FeatureKind, Id, Name, Node, NodeState, PrimitiveShape,
    display_name, shown_name,
};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};

use crate::words::{Numbers, Worded, operation_words};
use crate::{Group, Mark, Repeated, Shows, TreeInput, TreeRow};

/// THE GLYPH OF A ROW: what kind of thing it stands for, drawn by the window as the icon of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// A body, a part, an extrusion, a boss, a box.
    Cube,
    /// A part repeated from another: a clone, an instance.
    CubeTransparent,
    /// The source a pattern of components or a mirror repeats, standing under it.
    Source,
    /// An assembly, a loft.
    Stack,
    /// A sketch.
    Sketch,
    /// A datum plane.
    Plane,
    /// A datum point.
    Point,
    /// A datum axis.
    Axis,
    /// A cylinder.
    Cylinder,
    /// A rounding, a hole, a sphere, a torus.
    Circle,
    /// A regular prism.
    Hexagon,
    /// A chamfer.
    Triangle,
    /// A shell.
    Shell,
    /// A linear pattern.
    LinearPattern,
    /// A circular pattern.
    CircularPattern,
    /// A mirror.
    Mirror,
    /// A cut, a trim.
    Scissors,
    /// An intersection, a boolean of bodies.
    Intersect,
    /// A move.
    Move,
    /// A thread, an auger.
    Spiral,
    /// An import.
    Import,
    /// A face pushed.
    PushFace,
    /// Sheets sewn.
    Stitch,
    /// A patch.
    Patch,
    /// Faces replaced.
    Replace,
    /// Faces copied.
    FaceCopy,
    /// A surface offset.
    Offset,
    /// Faces removed.
    Erase,
    /// Faces split.
    SplitFace,
    /// A face thickened.
    Thicken,
    /// A body split.
    SplitBody,
    /// A draft.
    Draft,
}

/// Whether the node of a row builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Building {
    /// It builds (or the row is not a node).
    Built,
    /// It stands below the rollback bar.
    PastBar,
    /// The person switched it off.
    SwitchedOff,
}

/// What follows the words of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Tail {
    /// Words that run on from the row's own (", surface", " - cut", " (2 starts)").
    Words(Phrase),
    /// A signed offset written after a space ("+5"): a length, the plus a phrase of the catalogue.
    Signed(Arg),
}

/// WHAT A ROW SAYS.
#[derive(Clone, Debug, PartialEq)]
pub struct RowLook {
    /// The glyph before the words.
    pub glyph: Glyph,
    /// The words: the name a person typed, or the made words of what the row stands for.
    pub words: DisplayName,
    /// What follows the words.
    pub tail: Option<Tail>,
    /// What the rebuild said of its node.
    pub mark: Option<Mark>,
    /// Whether its node builds.
    pub building: Building,
    /// The part a component repeats, when it is a clone of another, and how the row marks it.
    pub clone_of: Option<CloneMark>,
}

/// THE MARK OF A CLONE after the words of its row: the part it repeats, the word of the mark and what it says under
/// the pointer (the original named), as the released tree marked it.
#[derive(Clone, Debug, PartialEq)]
pub struct CloneMark {
    /// The part repeated.
    pub of: Id<ComponentRec>,
    /// The word of the mark.
    pub words: Phrase,
    /// What the mark says under the pointer.
    pub hint: Phrase,
}

impl RowLook {
    fn plain(glyph: Glyph, words: DisplayName) -> RowLook {
        RowLook { glyph, words, tail: None, mark: None, building: Building::Built, clone_of: None }
    }
}

/// WHAT ROW `row` OF THE TREE SAYS.
#[must_use]
pub fn look(input: &TreeInput<'_>, row: &TreeRow) -> RowLook {
    let doc = input.doc;
    if let Shows::Body { body } = row.shows {
        let look = RowLook::plain(Glyph::Cube, crate::body_words(input, body));
        return RowLook { mark: scattered_mark(input, input.context), ..look };
    }
    if let AnyId::Component(component) = row.id {
        return RowLook { mark: scattered_mark(input, component), ..component_look(input, component, row.repeated) };
    }
    if let AnyId::Node(node) = row.id
        && let Some(record) = doc.node(node)
    {
        return node_look(input, record, row.group);
    }
    RowLook::plain(Glyph::Cube, display_name(&doc, row.id))
}

/// The yellow mark of a part whose bodies stand apart ([`crate::Facts::scattered`]): on its row, and on the rows of
/// its bodies inside it, where it has no row of its own.
fn scattered_mark(input: &TreeInput<'_>, part: Id<ComponentRec>) -> Option<Mark> {
    input.facts.scattered.contains(&part).then(|| {
        Mark::Warned(Phrase::new(key!("tree-part-bodies-apart")).with("n", Arg::count(input.facts.bodies_of(part))))
    })
}

/// A component of the context: an assembly, a part, the source of a pattern or a mirror of the context standing under
/// its row (`repeated`), or a clone of another part saying so.
fn component_look(input: &TreeInput<'_>, component: Id<ComponentRec>, repeated: Repeated) -> RowLook {
    let doc = input.doc;
    let words = display_name(&doc, AnyId::Component(component));
    let assembly = doc.component(component).is_some_and(|record| record.kind == qymcad_doc::ComponentKind::Assembly);
    // the source of a pattern or a mirror of the context stands under it, told from what it made by a glyph of its own
    if repeated == Repeated::Source {
        return RowLook::plain(Glyph::Source, words);
    }
    if assembly {
        return RowLook::plain(Glyph::Stack, words);
    }
    let clone_of = match doc.timeline().instance_of(component).map(|node| &node.kind) {
        Some(FeatureKind::Instance(instance)) => Some(instance.source),
        Some(_) | None => None,
    };
    let glyph = if clone_of.is_some() { Glyph::CubeTransparent } else { Glyph::Cube };
    let clone_of = clone_of.map(|of| CloneMark {
        of,
        words: Phrase::new(key!("tree-clone-mark")),
        hint: Phrase::new(key!("tree-clone-hint"))
            .with("name", qymcad_doc::display_name_arg(&doc, AnyId::Component(of))),
    });
    RowLook { clone_of, ..RowLook::plain(glyph, words) }
}

/// A node of the timeline: a sketch, a datum, a pattern of components, a mirror of a part or an operation.
fn node_look(input: &TreeInput<'_>, node: &Node, group: Group) -> RowLook {
    let doc = input.doc;
    let mark = input.facts.marks.get(&node.id).cloned();
    let building = building_of(doc, node);
    let base = if let FeatureKind::Sketch(sketch) = node.kind {
        RowLook::plain(Glyph::Sketch, display_name(&doc, AnyId::Sketch(sketch)))
    } else if let FeatureKind::Plane(plane) = node.kind {
        datum(doc.plane(plane).map(|r| &r.name), Glyph::Plane, key!("name-plane"))
    } else if let FeatureKind::Point(point) = node.kind {
        datum(doc.point(point).map(|r| &r.name), Glyph::Point, key!("name-datum-point"))
    } else if let FeatureKind::Axis(axis) = node.kind {
        datum(doc.axis(axis).map(|r| &r.name), Glyph::Axis, key!("name-datum-axis"))
    } else if let FeatureKind::CompPattern(pattern) = node.kind {
        pattern_look(doc, pattern)
    } else {
        operation_look(input, node, &node.kind)
    };
    // a datum's and a pattern's row say nothing of the rebuild, as the released rows of those did not; a mirror among
    // the components says it as an operation does
    let mirror = matches!(node.kind, FeatureKind::MirrorPart(_));
    let said = mirror || matches!(group, Group::Construction | Group::Sketches);
    RowLook {
        mark: mark.filter(|_| said),
        building: if mirror || group == Group::Construction { building } else { Building::Built },
        ..base
    }
}

/// The words of the row of a datum or of a pattern of components, for a card that names one.
pub(crate) fn record_words(doc: DocView<'_>, node: &Node) -> DisplayName {
    match node.kind {
        FeatureKind::Plane(plane) => datum(doc.plane(plane).map(|r| &r.name), Glyph::Plane, key!("name-plane")).words,
        FeatureKind::Point(point) => {
            datum(doc.point(point).map(|r| &r.name), Glyph::Point, key!("name-datum-point")).words
        }
        FeatureKind::Axis(axis) => datum(doc.axis(axis).map(|r| &r.name), Glyph::Axis, key!("name-datum-axis")).words,
        FeatureKind::CompPattern(pattern) => pattern_look(doc, pattern).words,
        FeatureKind::Sketch(sketch) => display_name(&doc, AnyId::Sketch(sketch)),
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => display_name(&doc, AnyId::Node(node.id)),
    }
}

/// A datum's row: the name typed, else its made name with its number ("Plane 2"), so two datums of one kind are told
/// apart in the tree as on their cards; a plane frozen where a face or a deleted plane stood, by its own made words
/// ("Plane from a face (frozen)").
fn datum(name: Option<&Name>, glyph: Glyph, word: qymcad_phrase::Key) -> RowLook {
    RowLook::plain(glyph, name.map_or_else(|| DisplayName::Made(Phrase::new(word)), shown_name))
}

/// A pattern of components: its name and how many instances it lays, the source among them.
fn pattern_look(doc: DocView<'_>, pattern: Id<qymcad_doc::CompPatternRec>) -> RowLook {
    let Some(record) = doc.comp_pattern(pattern) else {
        return RowLook::plain(Glyph::LinearPattern, display_name(&doc, AnyId::CompPattern(pattern)));
    };
    let glyph = match record.layout {
        CompPatternLayout::Linear(_) => Glyph::LinearPattern,
        CompPatternLayout::Circular { .. } => Glyph::CircularPattern,
    };
    let words = Phrase::new(key!("feat-comp-pattern"))
        .with("name", qymcad_doc::display_name_arg(&doc, AnyId::CompPattern(pattern)))
        .with("n", Arg::count(record.copies.len().saturating_add(1)));
    RowLook::plain(glyph, DisplayName::Made(words))
}

/// Whether a node builds: switched off by the person, below the rollback bar, or built.
pub(crate) fn building_of(doc: DocView<'_>, node: &Node) -> Building {
    if node.state == NodeState::Suppressed {
        return Building::SwitchedOff;
    }
    if doc.timeline().put_aside(node.id) { Building::PastBar } else { Building::Built }
}

/// An operation: the name a person typed beside the glyph of its kind, else its words with its main numbers.
fn operation_look(input: &TreeInput<'_>, node: &Node, kind: &FeatureKind) -> RowLook {
    if let Name::Given(text) = &node.name {
        return RowLook::plain(named_glyph(kind), DisplayName::Given(text.clone()));
    }
    let numbers = Numbers { input, node: node.id };
    match operation_words(input, &numbers, kind) {
        Some(Worded { glyph, words, tail }) => RowLook { tail, ..RowLook::plain(glyph, DisplayName::Made(words)) },
        None => RowLook::plain(Glyph::Cube, display_name(&input.doc, AnyId::Node(node.id))),
    }
}

/// The glyph beside a name a person gave an operation.
fn named_glyph(kind: &FeatureKind) -> Glyph {
    match kind {
        FeatureKind::Primitive(primitive) => match primitive.shape {
            PrimitiveShape::Cylinder { .. } => Glyph::Cylinder,
            PrimitiveShape::Sphere { .. } | PrimitiveShape::Torus { .. } => Glyph::Circle,
            PrimitiveShape::Prism { .. } => Glyph::Hexagon,
            PrimitiveShape::Box { .. } | PrimitiveShape::Cone { .. } => Glyph::Cube,
        },
        FeatureKind::Prism(prism) => combine_glyph(prism.combine),
        FeatureKind::Fillet(_) | FeatureKind::Hole(_) => Glyph::Circle,
        FeatureKind::BodyBoolean(_) => Glyph::Intersect,
        FeatureKind::PushFace(_) => Glyph::PushFace,
        FeatureKind::RemoveFace(_) => Glyph::Erase,
        FeatureKind::SplitBody(_) => Glyph::SplitBody,
        FeatureKind::Instance(_) => Glyph::CubeTransparent,
        FeatureKind::Thicken(_) => Glyph::Thicken,
        FeatureKind::SplitFace(_) => Glyph::SplitFace,
        FeatureKind::Chamfer(_) => Glyph::Triangle,
        FeatureKind::Shell(_) => Glyph::Shell,
        FeatureKind::LinearArray(_) => Glyph::LinearPattern,
        FeatureKind::CircularArray(_) => Glyph::CircularPattern,
        FeatureKind::Mirror(_) => Glyph::Mirror,
        FeatureKind::Move(_) => Glyph::Move,
        FeatureKind::Thread(_) => Glyph::Spiral,
        FeatureKind::Import(_) | FeatureKind::MeshPiece(_) => Glyph::Import,
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Auger(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => Glyph::Cube,
    }
}

/// The glyph of a profile operation: scissors for a cut, the intersection for an intersection, a cube otherwise.
pub(crate) fn combine_glyph(combine: Combine) -> Glyph {
    match combine {
        Combine::Cut(_) => Glyph::Scissors,
        Combine::Intersect(_) => Glyph::Intersect,
        Combine::NewBody | Combine::Add(_) => Glyph::Cube,
    }
}
