//! A document with one part and the steps the revalidation contract runs on it (a box, a split of a body, a split of
//! faces, a delete, a switch-off, the rollback bar), and the names of faces, edges and vertices the kernel would give.

use qymcad_doc::{
    AutoName, BarAt, BasePlane, BodyRef, BodySlot, Combine, CompPatternLayout, CompPatternRec, CompRow, CompRows,
    ComponentKind, ComponentRec, DocView, Document, Edit, FeatureKind, FeaturePlane, Grounding, History, Id, IdAlloc,
    Name, NameId, NameKind, NameTable, Node, NodePlace, NodeState, OpName, PrimitiveFeature, PrimitiveShape, Refusal,
    Settle, SpecSource, SplitBodyFeature, SplitFaceFeature, UndoCap, Value, ValueKey, Visibility,
};
use qymcad_kernel_port::{
    Absorbed, CutOff, EdgeName, EndFaces, FaceName, FacePair, FaceRole, NameSource, NamedAfter, NewName, Side,
    VertexName,
};
use qymcad_math::{Placement, Unit3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// A settle that does nothing and takes any real number: the contract here is the selection's, not the operations'.
pub(crate) struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A document of a root assembly with one part, and the part.
pub(crate) struct Start {
    pub(crate) history: History,
    pub(crate) part: Id<ComponentRec>,
}

/// The document every case starts from.
pub(crate) fn start() -> Start {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: auto(NameKind::Assembly),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let root_id = root.id;
    let mut history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Plain);
    let part = run(&mut history, "part", &mut |edit| {
        let made = ComponentRec {
            id: edit.new_id(),
            name: auto(NameKind::Part),
            kind: ComponentKind::Part,
            parent: Some(root_id),
            order: 0,
            placement: Placement::IDENTITY,
            visibility: Visibility::Shown,
            grounding: Grounding::Free,
            context_hidden: qymcad_doc::HiddenInContext::default(),
        };
        edit.components().insert(made)
    });
    Start { history, part }
}

/// Runs one step and answers what its body answered.
pub(crate) fn run<A>(
    history: &mut History,
    text: &str,
    body: &mut dyn FnMut(&mut Edit<'_>) -> Result<A, Refusal>,
) -> A {
    let name = OpName::new(Phrase::new(key!("op-test")).with("step", Arg::Text(text.to_owned())));
    history.run(name, &Plain, body).expect("the step commits").applied
}

fn auto(kind: NameKind) -> Name {
    Name::Auto(AutoName { kind, ordinal: 1 })
}

fn add_node(history: &mut History, part: Id<ComponentRec>, kind: &FeatureKind) -> Id<Node> {
    run(history, "node", &mut |edit| {
        let node = Node {
            id: edit.new_id(),
            name: auto(NameKind::Operation),
            kind: kind.clone(),
            part,
            state: NodeState::Active,
            dropped: Vec::new(),
        };
        edit.timeline().insert(node, NodePlace::AtBar)
    })
}

/// A box of its own body.
pub(crate) fn add_box(start: &mut Start) -> Id<Node> {
    let shape =
        PrimitiveShape::Box { width: Value::literal(20.0), depth: Value::literal(10.0), height: Value::literal(5.0) };
    let kind =
        FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    add_node(&mut start.history, start.part, &kind)
}

/// A split of the body `source` into pieces.
pub(crate) fn split_body(start: &mut Start, source: BodyRef) -> Id<Node> {
    let kind = FeatureKind::SplitBody(SplitBodyFeature {
        source,
        plane: FeaturePlane::World(BasePlane::Xy),
        offset: Value::literal(0.0),
        pieces: qymcad_kernel_port::PieceCount::of(2),
    });
    add_node(&mut start.history, start.part, &kind)
}

/// A split of the faces of `source`, the body left whole.
pub(crate) fn split_faces(start: &mut Start, source: BodyRef) -> Id<Node> {
    let kind = FeatureKind::SplitFace(SplitFaceFeature {
        source,
        plane: FeaturePlane::World(BasePlane::Xy),
        offset: Value::literal(0.0),
    });
    add_node(&mut start.history, start.part, &kind)
}

/// Deletes a node no other node reads.
pub(crate) fn delete(start: &mut Start, node: Id<Node>) {
    run(&mut start.history, "delete", &mut |edit| {
        assert!(edit.timeline().remove(node).is_some(), "the node is in the timeline");
        Ok(())
    });
}

/// Switches a node off.
pub(crate) fn suppress(start: &mut Start, node: Id<Node>) {
    run(&mut start.history, "suppress", &mut |edit| edit.timeline().set_state(node, NodeState::Suppressed));
}

/// Puts the rollback bar right below `node`.
pub(crate) fn bar_after(start: &mut Start, node: Id<Node>) {
    run(&mut start.history, "bar", &mut |edit| edit.timeline().set_bar(BarAt::After(node)));
}

/// A pattern of components repeating the part: its record, its node and its copies, each a part of its own.
pub(crate) struct Pattern {
    pub(crate) record: Id<CompPatternRec>,
    pub(crate) node: Id<Node>,
}

/// A row of `copies` copies of the part, 20 mm apart along X.
pub(crate) fn pattern(start: &mut Start, copies: usize) -> Pattern {
    let source = start.part;
    let root = start.history.head().view().component(source).and_then(|c| c.parent).expect("the part's assembly");
    let total = f64::from(u32::try_from(copies).expect("few copies")) + 1.0;
    run(&mut start.history, "pattern", &mut |edit| {
        let mut made = Vec::new();
        for _ in 0..copies {
            let id = edit.new_id();
            made.push(edit.components().insert(ComponentRec {
                id,
                name: auto(NameKind::Part),
                kind: ComponentKind::Part,
                parent: Some(root),
                order: 0,
                placement: Placement::IDENTITY,
                visibility: Visibility::Shown,
                grounding: Grounding::Free,
                context_hidden: qymcad_doc::HiddenInContext::default(),
            })?);
        }
        let one = |direction: Unit3| CompRow {
            direction,
            step: Value::literal(0.0),
            count: Value::literal(1.0),
            along: None,
        };
        let layout = CompPatternLayout::Linear(Box::new(CompRows {
            first: CompRow {
                direction: Unit3::X,
                step: Value::literal(20.0),
                count: Value::literal(total),
                along: None,
            },
            second: one(Unit3::Y),
            third: one(Unit3::Z),
        }));
        let id = edit.new_id();
        let record = edit.comp_patterns().insert(CompPatternRec {
            id,
            name: auto(NameKind::CompPattern),
            parent: root,
            source,
            layout,
            copies: made,
            made: qymcad_doc::CopiesMade::Clones,
        })?;
        // the pattern and the node that holds its place are written in one step: a pattern no node holds is no sound
        // document, and the commit refuses it
        let node = Node {
            id: edit.new_id(),
            name: auto(NameKind::Operation),
            kind: FeatureKind::CompPattern(record),
            part: root,
            state: NodeState::Active,
            dropped: Vec::new(),
        };
        let node = edit.timeline().insert(node, NodePlace::AtBar)?;
        Ok(Pattern { record, node })
    })
}

/// Keeps the first `keep` copies of a pattern and lets the others go.
pub(crate) fn keep_copies(start: &mut Start, pattern: &Pattern, keep: usize) {
    run(&mut start.history, "fewer copies", &mut |edit| {
        if let Some(record) = edit.comp_patterns().get_mut(pattern.record) {
            record.copies.truncate(keep);
            // the count of the row goes with the copies: a pattern of three holding one copy is no sound document
            let total = f64::from(u32::try_from(keep).expect("few copies")) + 1.0;
            if let CompPatternLayout::Linear(rows) = &mut record.layout {
                rows.first.count = Value::literal(total);
            }
        }
        Ok(())
    });
}

/// The own body of `node`.
pub(crate) fn body(node: Id<Node>) -> BodyRef {
    BodyRef { node, slot: BodySlot::OWN }
}

/// Files the whole face `node` made in `role` and answers its name.
pub(crate) fn face(names: &mut NameTable, node: Id<Node>, role: FaceRole) -> NameId {
    let name = FaceName::whole(node.key(), role, NameSource::Alone);
    names.intern(&NewName::Face { id: NameId::of_face(&name), name }).expect("a face name")
}

/// Files piece `piece` of the whole face `node` made in `role`, cut off by a face of `cutter`.
pub(crate) fn piece(names: &mut NameTable, of: PieceOf, piece: u16) -> NameId {
    let cut = CutOff {
        node: of.cutter.key(),
        role: FaceRole::CutSection,
        source: NameSource::Alone,
        piece: 0,
        side: Side::Front,
    };
    let name = FaceName { piece, cut: Some(cut), ..FaceName::whole(of.node.key(), of.role, NameSource::Alone) };
    names.intern(&NewName::Face { id: NameId::of_face(&name), name }).expect("a piece name")
}

/// The whole face a piece is cut from, and what cut it.
#[derive(Clone, Copy)]
pub(crate) struct PieceOf {
    pub(crate) node: Id<Node>,
    pub(crate) role: FaceRole,
    pub(crate) cutter: Id<Node>,
}

/// Files the edge between two faces.
pub(crate) fn edge(names: &mut NameTable, faces: [NameId; 2]) -> NameId {
    let name = EdgeName { faces: FacePair::of(faces), ends: EndFaces::of([None, None]), index: 0 };
    names.intern(&NewName::Edge { id: NameId::of_edge(&name), name }).expect("an edge name")
}

/// Files the vertex where `edges` meet.
pub(crate) fn vertex(names: &mut NameTable, edges: Vec<NameId>) -> NameId {
    let name = VertexName::of(edges);
    names.intern(&NewName::Vertex { id: NameId::of_vertex(&name), name }).expect("a vertex name")
}

/// Records that one face merged into another.
pub(crate) fn merge(names: &mut NameTable, merged: Absorbed) {
    let facts = NamedAfter { absorbed: vec![merged], new_names: Vec::new() };
    names.land(&facts, &[merged.winner]).expect("the merge is recorded");
}
