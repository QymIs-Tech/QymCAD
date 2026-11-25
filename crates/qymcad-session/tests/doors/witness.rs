//! A face a reference names, moved by an edit and then lost by name, is found by place where it stood the last time a
//! rebuild found it by name, as the released program refreshed the place kept beside a face reference on every rebuild
//! that resolved it and kept that place in its file.

use qymcad_doc::{
    BodyRef, Combine, Extent, FeatureKind, Id, NameId, Node, NodePlace, Picked, PrismFeature, ShellFeature, ShellSide,
    SketchRec, Target, TopoRef, UndoOutcome, Value,
};
use qymcad_ops::{ChangeFeature, FeatureOp, NewFeature, OpRequest};
use qymcad_rebuild::{BodyKey, NodeNote, NodeOutcome};
use qymcad_session::{FileOutcome, FileRequest, NewKind};

use crate::bench::Bench;

/// A block of 20 x 20 x 10 extruded from the first of two squares drawn in one place, and a shell opened at its top.
struct Opened {
    /// The second square's sketch.
    second: Id<SketchRec>,
    /// The extrusion.
    prism: Id<Node>,
    /// The shell.
    shell: Id<Node>,
    /// The name of the top the shell opens, as picked.
    top: NameId,
}

/// The block and its shell, the top picked where it stands, 10 mm up; then the block made 20 tall: its top keeps its
/// name, so the rebuild finds it by name 20 mm up.
fn opened_then_taller(bench: &mut Bench) -> Opened {
    let first = bench.sketch();
    bench.square(first, 10.0);
    let second = bench.sketch();
    bench.square(second, 10.0);
    let prism = bench.extrude(first, 10.0);
    bench.settle();
    let key = BodyKey::own(prism);
    let top = bench.top_face(key);
    let seen = bench.session.read().derived().seen_place(key, top);
    let spec = FeatureKind::Shell(ShellFeature {
        reach: qymcad_doc::EdgeReach::PickedOnly,
        source: BodyRef { node: key.node, slot: key.slot },
        open: TopoRef::picks(vec![Picked { name: top, seen }]),
        thickness: Value::literal(1.0),
        side: ShellSide::Inward,
    });
    let part = bench.part();
    let made =
        bench.run(&OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part, place: NodePlace::AtBar }))));
    let shell = qymcad_doc::first_node(&made).expect("a shell");
    bench.settle();
    bench.height(prism, 20.0);
    bench.settle();
    assert_eq!(bench.top_face(key), top, "the taller top keeps its name");
    Opened { second, prism, shell, top }
}

/// The block extruded from the second square, 20 tall: the same block, its top named after the other square.
fn extruded_from_the_second(bench: &mut Bench, opened: &Opened) {
    let profiles = bench.session.read().doc().sketch(opened.second).map(|s| s.contours.ids().collect());
    let spec = FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles: profiles.expect("the second sketch"),
        extent: Extent::Length { value: Value::literal(20.0) },
        combine: Combine::Add(Target::PartBody),
    });
    let change = ChangeFeature { node: opened.prism, spec };
    let _changed = bench.run(&OpRequest::Feature(FeatureOp::Change(Box::new(change))));
    bench.settle();
    assert_ne!(bench.top_face(BodyKey::own(opened.prism)), opened.top, "the top is named after the other square");
}

/// How the shell stands.
#[derive(Debug, PartialEq)]
enum ShellStands {
    /// Refused.
    Red,
    /// Built, its open face found by its name.
    ByName,
    /// Built, its open face told found by place.
    ByPlace,
}

/// How the shell of `opened` stands now.
fn shell_stands(bench: &Bench, opened: &Opened) -> ShellStands {
    let read = bench.session.read();
    let derived = read.derived().node(opened.shell).expect("the shell derived");
    let by_place = derived.notes.iter().any(|n| matches!(n, NodeNote::FoundByPlace { was, .. } if *was == opened.top));
    match (&derived.outcome, by_place) {
        (NodeOutcome::Built, true) => ShellStands::ByPlace,
        (NodeOutcome::Built, false) => ShellStands::ByName,
        _ => ShellStands::Red,
    }
}

/// A BLOCK OPENED AT ITS TOP BY A SHELL, MADE TALLER, THEN EXTRUDED FROM ANOTHER SQUARE IN THE SAME PLACE: the taller
/// top keeps its name, so the rebuild finds it by name and keeps where it stands; extruded from another square, the
/// top is named after that square and the shell's pick is lost by name. It is found by place where the top stood the
/// last time it was found, 20 mm up, the step told in yellow; where the pick saw it, 10 mm up, no face stands. Measured
/// before: the shell went red, its open face lost.
#[test]
fn a_face_moved_then_renamed_is_found_where_it_stood_when_last_found_by_name() {
    let mut bench = Bench::new("witness");
    let opened = opened_then_taller(&mut bench);
    extruded_from_the_second(&mut bench, &opened);
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByPlace);
}

/// THE PLACE A FACE STOOD WHEN LAST FOUND BY NAME SURVIVES SAVING AND OPENING THE FILE: the block opened at its top and
/// made taller is saved, another document is started, the file is opened again, and the block is extruded from the
/// other square: the shell finds its open face 20 mm up, where it stood when last found, not 10 mm up, where it was
/// picked. Undone, the block is extruded from the first square again: the top wears its name, the shell finds it by
/// that name, and nothing is told found by place. Measured before: after opening the file the shell went red, its open
/// face lost where the pick saw it.
#[test]
fn the_place_a_face_last_stood_survives_saving_and_opening_and_undo_finds_it_by_name() {
    let mut bench = Bench::new("witness-saved");
    let opened = opened_then_taller(&mut bench);
    let saved = bench.folder().join("witness.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)));
    bench.settle();
    extruded_from_the_second(&mut bench, &opened);
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByPlace, "after opening the file");
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }), "the change undone");
    bench.settle();
    assert_eq!(bench.top_face(BodyKey::own(opened.prism)), opened.top, "undone, the top wears its name again");
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByName, "after undo");
}

/// The outline of the plate a row draws.
#[derive(Clone, Copy, Debug)]
enum Outline {
    /// An L: (0, 0) (30, 0) (30, 10) (12, 10) (12, 20) (0, 20).
    L,
    /// A rectangle 30 x 10.
    Rectangle,
}

/// What its right side, x = 30 from y = 0 to 10, is drawn again as.
#[derive(Clone, Copy, Debug)]
enum Redrawn {
    /// An arc through (33, 5): the wall a cylinder standing out of x = 30.
    Arc,
    /// A line in the same place.
    Line,
}

/// A row of the table of the wall lost by name: the plate, the side redrawn, and how the shell finds its wall.
struct Lost {
    outline: Outline,
    redrawn: Redrawn,
    found: Wall,
}

/// How the shell stands toward the wall it opens after the side is redrawn.
#[derive(Debug, PartialEq)]
enum Wall {
    /// Built, the wall found by this step as the face looking along +X now.
    Found(qymcad_rebuild::FoundBy),
    /// Built, the wall found by this step as another face.
    FoundElsewhere(qymcad_rebuild::FoundBy),
    /// Built with no find of the wall told: the opening dropped quietly.
    BuiltLost,
    /// Red, its open face lost: no guess.
    Red,
}

/// The corners of `outline`, in their order round it.
fn corners_of(outline: Outline) -> Vec<qymcad_math::Point2> {
    let p = |x: f64, y: f64| qymcad_math::Point2 { x, y };
    match outline {
        Outline::L => vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 10.0), p(12.0, 10.0), p(12.0, 20.0), p(0.0, 20.0)],
        Outline::Rectangle => vec![p(0.0, 0.0), p(30.0, 0.0), p(30.0, 10.0), p(0.0, 10.0)],
    }
}

/// The row run: the plate of its outline pushed 10 up, a shell 1 inward opening its right wall x = 30 picked where it
/// stands, the right side deleted and drawn again as the row says, with no rebuild between; how the shell finds the
/// wall now, and whether it stands built.
fn lost_wall(outline: Outline, redrawn: Redrawn) -> Wall {
    use qymcad_math::{Point2, Vec3};
    use qymcad_ops::{ArcBy, LineBy, Shape, SketchItems, Spot};
    let mut bench = Bench::new(&format!("witness-neighbours-{outline:?}-{redrawn:?}"));
    let sketch = bench.sketch();
    let mut ring = corners_of(outline);
    ring.extend(ring.first().copied());
    for side in ring.windows(2) {
        let [from, to] = side else { continue };
        let _line = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(*from), to: Spot::At(*to) }));
    }
    let plate = bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let key = BodyKey::own(plate);
    let wall = bench.face_towards(plate, Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    let seen = bench.session.read().derived().seen_place(key, wall);
    assert!(seen.is_some_and(|seen| (seen.at.x - 30.0).abs() < 1e-6), "GUARD: the wall picked stands at x = 30");
    let spec = FeatureKind::Shell(ShellFeature {
        reach: qymcad_doc::EdgeReach::PickedOnly,
        source: BodyRef { node: key.node, slot: key.slot },
        open: TopoRef::picks(vec![Picked { name: wall, seen }]),
        thickness: Value::literal(1.0),
        side: ShellSide::Inward,
    });
    let part = bench.part();
    let made =
        bench.run(&OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part, place: NodePlace::AtBar }))));
    let shell = qymcad_doc::first_node(&made).expect("a shell");
    bench.settle();
    let held = bench.sketch_held(sketch);
    // each line drawn to a spot keeps ends of its own: the right side is the line whose ends stand at its corners
    let stands = |point, at: Point2| held.points.get(point).is_some_and(|p| p.at.distance(at) < 1e-6);
    let low_at = Point2 { x: 30.0, y: 0.0 };
    let high_at = Point2 { x: 30.0, y: 10.0 };
    let side = held
        .entities
        .iter()
        .find(|e| {
            matches!(e.kind, qymcad_doc::EntityKind::Line(l)
                if (stands(l.start, low_at) && stands(l.end, high_at))
                    || (stands(l.start, high_at) && stands(l.end, low_at)))
        })
        .map(|e| e.id)
        .expect("the right side");
    let request = crate::bench::delete_items(sketch, SketchItems { entities: vec![side], ..SketchItems::default() });
    let _deleted = bench.run(&request);
    // the side took its own ends with it: the new one is drawn on the ends of the sides beside it
    let left = bench.sketch_held(sketch);
    let at = |p: Point2| crate::bench::point_at(&left, p).expect("a corner of a side beside");
    let low = at(low_at);
    let high = at(high_at);
    let shape = match redrawn {
        Redrawn::Arc => Shape::Arc(ArcBy::ThreePoints {
            start: Spot::On(low),
            through: Point2 { x: 33.0, y: 5.0 },
            end: Spot::On(high),
        }),
        Redrawn::Line => Shape::Line(LineBy { from: Spot::On(low), to: Spot::On(high) }),
    };
    let _drawn = bench.draw(sketch, shape);
    bench.settle();
    let read = bench.session.read();
    let derived = read.derived().node(shell).expect("the shell derived");
    if derived.outcome != NodeOutcome::Built {
        return Wall::Red;
    }
    let Some(found) = derived.resolved.iter().find(|found| found.was == wall) else { return Wall::BuiltLost };
    let by = found.by;
    let now = found.now;
    if now == bench.face_towards(plate, Vec3 { x: 1.0, y: 0.0, z: 0.0 }) {
        Wall::Found(by)
    } else {
        Wall::FoundElsewhere(by)
    }
}

/// A WALL LOST BY NAME AND BY PLACE IS FOUND BY ITS NEIGHBOURS: an L plate opened at its right wall by a shell, the
/// right side drawn again as an arc - the wall a cylinder of another name, standing out of the plane it was picked on -
/// is found as the one face that shares edges with all four faces the wall shared edges with (the top, the bottom and
/// the walls y = 0 and y = 10), the left walls sharing three; on a rectangle the wall facing it shares the same four,
/// and with no one face the most alike the shell goes red rather than open a guess; the side drawn again as a line in
/// its place is found by place, a step before the neighbours.
#[test]
fn a_wall_lost_by_name_and_by_place_is_found_by_its_neighbours_and_no_tie_is_guessed() {
    use qymcad_rebuild::FoundBy;
    let rows = [
        Lost { outline: Outline::L, redrawn: Redrawn::Arc, found: Wall::Found(FoundBy::Neighbours) },
        Lost { outline: Outline::Rectangle, redrawn: Redrawn::Arc, found: Wall::Red },
        Lost { outline: Outline::L, redrawn: Redrawn::Line, found: Wall::Found(FoundBy::Place) },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let got = lost_wall(row.outline, row.redrawn);
        if got != row.found {
            faults.push(format!("{:?} {:?}: {got:?}, not {:?}", row.outline, row.redrawn, row.found));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
