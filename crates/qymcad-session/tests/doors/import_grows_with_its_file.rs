//! THE WORK OF AN IMPORT GROWS WITH ITS FILE AND NO FASTER: a file twice as big - a relief of an STL, the shapes of a
//! DXF, the solids of a STEP - is read, landed and rebuilt by at most two and a half times the work, every kind counted
//! ([`qymcad_math::work`]). A step that walks the whole of the file for each piece of it does four times the work, and
//! that is what makes a file of a hundred megabytes hang where one of a megabyte opens at once.

use std::path::{Path, PathBuf};

use qymcad_curve2::{Curve, Segment2};
use qymcad_io::{FileUnit, FormatId};
use qymcad_math::work::WorkDone;
use qymcad_math::{Point2, Point3, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_rebuild::ExportTarget;
use qymcad_session::{
    ExportAsk, FileOutcome, FileRequest, ImportFrom, MeshDetail, PendingAnswer, PendingLanding, PendingQuestion,
    SeatAnswer, ShownNames,
};

use crate::bench::{Bench, Block, work_of};

/// How many pieces the smaller file of each kind holds; the bigger holds twice as many.
const PIECES: usize = 24;
/// The most the work may grow, times ten, as the file doubles: twice is the file itself, the rest is what a tree of
/// boxes adds.
const MOST_TENTHS: u64 = 25;
/// Work below which a kind says nothing of how it grows: a step done a handful of times whatever the file.
const COUNTED: u64 = 200;

/// A relief of `pieces` x 24 squares of 1 mm as an STL.
fn relief(folder: &Path, pieces: usize) -> PathBuf {
    let at = |x: usize, y: usize| {
        let (x, y) = (count(x), count(y));
        Point3 { x, y, z: (x * 0.7).sin() + (y * 0.4).cos() }
    };
    let squares = (0..pieces).flat_map(|x| (0..PIECES).map(move |y| (x, y)));
    let triangles: Vec<Triangle3> = squares
        .flat_map(|(x, y)| {
            let [a, b, c, d] = [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)];
            [Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [a, c, d] }]
        })
        .collect();
    crate::import::stl_of(folder, "relief.stl", &triangles)
}

/// `n` as a coordinate.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).expect("a small count"))
}

/// `pieces` closed shapes of twelve lines apart as a DXF.
fn shapes(folder: &Path, pieces: usize) -> PathBuf {
    let corner = |piece: usize, k: usize| {
        let turn = std::f64::consts::TAU * count(k % 12) / 12.0;
        let radius = if k.is_multiple_of(2) { 4.0 } else { 3.0 };
        Point2 { x: count(piece) * 10.0 + radius * turn.cos(), y: radius * turn.sin() }
    };
    let sides: Vec<Curve> = (0..pieces)
        .flat_map(|piece| (0..12).map(move |k| (piece, k)))
        .map(|(piece, k)| Curve::Line(Segment2 { from: corner(piece, k), to: corner(piece, k + 1) }))
        .collect();
    let path = folder.join("shapes.dxf");
    let bytes = qymcad_io::write_drawing(&sides, FormatId::Dxf).expect("the DXF is written");
    std::fs::write(&path, bytes).expect("the file written");
    path
}

/// `pieces` blocks, no two of one size, as a STEP.
pub(crate) fn solids(folder: &Path, pieces: usize) -> PathBuf {
    let mut bench = Bench::new(&format!("grows-step-source-{pieces}"));
    for piece in 0..pieces {
        let _block = bench.box_primitive(Block {
            size: Vec3 { x: 5.0, y: 5.0, z: 5.0 + count(piece) * 0.1 },
            at: Vec3 { x: count(piece) * 10.0, y: 0.0, z: 0.0 },
            combine: qymcad_doc::Combine::NewBody,
        });
    }
    bench.settle();
    let to = folder.join("solids.step");
    let ask = ExportAsk {
        target: ExportTarget::Everything,
        format: FormatId::Step,
        to: to.clone(),
        names: ShownNames::default(),
        detail: MeshDetail::AsShown,
    };
    assert!(matches!(bench.session.file(FileRequest::Export(ask)), FileOutcome::Started(_)), "the export");
    bench.settle();
    to
}

/// A kind of file: what it is called here and what writes one of so many pieces into a folder.
#[derive(Clone, Copy)]
struct Kind {
    name: &'static str,
    write: fn(&Path, usize) -> PathBuf,
}

/// The work of bringing a file of `kind` in and settling, its plane answered with XY and its unit with millimetres.
fn brought_in(kind: Kind, pieces: usize) -> WorkDone {
    let Kind { name, write } = kind;
    let mut bench = Bench::new(&format!("grows-{name}-{pieces}"));
    let file = write(&bench.folder(), pieces);
    let work = work_of(|| {
        let started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
        assert!(matches!(started, FileOutcome::Started(_)), "{name}: {started:?}");
        bench.settle();
        let asked = bench.session.read().pending().map(PendingLanding::question);
        if let Some(asked) = asked {
            let part = bench.session.read().doc().root();
            let seat = qymcad_ops::SketchSeat::World(qymcad_doc::BasePlane::Xy);
            let answer = match asked {
                PendingQuestion::Seat => PendingAnswer::Seat(SeatAnswer { seat, part }),
                PendingQuestion::Scale(_) => PendingAnswer::Unit(FileUnit::Millimetre),
            };
            let _landed = bench.session.answer(answer);
            bench.settle();
        }
    });
    let read = bench.session.read();
    let laid: usize = read.doc().sketches().iter().map(|sketch| sketch.entities.len()).sum();
    assert!(!read.derived().bodies().is_empty() || laid >= pieces * 12, "GUARD: {name} landed nothing");
    work
}

#[test]
fn a_file_twice_as_big_is_brought_in_by_twice_the_work() {
    let kinds = [
        Kind { name: "stl", write: relief },
        Kind { name: "dxf", write: shapes },
        Kind { name: "step", write: solids },
    ];
    let mut faults = Vec::new();
    for kind in kinds {
        let small = brought_in(kind, PIECES);
        let big = brought_in(kind, PIECES * 2);
        for grown in big.grown_past(small, 0) {
            if grown.larger > COUNTED && grown.larger * 10 > grown.smaller * MOST_TENTHS {
                faults.push(format!("{}: {:?} {} -> {}", kind.name, grown.work, grown.smaller, grown.larger));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
