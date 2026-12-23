//! THE BLOB ROUND TRIP: a body saved into the one blob version and loaded into another session is the same body - its
//! volume, its names, its mesh; a body built twice the same way, in two sessions, saves the same bytes (a copy of a
//! body kept by an add-on is told changed by its bytes alone); damaged bytes load nothing; saved bytes drawn by a
//! session holding no body are drawn as the body loaded from them is, and nothing is held.

use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, EdgeChoice, FaceKinds, FilletAsk, FilletRadius, Fineness, Intent, NeverStop,
    Question, ShapeBytes, Work,
};
use qymcad_math::{Length, Point3};

use super::fixture::{Ask, Kernel, Lands};
use super::reasons::tag;

#[test]
fn a_saved_body_loads_as_the_same_body() {
    let mut first = Kernel::new();
    first.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let edge = first.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 });
    let fillet = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(2.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    first.apply(Ask::on(Lands { body: 2, from: 1 }, fillet, Intent::ChangesFaces)).expect("the fillet");
    let key = BodyKey::from_bits(2);
    let blobs = first.session().save_bodies(&[key]).expect("saved");
    let mut second = Kernel::new();
    second.session().load_bodies(&blobs).expect("loaded");
    assert_eq!(first.volume(2).to_bits(), second.volume(2).to_bits(), "the volume changed through the blob");
    let names = |k: &mut Kernel| -> Vec<_> {
        let built = k.session().mesh(key).expect("the mesh");
        built.faces().iter().map(|f| f.name).chain(built.edges().iter().map(|e| e.name)).collect()
    };
    assert_eq!(names(&mut first), names(&mut second), "the names changed through the blob");
    assert_eq!(second.session().save_bodies(&[key]).expect("saved again"), blobs, "the blob is not stable");
}

/// A BODY LOADED FROM ITS SAVED BYTES IS SAVED AS THEM, and a blend asked of it in the loading session answers what the
/// saving session kept: the settled blob is remembered on the body, from its first save on one side and from the bytes
/// it was loaded from on the other, and the two key alike. A body rounded again after the load saves new bytes.
#[test]
fn a_body_loaded_from_its_bytes_saves_them_and_keys_its_blends_alike() {
    let mut first = Kernel::new();
    first.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let edge = first.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 });
    let fillet = |radius: f64| {
        Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(radius) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        })
    };
    first.apply(Ask::on(Lands { body: 2, from: 1 }, fillet(2.0), Intent::ChangesFaces)).expect("the fillet");
    let key = BodyKey::from_bits(1);
    let blobs = first.session().save_bodies(&[key]).expect("saved");
    assert_eq!(first.session().save_bodies(&[key]).expect("saved again"), blobs, "a second save wrote other bytes");
    let mut second = first.beside();
    second.session().load_bodies(&blobs).expect("loaded");
    assert_eq!(
        second.session().save_bodies(&[key]).expect("saved from the load"),
        blobs,
        "the loaded body saved new bytes"
    );
    let landed =
        second.apply(Ask::on(Lands { body: 2, from: 1 }, fillet(2.0), Intent::ChangesFaces)).expect("the fillet");
    assert_eq!(first.volume(2).to_bits(), second.volume(2).to_bits(), "the fillet of the loaded body is another body");
    assert!(!landed.built.faces().is_empty(), "the fillet of the loaded body has no faces");
    let rounded = second.session().save_bodies(&[BodyKey::from_bits(2)]).expect("the rounded body saved");
    assert_ne!(rounded.blobs[0].shape, blobs.blobs[0].shape, "the rounded body saved the bytes of the block");
}

/// A BODY BUILT TWICE THE SAME WAY SAVES THE SAME BYTES: a block, a block rounded at one edge and a block rounded at
/// every edge, each built in two sessions from nothing, as a rebuild of a part builds it again. Were the bytes to drift
/// from build to build, an add-on keeping a copy of a part would call every rebuilt part changed.
#[test]
fn a_body_built_twice_the_same_way_saves_the_same_bytes() {
    let build = |row: Row| -> BodyBlobs {
        let Row { radius, reach } = row;
        let mut k = Kernel::new();
        k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
        let Some(radius) = radius else { return k.session().save_bodies(&[BodyKey::from_bits(1)]).expect("saved") };
        let edges = match reach {
            Reach::One => EdgeChoice::Named { edges: vec![k.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 })] },
            Reach::Every => EdgeChoice::Every,
        };
        let fillet = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges,
            radius: FilletRadius::Constant { radius: Length::mm(radius) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: 2, from: 1 }, fillet, Intent::ChangesFaces)).expect("the fillet");
        k.session().save_bodies(&[BodyKey::from_bits(2)]).expect("saved")
    };
    let rows = [
        Row { radius: None, reach: Reach::One },
        Row { radius: Some(2.0), reach: Reach::One },
        Row { radius: Some(1.0), reach: Reach::Every },
    ];
    for row in rows {
        assert_eq!(build(row), build(row), "the body of {row:?} drifted");
    }
}

/// SAVED BYTES ARE DRAWN AS THE BODY LOADED FROM THEM IS, AND NOTHING IS HELD: each body of the table saved, then
/// drawn by a session holding no body (as a copy an add-on keeps is drawn), gives the mesh, the faces and the edges,
/// under their names, that the body loaded from the same bytes into another session gives, a line for every edge, and
/// the kind and the axis of every face the kernel reads of that body (the rounds of a fillet with their axes), and its
/// vertices - each at the end of an edge drawn, under a name of its own, the same names drawn again, the eight corners
/// of the plain block; the drawing session holds no body after. Damaged bytes are refused as bytes that do not read.
#[test]
fn saved_bytes_are_drawn_as_the_body_loaded_from_them_and_nothing_is_held() {
    let rows = [
        Row { radius: None, reach: Reach::One },
        Row { radius: Some(2.0), reach: Reach::One },
        Row { radius: Some(1.0), reach: Reach::Every },
    ];
    for row in rows {
        let mut k = Kernel::new();
        k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
        let body = match row.radius {
            None => 1,
            Some(radius) => {
                let edges = match row.reach {
                    Reach::One => EdgeChoice::Named { edges: vec![k.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 })] },
                    Reach::Every => EdgeChoice::Every,
                };
                let fillet = Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges,
                    radius: FilletRadius::Constant { radius: Length::mm(radius) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                });
                k.apply(Ask::on(Lands { body: 2, from: 1 }, fillet, Intent::ChangesFaces)).expect("the fillet");
                2
            }
        };
        let key = BodyKey::from_bits(body);
        let blobs = k.session().save_bodies(&[key]).expect("saved");
        let mut loaded = Kernel::new();
        loaded.session().load_bodies(&blobs).expect("loaded");
        let held = loaded.session().mesh(key).expect("the mesh of the loaded body");
        let mut drawing = Kernel::new();
        let drawn = drawing.session().drawn(&blobs.blobs[0].shape, Fineness::View, &NeverStop).expect("drawn");
        assert_eq!(*drawn.built, held, "{row:?}: the drawing is not the mesh of the loaded body");
        assert_eq!(drawn.lines.len(), drawn.built.edges().len(), "{row:?}: an edge has no line");
        assert!(!drawn.built.faces().is_empty(), "{row:?}: nothing drawn");
        let Ok(Answer::Faces(faces)) = loaded.session().ask(&Question::Faces { body: key }) else {
            panic!("{row:?}: the faces of the loaded body")
        };
        assert_eq!(drawn.faces, FaceKinds::of(&faces), "{row:?}: the kinds of the faces drawn are not the body's");
        assert_eq!(drawn.faces.surfaces().len(), drawn.built.faces().len(), "{row:?}: a face drawn has no kind");
        let rounds = drawn.faces.axes().len();
        assert_eq!(rounds > 0, row.radius.is_some(), "{row:?}: {rounds} round faces with an axis");
        let ends: Vec<Point3> = drawn.built.edges().iter().flat_map(|edge| [edge.start, edge.end]).collect();
        for vertex in drawn.vertices.iter() {
            let on_end = ends.iter().any(|end| end.distance(vertex.at) <= qymcad_math::tol::SAME_POINT.mm);
            assert!(on_end, "{row:?}: the vertex at {:?} ends no edge drawn", vertex.at);
        }
        assert!(!drawn.vertices.is_empty(), "{row:?}: no vertex drawn");
        let names: std::collections::BTreeSet<_> = drawn.vertices.iter().map(|vertex| vertex.name).collect();
        assert_eq!(names.len(), drawn.vertices.len(), "{row:?}: two vertices under one name");
        // the loaded body names the ends of its edges with no document as well: the same names at the same points
        let drawn_at = |name: qymcad_kernel_port::NameId, point: Point3| {
            let at = drawn.vertices.iter().find(|vertex| vertex.name == name).map(|vertex| vertex.at);
            assert!(
                at.is_some_and(|at| at.distance(point) <= qymcad_math::tol::SAME_POINT.mm),
                "{row:?}: the vertex the loaded body names at {point:?} is drawn at {at:?}"
            );
        };
        for edge in loaded.edges(body) {
            if let Some(name) = edge.start_vertex {
                drawn_at(name, edge.edge.start);
            }
            if let Some(name) = edge.end_vertex {
                drawn_at(name, edge.edge.end);
            }
        }
        let again =
            Kernel::new().session().drawn(&blobs.blobs[0].shape, Fineness::View, &NeverStop).expect("drawn again");
        assert_eq!(again.vertices, drawn.vertices, "{row:?}: the same bytes drawn again name their vertices otherwise");
        if row.radius.is_none() {
            assert_eq!(drawn.vertices.len(), 8, "{row:?}: the block drawn has {} vertices", drawn.vertices.len());
        }
        assert!(drawing.session().save_bodies(&[key]).is_err(), "{row:?}: the drawing session holds the body");
    }
    let damaged = ShapeBytes::new(b"QYMB but not".to_vec());
    let refused = Kernel::new().session().drawn(&damaged, Fineness::View, &NeverStop).expect_err("damaged");
    assert_eq!(tag(&refused.reason), "ShapeBytesUnreadable");
}

/// One body of the table: the block, or the block rounded at a radius.
#[derive(Clone, Copy, Debug)]
struct Row {
    radius: Option<f64>,
    reach: Reach,
}

/// How many edges a row rounds.
#[derive(Clone, Copy, Debug)]
enum Reach {
    One,
    Every,
}

#[test]
fn damaged_bytes_load_nothing() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let mut blobs = k.session().save_bodies(&[BodyKey::from_bits(1)]).expect("saved");
    blobs.blobs[0].body = BodyKey::from_bits(7);
    blobs.blobs.push(BodyBlob { body: BodyKey::from_bits(8), shape: ShapeBytes::new(b"QYMB but not".to_vec()) });
    let refused = k.session().load_bodies(&BodyBlobs { blobs: blobs.blobs }).expect_err("damaged bytes");
    assert_eq!(tag(&refused.reason), "ShapeBytesUnreadable");
    assert!(k.session().mesh(BodyKey::from_bits(7)).is_err(), "a blob loaded beside a damaged one");
}

/// THE WORDS OF THE KERNEL REACH THE NOTE OF A REFUSAL: a saved block whose stream of shape is garbled at its head, its
/// sum made again so the blob passes as whole, is refused as bytes that do not read, and the note of that refusal
/// carries what the kernel threw - not only the words of the refusal.
#[test]
fn the_words_of_the_kernel_reach_the_note_of_a_refusal() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let mut blobs = k.session().save_bodies(&[BodyKey::from_bits(1)]).expect("saved");
    let _quiet = k.notes();
    let mut bytes = blobs.blobs[0].shape.bytes().to_vec();
    // magic 4, version 4, the length of the stream 8: the stream starts at 16; its head is garbled
    for b in bytes.iter_mut().skip(16).take(12) {
        *b = b'X';
    }
    let body = bytes.len() - 8;
    let sum = bytes[..body]
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3));
    bytes[body..].copy_from_slice(&sum.to_le_bytes());
    blobs.blobs[0] = BodyBlob { body: BodyKey::from_bits(7), shape: ShapeBytes::new(bytes) };
    let refused = k.session().load_bodies(&blobs).expect_err("a garbled stream");
    let notes = k.notes();
    assert_eq!(tag(&refused.reason), "ShapeBytesUnreadable", "refused for {:?}", refused.reason);
    let said = notes.iter().any(|n| {
        n.step.starts_with("blob/read") && !n.detail.is_empty() && n.detail != "the shape stream holds no shape"
    });
    assert!(said, "no note carries what the kernel threw: {notes:#?}");
}
