//! A LIVE BODY SURVIVES THE FILE WITH ITS NAMES: a body saved into its blob and loaded into a session of another
//! factory is the same body - its kind, its volume, every face under the same name where it stood and facing the way
//! it faced, every edge under the same name where it ran - for a plain body, for a body already worked on, and for a
//! sheet, whose free edges are named after the face beside them and the face that stood across them in the body it
//! was cut from. Were the names to drift, a fillet or a chamfer read from the file would land on another edge,
//! silently.
//! A blob that is no blob of the kernel loads nothing.
//!
//! Held already by `qymcad-occt/tests/contract/blob.rs` (a filleted block: volume, face and edge names, stable bytes;
//! a damaged blob beside a sound one loads nothing) and `qymcad-occt/tests/contract/fuzz.rs` (damaged blobs refused,
//! never a crash); this file adds the faces by place, the worked-on body, the sheet, and the empty and foreign blobs.

use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, BodyKind, Combine, FaceSet, Intent, KernelRefusal, NameId, NewName, Question,
    RefusalReason, ShapeBytes, SplitFacesAsk, SurfaceKind, Work,
};
use qymcad_math::{Plane, Point3, Unit3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_work};
use crate::contract::kit::landed_nothing;

/// The block every row starts from.
const BLOCK: u64 = 1;
/// The body a row saves.
const SAVED: u64 = 2;

/// A point on a grid of one micron, each coordinate a whole number of microns held as a float: numbers compared, not
/// bits.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Micron {
    x: f64,
    y: f64,
    z: f64,
}

impl Micron {
    /// `v` on the grid.
    fn of(v: Vec3) -> Micron {
        let grid = |c: f64| (c * 1e3).round();
        Micron { x: grid(v.x), y: grid(v.y), z: grid(v.z) }
    }
}

/// A face as the file must keep it: its name, where it stands and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FaceMark {
    name: NameId,
    at: Micron,
    normal: Micron,
}

/// An edge as the file must keep it: its name and its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EdgeMark {
    name: NameId,
    middle: Micron,
}

/// What is read of a body to tell it is the same.
#[derive(Clone, Debug, PartialEq)]
struct Marks {
    kind: BodyKind,
    surfaces: Vec<SurfaceKind>,
    faces: Vec<FaceMark>,
    edges: Vec<EdgeMark>,
}

/// The marks of `body`, faces and edges in the order of their names.
fn marks(k: &Kernel, body: u64) -> Marks {
    let kind = match k.ask(&Question::Kind { body: BodyKey::from_bits(body) }) {
        Answer::Kind(kind) => kind,
        other @ (Answer::Clashes(_)
        | Answer::FaceAxis(_)
        | Answer::Edges(_)
        | Answer::FaceEdges(_)
        | Answer::BlendChain(_)
        | Answer::EdgeCurvature(_)
        | Answer::BlendRibbon(_)
        | Answer::ChamferLegs(_)
        | Answer::Validity(_)
        | Answer::Volume(_)
        | Answer::Solids(_)
        | Answer::SolidCount(_)
        | Answer::Tolerance(_)
        | Answer::Faces(_)
        | Answer::Bounds(_)
        | Answer::BlendKept
        | Answer::Topology(_)
        | Answer::Marks(_)
        | Answer::ExportMesh(_)) => panic!("a kind question answered {other:?}"),
    };
    let mut found = k.faces(body);
    found.sort_by_key(|f| f.name);
    let surfaces = found.iter().map(|f| f.kind).collect();
    let faces = found
        .iter()
        .map(|f| FaceMark { name: f.name, at: Micron::of(f.at.to_vec()), normal: Micron::of(f.normal.get()) })
        .collect();
    let mut edges: Vec<EdgeMark> = k
        .edges(body)
        .into_iter()
        .map(|e| EdgeMark { name: e.edge.name, middle: Micron::of(e.edge.middle.to_vec()) })
        .collect();
    edges.sort_by_key(|e| e.name);
    Marks { kind, surfaces, faces, edges }
}

/// A body of a row: how it is made on a block of 20 at the origin, and the least it has.
struct Row {
    /// What it is.
    what: &'static str,
    /// The body built on the block, and its key: the block itself, or what a work on it landed; the ids of the names
    /// it gave are taken into the names the document holds.
    make: fn(&mut Kernel, &mut Vec<NameId>) -> Result<u64, KernelRefusal>,
    /// What it is.
    kind: BodyKind,
    /// How many named faces it has at least.
    faces: usize,
    /// How many named edges it has at least.
    edges: usize,
}

/// The plane across the block halfway up.
fn halfway() -> Plane {
    Plane { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, normal: Unit3::Z }
}

/// `ask` applied, the ids of the names it gave taken into `known`: the names the document holds, filled from every
/// landing as its table is (the table of the fixture answers only face names).
fn land(k: &mut Kernel, ask: Ask, known: &mut Vec<NameId>) -> Result<(), KernelRefusal> {
    let landed = k.apply(ask)?;
    known.extend(landed.names.new_names.iter().map(|name| match name {
        NewName::Face { id, .. } | NewName::Edge { id, .. } | NewName::Vertex { id, .. } => *id,
    }));
    Ok(())
}

/// `work` on the block, landed as `SAVED`.
fn worked(k: &mut Kernel, known: &mut Vec<NameId>, work: Work) -> Result<u64, KernelRefusal> {
    land(k, Ask::on(Lands { body: SAVED, from: BLOCK }, work, Intent::ChangesFaces), known)?;
    Ok(SAVED)
}

/// The bodies saved: plain, worked on, a sheet.
fn rows() -> Vec<Row> {
    vec![
        Row { what: "a plain block", make: |_, _| Ok(BLOCK), kind: BodyKind::Solid, faces: 6, edges: 12 },
        Row {
            what: "a block whose side faces a plane split halfway up",
            make: |k, known| worked(k, known, Work::SplitFaces(SplitFacesAsk { plane: halfway() })),
            kind: BodyKind::Solid,
            faces: 10,
            edges: 16,
        },
        Row {
            what: "the top face copied into a sheet",
            make: |k, known| {
                let top = k.face(BLOCK, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 10.0, y: 10.0, z: 20.0 });
                worked(k, known, Work::CopyFaces(FaceSet { faces: vec![top] }))
            },
            kind: BodyKind::Sheet,
            faces: 1,
            edges: 4,
        },
    ]
}

/// What went wrong with one body, or `None`.
fn fault_of(row: &Row) -> Option<String> {
    let mut first = Kernel::new();
    let mut known: Vec<NameId> = Vec::new();
    let block = Ask::new_body(BLOCK, block_work(20.0, Point3::ORIGIN, Combine::NewBody));
    land(&mut first, block, &mut known).expect("the block");
    let body = match (row.make)(&mut first, &mut known) {
        Ok(body) => body,
        Err(refused) => return Some(format!("{}: not built: {refused:?}", row.what)),
    };
    let before = marks(&first, body);
    let mut wrong: Vec<String> = Vec::new();
    if before.kind != row.kind || before.faces.len() < row.faces || before.edges.len() < row.edges {
        wrong.push(format!(
            "setup: {:?} of {} faces and {} edges, not a {:?} of {} and {}",
            before.kind,
            before.faces.len(),
            before.edges.len(),
            row.kind,
            row.faces,
            row.edges
        ));
    }
    let blobs = first.session().save_bodies(&[BodyKey::from_bits(body)]).expect("the body is saved");
    let mut second = Kernel::new();
    if let Err(refused) = second.session().load_bodies(&blobs) {
        return Some(format!("{}: the blob did not load: {refused:?}", row.what));
    }
    let after = marks(&second, body);
    if after != before {
        wrong.push(format!("the body changed through the blob:\n  before {before:?}\n  after  {after:?}"));
    }
    if row.kind == BodyKind::Solid && first.volume(body).to_bits() != second.volume(body).to_bits() {
        wrong.push(format!("the volume {} came back {}", first.volume(body), second.volume(body)));
    }
    let unknown: Vec<NameId> = after.edges.iter().map(|e| e.name).filter(|n| !known.contains(n)).collect();
    if !unknown.is_empty() {
        wrong.push(format!("edges came back under names the document never held: {unknown:?}"));
    }
    if second.session().save_bodies(&[BodyKey::from_bits(body)]).expect("the loaded body is saved") != blobs {
        wrong.push("the loaded body saves other bytes".to_owned());
    }
    (!wrong.is_empty()).then(|| format!("{}: {}", row.what, wrong.join("; ")))
}

#[test]
fn a_live_body_survives_its_blob_with_its_names_where_they_stood() {
    let faults: Vec<String> = rows().iter().filter_map(fault_of).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A FOREIGN BLOB GIVES AN HONEST REFUSAL, NOT A GHOST BODY: no bytes at all, text that is no body, and the first half
/// of a real blob are each refused as unreadable shape bytes, and nothing is held under their key.
/// Bytes offered as the blob of a body.
struct Foreign {
    /// What they are.
    what: &'static str,
    /// The bytes.
    bytes: Vec<u8>,
}

#[test]
fn a_blob_that_is_no_blob_of_the_kernel_loads_nothing() {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let saved = k.session().save_bodies(&[BodyKey::from_bits(BLOCK)]).expect("the block is saved");
    let real = saved.blobs[0].shape.bytes().to_vec();
    let rows = [
        Foreign { what: "no bytes at all", bytes: Vec::new() },
        Foreign { what: "text that is no body", bytes: b"NOPE not a body at all".to_vec() },
        Foreign { what: "the first half of a real blob", bytes: real[..real.len() / 2].to_vec() },
    ];
    let mut wrong: Vec<String> = Vec::new();
    for row in rows {
        let body = BodyKey::from_bits(SAVED);
        let blobs = BodyBlobs { blobs: vec![BodyBlob { body, shape: ShapeBytes::new(row.bytes) }] };
        let mut fresh = Kernel::new();
        match fresh.session().load_bodies(&blobs) {
            Err(refused) if refused.reason == RefusalReason::ShapeBytesUnreadable => {}
            other => wrong.push(format!("{}: {other:?}", row.what)),
        }
        if let Some(held) = landed_nothing(&mut fresh, SAVED) {
            wrong.push(format!("{}: a body is held: {held}", row.what));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
