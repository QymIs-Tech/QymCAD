//! Every reader fed spoiled bytes refuses with its own problem, never a crash, never an allocation past what the file
//! holds. A file of every format the program reads (each written by its own writer, or as the format's text where it
//! has none) is spoiled by generated changes - bytes flipped, set, cut off, inserted, a run repeated - and the result
//! is fed to EVERY reader, its own and all the others. Each read must end: in a tree or a drawing, or in a refusal that
//! names the format it was read as (a reader never answers with another format's problem). A panic fails the case and
//! is shrunk; an allocation the bytes do not hold would abort the process or show in the peak of its address space,
//! which is measured around the whole run.
//!
//! A binary of its own: the peak of the address space is the process's, so no other check may run beside it.

use std::io::{Cursor, Write as _};

use proptest::prelude::*;
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use qymcad_doc::{ComponentKind, ComponentRec, Document, Grounding, IdAlloc, Name, Producer, Visibility, to_file};
use qymcad_io::{
    Bundle, BundleKind, FileRefusal, FileUnitSeen, FormatId, MeshNode, MeshPiece, MeshTree, NoSideFiles, NodeContent,
    ReadLimits, Writing, read_bundle, read_drawing, read_mesh, write_bundle, write_drawing, write_mesh,
};
use qymcad_math::{Angle, Placement, Point2, Point3, Rgb, Vec3};
use qymcad_mesh::{Mesh, Triangle};

/// A file of one format, sound.
struct Seed {
    format: FormatId,
    bytes: Vec<u8>,
}

/// A tree of two coloured tetrahedra in a group and one at the top.
fn tree() -> MeshTree {
    let tetra = |at: f64| {
        let p = |x: f64, y: f64, z: f64| Point3 { x: x + at, y, z };
        let verts = vec![p(0.0, 0.0, 0.0), p(5.0, 0.0, 0.0), p(0.0, 5.0, 0.0), p(0.0, 0.0, 5.0)];
        let tris = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]].into_iter().map(Triangle::from).collect();
        Mesh::new(verts, tris).expect("a tetrahedron")
    };
    let piece = |mesh: Mesh, r: u8| {
        NodeContent::Piece(MeshPiece { mesh, colour: Some(Rgb { r, g: 40, b: 90 }), triangle_colours: Vec::new() })
    };
    let nodes = vec![
        MeshNode {
            name: Some("Frame".to_owned()),
            parent: None,
            place: Placement::shift(Vec3 { x: 1.0, y: 2.0, z: 3.0 }),
            content: NodeContent::Group,
        },
        MeshNode {
            name: Some("Left".to_owned()),
            parent: Some(qymcad_io::TreeIndex { place: 0 }),
            place: Placement::IDENTITY,
            content: piece(tetra(0.0), 200),
        },
        MeshNode {
            name: Some("Loose".to_owned()),
            parent: None,
            place: Placement::IDENTITY,
            content: piece(tetra(9.0), 10),
        },
    ];
    MeshTree::new(nodes, FileUnitSeen::NotStated).expect("a tree")
}

/// An entity of an IGES file: its type and its parameters.
struct IgesEntity {
    typ: &'static str,
    params: &'static str,
}

/// An IGES drawing of a line and a quarter arc.
fn iges() -> Vec<u8> {
    let entities = [
        IgesEntity { typ: "110", params: "110,0.,0.,0.,10.,0.,0.;" },
        IgesEntity { typ: "100", params: "100,0.,20.,0.,25.,0.,20.,5.;" },
    ];
    let mut lines = vec![format!("{:<72}S{:>7}", "", 1)];
    let global = "1H,,1H;,,,,,,,,,,,,2,2HMM;";
    lines.push(format!("{global:<72}G{:>7}", 1));
    let mut directory = Vec::new();
    let mut parameters = Vec::new();
    for (k, IgesEntity { typ, params }) in entities.iter().enumerate() {
        let de = 2 * k + 1;
        let first = parameters.len() + 1;
        parameters.push(format!("{params:<64}{de:>8}P{:>7}", parameters.len() + 1));
        let field = |v: &str| format!("{v:>8}");
        let head: String = [*typ, &first.to_string(), "0", "0", "0", "0", "0", "0"].iter().map(|v| field(v)).collect();
        directory.push(format!("{head}00000000D{de:>7}"));
        let tail: String = [*typ, "0", "0", "1", "0"].iter().map(|v| field(v)).collect();
        directory.push(format!("{tail:<72}D{:>7}", de + 1));
    }
    lines.extend(directory);
    lines.extend(parameters);
    lines.push(format!("{:<72}T{:>7}", "S      1G      1", 1));
    (lines.join("\n") + "\n").into_bytes()
}

/// A project bundle of an empty assembly.
fn bundle() -> Vec<u8> {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: Name::Given("Root".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let doc = Document::new(root).expect("a root assembly");
    let document = to_file(&doc, &Producer { build: "fuzz".to_owned() }, &ids);
    let bundle = Bundle {
        kind: BundleKind::Project,
        document,
        cache: None,
        part: None,
        thumbnail: None,
        upgraded: None,
        kept: None,
        names: None,
    };
    write_bundle(&bundle, Writing::default()).expect("a bundle")
}

/// A zipped AMF: the AMF writer's text in a package.
fn zipped(text: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("part.amf", zip::write::SimpleFileOptions::default()).expect("an entry");
    zip.write_all(text).expect("the text");
    zip.finish().expect("a package").into_inner()
}

fn seeds() -> Vec<Seed> {
    let tree = tree();
    let mesh = |format: FormatId| Seed { format, bytes: write_mesh(&tree, format).expect("written") };
    let curves = vec![
        qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 {
            from: Point2 { x: 0.0, y: 0.0 },
            to: Point2 { x: 20.0, y: 5.0 },
        }),
        qymcad_curve2::Curve::Round(qymcad_curve2::Arc2 {
            centre: Point2 { x: 10.0, y: 10.0 },
            radius: 4.0,
            start: Angle::ZERO,
            sweep: qymcad_curve2::Sweep::Part(Angle::degrees(120.0)),
        }),
    ];
    let drawing = |format: FormatId| Seed { format, bytes: write_drawing(&curves, format).expect("written") };
    let amf = write_mesh(&tree, FormatId::Amf).expect("written");
    let text_stl = b"solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\n\
                     endfacet\nendsolid a\n"
        .to_vec();
    let text_ply = b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n\
                     property uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\n\
                     property list uchar int vertex_indices\nend_header\n0 0 0 1 2 3\n1 0 0 4 5 6\n0 1 0 7 8 9\n3 0 1 2\n"
        .to_vec();
    vec![
        mesh(FormatId::Stl),
        Seed { format: FormatId::Stl, bytes: text_stl },
        mesh(FormatId::Obj),
        mesh(FormatId::Ply),
        Seed { format: FormatId::Ply, bytes: text_ply },
        mesh(FormatId::Glb),
        mesh(FormatId::ThreeMf),
        Seed { format: FormatId::Amf, bytes: zipped(&amf) },
        Seed { format: FormatId::Amf, bytes: amf },
        drawing(FormatId::Dxf),
        drawing(FormatId::Svg),
        Seed { format: FormatId::Iges, bytes: iges() },
        Seed { format: FormatId::Qcad, bytes: bundle() },
    ]
}

/// One change of the bytes, its place a share of the length so it lands inside whatever the length is.
#[derive(Clone, Debug)]
enum Spoil {
    /// A bit of a byte turned over.
    Flip { at: f64, bit: u8 },
    /// A byte set to a value, the edges of the integer types among them.
    Set { at: f64, value: u8 },
    /// The file cut off.
    Cut { at: f64 },
    /// Bytes put in.
    Insert { at: f64, bytes: Vec<u8> },
    /// A run of the file repeated in place.
    Repeat { at: f64, length: usize, times: usize },
    /// Four bytes set to the edge of a 32-bit count.
    Count { at: f64, value: u32 },
}

fn spoil() -> impl Strategy<Value = Spoil> {
    let at = 0.0f64..1.0;
    prop_oneof![
        3 => (at.clone(), 0u8..8).prop_map(|(at, bit)| Spoil::Flip { at, bit }),
        3 => (at.clone(), prop_oneof![Just(0u8), Just(0xFF), Just(0x7F), Just(0x80), Just(b'-'), Just(b'9'), any::<u8>()])
            .prop_map(|(at, value)| Spoil::Set { at, value }),
        1 => at.clone().prop_map(|at| Spoil::Cut { at }),
        2 => (at.clone(), proptest::collection::vec(any::<u8>(), 1..16)).prop_map(|(at, bytes)| Spoil::Insert { at, bytes }),
        1 => (at.clone(), 1usize..64, 1usize..64).prop_map(|(at, length, times)| Spoil::Repeat { at, length, times }),
        2 => (at, prop_oneof![Just(u32::MAX), Just(0x8000_0000), Just(0x7FFF_FFFF), Just(4_000_000_000), any::<u32>()])
            .prop_map(|(at, value)| Spoil::Count { at, value }),
    ]
}

/// The place a share of the length names.
fn place(at: f64, length: usize) -> usize {
    let length32 = u32::try_from(length).expect("a small file");
    let picked = (at * f64::from(length32)).floor();
    usize::try_from(qymcad_value::count_of(picked, qymcad_value::CountRange { min: 0, max: length32 }).unwrap_or(0))
        .expect("a place")
        .min(length)
}

/// The bytes after the changes.
fn spoiled(seed: &[u8], spoils: &[Spoil]) -> Vec<u8> {
    let mut bytes = seed.to_vec();
    for s in spoils {
        let len = bytes.len();
        match s {
            Spoil::Flip { at, bit } => {
                if let Some(b) = bytes.get_mut(place(*at, len)) {
                    *b ^= 1 << bit;
                }
            }
            Spoil::Set { at, value } => {
                if let Some(b) = bytes.get_mut(place(*at, len)) {
                    *b = *value;
                }
            }
            Spoil::Cut { at } => bytes.truncate(place(*at, len)),
            Spoil::Insert { at, bytes: extra } => {
                let k = place(*at, len);
                bytes.splice(k..k, extra.iter().copied());
            }
            Spoil::Repeat { at, length, times } => {
                let k = place(*at, len);
                let run: Vec<u8> = bytes.get(k..(k + length).min(len)).unwrap_or_default().to_vec();
                let more: Vec<u8> = run.iter().copied().cycle().take(run.len() * times).collect();
                bytes.splice(k..k, more);
            }
            Spoil::Count { at, value } => {
                let k = place(*at, len);
                for (j, b) in value.to_le_bytes().into_iter().enumerate() {
                    if let Some(slot) = bytes.get_mut(k + j) {
                        *slot = b;
                    }
                }
            }
        }
    }
    bytes
}

/// The format a refusal names, where it names one.
fn named_format(refusal: &FileRefusal) -> Option<FormatId> {
    match refusal {
        FileRefusal::NotThisFormat { format }
        | FileRefusal::NotReadHere { format }
        | FileRefusal::NotWrittenHere { format }
        | FileRefusal::Truncated { format }
        | FileRefusal::Broken { format, .. }
        | FileRefusal::NotFinite { format, .. }
        | FileRefusal::IndexOutOfRange { format, .. }
        | FileRefusal::TooDeep { format, .. }
        | FileRefusal::Empty { format }
        | FileRefusal::UnknownUnit { format, .. } => Some(*format),
        FileRefusal::TooMany { .. }
        | FileRefusal::Schema { .. }
        | FileRefusal::SideFile { .. }
        | FileRefusal::Mesh { .. }
        | FileRefusal::Tree { .. }
        | FileRefusal::Document { .. }
        | FileRefusal::EmptyOverFull { .. }
        | FileRefusal::Disk { .. } => None,
    }
}

/// The formats read here, each by its door.
const READ: [FormatId; 11] = [
    FormatId::Stl,
    FormatId::Obj,
    FormatId::Ply,
    FormatId::Glb,
    FormatId::ThreeMf,
    FormatId::Amf,
    FormatId::Dxf,
    FormatId::Svg,
    FormatId::Iges,
    FormatId::Qcad,
    FormatId::Qpart,
];

/// The read of `bytes` as `format`: `Ok` for a tree, a drawing or a bundle; the refusal otherwise.
fn read_as(bytes: &[u8], format: FormatId) -> Result<(), FileRefusal> {
    match format {
        FormatId::Dxf | FormatId::Svg | FormatId::Iges => read_drawing(bytes, format, &ReadLimits::STANDARD).map(drop),
        FormatId::Qcad | FormatId::Qpart => read_bundle(bytes, &ReadLimits::STANDARD).map(drop),
        FormatId::Stl
        | FormatId::Obj
        | FormatId::Ply
        | FormatId::Glb
        | FormatId::ThreeMf
        | FormatId::Amf
        | FormatId::Step => read_mesh(bytes, format, &ReadLimits::STANDARD, &NoSideFiles).map(drop),
    }
}

/// Whether a refusal of a read as `format` names that format, or none: a bundle names the project either way.
fn its_own(refusal: &FileRefusal, format: FormatId) -> bool {
    match named_format(refusal) {
        None => true,
        Some(named) if matches!(format, FormatId::Qcad | FormatId::Qpart) => {
            matches!(named, FormatId::Qcad | FormatId::Qpart)
        }
        Some(named) => named == format,
    }
}

/// The peak of the process's address space, in bytes, where the system tells it.
fn peak() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmPeak:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// How far the peak of the address space may grow over the whole run: the readers hold a few tens of times the bytes
/// of a file of a few kilobytes, and the run's own tables; a reservation by a count the file does not hold (billions
/// of items) is past it by orders.
const PEAK_GROWTH: u64 = 512 << 20;

/// A spoiled file: which seed, and what spoiled it.
#[derive(Clone, Debug)]
struct Fuzzed {
    seed: usize,
    spoils: Vec<Spoil>,
}

#[test]
fn every_reader_fed_spoiled_bytes_refuses_with_its_own_problem() {
    let seeds = seeds();
    for seed in &seeds {
        read_as(&seed.bytes, seed.format).unwrap_or_else(|r| panic!("the seed of {:?} reads: {r:?}", seed.format));
    }
    let before = peak();
    let cases = match std::env::var("QYMCAD_TIER").ok().as_deref() {
        Some("full" | "time") => 2048,
        Some("release") => 16_384,
        Some(_) | None => 512,
    };
    let strategy =
        (0..seeds.len(), proptest::collection::vec(spoil(), 1..6)).prop_map(|(seed, spoils)| Fuzzed { seed, spoils });
    let mut runner = TestRunner::new(Config { cases, failure_persistence: None, ..Config::default() });
    let result = runner.run(&strategy, |fuzzed| {
        let seed = &seeds[fuzzed.seed];
        let bytes = spoiled(&seed.bytes, &fuzzed.spoils);
        for format in READ {
            if let Err(refusal) = read_as(&bytes, format)
                && !its_own(&refusal, format)
            {
                return Err(TestCaseError::fail(format!(
                    "a {:?} file spoiled, read as {format:?}, refused with another format's problem: {refusal:?}",
                    seed.format
                )));
            }
        }
        Ok(())
    });
    if let Err(failure) = result {
        panic!("a spoiled file: {failure}");
    }
    if let (Some(before), Some(after)) = (before, peak()) {
        assert!(
            after.saturating_sub(before) <= PEAK_GROWTH,
            "the address space grew by {} MiB reading files of a few kilobytes",
            (after - before) >> 20
        );
    }
}
