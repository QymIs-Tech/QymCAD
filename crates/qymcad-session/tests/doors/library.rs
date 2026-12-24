//! A part saved into the library and put into another document builds there as it built where it was drawn: its
//! references to faces read the names its own rebuild gives, not only the places they were seen at. Put in twice it is
//! two parts of ids of their own, none shared with the document or each other; put into a part it is refused, a part
//! holding no part; every part shipped in the library, put in, builds as one body.

use std::path::{Path, PathBuf};

use qymcad_doc::{
    AnyId, BodyRef, BodySlot, ComponentKind, ComponentRec, FeatureField, FeatureKind, FeatureValue, Id, Node, Picked,
    TopoRef, ValueInput, ValueKey,
};
use qymcad_io::PartManifest;
use qymcad_library::{CategoryPath, PartPlace};
use qymcad_math::{Point2, Vec3};
use qymcad_ops::{FaceRef, NewParam, NewSketch, OpRequest, SketchOp, SketchSeat, ValueOp};
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileRequest, InsertPartAsk, SavePartAsk};

use crate::bench::Bench;
use crate::tangent::flat_face;

/// The bundle of the first part the library under `home` holds.
fn saved_part(home: &Path) -> Vec<u8> {
    let first = part_files(home).into_iter().next();
    let path = first.unwrap_or_else(|| panic!("no part in the library under {}", home.display()));
    std::fs::read(&path).expect("the part reads")
}

/// The prism nodes of `part`, in timeline order.
fn prisms(bench: &Bench, part: Id<ComponentRec>) -> Vec<Id<Node>> {
    let read = bench.session.read();
    let view = read.doc();
    view.timeline()
        .in_order()
        .filter(|node| node.part == part && matches!(node.kind, FeatureKind::Prism(_)))
        .map(|node| node.id)
        .collect()
}

/// The height of the body of `part`, as derived now.
fn height_of(bench: &Bench, part: Id<ComponentRec>) -> Option<f64> {
    let read = bench.session.read();
    let key = read.derived().part_body(part)?;
    Some(read.derived().body(key)?.built.mesh().bounds().size().z)
}

/// A PART FROM THE LIBRARY BUILDS WHERE IT IS PUT AS IT BUILT WHERE IT WAS DRAWN: a block of 10 with a boss of 5
/// sketched on its top face, saved into the library and put into the next run's document, stands 15 high; its block
/// made 20 high there, the boss follows the top face and the part stands 25, as it does in the document it was drawn
/// in. Red before: the part's bundle held no names, so the sketch on the face kept a name of the saved document's
/// nodes and found the face only by where it had been seen.
#[test]
fn a_part_from_the_library_follows_its_faces_where_it_is_put() {
    let mut bench = Bench::new("library-part");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let part = bench.part();
    let key = BodyKey::own(block);
    let picked = {
        let read = bench.session.read();
        let body = read.derived().body(key).expect("the block's body");
        let name = flat_face(body, |plane| plane.normal.get().z > 0.9).expect("the top of the block");
        Picked { name, seen: read.derived().seen_place(key, name) }
    };
    let face = FaceRef { body: BodyRef { node: block, slot: BodySlot::OWN }, face: TopoRef::one(picked) };
    let made = bench.run(&OpRequest::Sketch(SketchOp::Create(NewSketch {
        seat: SketchSeat::Face(face),
        part,
        origin: Point2::ORIGIN,
    })));
    let sketch = made.iter().find_map(|id| if let AnyId::Sketch(s) = id { Some(*s) } else { None }).expect("a sketch");
    bench.square(sketch, 3.0);
    let _boss = bench.extrude(sketch, 5.0);
    bench.settle();
    let drawn = height_of(&bench, part);

    let place = PartPlace { category: CategoryPath::top(), title: "boss".to_owned() };
    let manifest = PartManifest { name: "boss".to_owned(), ..PartManifest::default() };
    let _saved =
        bench.session.file(FileRequest::SavePart(SavePartAsk { component: part, place, manifest, thumbnail: None }));
    bench.settle();
    let home = bench.folder().parent().expect("the home").to_path_buf();
    let bundle = saved_part(&home);
    bench.height(block, 20.0);
    bench.settle();
    let drawn_raised = height_of(&bench, part);

    let mut next = bench.next_run();
    let into = next.session.read().doc().root();
    let _read = next.session.file(FileRequest::InsertPart(InsertPartAsk { bundle: bundle.into(), into }));
    next.settle();
    let put = {
        let read = next.session.read();
        let view = read.doc();
        view.components()
            .children(into)
            .filter(|c| c.kind == ComponentKind::Part)
            .map(|c| c.id)
            .find(|id| !prisms(&next, *id).is_empty())
            .expect("the part put in")
    };
    let inserted = height_of(&next, put);
    let copied_block = prisms(&next, put).first().copied().expect("the block of the copy");
    next.height(copied_block, 20.0);
    next.settle();
    let raised = height_of(&next, put);
    let failed = next.session.read().derived().report().failed.len();
    let near = |got: Option<f64>, want: f64| got.is_some_and(|h| (h - want).abs() < 1e-6);
    assert!(
        near(drawn, 15.0) && near(drawn_raised, 25.0) && near(inserted, 15.0) && near(raised, 25.0) && failed == 0,
        "drawn {drawn:?} and raised {drawn_raised:?}; put in {inserted:?} and raised {raised:?}, {failed} failed"
    );
}

/// A PART THE RELEASED PROGRAM PUT INTO THE LIBRARY BUILDS BY ITS OWN NAMES WHERE IT IS PUT: each part shipped in the
/// library, written by the release (schema 2, no cache, no names section), put into an empty document builds with no
/// node failed and no reference found by place. Red before: the part was put in with no names, so every reference of
/// the copy kept a name of the released document and was found only by where it had been seen.
#[test]
fn a_released_part_of_the_library_builds_by_its_own_names_where_it_is_put() {
    let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-library/library/parts");
    let files = part_files(&shipped);
    assert!(!files.is_empty(), "GUARD: no part is shipped under {}", shipped.display());
    let mut faults = Vec::new();
    for file in files {
        let title = file.display();
        let bundle = std::fs::read(&file).expect("the shipped part reads");
        let mut bench = Bench::new("library-released-part");
        let into = bench.session.read().doc().root();
        // a new document starts with an empty part of its own; only the parts new in the document are the ones put in,
        // under the root or, of a part shipped as an assembly, under the assembly put in
        let there: Vec<Id<ComponentRec>> = bench.session.read().doc().components().store().ids().collect();
        let _read = bench.session.file(FileRequest::InsertPart(InsertPartAsk { bundle: bundle.into(), into }));
        bench.settle();
        let said: Vec<String> =
            bench.session.read().board().history().map(|told| format!("{:?}", told.notice.phrase)).collect();
        let read = bench.session.read();
        let view = read.doc();
        let derived = read.derived();
        let report = derived.report();
        let put: Vec<Id<ComponentRec>> = view
            .components()
            .store()
            .iter()
            .filter(|c| c.kind == ComponentKind::Part && !there.contains(&c.id))
            .map(|c| c.id)
            .collect();
        if put.is_empty() || !report.failed.is_empty() || report.found_by_place != 0 {
            faults.push(format!(
                "{title}: {} put in, {} failed, {} found by place; said {said:?}",
                put.len(),
                report.failed.len(),
                report.found_by_place
            ));
        }
        for part in put {
            let standing = derived
                .bodies()
                .iter()
                .filter(|(key, body)| body.consumed_by.is_none() && view.node(key.node).is_some_and(|n| n.part == part))
                .count();
            if standing != 1 {
                faults.push(format!("{title}: {standing} bodies standing, not one"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every id of a component and a node of the document of `bench`, as raw numbers.
fn every_id(bench: &Bench) -> Vec<u64> {
    let read = bench.session.read();
    let view = read.doc();
    let components = view.components().store().iter().map(|c| c.id.raw()).collect::<Vec<_>>();
    components.into_iter().chain(view.timeline().in_order().map(|n| n.id.raw())).collect()
}

#[test]
fn a_part_put_in_twice_is_two_parts_of_ids_of_their_own_and_one_put_into_a_part_is_refused() {
    let mut bench = Bench::new("library-twice");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let part = bench.part();
    let place = PartPlace { category: CategoryPath::top(), title: "block".to_owned() };
    let manifest = PartManifest { name: "block".to_owned(), ..PartManifest::default() };
    let _saved =
        bench.session.file(FileRequest::SavePart(SavePartAsk { component: part, place, manifest, thumbnail: None }));
    bench.settle();
    let home = bench.folder().parent().expect("the home").to_path_buf();
    let bundle: std::sync::Arc<[u8]> = saved_part(&home).into();
    let mut next = bench.next_run();
    let into = next.session.read().doc().root();
    let host = every_id(&next);
    let parts_of = |bench: &Bench| -> Vec<Id<ComponentRec>> {
        let read = bench.session.read();
        read.doc().components().children(into).filter(|c| c.kind == ComponentKind::Part).map(|c| c.id).collect()
    };
    let before = parts_of(&next);
    for _ in 0..2 {
        let _put = next.session.file(FileRequest::InsertPart(InsertPartAsk { bundle: bundle.clone(), into }));
        next.settle();
    }
    let mut faults = Vec::new();
    let put: Vec<Id<ComponentRec>> = parts_of(&next).into_iter().filter(|p| !before.contains(p)).collect();
    if put.len() != 2 || put.iter().any(|p| prisms(&next, *p).is_empty()) {
        faults.push(format!("put in twice: {} parts of their own with a prism each, not 2", put.len()));
    }
    let ids = every_id(&next);
    let mut seen = std::collections::BTreeSet::new();
    let twice: Vec<u64> = ids.iter().copied().filter(|id| !seen.insert(*id)).collect();
    if !twice.is_empty() {
        faults.push(format!("ids held twice after two insertions: {twice:?}"));
    }
    let highest = host.iter().copied().max().unwrap_or(0);
    let fresh: Vec<u64> = ids.iter().copied().filter(|id| !host.contains(id)).collect();
    if fresh.is_empty() || fresh.iter().any(|id| *id <= highest) {
        faults.push(format!("the ids put in {fresh:?} are not all past the document's highest {highest}"));
    }
    let a_part = before.first().copied().expect("the part of the new document");
    let count = next.session.read().doc().components().store().len();
    let _refused = next.session.file(FileRequest::InsertPart(InsertPartAsk { bundle, into: a_part }));
    next.settle();
    let after = next.session.read().doc().components().store().len();
    let inside = next.session.read().doc().components().children(a_part).count();
    if after != count || inside != 0 {
        faults.push(format!("put into a part: {after} components, not {count}; the part holds {inside}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every part file under `folder`, by its path.
fn part_files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(at) = folders.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "qpart") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The parameter `name` of the document of `bench`: its number, if there is one.
fn number_of(bench: &Bench, name: &str) -> Option<f64> {
    let name = qymcad_value::Ident::new(name).expect("a name");
    bench.session.read().state().evaluation.number_of_name(&name).ok()
}

/// A PART BRINGS THE VARIABLES IT READS, AND KEEPS THEM ITS OWN: a block `h` high, `h` read through `w`, saved into the
/// library with a variable it does not read, and put twice into a document with a `w` of its own - each insertion
/// stands as high as it was drawn on variables of its own, numbered past the names taken; one of them changed changes
/// one part; an insertion undone takes its variables with it and redone gives them back. Reported behaviour: the
/// variables of a part did not go into the library, and the part put in read names nobody gave.
#[test]
fn a_part_brings_the_variables_it_reads_and_keeps_them_its_own() {
    let mut bench = Bench::new("library-variables");
    bench.param("w", 6.0);
    bench.param("unread", 1.0);
    let formula = |text: &str| ValueInput::Formula(qymcad_value::Formula::parse(text).expect("a formula"));
    let h = NewParam { name: qymcad_value::Ident::new("h").expect("a name"), value: formula("w * 2") };
    let _made = bench.run(&OpRequest::Value(ValueOp::AddParam(h)));
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let height = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Distance });
    let _set = bench.set(height, formula("h"));
    bench.settle();
    let part = bench.part();
    assert_eq!(height_of(&bench, part), Some(12.0), "GUARD: the block reads its variables");
    let place = PartPlace { category: CategoryPath::top(), title: "block".to_owned() };
    let manifest = PartManifest { name: "block".to_owned(), ..PartManifest::default() };
    let _saved =
        bench.session.file(FileRequest::SavePart(SavePartAsk { component: part, place, manifest, thumbnail: None }));
    bench.settle();
    let bundle = saved_part(bench.folder().parent().expect("the home"));

    let mut next = bench.next_run();
    next.param("w", 50.0);
    let into = next.session.read().doc().root();
    for _ in 0..2 {
        let ask = InsertPartAsk { bundle: bundle.clone().into(), into };
        let _read = next.session.file(FileRequest::InsertPart(ask));
        next.settle();
    }
    let put: Vec<Id<ComponentRec>> = {
        let read = next.session.read();
        read.doc().components().children(into).map(|c| c.id).filter(|id| !prisms(&next, *id).is_empty()).collect()
    };
    let heights = |bench: &Bench| put.iter().map(|part| height_of(bench, *part)).collect::<Vec<_>>();
    assert_eq!(heights(&next), [Some(12.0), Some(12.0)], "the two parts put in");
    let numbers = |bench: &Bench| ["w", "w_2", "w_3", "h", "h_2", "unread"].map(|name| number_of(bench, name));
    let both = [Some(50.0), Some(6.0), Some(6.0), Some(12.0), Some(12.0), None];
    assert_eq!(numbers(&next), both, "the variables after both");

    let _undone = next.session.undo();
    next.settle();
    assert_eq!(numbers(&next), [Some(50.0), Some(6.0), None, Some(12.0), None, None], "the second undone");
    let _redone = next.session.redo();
    next.settle();
    assert_eq!(numbers(&next), both, "the second redone");
    next.set_param("w_2", 4.0);
    assert_eq!(heights(&next), [Some(8.0), Some(12.0)], "the variable of the first part changed");
    next.set_param("w", 1.0);
    assert_eq!(heights(&next), [Some(8.0), Some(12.0)], "the variable of the document changed");
    assert!(next.failed_nodes().is_empty(), "nothing failed");
}
