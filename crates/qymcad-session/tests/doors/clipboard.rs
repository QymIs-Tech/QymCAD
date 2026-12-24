//! COPY, CUT AND PASTE OF SKETCH GEOMETRY: a copy changes nothing and is pasted again and again, each paste one step
//! with its base point at the place given; it goes into another sketch too; a cut pasted takes its originals out and
//! lays them where the paste is. A sketch copied into another part is a sketch of that part, the original staying;
//! cut and pasted it moves there; one on a datum plane of its part copied into another lands on XY of that one
//! and a new sketch of a part asked on a datum plane of another is refused in words.

use qymcad_doc::{EntityRec, Id, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{ClipHow, ClipRequest, GeomPick};
use qymcad_phrase::{Phrase, key};
use qymcad_session::ClipOutcome;

use crate::bench::Bench;

/// Half the side of the square copied: a square of 20 about the origin, its lower left corner at (-10, -10).
const HALF: f64 = 10.0;

/// The curves of `sketch`, by id.
fn curves(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Id<EntityRec>> {
    bench.session.read().doc().sketch(sketch).map(|s| s.entities.ids().collect()).unwrap_or_default()
}

/// Whether a point of `sketch` stands at `at`, within a millionth of a millimetre.
fn point_at(bench: &Bench, sketch: Id<SketchRec>, at: Point2) -> bool {
    let read = bench.session.read();
    let near = |p: &qymcad_doc::SketchPointRec| (p.at - at).length() < 1e-6;
    read.doc().sketch(sketch).is_some_and(|s| s.points.iter().any(near))
}

/// The geometry of the clipboard pasted into `into` with its base point at `at`, as one step.
fn paste(bench: &mut Bench, into: Id<SketchRec>, at: Point2) {
    let request = bench.session.read().clipboard().and_then(|clip| clip.paste_geometry(into, at));
    let _pasted = bench.run(&request.expect("a paste of the geometry held"));
}

/// The square of `sketch` taken into the clipboard `how`, its base point the lower left corner.
fn take(bench: &mut Bench, sketch: Id<SketchRec>, how: ClipHow) -> ClipOutcome {
    let pick = GeomPick { sketch, entities: curves(bench, sketch), base: Point2 { x: -HALF, y: -HALF }, how };
    bench.session.clip(ClipRequest::Geometry(pick))
}

/// A COPY FILLS THE CLIPBOARD AND A PASTE PLACES IT AGAIN AND AGAIN: the square copied leaves the document and its
/// curve ids as they were; pasted at (40, 0) and at (80, 0), each paste is one step, adds four curves, and lays the
/// copied base point - the lower left corner - on the place given.
#[test]
fn a_copy_fills_the_clipboard_and_a_paste_places_it_again_and_again() {
    let mut bench = Bench::new("ported-clip-copy");
    let sketch = bench.sketch();
    bench.square(sketch, HALF);
    let ids = curves(&bench, sketch);
    let key = bench.session.read().head().key;
    assert_eq!(take(&mut bench, sketch, ClipHow::Copy), ClipOutcome::Held);
    assert_eq!(bench.session.read().head().key, key, "a copy changes nothing");
    assert_eq!(curves(&bench, sketch), ids, "the curves keep their ids");
    let mut faults = Vec::new();
    for (k, x) in [40.0, 80.0].into_iter().enumerate() {
        let steps = bench.session.read().names().undo.len();
        let at = Point2 { x, y: 0.0 };
        paste(&mut bench, sketch, at);
        let count = curves(&bench, sketch).len();
        if count != 4 * (k + 2) || !point_at(&bench, sketch, at) {
            let corner = point_at(&bench, sketch, at);
            faults.push(format!("paste {} at {at:?}: {count} curves, a corner on the place {corner}", k + 1));
        }
        if bench.session.read().names().undo.len() != steps + 1 {
            faults.push(format!("paste {} is not one step", k + 1));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A COPY IS PASTED INTO ANOTHER SKETCH: the square of the first sketch copied and pasted into a second at (30, 30);
/// the second holds four curves with the corner there, and the first is as it was.
#[test]
fn a_copy_is_pasted_into_another_sketch() {
    let mut bench = Bench::new("ported-clip-other");
    let first = bench.sketch();
    bench.square(first, HALF);
    let ids = curves(&bench, first);
    assert_eq!(take(&mut bench, first, ClipHow::Copy), ClipOutcome::Held);
    let second = bench.sketch();
    let at = Point2 { x: 30.0, y: 30.0 };
    paste(&mut bench, second, at);
    assert_eq!(curves(&bench, second).len(), 4, "the copy in the second sketch");
    assert!(point_at(&bench, second, at), "its corner on the place given");
    assert_eq!(curves(&bench, first), ids, "the first sketch is as it was");
}

/// A CUT PASTED BRINGS THE GEOMETRY WHERE THE PASTE IS: the square cut and pasted at (10, 10) - the sketch holds four
/// curves, none of the original ids, with the corner at (10, 10) and none at (-10, -10).
///
/// The released cut took the curves out at once; the session keeps them until the paste lands and takes them out in the
/// step of the paste (`GeomPick::how`), so the check reads the document after the paste.
#[test]
fn a_cut_pasted_brings_the_geometry_where_the_paste_is() {
    let mut bench = Bench::new("ported-clip-cut");
    let sketch = bench.sketch();
    bench.square(sketch, HALF);
    let ids = curves(&bench, sketch);
    assert_eq!(take(&mut bench, sketch, ClipHow::Move), ClipOutcome::Held);
    let at = Point2 { x: 10.0, y: 10.0 };
    paste(&mut bench, sketch, at);
    let now = curves(&bench, sketch);
    assert_eq!(now.len(), 4, "the cut pasted back: {now:?}");
    assert!(now.iter().all(|id| !ids.contains(id)), "the originals are taken out");
    assert!(point_at(&bench, sketch, at), "the corner on the place given");
    assert!(!point_at(&bench, sketch, Point2 { x: -HALF, y: -HALF }), "nothing stays where it was cut");
}

/// A COPY OF NOTHING IS REFUSED AND THE CLIPBOARD KEEPS WHAT IT HELD: the square copied, then an empty pick copied -
/// refused, and the clipboard still pastes the square.
#[test]
fn a_copy_of_nothing_is_refused_and_the_clipboard_keeps_what_it_held() {
    let mut bench = Bench::new("ported-clip-nothing");
    let sketch = bench.sketch();
    bench.square(sketch, HALF);
    assert_eq!(take(&mut bench, sketch, ClipHow::Copy), ClipOutcome::Held);
    let empty = GeomPick { sketch, entities: Vec::new(), base: Point2::ORIGIN, how: ClipHow::Copy };
    assert!(matches!(bench.session.clip(ClipRequest::Geometry(empty)), ClipOutcome::Refused(_)));
    paste(&mut bench, sketch, Point2 { x: 40.0, y: 0.0 });
    assert_eq!(curves(&bench, sketch).len(), 8, "the square held is pasted");
}

/// The part whose node holds the sketch `sketch`.
fn holder(bench: &Bench, sketch: Id<SketchRec>) -> Option<Id<qymcad_doc::ComponentRec>> {
    bench.doc(|doc| qymcad_doc::node_holding(doc, qymcad_doc::AnyId::Sketch(sketch)).map(|n| n.part))
}

/// The sketch the records `made` hold.
fn sketch_made(made: &[qymcad_doc::AnyId]) -> Option<Id<SketchRec>> {
    made.iter().find_map(|id| if let qymcad_doc::AnyId::Sketch(s) = id { Some(*s) } else { None })
}

/// The sketch the clipboard holds pasted into `into`: what the paste made.
fn paste_sketch(bench: &mut Bench, into: Id<qymcad_doc::ComponentRec>) -> Vec<qymcad_doc::AnyId> {
    let request = {
        let read = bench.session.read();
        let landing = qymcad_ops::SketchLanding { into, onto: None };
        read.clipboard().and_then(|clip| clip.paste_sketch(read.doc(), &landing))
    };
    bench.run(&request.expect("a paste of the sketch held"))
}

#[test]
fn a_sketch_copied_into_another_part_is_its_own_and_one_cut_moves_there() {
    let mut bench = Bench::new("clipboard-sketch-between-parts");
    let first = bench.part();
    let sketch = bench.sketch();
    bench.circle(sketch, crate::bench::Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let second = bench.new_part(qymcad_math::Placement::IDENTITY);
    let mut faults = Vec::new();
    let _copied = bench.session.clip(ClipRequest::Sketch { sketch, how: ClipHow::Copy });
    let made = paste_sketch(&mut bench, second);
    match sketch_made(&made) {
        Some(copy) if copy != sketch && holder(&bench, copy) == Some(second) => {}
        other => faults.push(format!("the copy is {other:?}, held by {:?}", other.and_then(|c| holder(&bench, c)))),
    }
    if holder(&bench, sketch) != Some(first) {
        faults.push(format!("the original is held by {:?}, not the first part", holder(&bench, sketch)));
    }
    let _cut = bench.session.clip(ClipRequest::Sketch { sketch, how: ClipHow::Move });
    let moved = paste_sketch(&mut bench, second);
    let in_second = sketch_made(&moved).filter(|s| holder(&bench, *s) == Some(second));
    let left_first = bench.doc(|doc| {
        doc.sketches()
            .iter()
            .any(|s| qymcad_doc::node_holding(doc, qymcad_doc::AnyId::Sketch(s.id)).is_some_and(|n| n.part == first))
    });
    if in_second.is_none() || left_first {
        faults.push(format!(
            "cut and pasted, the sketch is in the second part {in_second:?}, one left in the first {left_first}"
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_sketch_on_a_datum_plane_of_its_part_copied_into_another_lands_on_xy() {
    use qymcad_doc::{BasePlane, OffsetBase, SketchPlane};

    use crate::bench::{datum, plane_from, plane_made};

    let mut bench = Bench::new("clipboard-sketch-off-its-datum");
    let plane =
        plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 25.0)))).expect("a plane");
    let sketch = bench.sketch_on(qymcad_ops::SketchSeat::Datum(plane));
    bench.circle(sketch, crate::bench::Circle { centre: Point2::ORIGIN, radius: 4.0 });
    let second = bench.new_part(qymcad_math::Placement::IDENTITY);
    let _copied = bench.session.clip(ClipRequest::Sketch { sketch, how: ClipHow::Copy });
    let made = paste_sketch(&mut bench, second);
    let copy = sketch_made(&made).expect("the copy");
    let seat = bench.sketch_held(copy).plane;
    assert_eq!(
        seat,
        SketchPlane::World(BasePlane::Xy),
        "a datum plane of another part was kept as the seat of the copy"
    );
    assert_eq!(holder(&bench, copy), Some(second), "the copy is not the second part's");
    bench.enter(second);
    let asked =
        qymcad_ops::NewSketch { seat: qymcad_ops::SketchSeat::Datum(plane), part: second, origin: Point2::ORIGIN };
    let refused = bench.refused(&qymcad_ops::OpRequest::Sketch(qymcad_ops::SketchOp::Create(asked)));
    assert!(
        format!("{refused:?}").contains("sketch-seat-plane-of-other-part"),
        "a sketch of the second part on a plane of the first is refused as {refused:?}"
    );
}

/// A SKETCH PASTED ONTO A FACE STANDS ON IT, BUILT, WHEREVER THE BAR STANDS: the block's sketch copied with its top
/// face picked as the plane to land on lands on the top and is built while the rollback bar stands above it - a sketch
/// is no step of the history, it is built after what it reads wherever it stands - and again once the bar is at the
/// end. A
/// sketch on XY made after the block, cut and pasted onto the top, moves there in one step: the part keeps as many
/// sketches, that one on the face. Reported behaviour: a copy landed before the face it read, a cut pasted onto a
/// plane was refused, and a copy onto a face below the bar was refused by the order.
#[test]
fn a_sketch_pasted_onto_a_face_stands_on_it_built_wherever_the_bar_stands() {
    use qymcad_doc::{BarAt, BodyRef, SketchPlane};
    use qymcad_ops::{OpRequest, SketchLanding, TimelineOp};
    let mut bench = Bench::new("clipboard-sketch-onto-face");
    let prism = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let sketch = bench.session.read().doc().sketches().ids().next().expect("the block's sketch");
    let key = qymcad_rebuild::BodyKey::own(prism);
    let top = bench.top_face(key);
    let body = BodyRef { node: key.node, slot: key.slot };
    let face = {
        let read = bench.session.read();
        let facts = read.facts();
        qymcad_ops::seen_face(read.doc(), &facts, body, top)
    };
    let landing = SketchLanding { into: bench.part(), onto: Some(SketchPlane::Face { body, face }) };
    let paste = |bench: &Bench, which: Id<SketchRec>, how: ClipHow| {
        let read = bench.session.read();
        let held = read.doc().sketch(which).cloned().expect("the sketch");
        qymcad_ops::sketch_paste_request(read.doc(), &held, how, &landing).expect("a paste request")
    };
    let mut faults = Vec::new();
    let on_face = |bench: &Bench, id: Id<SketchRec>| {
        bench.session.read().doc().sketch(id).is_some_and(|s| matches!(s.plane, SketchPlane::Face { .. }))
    };
    let built = |bench: &mut Bench, id: Id<SketchRec>| {
        bench.settle();
        let node = bench.doc(|doc| qymcad_doc::node_holding(doc, qymcad_doc::AnyId::Sketch(id)).map(|node| node.id));
        node.is_some_and(|node| bench.state(node) == Some(qymcad_rebuild::NodeOutcome::Built))
            && bench.derived().sketch(id).is_some()
    };
    for bar in [BarAt::StartOfEvery, BarAt::EndOfEvery] {
        bench.run(&OpRequest::Timeline(TimelineOp::SetBar(bar)));
        let made = bench.run(&paste(&bench, sketch, ClipHow::Copy));
        let laid = sketch_made(&made).is_some_and(|id| on_face(&bench, id) && built(&mut bench, id));
        if !laid {
            faults.push(format!("the copy onto the top, bar {bar:?}, made {made:?}, not a sketch built on the face"));
        }
    }
    let loose = bench.sketch();
    let before = bench.session.read().doc().sketches().len();
    let cut = bench.outcome(&paste(&bench, loose, ClipHow::Move));
    let after = bench.session.read().doc().sketches().len();
    if !matches!(cut, qymcad_session::OpOutcome::Done { .. }) || after != before || !on_face(&bench, loose) {
        faults.push(format!("the cut onto the top: {cut:?}, sketches {before} -> {after}"));
    }
    assert!(faults.is_empty(), "a sketch pasted onto a face:\n{}", faults.join("\n"));
}

/// The components of the clipboard pasted into the root: the first of them.
fn paste_part(bench: &mut Bench) -> Id<qymcad_doc::ComponentRec> {
    let root = bench.root();
    let request = bench.session.read().clipboard().and_then(|clip| clip.paste_components(root));
    let made = bench.run(&request.expect("a paste of the components held"));
    bench.settle();
    let part = made.iter().find_map(|id| if let qymcad_doc::AnyId::Component(c) = id { Some(*c) } else { None });
    part.expect("the part pasted")
}

/// A part of a block as high as the formula `text`, the only thing in a fresh document.
fn part_as_high_as(bench: &mut Bench, text: &str) -> Id<qymcad_doc::ComponentRec> {
    use qymcad_doc::{FeatureField, FeatureValue, ValueInput, ValueKey};
    let block = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let height = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Distance });
    let _set = bench.set(height, ValueInput::Formula(qymcad_value::Formula::parse(text).expect("a formula")));
    bench.settle();
    bench.part()
}

/// A PART TAKEN IN ONE DOCUMENT AND PASTED INTO ANOTHER COMES WITH ITS VARIABLES AND TOUCHES NOTHING THERE: copied or
/// cut, a block of 400 mm^2 as high as `w * 2`, `w` being 6, stands 12 high where `w` is 50, and the part of that
/// document, which bears the very number of the one taken and its made name, stays, the part pasted named apart. Reported behaviour: the part cut deleted the part of
/// its number in the other document, and the one copied stood by the variables of that document.
#[test]
fn a_part_pasted_into_another_document_brings_its_variables_and_takes_nothing_out() {
    use qymcad_session::{FileOutcome, FileRequest, NewKind};
    let mut faults = Vec::new();
    for how in [ClipHow::Copy, ClipHow::Move] {
        let mut bench = Bench::new("clipboard-between-documents");
        bench.param("w", 6.0);
        let part = part_as_high_as(&mut bench, "w * 2");
        assert!((bench.part_volume(part) - 4800.0).abs() < 1e-6, "GUARD: the block reads its variable");
        let held = bench.session.clip(ClipRequest::Components { components: vec![part], how });
        assert_eq!(held, ClipOutcome::Held);
        let _saved = bench.reopened("taken-from");
        assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
        bench.param("w", 50.0);
        let own = part_as_high_as(&mut bench, "w");
        assert_eq!(own, part, "GUARD: the part of the other document bears the number of the one taken");
        let pasted = paste_part(&mut bench);
        let left = bench.doc(|doc| doc.component(own).is_some());
        let volume = bench.part_volume(pasted);
        let name_of = |id| bench.doc(|doc| doc.component(id).map(|component| component.name.clone()));
        if name_of(pasted) == name_of(own) {
            faults.push(format!("{how:?}: two parts go by {:?}", name_of(own)));
        }
        if !left || (volume - 4800.0).abs() > 1e-6 {
            faults.push(format!("{how:?}: the own part left {left}, the pasted one is {volume} mm^3, wanted 4800"));
        }
        if left && (bench.part_volume(own) - 20_000.0).abs() > 1e-6 {
            faults.push(format!("{how:?}: the own part is {} mm^3, wanted 20000", bench.part_volume(own)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART CUT AND PASTED IN ITS DOCUMENT KEEPS THE NAMES OF ITS OWN VALUES: the height of a block named `high`, a
/// second block of the part twice as high as `high`; the part cut and pasted stands as it stood and the name still
/// leads both. Reported behaviour: the names went with the originals, and what read them was red.
#[test]
fn a_part_cut_and_pasted_keeps_the_names_of_its_values() {
    use qymcad_doc::{FeatureField, FeatureValue, ValueInput, ValueKey};
    use qymcad_ops::{GiveName, OpRequest, ValueOp};
    let mut bench = Bench::new("clipboard-names-of-a-cut");
    let first = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 7.0 });
    let name = qymcad_value::Ident::new("high").expect("a name");
    let key = ValueKey::Feature(FeatureValue { node: first, field: FeatureField::Distance });
    let _named = bench.run(&OpRequest::Value(ValueOp::NameValue(GiveName { key: key.clone(), name: name.clone() })));
    let part = part_as_high_as(&mut bench, "high * 2");
    let before = bench.part_volume(part);
    let held = bench.session.clip(ClipRequest::Components { components: vec![part], how: ClipHow::Move });
    assert_eq!(held, ClipOutcome::Held);
    let moved = paste_part(&mut bench);
    let failed: Vec<_> = bench.failed_nodes().into_iter().map(|node| bench.state(node)).collect();
    assert!(failed.is_empty(), "{failed:?}");
    assert!((bench.part_volume(moved) - before).abs() < 1e-6, "the part moved is another");
    let led = bench.doc(|doc| doc.names().key_of(&name).cloned()).expect("the name is still given");
    assert_ne!(led, key, "the name is of the value taken out");
    let _set = bench.set(led, ValueInput::Literal(14.0));
    bench.settle();
    assert!((bench.part_volume(moved) - 2.0 * before).abs() < 1e-6, "the name does not lead the blocks of the part");
}

/// The numbers and the formulas of the dimensions of `sketch`.
fn dimensions(bench: &Bench, sketch: Id<SketchRec>) -> Vec<qymcad_doc::ValueInput> {
    let read = bench.session.read();
    let held = read.doc().sketch(sketch).expect("the sketch");
    held.constraints.iter().filter_map(|c| c.dimension.as_ref()).map(|d| d.value.input().clone()).collect()
}

/// The radius of the one circle of `sketch` dimensioned by the formula `text`.
fn radius_read(bench: &mut Bench, sketch: Id<SketchRec>, text: &str) {
    use qymcad_doc::{ConstraintKind, DimLabel, DimMode, EntityKind, LabelAlong, LabelStand, RoundSize, ValueInput};
    use qymcad_ops::{AddDimension, HeldSize, OpRequest, SketchOp};
    let held = bench.sketch_held(sketch);
    let centre_of = |e: &EntityRec| if let EntityKind::Circle { centre, .. } = e.kind { Some(centre) } else { None };
    let centre = held.entities.iter().find_map(centre_of);
    let _laid = bench.run(&OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch,
        kind: ConstraintKind::Diameter { centre: centre.expect("a circle"), size: RoundSize::Radius },
        value: ValueInput::Formula(qymcad_value::Formula::parse(text).expect("a formula")),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Refused,
    })));
}

/// A SKETCH AND ITS CURVES PASTED INTO ANOTHER DOCUMENT STAND BY THEMSELVES: a circle of a radius `w`, `w` being 6, on
/// a datum plane, copied whole or by its curve - in a document where `w` is 50 and a plane of the same number stands
/// elsewhere, the copy is 6 by a number of its own, and the sketch lies on XY. A node copied there is no paste.
#[test]
fn a_sketch_pasted_into_another_document_reads_nothing_of_it() {
    use qymcad_doc::{BasePlane, OffsetBase, SketchPlane, ValueInput, ValueKey};
    use qymcad_session::{FileOutcome, FileRequest, NewKind};

    use crate::bench::{Circle, datum, plane_from, plane_made};

    let mut faults = Vec::new();
    for taken in ["the sketch", "its curves", "a node"] {
        let mut bench = Bench::new("clipboard-sketch-between-documents");
        bench.param("w", 6.0);
        let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 25.0)));
        let plane = plane_made(&made).expect("a plane");
        let sketch = bench.sketch_on(qymcad_ops::SketchSeat::Datum(plane));
        bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 6.0 });
        let circle = curves(&bench, sketch)[0];
        radius_read(&mut bench, sketch, "w");
        assert!(matches!(dimensions(&bench, sketch)[..], [ValueInput::Formula(_)]), "GUARD: the radius reads `w`");
        let own = bench.sketch_held(sketch).constraints.iter().find_map(|c| c.dimension.as_ref().map(|_| c.id));
        let own = ValueKey::Dimension(qymcad_doc::DimensionValue { sketch, constraint: own.expect("the radius") });
        let node = bench.doc(|doc| qymcad_doc::node_holding(doc, qymcad_doc::AnyId::Plane(plane)).map(|n| n.id));
        let request = match taken {
            "the sketch" => ClipRequest::Sketch { sketch, how: ClipHow::Copy },
            "its curves" => ClipRequest::Geometry(GeomPick {
                sketch,
                entities: vec![circle],
                base: Point2::ORIGIN,
                how: ClipHow::Copy,
            }),
            _ => ClipRequest::Node(node.expect("the node of the plane")),
        };
        assert_eq!(bench.session.clip(request), ClipOutcome::Held);
        // the original changed after the copy was taken changes nothing of the copy
        let _set = bench.set(own, ValueInput::Literal(20.0));
        let _saved = bench.reopened("taken-from");
        assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
        bench.param("w", 50.0);
        let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Yz), 7.0)));
        assert_eq!(plane_made(&made), Some(plane), "GUARD: the plane there bears the number of the one here");
        let pasted = match taken {
            "the sketch" => {
                let part = bench.part();
                sketch_made(&paste_sketch(&mut bench, part)).expect("the copy")
            }
            "its curves" => {
                let into = bench.sketch();
                paste(&mut bench, into, Point2 { x: 5.0, y: 5.0 });
                into
            }
            _ => {
                if bench.session.read().clipboard().is_some() {
                    faults.push("a node of the document closed is still held".to_owned());
                }
                let words = Phrase::new(key!("clip-let-go-operation"));
                if !bench.session.read().board().history().any(|told| told.notice.phrase == words) {
                    faults.push("the node let go is not said".to_owned());
                }
                continue;
            }
        };
        bench.settle();
        let read = dimensions(&bench, pasted);
        if read != vec![ValueInput::Literal(6.0)] {
            faults.push(format!("{taken}: the dimensions pasted are {read:?}"));
        }
        let lies = bench.sketch_held(pasted).plane;
        if lies != SketchPlane::World(BasePlane::Xy) {
            faults.push(format!("{taken}: it lies on {lies:?}"));
        }
        if !bench.failed_nodes().is_empty() {
            faults.push(format!("{taken}: {:?} failed", bench.failed_nodes()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
