//! The document check: a sound document has no fault, and each way of breaking one gives exactly its fault.
//!
//! Every row takes a sound document (or one holding only its root), breaks it in one step the way the row names, and
//! reads what the check finds: in a debug build the history refuses the step with the faults it would leave, in a
//! release build the step lands and the head is checked. Either way the codes found must be exactly the row's.
//! Also here: the world placement of nested components, the dependents of a sketch, and a copy of a part.

use std::collections::BTreeSet;

use qymcad_doc::*;
use qymcad_kernel_port::{NameSource, NewName};
use qymcad_math::{Angle, Placement, Point2, Point3, Rgb, Rotation3, Unit3, Vec3};
use qymcad_phrase::{Key, Phrase, key};
use qymcad_value::Ident;

#[path = "audit/fixture.rs"]
mod fixture;
#[path = "audit/rows.rs"]
mod rows;
#[path = "audit/since.rs"]
mod since;
#[path = "common/wide.rs"]
mod wide;

use fixture::{Calm, Ids, bare, id, sound, step_name};
use rows::{Act, ROWS, name_unknown};
use wide::Wide;

/// The faults a step leaves: those the history refused it with, or those of the head it landed on.
fn faults_of(history: &mut History, act: &mut dyn FnMut(&mut Edit<'_>)) -> Vec<Fault> {
    let run = history.run(step_name(), &Calm, &mut |edit| {
        act(edit);
        Ok(())
    });
    match run {
        Err(Refusal { cause: RefusalCode::Broken { faults }, at: _ }) => faults,
        Err(other) => panic!("the step was refused before the check: {other:?}"),
        Ok(_) => history.head().doc.audit(),
    }
}

/// Codes the document's check does not give: they are found by the check of the derived table of names
/// ([`NameTable::audit`]), and the table refuses a misfiled name and a merge between unknown names when they are
/// filed, so only a name no landing gave reaches its check (see
/// `a_name_no_landing_gave_is_a_fault_of_the_name_table`).
const NOT_REACHED: [FaultCode; 3] = [FaultCode::NameMisfiled, FaultCode::AbsorptionDangling, FaultCode::NameUnknown];

/// The faults the reader finds in a file.
fn load_faults(file: DocumentFile) -> Vec<Fault> {
    match from_file(file, &Wide) {
        Err(LoadError::Broken { faults }) => faults,
        Err(other) => panic!("the file was refused before the check: {other:?}"),
        Ok(_) => Vec::new(),
    }
}

/// The codes of the faults a row's breaking leaves.
fn codes_of(act: Act) -> BTreeSet<FaultCode> {
    let faults = match act {
        Act::Edit(act) => {
            let mut sound = sound();
            let ids: &Ids = &sound.ids;
            faults_of(&mut sound.history, &mut |edit| act(edit, ids))
        }
        Act::File(act) => {
            let sound = sound();
            let mut file = to_file(&sound.history.head().doc, &Producer::default(), sound.history.ids());
            act(&mut file, &sound.ids);
            load_faults(file)
        }
        Act::BareFile(act) => {
            let history = bare();
            let mut file = to_file(&history.head().doc, &Producer::default(), history.ids());
            act(&mut file);
            load_faults(file)
        }
    };
    faults.into_iter().map(|f| f.code).collect()
}

#[test]
fn a_sound_document_has_no_fault() {
    let sound = sound();
    let faults = sound.history.head().doc.audit();
    assert!(faults.is_empty(), "{faults:?}");
}

/// A SKETCH AND A DATUM PLANE ON A FACE MADE AFTER THEM AUDIT CLEAN: written so in a file, the datum plane of the sound
/// document offset from the cap of the extrusion that stands after its node, and the sketch seated on that plane
/// seated on the same cap - neither is a step of the history, so reading what stands after them is no fault. Reported
/// behaviour: the check refused a sketch and a datum on something made after them as an order broken.
#[test]
fn a_sketch_and_a_datum_on_a_face_made_after_them_audit_clean() {
    let act = |file: &mut DocumentFile, ids: &Ids| {
        let body = BodyRef { node: ids.prism, slot: BodySlot::OWN };
        let cap = fixture::picked(NameId::of_face(&fixture::cap_of(ids.prism)));
        let plane = file.planes.get_mut(&ids.plane).expect("GUARD: the datum plane");
        plane.def = PlaneDef::Offset(Box::new(PlaneOffset {
            from: OffsetBase::Face(cap.clone()),
            offset: Value::literal(2.0),
            shift: PlaneShift::default(),
            tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
            body: DatumBody::Of(body),
        }));
        let sketch = file.sketches.get_mut(&ids.second.sketch).expect("GUARD: the sketch on the plane");
        sketch.plane = SketchPlane::Face { body, face: cap };
    };
    let found = codes_of(Act::File(act));
    assert!(found.is_empty(), "the faults found: {found:?}");
}

#[test]
fn a_document_holding_only_its_root_has_no_fault() {
    let history = bare();
    let faults = history.head().doc.audit();
    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn each_way_of_breaking_a_document_gives_exactly_its_fault() {
    let mut wrong = Vec::new();
    for row in ROWS {
        let found = codes_of(row.act);
        if found != BTreeSet::from([row.code]) {
            wrong.push(format!("{:?}: found {found:?}", row.code));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A connector made for one mate, the width mates standing on it, and the codes the check must find.
struct MadeForMate {
    why: &'static str,
    mates: usize,
    want: &'static [FaultCode],
}

/// A width mate whose tab is a connector made for it, `mates` times over the same tab.
fn width_on_made_tab(edit: &mut Edit<'_>, ids: &Ids, mates: usize) {
    let tab = fixture::connector(edit, ids.part_a, ConnectorLife::OfJoint);
    for _ in 0..mates {
        let width = WidthMate { first_wall: ids.connector_a, second_wall: ids.connector_b, tab };
        let mate = MateRec { id: edit.new_id(), name: Name::Given("width".to_owned()), kind: MateKind::Width(width) };
        edit.mates().insert(mate).expect("a fresh mate id");
    }
}

#[test]
fn a_connector_made_for_a_width_mate_is_sound_used_by_it_alone_and_a_fault_used_by_two() {
    let rows = [
        MadeForMate { why: "one width mate on the tab made for it", mates: 1, want: &[] },
        MadeForMate { why: "two width mates on one tab made for one", mates: 2, want: &[FaultCode::OfJointUse] },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut sound = sound();
        let ids: &Ids = &sound.ids;
        let found: BTreeSet<FaultCode> =
            faults_of(&mut sound.history, &mut |edit| width_on_made_tab(edit, ids, row.mates))
                .into_iter()
                .map(|f| f.code)
                .collect();
        if found != row.want.iter().copied().collect() {
            wrong.push(format!("{}: found {found:?}", row.why));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_table_breaks_a_document_with_every_code() {
    let rows: BTreeSet<FaultCode> = ROWS.iter().map(|r| r.code).collect();
    let missing: Vec<FaultCode> =
        FaultCode::ALL.iter().copied().filter(|c| !rows.contains(c) && !NOT_REACHED.contains(c)).collect();
    assert!(missing.is_empty(), "no row breaks a document with {missing:?}");
}

#[test]
fn every_fault_is_said_with_its_own_key() {
    let keys: BTreeSet<Key> = FaultCode::ALL.iter().map(|c| c.key()).collect();
    assert_eq!(keys.len(), FaultCode::ALL.len());
}

/// A point read and the point it should be.
#[derive(Clone, Copy)]
struct Found {
    got: Point3,
    want: Point3,
}

fn near(found: Found) -> bool {
    let Found { got: a, want: b } = found;
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.z - b.z).abs() < 1e-9
}

const ORIGIN: Point3 = Point3 { x: 0.0, y: 0.0, z: 0.0 };

/// The ids of a nested assembly: a turned and shifted subassembly holding a shifted part with a connector.
struct Nest {
    sub: Id<ComponentRec>,
    part: Id<ComponentRec>,
    connector: Id<ConnectorRec>,
}

fn nest(edit: &mut Edit<'_>) -> Nest {
    let root = edit.view().root();
    let up = Vec3 { x: 0.0, y: 0.0, z: 1.0 }.unit().expect("a unit direction");
    let sub = fixture::component(edit, root, ComponentKind::Assembly);
    let part = fixture::component(edit, sub, ComponentKind::Part);
    let rotation = Rotation3::about(up, Angle::degrees(90.0));
    let turned = Placement { rotation, shift: Vec3 { x: 10.0, y: 0.0, z: 0.0 } };
    edit.components().set_placement(sub, turned).expect("the subassembly exists");
    edit.components().set_placement(part, Placement::shift(Vec3 { x: 0.0, y: 5.0, z: 0.0 })).expect("the part exists");
    let connector = fixture::connector(edit, part, ConnectorLife::Standalone);
    Nest { sub, part, connector }
}

/// Placements a solve gave: the subassembly lifted instead of turned.
struct Solved {
    sub: Id<ComponentRec>,
}

impl Placements for Solved {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        if component.id == self.sub { Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 7.0 }) } else { component.placement }
    }
}

#[test]
fn a_nested_item_stands_where_every_placement_up_the_tree_puts_it() {
    let mut history = bare();
    let run = history.run(step_name(), &Calm, &mut |edit| Ok(nest(edit))).expect("the nest is sound");
    let ids = run.applied;
    let doc = &history.head().doc;
    let view = doc.view();
    let at = |item: ItemRef| world_of(&view, item).map(|p| p.point(ORIGIN));
    // The part's origin is 5 along Y in the subassembly; turned 90 deg about Z that is 5 along -X, then 10 along X.
    let expected = Point3 { x: 5.0, y: 0.0, z: 0.0 };
    assert!(at(ItemRef::Record(AnyId::Component(ids.part))).is_ok_and(|p| near(Found { got: p, want: expected })));
    assert!(at(ItemRef::Record(AnyId::Connector(ids.connector))).is_ok_and(|p| near(Found { got: p, want: expected })));
    assert!(at(ItemRef::Record(AnyId::Component(view.root()))).is_ok_and(|p| near(Found { got: p, want: ORIGIN })));
    assert_eq!(at(ItemRef::Record(AnyId::Component(id(999_999)))), Err(Unplaced::Gone));
    let solved = component_world(&view, ids.part, &Solved { sub: ids.sub }).map(|p| p.point(ORIGIN));
    assert!(solved.is_ok_and(|p| near(Found { got: p, want: Point3 { x: 0.0, y: 5.0, z: 7.0 } })));
}

/// THE WORLD PLACEMENT OF A PART IS A WALK UP ITS PARENTS, not over the document: placing every part of a thousand
/// costs what placing every part of a hundred ten times costs. A placement read by a walk over the whole document per
/// part would cost ten times as much again, the ratio near 10; measured as it is, the ratio stands near 1.
const MANY: usize = 1000;
const FEW: usize = 100;
const MOST_RATIO: f64 = 3.0;

/// A document of `count` parts in its root, each `k` mm along X, and its parts.
struct Row {
    history: History,
    parts: Vec<Id<ComponentRec>>,
}

fn row_of(count: usize) -> Row {
    let mut history = bare();
    let run = history.run(step_name(), &Calm, &mut |edit| {
        let root = edit.view().root();
        let mut parts = Vec::with_capacity(count);
        for k in 0..count {
            let part = fixture::component(edit, root, ComponentKind::Part);
            let shift = Vec3 { x: qymcad_value::real(k), y: 0.0, z: 0.0 };
            edit.components().set_placement(part, Placement::shift(shift)).expect("the part exists");
            parts.push(part);
        }
        Ok(parts)
    });
    let parts = run.expect("the parts are a sound document").applied;
    Row { history, parts }
}

/// The time of placing every part of a row some rounds over, the fastest of [`TRIES`], and the sum of their places
/// along X.
struct Placed {
    spent: std::time::Duration,
    reach: f64,
}

/// How many times each placing is timed; the fastest is kept, so a burst of load on the machine during one decides
/// nothing: the two placings are timed in the same run and only their ratio is read.
const TRIES: usize = 5;

fn placed(row: &Row, rounds: usize) -> Placed {
    let view = row.history.head().doc.view();
    let mut reach = 0.0;
    let mut spent = std::time::Duration::MAX;
    for _ in 0..TRIES {
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            reach = row
                .parts
                .iter()
                .map(|&part| component_world(&view, part, &Authored).map_or(f64::NAN, |p| p.point(ORIGIN).x))
                .sum();
        }
        spent = spent.min(started.elapsed());
    }
    Placed { spent, reach }
}

#[test]
fn the_world_placements_of_a_thousand_parts_cost_what_a_hundred_cost_ten_times() {
    let many = row_of(MANY);
    let few = row_of(FEW);
    let Placed { spent: spent_many, reach } = placed(&many, 1);
    let spent_few = placed(&few, MANY / FEW).spent;
    let want = qymcad_value::real(MANY * (MANY - 1) / 2);
    assert!((reach - want).abs() < 1e-6, "the parts stand along X at 0 .. 999, together {reach}, not {want}");
    let ratio = spent_many.as_secs_f64() / spent_few.as_secs_f64().max(f64::MIN_POSITIVE);
    assert!(
        ratio <= MOST_RATIO,
        "placing {MANY} parts took {spent_many:?}, {FEW} ten times {spent_few:?}: {ratio:.1} x"
    );
}

#[test]
fn an_item_of_a_sketch_stands_with_its_sketch_and_a_record_with_no_place_says_so() {
    let sound = sound();
    let view = sound.history.head().doc.view();
    let ids = &sound.ids;
    let at = |id: AnyId| world_of(&view, ItemRef::Record(id));
    let sketch = at(AnyId::Sketch(ids.sketch.sketch));
    assert!(sketch.is_ok(), "{sketch:?}");
    let items = [
        AnyId::SketchPoint(ids.sketch.points[0]),
        AnyId::Entity(ids.sketch.lines[0]),
        AnyId::Contour(ids.sketch.contour),
        AnyId::Constraint(ids.sketch.horizontal),
    ];
    for item in items {
        assert_eq!(at(item), sketch, "{item:?}");
    }
    assert_eq!(
        world_of(&view, ItemRef::Body(BodyRef { node: ids.prism, slot: BodySlot::OWN })),
        at(AnyId::Node(ids.prism))
    );
    let placeless = [
        AnyId::Param(ids.param),
        AnyId::Joint(ids.joint),
        AnyId::Mate(ids.mate),
        AnyId::Relation(ids.relation),
        AnyId::CompPattern(ids.pattern),
        AnyId::ExternalRef(ids.external),
    ];
    for record in placeless {
        assert_eq!(at(record), Err(Unplaced::NoPlace), "{record:?}");
    }
    assert_eq!(at(AnyId::SketchPoint(id(999_999))), Err(Unplaced::Gone));
    assert_eq!(at(AnyId::Joint(id(999_999))), Err(Unplaced::Gone));
}

#[test]
fn the_view_holds_every_record_of_the_document_and_no_other() {
    let sound = sound();
    let view = sound.history.head().doc.view();
    let ids = &sound.ids;
    let held = [
        AnyId::Component(ids.part_a),
        AnyId::Param(ids.param),
        AnyId::Sketch(ids.sketch.sketch),
        AnyId::SketchPoint(ids.sketch.points[0]),
        AnyId::Entity(ids.sketch.lines[0]),
        AnyId::Contour(ids.second.contour),
        AnyId::Constraint(ids.sketch.horizontal),
        AnyId::Plane(ids.plane),
        AnyId::Node(ids.prism),
        AnyId::Connector(ids.connector_a),
        AnyId::Joint(ids.joint),
        AnyId::Relation(ids.relation),
        AnyId::Mate(ids.mate),
        AnyId::CompPattern(ids.pattern),
        AnyId::ExternalRef(ids.external),
    ];
    for record in held {
        assert!(view.holds(record), "{record:?}");
    }
    assert_eq!(view.sketch_of(AnyId::SketchPoint(ids.second.points[0])), Some(ids.second.sketch));
    assert_eq!(view.sketch_of(AnyId::Sketch(ids.sketch.sketch)), None);
    for missing in [AnyId::SketchPoint(id(999_999)), AnyId::Joint(id(999_999)), AnyId::Node(id(999_999))] {
        assert!(!view.holds(missing), "{missing:?}");
    }
}

#[test]
fn the_dependents_of_a_sketch_are_the_records_reading_what_it_holds() {
    let sound = sound();
    let doc = &sound.history.head().doc;
    let ids = &sound.ids;
    let index = DependencyIndex::of(doc.view(), NameLinks::Table(&sound.names));
    let of_sketch = index.dependents_of(AnyId::Sketch(ids.sketch.sketch));
    assert!(of_sketch.contains(&AnyId::Node(ids.prism)), "{of_sketch:?}");
    assert!(!of_sketch.iter().any(|d| matches!(d, AnyId::Contour(_) | AnyId::Entity(_))), "{of_sketch:?}");
    let of_prism = index.dependents_of(AnyId::Node(ids.prism));
    assert!(of_prism.contains(&AnyId::ExternalRef(ids.external)), "{of_prism:?}");
}

#[test]
fn a_copied_part_reads_its_own_faces_and_the_document_stays_sound() {
    let mut sound = sound();
    let ids = &sound.ids;
    let part = ids.part_a;
    let root = ids.root;
    let names = &sound.names;
    let copy = sound
        .history
        .run(step_name(), &Calm, &mut |edit| {
            let piece = clone_subtree(&edit.view(), part, names, &edit.base().evaluation)?;
            graft(edit, piece, root, Origin::ThisDocument).map(|grafted| grafted.root)
        })
        .expect("a copy of a part is sound")
        .applied;
    let doc = &sound.history.head().doc;
    let faults = doc.audit();
    assert!(faults.is_empty(), "the copy is sound: {faults:?}");
    let view = doc.view();
    let pushes: Vec<&PushFaceFeature> = view
        .timeline()
        .in_order()
        .filter(|n| n.part == copy)
        .filter_map(|n| if let FeatureKind::PushFace(push) = &n.kind { Some(push) } else { None })
        .collect();
    let [push] = pushes.as_slice() else { panic!("the copy holds one push of a face, found {}", pushes.len()) };
    assert_ne!(push.source.node, ids.prism, "the copy reads its own prism");
    let TopoQuery::Pick(one) = &push.face.query else { panic!("the copy picks one face") };
    assert_ne!(one.name, ids.face, "the copy reads its own face");
    assert_eq!(
        one.name,
        NameId::of_face(&fixture::cap_of(push.source.node)),
        "the name is hashed with the copy's node"
    );
}

#[test]
fn a_subproject_holds_the_part_under_a_root_of_its_own() {
    let sound = sound();
    let sub = subproject_of(sound.history.head(), sound.ids.part_a, &sound.names, &Wide)
        .expect("a part makes a subproject")
        .doc;
    assert!(sub.audit().is_empty(), "{:?}", sub.audit());
    let inner = sub.view();
    let parts: Vec<&ComponentRec> = inner.components().children(inner.root()).collect();
    assert_eq!(parts.len(), 1);
    assert_eq!(inner.sketches().len(), 2);
}

#[test]
fn the_root_is_not_copied() {
    let sound = sound();
    let head = sound.history.head();
    let refused = clone_subtree(&head.view(), sound.ids.root, &sound.names, &head.evaluation).map(|g| g.root());
    assert!(matches!(refused, Err(Refusal { cause: RefusalCode::Structure(StructureRefusal::Root), at: _ })));
}

#[test]
fn a_name_no_landing_gave_is_a_fault_of_the_name_table() {
    let mut sound = sound();
    let doc = &sound.history.head().doc;
    let sound_faults = sound.names.audit(doc);
    assert!(sound_faults.is_empty(), "{sound_faults:?}");
    let ids = &sound.ids;
    sound
        .history
        .run(step_name(), &Calm, &mut |edit| {
            name_unknown(edit, ids);
            Ok(())
        })
        .expect("an unknown name is no fault of the document");
    let codes: BTreeSet<FaultCode> = sound.names.audit(&sound.history.head().doc).into_iter().map(|f| f.code).collect();
    assert_eq!(codes, BTreeSet::from([FaultCode::NameUnknown]));
}
