//! Every record lists exactly the ids and names it holds, and a remap moves exactly those.
//!
//! Each case builds one shape of one record with a distinct id in every id field and a distinct name in every name
//! field, remembering which it handed out; `refs()` must list exactly those. Then every listed id and name is taken
//! through a map to another number, and the record's list must be the mapped one: a field the walk forgets is caught
//! by either half.

use std::collections::BTreeSet;

use qymcad_curve2::thread::{Hand, ThreadSide, ThreadStandard};
use qymcad_doc::*;
use qymcad_kernel_port::{EndFaces, FacePair};
use qymcad_math::{Angle, Length, Placement, Point2, Point3, Unit3, Vec2, Vec3};
use qymcad_value::Ident;

#[path = "records/nodes.rs"]
mod nodes;
#[path = "records/others.rs"]
mod others;
#[path = "records/sketch.rs"]
mod sketch;

use nodes::{copy_node_cases, node_cases};
use others::other_cases;
use sketch::{constraint_cases, sketch_cases};

/// Where the mapped ids and names start: past every number a case hands out.
const SHIFT: u64 = 1_000_000;

/// An id of any kind from its number, as a file gives it.
fn id<T>(raw: u64) -> Id<T> {
    ron::from_str(&raw.to_string()).expect("an id reads from a number")
}

/// Hands out distinct ids and names and remembers the references among them.
struct Make {
    next: u64,
    ids: Vec<AnyId>,
    names: Vec<NameId>,
}

impl Make {
    fn own<T>(&mut self) -> Id<T> {
        self.next += 1;
        id(self.next)
    }

    fn r<T: Record>(&mut self) -> Id<T> {
        let made = self.own::<T>();
        self.ids.push(T::any(made));
        made
    }

    fn body(&mut self) -> BodyRef {
        BodyRef { node: self.r(), slot: BodySlot::OWN }
    }

    fn name(&mut self) -> NameId {
        self.next += 1;
        let made = NameId::from_bits(self.next);
        self.names.push(made);
        made
    }

    fn face(&mut self) -> TopoRef {
        let name = self.name();
        TopoRef::one(Picked { name, seen: None })
    }

    fn line(&mut self) -> LinePoints {
        LinePoints { start: self.r(), end: self.r() }
    }

    fn arc(&mut self) -> ArcPoints {
        ArcPoints { centre: self.r(), start: self.r(), end: self.r(), turning: Turning::Clockwise }
    }

    fn ellipse(&mut self) -> EllipseFrame {
        EllipseFrame { centre: self.r(), major: self.r(), minor: self.r() }
    }

    fn span(&mut self) -> EllipseSpan {
        EllipseSpan { from: self.r(), to: self.r(), turning: Turning::CounterClockwise }
    }
}

fn v() -> Value {
    Value::literal(1.0)
}

fn xyz() -> XyzValues {
    XyzValues { x: v(), y: v(), z: v() }
}

fn up() -> Unit3 {
    Vec3 { x: 0.0, y: 0.0, z: 1.0 }.unit().expect("a unit direction")
}

fn named() -> Name {
    Name::Given("item".to_owned())
}

/// A record of any type, as the table holds it.
trait Sample {
    fn listed(&self) -> RefSet;
    fn moved(&self, ids: &IdMap, names: &TopoMap) -> RefSet;
}

impl<T: Record> Sample for T {
    fn listed(&self) -> RefSet {
        let mut out = RefSet::new();
        self.refs(&mut out);
        out
    }

    fn moved(&self, ids: &IdMap, names: &TopoMap) -> RefSet {
        let mut copy = self.clone();
        copy.remap(ids);
        copy.rename_topology(names);
        copy.listed()
    }
}

struct Case {
    what: String,
    sample: Box<dyn Sample>,
    ids: Vec<AnyId>,
    names: Vec<NameId>,
    code: Option<FeatureCode>,
    /// The operation of a node case, for the walk of an operation alone.
    kind: Option<FeatureKind>,
}

fn case<T: Record + 'static>(what: &str, build: impl FnOnce(&mut Make) -> T) -> Case {
    let mut make = Make { next: 100, ids: Vec::new(), names: Vec::new() };
    let sample = build(&mut make);
    Case { what: what.to_owned(), sample: Box::new(sample), ids: make.ids, names: make.names, code: None, kind: None }
}

fn node_case(what: &str, kind: impl FnOnce(&mut Make) -> FeatureKind) -> Case {
    let mut held = None;
    let mut made = case(what, |m| {
        let id = m.own();
        let part = m.r();
        let kind = kind(m);
        held = Some(kind.clone());
        Node { id, name: named(), kind, part, state: NodeState::Active, dropped: Vec::new() }
    });
    made.code = held.as_ref().map(FeatureKind::code);
    made.kind = held;
    made
}

macro_rules! kinds {
    ($($k:ident),*) => {
        fn shifted(any: AnyId) -> AnyId {
            match any {
                $(AnyId::$k(i) => AnyId::$k(id(i.raw() + SHIFT)),)*
            }
        }

        fn map_to_shifted(map: &mut IdMap, any: AnyId) {
            match any {
                $(AnyId::$k(i) => map.insert(IdMove { from: i, to: id(i.raw() + SHIFT) }),)*
            }
        }
    };
}

kinds!(
    Param,
    Sketch,
    SketchPoint,
    Entity,
    Constraint,
    Figure,
    Pattern,
    Text,
    Note,
    Projection,
    Offset,
    Contour,
    Node,
    Plane,
    Point,
    Axis,
    Component,
    Connector,
    Joint,
    Mate,
    Relation,
    CompPattern,
    ExternalRef,
    Source,
    FreeContour
);

fn sorted<T: Ord + Clone>(list: &[T]) -> Vec<T> {
    let mut out = list.to_vec();
    out.sort();
    out
}

fn every_case() -> Vec<Case> {
    let mut all = sketch_cases();
    all.extend(constraint_cases());
    all.extend(node_cases());
    all.extend(copy_node_cases());
    all.extend(other_cases());
    all
}

#[test]
fn every_record_lists_exactly_the_ids_and_names_it_holds() {
    let mut wrong = Vec::new();
    for row in every_case() {
        let listed = row.sample.listed();
        let ids: Vec<AnyId> = listed.ids().collect();
        if sorted(&ids) != sorted(&row.ids) {
            wrong.push(format!("{}: ids {:?}, expected {:?}", row.what, sorted(&ids), sorted(&row.ids)));
        }
        if sorted(listed.names()) != sorted(&row.names) {
            wrong.push(format!("{}: names {:?}, expected {:?}", row.what, listed.names(), row.names));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_references_of_an_operation_alone_are_those_of_its_node_less_the_part() {
    let mut wrong = Vec::new();
    for row in every_case() {
        let Some(kind) = &row.kind else { continue };
        let refs = kind.refs();
        let ids: Vec<AnyId> = refs.ids().collect();
        // The part a node belongs to is the first reference its case made.
        let without_part: Vec<AnyId> = row.ids.iter().skip(1).copied().collect();
        if sorted(&ids) != sorted(&without_part) || sorted(refs.names()) != sorted(&row.names) {
            wrong.push(format!("{}: listed {ids:?}, made {without_part:?}", row.what));
        }
    }
    assert!(wrong.is_empty(), "operations whose walk alone differs from their node's: {wrong:#?}");
}

#[test]
fn a_remap_moves_every_listed_id_and_name_and_nothing_else() {
    let mut wrong = Vec::new();
    for row in every_case() {
        let mut ids = IdMap::default();
        for held in &row.ids {
            map_to_shifted(&mut ids, *held);
        }
        let mut names = TopoMap::default();
        for held in &row.names {
            names.insert(NameMove { from: *held, to: NameId::from_bits(held.bits() + SHIFT) });
        }
        let moved = row.sample.moved(&ids, &names);
        let expected_ids: Vec<AnyId> = row.ids.iter().map(|i| shifted(*i)).collect();
        let moved_ids: Vec<AnyId> = moved.ids().collect();
        if sorted(&moved_ids) != sorted(&expected_ids) {
            let found = sorted(&moved_ids);
            let expected = sorted(&expected_ids);
            wrong.push(format!("{}: moved ids {found:?}, expected {expected:?}", row.what));
        }
        let expected_names: Vec<NameId> = row.names.iter().map(|n| NameId::from_bits(n.bits() + SHIFT)).collect();
        if sorted(moved.names()) != sorted(&expected_names) {
            wrong.push(format!("{}: moved names {:?}, expected {:?}", row.what, moved.names(), expected_names));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_table_builds_a_node_of_every_feature_kind() {
    let built: BTreeSet<FeatureCode> = every_case().iter().filter_map(|c| c.code).collect();
    let missing: Vec<FeatureCode> = FeatureCode::ALL.iter().copied().filter(|c| !built.contains(c)).collect();
    assert!(missing.is_empty(), "no row builds a node of {missing:?}");
}

#[test]
fn a_store_made_of_records_keeps_each_under_its_own_id() {
    let points: Store<SketchPointRec> =
        [5, 9, 7].into_iter().map(|raw| SketchPointRec::drawn(id(raw), Point2::default())).collect();
    let ids: Vec<u64> = points.ids().map(Id::raw).collect();
    let own: Vec<u64> = points.iter().map(|p| p.id.raw()).collect();
    assert_eq!(ids, vec![5, 7, 9]);
    assert_eq!(own, ids);
}

/// One place of a sketch in its plane and the shift that says it.
struct InPlane {
    at: Point2,
    degrees: f64,
    plainest: FrameShift,
}

/// THE PLACE OF A SKETCH IN ITS PLANE IS SAID BY THE PLAINEST SHIFT: none at the plane's own origin unturned, a shift
/// alone unturned, a shift and a turn turned - and a shift said gives back where it stands and how it is turned.
#[test]
fn the_place_of_a_sketch_in_its_plane_is_said_by_the_plainest_shift() {
    let at = Point2 { x: 3.0, y: -2.0 };
    let turn = Angle::degrees(30.0);
    let rows = [
        InPlane { at: Point2::ORIGIN, degrees: 0.0, plainest: FrameShift::Projected },
        InPlane { at, degrees: 0.0, plainest: FrameShift::Shifted(at) },
        InPlane { at, degrees: 30.0, plainest: FrameShift::Turned { at, turn } },
        InPlane { at: Point2::ORIGIN, degrees: 30.0, plainest: FrameShift::Turned { at: Point2::ORIGIN, turn } },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let said = FrameShift::of(row.at, Angle::degrees(row.degrees));
        let back = (said.at().distance(row.at) < 1e-12) && (said.turn().to_degrees() - row.degrees).abs() < 1e-12;
        if said != row.plainest || !back {
            wrong.push(format!("{:?} turned {}: {said:?}", row.at, row.degrees));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
