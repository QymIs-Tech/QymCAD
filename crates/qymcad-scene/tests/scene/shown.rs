//! What is hidden hides what belongs to it, and the scene holds exactly what the rule shows: a part's tick and the tick
//! of an assembly above it hide its sketches; a part whose last node failed is shown where a part is shown and only
//! there; a neighbour is a ghost, and a selected ghost is painted as selected and still drawn see-through; a sketch is
//! hidden by its own tick alone, the open sketch is shown whatever its tick, and the switch of the outlines leaves only
//! the sketches in hand; a sketch of a neighbour is a ghost in context and hidden out of it.

use qymcad_doc::{
    AnyId, BodyRef, Combine, ComponentRec, Extent, FeatureField, FeatureKind, FeatureValue, FilletFeature, Id, ItemRef,
    Node, SketchRec, Target, TopoRef, Value, ValueInput, ValueKey, Visibility,
};
use qymcad_math::{Placement, Point2, Vec2, Vec3};
use qymcad_ops::{ContextPath, FaceRef, OpRequest, SetValue, SketchSeat, ValueOp};
use qymcad_rebuild::{BodyKey, NodeOutcome};
use qymcad_scene::{
    BlockAsk, BlockCache, BufferLimits, Editing, HandShown, HiddenBecause, ItemLook, LookAsk, Neighbours, Outlines,
    Paint, Pass, Scene, SceneCache, ShowRules, Shown, Standing, gpu_blocks,
};
use qymcad_settings::FaceShading;

use crate::kit::{Bench, Kind, Rect, ViewAsk};

/// The block of the checks: 20 x 20 x 10 mm.
pub(crate) const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// A sketch as an item.
fn sketch_item(sketch: Id<SketchRec>) -> ItemRef {
    ItemRef::Record(AnyId::Sketch(sketch))
}

/// The items of `scene` that stand in `part`.
fn of_part(scene: &Scene, part: Id<ComponentRec>) -> Vec<&qymcad_scene::SceneItem> {
    scene.items().iter().filter(|i| i.owner() == part).collect()
}

/// An assembly in the root holding a part with one sketch (a rectangle) on XY.
struct Nested {
    bench: Bench,
    sub: Id<ComponentRec>,
    part: Id<ComponentRec>,
    sketch: Id<SketchRec>,
}

/// The nested document of a check named `name`.
fn nested(name: &str) -> Nested {
    let mut bench = Bench::new(name);
    let root = bench.root();
    let sub = bench.component(Kind::Assembly, root, Placement::IDENTITY);
    let part = bench.component(Kind::Part, sub, Placement::IDENTITY);
    bench.enter_through(&[sub, part]);
    let sketch = bench.sketch_on(SketchSeat::World(qymcad_doc::BasePlane::Xy));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 5.0, y: 5.0 } });
    bench.in_root();
    Nested { bench, sub, part, sketch }
}

#[test]
fn a_hidden_part_or_assembly_above_it_hides_its_sketches() {
    let Nested { mut bench, sub, part, sketch } = nested("shown-sketch-ticks");
    let ask = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    if bench.shown(&ask, sketch_item(sketch)) != Shown::Yes(Standing::Own)
        || bench.scene(&ask, &mut cache).sketch(sketch).is_none()
    {
        failures.push(format!("all ticked: the sketch stands {:?}", bench.shown(&ask, sketch_item(sketch))));
    }
    for hidden in [part, sub] {
        bench.tick(hidden, Visibility::Hidden);
        let rule = bench.shown(&ask, sketch_item(sketch));
        if rule != Shown::No(HiddenBecause::ComponentHidden { component: hidden }) {
            failures.push(format!("{hidden:?} ticked off: the sketch stands {rule:?}"));
        }
        if bench.scene(&ask, &mut cache).sketch(sketch).is_some() {
            failures.push(format!("{hidden:?} ticked off: the sketch is still in the scene"));
        }
        bench.tick(hidden, Visibility::Shown);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Two parts in the root, 60 mm apart: the first holds a block with a pocket and a fillet on an edge of the pocket's
/// floor, then the pocket cut through the block, which takes the edge away and leaves the fillet failed.
struct Broken {
    bench: Bench,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    fillet: Id<Node>,
}

/// The face of the own body of `node` facing up and standing highest.
fn top_face(bench: &Bench, node: Id<Node>) -> qymcad_doc::NameId {
    let key = BodyKey::own(node);
    bench
        .body(node)
        .built
        .faces()
        .iter()
        .filter_map(|f| {
            let seen = bench.derived().seen_place(key, f.name)?;
            Some(TopSeen { name: f.name, z: seen.at.z, up: seen.way.is_some_and(|w| w.get().z > 0.999) })
        })
        .filter(|s| s.up)
        .max_by(|a, b| a.z.total_cmp(&b.z))
        .map(|s| s.name)
        .expect("a face facing up")
}

/// A face seen: its name, its height and whether it faces up.
struct TopSeen {
    name: qymcad_doc::NameId,
    z: f64,
    up: bool,
}

/// The broken document of a check named `name`.
fn broken(name: &str) -> Broken {
    let mut bench = Bench::new(name);
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    bench.enter_through(&[second]);
    let _other = bench.block(BLOCK);
    bench.enter_through(&[first]);
    let block = bench.block(BLOCK);
    let top = top_face(&bench, block);
    let face = FaceRef { body: BodyRef::from(BodyKey::own(block)), face: TopoRef::one(bench.pick(block, top)) };
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 3.0, y: 3.0 } });
    let pocket = bench.prism(sketch, Extent::Length { value: Value::literal(-3.0) }, Combine::Cut(Target::PartBody));
    let floor = bench.edges_at(pocket, BLOCK.z - 3.0).first().copied().expect("an edge of the pocket's floor");
    let fillet = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: BodyRef::from(BodyKey::own(pocket)),
        edges: TopoRef::picks(vec![bench.pick(pocket, floor)]),
        radius: Value::literal(0.5),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    }));
    let depth = ValueKey::Feature(FeatureValue { node: pocket, field: FeatureField::Distance });
    let set = SetValue { key: depth, input: ValueInput::Literal(-BLOCK.z) };
    let _through = bench.outcome(&OpRequest::Value(ValueOp::SetValue(set)));
    bench.in_root();
    Broken { bench, first, second, fillet }
}

#[test]
fn a_broken_part_is_shown_where_a_part_is_shown_and_only_there() {
    let Broken { mut bench, first, second, fillet } = broken("shown-broken-part");
    let mut failures = Vec::new();
    if !matches!(bench.state(fillet), Some(NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. })) {
        failures.push(format!("setup: the fillet whose edge went stands {:?}", bench.state(fillet)));
    }
    let mut cache = SceneCache::default();
    let root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let at_root = bench.scene(&root, &mut cache);
    if of_part(&at_root, first).is_empty() || of_part(&at_root, first).iter().any(|i| i.standing() != Standing::Own) {
        failures.push("in the root: the broken part is not drawn as the root's own".to_owned());
    }
    let inside = |neighbours| ViewAsk {
        context: Some(ContextPath::through(vec![second])),
        show: ShowRules { neighbours, ..ShowRules::default() },
        ..ViewAsk::default()
    };
    let alone = bench.scene(&inside(Neighbours::Hidden), &mut cache);
    if !of_part(&alone, first).is_empty() {
        failures.push("inside the other part, neighbours hidden: the broken part is drawn".to_owned());
    }
    let ghosted = bench.scene(&inside(Neighbours::Ghosted), &mut cache);
    let ghosts = of_part(&ghosted, first);
    if ghosts.is_empty() || ghosts.iter().any(|i| i.standing() != Standing::Neighbour || i.look().pass != Pass::Ghost) {
        failures.push("inside the other part, neighbours shown: the broken part is no ghost".to_owned());
    }
    bench.tick(first, Visibility::Hidden);
    if !of_part(&bench.scene(&root, &mut cache), first).is_empty() {
        failures.push("its tick off: the broken part is still drawn".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The opacity of the colour is the raster's (`qymcad-raster`).
#[test]
fn a_selected_ghost_is_painted_as_selected_and_still_drawn_see_through() {
    let mut bench = Bench::new("shown-ghost-hot");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    bench.enter_through(&[first]);
    let _own = bench.block(BLOCK);
    bench.enter_through(&[second]);
    let neighbour = bench.block(BLOCK);
    let show = ShowRules { neighbours: Neighbours::Ghosted, ..ShowRules::default() };
    let context = Some(ContextPath::through(vec![first]));
    let plain = ViewAsk { context: context.clone(), show, ..ViewAsk::default() };
    let hot = ViewAsk {
        context,
        show,
        looks: vec![ItemLook { item: Bench::item(neighbour), ask: LookAsk::Hot }],
        ..ViewAsk::default()
    };
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    for Want { ask, paint } in [Want { ask: &plain, paint: Paint::Plain }, Want { ask: &hot, paint: Paint::Hot }] {
        let scene = bench.scene(ask, &mut cache);
        let Some(item) = scene.item(Bench::item(neighbour)) else {
            failures.push(format!("{paint:?}: the neighbour is not drawn"));
            continue;
        };
        if item.look().pass != Pass::Ghost || item.look().paint != paint {
            failures.push(format!("{paint:?}: the neighbour looks {:?}", item.look()));
        }
        let at = scene.items().iter().position(|i| i.item() == Bench::item(neighbour)).expect("the neighbour's place");
        let blocks = gpu_blocks(
            &scene,
            BlockAsk { limits: BufferLimits { max_buffer_bytes: 1 << 28 }, shading: FaceShading::Smooth },
            &mut BlockCache::default(),
        );
        let piece = blocks.pieces.iter().find(|p| p.of == qymcad_scene::PieceOf::Item(Bench::item(neighbour)));
        let row = piece.and_then(|p| blocks.looks.get(usize::try_from(p.first_row).unwrap_or(usize::MAX)));
        if row.is_none_or(|r| r.pass != Pass::Ghost || r.paint != paint) {
            failures.push(format!("{paint:?}: the card's row of the neighbour (item {at}) is {row:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A state of the view and the paint the neighbour must take under it.
struct Want<'a> {
    ask: &'a ViewAsk,
    paint: Paint,
}

/// One state of the view and whether the sketch is shown under it.
struct SketchRow {
    name: &'static str,
    ask: ViewAsk,
    want: Shown,
}

/// Where the switch is offered is the window's.
#[test]
fn a_sketch_is_hidden_by_its_own_tick_and_by_the_switch_of_the_outlines() {
    let Nested { bench, part: _, sub: _, sketch } = nested("shown-sketch-own-tick");
    let root = Some(ContextPath::root());
    let off = vec![HandShown { item: sketch_item(sketch), visibility: Visibility::Hidden }];
    let on = vec![HandShown { item: sketch_item(sketch), visibility: Visibility::Shown }];
    let only_in_hand = ShowRules { sketches: Outlines::OnlyInHand, ..ShowRules::default() };
    let rows = vec![
        SketchRow {
            name: "by default",
            ask: ViewAsk { context: root.clone(), ..ViewAsk::default() },
            want: Shown::Yes(Standing::Own),
        },
        SketchRow {
            name: "its tick off",
            ask: ViewAsk { context: root.clone(), hand: off.clone(), ..ViewAsk::default() },
            want: Shown::No(HiddenBecause::HandHidden),
        },
        SketchRow {
            name: "its tick off, open",
            ask: ViewAsk { context: root.clone(), hand: off, editing: Editing::Sketch(sketch), ..ViewAsk::default() },
            want: Shown::Yes(Standing::Own),
        },
        SketchRow {
            name: "its tick back on",
            ask: ViewAsk { context: root.clone(), hand: on, ..ViewAsk::default() },
            want: Shown::Yes(Standing::Own),
        },
        SketchRow {
            name: "the outlines off",
            ask: ViewAsk { context: root.clone(), show: only_in_hand, ..ViewAsk::default() },
            want: Shown::No(HiddenBecause::OutlinesOff),
        },
        SketchRow {
            name: "the outlines off, in hand",
            ask: ViewAsk {
                context: root,
                show: only_in_hand,
                looks: vec![ItemLook { item: sketch_item(sketch), ask: LookAsk::InHand }],
                ..ViewAsk::default()
            },
            want: Shown::Yes(Standing::Own),
        },
    ];
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    for row in &rows {
        let rule = bench.shown(&row.ask, sketch_item(sketch));
        let in_scene = bench.scene(&row.ask, &mut cache).sketch(sketch).is_some();
        if rule != row.want || in_scene != matches!(row.want, Shown::Yes(_)) {
            let name = row.name;
            failures.push(format!("{name}: the rule says {rule:?}, in the scene: {in_scene}; wanted {:?}", row.want));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Where the datum plane of [`a_datum_is_shown_from_every_assembly_its_part_stands_in`] is looked at from, and what
/// the rule should say.
struct DatumSeen {
    /// The components worked in, from the root.
    context: Vec<Id<ComponentRec>>,
    /// Whether the neighbours are drawn as ghosts.
    neighbours: Neighbours,
    /// The component ticked off first, if any.
    hidden: Option<Id<ComponentRec>>,
    /// The rule wanted.
    wanted: Shown,
}

/// A DATUM IS SHOWN FROM EVERY ASSEMBLY ITS PART STANDS IN, as the part's body is: a datum plane of the part of
/// [`nested`] stands as its own from the part, from the sub-assembly and from the root; the part or the sub-assembly
/// ticked off hides it. Reported behaviour: a datum axis of a part could not be clicked from the sub-assembly it stood
/// in.
#[test]
fn a_datum_is_shown_from_every_assembly_its_part_stands_in() {
    let Nested { mut bench, sub, part, .. } = nested("shown-datum-from-above");
    let made = bench.run(&crate::kit::datum_in(
        part,
        crate::kit::plane_from(qymcad_doc::OffsetBase::World(qymcad_doc::BasePlane::Xy), 5.0),
    ));
    let plane = crate::kit::plane_made(&made).expect("GUARD: a datum plane made");
    let item = ItemRef::Record(AnyId::Plane(plane));
    let own = Shown::Yes(Standing::Own);
    let cases = [
        DatumSeen { context: vec![sub, part], neighbours: Neighbours::Hidden, hidden: None, wanted: own },
        DatumSeen { context: vec![sub], neighbours: Neighbours::Hidden, hidden: None, wanted: own },
        DatumSeen { context: vec![], neighbours: Neighbours::Hidden, hidden: None, wanted: own },
        DatumSeen {
            context: vec![],
            neighbours: Neighbours::Hidden,
            hidden: Some(part),
            wanted: Shown::No(HiddenBecause::ComponentHidden { component: part }),
        },
        DatumSeen {
            context: vec![sub],
            neighbours: Neighbours::Hidden,
            hidden: Some(part),
            wanted: Shown::No(HiddenBecause::ComponentHidden { component: part }),
        },
    ];
    let mut failures = Vec::new();
    for case in cases {
        if let Some(hidden) = case.hidden {
            bench.tick(hidden, Visibility::Hidden);
        }
        let context =
            if case.context.is_empty() { ContextPath::root() } else { ContextPath::through(case.context.clone()) };
        let show = ShowRules { neighbours: case.neighbours, ..ShowRules::default() };
        let ask = ViewAsk { context: Some(context), show, ..ViewAsk::default() };
        let rule = bench.shown(&ask, item);
        if rule != case.wanted {
            failures
                .push(format!("from {:?}, {:?} hidden: {rule:?}, wanted {:?}", case.context, case.hidden, case.wanted));
        }
        if let Some(hidden) = case.hidden {
            bench.tick(hidden, Visibility::Shown);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Whether the tool in hand asks for an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// It asks for it.
    InHand,
    /// It does not.
    Not,
}

/// Where a datum is looked at from under the switch of the datums, and what the rule should say.
struct DatumSwitched {
    /// The components worked in, from the root.
    context: Vec<Id<ComponentRec>>,
    /// The switch of the datums of the parts.
    datums: Outlines,
    /// The person's tick of the datum, if any.
    tick: Option<Visibility>,
    /// Whether the tool in hand asks for the datum.
    hand: Asked,
    /// The rule wanted.
    wanted: Shown,
}

/// THE SWITCH OF THE DATUMS HIDES THOSE OF THE PARTS IN AN ASSEMBLY, as the switch of the contours hides their
/// sketches: off, a datum plane of the part of [`nested`] is hidden from the sub-assembly and the root unless the tool
/// in hand asks for it, and stands from the part itself; on, it stands unless its own tick hides it - and asked in hand
/// (selected whole) it stands through its tick too. A datum plane of the root assembly stands by its tick alone.
/// Reported behaviour: no switch hid the datums of the parts, and no datum could be made in an assembly.
#[test]
fn the_switch_of_the_datums_hides_those_of_the_parts_in_an_assembly_and_a_tick_hides_one() {
    let Nested { mut bench, sub, part, .. } = nested("shown-datum-switch");
    let from_xy = || crate::kit::plane_from(qymcad_doc::OffsetBase::World(qymcad_doc::BasePlane::Xy), 5.0);
    let made = bench.run(&crate::kit::datum_in(part, from_xy()));
    let plane = crate::kit::plane_made(&made).expect("GUARD: a datum plane of the part made");
    let root = bench.root();
    let made = bench.run(&crate::kit::datum_in(root, from_xy()));
    let own_plane = crate::kit::plane_made(&made).expect("a datum plane of the assembly made");
    let own = Shown::Yes(Standing::Own);
    let off = Shown::No(HiddenBecause::OutlinesOff);
    let hand = Shown::No(HiddenBecause::HandHidden);
    let case = |context: Vec<Id<ComponentRec>>, datums, tick, hand, wanted| DatumSwitched {
        context,
        datums,
        tick,
        hand,
        wanted,
    };
    let cases = [
        case(vec![], Outlines::Shown, None, Asked::Not, own),
        case(vec![sub], Outlines::Shown, None, Asked::Not, own),
        case(vec![], Outlines::OnlyInHand, None, Asked::Not, off),
        case(vec![sub], Outlines::OnlyInHand, None, Asked::Not, off),
        case(vec![], Outlines::OnlyInHand, None, Asked::InHand, own),
        case(vec![sub, part], Outlines::OnlyInHand, None, Asked::Not, own),
        case(vec![], Outlines::Shown, Some(Visibility::Hidden), Asked::Not, hand),
        // asked in hand - selected whole in the tree - it stands though its tick hides it
        case(vec![], Outlines::OnlyInHand, Some(Visibility::Hidden), Asked::InHand, own),
        case(vec![sub, part], Outlines::Shown, Some(Visibility::Hidden), Asked::Not, hand),
        case(vec![], Outlines::Shown, Some(Visibility::Shown), Asked::Not, own),
    ];
    let item = ItemRef::Record(AnyId::Plane(plane));
    let mut failures = Vec::new();
    for case in &cases {
        let context =
            if case.context.is_empty() { ContextPath::root() } else { ContextPath::through(case.context.clone()) };
        let show = ShowRules { datums: case.datums, ..ShowRules::default() };
        let hand: Vec<HandShown> = case.tick.map(|visibility| HandShown { item, visibility }).into_iter().collect();
        let looks: Vec<ItemLook> =
            if case.hand == Asked::InHand { vec![ItemLook { item, ask: LookAsk::InHand }] } else { Vec::new() };
        let ask = ViewAsk { context: Some(context), show, hand, looks, ..ViewAsk::default() };
        let rule = bench.shown(&ask, item);
        if rule != case.wanted {
            failures.push(format!(
                "from {:?}, {:?}, tick {:?}, {:?}: {rule:?}, wanted {:?}",
                case.context, case.datums, case.tick, case.hand, case.wanted
            ));
        }
    }
    let own_item = ItemRef::Record(AnyId::Plane(own_plane));
    for datums in [Outlines::Shown, Outlines::OnlyInHand] {
        let show = ShowRules { datums, ..ShowRules::default() };
        let ask = ViewAsk { context: Some(ContextPath::root()), show, ..ViewAsk::default() };
        let rule = bench.shown(&ask, own_item);
        if rule != own {
            failures.push(format!("the assembly's own datum under {datums:?}: {rule:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A BODY IS HIDDEN BY ITS OWN TICK, the one a feature joined into too: a block in a part, a boss joined onto its top,
/// the body's tick taken off - the rule hides it as hidden by the person and the scene holds nothing of the part; the
/// tick put back - it is drawn again.
///
/// Reported behaviour: a body unticked in the tree stayed drawn, though it was left out of an export.
#[test]
fn a_body_is_hidden_by_its_own_tick_and_shown_again_by_it() {
    let mut bench = Bench::new("shown-body-tick");
    let root = bench.root();
    let part = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[part]);
    let block = bench.block(BLOCK);
    let top = top_face(&bench, block);
    let face = FaceRef { body: BodyRef::from(BodyKey::own(block)), face: TopoRef::one(bench.pick(block, top)) };
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 3.0, y: 3.0 } });
    let boss = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    let body = Bench::body_ref(boss);
    let ask = ViewAsk::default();
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    if of_part(&bench.scene(&ask, &mut cache), part).is_empty() {
        failures.push("setup: the part's body is not drawn".to_owned());
    }
    let tick = |visibility| {
        let set = qymcad_ops::SetVisibility { target: qymcad_ops::VisibilityTarget::Body(body), visibility };
        OpRequest::Assembly(qymcad_ops::AssemblyOp::Visibility(set))
    };
    let _hidden = bench.run(&tick(Visibility::Hidden));
    let rule = bench.shown(&ask, ItemRef::Body(body));
    if rule != Shown::No(HiddenBecause::HandHidden) {
        failures.push(format!("its tick off: the rule answers {rule:?}"));
    }
    if !of_part(&bench.scene(&ask, &mut cache), part).is_empty() {
        failures.push("its tick off: the body is still drawn".to_owned());
    }
    let _shown = bench.run(&tick(Visibility::Shown));
    if of_part(&bench.scene(&ask, &mut cache), part).is_empty() {
        failures.push("its tick back on: the body is not drawn".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A row of a sketch of the neighbour seen while a sketch of the part worked in is open.
#[derive(Debug)]
struct SketchingRow {
    neighbours: Neighbours,
    sketches: Outlines,
    want: Shown,
}

/// A SKETCH OF A NEIGHBOUR STANDS BESIDE THE PART WORKED IN AS ITS BODIES DO: a rectangle sketched in a first part,
/// seen from inside a second - a ghost with the neighbours shown, so a region of it is picked into an extrusion of the
/// second, a sketch of the second open or not, unless "Show sketches" hides every other sketch; hidden with the
/// neighbours hidden and with the first part hidden by its tick.
#[test]
fn a_sketch_of_a_neighbour_is_a_ghost_in_context_and_hidden_out_of_it() {
    let mut bench = Bench::new("shown-neighbour-sketch");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[first]);
    let beside = bench.sketch();
    bench.rect(beside, Rect { centre: Point2 { x: 20.0, y: 15.0 }, half: Vec2 { x: 20.0, y: 15.0 } });
    bench.enter_through(&[second]);
    let own = bench.sketch();
    let inside = |neighbours, editing| ViewAsk {
        context: Some(ContextPath::through(vec![second])),
        show: ShowRules { neighbours, ..ShowRules::default() },
        editing,
        ..ViewAsk::default()
    };
    let mut failures = Vec::new();
    let ghosted = bench.shown(&inside(Neighbours::Ghosted, Editing::Nothing), sketch_item(beside));
    if ghosted != Shown::Yes(Standing::Neighbour) {
        failures.push(format!("neighbours shown: {ghosted:?}"));
    }
    let mut cache = SceneCache::default();
    let scene = bench.scene(&inside(Neighbours::Ghosted, Editing::Nothing), &mut cache);
    let drawn = scene.sketch(beside).map(|sketch| sketch.look.pass);
    if drawn != Some(Pass::Ghost) {
        failures.push(format!("neighbours shown: drawn {drawn:?}, not as a ghost"));
    }
    let hidden = bench.shown(&inside(Neighbours::Hidden, Editing::Nothing), sketch_item(beside));
    if !matches!(hidden, Shown::No(HiddenBecause::OutsideContext { .. })) {
        failures.push(format!("neighbours hidden: {hidden:?}"));
    }
    // a sketch of the second open: a ghost with the neighbours shown, as with none open, unless the Sketch's "Show
    // sketches" is off (the sketches shown only in hand); nothing with the neighbours hidden
    let sketching = |neighbours, sketches| ViewAsk {
        show: ShowRules { neighbours, sketches, ..ShowRules::default() },
        ..inside(neighbours, Editing::Sketch(own))
    };
    let rows = [
        SketchingRow {
            neighbours: Neighbours::Ghosted,
            sketches: Outlines::Shown,
            want: Shown::Yes(Standing::Neighbour),
        },
        SketchingRow {
            neighbours: Neighbours::Ghosted,
            sketches: Outlines::OnlyInHand,
            want: Shown::No(HiddenBecause::OutlinesOff),
        },
        SketchingRow {
            neighbours: Neighbours::Hidden,
            sketches: Outlines::Shown,
            want: Shown::No(HiddenBecause::OutsideContext { context: second }),
        },
    ];
    for row in rows {
        let shown = bench.shown(&sketching(row.neighbours, row.sketches), sketch_item(beside));
        if shown != row.want {
            failures.push(format!("a sketch of the second open, {row:?}: {shown:?}"));
        }
    }
    // the first part hidden by its tick: its sketch goes with it
    bench.tick(first, Visibility::Hidden);
    let owner_hidden = bench.shown(&inside(Neighbours::Ghosted, Editing::Nothing), sketch_item(beside));
    if !matches!(owner_hidden, Shown::No(HiddenBecause::ComponentHidden { .. })) {
        failures.push(format!("the first part hidden: {owner_hidden:?}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Where the rollback bar stands in a row of [`a_suppressed_blend_shows_the_body_it_passes_on`].
#[derive(Clone, Copy, Debug)]
enum BarAt {
    End,
    UnderTheBlend,
    AboveTheBlend,
}

/// The blend suppressed in a row: a kind of node that passes its source on.
#[derive(Clone, Copy, Debug)]
enum Suppressed {
    Rounding,
    Bevel,
}

/// What stands after the suppressed blend in a row.
#[derive(Clone, Copy, Debug)]
enum After {
    Nothing,
    /// A rounding of another top edge, of the body the suppressed blend passes on.
    Rounding,
}

/// A row of [`a_suppressed_blend_shows_the_body_it_passes_on`].
#[derive(Clone, Copy, Debug)]
struct SuppressedRow {
    blend: Suppressed,
    bar: BarAt,
    after: After,
}

/// A rounding R1 of `edge` of the body of `source`.
fn rounding_of(bench: &mut Bench, source: Id<Node>, edge: qymcad_doc::NameId) -> FeatureKind {
    FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: BodyRef::from(BodyKey::own(source)),
        edges: TopoRef::picks(vec![bench.pick(source, edge)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    })
}

/// A bevel of 1 of `edge` of the body of `source`.
fn bevel_of(bench: &mut Bench, source: Id<Node>, edge: qymcad_doc::NameId) -> FeatureKind {
    FeatureKind::Chamfer(qymcad_doc::ChamferFeature {
        source: BodyRef::from(BodyKey::own(source)),
        edges: TopoRef::picks(vec![bench.pick(source, edge)]),
        size: qymcad_doc::ChamferSize::Symmetric { distance: Value::literal(1.0) },
        reference: qymcad_doc::ChamferReference {
            face: None,
            otherwise: qymcad_doc::FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    })
}

/// A SUPPRESSED BLEND SHOWS THE BODY IT PASSES ON, wherever the bar stands: a block with an edge of its top rounded R1
/// or bevelled 1, the blend suppressed, the bar at the end, right under the blend and above it, and with a rounding of
/// another top edge after it - the part draws one body in every row: the one the blend passes on (the block's
/// shape), the block's own above the bar, the next rounding's after it. Reported behaviour: the bar under a
/// suppressed rounding, the part drew nothing - the copy the rounding passes on hidden as suppressed and the block
/// hidden as used up by it.
#[test]
fn a_suppressed_blend_shows_the_body_it_passes_on() {
    let rows = [
        SuppressedRow { blend: Suppressed::Rounding, bar: BarAt::End, after: After::Nothing },
        SuppressedRow { blend: Suppressed::Rounding, bar: BarAt::UnderTheBlend, after: After::Nothing },
        SuppressedRow { blend: Suppressed::Rounding, bar: BarAt::AboveTheBlend, after: After::Nothing },
        SuppressedRow { blend: Suppressed::Bevel, bar: BarAt::End, after: After::Nothing },
        SuppressedRow { blend: Suppressed::Rounding, bar: BarAt::End, after: After::Rounding },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("shown-suppressed-{:?}-{:?}-{:?}", row.blend, row.bar, row.after));
        let root = bench.root();
        let part = bench.component(Kind::Part, root, Placement::IDENTITY);
        bench.enter_through(&[part]);
        let block = bench.block(BLOCK);
        let top = bench.edges_at(block, BLOCK.z);
        let first = top.first().copied().expect("GUARD: the top of the block has edges");
        let second = top.last().copied().expect("GUARD: the top of the block has edges");
        let kind = match row.blend {
            Suppressed::Rounding => rounding_of(&mut bench, block, first),
            Suppressed::Bevel => bevel_of(&mut bench, block, first),
        };
        let blend = bench.feature(kind);
        let state = qymcad_ops::NodeStateChange { node: blend, state: qymcad_doc::NodeState::Suppressed };
        let _off = bench.run(&OpRequest::Timeline(qymcad_ops::TimelineOp::SetState(state)));
        let next = match row.after {
            After::Nothing => None,
            After::Rounding => {
                let kind = rounding_of(&mut bench, blend, second);
                Some(bench.feature(kind))
            }
        };
        // the bar stands at the end as the part is built; moved only where a row asks it elsewhere
        let at = match row.bar {
            BarAt::End => None,
            BarAt::UnderTheBlend => Some(qymcad_doc::BarAt::After(blend)),
            BarAt::AboveTheBlend => Some(qymcad_doc::BarAt::After(block)),
        };
        if let Some(at) = at {
            let _bar = bench.run(&OpRequest::Timeline(qymcad_ops::TimelineOp::SetBar(at)));
        }
        let wanted = match row.bar {
            BarAt::AboveTheBlend => BodyKey::own(block),
            BarAt::End | BarAt::UnderTheBlend => next.map_or(BodyKey::own(blend), BodyKey::own),
        };
        let mut cache = SceneCache::default();
        let scene = bench.scene(&ViewAsk::default(), &mut cache);
        let drawn: Vec<BodyRef> = of_part(&scene, part).iter().filter_map(|item| item.body()).collect();
        if drawn != [BodyRef::from(wanted)] {
            failures.push(format!("{row:?}: the part draws {drawn:?}, not {wanted:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A PART HIDES A NEIGHBOUR AROUND ITSELF ALONE: a rectangle sketched in a first part, seen from inside a second with
/// the neighbours shown - the second hiding the first in its context, the sketch of the first is hidden there as
/// outside the context, a sketch of the second open or not; shown again, it is a ghost again; seen from inside the
/// first itself all along, it is its own. Reported behaviour: there was no choice of the parts shown around a part.
#[test]
fn a_part_hides_a_neighbour_around_itself_alone() {
    let mut bench = Bench::new("shown-hidden-in-context");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[first]);
    let beside = bench.sketch();
    bench.rect(beside, Rect { centre: Point2 { x: 20.0, y: 15.0 }, half: Vec2 { x: 20.0, y: 15.0 } });
    bench.enter_through(&[second]);
    let own = bench.sketch();
    let inside = |part, editing| ViewAsk {
        context: Some(ContextPath::through(vec![part])),
        show: ShowRules { neighbours: Neighbours::Ghosted, ..ShowRules::default() },
        editing,
        ..ViewAsk::default()
    };
    let around = |visibility| qymcad_ops::SetVisibility {
        target: qymcad_ops::VisibilityTarget::InContext { part: second, other: first },
        visibility,
    };
    let mut failures = Vec::new();
    let _hidden = bench.run(&OpRequest::Assembly(qymcad_ops::AssemblyOp::Visibility(around(Visibility::Hidden))));
    for editing in [Editing::Nothing, Editing::Sketch(own)] {
        let shown = bench.shown(&inside(second, editing), sketch_item(beside));
        if shown != Shown::No(HiddenBecause::OutsideContext { context: second }) {
            failures.push(format!("hidden around the second, {editing:?}: {shown:?}"));
        }
    }
    let from_first = bench.shown(&inside(first, Editing::Nothing), sketch_item(beside));
    if from_first != Shown::Yes(Standing::Own) {
        failures.push(format!("seen from inside the first: {from_first:?}"));
    }
    let _shown = bench.run(&OpRequest::Assembly(qymcad_ops::AssemblyOp::Visibility(around(Visibility::Shown))));
    let again = bench.shown(&inside(second, Editing::Nothing), sketch_item(beside));
    if again != Shown::Yes(Standing::Neighbour) {
        failures.push(format!("shown again around the second: {again:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
