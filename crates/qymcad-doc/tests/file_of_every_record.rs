//! EVERYTHING AUTHORED SURVIVES SAVE AND OPEN, AND A FILE NAMES THE BUILD THAT WROTE IT.
//!
//! The grown document (`every_kind_document.rs`: a dimension of every kind, every primitive shape, a fillet picking 60
//! edges, a chamfer of the edges picked only, a shell, two arrays) with a node switched off, a node renamed, the
//! rollback bar moved, a value named, a value under a formula, every property of the document written and the settings
//! off their factory values, goes through the file and its text and comes back equal, with the same key. A pick list
//! stays one level deep however many elements are picked, so the file of 60 or 200 picks reads back; the document's
//! tessellation quality and units are in the file; the stamp of the build is in the text, apart from the person's own
//! version mark, and writing the file leaves the document's key as it was.

use qymcad_doc::*;
use qymcad_kernel_port::{NameSource, NewName};
use qymcad_math::{Placement, Point2, Rgb, Unit3, Vec3};
use qymcad_phrase::{Phrase, key};
use qymcad_value::{Formula, Ident};

#[expect(dead_code, reason = "the grown document is shared with the value probe; these probes read its file")]
#[path = "common/every_kind_document.rs"]
mod every_kind_document;
#[path = "common/wide.rs"]
mod wide;

use wide::Wide;

#[expect(dead_code, reason = "the fixture is shared with the document check; these probes read part of its ids")]
#[path = "audit/fixture.rs"]
mod fixture;

use every_kind_document::{Grown, PICKED_EDGES, edge_picks, grow};
use fixture::{Calm, Ids, sound, step_name};

/// The build the probes stamp a file with.
fn producer() -> Producer {
    Producer { build: "QymCAD 9.9.9 (deadbeef1, 2026-08-25)".to_owned() }
}

/// The properties a person writes, each field filled, the version mark the person's own.
fn filled() -> DocMeta {
    DocMeta {
        title: "A bracket".to_owned(),
        author: "The author".to_owned(),
        version: "rev. B".to_owned(),
        comment: "Two holes, one slot".to_owned(),
        created: Some(CreatedAt { unix_seconds: 1_756_080_000 }),
    }
}

/// The grown document after every authored change the file must carry.
struct Written {
    history: History,
    grown: Grown,
}

fn written() -> Written {
    let mut sound = sound();
    let ids: &Ids = &sound.ids;
    let run = sound.history.run(step_name(), &Calm, &mut |edit| {
        let grown = grow(edit, ids);
        let last = *grown.nodes.last().expect("a node added");
        edit.timeline().set_state(last, NodeState::Suppressed)?;
        edit.timeline().set_name(grown.fillet, Name::Given("Round the top".to_owned()))?;
        edit.timeline().set_bar(BarAt::After(grown.fillet))?;
        let w = ValueKey::Param(ids.param);
        let radius = ValueKey::Feature(FeatureValue { node: grown.fillet, field: FeatureField::Radius });
        let _set = set_value(edit, radius.clone(), &ValueInput::Formula(parse("w / 10")), &Wide)?;
        let _named = name_value(edit, radius, Ident::new("round").expect("a name"))?;
        let _w = set_value(edit, w, &ValueInput::Literal(25.0), &Wide)?;
        *edit.meta() = filled();
        edit.settings().set_units(Units::Inch);
        Ok(grown)
    });
    let grown = run.expect("the written document is sound").applied;
    Written { history: sound.history, grown }
}

fn parse(text: &str) -> Formula {
    Formula::parse(text).expect("a formula")
}

/// The file of a text read back with the reader of documents, or why it was refused.
fn reopened(text: &str) -> Result<Loaded, LoadError> {
    from_file(from_ron(text)?, &Wide)
}

#[test]
fn the_written_document_reads_back_from_its_file_and_its_text_with_the_same_key() {
    let written = written();
    let history = &written.history;
    let doc = &history.head().doc;
    let file = to_file(doc, &producer(), history.ids());
    let text = to_ron(&file).expect("the file is written");
    let read = from_ron(&text).expect("the text reads back");
    assert_eq!(read, file, "the file read from the text differs from the file written");
    let loaded = from_file(read, &Wide).expect("the file opens");
    assert_eq!(loaded.document.authored_key(), doc.authored_key(), "the document opened is another document");
    assert_eq!(loaded.saved_by, producer(), "the stamp did not come back");
    let again = to_file(&loaded.document, &producer(), &IdAlloc::past(loaded.next_id, None));
    assert_eq!(again, file, "the document opened writes another file");
    let view = loaded.document.view();
    assert_eq!(*view.meta(), filled(), "the properties did not come back");
    assert_eq!(view.settings(), DocSettings { units: Units::Inch });
    let last = *written.grown.nodes.last().expect("a node added");
    assert_eq!(view.node(last).map(|node| node.state), Some(NodeState::Suppressed), "the switched-off node");
    let bar = view.node(written.grown.fillet).map(|fillet| view.timeline().bar(fillet.part));
    assert_eq!(bar, Some(RollbackBar::After(written.grown.fillet)), "the rollback bar");
    let fillet = view.node(written.grown.fillet).expect("the fillet");
    assert_eq!(fillet.name, Name::Given("Round the top".to_owned()), "the name of the node");
    let FeatureKind::Fillet(round) = &fillet.kind else { panic!("the fillet is a fillet: {:?}", fillet.kind) };
    let picked = round.edges.query.picked();
    assert_eq!(picked.len(), usize::try_from(PICKED_EDGES).expect("a small count"), "the pick of edges lost some");
    assert_eq!(round.edges.query.depth(), edge_picks(3).query.depth(), "the pick list is nested by its size");
    let radius = ValueKey::Feature(FeatureValue { node: written.grown.fillet, field: FeatureField::Radius });
    assert_eq!(view.names().key_of(&Ident::new("round").expect("a name")), Some(&radius), "the name of the radius");
    assert_eq!(evaluate(view.doc(), &Wide).number(&radius), Ok(2.5), "the radius = w / 10 after w = 25");
}

#[test]
fn a_pick_list_stays_one_level_deep_however_much_is_picked_and_reads_back_whole() {
    let few = edge_picks(3);
    let many = edge_picks(200);
    assert_eq!(few.query.depth(), many.query.depth(), "the depth grew with the size of the selection");
    assert!(many.query.is_pick_list(), "a selection is a pick list");
    let text = ron::to_string(&many).expect("a pick list is written");
    let back: TopoRef = ron::from_str(&text).expect("a pick list of 200 reads back");
    assert_eq!(back, many, "the selection drifted through a write and a read");
    let names: Vec<NameId> = back.query.picked().into_iter().map(|pick| pick.name).collect();
    let wanted: Vec<NameId> = many.query.picked().into_iter().map(|pick| pick.name).collect();
    assert_eq!(names.len(), 200, "the selection did not survive in full");
    assert_eq!(names, wanted, "the picks came back in another order");
}

#[test]
fn the_text_names_the_build_that_wrote_it_and_writing_changes_nothing_of_the_document() {
    let written = written();
    let history = &written.history;
    let key = history.head().key;
    let file = to_file(&history.head().doc, &producer(), history.ids());
    let text = to_ron(&file).expect("the file is written");
    assert!(text.contains(&producer().build), "the file does not name the build that wrote it");
    assert_eq!(history.head().doc.authored_key(), key, "writing the file changed the document");
    let loaded = reopened(&text).expect("the file opens");
    assert_eq!(loaded.document.view().meta().version, "rev. B", "the stamp overwrote the person's own version mark");
}

/// EVERY UNIT IS A PROPERTY OF THE FILE AND OF THE KEY, AND A PRECISION A FILE NAMES IS READ PAST: a new document is in
/// millimetres; inches move the key and come back from the file; a file whose settings name a precision of its meshes
/// (a drawing setting of the program, not of the document) opens with its units.
#[test]
fn every_unit_is_a_property_of_the_file_and_of_the_key() {
    let fresh = sound();
    let base = fresh.history.head().key;
    let settings = fresh.history.head().view().settings();
    assert_eq!(settings, DocSettings::FACTORY, "a new document is not in millimetres");
    assert_eq!(DocSettings::FACTORY, DocSettings { units: Units::Millimetre });
    let mut faults = Vec::new();
    for units in [Units::Millimetre, Units::Inch] {
        let mut history = sound().history;
        let ran = history.run(step_name(), &Calm, &mut |edit| {
            edit.settings().set_units(units);
            Ok(())
        });
        if let Err(refused) = ran {
            faults.push(format!("{units:?}: refused {refused:?}"));
            continue;
        }
        let settings = DocSettings { units };
        let moved = history.head().key != base;
        if moved != (settings != DocSettings::FACTORY) {
            faults.push(format!("{units:?}: the key moved {moved}"));
        }
        let file = to_file(&history.head().doc, &producer(), history.ids());
        let text = to_ron(&file);
        let read = text.clone().and_then(|text| reopened(&text)).map(|loaded| loaded.document.view().settings());
        if read != Ok(settings) {
            faults.push(format!("{units:?}: read back {read:?}"));
        }
        let older = text.map(|text| text.replacen("units:", "quality: Fine, units:", 1));
        let read = older.and_then(|text| reopened(&text)).map(|loaded| loaded.document.view().settings());
        if read != Ok(settings) {
            faults.push(format!("{units:?} with the precision of an older file: read back {read:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE Z OF THE PART A FILE OF AN EARLIER BUILD WROTE AS `PartZ` READS AS `Part(Z)`: the grown document, whose
/// circular array turns about the Z of the part, written - the text holds `Part(Z)`; the same text with the axis
/// written `PartZ`, as an earlier build wrote it, opens as the same document, with the same key. One form of one axis
/// is held; the other is read.
#[test]
fn the_z_of_the_part_written_part_z_by_an_earlier_build_reads_as_part_of_z() {
    let written = written();
    let doc = &written.history.head().doc;
    let text = to_ron(&to_file(doc, &producer(), written.history.ids())).expect("the file is written");
    assert!(text.contains("Part(Z)"), "GUARD: the circular array is written about Part(Z)");
    let earlier = text.replacen("Part(Z)", "PartZ", 1);
    let opened = reopened(&earlier).expect("the file of an earlier build opens");
    assert_eq!(opened.document.authored_key(), doc.authored_key(), "PartZ read as another axis than Part(Z)");
}

/// AN EXTRUSION ALONG A FACE WRITTEN WITHOUT ITS WALLS READS THEM STRAIGHT, as it was built; written with them normal
/// to the face it reads them back.
#[test]
fn a_layer_along_a_face_written_without_its_walls_reads_them_straight() {
    let body = BodyRef { node: ron::from_str("7").expect("an id reads from a number"), slot: BodySlot::OWN };
    let of = |walls| Extent::AlongFace { body, face: edge_picks(1), depth: Value::literal(1.0), walls };
    let straight = of(LayerWalls::Straight);
    let written = ron::to_string(&straight).expect("the extent is written");
    let old = written.replace(",walls:Straight", "");
    assert_ne!(old, written, "the walls are written under their name: {written}");
    assert_eq!(ron::from_str::<Extent>(&old).expect("an extent with no walls reads"), straight);
    let normal = of(LayerWalls::NormalToFace);
    let text = ron::to_string(&normal).expect("the extent is written");
    assert_eq!(ron::from_str::<Extent>(&text).expect("the extent reads back"), normal);
}

/// A DATUM PLANE WRITTEN WITHOUT ITS SHIFT READS NONE, as it stood; written shifted it reads its shift back.
#[test]
fn a_datum_plane_written_without_its_shift_reads_none() {
    let of = |shift: PlaneShift| PlaneOffset {
        from: OffsetBase::World(BasePlane::Xy),
        offset: Value::literal(5.0),
        shift,
        tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
        body: DatumBody::OfPart,
    };
    let straight = of(PlaneShift::default());
    let written = ron::to_string(&straight).expect("the plane is written");
    let shift = ron::to_string(&PlaneShift::default()).expect("the shift is written");
    let old = written.replace(&format!("shift:{shift},"), "");
    assert_ne!(old, written, "the shift is written under its name: {written}");
    assert_eq!(ron::from_str::<PlaneOffset>(&old).expect("a plane with no shift reads"), straight);
    let shifted = of(PlaneShift { x: Value::literal(7.0), y: Value::literal(-4.0) });
    let text = ron::to_string(&shifted).expect("the plane is written");
    assert_eq!(ron::from_str::<PlaneOffset>(&text).expect("the plane reads back"), shifted);
}
