//! The rows of the tree of a document and what each says: the groups of a part and of an assembly in their order, the
//! words of an operation with its numbers, a datum named as the released program named it, a node switched off or
//! past the rollback bar, the rebuild's red mark, and the bodies a part shows.

#[path = "common/plain.rs"]
mod plain;

use plain::{Plain, run};

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, AutoName, BarAt, BasePlane, BodyBooleanFeature, BodyOp, BodyRef, BodySlot, Cardinality, Combine,
    CompPatternAxis, CompPatternLayout, CompPatternRec, ComponentKind, ComponentRec, CopiesMade, Document, Edit,
    FeatureKind, FeaturePlane, FrameShift, Grounding, History, Id, IdAlloc, ItemRef, MirrorPartFeature, Name, NameKind,
    Node, NodePlace, NodeState, OffsetBase, PieceFeature, PlaneDef, PlaneOffset, PlaneRec, PlaneTilt, PrimitiveFeature,
    PrimitiveShape, Refusal, ShellFeature, ShellSide, SketchFrame, SketchPlane, SketchPointRec, SketchRec,
    SplitBodyFeature, Store, StoreEdit, Target, ThickenFeature, ThickenJoin, TopoQuery, TopoRef, UndoCap, Value,
    Visibility,
};
use qymcad_math::{Placement, Point2, Point3, Unit3};
use qymcad_phrase::{Arg, DisplayName, MessageKey, Phrase, key};
use qymcad_select::Picked;
use qymcad_tree::{
    Building, Facts, Glyph, Group, MadeBody, Mark, PartBody, RowLook, Shows, TreeInput, TreeRow, built_above_bar, look,
    rows,
};
use qymcad_value::{NumberStyle, Quantity, format_value};

/// A document of a root assembly holding a part and a part named "Lid", and the steps made in the part.
struct Start {
    history: History,
    root: Id<ComponentRec>,
    part: Id<ComponentRec>,
    lid: Id<ComponentRec>,
}

fn auto(kind: NameKind) -> Name {
    Name::Auto(AutoName { kind, ordinal: 1 })
}

fn component(edit: &mut Edit<'_>, parent: Id<ComponentRec>, name: Name) -> Result<Id<ComponentRec>, Refusal> {
    let made = ComponentRec {
        id: edit.new_id(),
        name,
        kind: ComponentKind::Part,
        parent: Some(parent),
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    edit.components().insert(made)
}

fn start() -> Start {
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
    let part = run(&mut history, &mut |edit| component(edit, root_id, auto(NameKind::Part)));
    let lid = run(&mut history, &mut |edit| component(edit, root_id, Name::Given(String::from("Lid"))));
    Start { history, root: root_id, part, lid }
}

fn node(start: &mut Start, kind: &FeatureKind) -> Id<Node> {
    let part = start.part;
    run(&mut start.history, &mut |edit| {
        let made = Node {
            id: edit.new_id(),
            name: auto(NameKind::Operation),
            kind: kind.clone(),
            part,
            state: NodeState::Active,
        };
        edit.timeline().insert(made, NodePlace::AtBar)
    })
}

/// The node holding a record made in the same step, at the bar of `part`.
fn held(edit: &mut Edit<'_>, part: Id<ComponentRec>, kind: FeatureKind) -> Result<Id<Node>, Refusal> {
    let made = Node { id: edit.new_id(), name: auto(NameKind::Operation), kind, part, state: NodeState::Active };
    edit.timeline().insert(made, NodePlace::AtBar)
}

fn sketch(start: &mut Start) -> Id<Node> {
    let part = start.part;
    run(&mut start.history, &mut |edit| {
        let frame = SketchFrame {
            anchor: edit.new_id(),
            origin: edit.new_id(),
            x_guide: edit.new_id(),
            y_guide: edit.new_id(),
            shift: FrameShift::Projected,
            seat: qymcad_math::SeatRule::PositiveAxes,
        };
        let mut points = Store::default();
        let mut writer = StoreEdit::over(&mut points);
        for (id, x, y) in
            [(frame.anchor, 0.0, 0.0), (frame.origin, 0.0, 0.0), (frame.x_guide, 1.0, 0.0), (frame.y_guide, 0.0, 1.0)]
        {
            writer.insert(SketchPointRec::drawn(id, Point2 { x, y }))?;
        }
        let sketch = SketchRec {
            id: edit.new_id(),
            name: Name::Given(String::from("Base")),
            plane: SketchPlane::World(BasePlane::Xy),
            frame,
            source: None,
            points,
            entities: Store::default(),
            constraints: Store::default(),
            figures: Store::default(),
            patterns: Store::default(),
            texts: Store::default(),
            notes: Store::default(),
            projections: Store::default(),
            offsets: Store::default(),
            contours: Store::default(),
        };
        let made = edit.sketches().insert(sketch)?;
        held(edit, part, FeatureKind::Sketch(made))
    })
}

fn plane(start: &mut Start) -> Id<Node> {
    let part = start.part;
    run(&mut start.history, &mut |edit| {
        let plane = PlaneRec {
            id: edit.new_id(),
            name: auto(NameKind::Plane),
            def: PlaneDef::Offset(Box::new(PlaneOffset {
                from: OffsetBase::World(BasePlane::Xy),
                offset: Value::literal(5.0),
                tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
                body: qymcad_doc::DatumBody::OfPart,
            })),
            turn: Value::literal(0.0),
        };
        let made = edit.planes().insert(plane)?;
        held(edit, part, FeatureKind::Plane(made))
    })
}

fn block(start: &mut Start) -> Id<Node> {
    let shape =
        PrimitiveShape::Box { width: Value::literal(20.0), depth: Value::literal(10.5), height: Value::literal(5.0) };
    node(
        start,
        &FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody }),
    )
}

fn shell(start: &mut Start, of: Id<Node>) -> Id<Node> {
    shell_of(start, BodyRef { node: of, slot: BodySlot { index: 0 } })
}

fn shell_of(start: &mut Start, source: BodyRef) -> Id<Node> {
    let open = TopoRef { query: TopoQuery::Picks(Vec::new()), expect: Cardinality::Any };
    node(
        start,
        &FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source,
            open,
            thickness: Value::literal(1.25),
            side: ShellSide::Inward,
        }),
    )
}

/// The words of a look as a line: the key and its arguments, or the name typed.
/// The digits of a number of `quantity` in the factory style.
fn digits(quantity: Quantity, value: f64) -> String {
    format_value(&NumberStyle::default(), quantity, value).map(|shown| shown.digits).unwrap_or_default()
}

fn said(look: &RowLook) -> String {
    match &look.words {
        DisplayName::Given(text) => format!("given {text}"),
        DisplayName::Made(phrase) => phrase_line(phrase),
    }
}

fn phrase_line(phrase: &Phrase) -> String {
    let MessageKey::Builtin(key) = &phrase.key else { return String::from("plugin") };
    let mut line = key.as_str().to_owned();
    for arg in &phrase.args {
        let value = match &arg.value {
            Arg::Text(text) => text.clone(),
            Arg::Count(count) => count.to_string(),
            Arg::Phrase(inner) => format!("({})", phrase_line(inner)),
            // A length and an angle as the factory style writes their digits: the words crate's own door.
            Arg::Length(length) => digits(Quantity::Length, length.mm),
            Arg::Angle(degrees) => digits(Quantity::Angle, *degrees),
            other @ (Arg::Number(_) | Arg::List(_)) => format!("{other:?}"),
        };
        line = format!("{line} {}={value}", arg.name);
    }
    line
}

struct Drawn {
    rows: Vec<TreeRow>,
    looks: Vec<RowLook>,
    bar: usize,
}

fn drawn(start: &Start, facts: &Facts, context: Id<ComponentRec>) -> Drawn {
    let head = start.history.head();
    let input = TreeInput {
        doc: head.view(),
        numbers: &head.evaluation,
        facts,
        context,
        around: qymcad_scene::Neighbours::Hidden,
    };
    let rows = rows(&input);
    let looks = rows.iter().map(|row| look(&input, row)).collect();
    let bar = built_above_bar(&input, &rows);
    Drawn { rows, looks, bar }
}

/// A PART'S TREE: the bodies it shows, its sketch, its datum and its operations, each group in the order of building;
/// a datum the program named reads as the word of its kind alone, as the released program called every plane; an
/// operation reads as what it does with its numbers.
#[test]
fn a_part_lists_its_bodies_sketches_datums_and_operations_in_that_order() {
    let mut start = start();
    let base = sketch(&mut start);
    let box_node = block(&mut start);
    let mid = plane(&mut start);
    let hollow = shell(&mut start, box_node);
    let body = BodyRef { node: hollow, slot: BodySlot { index: 0 } };
    let facts = Facts { bodies: vec![PartBody { body, owner: start.part }], ..Facts::default() };
    let tree = drawn(&start, &facts, start.part);
    let groups: Vec<Group> = tree.rows.iter().map(|row| row.group).collect();
    assert_eq!(groups, [Group::Bodies, Group::Sketches, Group::Datums, Group::Construction, Group::Construction]);
    let ids: Vec<AnyId> = tree.rows.iter().map(|row| row.id).collect();
    let nodes = [base, mid, box_node, hollow].map(AnyId::Node);
    assert_eq!(ids, [AnyId::Component(start.part), nodes[0], nodes[1], nodes[2], nodes[3]]);
    assert_eq!(tree.rows[0].shows, Shows::Body { body });
    assert_eq!(tree.rows[0].picked, Picked::whole(ItemRef::Body(body)));
    let words: Vec<String> = tree.looks.iter().map(said).collect();
    assert_eq!(
        words,
        [
            "name-auto-body ordinal=1",
            "given Base",
            "name-auto-plane ordinal=1",
            "feat-box x=20 y=10.5 z=5",
            "feat-shell t=1.25 n=0",
        ]
    );
    let glyphs: Vec<Glyph> = tree.looks.iter().map(|look| look.glyph).collect();
    assert_eq!(glyphs, [Glyph::Cube, Glyph::Sketch, Glyph::Plane, Glyph::Cube, Glyph::Shell]);
    assert_eq!(tree.bar, 2, "both operations stand above a bar at the end");
}

/// AN ASSEMBLY'S TREE: its components and nothing of a part; a component named by hand reads as named, an unnamed one
/// by its kind and number.
#[test]
fn an_assembly_lists_its_components() {
    let start = start();
    let tree = drawn(&start, &Facts::default(), start.root);
    let ids: Vec<AnyId> = tree.rows.iter().map(|row| row.id).collect();
    assert_eq!(ids, [AnyId::Component(start.part), AnyId::Component(start.lid)]);
    assert!(tree.rows.iter().all(|row| row.group == Group::Components && row.depth == 1));
    let words: Vec<String> = tree.looks.iter().map(said).collect();
    assert_eq!(words, ["name-auto-part ordinal=1", "given Lid"]);
}

/// A PATTERN OF COMPONENTS HOLDS ITS SOURCE AND ITS COPIES: the part repeated by a pattern of two about Z in the
/// assembly, its copy beside it - the tree of the assembly lays the pattern's row, then the source one level in with
/// the glyph of a source, then the copy as deep with the glyph of a part; the lid, repeated by nothing, stands alone.
#[test]
fn a_pattern_of_components_holds_its_source_and_its_copies() {
    let mut start = start();
    let root = start.root;
    let source = start.part;
    let made = run(&mut start.history, &mut |edit| {
        let copy = component(edit, root, auto(NameKind::Part))?;
        let record = CompPatternRec {
            id: edit.new_id(),
            name: auto(NameKind::CompPattern),
            parent: root,
            source,
            layout: CompPatternLayout::Circular {
                axis: CompPatternAxis::Fixed { origin: Point3::ORIGIN, direction: Unit3::Z },
                angle: Value::literal(360.0),
                count: Value::literal(2.0),
            },
            copies: vec![copy],
            made: CopiesMade::Clones,
        };
        let pattern = edit.comp_patterns().insert(record)?;
        let node = held(edit, root, FeatureKind::CompPattern(pattern))?;
        Ok(PatternMade { node, copy })
    });
    let tree = drawn(&start, &Facts::default(), root);
    let ids: Vec<AnyId> = tree.rows.iter().map(|row| row.id).collect();
    let depths: Vec<u16> = tree.rows.iter().map(|row| row.depth).collect();
    let glyphs: Vec<Glyph> = tree.looks.iter().map(|look| look.glyph).collect();
    assert_eq!(
        ids,
        [AnyId::Node(made.node), AnyId::Component(source), AnyId::Component(made.copy), AnyId::Component(start.lid)]
    );
    assert_eq!(depths, [1, 2, 2, 1], "the source and the copy one level under the pattern");
    assert_eq!(glyphs[1..], [Glyph::Source, Glyph::Cube, Glyph::Cube], "the source told from its copy");
}

/// Where the image of a mirror stands, and what it was mirrored as.
#[derive(Clone, Copy, Debug)]
enum ImageAt {
    /// Beside its source in the assembly, the part mirrored alone.
    Beside,
    /// Beside its source, but mirrored as a member of a sub-assembly.
    AsMember,
    /// In a sub-assembly of its own, the source standing in the root.
    Apart,
}

/// THE MIRROR OF A PART HOLDS THE PART AND ITS IMAGE when both stand in the assembly worked in, the part mirrored
/// alone: its row where the part stood, the part one level in with the glyph of a source, its image as deep; a part
/// mirrored as a member of a sub-assembly, or an image standing in another assembly, makes no such row.
#[test]
fn the_mirror_of_a_part_holds_the_part_and_its_image_when_both_stand_in_the_assembly() {
    for at in [ImageAt::Beside, ImageAt::AsMember, ImageAt::Apart] {
        let mut start = start();
        let root = start.root;
        let source = start.part;
        let made = run(&mut start.history, &mut |edit| {
            let holder = match at {
                ImageAt::Beside | ImageAt::AsMember => root,
                ImageAt::Apart => {
                    let id = component(edit, root, auto(NameKind::Assembly))?;
                    edit.components().set_kind(id, ComponentKind::Assembly)?;
                    id
                }
            };
            let image = component(edit, holder, auto(NameKind::Part))?;
            let of = match at {
                ImageAt::AsMember => Some(root),
                ImageAt::Beside | ImageAt::Apart => None,
            };
            let kind = FeatureKind::MirrorPart(MirrorPartFeature { source, normal: Unit3::X, of });
            let node = held(edit, image, kind)?;
            Ok(PatternMade { node, copy: image })
        });
        let tree = drawn(&start, &Facts::default(), root);
        let ids: Vec<AnyId> = tree.rows.iter().map(|row| row.id).collect();
        let grouped = ids.first() == Some(&AnyId::Node(made.node));
        match at {
            ImageAt::Beside => {
                assert_eq!(
                    ids,
                    [
                        AnyId::Node(made.node),
                        AnyId::Component(source),
                        AnyId::Component(made.copy),
                        AnyId::Component(start.lid)
                    ],
                    "{at:?}"
                );
                let depths: Vec<u16> = tree.rows.iter().map(|row| row.depth).collect();
                assert_eq!(depths, [1, 2, 2, 1], "{at:?}");
                assert_eq!(tree.looks.get(1).map(|look| look.glyph), Some(Glyph::Source), "{at:?}");
            }
            ImageAt::AsMember | ImageAt::Apart => assert!(!grouped, "{at:?}: no row of the mirror, {ids:?}"),
        }
    }
}

/// A pattern or a mirror laid in a tree: its node and its copy or image.
struct PatternMade {
    node: Id<Node>,
    copy: Id<ComponentRec>,
}

/// A NODE THAT DOES NOT BUILD SAYS WHY: switched off by the person, or below the rollback bar - and the bar stands
/// after the operations it leaves built.
#[test]
fn a_node_switched_off_or_past_the_bar_says_so() {
    let mut start = start();
    let first = block(&mut start);
    let second = block(&mut start);
    let third = shell(&mut start, second);
    run(&mut start.history, &mut |edit| edit.timeline().set_state(second, NodeState::Suppressed));
    run(&mut start.history, &mut |edit| edit.timeline().set_bar(BarAt::After(second)));
    let tree = drawn(&start, &Facts::default(), start.part);
    let building: Vec<Building> = tree.looks.iter().map(|look| look.building).collect();
    assert_eq!(building, [Building::Built, Building::SwitchedOff, Building::PastBar]);
    assert_eq!(tree.bar, 2, "the bar after the second operation leaves two above it");
    assert_eq!(tree.rows.iter().map(|row| row.id).collect::<Vec<_>>(), [first, second, third].map(AnyId::Node));
}

/// A NODE THE REBUILD REFUSED IS MARKED RED WITH ITS REASON; a name typed for an operation is shown as typed.
#[test]
fn a_refused_node_is_marked_and_a_typed_name_is_shown() {
    let mut start = start();
    let box_node = block(&mut start);
    let hollow = shell(&mut start, box_node);
    run(&mut start.history, &mut |edit| edit.timeline().set_name(hollow, Name::Given(String::from("Hollow"))));
    let reason = Phrase::new(key!("op-test")).with("step", Arg::Text(String::from("refused")));
    let facts = Facts { marks: BTreeMap::from([(hollow, Mark::Failed(reason.clone()))]), ..Facts::default() };
    let tree = drawn(&start, &facts, start.part);
    assert_eq!(tree.looks[1].mark, Some(Mark::Failed(reason)));
    assert_eq!(tree.looks[0].mark, None);
    assert_eq!(said(&tree.looks[1]), "given Hollow");
    assert_eq!(tree.looks[1].glyph, Glyph::Shell, "the glyph of its kind beside the typed name");
}

/// A BODY IS CALLED AS THE RELEASED PROGRAM CALLED IT: "Body N", N its turn among every body made before it, the
/// consumed ones and those of other parts included; a node that takes a body and gives it back changed carries the
/// name of the body it took; a name the document keeps stands as kept. The released program on the same steps (a box,
/// a shell of it, a box in the lid): "Body 1" for the shell's body, "Body 3" for the lid's.
#[test]
fn a_body_is_called_by_its_turn_among_every_body_made_and_a_changed_body_keeps_its_name() {
    let mut start = start();
    let box_node = block(&mut start);
    let hollow = shell(&mut start, box_node);
    let lid = start.lid;
    let lid_box = run(&mut start.history, &mut |edit| {
        let shape =
            PrimitiveShape::Box { width: Value::literal(4.0), depth: Value::literal(4.0), height: Value::literal(1.0) };
        let kind = FeatureKind::Primitive(PrimitiveFeature {
            shape,
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        });
        held(edit, lid, kind)
    });
    let own = |node| BodyRef { node, slot: BodySlot { index: 0 } };
    let facts = Facts {
        bodies: vec![PartBody { body: own(hollow), owner: start.part }, PartBody { body: own(lid_box), owner: lid }],
        made: vec![
            MadeBody { body: own(box_node), consumed_by: Some(hollow) },
            MadeBody { body: own(hollow), consumed_by: None },
            MadeBody { body: own(lid_box), consumed_by: None },
        ],
        ..Facts::default()
    };
    let part = drawn(&start, &facts, start.part);
    assert_eq!(said(&part.looks[0]), "name-auto-body ordinal=1", "the shell's body carries the box's name");
    let in_lid = drawn(&start, &facts, lid);
    assert_eq!(said(&in_lid.looks[0]), "name-auto-body ordinal=3", "the lid's box is the third body made");
    run(&mut start.history, &mut |edit| {
        edit.body_marks().set_name(own(box_node), Name::Given(String::from("Housing")));
        Ok(())
    });
    let renamed = drawn(&start, &facts, start.part);
    assert_eq!(said(&renamed.looks[0]), "given Housing", "a kept name of the box goes on with the shell");
}

/// THE MENU OF AN OPERATION ASKS WHAT THE RELEASED MENU DID: the bar right below it or back at the end, the operation
/// switched off or on, moved up past the operation above it (a sketch between them keeps its place) or down past the one
/// below; the first operation has nothing above to pass, the last nothing below.
#[test]
fn the_menu_of_an_operation_asks_what_the_released_menu_did() {
    use qymcad_ops::{NodeStateChange, OpRequest, Reorder, TimelineOp};
    use qymcad_tree::{NodeMenu, node_menu_request};
    let mut start = start();
    let first = block(&mut start);
    let between = sketch(&mut start);
    let second = block(&mut start);
    let third = block(&mut start);
    let head = start.history.head();
    let view = head.view();
    let asks = |node, entry| node_menu_request(&view, node, entry);
    let timeline = |op| Some(OpRequest::Timeline(op));
    assert_eq!(asks(second, NodeMenu::RollbackHere), timeline(TimelineOp::SetBar(BarAt::After(second))));
    let part = view.node(second).map(|node| node.part).expect("the part of the block");
    assert_eq!(asks(second, NodeMenu::ClearRollback), timeline(TimelineOp::SetBar(BarAt::EndOf(part))));
    assert_eq!(
        asks(second, NodeMenu::SwitchOff),
        timeline(TimelineOp::SetState(NodeStateChange { node: second, state: NodeState::Suppressed }))
    );
    assert_eq!(
        asks(second, NodeMenu::SwitchOn),
        timeline(TimelineOp::SetState(NodeStateChange { node: second, state: NodeState::Active }))
    );
    assert_eq!(
        asks(third, NodeMenu::MoveUp),
        timeline(TimelineOp::Reorder(Reorder { node: third, to: NodePlace::After(between) }))
    );
    assert_eq!(
        asks(second, NodeMenu::MoveUp),
        timeline(TimelineOp::Reorder(Reorder { node: second, to: NodePlace::AtStart }))
    );
    assert_eq!(
        asks(first, NodeMenu::MoveDown),
        timeline(TimelineOp::Reorder(Reorder { node: first, to: NodePlace::After(second) }))
    );
    assert_eq!(asks(first, NodeMenu::MoveUp), None, "the first operation has nothing above it");
    assert_eq!(asks(third, NodeMenu::MoveDown), None, "the last operation has nothing below it");
}

/// THE QUESTION BEFORE A DELETE names what goes as the released question named it and lists the operations built on
/// it: a box carrying a shell names the feature and the shell built on it; a sketch, a plane and a part are named by
/// kind and name; the shell, on which nothing is built, lists nothing.
#[test]
fn the_question_before_a_delete_names_what_goes_and_what_is_built_on_it() {
    let mut start = start();
    let base = sketch(&mut start);
    let box_node = block(&mut start);
    let mid = plane(&mut start);
    let hollow = shell(&mut start, box_node);
    let head = start.history.head();
    let facts = Facts::default();
    let input = TreeInput {
        doc: head.view(),
        numbers: &head.evaluation,
        facts: &facts,
        context: start.part,
        around: qymcad_scene::Neighbours::Hidden,
    };
    let asked = |ids: &[AnyId]| {
        let items: Vec<ItemRef> = ids.iter().map(|id| ItemRef::Record(*id)).collect();
        qymcad_tree::deletion(&input, &items).question
    };
    let lines = |question: &qymcad_tree::DeleteQuestion| question.what.iter().map(phrase_line).collect::<Vec<_>>();

    let the_box = asked(&[AnyId::Node(box_node)]);
    assert_eq!(lines(&the_box), ["del-feature"]);
    let built: Vec<String> = the_box
        .built_on
        .iter()
        .map(|name| match name {
            DisplayName::Given(text) => format!("given {text}"),
            DisplayName::Made(phrase) => phrase_line(phrase),
        })
        .collect();
    assert_eq!(built, ["name-auto-kind kind=(feature-shell) ordinal=1"], "the shell stands on the box, by its name");
    assert!(asked(&[AnyId::Node(hollow)]).built_on.is_empty(), "nothing is built on the shell");

    let three = asked(&[AnyId::Node(base), AnyId::Node(mid), AnyId::Component(start.lid)]);
    assert_eq!(
        lines(&three),
        ["del-sketch-named name=Base", "del-plane-named name=(name-auto-plane ordinal=1)", "del-part-named name=Lid"]
    );
}

/// THE DELETE OF A BODY TAKES WHAT THE RELEASED DELETE TOOK: the earliest node of the chain that made it - a box a
/// shell changed goes with the box, the shell built on it listed - and the question names the body by its name; a body
/// no node changed goes with the node that made it.
#[test]
fn the_delete_of_a_body_takes_the_earliest_node_of_its_chain_and_names_the_body() {
    let mut start = start();
    let box_node = block(&mut start);
    let hollow = shell(&mut start, box_node);
    let alone = block(&mut start);
    let own = |node| BodyRef { node, slot: BodySlot { index: 0 } };
    let facts = Facts {
        bodies: vec![
            PartBody { body: own(hollow), owner: start.part },
            PartBody { body: own(alone), owner: start.part },
        ],
        made: vec![
            MadeBody { body: own(box_node), consumed_by: Some(hollow) },
            MadeBody { body: own(hollow), consumed_by: None },
            MadeBody { body: own(alone), consumed_by: None },
        ],
        ..Facts::default()
    };
    let head = start.history.head();
    let input = TreeInput {
        doc: head.view(),
        numbers: &head.evaluation,
        facts: &facts,
        context: start.part,
        around: qymcad_scene::Neighbours::Hidden,
    };
    let names = |names: &[DisplayName]| -> Vec<String> {
        names
            .iter()
            .map(|name| match name {
                DisplayName::Given(text) => format!("given {text}"),
                DisplayName::Made(phrase) => phrase_line(phrase),
            })
            .collect()
    };

    let shelled = qymcad_tree::deletion(&input, &[ItemRef::Body(own(hollow))]);
    assert_eq!(
        shelled.doomed,
        [ItemRef::Record(AnyId::Node(box_node))],
        "the shelled body goes with the box that first made it"
    );
    let what: Vec<String> = shelled.question.what.iter().map(phrase_line).collect();
    assert_eq!(
        what,
        ["del-body-named name=(name-auto-body ordinal=1)"],
        "the body is named, as the released question named it"
    );
    assert_eq!(names(&shelled.question.built_on), ["name-auto-kind kind=(feature-shell) ordinal=1"]);

    let single = qymcad_tree::deletion(&input, &[ItemRef::Body(own(alone))]);
    assert_eq!(single.doomed, [ItemRef::Record(AnyId::Node(alone))], "a body no node changed goes with its own node");
    assert!(single.question.built_on.is_empty(), "nothing is built on it");

    // two bodies of one chain go with one node, and the question names both
    let both = qymcad_tree::deletion(&input, &[ItemRef::Body(own(hollow)), ItemRef::Body(own(box_node))]);
    assert_eq!(both.doomed, [ItemRef::Record(AnyId::Node(box_node))], "one node goes for both");
    assert_eq!(both.question.what.len(), 2, "each body asked about is named: {:?}", both.question.what);
}

/// One body asked about, and what its delete must take.
struct BodyCase {
    what: &'static str,
    body: BodyRef,
    goes: Vec<ItemRef>,
}

/// A box cut through the body of the part, leaving pieces.
fn cut_through(start: &mut Start) -> Id<Node> {
    let shape =
        PrimitiveShape::Box { width: Value::literal(4.0), depth: Value::literal(40.0), height: Value::literal(40.0) };
    let combine = Combine::Cut(Target::PartBody);
    node(start, &FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine }))
}

/// `source` split in two along YZ.
fn split_in_two(start: &mut Start, source: BodyRef) -> Id<Node> {
    node(
        start,
        &FeatureKind::SplitBody(SplitBodyFeature {
            source,
            plane: FeaturePlane::World(BasePlane::Yz),
            offset: Value::literal(0.0),
            pieces: qymcad_kernel_port::PieceCount::of(2),
            dropped: Vec::new(),
        }),
    )
}

/// A plate thickened from a face of `source`, a body of its own beside it.
fn plate_beside(start: &mut Start, source: BodyRef) -> Id<Node> {
    let face = TopoRef { query: TopoQuery::Picks(Vec::new()), expect: Cardinality::Any };
    let thickness = Value::literal(1.0);
    node(start, &FeatureKind::Thicken(ThickenFeature { source, face, thickness, join: ThickenJoin::Alone }))
}

/// EVERY KIND OF BODY GOES AS THE RELEASED DELETE TOOK IT, released outcomes mended: the own body of a node by
/// the earliest node of its chain; a body a boolean made by the chain of its base, the tool older than the base; a
/// further piece of a cut as itself (no record takes one piece away and keeps the others, so the operations refuse it
/// in words), and a body made of it by the nodes after the cut, never with the whole part. Mended: every piece of a
/// split as itself, the first too (the released delete took the first piece with the whole chain); a body made of a
/// piece of a split by the nodes after the split (the released walk went on into the source of the split); the body of
/// a part made of another part's body by its own node (the released walk took the part it was made from).
#[test]
fn every_kind_of_body_is_deleted_as_the_released_delete_took_it() {
    let mut start = start();
    let older_tool = block(&mut start);
    let box_node = block(&mut start);
    let hollow = shell(&mut start, box_node);
    let own = |node| BodyRef { node, slot: BodySlot { index: 0 } };
    let cut = cut_through(&mut start);
    let split = split_in_two(&mut start, own(cut));
    let second = BodyRef { node: split, slot: BodySlot { index: 1 } };
    let made_of_piece = shell(&mut start, split);
    let piece_of_cut = BodyRef { node: cut, slot: BodySlot { index: 1 } };
    let on_piece_of_cut = shell_of(&mut start, piece_of_cut);
    let lid = start.lid;
    let given_away = block(&mut start);
    let made_part = run(&mut start.history, &mut |edit| {
        held(edit, lid, FeatureKind::Piece(PieceFeature { source: own(given_away) }))
    });
    let skinned = block(&mut start);
    let plate = plate_beside(&mut start, own(skinned));
    let base = block(&mut start);
    let joined = node(
        &mut start,
        &FeatureKind::BodyBoolean(BodyBooleanFeature {
            base: own(base),
            tool: own(older_tool),
            op: BodyOp::Union,
            met: qymcad_doc::ToolMet::InPart,
        }),
    );
    let facts = Facts {
        made: vec![
            MadeBody { body: own(older_tool), consumed_by: Some(joined) },
            MadeBody { body: own(box_node), consumed_by: Some(hollow) },
            MadeBody { body: own(hollow), consumed_by: Some(cut) },
            MadeBody { body: own(cut), consumed_by: Some(split) },
            MadeBody { body: piece_of_cut, consumed_by: Some(on_piece_of_cut) },
            MadeBody { body: own(split), consumed_by: Some(made_of_piece) },
            MadeBody { body: second, consumed_by: None },
            MadeBody { body: own(made_of_piece), consumed_by: None },
            MadeBody { body: own(on_piece_of_cut), consumed_by: None },
            MadeBody { body: own(given_away), consumed_by: Some(made_part) },
            MadeBody { body: own(made_part), consumed_by: None },
            MadeBody { body: own(skinned), consumed_by: None },
            MadeBody { body: own(plate), consumed_by: None },
            MadeBody { body: own(base), consumed_by: Some(joined) },
            MadeBody { body: own(joined), consumed_by: None },
        ],
        ..Facts::default()
    };
    let head = start.history.head();
    let input = TreeInput {
        doc: head.view(),
        numbers: &head.evaluation,
        facts: &facts,
        context: start.part,
        around: qymcad_scene::Neighbours::Hidden,
    };
    let cases = [
        BodyCase {
            what: "a body a shell changed",
            body: own(hollow),
            goes: vec![ItemRef::Record(AnyId::Node(box_node))],
        },
        BodyCase { what: "a further piece of a cut", body: piece_of_cut, goes: vec![ItemRef::Body(piece_of_cut)] },
        BodyCase {
            what: "a body made of a further piece of a cut",
            body: own(on_piece_of_cut),
            goes: vec![ItemRef::Record(AnyId::Node(on_piece_of_cut))],
        },
        BodyCase {
            what: "the body of a part made of another part's body",
            body: own(made_part),
            goes: vec![ItemRef::Record(AnyId::Node(made_part))],
        },
        BodyCase {
            what: "a plate thickened beside its body",
            body: own(plate),
            goes: vec![ItemRef::Record(AnyId::Node(plate))],
        },
        BodyCase { what: "a body a boolean made", body: own(joined), goes: vec![ItemRef::Record(AnyId::Node(base))] },
        BodyCase { what: "the first piece of a split", body: own(split), goes: vec![ItemRef::Body(own(split))] },
        BodyCase { what: "a further piece of a split", body: second, goes: vec![ItemRef::Body(second)] },
        BodyCase {
            what: "a body made of a piece of a split",
            body: own(made_of_piece),
            goes: vec![ItemRef::Record(AnyId::Node(made_of_piece))],
        },
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let took = qymcad_tree::deletion(&input, &[ItemRef::Body(case.body)]).doomed;
            (took != case.goes).then(|| format!("{}: took {took:?}, wanted {:?}", case.what, case.goes))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// THE ROWS BESIDE THE ROWS OF RECORDS: under the Origin the three base planes of the component worked in, each asking a
/// sketch on its plane in that component, then the origin point asking nothing; under the tree each kept file of the
/// document by its name and size, carrying the file a click brings in again.
#[test]
fn the_origin_offers_a_sketch_on_each_base_plane_and_the_kept_files_are_listed() {
    let mut start = start();
    let part = start.part;
    let origin = qymcad_tree::origin_rows(part);
    let asked: Vec<Option<qymcad_ops::OpRequest>> = origin.iter().map(|row| row.asks.clone()).collect();
    let wanted: Vec<Option<qymcad_ops::OpRequest>> = BasePlane::ALL
        .into_iter()
        .map(|base| Some(qymcad_tree::sketch_on_base_plane(part, base)))
        .chain(std::iter::once(None))
        .collect();
    assert_eq!(asked, wanted, "the base planes ask a sketch each in the part, the origin point nothing");
    let words: Vec<String> = origin.iter().map(|row| phrase_line(&row.words)).collect();
    assert_eq!(words, ["plane-xy", "plane-xz", "plane-yz", "tree-origin"], "the words of the rows under the Origin");
    assert!(qymcad_tree::source_rows(start.history.head().view()).is_none(), "a document keeping no file lists none");
    let kept = run(&mut start.history, &mut |edit| {
        let source = qymcad_doc::SourceRec {
            id: edit.new_id(),
            file_name: String::from("plate.dxf"),
            extension: String::from("dxf"),
            bytes: std::sync::Arc::from(vec![0_u8; 2048]),
            side: Vec::new(),
        };
        edit.sources().insert(source).map_err(Refusal::from)
    });
    let listed = qymcad_tree::source_rows(start.history.head().view()).expect("the kept file listed");
    assert_eq!(listed.rows.iter().map(|row| row.source).collect::<Vec<_>>(), vec![kept]);
    assert!(phrase_line(&listed.rows[0].words).contains("plate.dxf"), "the row names the file");
}
