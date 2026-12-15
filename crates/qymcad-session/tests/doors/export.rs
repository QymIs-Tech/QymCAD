//! A mesh file written at the detail the person chose; an export writes each body by the shape it has.

use std::path::Path;

use qymcad_io::{FormatId, NoSideFiles, ReadLimits, TreeIndex, read_mesh};
use qymcad_math::{Length, Point2};
use qymcad_phrase::{Arg, MessageKey, key};
use qymcad_rebuild::{BodyKey, ExportTarget};
use qymcad_session::{
    ExportAsk, FileOutcome, FileRequest, FilesExportAsk, MeshDeflection, MeshDetail, NamedBytes, ShownNames,
    SketchExportAsk,
};

use crate::bench::{Bench, Circle};

/// How many triangles the STL file at `path` holds.
fn triangles_in(path: &Path) -> usize {
    let bytes = std::fs::read(path).expect("the file written");
    let tree = read_mesh(&bytes, FormatId::Stl, &ReadLimits::STANDARD, &NoSideFiles).expect("an STL");
    (0..tree.nodes().len())
        .filter_map(|place| tree.piece_of(TreeIndex { place }))
        .map(|p| p.mesh.triangles().len())
        .sum()
}

/// A deflection of `mm`.
fn deflection(mm: f64) -> MeshDetail {
    MeshDetail::Deflection(MeshDeflection::new(Length::mm(mm)).expect("a deflection"))
}

/// A cylinder written as shown holds the triangles the view shows; written at a deflection, a finer one holds more
/// triangles than a coarser one; a deflection that no tessellation meets is not one.
#[test]
fn a_mesh_file_is_written_at_the_detail_chosen() {
    let mut bench = Bench::new("export-detail");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
    let node = bench.extrude(sketch, 10.0);
    bench.settle();
    let shown = bench.session.read().derived().body(BodyKey::own(node)).expect("built").built.mesh().triangles().len();
    let folder = bench.folder();
    let mut written = Vec::new();
    for (index, detail) in [MeshDetail::AsShown, deflection(0.2), deflection(0.005)].into_iter().enumerate() {
        let to = folder.join(format!("cylinder-{index}.stl"));
        let ask = ExportAsk {
            target: ExportTarget::Everything,
            format: FormatId::Stl,
            to: to.clone(),
            names: ShownNames::default(),
            detail,
        };
        assert!(matches!(bench.session.file(FileRequest::Export(ask)), FileOutcome::Started(_)), "{detail:?}");
        bench.settle();
        written.push(triangles_in(&to));
    }
    assert_eq!(written[0], shown, "as shown: {written:?}");
    assert!(written[2] > written[1], "finer holds more: {written:?}");
    for wrong in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(MeshDeflection::new(Length::mm(wrong)), None, "{wrong}");
    }
}

/// EVERY DETAIL A MESH FILE IS OFFERED AT IS A DEFLECTION THE RULE TAKES, coarsest first: each preset's length passes
/// `MeshDeflection::new` as the very deflection, and each is finer than the one before it.
#[test]
fn every_detail_offered_is_a_deflection_the_rule_takes_coarsest_first() {
    let mut before = f64::INFINITY;
    for preset in qymcad_session::MESH_PRESETS {
        let length = preset.deflection.length();
        assert_eq!(MeshDeflection::new(length), Some(preset.deflection), "{length:?}");
        assert!(length.mm < before, "{length:?} after {before}");
        before = length.mm;
    }
}

/// What an export of one sketch wrote: its edges, and how many of them are straight.
#[derive(Debug, PartialEq, Eq)]
struct SketchDrawn {
    edges: usize,
    lines: usize,
}

/// The released export of every sketch of one example file.
struct FileDrawn {
    file: String,
    sketches: Vec<SketchDrawn>,
}

/// What a row of the released table says was written: the numbers after `edges` and after `line`.
fn drawn_in(row: &str) -> SketchDrawn {
    let words: Vec<&str> = row.split(' ').collect();
    let after = |word: &str| -> usize {
        let at = words.iter().position(|w| *w == word).unwrap_or_else(|| panic!("no {word} in {row}"));
        words.get(at + 1).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no number after {word} in {row}"))
    };
    SketchDrawn { edges: after("edges"), lines: after("line") }
}

/// The released table (`released_sketch_exports.txt`, written by the stand of the released program running its tree
/// menu's export on each sketch of the four examples), by file.
fn released_drawings() -> Vec<FileDrawn> {
    let table = include_str!("released_sketch_exports.txt");
    let mut files: Vec<FileDrawn> = Vec::new();
    for row in table.lines() {
        if let Some(file) = row.strip_prefix("file ") {
            files.push(FileDrawn { file: file.to_owned(), sketches: Vec::new() });
        } else if row.starts_with("sketch ") {
            files.last_mut().expect("a file before its sketches").sketches.push(drawn_in(row));
        }
    }
    files
}

/// A DRAWING OF A SKETCH WRITES WHAT THE RELEASED EXPORT WROTE: the edges of its contours, a curve cut by its
/// neighbours as its pieces, a piece two contours share once for each, no curve outside a contour. Every sketch of the
/// four examples, against the released export of the same file: the count of edges and of straight ones, sketch by
/// sketch in the order the file keeps them.
#[test]
fn a_drawing_of_a_sketch_of_an_example_holds_the_edges_the_released_export_wrote() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures");
    let mut wrong = Vec::new();
    for FileDrawn { file, sketches: released } in released_drawings() {
        let mut bench = Bench::new(&format!("drawing-{file}"));
        let copy = bench.folder().join(&file);
        std::fs::copy(fixtures.join(&file), &copy).expect("a copy of the example");
        assert!(matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)), "{file}");
        bench.settle();
        let read = bench.session.read();
        let ours: Vec<SketchDrawn> = read
            .doc()
            .sketches()
            .iter()
            .map(|sketch| {
                let curves = read.drawing_curves(sketch.id);
                SketchDrawn {
                    edges: curves.len(),
                    lines: curves.iter().filter(|c| matches!(c, qymcad_curve2::Curve::Line(_))).count(),
                }
            })
            .collect();
        if ours != released {
            wrong.push(format!("{file}:\n  released {released:?}\n  ours     {ours:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// AN EXPORT WRITES A BODY OF A MESH BROUGHT IN AS ITS MESH AND A BUILT ONE AS ITS SHAPE: a block built in the part and
/// a block of an STL brought in as a part of its own; the export of everything writes the built block by its exact
/// shape and the block of the STL, which has none, by its mesh.
#[test]
fn an_export_writes_a_mesh_brought_in_as_its_mesh_and_a_built_body_as_its_shape() {
    let mut bench = Bench::new("export-kinds");
    let built = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let file = crate::import::block_stl(&bench.folder());
    let landed = crate::import_sources::land(&mut bench, qymcad_session::ImportFrom::File(file));
    assert_eq!(landed.len(), 1, "GUARD: the STL lands as one part");
    let read = bench.session.read();
    let everything = qymcad_rebuild::export_set(&read.doc(), read.derived(), ExportTarget::Everything);
    let shape_of = |owner| everything.items.iter().find(|i| i.owner == owner).map(|i| i.shape);
    let mut faults = Vec::new();
    let part = read.derived().body(BodyKey::own(built)).map(|b| b.owner);
    if part.and_then(shape_of) != Some(qymcad_rebuild::ExportShape::Exact) {
        faults.push(format!("the built block is written as {:?}", part.and_then(shape_of)));
    }
    if shape_of(landed[0]) != Some(qymcad_rebuild::ExportShape::Mesh) {
        faults.push(format!("the block of the STL is written as {:?}", shape_of(landed[0])));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART AND ITS CLONE GO OUT AS ONE MESH PLACED TWICE: a block 20 x 20 x 10 in a part and a clone of the part beside
/// it, written to a glTF; the file holds the block's mesh once and places it twice, as a mesh file that can hold a
/// mesh once is written, the clone a repeat of its source. Red before: the clone went out as a
/// second mesh.
#[test]
fn a_part_and_its_clone_go_out_as_one_mesh_placed_twice() {
    let mut bench = Bench::new("export-clone");
    let part = bench.part();
    let _block = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let root = bench.root();
    bench.in_root();
    let _clone =
        bench.run(&qymcad_ops::OpRequest::Assembly(qymcad_ops::AssemblyOp::Clone(qymcad_ops::CloneComponent {
            source: part,
            into: root,
        })));
    bench.settle();
    let to = bench.folder().join("clone.glb");
    let ask = ExportAsk {
        target: ExportTarget::Everything,
        format: FormatId::Glb,
        to: to.clone(),
        names: ShownNames::default(),
        detail: MeshDetail::AsShown,
    };
    assert!(matches!(bench.session.file(FileRequest::Export(ask)), FileOutcome::Started(_)));
    bench.settle();
    let text = String::from_utf8_lossy(&std::fs::read(&to).expect("the file written")).into_owned();
    let meshes = text.matches("\"primitives\"").count();
    let placed = text.matches("\"mesh\"").count();
    assert!(meshes == 1 && placed == 2, "the glTF holds {meshes} meshes placed {placed} times, not one placed twice");
}

/// AN EXPORT NAMED WITHOUT ITS EXTENSION IS WRITTEN WITH IT: a block exported in every format that writes bodies, and
/// a square of a sketch in every drawing format, under
/// a name typed bare, lands in a file of the format's first extension and nothing lands under the bare name; a name
/// typed with an extension of the format, in any case, lands as typed.
#[test]
fn an_export_named_without_its_extension_is_written_with_it() {
    let mut bench = Bench::new("export-named");
    let _block = bench.block(qymcad_math::Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    let mut faults = Vec::new();
    let written = qymcad_io::FORMATS.iter().filter(|format| {
        matches!(format.writes, Some(qymcad_io::Writes::Exact | qymcad_io::Writes::Mesh | qymcad_io::Writes::Drawing))
    });
    for format in written {
        let Some(first) = format.extensions.first() else { continue };
        let bare = bench.folder().join(format!("bare-{first}"));
        let lands = bench.folder().join(format!("bare-{first}.{first}"));
        let upper = bench.folder().join(format!("upper.{}", first.to_ascii_uppercase()));
        for to in [&bare, &upper] {
            let request = if format.writes == Some(qymcad_io::Writes::Drawing) {
                FileRequest::ExportSketch(SketchExportAsk { sketch, format: format.id, to: to.clone() })
            } else {
                FileRequest::Export(ExportAsk {
                    target: ExportTarget::Everything,
                    format: format.id,
                    to: to.clone(),
                    names: ShownNames::default(),
                    detail: MeshDetail::AsShown,
                })
            };
            if !matches!(bench.session.file(request), FileOutcome::Started(_)) {
                faults.push(format!("{}: the export to {} did not start", format.name, to.display()));
            }
            bench.settle();
        }
        if !lands.is_file() || bare.exists() {
            faults.push(format!(
                "{}: a bare name landed at {} and not at {}",
                format.name,
                bare.display(),
                lands.display()
            ));
        }
        if !upper.is_file() {
            faults.push(format!("{}: {} is not written as typed", format.name, upper.display()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// SEVERAL FILES ARE WRITTEN INTO ONE FOLDER, each with its own bytes, over a file of its name and beside the others;
/// the one that cannot be written stops the export and says how many stand before it, wherever it stands among them.
#[test]
fn several_files_are_written_into_one_folder_and_a_failed_one_says_how_many_stand_before_it() {
    const COUNT: usize = 3;
    let mut bench = Bench::new("export-files");
    let mut faults = Vec::new();
    // the place of the file that cannot be written; past the last, every one can
    for blocked in 0..=COUNT {
        let folder = bench.folder().join(format!("programs-{blocked}"));
        std::fs::create_dir_all(&folder).expect("the folder");
        std::fs::write(folder.join("00.nc"), "old").expect("a file of the name of the first");
        std::fs::write(folder.join("notes.txt"), "kept").expect("a file beside");
        let name = |place: usize| format!("{place:02}.nc");
        if blocked < COUNT {
            // a folder of the name of a file: no file is renamed over it
            let _old = std::fs::remove_file(folder.join(name(blocked)));
            std::fs::create_dir_all(folder.join(name(blocked)).join("inside")).expect("a folder in the way");
        }
        let bytes = |place: usize| format!("program {place}").into_bytes();
        let files = (0..COUNT).map(|place| NamedBytes { name: name(place), bytes: bytes(place) }).collect();
        let ask = FilesExportAsk { files, folder: folder.clone() };
        let started = bench.session.file(FileRequest::ExportFiles(ask));
        assert!(matches!(started, FileOutcome::Started(_)), "the export did not start");
        bench.settle();
        for place in 0..blocked.min(COUNT) {
            if std::fs::read(folder.join(name(place))).ok() != Some(bytes(place)) {
                faults.push(format!("{blocked}: the file {place} does not hold its bytes"));
            }
        }
        for place in blocked + 1..COUNT {
            if folder.join(name(place)).is_file() && place != 0 {
                faults.push(format!("{blocked}: the file {place} is written after the one that failed"));
            }
        }
        if std::fs::read(folder.join("notes.txt")).ok().as_deref() != Some(b"kept") {
            faults.push(format!("{blocked}: a file beside is touched"));
        }
        // all written: their count is said; else how many stand before the one that failed
        let failed = blocked < COUNT;
        let words = if failed { key!("session-files-not-all") } else { key!("session-files-written") };
        let arg = if failed { "written" } else { "count" };
        let said = bench.session.read().board().history().last().map(|told| told.notice.phrase.clone());
        let counted = said.as_ref().is_some_and(|phrase| {
            phrase.key == MessageKey::Builtin(words)
                && phrase.args.iter().any(|given| given.name == arg && given.value == Arg::count(blocked))
        });
        if !counted {
            faults.push(format!("{blocked}: said {said:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
