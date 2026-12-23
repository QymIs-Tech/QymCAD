//! A model file whose unit is asked: shown at every factor tried before the answer, and its format's unit remembered.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::ValueInput;
use qymcad_io::{FileUnit, FormatId};
use qymcad_math::{Point2, Point3, Rgb, Vec2, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_ops::ImportScale;
use qymcad_session::{
    Factors, FileOutcome, ImportFrom, ImportUnits, ModelSize, OpOutcome, PendingAnswer, PendingLanding,
    PendingQuestion, unit_by_factor,
};

use crate::bench::Bench;

/// `triangles` as the ASCII STL file `name` in `folder`, its solid named by the file, a format that names no unit; each
/// triangle wound as given.
pub(crate) fn stl_of(folder: &Path, name: &str, triangles: &[Triangle3]) -> PathBuf {
    let solid = name.trim_end_matches(".stl");
    let mut text = format!("solid {solid}\n");
    for triangle in triangles {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for at in triangle.corners {
            let _written = writeln!(text, "vertex {} {} {}", at.x, at.y, at.z);
        }
        text.push_str("endloop\nendfacet\n");
    }
    let _closed = writeln!(text, "endsolid {solid}");
    let path = folder.join(name);
    std::fs::write(&path, text).expect("the file written");
    path
}

/// A block 40 x 30 x 10 as an ASCII STL file; twelve triangles wound outwards.
pub(crate) fn block_stl(folder: &Path) -> PathBuf {
    block_stl_as(folder, "block.stl")
}

/// The block of [`block_stl`] as the file `name` in `folder`.
pub(crate) fn block_stl_as(folder: &Path, name: &str) -> PathBuf {
    let corner = |x: f64, y: f64, z: f64| Point3 { x: x * 40.0, y: y * 30.0, z: z * 10.0 };
    let quads = [
        [corner(0.0, 0.0, 0.0), corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 0.0, 0.0)],
        [corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), corner(1.0, 1.0, 1.0), corner(0.0, 1.0, 1.0)],
        [corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), corner(1.0, 0.0, 1.0), corner(0.0, 0.0, 1.0)],
        [corner(0.0, 1.0, 0.0), corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, 1.0, 0.0)],
        [corner(0.0, 0.0, 0.0), corner(0.0, 0.0, 1.0), corner(0.0, 1.0, 1.0), corner(0.0, 1.0, 0.0)],
        [corner(1.0, 0.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 1.0, 1.0), corner(1.0, 0.0, 1.0)],
    ];
    let triangles: Vec<Triangle3> = quads
        .iter()
        .flat_map(|[a, b, c, d]| [Triangle3 { corners: [*a, *b, *c] }, Triangle3 { corners: [*a, *c, *d] }])
        .collect();
    stl_of(folder, name, &triangles)
}

/// The size of every body the document shown holds, largest side first: what the view draws.
fn shown_sizes(bench: &Bench) -> Vec<Vec3> {
    bench.session.read().derived().bodies().values().map(|body| body.built.mesh().bounds().size()).collect()
}

/// Whether the one body shown is the block at `factor`.
fn block_at(bench: &Bench, factor: f64) -> bool {
    let sizes = shown_sizes(bench);
    sizes.len() == 1
        && sizes
            .iter()
            .all(|s| (s.x - 40.0 * factor).abs() < 1e-6 * factor && (s.z - 10.0 * factor).abs() < 1e-6 * factor)
}

/// A file naming no unit waits for its answer; every factor tried shows the block at it without a step; the answer
/// lands it as one step and the unit is remembered for its format, so the next file of the format starts in it, shown;
/// an edit while a file waits drops the preview and leaves the file waiting; a dropped file leaves nothing.
#[test]
fn a_model_waiting_for_its_unit_is_shown_at_every_factor_tried() {
    let mut bench = Bench::new("import-preview");
    let file = block_stl(&bench.folder());
    let empty = bench.session.read().head().key;
    let import = |bench: &mut Bench| {
        assert!(matches!(
            bench.session.file(crate::bench::import_of(ImportFrom::File(file.clone()))),
            FileOutcome::Started(_)
        ));
        bench.settle();
    };
    import(&mut bench);
    assert!(
        matches!(bench.session.read().pending().map(PendingLanding::question), Some(PendingQuestion::Scale(q)) if q.start.is_none())
    );
    for unit in [FileUnit::Metre, FileUnit::Millimetre, FileUnit::Inch] {
        assert_eq!(bench.session.try_answer(&PendingAnswer::Unit(unit)), OpOutcome::Pending, "{unit:?}");
        bench.settle();
        assert!(block_at(&bench, unit.length().mm), "{unit:?}: {:?}", shown_sizes(&bench));
        assert_eq!(bench.session.read().head().key, empty, "{unit:?}: a try is no step");
    }
    bench.param("a", 1.0);
    assert!(bench.session.read().pending().is_some(), "an edit leaves the file waiting");
    assert_eq!(bench.session.read().names().undo.len(), 1, "the edit is the one step");
    let _taken = bench.session.take_back();
    assert!(matches!(bench.session.answer(PendingAnswer::Unit(FileUnit::Inch)), OpOutcome::Done { .. }));
    bench.settle();
    assert!(block_at(&bench, 25.4));
    assert_eq!(bench.session.read().names().undo.len(), 1, "one step");
    assert_eq!(bench.session.read().import_units().of(FormatId::Stl), Some(FileUnit::Inch));

    let _undone = bench.session.undo();
    bench.settle();
    import(&mut bench);
    assert!(
        matches!(bench.session.read().pending().map(PendingLanding::question), Some(PendingQuestion::Scale(q)) if q.start == Some(FileUnit::Inch))
    );
    assert!(block_at(&bench, 25.4), "shown in the unit remembered: {:?}", shown_sizes(&bench));
    assert_eq!(bench.session.answer(PendingAnswer::Drop), OpOutcome::Unchanged);
    bench.settle();
    assert_eq!(bench.session.read().state().key, empty, "nothing left of a dropped file");

    let units = bench.session.read().import_units().clone();
    assert_eq!(ImportUnits::from_codes(&units.codes()), units, "kept between runs as codes");
}

/// A FILE STILL WAITING WHEN THE NEXT ONE COMES IN IS KEPT AS IT STANDS: a model asked
/// about is shown as the file has it before any answer; tried in inches and then followed by a second file, it lands
/// in inches as one step and the second waits, shown in the inch now remembered; a drawing waiting for its plane is
/// dropped when a model comes in, said so. Red before: the second file took the place of the first, which was lost
/// without a word, and nothing was shown before the first answer was tried.
#[test]
fn a_file_waiting_when_the_next_comes_in_is_kept_as_it_stands() {
    let mut bench = Bench::new("import-keep-pending");
    let file = block_stl(&bench.folder());
    let import = |bench: &mut Bench, file: &Path| {
        let started = bench.session.file(crate::bench::import_of(ImportFrom::File(file.to_path_buf())));
        bench.settle();
        started
    };
    let mut faults = Vec::new();
    let _started = import(&mut bench, &file);
    if !block_at(&bench, 1.0) {
        faults.push(format!("asked before any answer, shown {:?}", shown_sizes(&bench)));
    }
    let _tried = bench.session.try_answer(&PendingAnswer::Unit(FileUnit::Inch));
    bench.settle();
    let _second = import(&mut bench, &file);
    let steps = bench.session.read().names().undo.len();
    let sizes = shown_sizes(&bench);
    let in_inches = sizes.iter().filter(|s| (s.x - 40.0 * 25.4).abs() < 1e-6 * 25.4).count();
    if steps != 1 || in_inches != 2 || bench.session.read().pending().is_none() {
        faults.push(format!(
            "after the second file: {steps} steps, shown {sizes:?}, waiting {}",
            bench.session.read().pending().is_some()
        ));
    }
    let _dropped = bench.session.answer(PendingAnswer::Drop);

    let drawing = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/released/drawing.dxf");
    let _drawing = import(&mut bench, &drawing);
    let _model = import(&mut bench, &file);
    let asked = bench.session.read().pending().map(PendingLanding::question);
    let said = bench.said();
    if !matches!(asked, Some(PendingQuestion::Scale(_))) || !said.iter().any(|s| s.contains("in-import-cancelled")) {
        faults.push(format!("a drawing waiting, then a model: asked {asked:?}, said {said:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A TRY THE LANDING REFUSES IS NOT THE ANSWER KEPT: a model tried at a factor of zero, which is refused, and then
/// followed by a second file lands as the file has it, one step, and the second waits, both shown at the file's own
/// size. Red before: the refused try
/// was kept as the answer shown, the landing refused it again, and the second file took the place of the first, lost
/// without a word.
#[test]
fn a_refused_try_is_not_the_answer_a_file_lands_at_when_the_next_comes_in() {
    let mut bench = Bench::new("import-refused-try");
    let file = block_stl(&bench.folder());
    let import = |bench: &mut Bench| {
        let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file.clone())));
        bench.settle();
    };
    import(&mut bench);
    let zero = PendingAnswer::Scale(ImportScale::Factor(ValueInput::Literal(0.0)));
    let tried = bench.session.try_answer(&zero);
    bench.settle();
    import(&mut bench);
    let steps = bench.session.read().names().undo.len();
    let waiting = bench.session.read().pending().is_some();
    let sizes = shown_sizes(&bench);
    let as_file = sizes.iter().filter(|s| (s.x - 40.0).abs() < 1e-6 && (s.z - 10.0).abs() < 1e-6).count();
    assert!(
        matches!(tried, OpOutcome::Refused(_)) && steps == 1 && waiting && as_file == 2,
        "tried {tried:?}, then {steps} steps, waiting {waiting}, shown {sizes:?}"
    );
}

/// How many curves the released program laid from its own drawing, as a DXF and as an SVG (stand
/// `bench-old/src/bin/drawing_import`: the DXF read as 7 curves, the SVG as 16 cubic pieces joined into 7).
const RELEASED_CURVES: usize = 7;

/// What a drawing imported came to: the start of the import, the question it asked, the answer of XY and the curves
/// of every sketch it laid.
struct DrawingLanded {
    started: FileOutcome,
    asked: Option<PendingQuestion>,
    landed: OpOutcome,
    curves: Vec<usize>,
    /// The sketches the drawing laid.
    sketches: Vec<qymcad_doc::SketchRec>,
}

/// The drawing of `file` imported into a fresh bench named `name`, its plane answered with XY of the root.
fn drawing_on_xy(name: &str, file: PathBuf) -> DrawingLanded {
    let mut bench = Bench::new(name);
    let started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    bench.settle();
    let asked = bench.session.read().pending().map(PendingLanding::question);
    let part = bench.session.read().doc().root();
    let seat = qymcad_ops::SketchSeat::World(qymcad_doc::BasePlane::Xy);
    let landed = bench.session.answer(PendingAnswer::Seat(qymcad_session::SeatAnswer { seat, part }));
    bench.settle();
    let sketches: Vec<qymcad_doc::SketchRec> =
        bench.session.read().doc().sketches().iter().filter(|sketch| sketch.source.is_some()).cloned().collect();
    let curves = sketches.iter().map(|sketch| sketch.entities.len()).collect();
    DrawingLanded { started, asked, landed, curves, sketches }
}

/// A DRAWING LANDS ON THE PLANE ANSWERED AS THE RELEASED PROGRAM LAID IT: the released program's own DXF and SVG, each
/// imported, wait for their plane with the question said; answered with XY, each lands as one sketch of 7 curves, the
/// pieces of a spline going on smoothly one into the next laid as one spline.
/// Red before: the SVG landed 16 curves, a spline for every cubic piece.
#[test]
fn a_drawing_lands_on_the_plane_answered_with_the_curves_the_released_program_laid() {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/released");
    let mut faults = Vec::new();
    for extension in ["dxf", "svg"] {
        let file = data.join(format!("drawing.{extension}"));
        let DrawingLanded { started, asked, landed, curves, .. } = drawing_on_xy(&format!("drawing-{extension}"), file);
        if !matches!(started, FileOutcome::Started(_)) || asked != Some(PendingQuestion::Seat) {
            faults.push(format!("{extension}: the import {started:?} asked {asked:?}"));
        }
        if !matches!(landed, OpOutcome::Done { .. }) || curves != [RELEASED_CURVES] {
            faults.push(format!("{extension}: the answer {landed:?} landed sketches of {curves:?} curves"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN IGES OF CURVES ALONE LANDS AS A DRAWING WAITING FOR ITS PLANE: the rectangular array of `arr412.igs`, two lines
/// and no surface, imported waits for its plane with the question said; answered with XY, it lands as one sketch of
/// its two lines.
#[test]
fn an_iges_of_curves_alone_lands_as_a_sketch_on_the_plane_answered() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/drawing/arr412.igs");
    let DrawingLanded { started, asked, landed, curves, .. } = drawing_on_xy("drawing-iges", file);
    assert!(matches!(started, FileOutcome::Started(_)), "the import of the IGES did not start: {started:?}");
    assert_eq!(asked, Some(PendingQuestion::Seat), "the IGES of curves asks no plane");
    assert!(matches!(landed, OpOutcome::Done { .. }), "the answer of XY: {landed:?}");
    assert_eq!(curves, [2], "the IGES landed sketches of {curves:?} curves, not one of its two lines");
}

/// A DXF of `entities`, each its group codes and values in a line of its own, as a drawing program writes one.
fn dxf_of(entities: &[&str]) -> Vec<u8> {
    let mut text = String::from("0\nSECTION\n2\nENTITIES\n");
    for entity in entities {
        text.push_str(entity);
    }
    text.push_str("0\nENDSEC\n0\nEOF\n");
    text.into_bytes()
}

/// A line of a DXF from (0, 0) to (10, 0).
const DXF_LINE: &str = "0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n11\n10.0\n21\n0.0\n31\n0.0\n";
/// A text of a DXF.
const DXF_TEXT: &str = "0\nTEXT\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n40\n1.0\n1\nnote\n";

/// A drawing brought in, and the words the board ends with: the question of its plane, or its refusal.
struct DrawingCase {
    name: &'static str,
    entities: Vec<&'static str>,
    ends: &'static str,
}

/// WHAT A DRAWING DID NOT BRING IN IS NAMED BY KIND, as the released program named it ("Not read: TEXT 2"): a DXF of
/// a line and two texts asks for its plane with the texts named; a DXF of texts alone names them and is refused as
/// holding no geometry, nothing left waiting. Red before: one count with no kind, and the DXF of texts alone refused
/// as an empty file with nothing said of the texts.
#[test]
fn a_drawing_names_what_did_not_come_in_by_kind() {
    let mut faults = Vec::new();
    let cases = [
        DrawingCase { name: "lines.dxf", entities: vec![DXF_LINE, DXF_TEXT, DXF_TEXT], ends: "g-import-place" },
        DrawingCase { name: "texts.dxf", entities: vec![DXF_TEXT, DXF_TEXT], ends: "g-import-empty" },
    ];
    for DrawingCase { name, entities, ends } in cases {
        let mut bench = Bench::new(&format!("drawing-left-{name}"));
        let file = bench.folder().join(name);
        std::fs::write(&file, dxf_of(&entities)).expect("the file written");
        let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
        bench.settle();
        let told: Vec<String> =
            bench.session.read().board().history().map(|told| format!("{:?}", told.notice.phrase)).collect();
        let named = told.iter().any(|t| t.contains("import-not-read") && t.contains("TEXT 2"));
        let last = told.last().map_or("", String::as_str);
        let waiting = bench.session.read().pending().is_some();
        if !named || !last.contains(ends) || waiting != (ends == "g-import-place") {
            faults.push(format!("{name}: waiting {waiting}, told {told:#?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN IGES OF DEFINITIONS ALONE IS SAID IN THE WORDS OF IGES: a library of a part and a cell made of it, nothing placed,
/// is shown with the warning that it only defines subfigures, not the words of a DXF of blocks. Red before: it said
/// that the file only defines blocks.
#[test]
fn an_iges_of_definitions_alone_is_said_in_the_words_of_iges() {
    let mut bench = Bench::new("iges-definitions");
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/drawing/cells308.igs");
    let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    bench.settle();
    let told: Vec<String> =
        bench.session.read().board().history().map(|told| format!("{:?}", told.notice.phrase.key)).collect();
    assert!(
        told.iter().any(|t| t.contains("io-iges-definitions-only"))
            && !told.iter().any(|t| t.contains("session-drawing-definitions-only")),
        "told {told:#?}"
    );
}

/// A glTF of one triangle 20 mm across whose buffer is the file `scene.bin` beside it, written into `folder`; the glTF.
fn gltf_beside(folder: &Path) -> PathBuf {
    let text = concat!(
        r#"{"asset":{"version":"2.0"},"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"#,
        r#""accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}],"#,
        r#""bufferViews":[{"buffer":0,"byteLength":36}],"buffers":[{"byteLength":36,"uri":"scene.bin"}]}"#
    );
    let corners: [f32; 9] = [0.0, 0.0, 0.0, 0.02, 0.0, 0.0, 0.0, 0.02, 0.0];
    let buffer: Vec<u8> = corners.iter().flat_map(|f| f.to_le_bytes()).collect();
    std::fs::write(folder.join("scene.bin"), buffer).expect("the buffer written");
    let path = folder.join("scene.gltf");
    std::fs::write(&path, text).expect("the glTF written");
    path
}

/// How many bodies the derived data of the head holds.
fn bodies(bench: &Bench) -> usize {
    bench.session.read().derived().bodies().len()
}

/// A GLTF WHOSE BUFFER IS A FILE BESIDE IT BUILDS FROM THE DOCUMENT ALONE: brought in, it lands with its body; built
/// again from nothing, and saved and opened in the next run and built again there, the body is still there, read from
/// the buffer the document keeps beside its embedded original.
/// Red before: only the glTF was embedded, and the rebuild refused its buffer.
#[test]
fn a_gltf_whose_buffer_is_beside_it_builds_from_the_document_alone() {
    let mut bench = Bench::new("gltf-beside");
    let file = gltf_beside(&bench.folder());
    let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    bench.settle();
    if bench.session.read().pending().is_some() {
        let _landed = bench.session.answer(PendingAnswer::Scale(ImportScale::AsFile));
        bench.settle();
    }
    let landed = bodies(&bench);
    bench.built_anew();
    let rebuilt = bodies(&bench);
    let mut next = bench.reopened("scene.qcad");
    next.built_anew();
    let reopened = bodies(&next);
    assert!(
        landed == 1 && rebuilt == 1 && reopened == 1,
        "bodies: landed {landed}, built again {rebuilt}, opened and built again {reopened}"
    );
}

/// The colour of triangle `k` of the strip: red climbs over the first 256, green over the rest in steps of 5.
fn strip_colour(k: usize) -> Rgb {
    match u8::try_from(k) {
        Ok(r) => Rgb { r, g: 0, b: 0 },
        Err(_) => Rgb { r: 255, g: u8::try_from((k - 255) * 5).expect("a step of green"), b: 0 },
    }
}

/// A strip of `count` triangles in an ASCII PLY file, each triangle its own colour ([`strip_colour`]).
fn strip_ply(folder: &Path, count: usize) -> PathBuf {
    let mut text = format!(
        "ply\nformat ascii 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\n\
         element face {count}\nproperty list uchar int vertex_indices\nproperty uchar red\nproperty uchar green\n\
         property uchar blue\nend_header\n",
        2 * (count + 1)
    );
    for k in 0..=count {
        let _written = writeln!(text, "{k} 0 0\n{k} 1 0");
    }
    for k in 0..count {
        let Rgb { r, g, b } = strip_colour(k);
        let _written = writeln!(text, "3 {} {} {} {r} {g} {b}", 2 * k, 2 * k + 2, 2 * k + 1);
    }
    let path = folder.join("strip.ply");
    std::fs::write(&path, text).expect("the file written");
    path
}

/// A MESH OF MORE COLOURS THAN A PALETTE HOLDS KEEPS THEM, CUT BY MEDIAN: a PLY strip of 300 triangles of 300 colours
/// lands with a palette of 255, and every triangle takes a colour within 5 of its own in each channel, as the release
/// cut it. Red before: the colours past the 255th dropped every colour of the mesh.
#[test]
fn a_mesh_of_more_colours_than_a_palette_holds_keeps_the_nearest() {
    let mut bench = Bench::new("import-many-colours");
    let file = strip_ply(&bench.folder(), 300);
    let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    bench.settle();
    let _landed = bench.session.answer(PendingAnswer::Scale(ImportScale::AsFile));
    bench.settle();
    let read = bench.session.read();
    let view = read.head().view();
    let kept: Vec<_> = view.colours().triangles.values().collect();
    let [colours] = kept.as_slice() else { panic!("one mesh with its triangle colours, got {}", kept.len()) };
    let far: Vec<String> = (0..300_usize)
        .filter_map(|k| {
            let own = strip_colour(k);
            let taken = colours.palette()[usize::from(colours.places()[k])];
            let apart = [own.r.abs_diff(taken.r), own.g.abs_diff(taken.g), own.b.abs_diff(taken.b)];
            apart.iter().any(|d| *d > 5).then(|| format!("triangle {k}: {own:?} took {taken:?}"))
        })
        .collect();
    assert!(
        colours.palette().len() == 255 && colours.places().len() == 300 && far.is_empty(),
        "palette {}, places {}, far: {far:#?}",
        colours.palette().len(),
        colours.places().len()
    );
}

/// A FILE OF ANOTHER PROGRAM THAT DOES NOT READ IS SAID IN THE RELEASED WORDS of its format: an STL whose fifth line
/// holds `nan` for a number is refused with `io-stl-not-finite-line`, the line and the word, as the released reader
/// named them. Red before: the session said the crate's own words, which name neither.
#[test]
fn a_file_that_does_not_read_is_said_in_the_released_words_of_its_format() {
    let mut bench = Bench::new("import-released-words");
    let file = bench.folder().join("broken.stl");
    let text = "solid s\nfacet normal 0 0 1\n outer loop\n  vertex 0 0 2\n  vertex 10 nan 2\n  vertex 10 10 2\n endloop\nendfacet\nendsolid s\n";
    std::fs::write(&file, text).expect("the file written");
    let _started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    bench.settle();
    let told: Vec<String> =
        bench.session.read().board().history().map(|told| format!("{:?}", told.notice.phrase)).collect();
    let released = told
        .iter()
        .any(|t| t.contains("io-stl-not-finite-line") && t.contains("Text(\"5\")") && t.contains("Text(\"nan\")"));
    assert!(released, "told {told:#?}");
}

/// A largest side of a model and how it stands.
struct SizeCase {
    largest: f64,
    size: ModelSize,
}

/// THE UNIT BY ITS FACTOR, the one judge the window's buttons and the landing both ask: every unit offered is found
/// by its own length, and by a length off by a millionth of it no unit is; every factor of the window's buttons
/// (0.001 to 1000) is the same as itself and no other; the sizes taken without asking end at 1 and 10 000 mm.
#[test]
fn every_unit_offered_is_found_by_its_length_and_no_factor_near_it_is() {
    let mut faults = Vec::new();
    for unit in FileUnit::ASKED {
        let length = unit.length().mm;
        if unit_by_factor(length) != Some(unit) {
            faults.push(format!("{unit:?} by its length {length}: {:?}", unit_by_factor(length)));
        }
        for off in [length * (1.0 + 1e-6), length * (1.0 - 1e-6)] {
            if unit_by_factor(off).is_some() {
                faults.push(format!("{off} is taken for {:?}", unit_by_factor(off)));
            }
        }
    }
    let factors = [0.001, 0.01, 0.1, 1.0, 10.0, 100.0, 1000.0];
    for (nth, set) in factors.into_iter().enumerate() {
        for (other, with) in factors.into_iter().enumerate() {
            if (Factors { set, with }.same()) != (nth == other) {
                faults.push(format!("{set} against {with}: same {}", Factors { set, with }.same()));
            }
        }
    }
    let sizes = [
        SizeCase { largest: 0.5, size: ModelSize::Small },
        SizeCase { largest: 1.0, size: ModelSize::Usual },
        SizeCase { largest: 40.0, size: ModelSize::Usual },
        SizeCase { largest: 10_000.0, size: ModelSize::Usual },
        SizeCase { largest: 10_001.0, size: ModelSize::Large },
    ];
    for SizeCase { largest, size } in sizes {
        if ModelSize::of(largest) != size {
            faults.push(format!("a model of {largest} mm is {:?}, {size:?} wanted", ModelSize::of(largest)));
        }
    }
    assert!(faults.is_empty(), "the unit by its factor: {faults:#?}");
}

/// The drawing `bytes` written to a file of `name` in a fresh home and landed on XY: the sketches it laid.
fn landed_from(name: &str, bytes: &[u8]) -> Vec<qymcad_doc::SketchRec> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("landed-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the drawing");
    let file = folder.join(name);
    std::fs::write(&file, bytes).expect("the drawing is written");
    drawing_on_xy(name, file).sketches
}

/// The areas of the closed contours of `sketch`, mm^2.
fn contour_areas(sketch: &qymcad_doc::SketchRec) -> Vec<f64> {
    sketch
        .contours
        .iter()
        .filter_map(|c| sketch.contour_outline(c, qymcad_doc::LaidCurves::Nothing))
        .map(|outline| outline.signed_area().abs())
        .collect()
}

/// A SHEET WITH NO UNIT IS IN PIXELS OF A 96TH OF AN INCH: an SVG 200 x 200 with no unit holding a square of 96 lands
/// as a sketch whose contour holds 25.4^2 mm^2, an inch square.
#[test]
fn a_sheet_with_no_unit_lands_in_pixels_of_a_96th_of_an_inch() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect x="10" y="10" width="96" height="96" fill="none" stroke="black"/></svg>"#;
    let sketches = landed_from("inch.svg", svg.as_bytes());
    let areas: Vec<f64> = sketches.iter().flat_map(contour_areas).collect();
    assert!(areas.iter().any(|a| (a - 25.4 * 25.4).abs() < 1.0), "the square of 96 pixels landed as {areas:?} mm^2");
}

/// A CIRCLE OF AN SVG LANDS AS ONE CLOSED SPLINE: a circle of 15 on a sheet of 100 mm, read as four cubic pieces going
/// on smoothly, lands as one closed spline of four nodes, no line, its contour holding pi 15^2.
#[test]
fn a_circle_of_an_svg_lands_as_one_closed_spline() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="100mm" viewBox="0 0 100 100"><circle cx="50" cy="50" r="15" fill="none" stroke="black"/></svg>"#;
    let sketches = landed_from("circle.svg", svg.as_bytes());
    let [sketch] = sketches.as_slice() else { panic!("the circle landed {} sketches", sketches.len()) };
    let kinds: Vec<String> = sketch
        .entities
        .iter()
        .map(|e| {
            if let qymcad_doc::EntityKind::Spline { nodes, ends } = &e.kind {
                format!("spline of {} nodes, {ends:?}", nodes.len())
            } else {
                format!("{:?}", e.kind)
            }
        })
        .collect();
    let areas = contour_areas(sketch);
    let round = std::f64::consts::PI * 225.0;
    assert!(
        kinds == ["spline of 4 nodes, Closed"] && areas.iter().any(|a| (a - round).abs() < 0.5),
        "the circle landed as {kinds:?}, contours of {areas:?} mm^2"
    );
}

/// AN ELLIPSE AND A SPLINE OF A DXF LAND AS THEMSELVES: a whole ellipse, an arc of one and a spline through three
/// nodes written to a DXF land as three curves: two ellipses, the arc with its span, and one spline of three nodes.
#[test]
fn an_ellipse_and_a_spline_of_a_dxf_land_as_themselves() {
    use qymcad_curve2::{BSpline, Closure, Curve, EllipseArc2, SplineThrough, Sweep};
    use qymcad_math::{Angle, Point2, Vec2};
    let through = SplineThrough {
        nodes: vec![Point2 { x: 0.0, y: 30.0 }, Point2 { x: 12.0, y: 30.0 }, Point2 { x: 24.0, y: 33.0 }],
        handles: Vec::new(),
        closure: Closure::Open,
    };
    let curves = [
        Curve::Oval(EllipseArc2 {
            centre: Point2 { x: 10.0, y: 5.0 },
            major: Vec2 { x: 12.0, y: 0.0 },
            minor: Vec2 { x: 0.0, y: 5.0 },
            start: Angle::ZERO,
            sweep: Sweep::Whole,
        }),
        Curve::Oval(EllipseArc2 {
            centre: Point2 { x: 40.0, y: 0.0 },
            major: Vec2 { x: 3.0, y: 0.0 },
            minor: Vec2 { x: 0.0, y: -7.0 },
            start: Angle::radians(0.4),
            sweep: Sweep::Part(Angle::radians(-2.0)),
        }),
        Curve::Spline(BSpline::through(&through).expect("a spline through three nodes")),
    ];
    let bytes = qymcad_io::write_drawing(&curves, FormatId::Dxf).expect("the DXF is written");
    let sketches = landed_from("ovals.dxf", &bytes);
    let [sketch] = sketches.as_slice() else { panic!("the DXF landed {} sketches", sketches.len()) };
    let ovals = sketch.entities.iter().filter(|e| matches!(e.kind, qymcad_doc::EntityKind::Ellipse { .. })).count();
    let arcs = sketch
        .entities
        .iter()
        .filter(|e| matches!(e.kind, qymcad_doc::EntityKind::Ellipse { span: Some(_), .. }))
        .count();
    let splines: Vec<usize> = sketch
        .entities
        .iter()
        .filter_map(
            |e| if let qymcad_doc::EntityKind::Spline { nodes, .. } = &e.kind { Some(nodes.len()) } else { None },
        )
        .collect();
    assert!(
        sketch.entities.len() == 3 && ovals == 2 && arcs == 1 && splines == [3],
        "the DXF landed {} curves: {ovals} ellipses ({arcs} arcs), splines of {splines:?} nodes",
        sketch.entities.len()
    );
}

/// The box of the points of `sketch` its curves stand on, but for the points of its frame.
fn drawn_box(sketch: &qymcad_doc::SketchRec) -> qymcad_math::Box2 {
    let frame = &sketch.frame;
    let of_frame = [frame.anchor, frame.origin, frame.x_guide, frame.y_guide];
    let drawn = sketch.points.iter().filter(|p| !of_frame.contains(&p.id));
    qymcad_math::Box2::of_points(drawn.map(|p| p.at))
}

/// A DRAWING STANDING FAR FROM ITS OWN ZERO LANDS WITH ITS MIDDLE ON THE ZERO OF THE SKETCH, one whose zero lies in it
/// or on its edge as it was drawn. Reported behaviour: a drawing whose curves stood 1.3 m from the zero of its file
/// came in 1.3 m from the zero of the sketch.
#[test]
fn a_drawing_far_from_its_zero_lands_on_the_zero_of_the_sketch() {
    let rows = [
        ("far.dxf", Point2 { x: 1330.0, y: -180.0 }, Point2 { x: -10.0, y: -5.0 }),
        ("beside.dxf", Point2 { x: 1.0, y: 0.0 }, Point2 { x: -10.0, y: -5.0 }),
        ("on-its-corner.dxf", Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 0.0 }),
        ("round-its-zero.dxf", Point2 { x: -3.0, y: -4.0 }, Point2 { x: -3.0, y: -4.0 }),
    ];
    let mut faults = Vec::new();
    for (name, corner, lands) in rows {
        let size = Vec2 { x: 20.0, y: 10.0 };
        let far = corner + size;
        let round = [corner, Point2 { x: far.x, y: corner.y }, far, Point2 { x: corner.x, y: far.y }];
        let sides: Vec<Curve> =
            (0..4).map(|k| Curve::Line(Segment2 { from: round[k], to: round[(k + 1) % 4] })).collect();
        let bytes = qymcad_io::write_drawing(&sides, FormatId::Dxf).expect("the DXF is written");
        let sketches = landed_from(name, &bytes);
        let [sketch] = sketches.as_slice() else { panic!("{name} landed {} sketches", sketches.len()) };
        let want = qymcad_math::Box2::of_points([lands, lands + size]);
        let qymcad_math::Box2::Spanned(got) = drawn_box(sketch) else { panic!("{name} landed no point") };
        let qymcad_math::Box2::Spanned(want) = want else { panic!("two corners") };
        if got.min.distance(want.min) > 1e-6 || got.max.distance(want.max) > 1e-6 {
            faults.push(format!("{name}: lands on {got:?}, not {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
