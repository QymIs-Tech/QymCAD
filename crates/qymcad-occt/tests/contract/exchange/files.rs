//! EXACT FILES GO OUT AND COME BACK THE SAME: held bodies written as STEP and as IGES and read back are as many solids,
//! of the same volumes, standing where they were written, each node paired with its own solid by one reading; a file in
//! inches says so and comes back the same size; the display mesh of every solid read lies on its surface; an empty
//! write, a file of neither format and a path with no file behind it are each told in their own words; the shipped
//! STEP example reads into bodies with faces.
//!
//! Held already by `qymcad-occt/tests/contract/exchange.rs`: one block through STEP and through IGES, names past ASCII,
//! face colours by name, a product placed twice, a colour a hair below a tenth, and for STEP the missing path, bytes
//! that are not a file, the empty write and a body not held. This file adds several bodies with their places, inches,
//! the mesh side, the pairing of nodes and solids, IGES for every refusal, and the file read from a path.

use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, ExactFormat, ExactTree, ExchangeError, ExchangeSource, ExportNode, ExportTree,
    ImportAsk, Intent, LengthUnit, NeverStop, Question, Work,
};
use qymcad_math::{Box3, Placement, Point3, Relative, Span3, Vec3};

use crate::contract::fixture::{Ask, Kernel};
use crate::contract::kit::{Rod, rod};

/// The folder the probes write their files into: under the build's own temporary folder, never the system's, which
/// lives in memory.
fn scratch() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("kernel-port-exchange")
}

/// Where the parts stand and what they are: two blocks of 10 and a rod of radius 5 and height 20.
struct Part {
    /// The name written.
    name: &'static str,
    /// The body held.
    body: u64,
    /// Where it is placed, its own corner or foot at the origin.
    shift: Vec3,
    /// Its volume.
    volume: f64,
    /// The box it stands in, placed.
    span: Span3,
}

/// The three parts of every file.
fn parts() -> [Part; 3] {
    let span = |min: Point3, max: Point3| Span3 { min, max };
    [
        Part {
            name: "cuboid A",
            body: 1,
            shift: Vec3::ZERO,
            volume: 1000.0,
            span: span(Point3::ORIGIN, Point3 { x: 10.0, y: 10.0, z: 10.0 }),
        },
        Part {
            name: "cuboid B",
            body: 2,
            shift: Vec3 { x: 30.0, y: 0.0, z: 0.0 },
            volume: 1000.0,
            span: span(Point3 { x: 30.0, y: 0.0, z: 0.0 }, Point3 { x: 40.0, y: 10.0, z: 10.0 }),
        },
        Part {
            name: "cylinder",
            body: 3,
            shift: Vec3 { x: 0.0, y: 30.0, z: 0.0 },
            volume: PI * 25.0 * 20.0,
            span: span(Point3 { x: -5.0, y: 25.0, z: 0.0 }, Point3 { x: 5.0, y: 35.0, z: 20.0 }),
        },
    ]
}

/// A session holding the three parts, each at the origin of its own frame.
pub(crate) fn holding_parts() -> Kernel {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3::ORIGIN);
    k.block(2, 10.0, Point3::ORIGIN);
    rod(&mut k, 3, Rod { radius: 5.0, height: 20.0 });
    k
}

/// The tree of the three parts at the top, each placed by its shift.
fn tree() -> ExportTree {
    let nodes = parts()
        .into_iter()
        .map(|p| ExportNode {
            name: p.name.to_owned(),
            parent: None,
            place: Placement::shift(p.shift),
            body: Some(BodyKey::from_bits(p.body)),
            same_as: None,
            colour: None,
            face_colours: vec![],
        })
        .collect();
    ExportTree { nodes }
}

/// The three parts written as `format` in `unit`.
pub(crate) fn written(k: &mut Kernel, format: ExactFormat, unit: LengthUnit) -> Vec<u8> {
    k.session().write(&tree(), format, unit).expect("the parts are written")
}

/// `bytes` read back as `format`.
fn read(k: &mut Kernel, bytes: Vec<u8>, format: ExactFormat) -> ExactTree {
    k.session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, format, &NeverStop)
        .expect("the file reads back")
}

/// Where node `index` of `tree` stands in the world: its place, then the place of every parent up the tree.
fn world_place(tree: &ExactTree, index: usize) -> Placement {
    let mut place = Placement::IDENTITY;
    let mut at = Some(index);
    let mut steps = 0;
    while let Some(i) = at {
        let node = &tree.nodes[i];
        place = place.then(node.place);
        at = node.parent.and_then(|p| usize::try_from(p.index).ok());
        steps += 1;
        assert!(steps <= tree.nodes.len(), "the tree read has a loop at node {index}");
    }
    place
}

/// One solid read, as a node carries it: its name, the box of the mesh it lands with in the world, its exact volume,
/// the box of its exact shape in its own frame, and the box the reader gave it (`mesh_own`).
#[derive(Debug)]
struct ReadPart {
    name: Option<String>,
    mesh: Span3,
    volume: f64,
    exact: Span3,
    mesh_own: Span3,
    triangles: usize,
    faces: usize,
}

/// The span of a box that holds points.
fn spanned(b: Box3) -> Span3 {
    match b {
        Box3::Spanned(span) => span,
        Box3::Empty => panic!("a solid read has no points"),
    }
}

/// Every node of `tree` that carries a solid, read: the solid landed in `k` as a body of its own and measured.
fn read_parts(k: &mut Kernel, tree: &ExactTree) -> Vec<ReadPart> {
    let mut out = Vec::new();
    for (index, node) in tree.nodes.iter().enumerate() {
        let Some(of) = node.solid else { continue };
        let solid = &tree.solids[usize::try_from(of.index).expect("a small index")];
        let place = world_place(tree, index);
        let body = 100 + u64::try_from(index).expect("a small index");
        let work = Work::LandImport(ImportAsk { shape: solid.shape.clone(), scale: Relative::of(1.0) });
        let landed =
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(body, work) }).expect("the solid read lands");
        let points = landed.built.mesh().vertices().iter().map(|p| place.point(*p));
        let exact = match k.ask(&Question::Bounds { body: BodyKey::from_bits(body), reading: BoxReading::Exact }) {
            Answer::Bounds(b) => spanned(b),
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
            | Answer::Kind(_)
            | Answer::Topology(_)
            | Answer::BlendKept
            | Answer::Marks(_)
            | Answer::ExportMesh(_)) => panic!("a bounds question answered {other:?}"),
        };
        out.push(ReadPart {
            name: node.name.clone(),
            mesh: spanned(Box3::of_points(points)),
            volume: k.volume(body),
            exact,
            mesh_own: spanned(solid.bounds),
            triangles: landed.built.mesh().triangles().len(),
            faces: usize::try_from(solid.faces).expect("a small count"),
        });
    }
    out
}

/// A box measured and the box it is held against.
#[derive(Clone, Copy)]
struct Fit {
    /// The box measured.
    got: Span3,
    /// The box it is held against.
    want: Span3,
}

impl Fit {
    /// Whether the box measured is the other on every side within `within`.
    fn same(self, within: f64) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= within;
        let Fit { got, want } = self;
        near(got.min.x, want.min.x)
            && near(got.min.y, want.min.y)
            && near(got.min.z, want.min.z)
            && near(got.max.x, want.max.x)
            && near(got.max.y, want.max.y)
            && near(got.max.z, want.max.z)
    }

    /// Whether the box measured lies inside the other grown by `slack`.
    fn inside(self, slack: f64) -> bool {
        let Fit { got, want } = self;
        got.min.x >= want.min.x - slack
            && got.min.y >= want.min.y - slack
            && got.min.z >= want.min.z - slack
            && got.max.x <= want.max.x + slack
            && got.max.y <= want.max.y + slack
            && got.max.z <= want.max.z + slack
    }
}

/// How exact a format brings a body back.
struct Exactness {
    /// The format.
    format: ExactFormat,
    /// The share a volume may be off: STEP carries the surfaces as written, IGES trimmed surfaces sewn again (measured
    /// on the rod of radius 5: within 0.5 per cent).
    volume: f64,
    /// How far the box of a display mesh may fall short of the surface: the sag of a chord, under 0.06 mm on the rod
    /// at the angular step of the display mesh.
    sag: f64,
}

/// The two formats.
const FORMATS: [Exactness; 2] = [
    Exactness { format: ExactFormat::Step, volume: 1e-6, sag: 0.1 },
    Exactness { format: ExactFormat::Iges, volume: 5e-3, sag: 0.1 },
];

/// What is wrong with the three parts read back in `parts_read`, by the tolerance of `ex`.
fn faults(ex: &Exactness, parts_read: &[ReadPart]) -> Vec<String> {
    let mut wrong = Vec::new();
    if parts_read.len() != 3 {
        wrong.push(format!("{:?}: three parts went out, {} came back", ex.format, parts_read.len()));
        return wrong;
    }
    for part in parts() {
        // a node read is the part written when it carries its name or, a file that keeps no names, its place
        let found = parts_read
            .iter()
            .find(|r| r.name.as_deref() == Some(part.name))
            .or_else(|| parts_read.iter().find(|r| Fit { got: r.mesh, want: part.span }.same(1.0)));
        let Some(r) = found else {
            wrong.push(format!("{:?}: {} did not come back: {parts_read:?}", ex.format, part.name));
            continue;
        };
        if (r.volume - part.volume).abs() > ex.volume * part.volume {
            wrong.push(format!("{:?}: {} came back of {} mm^3, not {}", ex.format, part.name, r.volume, part.volume));
        }
        let placed = Fit { got: r.mesh, want: part.span };
        if !placed.same(ex.sag) || !placed.inside(1e-3) {
            wrong.push(format!("{:?}: {} stands at {:?}, not {:?}", ex.format, part.name, r.mesh, part.span));
        }
        if !(Fit { got: r.mesh_own, want: r.exact }).inside(1e-3) {
            wrong.push(format!("{:?}: the mesh of {} is not the mesh of its own solid", ex.format, part.name));
        }
        if r.triangles < 12 || r.faces == 0 {
            let what = format!("{} triangles, {} faces", r.triangles, r.faces);
            wrong.push(format!("{:?}: {} came with {what}", ex.format, part.name));
        }
    }
    wrong
}

#[test]
fn three_parts_come_back_as_three_solids_of_their_volumes_in_their_places() {
    let mut wrong = Vec::new();
    for ex in &FORMATS {
        let mut k = holding_parts();
        let bytes = written(&mut k, ex.format, LengthUnit::Millimetre);
        let back = read(&mut k, bytes, ex.format);
        if back.solids.len() != 3 {
            wrong.push(format!("{:?}: {} solids read", ex.format, back.solids.len()));
        }
        let carried: Vec<u32> = back.nodes.iter().filter_map(|n| n.solid.map(|s| s.index)).collect();
        let mut distinct = carried.clone();
        distinct.sort_unstable();
        distinct.dedup();
        if distinct.len() != carried.len() || distinct.len() != back.solids.len() {
            wrong.push(format!("{:?}: the nodes carry solids {carried:?} of {}", ex.format, back.solids.len()));
        }
        let parts_read = read_parts(&mut k, &back);
        wrong.extend(faults(ex, &parts_read));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// THE STEP FILE KEEPS THE NAMES OF THE PARTS, each on the node of its own solid: one reading pairs them.
#[test]
fn a_step_file_pairs_every_name_with_its_own_solid() {
    let mut k = holding_parts();
    let bytes = written(&mut k, ExactFormat::Step, LengthUnit::Millimetre);
    let back = read(&mut k, bytes, ExactFormat::Step);
    let parts_read = read_parts(&mut k, &back);
    let mut wrong = Vec::new();
    for part in parts() {
        match parts_read.iter().find(|r| r.name.as_deref() == Some(part.name)) {
            Some(r) if (r.volume - part.volume).abs() <= 1e-6 * part.volume => {}
            other => wrong.push(format!("{}: {other:?}", part.name)),
        }
    }
    assert!(wrong.is_empty(), "names not on their own solids:\n{}", wrong.join("\n"));
}

/// The text a STEP or IGES file holds the unit of its lengths in: the global section of an IGES file (the lines marked
/// `G` in column 73), the whole of a STEP file.
fn unit_text(bytes: &[u8], format: ExactFormat) -> String {
    let text = String::from_utf8_lossy(bytes).into_owned();
    match format {
        ExactFormat::Step => text,
        ExactFormat::Iges => text.lines().filter(|l| l.get(72..73) == Some("G")).filter_map(|l| l.get(..72)).collect(),
    }
}

/// A FILE IN INCHES SAYS SO AND COMES BACK THE SAME SIZE: half of what goes wrong between programs is a model arriving
/// 25.4 times too large or too small. The file is checked to declare inches, so the check is not of a millimetre file
/// under another name.
#[test]
fn a_file_in_inches_says_so_and_comes_back_the_same_size() {
    let mut wrong = Vec::new();
    for ex in &FORMATS {
        let mut k = holding_parts();
        let bytes = written(&mut k, ex.format, LengthUnit::Inch);
        let unit = unit_text(&bytes, ex.format);
        if !unit.to_uppercase().contains("INCH") {
            wrong.push(format!("{:?}: the file does not say it is in inches", ex.format));
        }
        let back = read(&mut k, bytes, ex.format);
        wrong.extend(faults(ex, &read_parts(&mut k, &back)));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A file of the probes, written into the build's own temporary folder.
fn on_disk(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = scratch();
    std::fs::create_dir_all(&dir).expect("a folder for the files of the probe");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("the file is written");
    path
}

/// A FILE CHOSEN BY ITS PATH reads as its bytes do.
#[test]
fn a_file_read_from_its_path_reads_as_its_bytes() {
    let mut wrong = Vec::new();
    for ex in &FORMATS {
        let mut k = holding_parts();
        let bytes = written(&mut k, ex.format, LengthUnit::Millimetre);
        let path = on_disk(&format!("three-{:?}.file", ex.format), &bytes);
        let from_path =
            k.session().read(&ExchangeSource::File { path }, ex.format, &NeverStop).expect("the file reads");
        let from_bytes = read(&mut k, bytes, ex.format);
        if from_path != from_bytes {
            wrong.push(format!("{:?}: the file read from its path is another tree", ex.format));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// WHAT CANNOT BE EXCHANGED IS SAID IN ITS OWN WORDS, for both formats: a path with no file behind it is a file not
/// found, never "could not be read" (reported behaviour: a person told the geometry could not be read went looking for
/// a fault in a file that was not there); text that is no file of the format is not readable, read from bytes or from
/// a path; a tree of nothing is nothing to write.
#[test]
fn what_cannot_be_exchanged_is_said_in_its_own_words() {
    let mut k = Kernel::new();
    let mut wrong = Vec::new();
    for ex in &FORMATS {
        let format = ex.format;
        let missing = scratch().join(format!("no-such-file-{}-{format:?}", std::process::id()));
        let read = k.session().read(&ExchangeSource::File { path: missing.clone() }, format, &NeverStop);
        if read != Err(ExchangeError::FileMissing { path: missing }) {
            wrong.push(format!("{format:?}: a missing file read as {read:?}"));
        }
        let rubbish = b"this is not a file of the format\n".to_vec();
        let path = on_disk(&format!("not-a-file-{format:?}.txt"), &rubbish);
        for source in [ExchangeSource::Bytes { bytes: Arc::from(rubbish.clone()) }, ExchangeSource::File { path }] {
            let read = k.session().read(&source, format, &NeverStop);
            let refused = matches!(
                read,
                Err(ExchangeError::NotReadable { format: f } | ExchangeError::NothingInside { format: f })
                    if f == format
            );
            if !refused {
                wrong.push(format!("{format:?}: rubbish read as {read:?}"));
            }
        }
        let empty = k.session().write(&ExportTree::default(), format, LengthUnit::Millimetre);
        if empty != Err(ExchangeError::NothingToWrite) {
            wrong.push(format!("{format:?}: an empty write gave {empty:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The STEP example shipped with the program: a table of a CNC machine.
const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/Table_CNC_WORK.stp");

/// THE SHIPPED STEP EXAMPLE READS: at least one solid, more than 100 faces over them, every solid with faces of its own
/// and points to stand in.
#[test]
fn the_shipped_step_example_reads_into_solids_with_faces() {
    let mut k = Kernel::new();
    let path = PathBuf::from(EXAMPLE);
    assert!(path.exists(), "the shipped example {EXAMPLE} is not there");
    let tree =
        k.session().read(&ExchangeSource::File { path }, ExactFormat::Step, &NeverStop).expect("the example reads");
    assert!(!tree.solids.is_empty(), "the example read as no solid");
    let faces: u32 = tree.solids.iter().map(|s| s.faces).sum();
    assert!(faces > 100, "a real part has many faces, the example {faces}");
    let bare = tree.solids.iter().filter(|s| s.faces == 0 || s.bounds == Box3::Empty).count();
    assert_eq!(bare, 0, "{bare} solids of the example came with no faces or no points");
}

/// THE STEP OF A FRAME READS: `Rama.stp` (AP242 of a converter, millimetres, 66 products, 57 solids) read
/// whole - its tree and its solids, none refused. What the kernel noted is said when it is refused. Reported
/// behaviour: STEP files that 0.1.1 imported, this one among them, were refused as not STEP. A private sample: passed
/// over where it is not here.
#[test]
fn the_owners_step_of_a_frame_reads() {
    let Some(path) = crate::private_samples::sample("Rama.stp") else { return };
    let mut k = Kernel::new();
    let read = k.session().read(&ExchangeSource::File { path }, ExactFormat::Step, &NeverStop);
    let notes = k.notes();
    let solids = read.as_ref().map(|tree| tree.solids.len());
    assert!(matches!(solids, Ok(n) if n > 0), "Rama.stp read as {solids:?}; the kernel noted {notes:#?}");
}
