//! The cards of the datums and the names of bodies on a real session. A plane offset from a base plane: its base, its
//! offset as a typed number with its key, and where the rebuild placed it; the switches of a plane and of an axis,
//! started where the released cards started them. A body carries its name through a shell and a rounding, and a body
//! standing on nothing takes one of its own. A part whose bodies stand apart is marked on its body rows.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use qymcad_doc::{
    AnyId, BasePlane, BodyRef, Cardinality, Combine, ComponentKind, ComponentRec, DatumNumber, DatumValue, FeatureKind,
    FilletFeature, Id, Name, NodePlace, OffsetBase, Picked, PlaneDef, PlaneOffset, PlaneTilt, PrimitiveFeature,
    PrimitiveShape, Producer, ShellFeature, ShellSide, TopoQuery, TopoRef, Value, ValueKey,
};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::DiagnosticSink;
use qymcad_math::{Angle, Placement, Point3};
use qymcad_occt::OcctFactory;
use qymcad_ops::{DatumShape, FeatureOp, NewDatum, NewFeature, OpRequest, PlaneShape, RenameBody, TimelineOp};
use qymcad_phrase::DisplayName;
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileRequest, NewKind, NoJournal, NoRunsSeen, OpOutcome, Session, SessionStart};
use qymcad_settings::GeneralSettings;
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_tree::{
    AxisChange, DatumChange, Facts, PlaneAt, PlaneChange, PlaneFrom, Through, TreeInput, axis_points, body_words,
    datum_change, plane_card,
};
use qymcad_view::{Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, View};

/// A session on the real kernel with a new document of one part, and the pool it computes on.
struct Bench {
    session: Session,
    part: Id<ComponentRec>,
    _pool: ThreadPool,
}

/// Ticks `session` until no job runs.
fn settle(session: &mut Session) {
    let now = Instant::now();
    for _ in 0..64 {
        let tick = session.tick(now);
        if tick.running.is_empty() && tick.landed == 0 {
            return;
        }
    }
}

fn bench(name: &str) -> Bench {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("qymcad-tree-sketch-card").join(name);
    let _gone = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("a folder for the check");
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    let view = View::Space(Camera {
        frame: Placement::IDENTITY,
        orbit: Orbit { yaw: Angle::degrees(-45.0), pitch: Angle::degrees(30.0), roll: Angle::degrees(0.0) },
        target: Point3::ORIGIN,
        scale: Scale::px_per_mm(4.0),
        framed_at: Scale::px_per_mm(4.0),
        projection: Projection::Ortho,
        viewport: ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, ScreenVec { x: 800.0, y: 600.0 }),
        scene: SceneExtent::Unmeasured,
    });
    let start = SessionStart {
        run: RunId::of_this_process(UnixSecs(1)),
        home: Home::under(root),
        general: GeneralSettings::default(),
        kernels: Arc::new(kernels),
        threads: pool.budget(),
        mode: RunMode::Inline,
        view,
        journal: Box::new(NoJournal),
        diagnostics: DiagnosticSink::silent(),
        producer: Producer { build: "qymcad-tree checks".to_owned() },
        now: Instant::now(),
        runs: Arc::new(NoRunsSeen),
    };
    let mut session = Session::new(start).expect("a session");
    let _new = session.file(FileRequest::New(NewKind::Part));
    settle(&mut session);
    let part = session
        .read()
        .doc()
        .components()
        .store()
        .iter()
        .find(|c| c.kind == ComponentKind::Part)
        .map(|c| c.id)
        .expect("a part");
    Bench { session, part, _pool: pool }
}

fn run(bench: &mut Bench, request: &OpRequest) -> Vec<AnyId> {
    let outcome = bench.session.run(request);
    settle(&mut bench.session);
    match outcome {
        OpOutcome::Done { made, .. } => made,
        other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy) => {
            panic!("{request:?} did not run: {other:?}")
        }
    }
}

#[test]
fn a_plane_card_says_its_base_its_offset_as_a_typed_number_and_where_it_stands() {
    let mut bench = bench("plane");
    let part = bench.part;
    let def = PlaneDef::Offset(Box::new(PlaneOffset {
        from: OffsetBase::World(BasePlane::Xy),
        offset: Value::literal(20.0),
        shift: qymcad_doc::PlaneShift::default(),
        tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
        body: qymcad_doc::DatumBody::OfPart,
    }));
    let shape = DatumShape::Plane(PlaneShape { def, turn: Value::literal(0.0) });
    let made = run(
        &mut bench,
        &OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar }))),
    );
    let plane =
        made.iter().find_map(|id| if let AnyId::Plane(p) = id { Some(*p) } else { None }).expect("a plane made");
    let read = bench.session.read();
    let facts = Facts::of(read.derived());
    let input = TreeInput {
        doc: read.doc(),
        numbers: &read.state().evaluation,
        facts: &facts,
        context: part,
        around: qymcad_scene::Neighbours::Hidden,
    };
    let card = plane_card(&input, read.derived(), plane).expect("a card of the plane");
    let PlaneFrom::Base { base, offset } = &card.from else { panic!("a plane offset from XY: {card:?}") };
    assert_eq!(*base, BasePlane::Xy, "its base");
    assert_eq!(
        offset.key,
        Some(ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset })),
        "its offset is kept under its key"
    );
    assert_eq!(offset.number, Some(Ok(20.0)), "its offset");
    let at = card.at.expect("the rebuild placed it");
    assert!(
        (at.origin.z - 20.0).abs() < 1e-9 && (at.direction.z - 1.0).abs() < 1e-9,
        "20 mm up XY, its normal +Z: {at:?}"
    );
    assert!(card.dependents.is_empty(), "nothing takes a new plane");
}

/// The plane among the records `made`.
fn made_plane(made: &[AnyId]) -> Id<qymcad_doc::PlaneRec> {
    made.iter().find_map(|id| if let AnyId::Plane(p) = id { Some(*p) } else { None }).expect("a plane made")
}

/// Runs the request a change on the card of a datum makes, and says whether it made one.
fn change(bench: &mut Bench, asked: &DatumChange) -> bool {
    let request = {
        let read = bench.session.read();
        datum_change(read.doc(), read.derived(), asked)
    };
    let Some(request) = request else { return false };
    let _done = run(bench, &request);
    true
}

/// A value as a plain number.
fn literal(value: &Value) -> Option<f64> {
    if let qymcad_doc::ValueInput::Literal(n) = value.input() { Some(*n) } else { None }
}

#[test]
fn a_switch_on_the_card_of_a_plane_starts_it_where_the_released_card_started_it() {
    let mut bench = bench("plane-switch");
    let part = bench.part;
    let def = PlaneDef::Offset(Box::new(PlaneOffset {
        from: OffsetBase::World(BasePlane::Xy),
        offset: Value::literal(20.0),
        shift: qymcad_doc::PlaneShift::default(),
        tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
        body: qymcad_doc::DatumBody::OfPart,
    }));
    let shape = DatumShape::Plane(PlaneShape { def, turn: Value::literal(0.0) });
    let made = run(
        &mut bench,
        &OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar }))),
    );
    let plane = made_plane(&made);
    let def = |bench: &Bench| bench.session.read().doc().plane(plane).expect("the plane").def.clone();
    assert!(change(&mut bench, &DatumChange::Plane { plane, to: PlaneChange::Outright }), "outright changes it");
    let PlaneDef::Manual { origin, normal, .. } = def(&bench) else { panic!("given outright: {:?}", def(&bench)) };
    assert!(
        (origin.z - 20.0).abs() < 1e-9 && (normal.get().z - 1.0).abs() < 1e-9,
        "where it stood: {origin:?} {normal:?}"
    );
    assert!(!change(&mut bench, &DatumChange::Plane { plane, to: PlaneChange::Outright }), "outright again is no step");
    let flat = PlaneAt { origin, normal: qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 0.0 } };
    assert!(!change(&mut bench, &DatumChange::Plane { plane, to: PlaneChange::At(flat) }), "a normal of no length");
    assert!(change(&mut bench, &DatumChange::Plane { plane, to: PlaneChange::Base(BasePlane::Xz) }), "from XZ");
    let PlaneDef::Offset(offset) = def(&bench) else { panic!("offset: {:?}", def(&bench)) };
    assert_eq!(
        (offset.from.clone(), literal(&offset.offset)),
        (OffsetBase::World(BasePlane::Xz), Some(20.0)),
        "20 mm off XZ"
    );
    let typed = ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset });
    let set = qymcad_ops::SetValue { key: typed.clone(), input: qymcad_doc::ValueInput::Literal(35.0) };
    let _set = run(&mut bench, &OpRequest::Value(qymcad_ops::ValueOp::SetValue(set)));
    assert!(change(&mut bench, &DatumChange::Plane { plane, to: PlaneChange::Base(BasePlane::Yz) }), "from YZ");
    let PlaneDef::Offset(offset) = def(&bench) else { panic!("offset: {:?}", def(&bench)) };
    assert_eq!(
        (offset.from.clone(), literal(&offset.offset)),
        (OffsetBase::World(BasePlane::Yz), Some(35.0)),
        "the offset kept"
    );
    let card = |bench: &Bench| {
        let read = bench.session.read();
        let facts = Facts::of(read.derived());
        let doc = read.doc();
        let input = TreeInput {
            doc,
            numbers: &read.state().evaluation,
            facts: &facts,
            context: bench.part,
            around: qymcad_scene::Neighbours::Hidden,
        };
        plane_card(&input, read.derived(), plane).expect("the card of the plane")
    };
    let PlaneFrom::Base { offset, .. } = card(&bench).from else { panic!("offset from a base plane") };
    assert_eq!(offset.key, Some(typed), "the offset is the value the card's field sets");
}

#[test]
fn an_axis_switched_to_two_points_is_offered_every_point_of_its_part_and_takes_the_first_two() {
    let mut bench = bench("axis-switch");
    let part = bench.part;
    let xyz = |x: f64, y: f64, z: f64| qymcad_doc::XyzValues {
        x: Value::literal(x),
        y: Value::literal(y),
        z: Value::literal(z),
    };
    let mut points = Vec::new();
    for at in [xyz(0.0, 0.0, 0.0), xyz(0.0, 0.0, 10.0)] {
        let shape = DatumShape::Point(qymcad_doc::PointDef::Manual { at });
        let made = run(
            &mut bench,
            &OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar }))),
        );
        points.push(
            made.iter().find_map(|id| if let AnyId::Point(p) = id { Some(*p) } else { None }).expect("a point made"),
        );
    }
    let shape = DatumShape::Axis(qymcad_doc::AxisDef::Manual {
        origin: Box::new(xyz(5.0, 0.0, 0.0)),
        direction: Box::new(xyz(1.0, 0.0, 0.0)),
    });
    let made = run(
        &mut bench,
        &OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar }))),
    );
    let axis = made.iter().find_map(|id| if let AnyId::Axis(a) = id { Some(*a) } else { None }).expect("an axis made");
    // a point made after the axis is offered too: a datum is out of the history
    let shape = DatumShape::Point(qymcad_doc::PointDef::Manual { at: xyz(0.0, 10.0, 0.0) });
    let later = run(
        &mut bench,
        &OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar }))),
    );
    let later = later.iter().find_map(|id| if let AnyId::Point(p) = id { Some(*p) } else { None }).expect("a point");
    let mut offered: Vec<_> = axis_points(bench.session.read().doc(), axis).into_iter().map(|p| p.point).collect();
    offered.sort();
    let mut every = vec![points[0], points[1], later];
    every.sort();
    assert_eq!(offered, every, "every point of the part, the one made after the axis too");
    assert!(change(&mut bench, &DatumChange::Axis { axis, to: AxisChange::TwoPoints }), "two points");
    let def = |bench: &Bench| bench.session.read().doc().axis(axis).expect("the axis").def.clone();
    assert_eq!(def(&bench), qymcad_doc::AxisDef::TwoPoints { from: points[0], to: points[1] }, "through the first two");
    let swapped = Through { from: points[1], to: points[0] };
    assert!(change(&mut bench, &DatumChange::Axis { axis, to: AxisChange::Through(swapped) }), "swapped");
    assert!(change(&mut bench, &DatumChange::Axis { axis, to: AxisChange::ByHand }), "by hand");
    let qymcad_doc::AxisDef::Manual { origin, direction } = def(&bench) else { panic!("by hand: {:?}", def(&bench)) };
    assert_eq!(
        (literal(&origin.z), literal(&direction.z)),
        (Some(10.0), Some(-1.0)),
        "where it stood, down from the second point"
    );
    let formula = qymcad_doc::ValueInput::of_text("2 * 3").expect("a formula");
    let set = qymcad_ops::SetValue {
        key: ValueKey::Datum(DatumValue::Axis { datum: axis, field: DatumNumber::At(qymcad_doc::Axis3::X) }),
        input: formula.clone(),
    };
    let _set = run(&mut bench, &OpRequest::Value(qymcad_ops::ValueOp::SetValue(set)));
    assert!(change(&mut bench, &DatumChange::Axis { axis, to: AxisChange::Along(qymcad_doc::Axis3::X) }), "along X");
    let qymcad_doc::AxisDef::Manual { origin, direction } = def(&bench) else { panic!("by hand: {:?}", def(&bench)) };
    assert_eq!(
        (origin.x.input().clone(), literal(&direction.x), literal(&direction.z)),
        (formula, Some(1.0), Some(0.0)),
        "along X, the formula of the origin kept"
    );
    assert!(!change(&mut bench, &DatumChange::Axis { axis, to: AxisChange::Along(qymcad_doc::Axis3::X) }), "again");
}

/// The node among the records `made`.
fn made_node(made: &[AnyId]) -> Id<qymcad_doc::Node> {
    qymcad_doc::first_node(made).expect("a node made")
}

/// A node of `spec` made in the part of `bench`, at the bar.
fn feature(bench: &mut Bench, spec: FeatureKind) -> Id<qymcad_doc::Node> {
    let new = NewFeature { spec, part: bench.part, place: NodePlace::AtBar };
    made_node(&run(bench, &OpRequest::Feature(FeatureOp::Create(Box::new(new)))))
}

/// A primitive of `shape` standing at the origin, a body of its own.
fn primitive(shape: PrimitiveShape) -> FeatureKind {
    FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody })
}

/// What the tree calls the own body of `node`.
fn called(bench: &Bench, node: Id<qymcad_doc::Node>) -> DisplayName {
    let read = bench.session.read();
    let facts = Facts::of(read.derived());
    let input = TreeInput {
        doc: read.doc(),
        numbers: &read.state().evaluation,
        facts: &facts,
        context: bench.part,
        around: qymcad_scene::Neighbours::Hidden,
    };
    body_words(&input, BodyRef::from(BodyKey::own(node)))
}

/// A BODY CARRIES ITS NAME THROUGH THE FEATURES THAT CHANGE IT: a shell of a box is called as the box was, a rounding
/// of the shell renamed "Housing" reads "Housing", and a cylinder standing on nothing takes a name of its own. Reported
/// behaviour: a body renamed "Housing" read "Body 2" after a fillet, and a shell turned "Body 1" into "Body 2".
#[test]
fn a_body_carries_its_name_through_a_shell_and_a_rounding() {
    let mut bench = bench("body-name");
    let cube = feature(
        &mut bench,
        primitive(PrimitiveShape::Box {
            width: Value::literal(20.0),
            depth: Value::literal(20.0),
            height: Value::literal(20.0),
        }),
    );
    let generated = called(&bench, cube);
    let open = TopoRef { query: TopoQuery::Picks(Vec::new()), expect: Cardinality::Any };
    let hollow = feature(
        &mut bench,
        FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source: BodyRef::from(BodyKey::own(cube)),
            open,
            thickness: Value::literal(2.0),
            side: ShellSide::Inward,
        }),
    );
    let mut faults = Vec::new();
    if called(&bench, hollow) != generated {
        faults.push(format!("a shell renamed {generated:?} to {:?}", called(&bench, hollow)));
    }
    let shell_body = BodyRef::from(BodyKey::own(hollow));
    let rename = RenameBody { body: shell_body, name: Name::Given(String::from("Housing")) };
    let _renamed = run(&mut bench, &OpRequest::Timeline(TimelineOp::RenameBody(rename)));
    let edge = {
        let read = bench.session.read();
        let derived = read.derived();
        let key = BodyKey::own(hollow);
        let name = derived.body(key).and_then(|b| b.lines.first()).map(|line| line.name).expect("an edge of the shell");
        Picked { name, seen: derived.seen_place(key, name) }
    };
    let rounded = feature(
        &mut bench,
        FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from: Vec::new(),
            edge_spans: Vec::new(),
            partial: qymcad_doc::FilletPartial::Whole,
            source: shell_body,
            edges: TopoRef::picks(vec![edge]),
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
        }),
    );
    let housing = DisplayName::Given(String::from("Housing"));
    if called(&bench, rounded) != housing {
        faults.push(format!("a rounding renamed \"Housing\" to {:?}", called(&bench, rounded)));
    }
    let other = feature(
        &mut bench,
        primitive(PrimitiveShape::Cylinder { radius: Value::literal(5.0), height: Value::literal(10.0) }),
    );
    let own = called(&bench, other);
    if own == housing || own == generated {
        faults.push(format!("a body standing on nothing took the name {own:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Two boxes of 20 in one part, the second shifted `by` along X, and whether the part is marked for bodies apart.
struct Apart {
    by: f64,
    marked: bool,
}

/// A PART WHOSE BODIES STAND APART IS MARKED YELLOW ON ITS BODY ROWS: two boxes of 20 made bodies of their own in one
/// part, the second 50 along X, stand apart: each body row of the part says so; shifted 20 the two touch along a face
/// and nothing is said. Reported behaviour: a part of separate bodies looked like a part of one.
#[test]
fn a_part_whose_bodies_stand_apart_is_marked_on_its_body_rows() {
    let mut faults = Vec::new();
    for row in [Apart { by: 50.0, marked: true }, Apart { by: 20.0, marked: false }] {
        let mut bench = bench(&format!("bodies-apart-{}", row.by));
        let block = || PrimitiveShape::Box {
            width: Value::literal(20.0),
            depth: Value::literal(20.0),
            height: Value::literal(20.0),
        };
        let _first = feature(&mut bench, primitive(block()));
        let shifted = FeatureKind::Primitive(PrimitiveFeature {
            shape: block(),
            placement: Placement::shift(qymcad_math::Vec3 { x: row.by, y: 0.0, z: 0.0 }),
            combine: Combine::NewBody,
        });
        let _second = feature(&mut bench, shifted);
        let read = bench.session.read();
        let facts = Facts::of(read.derived());
        let input = TreeInput {
            doc: read.doc(),
            numbers: &read.state().evaluation,
            facts: &facts,
            context: bench.part,
            around: qymcad_scene::Neighbours::Hidden,
        };
        let shown = qymcad_tree::rows(&input);
        let bodies: Vec<_> = shown.iter().filter(|r| matches!(r.shows, qymcad_tree::Shows::Body { .. })).collect();
        let marks: Vec<String> = bodies.iter().map(|r| format!("{:?}", qymcad_tree::look(&input, r).mark)).collect();
        let said = marks.iter().filter(|m| m.contains("tree-part-bodies-apart")).count();
        let wanted = if row.marked { bodies.len() } else { 0 };
        if bodies.len() != 2 || said != wanted {
            faults.push(format!("shifted {}: {} body rows, marks {marks:?}", row.by, bodies.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
